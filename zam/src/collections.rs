//! 字典和集合的 Python 写法：`d.get(k)`、`d.pop(k, v)`、`d.setdefault(k, []).append(x)`、`a | b`、
//! `del d[k]`。改写成 `compiler::method_signature` 里 `$` 开头的内部方法：先按键找到是第几项，再按
//! 这个序号读、取走或改，一次操作只算一次哈希。检查器与生成器经 `desugar` 共用。

use crate::compiler::{
    call_field, copied, copy_of, deeper, index_steps, place_at, tuple_fields, Collect, Expr,
    Instruction, Type, Walk, EMIT, NO_POSITION, OPTION, SET,
};
use crate::desugar::{
    binary, block_value, borrowed_place, call_on, hidden, place, Rewritten, Scope, FIXED_TUPLE,
};

/// `d[$entry(at)]`：字典的第 `at` 项（`$find`、`$settle` 给出的序号），不再查键。
pub const ENTRY: &str = "$entry";
/// `del d[k]`、`del xs[i]`；`del xs[a:b]`。
pub const DELETE: &str = "$del";
pub const CUT: &str = "$cut";
/// `d.setdefault(k, {})[j] = v`：解析成语句 `d.setdefault(k, {})[j].$put(v)`；`+=` 多一个实参说是哪个运算。
pub const PUT: &str = "$put";

/// 方法调用的名字和实参。
pub fn method_of(expr: &Expr) -> Option<(&str, &[Expr])> {
    match expr {
        Expr::Method(_, method, args)
        | Expr::ElementMethod(_, _, _, method, args)
        | Expr::Chain(_, method, args) => Some((method, args)),
        _ => None,
    }
}

/// 同 `method_of`，解析时用：那时 `d.get(k)` 还是名字叫 `d.get` 的调用。
fn written(expr: &Expr) -> Option<(&str, &[Expr])> {
    match expr {
        Expr::Call(name, args) => name.rsplit_once('.').map(|(_, method)| (method, &args[..])),
        expr => method_of(expr),
    }
}

/// 方法调用的接收者，写成借用或表达式。
fn receiver_of(expr: &Expr) -> Expr {
    match expr {
        Expr::Method(path, ..) => place(path),
        Expr::ElementMethod(path, index, field, ..) => {
            Expr::BorrowIndex(path.clone(), index.clone(), field.clone(), false)
        }
        Expr::Chain(value, ..) => (**value).clone(),
        _ => unreachable!("a method"),
    }
}

/// 接收者是字典（不是集合）时，它的值的类型。
fn dict_value(scope: &dyn Scope, receiver: &Expr) -> Option<Type> {
    // `d.setdefault(a, {})`、`d.get(a, {}).get(b, {})` 自己不能当值用，但后面可以接着调方法。
    let settled = match method_of(receiver) {
        Some(("setdefault" | "get", [_, default])) if !is_none(default) => {
            dict_value(scope, &receiver_of(receiver))
        }
        _ => None,
    };
    match settled.or_else(|| scope.owned_type(receiver))? {
        Type::Map(_, value) if value != SET => Some(value.ty()),
        _ => None,
    }
}

/// 读出来就是一份副本、也看不出和 Python 区别的值：数字、字符串、纯数据结构体、它们组成的元组。
fn detached(scope: &dyn Scope, value: Type) -> bool {
    copied(value) || scope.immutable(value)
}

/// `d.get(k, [])`，值是列表、字典或结构体时它的类型。
fn given(scope: &dyn Scope, expr: &Expr) -> Option<Type> {
    match method_of(expr)? {
        ("get", [_, default]) if !is_none(default) => dict_value(scope, &receiver_of(expr))
            .filter(|value| !copied(*value) && *value != Type::Owned),
        _ => None,
    }
}

/// 变量、字段或元素里的字典的 `d.get(k, [])`：给出的是字典里那一个（或默认值）的借用，不复制。
pub fn lent(scope: &dyn Scope, expr: &Expr) -> bool {
    !matches!(expr, Expr::Chain(..)) && given(scope, expr).is_some()
}

/// `d.setdefault(k, v)`。
fn settles(scope: &dyn Scope, expr: &Expr) -> bool {
    matches!(method_of(expr), Some(("setdefault", [_, _])))
        && dict_value(scope, &receiver_of(expr)).is_some()
}

pub fn is_none(expr: &Expr) -> bool {
    match expr {
        Expr::Variant(name, variant, args) => {
            name == OPTION && variant == "None" && args.is_empty()
        }
        Expr::Field(owner, variant) => owner == "Option" && variant == "None",
        _ => false,
    }
}

/// 写两遍也只算一次的下标。
fn simple(index: &Expr) -> bool {
    match index {
        Expr::Int(_) | Expr::Text(_) | Expr::Bool(_) | Expr::Variable(_) | Expr::Field(..) => true,
        Expr::Unary('-', inner) => matches!(**inner, Expr::Int(_)),
        Expr::Tuple(items) => items.iter().all(simple),
        Expr::Call(name, _) => name == ENTRY,
        _ => false,
    }
}

/// 没人用的隐藏变量名；`lets` 里刚声明的也算用掉了。
fn fresh(scope: &dyn Scope, kind: &str, lets: &[Instruction]) -> String {
    let taken = |name: &str| {
        lets.iter()
            .any(|line| matches!(line, Instruction::Let(used, ..) if used == name))
    };
    let first = hidden(scope, kind);
    if !taken(&first) {
        return first;
    }
    (0..)
        .map(|i| format!("{first}_{i}"))
        .find(|name| !taken(name) && !scope.bound(name))
        .expect("a free name")
}

pub fn keep(scope: &dyn Scope, kind: &str, value: Expr, lets: &mut Vec<Instruction>) -> String {
    let name = fresh(scope, kind, lets);
    lets.push(Instruction::Let(name.clone(), true, None, value));
    name
}

/// 接收者写成能反复用的位置：要算的下标和临时值先存进隐藏变量。
pub fn steady(scope: &dyn Scope, receiver: &Expr, lets: &mut Vec<Instruction>) -> Expr {
    match receiver {
        Expr::Variable(_) | Expr::Field(..) | Expr::Borrow(..) => receiver.clone(),
        Expr::BorrowIndex(path, index, field, mutable) => {
            let mut step = |index: &Expr| match simple(index) {
                true => index.clone(),
                false => Expr::Variable(keep(scope, "step", index.clone(), lets)),
            };
            let index = match &**index {
                Expr::Tuple(items) => Expr::Tuple(items.iter().map(step).collect()),
                index => step(index),
            };
            Expr::BorrowIndex(path.clone(), Box::new(index), field.clone(), *mutable)
        }
        value => Expr::Variable(keep(scope, "on", value.clone(), lets)),
    }
}

/// 位置里再取一层下标。
fn inside(place: &Expr, index: Expr) -> (String, Box<Expr>) {
    match place {
        Expr::Variable(path) | Expr::Borrow(path, _) => (path.clone(), Box::new(index)),
        Expr::Field(root, field) => (format!("{root}.{field}"), Box::new(index)),
        Expr::BorrowIndex(path, outer, field, _) => deeper(path, (**outer).clone(), field, index),
        _ => unreachable!("a place"),
    }
}

fn variable(name: &str) -> Expr {
    Expr::Variable(name.to_owned())
}

/// 找到这个键就是 `Some(值)`，没有就是 `None`；`take` 是读出（`$held`）或取走（`$take`）。
fn option_at(scope: &dyn Scope, receiver: &Expr, take: &str, key: &Expr) -> Expr {
    let mut lets = Vec::new();
    let dict = steady(scope, receiver, &mut lets);
    let find = call_on(&dict, "$find", vec![key.clone()]);
    let at = keep(scope, "at", find, &mut lets);
    let found = binary(">=", variable(&at), Expr::Int(0));
    let option = |variant: &str, args| Expr::Variant(OPTION.into(), variant.into(), args);
    let value = call_on(&dict, take, vec![variable(&at)]);
    let some = Box::new(option("Some", vec![value]));
    let none = Box::new(option("None", Vec::new()));
    block_value(lets, Expr::If(Box::new(found), some, none))
}

/// `d.get(k, [])[0].name`、`d.setdefault(k, {})["x"]`：最里面的 `get` 或 `setdefault` 给出字典里的
/// 东西，后面一层层往里取。返回取到的类型，和最里面是不是 `setdefault`（放好了，可以改）。
fn rooted(scope: &dyn Scope, expr: &Expr) -> Option<(Type, bool)> {
    if let Some(ty) = given(scope, expr) {
        return Some((ty, false));
    }
    if settles(scope, expr) {
        return Some((dict_value(scope, &receiver_of(expr))?, true));
    }
    let Expr::Chain(inner, method, args) = expr else {
        return None;
    };
    let (ty, settled) = rooted(scope, inner)?;
    let ty = match (call_field(method), ty, args.as_slice()) {
        (Some(field), ty, []) => scope.field_type(ty, field)?,
        (None, Type::List(item) | Type::Map(_, item), [_]) if method == "$at" => item.ty(),
        (None, Type::Owned, [_]) if method == "$at" => Type::Owned,
        _ => return None,
    };
    Some((ty, settled))
}

/// `d.get(a, {}).get(b, [])`、`d.get(k, rows)[0]`：值是列表、字典或结构体，还在字典里面。只看一眼时
/// 读一份副本，要留下来得先存外面那一层，或者写 copy。
pub fn inner_borrow(scope: &dyn Scope, expr: &Expr) -> bool {
    matches!(expr, Expr::Chain(inner, ..) if rooted(scope, inner).is_some())
        && rooted(scope, expr).is_some_and(|(ty, _)| !copied(ty) && ty != Type::Owned)
}

pub const INNER_BORROW: &str = "borrow escape: this value stays inside the dict that get or setdefault reads; store the outer part first, such as let inner = d.get(k, {}), then use inner, or write copy(...) to take a copy";

/// 位置里的一个字段。
pub fn part(place: Expr, field: &str) -> Expr {
    match place {
        Expr::BorrowIndex(path, index, outer, mutable) => {
            let dot = if outer.is_empty() { "" } else { "." };
            Expr::BorrowIndex(path, index, format!("{outer}{dot}{field}"), mutable)
        }
        Expr::Variable(path) | Expr::Borrow(path, _) => {
            Expr::Borrow(format!("{path}.{field}"), false)
        }
        _ => unreachable!("a place"),
    }
}

/// `rooted` 的位置，写成借用。要先做的事放进 `lets`。
fn root_place(scope: &dyn Scope, expr: &Expr, lets: &mut Vec<Instruction>) -> Expr {
    if settles(scope, expr) {
        return settled_entry(scope, expr, lets);
    }
    if given(scope, expr).is_some() {
        return Expr::Borrow(lent_name(scope, expr, lets), false);
    }
    let Expr::Chain(inner, method, args) = expr else {
        unreachable!("a rooted value")
    };
    let place = root_place(scope, inner, lets);
    match call_field(method) {
        Some(field) => part(place, field),
        None => {
            let (path, index) = inside(&place, args[0].clone());
            Expr::BorrowIndex(path, index, String::new(), false)
        }
    }
}

/// `d.setdefault(k, v)` 的那一项：先放好，返回它的位置。`d.setdefault(a, {}).setdefault(b, [])`
/// 一层层往里。
fn settled_entry(scope: &dyn Scope, expr: &Expr, lets: &mut Vec<Instruction>) -> Expr {
    let receiver = receiver_of(expr);
    let dict = match rooted(scope, &receiver) {
        Some(_) => root_place(scope, &receiver, lets),
        None => steady(scope, &receiver, lets),
    };
    let (_, args) = method_of(expr).expect("a method");
    let settle = call_on(&dict, "$settle", args.to_vec());
    let at = keep(scope, "at", settle, lets);
    let (path, index) = inside(&dict, Expr::Call(ENTRY.into(), vec![variable(&at)]));
    Expr::BorrowIndex(path, index, String::new(), false)
}

/// 把借来的值绑定到隐藏变量上；`d.get(a, {}).get(b, {})` 一层层绑定。
fn lent_name(scope: &dyn Scope, expr: &Expr, lets: &mut Vec<Instruction>) -> String {
    let value = match expr {
        Expr::Chain(inner, method, args) if rooted(scope, inner).is_some() => {
            call_on(&root_place(scope, inner, lets), method, args.clone())
        }
        value => value.clone(),
    };
    let name = fresh(scope, "got", lets);
    lets.push(Instruction::Let(name.clone(), false, None, value));
    name
}

/// 读一个位置：数字、字符串直接读，别的复制一份。
fn read(place: Expr, ty: Type) -> Expr {
    if !matches!(ty, Type::Int | Type::Float | Type::Bool | Type::Owned) {
        return copy_of(place);
    }
    match place {
        Expr::Borrow(path, _) => crate::desugar::place(&path),
        Expr::BorrowIndex(path, index, field, _) if field.is_empty() => Expr::Index(path, index),
        Expr::BorrowIndex(path, index, field, _) => Expr::IndexField(path, index, field),
        place => place,
    }
}

/// 给一个位置赋值。
fn store(place: Expr, value: Expr) -> Instruction {
    match place {
        Expr::Variable(path) | Expr::Borrow(path, _) => match path.split_once('.') {
            Some((root, field)) => Instruction::AssignField(root.into(), field.into(), value),
            None => Instruction::Assign(path, value),
        },
        Expr::Field(root, field) => Instruction::AssignField(root, field, value),
        Expr::BorrowIndex(path, index, field, _) if field.is_empty() => {
            Instruction::AssignIndex(path, *index, value)
        }
        Expr::BorrowIndex(path, index, field, _) => {
            Instruction::AssignIndexField(path, *index, field, value)
        }
        _ => unreachable!("a place"),
    }
}

/// 在 `get` 给出的默认值上改：键不在的时候，改动会丢掉。
fn lost(method: &str) -> String {
    let method = method.trim_start_matches('$');
    format!(
        "type mismatch: get does not store its default, so .{method} on it would be lost when the key is missing; use d.setdefault(k, []).{method}(...), which stores it first"
    )
}

fn lost_item() -> String {
    "type mismatch: get does not store its default, so assigning to an item of it would be lost when the key is missing; use d.setdefault(k, {})[j] = v, which stores it first".into()
}

/// `d.setdefault(k, {})[j] = v` 里 `=` 左边的写法。
pub fn assignable(target: &Expr) -> bool {
    match target {
        Expr::Chain(inner, method, _) if method == "$at" || call_field(method).is_some() => {
            matches!(written(inner), Some(("setdefault" | "get", [_, _]))) || assignable(inner)
        }
        _ => false,
    }
}

/// 在 `rooted` 的值上接着读、调方法：先把位置找好，再在位置上做。
fn on_rooted(
    scope: &dyn Scope,
    expr: &Expr,
    ty: Type,
    settled: bool,
    method: &str,
    args: &[Expr],
) -> Rewritten {
    let changes = matches!(method, "setdefault" | "update" | "popitem")
        || method.ends_with("_update")
        || crate::compiler::method_signature(ty, method).is_some_and(|found| found.0);
    if changes && !settled && !matches!(ty, Type::Record(_)) {
        return Some(Err(lost(method)));
    }
    let mut lets = Vec::new();
    if let Some((ty, _)) = rooted(scope, expr).filter(|_| !settles(scope, expr)) {
        let place = root_place(scope, expr, &mut lets);
        return Some(Ok(block_value(lets, read(place, ty))));
    }
    // 没有的字段：照原样报错。
    if call_field(method).is_some() {
        return None;
    }
    let Expr::Chain(inner, ..) = expr else {
        unreachable!("a chain")
    };
    let place = root_place(scope, inner, &mut lets);
    Some(Ok(block_value(
        lets,
        call_on(&place, method, args.to_vec()),
    )))
}

/// `let x = d.get(a, {}).get(b, [])`、`for x in d.get(k, rows)[0]`：外面几层先各自绑定，最后一层就能
/// 像 `d.get(k, [])` 那样借用。解析时用，还不知道类型：只看写法像不像。
pub fn hoisted(
    value: Expr,
    name: &mut dyn FnMut() -> String,
    before: &mut Vec<Instruction>,
    any: bool,
) -> Expr {
    let literal = |args: &[Expr]| {
        matches!(
            args,
            [_, Expr::MapLit(_) | Expr::SetLit(_) | Expr::Array(_)]
        )
    };
    let Expr::Chain(inner, method, args) = value else {
        return value;
    };
    let steps = |method: &str, args: &[Expr], any: bool| match method {
        "get" => literal(args),
        method => any && (method == "$at" || call_field(method).is_some()),
    };
    let mut base = &*inner;
    while let Expr::Chain(next, method, args) = base {
        if !steps(method, args, true) {
            break;
        }
        base = next;
    }
    let get = |expr: &Expr| {
        !matches!(expr, Expr::Chain(..))
            && matches!(written(expr), Some(("get", args)) if literal(args))
    };
    let found = get(base);
    if !found || !steps(&method, &args, any) {
        return Expr::Chain(inner, method, args);
    }
    let place = match hoisted(*inner, name, before, true) {
        value if get(&value) => {
            let name = name();
            before.push(Instruction::Let(name.clone(), false, None, value));
            Expr::Borrow(name, false)
        }
        place => place,
    };
    match call_field(&method) {
        Some(field) => part(place, field),
        None if method == "get" => call_on(&place, &method, args),
        None => {
            let (path, index) = inside(&place, args.into_iter().next().expect("one index"));
            Expr::BorrowIndex(path, index, String::new(), false)
        }
    }
}

/// 表达式里的字典、集合写法。
pub fn rewrite(scope: &dyn Scope, expr: &Expr) -> Rewritten {
    if let Expr::Binary(op, left, right) = expr {
        return operator(scope, op, left, right);
    }
    if let Expr::Chain(inner, method, args) = expr {
        if let Some((ty, settled)) = rooted(scope, inner) {
            return on_rooted(scope, expr, ty, settled, method, args);
        }
    }
    let (method, args) = method_of(expr)?;
    let known = [
        "values",
        "get",
        "pop",
        "$pop_at",
        "popitem",
        "setdefault",
        "update",
        "union",
        "intersection",
        "difference",
        "symmetric_difference",
        "issubset",
        "issuperset",
        "isdisjoint",
        "intersection_update",
        "difference_update",
        "symmetric_difference_update",
    ];
    if !known.contains(&method) {
        return None;
    }
    let receiver = receiver_of(expr);
    let Type::Map(_, value) = scope.owned_type(&receiver)? else {
        return None;
    };
    if value == SET {
        return on_set(scope, &receiver, method, args);
    }
    if let ("values", [], false) = (method, args, value.copyable()) {
        return Some(Ok(values(scope, &receiver)));
    }
    let value = value.ty();
    Some(match (method, args) {
        ("get", [key]) => get_option(scope, &receiver, key, value),
        ("get", [key, default]) if is_none(default) => get_option(scope, &receiver, key, value),
        ("get", [key, default]) if matches!(expr, Expr::Chain(..)) && given(scope, expr).is_some() => {
            // 临时的字典：没有别人看得到它，把值取出来就行。
            let mut lets = Vec::new();
            let dict = steady(scope, &receiver, &mut lets);
            let default = match borrowed_place(scope, default) {
                Some(place) => copy_of(place),
                None => default.clone(),
            };
            let taken = call_on(&dict, "pop", vec![key.clone(), default]);
            Ok(block_value(lets, taken))
        }
        ("pop", [key, default]) if is_none(default) => {
            Ok(option_at(scope, &receiver, "$take", key))
        }
        ("pop", []) => Err("argument count mismatch: pop on a dict needs a key, such as d.pop(k) or d.pop(k, default); popitem() takes the last pair".into()),
        ("popitem", []) => {
            let mut lets = Vec::new();
            let dict = steady(scope, &receiver, &mut lets);
            let at = keep(scope, "at", call_on(&dict, "$last", Vec::new()), &mut lets);
            let part = |name: &str| call_on(&dict, name, vec![variable(&at)]);
            Ok(block_value(
                lets,
                Expr::Tuple(vec![part("$key"), part("$take")]),
            ))
        }
        ("setdefault", [_, _]) => {
            if !detached(scope, value) {
                let kind = scope.type_name(value);
                return Some(Err(format!(
                    "borrow escape: setdefault gives the {kind} inside the dict; call a method on it, such as d.setdefault(k, []).append(x), or write d.setdefault(k, []) on its own line and then use d[k]"
                )));
            }
            let mut lets = Vec::new();
            let place = settled_entry(scope, expr, &mut lets);
            Ok(block_value(lets, read(place, value)))
        }
        ("setdefault", _) => Err("argument count mismatch: setdefault takes a key and the value to store when the key is missing, such as d.setdefault(k, 0)".into()),
        ("update", _) => Err(ON_ITS_OWN.into()),
        _ => return None,
    })
}

const ON_ITS_OWN: &str = "type mismatch: update changes the dict or set and gives nothing back; call it on its own line, or write a | b to get a new one";

/// `d.get(k)`、`d.get(k, None)`。
fn get_option(scope: &dyn Scope, receiver: &Expr, key: &Expr, value: Type) -> Result<Expr, String> {
    if detached(scope, value) {
        return Ok(option_at(scope, receiver, "$held", key));
    }
    let kind = scope.type_name(value);
    Err(format!(
        "type mismatch: get(k) without a default would have to copy the {kind} out of the dict; give a default, such as d.get(k, []), or check if k in d: and then use d[k]"
    ))
}

/// `d.values()`，值是列表、字典或结构体：各复制一份，和 `xs + ys` 一样。
fn values(scope: &dyn Scope, receiver: &Expr) -> Expr {
    let mut lines = Vec::new();
    let path = source(scope, receiver, None, &mut lines);
    let (key, value) = (hidden(scope, "key"), hidden(scope, "value"));
    let item = copy_of(Expr::Borrow(value.clone(), false));
    let emit = Instruction::Call(Expr::Call(EMIT.into(), vec![item]));
    let body = vec![(emit, NO_POSITION)];
    lines.push(Instruction::Each(
        key,
        Some(value),
        path,
        false,
        Walk::Items,
        body,
    ));
    Expr::Collect(
        Collect::List,
        hidden(scope, "listed"),
        lines.into_iter().map(|line| (line, NO_POSITION)).collect(),
    )
}

/// 解析时用：`d.values()` 的 d，写成借用或表达式。
pub fn values_of(value: &Expr) -> Option<Expr> {
    match value {
        Expr::Call(name, args) if args.is_empty() => name
            .strip_suffix(".values")
            .map(|path| Expr::Borrow(path.to_owned(), false)),
        value => matches!(method_of(value), Some(("values", []))).then(|| receiver_of(value)),
    }
}

/// `set(value)`：列表、字符串、字典的键收成集合。已经是集合、或者不能遍历时是 None。
fn set_of(scope: &dyn Scope, value: &Expr) -> Option<Expr> {
    if !matches!(
        scope.owned_type(value)?,
        Type::List(_) | Type::Owned | Type::Map(..)
    ) || is_set(scope, value)
    {
        return None;
    }
    let mut lets = Vec::new();
    let path = source(scope, value, None, &mut lets);
    let one = fresh(scope, "one", &lets);
    let item = copy_of(Expr::Borrow(one.clone(), false));
    let emit = Instruction::Call(Expr::Call(EMIT.into(), vec![item]));
    lets.push(Instruction::Each(
        one,
        None,
        path,
        false,
        Walk::Each,
        vec![(emit, NO_POSITION)],
    ));
    Some(Expr::Collect(
        Collect::Set,
        hidden(scope, "listed"),
        lets.into_iter().map(|line| (line, NO_POSITION)).collect(),
    ))
}

fn is_set(scope: &dyn Scope, value: &Expr) -> bool {
    matches!(scope.owned_type(value), Some(Type::Map(_, SET)))
}

/// 要遍历的值的路径：现成的位置直接用，别的先存进隐藏变量；字典字面量按 `ty` 存。
fn source(
    scope: &dyn Scope,
    value: &Expr,
    ty: Option<Type>,
    lets: &mut Vec<Instruction>,
) -> String {
    match borrowed_place(scope, value) {
        Some(Expr::Borrow(path, _)) => path,
        place => {
            let name = fresh(scope, "from", lets);
            let ty = ty.filter(|_| matches!(value, Expr::MapLit(_)));
            let value = place.unwrap_or_else(|| value.clone());
            lets.push(Instruction::Let(name.clone(), false, ty, value));
            name
        }
    }
}

/// 集合的方法。另一边可以是任何能遍历的值，先收成集合；`a.union(b, c)` 拆成两次。
fn on_set(scope: &dyn Scope, receiver: &Expr, method: &str, args: &[Expr]) -> Rewritten {
    if method == "update" || method.ends_with("_update") {
        return Some(Err(ON_ITS_OWN.into()));
    }
    let combines = matches!(method, "union" | "intersection" | "difference");
    match args {
        [] if combines => Some(Ok(copy_of(
            borrowed_place(scope, receiver).unwrap_or_else(|| receiver.clone()),
        ))),
        [one] => {
            let set = set_of(scope, one)?;
            Some(Ok(call_on(receiver, method, vec![set])))
        }
        [first, rest @ ..] if combines => Some(Ok(rest.iter().fold(
            call_on(receiver, method, vec![first.clone()]),
            |so_far, next| Expr::Chain(Box::new(so_far), method.to_owned(), vec![next.clone()]),
        ))),
        _ => None,
    }
}

/// 运算符的一边是字典还是集合（`d.keys()` 也算集合，同 Python）；都不是时是 None。一长串
/// `a - b - c` 只看最左边那一项的类型。
fn family(scope: &dyn Scope, side: &Expr) -> Option<Type> {
    match side {
        Expr::Binary(op, left, _) if matches!(op.as_str(), "|" | "&" | "-" | "^") => {
            family(scope, left)
        }
        Expr::Binary(..) | Expr::Unary(..) | Expr::Int(_) | Expr::Float(_) => None,
        side => match (keys_of(side), scope.owned_type(side)?) {
            (Some(dict), _) => match scope.owned_type(&dict)? {
                Type::Map(key, _) => Some(Type::Map(key, SET)),
                _ => None,
            },
            (None, ty @ Type::Map(..)) => Some(ty),
            _ => None,
        },
    }
}

/// `a | b`、`d.keys() & e.keys()` 的类型，按左边的类型定，左边是字典字面量时按右边的；都不是字典、
/// 集合时是 None。
pub fn combined_type(
    op: &str,
    left: &Expr,
    ty: Option<Type>,
    right: &dyn Fn() -> Option<Type>,
) -> Option<Type> {
    if !matches!(op, "|" | "&" | "-" | "^") {
        return None;
    }
    let ty = match left {
        Expr::MapLit(_) => right().filter(|ty| matches!(ty, Type::Map(..))).or(ty),
        _ => ty,
    };
    match ty?.container()? {
        Type::List(key) if matches!(method_of(left), Some(("keys", []))) => {
            Some(Type::Map(key, SET))
        }
        ty @ Type::Map(..) => Some(ty),
        _ => None,
    }
}

/// `d.keys()` 的 d。
fn keys_of(expr: &Expr) -> Option<Expr> {
    matches!(method_of(expr), Some(("keys", []))).then(|| receiver_of(expr))
}

/// `a | b`、`a & b`、`a - b`、`a ^ b`、`a <= b`……，两边是集合；`d | e` 合并两个字典。
fn operator(scope: &dyn Scope, op: &str, left: &Expr, right: &Expr) -> Rewritten {
    let method = match op {
        "|" => "union",
        "&" => "intersection",
        "-" => "difference",
        "^" => "symmetric_difference",
        "<=" => "issubset",
        ">=" => "issuperset",
        "<" => "$within",
        ">" => "$above",
        _ => return None,
    };
    let mut sides = (family(scope, left), family(scope, right));
    // `d | {"new": []}`：字面量跟着另一边的类型。
    match (left, right) {
        (left, Expr::MapLit(_)) if !matches!(left, Expr::MapLit(_)) => {
            sides.1 = sides.0.or(sides.1);
        }
        (Expr::MapLit(_), right) if !matches!(right, Expr::MapLit(_)) => {
            sides.0 = sides.1.or(sides.0);
        }
        _ => {}
    }
    let (Some(Type::Map(_, SET)), Some(Type::Map(_, SET))) = sides else {
        let dict = |side| matches!(side, Some(Type::Map(..)));
        return match sides {
            (None, None) => None,
            (left_side, right_side) if op == "|" && dict(left_side) && left_side == right_side => {
                Some(Ok(merged(scope, left, right, left_side)))
            }
            (Some(ty), other) | (other, Some(ty)) => {
                let name = |side: Option<Type>, value: &Expr| {
                    side.or_else(|| scope.owned_type(value))
                        .map(|ty| scope.type_name(ty))
                };
                let (Some(a), Some(b)) = (name(sides.0, left), name(sides.1, right)) else {
                    return None;
                };
                let set =
                    matches!(ty, Type::Map(_, SET)) || matches!(other, Some(Type::Map(_, SET)));
                Some(Err(match set {
                    false if op == "|" => format!("type mismatch: | merges two dicts of the same type, but they are {a} and {b}"),
                    true => format!("type mismatch: {op} needs a set on both sides, but they are {a} and {b}; make a set first, such as set(xs)"),
                    false => format!("type mismatch: {op} does not work on dicts, but the two sides are {a} and {b}; use a | b to merge two dicts, or compare the keys, such as d.keys() - e.keys()"),
                }))
            }
        };
    };
    let set = |side: &Expr| keys_of(side).and_then(|dict| set_of(scope, &dict));
    // `set() | s`：空集合跟着另一边的类型。
    let left = &match left {
        Expr::MapLit(_) => {
            let name = hidden(scope, "from");
            let empty = Instruction::Let(name.clone(), false, sides.0, left.clone());
            block_value(vec![empty], variable(&name))
        }
        left => left.clone(),
    };
    let left = set(left).unwrap_or_else(|| left.clone());
    let right = set(right)
        .or_else(|| borrowed_place(scope, right))
        .unwrap_or_else(|| right.clone());
    Some(Ok(call_on(&left, method, vec![right])))
}

/// `d | e`：先放 d 的每一项，再放 e 的，后面的覆盖前面的。
fn merged(scope: &dyn Scope, left: &Expr, right: &Expr, ty: Option<Type>) -> Expr {
    let mut body = Vec::new();
    let mut lets = Vec::new();
    for side in [left, right] {
        let path = source(scope, side, ty, &mut lets);
        let (key, value) = (hidden(scope, "key"), hidden(scope, "value"));
        let copy = |name: &str| copy_of(Expr::Borrow(name.to_owned(), false));
        let pair = vec![copy(&key), copy(&value)];
        let emit = Instruction::Call(Expr::Call(EMIT.into(), pair));
        body.push(Instruction::Each(
            key,
            Some(value),
            path,
            false,
            Walk::Items,
            vec![(emit, NO_POSITION)],
        ));
    }
    let lines = lets.into_iter().chain(body);
    Expr::Collect(
        Collect::Map,
        hidden(scope, "listed"),
        lines.map(|line| (line, NO_POSITION)).collect(),
    )
}

/// 几条语句当一条用。
fn together(lines: Vec<Instruction>) -> Instruction {
    Instruction::If(
        Expr::Bool(true),
        lines.into_iter().map(|line| (line, NO_POSITION)).collect(),
        Vec::new(),
    )
}

/// 单独成行的调用：`d.setdefault(k, v)`、`d.update(e)`、`del d[k]`……
pub fn statement(scope: &dyn Scope, call: &Expr) -> Option<Result<Instruction, String>> {
    if let Expr::Chain(inner, method, args) = call {
        match rooted(scope, inner) {
            Some((_, false)) if method == PUT => return Some(Err(lost_item())),
            None if method == PUT => {
                return Some(Err("expected a variable, field or index before =".into()))
            }
            Some((_, true)) => {
                let mut lines = Vec::new();
                if method != PUT {
                    let place = root_place(scope, inner, &mut lines);
                    lines.push(Instruction::Call(call_on(&place, method, args.clone())));
                    return Some(Ok(together(lines)));
                }
                // 同 Python：先算右边。看不出类型的 `[]`、`None` 和字面量没有先后之分。
                let ready = |value: &Expr| {
                    simple(value)
                        || is_none(value)
                        || matches!(value, Expr::Array(items) if items.is_empty())
                        || matches!(value, Expr::MapLit(items) if items.is_empty())
                };
                let value = match &args[0] {
                    value if ready(value) => value.clone(),
                    value => variable(&keep(scope, "value", value.clone(), &mut lines)),
                };
                let place = root_place(scope, inner, &mut lines);
                let value = match args.get(1) {
                    Some(Expr::Text(op)) => binary(op, read(place.clone(), Type::Int), value),
                    _ => value,
                };
                lines.push(store(place, value));
                return Some(Ok(together(lines)));
            }
            _ => {}
        }
    }
    let (method, args) = method_of(call)?;
    match method {
        DELETE | CUT => return Some(deleted(scope, call, method, args)),
        "setdefault" | "update" => {}
        method if method.ends_with("_update") => {}
        _ => return None,
    }
    let receiver = receiver_of(call);
    let Type::Map(_, value) = scope.owned_type(&receiver)? else {
        return None;
    };
    match (method, args) {
        ("setdefault", [_, _]) if value != SET => Some(Ok(Instruction::Call(call_on(
            &receiver,
            "$settle",
            args.to_vec(),
        )))),
        ("update", args) => Some(updated(scope, &receiver, args)),
        (method, [other]) if value == SET => {
            let combined = call_on(
                &receiver,
                method.strip_suffix("_update")?,
                vec![other.clone()],
            );
            if matches!(combined, Expr::Chain(..)) {
                return None;
            }
            Some(Ok(store(receiver, combined)))
        }
        _ => None,
    }
}

/// `del d[k]`、`del xs[i]`、`del xs[a:b]`。
fn deleted(
    scope: &dyn Scope,
    call: &Expr,
    method: &str,
    args: &[Expr],
) -> Result<Instruction, String> {
    let receiver = receiver_of(call);
    let method = match (scope.owned_type(&receiver), method) {
        // 认不出类型：照列表写，让后面的检查报出真正的错误。
        (None | Some(Type::List(_)), DELETE) => "$pop_at",
        (Some(Type::Map(_, value)), DELETE) if value != SET => {
            return Ok(Instruction::Call(call_on(
                &receiver,
                "$drop_key",
                args.to_vec(),
            )))
        }
        (None | Some(Type::List(_)), _) => "$cut_out",
        (Some(Type::Map(_, SET)), _) => {
            return Err("type mismatch: del removes an item of a list or a key of a dict, and this is a set; write s.remove(x)".into())
        }
        (Some(Type::Record(id)), _) if tuple_fields(id).is_some() => return Err(FIXED_TUPLE.into()),
        (Some(ty), _) => return Err(format!(
            "type mismatch: del removes an item of a list or a key of a dict, but this value is {}",
            scope.type_name(ty)
        )),
    };
    Ok(Instruction::Call(call_on(&receiver, method, args.to_vec())))
}

/// `d.update(e)`、`d |= e`、`s.update(xs)`、`s |= t`：一项项放进去。
pub fn updated(
    scope: &dyn Scope,
    receiver: &Expr,
    sources: &[Expr],
) -> Result<Instruction, String> {
    let mut lines = Vec::new();
    let target = steady(scope, receiver, &mut lines);
    let set = is_set(scope, receiver);
    for value in sources {
        if matches!(value, Expr::Call(name, _) if name.starts_with("$kw:")) {
            return Err("type mismatch: update takes a dict; write d.update({\"name\": value}), or d[\"name\"] = value".into());
        }
        if set && matches!(value, Expr::MapLit(items) if items.is_empty()) {
            continue;
        }
        let same = scope.owned_type(receiver).filter(|_| !set);
        let found = match value {
            Expr::MapLit(_) if !set => same,
            value => scope.owned_type(value),
        };
        let path = source(scope, value, same, &mut lines);
        let copy = |path: String| copy_of(Expr::Borrow(path, false));
        let assign = |key: Expr, value: Expr| {
            let (path, index) = inside(&target, key);
            vec![(Instruction::AssignIndex(path, *index, value), NO_POSITION)]
        };
        let (one, other) = (hidden(scope, "one"), hidden(scope, "other"));
        lines.push(match found {
            Some(Type::Map(..) | Type::List(_) | Type::Owned) | None if set => {
                let add = Instruction::Call(call_on(&target, "add", vec![variable(&one)]));
                let body = vec![(add, NO_POSITION)];
                Instruction::Each(one, None, path, false, Walk::Each, body)
            }
            Some(Type::Map(_, value)) if value != SET => {
                let body = assign(variable(&one), copy(other.clone()));
                Instruction::Each(one, Some(other), path, false, Walk::Items, body)
            }
            // `d.update([("a", 1)])`：键值对的列表。
            Some(Type::List(item))
                if matches!(item.ty(), Type::Record(id)
                    if tuple_fields(id).is_some_and(|items| items.len() == 2)) =>
            {
                let key = Expr::Borrow(format!("{one}.0"), false);
                let body = assign(key, copy(format!("{one}.1")));
                Instruction::Each(one, None, path, false, Walk::Each, body)
            }
            None => continue,
            Some(ty) => {
                let (wanted, ty) = (
                    if set {
                        "a set, a list or a string"
                    } else {
                        "a dict or a list of pairs"
                    },
                    scope.type_name(ty),
                );
                return Err(format!(
                    "type mismatch: update takes {wanted}, but this value is {ty}"
                ));
            }
        });
    }
    Ok(together(lines))
}

/// `del` 后面的目标写成内部方法调用，等类型知道了再定（见 `statement`）。
pub fn deletion(target: Expr) -> Result<Expr, String> {
    match target {
        Expr::Index(path, index) => {
            let (outer, last) = index_steps(&path, &index);
            Ok(call_on(
                &place_at(&path, outer),
                DELETE,
                vec![last.clone()],
            ))
        }
        Expr::Method(path, method, args) if method == "slice" => {
            Ok(Expr::Method(path, CUT.into(), args))
        }
        Expr::ElementMethod(path, index, field, method, args) if method == "slice" => {
            Ok(Expr::ElementMethod(path, index, field, CUT.into(), args))
        }
        Expr::Method(_, method, _) | Expr::ElementMethod(_, _, _, method, _)
            if method == "$stride" =>
        {
            Err("cannot delete a slice with a step; keep the items you want instead, such as xs = [x for i, x in enumerate(xs) if i % 2 == 1]".into())
        }
        Expr::Variable(name) => Err(format!(
            "del removes an item, such as del d[k] or del xs[i]; {name} is released at the end of its block, so leave this line out"
        )),
        _ => Err("del removes an item, such as del d[k], del xs[i] or del xs[1:3]".into()),
    }
}
