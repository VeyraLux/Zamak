//! 要看类型才能改写的 Python 写法。解析器只看得到文字，`pair[0]` 是元组的一项还是列表的一个
//! 元素，要等类型知道了才分得清。检查器与生成器都从 `rewrite` 拿改写结果，规则只写这一份。

use crate::compiler::{
    auto_borrow, copied, copy_of, option_inner, tuple_fields, Collect, Expr, Instruction, Type,
    EMIT, NO_POSITION, SWAP,
};

/// 改写时要问的类型。检查器与生成器各自实现；答不上来（没有这个变量、类型不对）时是 None，
/// 由后面的检查给出报错。
pub trait Scope {
    /// 变量或字段路径（`p`、`self.items`）的类型。
    fn place_type(&self, path: &str) -> Option<Type>;
    /// `path[..].field` 的类型，字段路径可以为空。
    fn element_type(&self, path: &str, field: &str) -> Option<Type>;
    /// 表达式的类型，借用换成被借用的类型。
    fn owned_type(&self, expr: &Expr) -> Option<Type>;
    /// 有没有叫这个名字的局部变量。
    fn bound(&self, name: &str) -> bool;
    /// 结构体有没有这个不带参数的方法。
    fn has_method(&self, ty: Type, method: &str) -> bool;
    /// 类型在报错里的写法。
    fn type_name(&self, ty: Type) -> String;
}

type Rewritten = Option<Result<Expr, String>>;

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

/// 路径后面接上一段字段路径（可以为空）。
fn join(path: &str, field: &str) -> String {
    match field {
        "" => path.to_owned(),
        field => format!("{path}.{field}"),
    }
}

/// 路径写成表达式：`p` 是变量，`p.a.b` 是字段。
pub fn place(path: &str) -> Expr {
    match path.split_once('.') {
        Some((root, field)) => Expr::Field(root.into(), field.into()),
        None => Expr::Variable(path.to_owned()),
    }
}

/// 检查器与生成器在看一个表达式之前先问这里：要改写时返回新的写法，不用改时是 None。
pub fn rewrite(scope: &dyn Scope, expr: &Expr) -> Rewritten {
    match expr {
        Expr::Unary('b', value) => Some(truth(scope, value)),
        Expr::Binary(op, left, right) if op == "&&" || op == "||" => {
            choice(scope, op == "||", left, right)
        }
        Expr::Method(_, method, _)
        | Expr::ElementMethod(_, _, _, method, _)
        | Expr::Chain(_, method, _)
            if method == IS_NONE || method == IS_SOME =>
        {
            compared_to_none(scope, expr)
        }
        Expr::Method(_, method, _)
        | Expr::ElementMethod(_, _, _, method, _)
        | Expr::Chain(_, method, _)
            if matches!(method.as_str(), "slice" | "$stride") =>
        {
            tuple_access(scope, expr).or_else(|| unsliced(scope, expr, method).map(Err))
        }
        _ => tuple_access(scope, expr),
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

fn binary(op: &str, left: Expr, right: Expr) -> Expr {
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
            return Err("type mismatch: an Option is not a condition, because Some(0) and None would look the same; write x is not None, or give a default first with x.unwrap_or(0)".into())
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
    if other != ty && !(ty == Type::Float && other == Type::Int) {
        if option_inner(ty) == Some(other) && or {
            return Some(Err("type mismatch: write x.unwrap_or(default) to replace None, because x or default would also replace 0 and empty values".into()));
        }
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
    let pick = |left: &Expr| {
        let test = Expr::Unary('b', Box::new(left.clone()));
        let (yes, no) = match or {
            true => (value(left), value(right)),
            false => (value(right), value(left)),
        };
        Expr::If(Box::new(test), Box::new(yes), Box::new(no))
    };
    if auto_borrow(left).is_some() || matches!(left, Expr::Int(_) | Expr::Float(_) | Expr::Text(_))
    {
        return Some(Ok(pick(left)));
    }
    let hidden = (0..)
        .map(|i| format!("$or{i}"))
        .find(|name| !scope.bound(name))
        .expect("a free name");
    // 隐藏变量用完就没了：直接移出来，不用再复制。
    let kept = Expr::Variable(hidden.clone());
    let test = Expr::Unary('b', Box::new(kept.clone()));
    let (yes, no) = match or {
        true => (kept, value(right)),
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
        (keep(first, &mut lets), keep(middle, &mut lets))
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
        _ => None,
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
    if name.starts_with('$') {
        return None;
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
    Some(if mutable || annotated {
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
    match expr {
        Expr::Variable(name) => name.clone(),
        Expr::Field(root, field) => format!("{root}.{field}"),
        Expr::Index(path, at) => format!("{path}{}", index(at)),
        Expr::IndexField(path, at, field) => format!("{path}{}.{field}", index(at)),
        _ => "it".into(),
    }
}

/// `pair[0]` 就是 `pair.0`：读、借用、在上面调方法，以及 `pairs[i][0]`、`f()[0]`。
fn tuple_access(scope: &dyn Scope, expr: &Expr) -> Rewritten {
    let tuple = |path: &str| scope.place_type(path).and_then(items);
    let at = |path: &str, items: &[Type], index: &Expr, field: &str| {
        position(items, index).map(|i| join(&join(path, &i.to_string()), field))
    };
    Some(match expr {
        Expr::Index(path, index) => at(path, &tuple(path)?, index, "").map(|path| place(&path)),
        Expr::IndexField(path, index, field) => {
            at(path, &tuple(path)?, index, field).map(|path| place(&path))
        }
        Expr::BorrowIndex(path, index, field, mutable) => {
            at(path, &tuple(path)?, index, field).map(|path| Expr::Borrow(path, *mutable))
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
                // `pair[0].upper()`、`pair[1][2]`。
                match at(path, &items, index, field) {
                    Err(error) => Err(error),
                    Ok(path) => match (method.as_str(), args.as_slice()) {
                        ("$at", [index]) => Ok(Expr::Index(path, Box::new(index.clone()))),
                        ("$put", _) => Err(FIXED_TUPLE.into()),
                        _ => Ok(Expr::Method(path, method.clone(), args.clone())),
                    },
                }
            } else {
                // `pairs[i][0]`。
                let items = items(scope.element_type(path, field)?)?;
                match (method.as_str(), args.as_slice()) {
                    ("$at", [inner]) => at(field, &items, inner, "").map(|field| {
                        let field = field.trim_start_matches('.').to_owned();
                        Expr::IndexField(path.clone(), index.clone(), field)
                    }),
                    ("$put", _) => Err(FIXED_TUPLE.into()),
                    _ => tuple_method(&items, method, args)?,
                }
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
