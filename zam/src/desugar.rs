//! 要看类型才能改写的 Python 写法。解析器只看得到文字，`pair[0]` 是元组的一项还是列表的一个
//! 元素，要等类型知道了才分得清。检查器与生成器都从 `rewrite` 拿改写结果，规则只写这一份。

use crate::compiler::{auto_borrow, copied, tuple_fields, Expr, Instruction, Type};

/// 改写时要问的类型。检查器与生成器各自实现；答不上来（没有这个变量、类型不对）时是 None，
/// 由后面的检查给出报错。
pub trait Scope {
    /// 变量或字段路径（`p`、`self.items`）的类型。
    fn place_type(&self, path: &str) -> Option<Type>;
    /// `path[..].field` 的类型，字段路径可以为空。
    fn element_type(&self, path: &str, field: &str) -> Option<Type>;
    /// 表达式的类型，借用换成被借用的类型。
    fn owned_type(&self, expr: &Expr) -> Option<Type>;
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
    tuple_access(scope, expr)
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
