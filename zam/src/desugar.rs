//! 要看类型才能改写的 Python 写法。解析器只看得到文字，`pair[0]` 是元组的一项还是列表的一个
//! 元素，要等类型知道了才分得清。检查器与生成器都从 `rewrite` 拿改写结果，规则只写这一份。

use crate::compiler::{
    auto_borrow, borrowed_value, call_field, char_at, copied, copy_of, hidden_step, index_steps,
    is_string, item_type, literal_sequence, option_inner, place_at, stepped, tuple_fields, Collect,
    Expr, Instruction, Type, Walk, DIVMOD, EMIT, NO_POSITION, OPTION, SET, SORT_MODULE, STEP,
    SUM_FROM, SUM_WHOLE, SWAP,
};

/// 改写时要问的类型。检查器与生成器各自实现；答不上来（没有这个变量、类型不对）时是 None，
/// 由后面的检查给出报错。
pub trait Scope {
    /// 变量或字段路径（`p`、`self.items`）的类型。
    fn place_type(&self, path: &str) -> Option<Type>;
    /// `path[..].field` 的类型，字段路径可以为空。
    fn element_type(&self, path: &str, field: &str) -> Option<Type>;
    /// 结构体、元组的字段（可以是 `a.b`）的类型。
    fn field_type(&self, ty: Type, field: &str) -> Option<Type>;
    /// 表达式的类型，借用换成被借用的类型。
    fn owned_type(&self, expr: &Expr) -> Option<Type>;
    /// 有没有叫这个名字的局部变量。
    fn bound(&self, name: &str) -> bool;
    /// 结构体有没有这个不带参数的方法。
    fn has_method(&self, ty: Type, method: &str) -> bool;
    /// 结构体的这个方法会不会改接收者（`&mut self`）。
    fn changes(&self, ty: Type, method: &str) -> bool;
    /// Python 里改不了的值：数字、字符串、由它们组成的元组和枚举。
    fn immutable(&self, ty: Type) -> bool;
    /// 类型在报错里的写法。
    fn type_name(&self, ty: Type) -> String;
}

use crate::narrow::PAYLOAD;
use crate::{collections, math, order, sharing, strings};

/// 解析器给 zip、reversed 的每个来源套上的记号：`let $for0 = $seq(来源)`，见 `sequence`。
pub const SEQUENCE: &str = "$seq";

/// `xs.extend(ys)`、`xs += ys`，ys 是现成的列表：复制它的元素，ys 照样能用，同 Python。
pub const EXTEND: &str = "$extend";
/// `x in range(a, b, step)` 右边的范围。
pub const WITHIN: &str = "$within";

/// `$rebind(name, 是不是参数)`：参数或循环变量要在循环、分支里重新赋值，开头先换成自己的一份。
pub const REBIND: &str = "$rebind";

pub type Rewritten = Option<Result<Expr, String>>;

/// 数字、字符串这类改不了的值复制一份；按值收下的列表、字典、结构体已经是函数自己的，直接接过来。
/// 借来的列表不能复制：Python 里赋值之前两边是同一个，改了复制的那份，调用者看不到。
fn rebound(scope: &dyn Scope, name: &str, parameter: bool) -> Result<Expr, String> {
    let value = Expr::Variable(name.to_owned());
    let Some(ty) = scope.place_type(name) else {
        return Ok(value);
    };
    let owned = ty.borrowable().map_or(ty, |(owned, _)| owned);
    if scope.immutable(owned) {
        return Ok(match ty.is_reference() {
            true => copy_of(Expr::Borrow(name.to_owned(), false)),
            false => value,
        });
    }
    if !ty.is_reference() && !copied(ty) {
        return Ok(value);
    }
    Err(match parameter {
        true => format!("{name} belongs to the caller, so += and an assignment inside a block can't replace it; use another name, such as let mut new_{name} = copy({name}), or take {name} as &mut to change the caller's value"),
        false => format!("{name} belongs to what the loop walks, so += and an assignment inside a block can't replace it; use another name, such as let mut new_{name} = copy({name})"),
    })
}

/// 给元组的一项赋值。
pub const FIXED_TUPLE: &str =
    "type mismatch: a tuple cannot be changed; build a new one, such as t = (1, t[1]), or use a list";

/// 元组各项的类型；不是元组（或它的借用）时是 None。
fn items(ty: Type) -> Option<Vec<Type>> {
    match ty {
        Type::Record(id) | Type::RecordRef(id, _) => tuple_fields(id),
        _ => None,
    }
}

/// `pair[index]` 是第几项。每一项的类型可以不同，所以下标要写成数字；负数从末尾数。
fn position(items: &[Type], index: &Expr) -> Result<usize, String> {
    let Expr::Int(index) = index else {
        return Err("type mismatch: a tuple index must be a plain number such as t[0], because each item can have its own type; use a list to pick an item with a variable".into());
    };
    let count = items.len() as i64;
    let at = if *index < 0 { index + count } else { *index };
    if (0..count).contains(&at) {
        Ok(at as usize)
    } else {
        Err(format!(
            "type mismatch: tuple index {index} is out of range: the tuple has {count} items"
        ))
    }
}

/// `list(value)`：字符串的每个字符、字典的每个键、集合的每一项收成一个列表。列表和不能遍历的
/// 值是 None。
pub fn listed(scope: &dyn Scope, value: &Expr) -> Option<Expr> {
    if !matches!(scope.owned_type(value)?, Type::Owned | Type::Map(..)) {
        return None;
    }
    let (whole, one) = (hidden(scope, "whole"), hidden(scope, "one"));
    let (path, before) = match borrowed_place(scope, value) {
        Some(Expr::Borrow(path, _)) => (path, None),
        place => {
            let value = place.unwrap_or_else(|| value.clone());
            let kept = Instruction::Let(whole.clone(), false, None, value);
            (whole, Some(kept))
        }
    };
    let item = copy_of(Expr::Borrow(one.clone(), false));
    let emit = Instruction::Call(Expr::Call(EMIT.into(), vec![item]));
    let each = Instruction::Each(
        one,
        None,
        path,
        false,
        Walk::Each,
        vec![(emit, NO_POSITION)],
    );
    let body = before.into_iter().chain([each]);
    Some(Expr::Collect(
        Collect::List,
        hidden(scope, "listed"),
        body.map(|line| (line, NO_POSITION)).collect(),
    ))
}

/// zip、reversed 的来源要按下标取：列表借用（自己是临时值的直接用），其他能遍历的先收成列表。
/// `expr` 不是 `$seq(来源)` 时是 None。
pub fn sequence(scope: &dyn Scope, expr: &Expr) -> Rewritten {
    let value = match expr {
        Expr::Call(name, args) if name == SEQUENCE => args.first()?,
        _ => return None,
    };
    // 字面量的元素类型看第一项（见 `loop_list`）。
    if matches!(value, Expr::Array(_)) {
        return Some(Ok(value.clone()));
    }
    let value = match tuple_access(scope, value) {
        Some(Err(error)) => return Some(Err(error)),
        Some(Ok(value)) => value,
        None => value.clone(),
    };
    if let Some(list) = listed(scope, &value) {
        return Some(Ok(list));
    }
    Some(match scope.owned_type(&value) {
        Some(ty) if !matches!(ty, Type::List(_)) => Err(format!(
            "type mismatch: zip and reversed take lists, strings, sets, dicts and ranges, but this value is {}",
            scope.type_name(ty)
        )),
        _ => Ok(auto_borrow(&value).unwrap_or(value)),
    })
}

/// 收列表的内置函数和方法给了字符串、字典、集合时，先收成列表，同 Python：`sorted(d)`、
/// `max("hello")`、`sum(s)`、`sorted(words, key=f)`、`xs.extend("ab")`、`", ".join(names)`。
fn gathered(scope: &dyn Scope, expr: &Expr) -> Rewritten {
    let (method, args) = match expr {
        Expr::Method(_, method, args)
        | Expr::ElementMethod(_, _, _, method, args)
        | Expr::Chain(_, method, args) => (method.as_str(), args),
        // std/_sort 的函数：列表是第一个实参（`_empty` 是那个模块自己用的）。
        Expr::Call(name, args) if name.starts_with(SORT_MODULE) && !name.contains(":_") => {
            let mut args = args.clone();
            args[0] = listed(scope, args.first()?)?;
            return Some(Ok(Expr::Call(name.clone(), args)));
        }
        _ => return None,
    };
    let receiver = || match expr {
        Expr::Method(path, ..) => place(path),
        Expr::ElementMethod(path, index, field, ..) => {
            Expr::BorrowIndex(path.clone(), index.clone(), field.clone(), false)
        }
        Expr::Chain(value, ..) => (**value).clone(),
        _ => unreachable!("a method"),
    };
    match (method, args.as_slice()) {
        ("sorted" | "min" | "max" | "sum", []) | (SUM_FROM, [_]) => {
            let receiver = receiver();
            let short = method.trim_start_matches('$').split('_').next()?;
            match scope.owned_type(&receiver)? {
                // 集合自己有 sorted。
                Type::Map(_, SET) if method == "sorted" => return None,
                ty @ (Type::Int | Type::Float | Type::Bool) => {
                    return Some(Err(format!(
                        "type mismatch: {short} takes a list, a set, a dict or a string, but this value is {}",
                        scope.type_name(ty)
                    )))
                }
                _ => {}
            }
            let list = Box::new(listed(scope, &receiver)?);
            Some(Ok(Expr::Chain(list, method.to_owned(), args.clone())))
        }
        ("extend" | "join", [added]) => {
            let item = match (method, scope.owned_type(&receiver())?) {
                ("extend", Type::List(item)) => item.ty(),
                ("join", Type::Owned) => Type::Owned,
                _ => return None,
            };
            let list = listed(scope, added)?;
            let found = match scope.owned_type(added)? {
                Type::Map(key, _) => key.ty(),
                _ => Type::Owned,
            };
            if found != item {
                let (found, item) = (scope.type_name(found), scope.type_name(item));
                return Some(Err(format!(
                    "type mismatch: {method} needs {item} items, but this value gives {found} items"
                )));
            }
            Some(Ok(call_on(&receiver(), method, vec![list])))
        }
        _ => None,
    }
}

/// 路径后面接上一段字段路径（可以为空）。
fn join(path: &str, field: &str) -> String {
    match field {
        "" => path.to_owned(),
        field => format!("{path}.{field}"),
    }
}

/// 路径写成表达式：`p` 是变量，`p.a.b` 是字段。
pub fn place(path: &str) -> Expr {
    place_at(path, &[])
}

/// `rows[0][1][2]`，rows[0] 是元组时，中间的 `[1]` 是它的第 1 项：写成路径里的字段
/// （`rows.[].1`）。中间没有元组时是 None。
fn settled(scope: &dyn Scope, path: &str, index: &Expr) -> Option<Result<(String, Expr), String>> {
    if !stepped(path) {
        return None;
    }
    let (outer, last) = index_steps(path, index);
    let mut outer = outer.iter();
    let (mut found, mut kept) = (String::new(), Vec::new());
    for segment in path.split('.') {
        let mut segment = segment.to_owned();
        if segment == STEP {
            let step = outer.next()?;
            match scope.place_type(&found).and_then(items) {
                Some(items) => match position(&items, step) {
                    Ok(at) => segment = at.to_string(),
                    Err(error) => return Some(Err(error)),
                },
                None => kept.push(step.clone()),
            }
        }
        found = match found.as_str() {
            "" => segment,
            found => format!("{found}.{segment}"),
        };
    }
    if found == path {
        return None;
    }
    let index = match kept.is_empty() {
        true => last.clone(),
        false => {
            kept.push(last.clone());
            Expr::Tuple(kept)
        }
    };
    Some(Ok((found, index)))
}

/// 位置写成借用。
fn lent(place: Expr, mutable: bool) -> Expr {
    match auto_borrow(&place) {
        Some(Expr::Borrow(path, _)) => Expr::Borrow(path, mutable),
        Some(Expr::BorrowIndex(path, index, field, _)) => {
            Expr::BorrowIndex(path, index, field, mutable)
        }
        _ => unreachable!("a place"),
    }
}

/// 推导式每一轮放进结果的值里，循环外面的字符串（和由它们组成的元组、枚举）：各复制一份，不移走。
/// 能改的容器不复制：Python 里各项是同一个对象，复制了就不一样，留给所有权检查报错。
pub fn kept(scope: &dyn Scope, value: &Expr) -> Expr {
    let all = |items: &[Expr]| items.iter().map(|item| kept(scope, item)).collect();
    match value {
        Expr::Variable(name) if scope.bound(name) => match scope.place_type(name) {
            Some(ty @ (Type::Owned | Type::Record(_))) if !copied(ty) && scope.immutable(ty) => {
                copy_of(Expr::Borrow(name.clone(), false))
            }
            _ => value.clone(),
        },
        Expr::Chain(value, method, args) => {
            Expr::Chain(Box::new(kept(scope, value)), method.clone(), args.clone())
        }
        Expr::Tuple(items) => Expr::Tuple(all(items)),
        Expr::Array(items) => Expr::Array(all(items)),
        Expr::SetLit(items) => Expr::SetLit(all(items)),
        Expr::Record(name, fields) => Expr::Record(
            name.clone(),
            fields
                .iter()
                .map(|(field, value)| (field.clone(), kept(scope, value)))
                .collect(),
        ),
        _ => value.clone(),
    }
}

/// 检查器与生成器在看一个表达式之前先问这里：要改写时返回新的写法，不用改时是 None。
pub fn rewrite(scope: &dyn Scope, expr: &Expr) -> Rewritten {
    if let Some(value) = sharing::rewrite(scope, expr).or_else(|| order::rewrite(scope, expr)) {
        return Some(value);
    }
    if let Some(call) = gathered(scope, expr).or_else(|| collections::rewrite(scope, expr)) {
        return Some(call);
    }
    match expr {
        Expr::Unary('b', value) => Some(truth(scope, value)),
        Expr::Binary(op, left, right) if op == "&&" || op == "||" => {
            choice(scope, op == "||", left, right)
        }
        Expr::Binary(op, left, right) if op == "==" || op == "!=" => {
            option_equal(scope, op, left, right).map(Ok)
        }
        Expr::Binary(op, left, right)
            if op == "*" && !literal_sequence(left) && !literal_sequence(right) =>
        {
            repeated(scope, left, right)
        }
        Expr::Method(_, method, _)
        | Expr::ElementMethod(_, _, _, method, _)
        | Expr::Chain(_, method, _)
            if method == IS_NONE || method == IS_SOME =>
        {
            compared_to_none(scope, expr)
        }
        Expr::Method(_, method, _) | Expr::ElementMethod(_, _, _, method, _)
            if method == "extend" =>
        {
            tuple_access(scope, expr).or_else(|| extend_call(scope, expr))
        }
        Expr::Method(_, method, _)
        | Expr::ElementMethod(_, _, _, method, _)
        | Expr::Chain(_, method, _)
            if matches!(method.as_str(), "slice" | "$stride") =>
        {
            tuple_access(scope, expr).or_else(|| unsliced(scope, expr, method).map(Err))
        }
        Expr::Method(_, method, _)
        | Expr::ElementMethod(_, _, _, method, _)
        | Expr::Chain(_, method, _)
            if method == SUM_FROM =>
        {
            tuple_access(scope, expr).or_else(|| summed(scope, expr))
        }
        Expr::Call(name, args) => match (name.as_str(), args.as_slice()) {
            ("std/core:min" | "std/core:max", [a, b]) => extreme(scope, name, a, b),
            (DIVMOD, [a, b]) => Some(Ok(quotient(scope, a, b))),
            (REBIND, [Expr::Variable(name), Expr::Bool(parameter)]) => {
                Some(rebound(scope, name, *parameter))
            }
            _ => math::rewrite(scope, name, args),
        },
        Expr::Chain(value, method, args) if method == "$at" => {
            tuple_access(scope, expr).or_else(|| taken_item(scope, value, args).map(Ok))
        }
        Expr::Chain(value, method, _) if call_field(method).is_some() => {
            tuple_access(scope, expr).or_else(|| taken_field(scope, value, method).map(Ok))
        }
        _ => tuple_access(scope, expr).or_else(|| strings::rewrite(scope, expr)),
    }
}

/// `min(a, b)`、`max(a, b)`：整数、小数各有内建函数；字符串、元组这些用 `<` 比，相等时是前面的，
/// 同 Python。
fn extreme(scope: &dyn Scope, name: &str, a: &Expr, b: &Expr) -> Rewritten {
    let (left, right) = (scope.owned_type(a)?, scope.owned_type(b)?);
    let short = name.rsplit(':').next().unwrap_or(name);
    let call = |a, b| Some(Ok(Expr::Call(name.to_owned(), vec![a, b])));
    match (left, right) {
        (Type::Int, Type::Int) | (Type::Float, Type::Float) => return None,
        // `max(x, 0)`：和 f64 放在一起的整数字面量就是 f64。
        (Type::Int, Type::Float) if whole(a).is_some() => return call(whole(a)?, b.clone()),
        (Type::Float, Type::Int) if whole(b).is_some() => return call(a.clone(), whole(b)?),
        (Type::Int, Type::Float) | (Type::Float, Type::Int) => {
            return Some(Err(format!(
                "type mismatch: {short} got an i64 and an f64, and the result would be one or the other; make both f64, such as {short}(x, 0.0) or {short}(x, float(n))"
            )))
        }
        _ => {}
    }
    let (first, second) = (hidden(scope, "first"), hidden(scope, "second"));
    let kept = |name: &str, value: &Expr| {
        let value = borrowed_place(scope, value).unwrap_or_else(|| value.clone());
        Instruction::Let(name.into(), false, None, value)
    };
    let variable = |name: &str| Box::new(Expr::Variable(name.to_owned()));
    let op = if short == "min" { "<" } else { ">" };
    let better = Expr::Binary(op.into(), variable(&second), variable(&first));
    let copy = |name: &str| Box::new(copy_of(Expr::Borrow(name.to_owned(), false)));
    let chosen = Expr::If(Box::new(better), copy(&second), copy(&first));
    Some(Ok(block_value(
        vec![kept(&first, a), kept(&second, b)],
        chosen,
    )))
}

/// 整数字面量写成的 f64。
fn whole(expr: &Expr) -> Option<Expr> {
    match expr {
        Expr::Int(n) => Some(Expr::Float(*n as f64)),
        Expr::Unary('-', inner) => match **inner {
            Expr::Int(n) => Some(Expr::Float(-(n as f64))),
            _ => None,
        },
        _ => None,
    }
}

/// `divmod(a, b)` 就是 `(a // b, a % b)`，a 和 b 各算一次。
fn quotient(scope: &dyn Scope, a: &Expr, b: &Expr) -> Expr {
    let (first, second) = (hidden(scope, "first"), hidden(scope, "second"));
    let pair = |op| {
        let (a, b) = (first.clone(), second.clone());
        binary(op, Expr::Variable(a), Expr::Variable(b))
    };
    let items = Expr::Tuple(vec![pair("//"), pair("%")]);
    let kept =
        |name: &str, value: &Expr| Instruction::Let(name.to_owned(), false, None, value.clone());
    block_value(vec![kept(&first, a), kept(&second, b)], items)
}

/// `sum(xs, start)`。
fn summed(scope: &dyn Scope, expr: &Expr) -> Rewritten {
    let (list, start) = match expr {
        Expr::Method(path, _, args) => (place(path), args.first()?),
        Expr::ElementMethod(path, index, field, _, args) => (
            Expr::BorrowIndex(path.clone(), index.clone(), field.clone(), false),
            args.first()?,
        ),
        Expr::Chain(value, _, args) => ((**value).clone(), args.first()?),
        _ => return None,
    };
    let item = item_type(scope.owned_type(&list)?)?;
    let from = scope.owned_type(start)?;
    Some(Ok(match (item, from) {
        // 整数加起来先后都一样。
        (Type::Int | Type::Bool, Type::Int) => {
            binary("+", call_on(&list, "sum", Vec::new()), start.clone())
        }
        // `sum(prices, 0)`。
        (Type::Float, Type::Int) => {
            let start = whole(start).unwrap_or_else(|| Expr::Unary('f', Box::new(start.clone())));
            call_on(&list, SUM_WHOLE, vec![start])
        }
        (Type::Int | Type::Bool, Type::Float) => {
            return Some(Err("type mismatch: sum adds i64 items to an f64 start; write sum(float(x) for x in xs) to add them as f64".into()))
        }
        _ => return None,
    }))
}

/// 没人用的隐藏变量名。
pub fn hidden(scope: &dyn Scope, kind: &str) -> String {
    (0..)
        .map(|i| format!("${kind}{i}"))
        .find(|name| !scope.bound(name))
        .expect("a free name")
}

/// `sorted(pairs)[0]`、`load()[-1].name`：调用结果里的结构体、元组、列表。结果先存进隐藏变量，
/// 再复制那一项；数字和字符串直接用 `$at` 取。
fn taken_item(scope: &dyn Scope, value: &Expr, args: &[Expr]) -> Option<Expr> {
    let [index] = args else {
        return None;
    };
    if !compound(item_type(scope.owned_type(value)?)?) {
        return None;
    }
    let kept = hidden(scope, "got");
    let place = Expr::BorrowIndex(kept.clone(), Box::new(index.clone()), String::new(), false);
    Some(block_value(
        vec![Instruction::Let(kept, false, None, value.clone())],
        copy_of(place),
    ))
}

/// `load().items`、`made()[0].tags`：从调用结果里移出结构体、列表、字典字段，其余的照常释放。
fn taken_field(scope: &dyn Scope, value: &Expr, method: &str) -> Option<Expr> {
    let field = call_field(method)?;
    if !compound(scope.field_type(scope.owned_type(value)?, field)?) {
        return None;
    }
    let kept = hidden(scope, "got");
    Some(block_value(
        vec![Instruction::Let(kept.clone(), false, None, value.clone())],
        Expr::Field(kept, field.to_owned()),
    ))
}

/// 不是数字、字符串：结构体（含元组、枚举）、列表、字典。
fn compound(ty: Type) -> bool {
    matches!(ty, Type::Record(_) | Type::List(_) | Type::Map(..))
}

/// 变量、字段、元素写成只读借用；别的表达式是 None。
pub fn borrowed_place(scope: &dyn Scope, expr: &Expr) -> Option<Expr> {
    let placed = match tuple_access(scope, expr) {
        Some(place) => place.ok()?,
        None => expr.clone(),
    };
    match placed {
        Expr::Borrow(_, false) | Expr::BorrowIndex(_, _, _, false) => Some(placed),
        placed => auto_borrow(&placed),
    }
}

/// `xs.extend(ys)`、`xs += ys` 的 ys 是同类型的现成列表，元素又都是改不了的值（数字、字符串、
/// 由它们组成的元组）：返回 ys 的借用，复制元素，看不出和 Python 的区别。元素改得了（结构体、列表）
/// 时是 None：Python 里两个列表会共用这些元素，所以照原样按值移动，之后再用 ys 会报错。
fn shared_items(scope: &dyn Scope, list: Type, added: &Expr) -> Option<Expr> {
    let owned = list.borrowable().map_or(list, |(owned, _)| owned);
    let Type::List(elem) = owned else {
        return None;
    };
    let place = borrowed_place(scope, added)?;
    (scope.owned_type(added) == Some(owned) && scope.immutable(elem.ty())).then_some(place)
}

/// `xs += ys`（和 `xs = xs + ys`，两种写法解析出来一样）：原地加长，不重新做一个列表。
fn added_in_place(
    scope: &dyn Scope,
    instruction: &Instruction,
) -> Option<Result<Instruction, String>> {
    let (Instruction::Assign(_, value)
    | Instruction::AssignField(_, _, value)
    | Instruction::AssignIndex(_, _, value)
    | Instruction::AssignIndexField(_, _, _, value)) = instruction
    else {
        return None;
    };
    let Expr::Binary(op, left, added) = value else {
        return None;
    };
    if op != "+" && op != "|" {
        return None;
    }
    let same = |a: &Expr, b: &Expr| format!("{a:?}") == format!("{b:?}");
    let list = match (instruction, &**left) {
        (Instruction::Assign(name, _), Expr::Variable(other)) if name == other => {
            scope.place_type(name)?
        }
        (Instruction::AssignField(local, field, _), Expr::Field(other, inner))
            if local == other && field == inner =>
        {
            scope.place_type(&join(local, field))?
        }
        (Instruction::AssignIndex(path, index, _), Expr::Index(other, inner))
            if path == other && same(index, inner) =>
        {
            scope.element_type(path, "")?
        }
        (
            Instruction::AssignIndexField(path, index, field, _),
            Expr::IndexField(other, inner, name),
        ) if path == other && field == name && same(index, inner) => {
            scope.element_type(path, field)?
        }
        _ => return None,
    };
    let owned = list.borrowable().map_or(list, |(owned, _)| owned);
    // `d |= e`、`s |= t`；集合的另一边只能是集合，同 Python，别的留给 `|` 自己报错。
    if op == "|" {
        let other = scope.owned_type(added)?;
        let set = matches!(owned, Type::Map(_, SET));
        let fits = matches!(owned, Type::Map(..))
            && (other == owned || !set && matches!(other, Type::List(_)));
        return fits.then(|| collections::updated(scope, left, std::slice::from_ref(added)));
    }
    if !matches!(owned, Type::List(_)) {
        return None;
    }
    let (method, arg) = match &**added {
        Expr::Array(items) if items.len() == 1 => ("push", items[0].clone()),
        added if literal_sequence(added) => ("extend", added.clone()),
        added => match shared_items(scope, list, added) {
            Some(place) => (EXTEND, place),
            None if scope.owned_type(added) == Some(owned) => ("extend", added.clone()),
            None => return None,
        },
    };
    Some(Ok(Instruction::Call(call_on(left, method, vec![arg]))))
}

/// `xs.extend(ys)`、`rows[0].extend(ys)`：见 `shared_items`。
fn extend_call(scope: &dyn Scope, expr: &Expr) -> Rewritten {
    let (list, args) = match expr {
        Expr::Method(path, _, args) => (scope.place_type(path)?, args),
        Expr::ElementMethod(path, _, field, _, args) => (scope.element_type(path, field)?, args),
        _ => return None,
    };
    let [added] = args.as_slice() else {
        return None;
    };
    let args = vec![shared_items(scope, list, added)?];
    Some(Ok(match expr {
        Expr::ElementMethod(path, index, field, ..) => Expr::ElementMethod(
            path.clone(),
            index.clone(),
            field.clone(),
            EXTEND.into(),
            args,
        ),
        Expr::Method(path, ..) => Expr::Method(path.clone(), EXTEND.into(), args),
        _ => unreachable!("checked above"),
    }))
}

/// `"-" * 20`、`3 * s`：重复字符串，同 Python，次数小于 1 得到空串。
fn repeated(scope: &dyn Scope, left: &Expr, right: &Expr) -> Rewritten {
    let types = (scope.owned_type(left)?, scope.owned_type(right)?);
    let (text, count, times) = match types {
        (Type::Owned, times) => (left, right, times),
        (times, Type::Owned) => (right, left, times),
        _ => return None,
    };
    match times {
        Type::Int => Some(Ok(Expr::Call(
            "std/string:repeat".into(),
            vec![text.clone(), count.clone()],
        ))),
        // 结构体可以自己定义 `__mul__`、`__rmul__`。
        Type::Record(_) => None,
        times => Some(Err(format!(
            "type mismatch: * repeats a string a whole number of times, but the other side is {}",
            scope.type_name(times)
        ))),
    }
}

/// `x is None`、`x is not None`：解析器记成这两个方法，看到类型后换成 `is_none`、`is_some`。
pub const IS_NONE: &str = "$is_none";
pub const IS_SOME: &str = "$is_some";

fn compared_to_none(scope: &dyn Scope, expr: &Expr) -> Rewritten {
    let (value, method) = match expr {
        Expr::Method(path, method, _) => (place(path), method),
        Expr::ElementMethod(path, index, field, method, _) => (
            Expr::BorrowIndex(path.clone(), index.clone(), field.clone(), false),
            method,
        ),
        Expr::Chain(value, method, _) => ((**value).clone(), method),
        _ => return None,
    };
    let ty = scope.owned_type(&value)?;
    Some(if option_inner(ty).is_some() {
        let method = method.trim_start_matches('$');
        Ok(call_on(&value, method, Vec::new()))
    } else {
        Err(format!(
            "type mismatch: this value is {}, so it is never None; only an Option can be None",
            scope.type_name(ty)
        ))
    })
}

/// 在一个值上调方法：变量、字段与元素借用它，其他表达式先求值。
pub fn call_on(value: &Expr, method: &str, args: Vec<Expr>) -> Expr {
    let method = method.to_owned();
    match value {
        Expr::Variable(path) | Expr::Borrow(path, _) => Expr::Method(path.clone(), method, args),
        Expr::Field(root, field) => Expr::Method(format!("{root}.{field}"), method, args),
        Expr::Index(path, index) => {
            Expr::ElementMethod(path.clone(), index.clone(), String::new(), method, args)
        }
        Expr::IndexField(path, index, field) | Expr::BorrowIndex(path, index, field, _) => {
            Expr::ElementMethod(path.clone(), index.clone(), field.clone(), method, args)
        }
        value => Expr::Chain(Box::new(value.clone()), method, args),
    }
}

/// 切片用在不能切的值上（数字、字典）时的报错。结构体可以有自己的 slice 方法，只有带步长的不行。
fn unsliced(scope: &dyn Scope, expr: &Expr, method: &str) -> Option<String> {
    let ty = match expr {
        Expr::Method(path, _, _) => scope.place_type(path)?,
        Expr::ElementMethod(path, _, field, _, _) => scope.element_type(path, field)?,
        Expr::Chain(value, _, _) => scope.owned_type(value)?,
        _ => return None,
    };
    let ty = ty.borrowable().map_or(ty, |(owned, _)| owned);
    let fits = match ty {
        Type::Owned | Type::List(_) => true,
        Type::Record(_) => method == "slice",
        _ => false,
    };
    (!fits).then(|| {
        format!(
            "type mismatch: only strings and lists can be sliced, but this value is {}",
            scope.type_name(ty)
        )
    })
}

pub fn binary(op: &str, left: Expr, right: Expr) -> Expr {
    Expr::Binary(op.into(), Box::new(left), Box::new(right))
}

/// 条件位置上的值（`if xs:`、`while n:`、`not name`）按 Python 的规则变成真假：数字不是 0、
/// 字符串与容器不空就是真，结构体看 `__bool__`，再看 `__len__`。
fn truth(scope: &dyn Scope, value: &Expr) -> Result<Expr, String> {
    // 类型都求不出来：去掉外壳，让后面的检查报出真正的错误。
    let Some(ty) = scope.owned_type(value) else {
        return Ok(value.clone());
    };
    let filled = |length: Expr| binary(">", length, Expr::Int(0));
    Ok(match ty {
        Type::Bool => value.clone(),
        Type::Int => binary("!=", value.clone(), Expr::Int(0)),
        Type::Float => binary("!=", value.clone(), Expr::Float(0.0)),
        Type::Owned => {
            let text = auto_borrow(value).unwrap_or_else(|| value.clone());
            filled(Expr::ByteLen(Box::new(text)))
        }
        ty if ty.container().is_some() => filled(call_on(value, "len", Vec::new())),
        ty if option_inner(ty).is_some() => {
            let inner = option_inner(ty).expect("guarded");
            return filled_option(scope, value, inner);
        }
        Type::Record(_) if scope.has_method(ty, "__bool__") => {
            call_on(value, "__bool__", Vec::new())
        }
        Type::Record(_) if scope.has_method(ty, "__len__") => {
            filled(call_on(value, "__len__", Vec::new()))
        }
        Type::Unit => return Ok(value.clone()),
        ty => {
            return Err(format!(
                "type mismatch: a condition needs a bool, a number, a string or a list, but this value is {}, which is always true; compare something in it, or define __bool__",
                scope.type_name(ty)
            ))
        }
    })
}

/// 条件里的 Option：None 是假，否则看里面的值，同 Python。
fn filled_option(scope: &dyn Scope, value: &Expr, inner: Type) -> Result<Expr, String> {
    let Some(path) = path_of(value) else {
        let hidden = hidden(scope, "or");
        let kept = auto_borrow(value).unwrap_or_else(|| value.clone());
        let test = Expr::Unary('b', Box::new(Expr::Variable(hidden.clone())));
        let first = Instruction::Let(hidden, false, None, kept);
        return Ok(block_value(vec![first], test));
    };
    let some = Expr::Method(path.clone(), "is_some".into(), Vec::new());
    let plain = matches!(inner, Type::Record(_))
        && option_inner(inner).is_none()
        && !scope.has_method(inner, "__bool__")
        && !scope.has_method(inner, "__len__");
    // 没有 `__bool__`、`__len__` 的结构体总是真的。
    if plain {
        return Ok(some);
    }
    let held = truth(scope, &place(&format!("{path}.{PAYLOAD}")))?;
    Ok(binary("&&", some, held))
}

/// 变量或字段的路径，按检查器看到的写法。
fn path_of(value: &Expr) -> Option<String> {
    match value {
        Expr::Variable(path) | Expr::Borrow(path, _) => Some(path.clone()),
        Expr::Field(root, field) => Some(format!("{root}.{field}")),
        _ => None,
    }
}

/// `v == 5`，v 是 `Option[i64]`：和 `Option.Some(5)` 比，None 不等于任何值，同 Python。
fn option_equal(scope: &dyn Scope, op: &str, left: &Expr, right: &Expr) -> Option<Expr> {
    let ours = scope.owned_type(left)?;
    let theirs = scope.owned_type(right)?;
    let some = |value: &Expr, ty: Type| {
        let value = match auto_borrow(value) {
            Some(borrow) if !copied(ty) => copy_of(borrow),
            _ => value.clone(),
        };
        Expr::Variant(OPTION.into(), "Some".into(), vec![value])
    };
    if option_inner(ours) == Some(theirs) {
        return Some(binary(op, left.clone(), some(right, theirs)));
    }
    (option_inner(theirs) == Some(ours)).then(|| binary(op, some(left, ours), right.clone()))
}

/// `a or b`、`a and b` 的类型：同左边；`d.get(k) or "guest"` 是里面的值的类型。
pub fn chosen(op: &str, left: Type, right: impl Fn() -> Option<Type>) -> Type {
    let owned = |ty: Type| ty.borrowable().map_or(ty, |(owned, _)| owned);
    let left = owned(left);
    match option_inner(left).filter(|_| op == "||") {
        Some(inner) if right().is_some_and(|right| fits(inner, owned(right))) => inner,
        _ => left,
    }
}

/// `ty` 的位置能放 `found` 的值：类型相同，或者小数的位置给了整数。
fn fits(ty: Type, found: Type) -> bool {
    ty == found || ty == Type::Float && found == Type::Int
}

/// 当值用的 `a or b`、`a and b`：结果是两个值之一（`name or "guest"`）。两边都是 bool 时就是普通的
/// 逻辑运算，不改写。左边不是变量、字段这类现成的位置时，先存进隐藏变量，只求一次。
fn choice(scope: &dyn Scope, or: bool, left: &Expr, right: &Expr) -> Rewritten {
    let ty = scope.owned_type(left)?;
    let other = scope.owned_type(right);
    let word = if or { "or" } else { "and" };
    if ty == Type::Bool && other.is_none_or(|other| other == Type::Bool) {
        return None;
    }
    let other = other?;
    // `d.get(k) or "guest"`：左边为真时是里面的值。
    let held = or && option_inner(ty).is_some_and(|inner| fits(inner, other));
    let ty = option_inner(ty).filter(|_| held).unwrap_or(ty);
    if !fits(ty, other) {
        return Some(Err(format!(
            "type mismatch: {word} gives one of its two values, so both sides need the same type, but they are {} and {}; for a yes-or-no answer, wrap each side in bool(...)",
            scope.type_name(ty),
            scope.type_name(other)
        )));
    }
    // 现成的位置里不能按值复制的东西（字符串、列表）复制一份：原来的变量照样能用，同 Python。
    let value = |side: &Expr| match auto_borrow(side) {
        Some(borrow) if !copied(ty) => copy_of(borrow),
        _ => side.clone(),
    };
    // 左边的值：Option 时是它装着的那个。
    let taken = |left: &Expr| match path_of(left) {
        Some(path) if held => place(&format!("{path}.{PAYLOAD}")),
        _ => left.clone(),
    };
    let pick = |left: &Expr| {
        let test = Expr::Unary('b', Box::new(left.clone()));
        let (yes, no) = match or {
            true => (value(&taken(left)), value(right)),
            false => (value(right), value(left)),
        };
        Expr::If(Box::new(test), Box::new(yes), Box::new(no))
    };
    // 下标里有调用时先算好下标：`xs[f()] or 0` 里的 f 只调用一次。
    if let Some(place) = auto_borrow(left) {
        let mut lets = Vec::new();
        let place = order::settled(scope, &place, &mut lets);
        if !lets.is_empty() {
            return Some(Ok(block_value(lets, pick(&borrowed_value(&place)))));
        }
    }
    let ready = match held {
        true => path_of(left).is_some(),
        false => {
            auto_borrow(left).is_some()
                || matches!(left, Expr::Int(_) | Expr::Float(_) | Expr::Text(_))
        }
    };
    if ready {
        return Some(Ok(pick(left)));
    }
    let hidden = hidden(scope, "or");
    // 隐藏变量用完就没了：直接移出来，不用再复制。
    let kept = Expr::Variable(hidden.clone());
    let test = Expr::Unary('b', Box::new(kept.clone()));
    let (yes, no) = match or {
        true => (taken(&kept), value(right)),
        false => (value(right), kept),
    };
    let pick = Expr::If(Box::new(test), Box::new(yes), Box::new(no));
    Some(Ok(block_value(
        vec![Instruction::Let(hidden, false, None, left.clone())],
        pick,
    )))
}

/// 先执行几条语句再给出一个值的表达式。语句里的隐藏变量只在这里面看得见。
pub fn block_value(statements: Vec<Instruction>, value: Expr) -> Expr {
    let at = NO_POSITION;
    let mut body: Vec<_> = statements.into_iter().map(|line| (line, at)).collect();
    body.push((Instruction::Call(Expr::Call(EMIT.into(), vec![value])), at));
    Expr::Collect(Collect::Value, "$value_of".into(), body)
}

/// 解析时把条件包起来，等类型知道了再定真假；一眼看得出是 bool 的不包。`and`、`or`、`not` 的
/// 每一项各自判断：`if xs and n:`。
pub fn condition(expr: Expr) -> Expr {
    match expr {
        Expr::Binary(op, left, right) if op == "&&" || op == "||" => {
            binary(&op, condition(*left), condition(*right))
        }
        Expr::Binary(op, left, right)
            if matches!(
                op.as_str(),
                "==" | "!=" | "<" | "<=" | ">" | ">=" | "in" | "not in"
            ) =>
        {
            Expr::Binary(op, left, right)
        }
        Expr::Unary('!' | 'b', _) | Expr::Bool(_) | Expr::StringEqual(..) => expr,
        Expr::Collect(Collect::Any | Collect::All, _, _) => expr,
        expr => Expr::Unary('b', Box::new(expr)),
    }
}

/// `a < b <= c`：`a < b and b <= c`，中间的值只求一次。`simple` 判断一个值能不能放心写两遍；
/// 不能的先存进隐藏变量，名字从 `hidden` 取。
pub fn chained(
    first: Expr,
    mut rest: Vec<(String, Expr)>,
    simple: &dyn Fn(&Expr) -> bool,
    hidden: &mut dyn FnMut() -> String,
) -> Expr {
    if rest.len() < 2 {
        return match rest.pop() {
            Some((op, Expr::Call(name, mut args))) if name == WITHIN => {
                args.insert(0, first);
                let test = Expr::Call("$in_range".into(), args);
                match op == "in" {
                    true => test,
                    false => Expr::Unary('!', Box::new(test)),
                }
            }
            Some((op, right)) => binary(&op, first, right),
            None => first,
        };
    }
    let mut lets = Vec::new();
    let mut keep = |value: Expr, lets: &mut Vec<Instruction>| {
        if simple(&value) {
            return value;
        }
        let name = hidden();
        lets.push(Instruction::Let(name.clone(), false, None, value));
        Expr::Variable(name)
    };
    let (op, middle) = rest.remove(0);
    let (left, middle) = if simple(&middle) {
        (first, middle)
    } else {
        // 从左到右求值：第一个值也先存下来。
        let first = match order::untouched(&first, std::slice::from_ref(&middle)) {
            true => keep(first, &mut lets),
            false => keep(order::kept(first), &mut lets),
        };
        (first, keep(middle, &mut lets))
    };
    let test = binary(&op, left, middle.clone());
    let test = binary("&&", test, chained(middle, rest, simple, hidden));
    match lets.is_empty() {
        true => test,
        false => block_value(lets, test),
    }
}

/// 整条语句的改写。检查器与生成器处理每条语句之前都先问一遍。
pub fn statement(
    scope: &dyn Scope,
    instruction: &Instruction,
) -> Option<Result<Instruction, String>> {
    if let Some(statement) = order::statement(scope, instruction) {
        return Some(statement);
    }
    // `xs += [xs.pop()]` 改写成的方法调用，实参也可能要先求。
    let statement = rewritten(scope, instruction)?;
    Some(statement.and_then(|line| order::statement(scope, &line).unwrap_or(Ok(line))))
}

fn rewritten(scope: &dyn Scope, instruction: &Instruction) -> Option<Result<Instruction, String>> {
    match instruction {
        Instruction::Let(name, mutable, ty, expr) => {
            let value = let_value(scope, name, *mutable, ty.is_some(), expr)?;
            Some(value.map(|value| Instruction::Let(name.clone(), *mutable, *ty, value)))
        }
        // `a[i], a[j] = a[j], a[i]`，a 是定长数组：没有方法可调，写成三条赋值。
        Instruction::Call(Expr::Method(path, method, args)) if method == SWAP => {
            let (Some(Type::ArrayInt(_)), [i, j]) = (scope.place_type(path), args.as_slice())
            else {
                return None;
            };
            let at = |index: &Expr| Expr::Index(path.clone(), Box::new(index.clone()));
            let kept = "$swap".to_owned();
            let steps = [
                Instruction::Let(kept.clone(), false, None, at(i)),
                Instruction::AssignIndex(path.clone(), i.clone(), at(j)),
                Instruction::AssignIndex(path.clone(), j.clone(), Expr::Variable(kept)),
            ];
            Some(Ok(Instruction::If(
                Expr::Bool(true),
                steps.into_iter().map(|step| (step, NO_POSITION)).collect(),
                Vec::new(),
            )))
        }
        Instruction::AssignIndex(path, index, value) => match settled(scope, path, index) {
            Some(place) => Some(
                place.map(|(path, index)| Instruction::AssignIndex(path, index, value.clone())),
            ),
            None => added_in_place(scope, instruction),
        },
        Instruction::AssignIndexField(path, index, field, value) => {
            let place = Expr::IndexField(path.clone(), Box::new(index.clone()), field.clone());
            match tuple_access(scope, &place) {
                Some(place) => Some(place.map(|place| match place {
                    Expr::Field(local, field) => {
                        Instruction::AssignField(local, field, value.clone())
                    }
                    Expr::IndexField(path, index, field) => {
                        Instruction::AssignIndexField(path, *index, field, value.clone())
                    }
                    _ => unreachable!("a field"),
                })),
                None => added_in_place(scope, instruction),
            }
        }
        Instruction::Call(call) => collections::statement(scope, call),
        _ => added_in_place(scope, instruction),
    }
}

/// `let row = grid[0]`、`let items = self.items`：右边是列表、字典或结构体，搬不出来，又不是复制。
/// 不可变的局部变量当成借用（`let row = &grid[0]`）：读到的一样，借用期间也改不了 `grid`，
/// 所以和 Python 看不出区别。
fn let_value(
    scope: &dyn Scope,
    name: &str,
    mutable: bool,
    annotated: bool,
    expr: &Expr,
) -> Rewritten {
    if let Some(list) = sequence(scope, expr) {
        return Some(list);
    }
    if matches!(
        expr,
        Expr::Index(..) | Expr::IndexField(..) | Expr::BorrowIndex(..)
    ) {
        if let Some(place) = tuple_access(scope, expr) {
            return Some(place.map(|place| {
                match let_value(scope, name, mutable, annotated, &place) {
                    Some(Ok(value)) => value,
                    _ => place,
                }
            }));
        }
    }
    if (mutable || annotated) && collections::lent(scope, expr) {
        let mutable = if mutable { "mut " } else { "" };
        return Some(Err(format!(
            "borrow escape: get gives the value inside the dict, so {name} needs its own copy; write let {mutable}{name} = copy(d.get(...))"
        )));
    }
    let inner = collections::inner_borrow(scope, expr);
    if name.starts_with('$') {
        return inner.then(|| collections::rewrite(scope, expr)).flatten();
    }
    if inner {
        return Some(Err(collections::INNER_BORROW.into()));
    }
    let stays = |ty: Type| {
        let owned = ty.borrowable().map_or(ty, |(owned, _)| owned);
        matches!(owned, Type::Record(_) | Type::List(_) | Type::Map(..)) && !copied(owned)
    };
    let borrowed = match expr {
        Expr::Variable(path) => scope
            .place_type(path)
            .is_some_and(|ty| ty.is_reference() && stays(ty)),
        Expr::Field(root, field) => {
            scope.place_type(root).is_some_and(Type::is_reference)
                && scope
                    .place_type(&format!("{root}.{field}"))
                    .is_some_and(stays)
        }
        Expr::Index(path, _) => scope.element_type(path, "").is_some_and(stays),
        Expr::IndexField(path, _, field) => scope.element_type(path, field).is_some_and(stays),
        _ => false,
    };
    if !borrowed {
        return None;
    }
    // 改不了的值复制一份，同字符串。
    let fixed = scope.owned_type(expr).is_some_and(|ty| scope.immutable(ty));
    Some(if (mutable || annotated) && fixed {
        Ok(copy_of(auto_borrow(expr).expect("a place")))
    } else if mutable || annotated {
        let place = place_text(expr);
        let mutable = if mutable { "mut " } else { "" };
        Err(format!(
            "borrow escape: {place} stays where it is, so {name} needs its own copy; write let {mutable}{name} = copy({place})"
        ))
    } else {
        Ok(auto_borrow(expr).expect("a place"))
    })
}

/// 位置在报错里的写法；下标不是数字或变量时写成 `[...]`。
fn place_text(expr: &Expr) -> String {
    let index = |index: &Expr| match index {
        Expr::Int(i) => format!("[{i}]"),
        Expr::Variable(name) => format!("[{name}]"),
        _ => "[...]".into(),
    };
    let element = |path: &str, at: &Expr| {
        let (outer, last) = index_steps(path, at);
        let mut outer = outer.iter();
        let mut text = String::new();
        for segment in path.split('.') {
            match segment {
                STEP => text += &outer.next().map_or("[...]".into(), index),
                _ if text.is_empty() => text += segment,
                field => text += &format!(".{field}"),
            }
        }
        text + &index(last)
    };
    match expr {
        Expr::Variable(name) => name.clone(),
        Expr::Field(root, field) => format!("{root}.{field}"),
        Expr::Index(path, at) => element(path, at),
        Expr::IndexField(path, at, field) => format!("{}.{field}", element(path, at)),
        _ => "it".into(),
    }
}

/// `pair[0]` 就是 `pair.0`：读、借用、在上面调方法，以及 `pairs[i][0]`、`f()[0]`。
fn tuple_access(scope: &dyn Scope, expr: &Expr) -> Rewritten {
    if let Expr::Index(path, index)
    | Expr::IndexField(path, index, _)
    | Expr::BorrowIndex(path, index, _, _)
    | Expr::ElementMethod(path, index, _, _, _) = expr
    {
        if let Some(place) = settled(scope, path, index) {
            let (path, index) = match place {
                Ok((path, index)) => (path, Box::new(index)),
                Err(error) => return Some(Err(error)),
            };
            let expr = match expr.clone() {
                Expr::Index(..) => Expr::Index(path, index),
                Expr::IndexField(_, _, field) => Expr::IndexField(path, index, field),
                Expr::BorrowIndex(_, _, field, mutable) => {
                    Expr::BorrowIndex(path, index, field, mutable)
                }
                Expr::ElementMethod(_, _, field, method, args) => {
                    Expr::ElementMethod(path, index, field, method, args)
                }
                _ => unreachable!("matched above"),
            };
            return Some(tuple_access(scope, &expr).unwrap_or(Ok(expr)));
        }
    }
    // `s[i]`：第 i 个字符（与 Python 相同，负数从末尾数），是临时的字符串。
    let character = match expr {
        Expr::Index(path, index) => Some((path, index)),
        Expr::BorrowIndex(path, index, field, false) if field.is_empty() => Some((path, index)),
        _ => None,
    };
    if let Some((path, index)) = character {
        if !hidden_step(index) && scope.place_type(path).is_some_and(is_string) {
            return Some(Ok(char_at(path, index)));
        }
    }
    let tuple = |path: &str| scope.place_type(path).and_then(items);
    let at = |path: &str, items: &[Type], index: &Expr, field: &str| {
        let (outer, index) = index_steps(path, index);
        let path = position(items, index).map(|i| join(&join(path, &i.to_string()), field))?;
        Ok(place_at(&path, outer))
    };
    Some(match expr {
        Expr::Index(path, index) => at(path, &tuple(path)?, index, ""),
        Expr::IndexField(path, index, field) => at(path, &tuple(path)?, index, field),
        Expr::BorrowIndex(path, index, field, mutable) => {
            at(path, &tuple(path)?, index, field).map(|place| lent(place, *mutable))
        }
        Expr::Method(path, method, args) => {
            let items = tuple(path)?;
            tuple_method(&items, method, args)?
        }
        Expr::Chain(value, method, args)
            if matches!(method.as_str(), "$at" | "len" | "slice" | "$stride") =>
        {
            let items = items(scope.owned_type(value)?)?;
            match (method.as_str(), args.as_slice()) {
                ("$at", [index]) => position(&items, index)
                    .map(|i| Expr::Chain(value.clone(), format!("$field.{i}"), Vec::new())),
                _ => tuple_method(&items, method, args)?,
            }
        }
        Expr::ElementMethod(path, index, field, method, args) => {
            if let Some(items) = tuple(path) {
                // `pair[0].upper()`。
                at(path, &items, index, field).map(|place| call_on(&place, method, args.clone()))
            } else {
                // `len(pairs[i])`。
                tuple_method(&items(scope.element_type(path, field)?)?, method, args)?
            }
        }
        _ => return None,
    })
}

/// 元组上的 `len(t)`；元组没有别的方法，切片也不行（每一项的类型可以不同）。
fn tuple_method(items: &[Type], method: &str, args: &[Expr]) -> Rewritten {
    match method {
        "len" if args.is_empty() => Some(Ok(Expr::Int(items.len() as i64))),
        "slice" | "$stride" => Some(Err(
            "type mismatch: a tuple cannot be sliced; take the items you need, such as t[0], or use a list".into(),
        )),
        _ => None,
    }
}
