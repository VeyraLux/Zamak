use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Token {
    Word(String),
    /// 字符串字面量，内容已经是最终的文字（转义解完，花括号就是花括号）。
    Text(String),
    /// `f"..."`：`{...}` 是要插进来的值，字面的花括号写成 `{{`、`}}`。
    Format(String),
    Number(String),
    // 已去掉分隔符、确认有限的浮点字面量文本，如 `1.5`、`2e-3`。
    Float(String),
    Symbol(char),
    Newline,
    // 行首缩进变深 / 变浅一层。
    Indent,
    Dedent,
}

/// 报错里的记号写成源码里的样子。
fn shown(token: Option<&Token>) -> String {
    match token {
        Some(Token::Word(word)) => format!("`{word}`"),
        Some(Token::Text(text) | Token::Format(text)) => format!("the string \"{text}\""),
        Some(Token::Number(number) | Token::Float(number)) => format!("the number {number}"),
        Some(Token::Symbol(c)) => format!("{c:?}"),
        Some(Token::Newline) => "the end of the line".to_owned(),
        Some(Token::Indent) => "an indented line".to_owned(),
        Some(Token::Dedent) => "the end of the block".to_owned(),
        None => "the end of the file".to_owned(),
    }
}

/// 报错里的函数名写成用户调用时的样子：`std/fs:read` 是 `fs.read`，`int(text)` 改写成的
/// `std/string:parse_i64` 是 `int`，自己模块和依赖里的函数只留函数名。泛型函数的实例
/// `main:f[Record(…)]` 是 `f`：方括号里是内部的类型编号，对用户没有意义。
fn called(name: &str) -> String {
    let name = match name.find('[') {
        Some(at) if name.ends_with(']') => &name[..at],
        _ => name,
    };
    // 运算符方法的第二个重载 `__sub__#2` 对用户来说还是 `__sub__`。
    let name = name.split('#').next().unwrap_or(name);
    match name {
        "std/string:parse_i64" => "int".into(),
        "std/string:parse_f64" => "float".into(),
        // `s.split(sep, n)` 改写成的 `std/string:$split_n`。
        _ if name.starts_with("std/string:$") => {
            match crate::strings::written_as(&name["std/string:".len()..]) {
                Some(method) => format!("string.{method}"),
                None => name["std/".len()..].replace(':', "."),
            }
        }
        _ if name.starts_with("std/math:$") => {
            let helper = &name["std/math:".len()..];
            format!("math.{}", crate::math::written_as(helper).unwrap_or(helper))
        }
        // `sorted(xs, key=f)` 改写成的 `std/_sort:sorted_key`：用户写的是 sorted。
        _ if name.starts_with("std/_sort:") => {
            let helper = name.rsplit(':').next().unwrap_or(name);
            match helper.split('_').next() {
                Some(user) if !user.is_empty() => user.into(),
                _ => helper.into(),
            }
        }
        _ => match name.split_once(':') {
            Some((module, function)) => match module.strip_prefix("std/") {
                Some("core") | None => function.into(),
                Some(module) => format!("{}.{function}", module.trim_start_matches('_')),
            },
            None => name.into(),
        },
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Type {
    Owned,
    Shared,
    Mutable,
    Unit,
    Int,
    Float,
    Bool,
    Record(u64),
    // 结构体的调用帧借用 `&T` / `&mut T`。
    RecordRef(u64, bool),
    ArrayInt(usize),
    // 可增长数组 `[T]`（owned）与它的调用帧借用 `&[T]` / `&mut [T]`。
    List(Elem),
    ListRef(Elem, bool),
    // 字典 `{K: V}`（owned）与它的调用帧借用；键只能是 i64 或 string。
    Map(Elem, Elem),
    MapRef(Elem, Elem, bool),
    // 函数值 `fn(i64) -> bool`：编号指向签名表（`func_sig`）。`Func` 不捕获局部变量，可以存进
    // 变量、字段、返回；参数位置写的函数类型是 `FuncRef`，它可能是捕获了调用方局部变量的闭包，
    // 和借用一样只能调用或继续当实参传，不能存下来。
    Func(u64),
    FuncRef(u64),
}
impl Type {
    /// `[T]`、`{K: V}` 或它们的借用 → 背后的 owned 容器类型。
    pub fn container(self) -> Option<Type> {
        match self {
            Type::List(elem) | Type::ListRef(elem, _) => Some(Type::List(elem)),
            Type::Map(key, value) | Type::MapRef(key, value, _) => Some(Type::Map(key, value)),
            _ => None,
        }
    }
    pub fn is_reference(self) -> bool {
        matches!(
            self,
            Type::Shared
                | Type::Mutable
                | Type::ListRef(_, _)
                | Type::MapRef(_, _, _)
                | Type::RecordRef(_, _)
                | Type::FuncRef(_)
        )
    }
    /// 可被借用的值：（被借用的 owned 类型，本身已是借用时是否可写）。标量不可借用。
    pub fn borrowable(self) -> Option<(Type, Option<bool>)> {
        match self {
            Type::Owned => Some((Type::Owned, None)),
            Type::Shared => Some((Type::Owned, Some(false))),
            Type::Mutable => Some((Type::Owned, Some(true))),
            Type::Record(id) => Some((Type::Record(id), None)),
            Type::RecordRef(id, mutable) => Some((Type::Record(id), Some(mutable))),
            Type::List(elem) => Some((Type::List(elem), None)),
            Type::ListRef(elem, mutable) => Some((Type::List(elem), Some(mutable))),
            Type::Map(key, value) => Some((Type::Map(key, value), None)),
            Type::MapRef(key, value, mutable) => Some((Type::Map(key, value), Some(mutable))),
            _ => None,
        }
    }
}

/// 借用一个 owned 值得到的借用类型；标量没有借用。
pub fn borrow_of(ty: Type, mutable: bool) -> Option<Type> {
    Some(match ty {
        Type::Owned if mutable => Type::Mutable,
        Type::Owned => Type::Shared,
        Type::Record(id) => Type::RecordRef(id, mutable),
        Type::List(elem) => Type::ListRef(elem, mutable),
        Type::Map(key, value) => Type::MapRef(key, value, mutable),
        _ => return None,
    })
}

/// 全局 `abs`/`min`/`max` 与 Python 一样对整数和浮点数都能用：按第一个参数的类型选内建版本。
/// 检查器与代码生成共用，IR 里只记 `std/core:abs` 这个名字。
pub fn overload(name: &str, first: Option<Type>) -> &str {
    match (name, first) {
        ("std/core:abs", Some(Type::Float)) => "std/core:abs_f64",
        ("std/core:min", Some(Type::Float)) => "std/core:min_f64",
        ("std/core:max", Some(Type::Float)) => "std/core:max_f64",
        ("std/core:pow", Some(Type::Float)) => "std/core:pow_f64",
        ("std/core:round", Some(Type::Int)) => "std/core:int",
        ("std/core:round_to", Some(Type::Int)) => "std/core:round_to_i64",
        ("std/core:int", Some(Type::Float)) => "std/core:i64",
        ("std/core:int", Some(ty)) if is_text(ty) => "std/string:parse_i64",
        ("std/core:float", Some(Type::Int)) => "std/core:f64",
        ("std/core:float", Some(ty)) if is_text(ty) => "std/string:parse_f64",
        // 整数取整还是它自己，不经过 f64，大整数也不变。
        ("std/math:floor" | "std/math:ceil" | "std/math:trunc", Some(Type::Int)) => "std/core:int",
        _ => name,
    }
}
/// 算术与比较按 Python 的规则：整数与小数混用时整数先变成小数，`/` 永远得到小数
/// （`7 / 2` 是 3.5，整除写 `7 // 2`）。转换是内部的 `Unary('f', x)`。检查器与生成器共用。
pub fn promote(expr: &Expr, left: Type, right: Type) -> Option<Expr> {
    let Expr::Binary(op, a, b) = expr else {
        return None;
    };
    if !matches!(
        op.as_str(),
        "+" | "-" | "*" | "/" | "//" | "%" | "<" | "<=" | ">" | ">=" | "==" | "!="
    ) {
        return None;
    }
    let quotient = op == "/" && left == right;
    let float = |side: &Expr| match side {
        Expr::Int(n) if !quotient && n.unsigned_abs() <= 1 << 53 => Expr::Float(*n as f64),
        side => Expr::Unary('f', Box::new(side.clone())),
    };
    let (a, b) = match (left, right) {
        (Type::Int, Type::Float) => (float(a), (**b).clone()),
        (Type::Float, Type::Int) => ((**a).clone(), float(b)),
        (Type::Int, Type::Int) if quotient => (float(a), float(b)),
        _ => return None,
    };
    Some(Expr::Binary(op.clone(), Box::new(a), Box::new(b)))
}
/// 列表字面量，或者只由字面量拼成的列表（`[0] * n`、`[1] + [2]`）：元素的类型可以跟着另一边、
/// 跟着标注走，例如 `let xs: [f64] = [0] * n`。
pub fn literal_sequence(expr: &Expr) -> bool {
    match expr {
        Expr::Array(_) => true,
        Expr::Binary(op, a, b) if op == "+" => literal_sequence(a) && literal_sequence(b),
        Expr::Binary(op, a, b) if op == "*" => literal_sequence(a) || literal_sequence(b),
        _ => false,
    }
}
/// `xs + ys`、`xs * n`、`"-" * n` 的类型；两边都不是列表、也不是文本的 `*` 时是 None。两边的类型
/// 由调用处给（定不出来时是 None），右边只在要用时才算。检查器与生成器共用。
pub fn joined_type(
    op: &str,
    left: &Expr,
    right: &Expr,
    left_ty: Option<Type>,
    right_ty: &dyn Fn() -> Option<Type>,
) -> Option<Type> {
    let owned = |ty: Type| ty.borrowable().map_or(ty, |(owned, _)| owned);
    let list = |ty: Option<Type>| ty.map(owned).filter(|ty| matches!(ty, Type::List(_)));
    let left_ty = left_ty.map(owned);
    match op {
        // 类型已经知道、又不是列表（`[]` 单独看是数组）：不用往下看 left。每一层都从头看到尾，
        // `a + b + c + ...` 会越来越慢。
        "+" if left_ty.is_some_and(|ty| !matches!(ty, Type::List(_) | Type::ArrayInt(_))) => None,
        "+" => match list(left_ty) {
            Some(ty) if !literal_sequence(left) => Some(ty),
            None if !literal_sequence(left) => None,
            // 左边是字面量：右边是现成的列表时以右边为准。
            found => match list(right_ty()) {
                Some(ty) if found.is_none() || !literal_sequence(right) => Some(ty),
                _ => found,
            },
        },
        "*" => match left_ty {
            Some(Type::Owned | Type::List(_)) => left_ty,
            Some(Type::Int) | None => right_ty()
                .map(owned)
                .filter(|ty| matches!(ty, Type::Owned | Type::List(_))),
            _ => None,
        },
        _ => None,
    }
}
/// 路径里的一层下标。`c[i].items[j][k]` 是 `Index("c.[].items.[]", (i, j, k))`：外面几层写进路径，
/// 各层的下标按顺序放在一个元组里，最后一个是当前这一层的。借用检查按路径的根看，所以改的、借的
/// 都算在 `c` 上。路径里没有这一段时，下标就是它自己（元组是字典的键）。
pub const STEP: &str = "[]";
/// 路径里的 `STEP` 连同前面的点，拆路径用。
pub const DOT_STEP: &str = ".[]";

pub fn stepped(path: &str) -> bool {
    path.contains(STEP)
}
/// 拆开 `STEP` 说的元组：外面几层的下标，和当前这一层的下标。
pub fn index_steps<'e>(path: &str, index: &'e Expr) -> (&'e [Expr], &'e Expr) {
    match index {
        Expr::Tuple(items) if stepped(path) => {
            let (last, outer) = items.split_last().expect("one index for each step");
            (outer, last)
        }
        index => (&[], index),
    }
}
fn joined_steps(mut steps: Vec<Expr>) -> Box<Expr> {
    Box::new(match steps.len() {
        1 => steps.remove(0),
        _ => Expr::Tuple(steps),
    })
}
/// 在元素 `path[index].field` 上再取一层下标。
pub fn deeper(path: &str, index: Expr, field: &str, next: Expr) -> (String, Box<Expr>) {
    let mut steps = match index {
        Expr::Tuple(items) if stepped(path) => items,
        index => vec![index],
    };
    steps.push(next);
    let dot = if field.is_empty() { "" } else { "." };
    (format!("{path}.{STEP}{dot}{field}"), joined_steps(steps))
}
/// 路径写成表达式：`p` 是变量，`p.a.b` 是字段，`p.[].a` 是元素（`steps` 是各层的下标）。
pub fn place_at(path: &str, steps: &[Expr]) -> Expr {
    if let Some(at) = path.rfind(STEP) {
        let (outer, field) = (path[..at - 1].to_owned(), &path[at + STEP.len()..]);
        let index = joined_steps(steps.to_vec());
        return match field.strip_prefix('.') {
            Some(field) => Expr::IndexField(outer, index, field.to_owned()),
            None => Expr::Index(outer, index),
        };
    }
    match path.split_once('.') {
        Some((root, field)) => Expr::Field(root.into(), field.into()),
        None => Expr::Variable(path.to_owned()),
    }
}
/// `s[i]` 改写成 `string.char_at(&s, i)`。检查器与生成器共用。
pub fn char_at(path: &str, index: &Expr) -> Expr {
    let (outer, index) = index_steps(path, index);
    let text = auto_borrow(&place_at(path, outer)).expect("a place");
    Expr::Call("std/string:char_at".into(), vec![text, index.clone()])
}
/// 只读借用参数自动借用：`show(name)`、`show(p.name)`、`show(xs[i])` 等于写了 `&`。
/// 只改写变量、字段与元素；`&mut` 仍要显式写。检查器与生成器共用。
pub fn auto_borrow(expr: &Expr) -> Option<Expr> {
    Some(match expr {
        Expr::Variable(name) => Expr::Borrow(name.clone(), false),
        Expr::Field(local, field) => Expr::Borrow(format!("{local}.{field}"), false),
        Expr::Index(path, index) => {
            Expr::BorrowIndex(path.clone(), index.clone(), String::new(), false)
        }
        Expr::IndexField(path, index, field) => {
            Expr::BorrowIndex(path.clone(), index.clone(), field.clone(), false)
        }
        _ => return None,
    })
}
/// 内置 `Option[T]` 实例的类型实参 `T`；别的类型（包括模块自己声明的同名枚举）是 None。
pub fn option_inner(ty: Type) -> Option<Type> {
    let Type::Record(id) = ty else {
        return None;
    };
    let (template, args, _) = instance_of(id)?;
    (template == OPTION && args.len() == 1).then(|| args[0])
}
/// 要 `Option[T]` 的位置给了 `T` 的值（`found` 是它的类型）：改写成 `Option.Some(value)`，
/// 同 Python 的 `Optional[int]` 照收 `5`。类型完全相同时不改（`Option[Option[i64]]` 收
/// `Option[i64]` 是包一层，`Option.None` 取外层类型）；借来的值按它自己的类型看，字符串和别的
/// 改不了的值会复制一份；`Option[f64]` 收整数，同 f64 的位置。if 与 match 整体不改：期望的类型传进各个分支，
/// 由分支各自决定（它们的类型只看第一个分支，`if c: 5 else: Option.None` 整体包一层就错了）。
/// 检查器与生成器共用，两边的判断一致。
pub fn auto_some(expr: &Expr, found: impl Fn() -> Option<Type>, expected: Type) -> Option<Expr> {
    if matches!(expr, Expr::If(..) | Expr::Match(..)) {
        return None;
    }
    let inner = option_inner(expected)?;
    // 字面量按要的类型定元素：`[]`、`{}`、`[1, 2]` 放进 `Option[[f64]]`。
    let literal = match expr {
        Expr::Array(_) => matches!(inner, Type::List(_)),
        Expr::MapLit(_) => matches!(inner, Type::Map(_, value) if value != SET),
        Expr::SetLit(_) => matches!(inner, Type::Map(_, SET)),
        Expr::Tuple(_) => tuple_id(inner).is_some(),
        Expr::Lambda(..) => matches!(inner, Type::Func(_)),
        _ => false,
    };
    let fits = literal || {
        let found = found()?;
        let found = found.borrowable().map_or(found, |(owned, _)| owned);
        found == inner || (inner == Type::Float && found == Type::Int)
    };
    fits.then(|| Expr::Variant(OPTION.into(), "Some".into(), vec![expr.clone()]))
}
/// `x in xs`、`x not in xs`：改写成 `xs.contains(x)`（字符串、列表、字典都有 contains）。
/// `item_text` 为真时元素是字符串，变量、字段与元素按只读借用传。检查器与生成器共用。
pub fn membership(expr: &Expr, item_text: bool) -> Option<Expr> {
    let Expr::Binary(op, item, container) = expr else {
        return None;
    };
    let negate = match op.as_str() {
        "in" => false,
        "not in" => true,
        _ => return None,
    };
    let argument = match &**item {
        Expr::Variable(name) if item_text => Expr::Borrow(name.clone(), false),
        Expr::Field(local, field) if item_text => Expr::Borrow(format!("{local}.{field}"), false),
        Expr::Index(path, index) if item_text => {
            Expr::BorrowIndex(path.clone(), index.clone(), String::new(), false)
        }
        Expr::IndexField(path, index, field) if item_text => {
            Expr::BorrowIndex(path.clone(), index.clone(), field.clone(), false)
        }
        item => item.clone(),
    };
    // `x in [1, 2, 3]`：字面量列表不必建出来，写成 `x == 1 or x == 2 or x == 3`。
    // x 要求没有副作用（变量、字段、字面量），重复求值才与求一次相同。列表里的值也一样：Python 先
    // 求完所有的值，`x in [x, f()]` 也会调用 f。
    if let Expr::Array(values) | Expr::Tuple(values) = &**container {
        fn plain(value: &Expr) -> bool {
            match value {
                Expr::Unary('-', value) => plain(value),
                Expr::Binary(op, left, right) => {
                    matches!(op.as_str(), "+" | "-" | "*") && plain(left) && plain(right)
                }
                Expr::Variable(_)
                | Expr::Field(..)
                | Expr::Int(_)
                | Expr::Float(_)
                | Expr::Bool(_)
                | Expr::Text(_) => true,
                _ => false,
            }
        }
        if !matches!(**item, Expr::Unary(..) | Expr::Binary(..))
            && plain(item)
            && values.iter().all(plain)
        {
            let test = values
                .iter()
                .map(|value| Expr::Binary("==".into(), item.clone(), Box::new(value.clone())))
                .reduce(|a, b| Expr::Binary("||".into(), Box::new(a), Box::new(b)))
                .unwrap_or(Expr::Bool(false));
            return Some(if negate {
                Expr::Unary('!', Box::new(test))
            } else {
                test
            });
        }
    }
    let call = match &**container {
        Expr::Variable(name) => Expr::Method(name.clone(), "contains".into(), vec![argument]),
        Expr::Field(local, field) => Expr::Method(
            format!("{local}.{field}"),
            "contains".into(),
            vec![argument],
        ),
        // `x in rows[0]`、`x in items[i].tags`：同 `rows[0].contains(x)`，借用元素，不把内层容器取出来。
        Expr::Index(path, index) => Expr::ElementMethod(
            path.clone(),
            index.clone(),
            String::new(),
            "contains".into(),
            vec![argument],
        ),
        Expr::IndexField(path, index, field) => Expr::ElementMethod(
            path.clone(),
            index.clone(),
            field.clone(),
            "contains".into(),
            vec![argument],
        ),
        Expr::Tuple(values) => Expr::Chain(
            Box::new(Expr::Array(values.clone())),
            "contains".into(),
            vec![argument],
        ),
        container => Expr::Chain(
            Box::new(container.clone()),
            "contains".into(),
            vec![argument],
        ),
    };
    Some(if negate {
        Expr::Unary('!', Box::new(call))
    } else {
        call
    })
}
/// 方法调用的接收者：路径（`p`、`a.b`）、列表或字典的元素（`xs[i]`、`xs[i].f`）、调用结果。
pub enum Receiver<'a> {
    Path(&'a str, Type),
    Element(&'a str, &'a Expr, &'a str),
    Temp(&'a Expr),
}

/// 结构体或枚举里声明的方法：`Point` 里的 `fn norm(&self)` 在链接后的函数表里叫 `模块:Point.norm`。
/// 接收者不是结构体时返回 Ok(None)；是结构体但没有这个方法时报错。
/// 结构体或枚举的方法：按接收者的类型找函数表里的 `Owner.method`。泛型类型的实例
/// （`Stack[Int]`）按接收者的类型实参生成方法副本；方法自己再带类型参数时
/// （`fn map[U](&self, f: fn(T) -> U) -> Box[U]`），`U` 从 `actuals`（调用点的实参类型）推断。
/// 没有实参信息时只按接收者推断——方法自己的类型参数出现在参数类型里，推不出来时由
/// `instance` 报错。
pub fn record_method_with<'f>(
    structs: &BTreeMap<String, Struct>,
    functions: &'f BTreeMap<String, Function>,
    receiver: Type,
    method: &str,
    actuals: &[Option<Type>],
) -> Result<Option<(String, &'f Function)>, String> {
    record_method_explicit(structs, functions, receiver, method, actuals, &[])
}

/// 同 `record_method_with`，但支持在方法调用处显式指定方法自己的类型实参（`b.map[string](...)`）。
pub fn record_method_explicit<'f>(
    structs: &BTreeMap<String, Struct>,
    functions: &'f BTreeMap<String, Function>,
    receiver: Type,
    method: &str,
    actuals: &[Option<Type>],
    explicit: &[Type],
) -> Result<Option<(String, &'f Function)>, String> {
    let (Type::Record(id) | Type::RecordRef(id, _)) = receiver else {
        return Ok(None);
    };
    let Some(owner) = struct_of(id, structs).map(|(name, _)| name) else {
        return Ok(None);
    };
    // 泛型类型的实例（`Stack[Int]`）：方法声明在模板 `Stack` 里，是泛型函数，按接收者的
    // 类型实参生成副本。
    let template = instance_of(id).map(|(template, _, _)| template);
    let owner = template.as_ref().unwrap_or(owner);
    let owner_generics = structs.get(owner).map_or(0, |s| s.generics.len());
    let defined = |method: &str| functions.contains_key(&format!("{owner}.{method}"));
    let method = match method {
        // 改写过的列表方法名对结构体来说还是原来的名字。
        "$pop_at" => "pop",
        // `len(x)`、`v in x` 也认 Python 的方法名。
        "len" if !defined("len") && defined("__len__") => "__len__",
        "contains" if !defined("contains") && defined("__contains__") => "__contains__",
        method => method,
    };
    let name = format!("{owner}.{method}");
    let short = owner.rsplit(':').next().unwrap_or(owner);
    // 方法自己有类型参数（`fn add[C: Control](&self, child: &C)`）时，接收者不是泛型实例也要生成副本。
    let generic_method = functions
        .get(&name)
        .is_some_and(|function| !function.generics.is_empty());
    if (template.is_some() || generic_method) && functions.contains_key(&name) {
        if !explicit.is_empty() && functions[&name].generics.len() <= owner_generics {
            return Err(format!("{short}.{method} does not take type arguments"));
        }
        // 实参按位置跟在接收者后面（`self` 是第一项），所以补一个 `Type::Record(id)` 占位。
        let mut types = vec![Some(Type::Record(id))];
        types.extend(actuals.iter().copied());
        let name = instance_full(
            functions,
            &name,
            &types,
            &|_, _| None,
            None,
            explicit,
            owner_generics,
        )?;
        return functions
            .get(&name)
            .map(|function| Some((name.clone(), function)))
            .ok_or_else(|| format!("unknown method {short}.{method}"));
    }
    match functions.get(&name) {
        Some(function) => {
            if !explicit.is_empty() {
                return Err(format!("{short}.{method} does not take type arguments"));
            }
            Ok(Some((name, function)))
        }
        None => Err(format!(
            "unknown method {short}.{method}; declare it inside {short} as fn {method}(&self)"
        )),
    }
}

/// Python 的运算符方法：结构体定义了 `__sub__`，`a - b` 就是 `a.__sub__(b)`。定义了 `__eq__`
/// 时 `==` 调用它，`!=` 是它的反面（同 Python）；没定义时照旧逐项比较。
pub fn operator_method(op: &str) -> Option<&'static str> {
    Some(match op {
        "==" | "!=" => "__eq__",
        "+" => "__add__",
        "-" => "__sub__",
        "*" => "__mul__",
        "/" => "__truediv__",
        "//" => "__floordiv__",
        "%" => "__mod__",
        "<" => "__lt__",
        "<=" => "__le__",
        ">" => "__gt__",
        ">=" => "__ge__",
        _ => return None,
    })
}

/// `__iter__` 这类 Zamak 从来不会调用的方法名：写了也不起作用，所以报错。
fn unused_method(name: &str) -> Option<String> {
    name.strip_prefix("__")?.strip_suffix("__")?;
    let operators = ["==", "+", "-", "*", "/", "//", "%", "<", "<=", ">", ">="];
    let called = ["__neg__", "__str__", "__bool__", "__len__", "__contains__"];
    let mut methods = operators
        .iter()
        .flat_map(|op| [operator_method(op), reflected_method(op)]);
    if called.contains(&name) || methods.any(|method| method == Some(name)) {
        return None;
    }
    crate::python::no_word(name).or_else(|| {
        Some(format!(
            "Zamak has no `{name}`; nothing would call it, so give it an ordinary name and call it yourself"
        ))
    })
}

/// 左边找不到合适的方法时，Python 去右边找的方法：`2.0 * v` 是 `v.__rmul__(2.0)`；比较反过来
/// 问右边，`a < b` 是 `b.__gt__(a)`。
pub fn reflected_method(op: &str) -> Option<&'static str> {
    Some(match op {
        "==" | "!=" => "__eq__",
        "+" => "__radd__",
        "-" => "__rsub__",
        "*" => "__rmul__",
        "/" => "__rtruediv__",
        "//" => "__rfloordiv__",
        "%" => "__rmod__",
        "<" => "__gt__",
        "<=" => "__ge__",
        ">" => "__lt__",
        ">=" => "__le__",
        _ => return None,
    })
}

/// 元组或列表 `a < b` 时一项怎么比（检查器检查、生成器生成 C 共用）。规则同 Python：先用 `==` 找到
/// 第一处不同的项，再对这一项做 `<`；所以每一项都要能用这个运算符比较。
#[derive(Clone, Debug, PartialEq)]
pub enum ItemOrder {
    /// i64、f64、bool：C 里直接比。
    Scalar,
    /// string：`string_compare`。
    Text,
    /// 元组和列表：逐项比较。
    Items,
    /// 结构体的运算符方法（函数表里的名字）；`true` 时是反射的方法，两边对调：
    /// 只定义了 `__lt__` 时 `a > b` 是 `b.__lt__(a)`，同 Python。
    Method(String, bool),
}

/// 空的 `[]`、`{}`：自己看不出元素类型。
pub fn empty_literal(expr: &Expr) -> bool {
    match expr {
        Expr::Array(items) => items.is_empty(),
        Expr::MapLit(entries) => entries.is_empty(),
        _ => false,
    }
}

/// 元组类型的记录 id；不是元组时返回 None。
pub fn tuple_id(ty: Type) -> Option<u64> {
    match ty {
        Type::Record(id) if tuple_fields(id).is_some() => Some(id),
        _ => None,
    }
}

/// `<` 逐项比较的类型：元组和列表。
pub fn compared_by_items(ty: Type) -> bool {
    tuple_id(ty).is_some() || matches!(ty, Type::List(_))
}

/// 结构体自己定义的比较方法 `fn __lt__(&self, other: &Self) -> bool`（函数表里的名字）。
pub fn own_comparison(
    structs: &BTreeMap<String, Struct>,
    functions: &BTreeMap<String, Function>,
    id: u64,
    method: &str,
) -> Option<String> {
    let prefix = format!("{}.{method}", struct_of(id, structs)?.0);
    functions
        .range(prefix.clone()..)
        .take_while(|(key, _)| key.starts_with(&prefix))
        .find(|(key, function)| {
            (key.len() == prefix.len() || key[prefix.len()..].starts_with('#'))
                && function.generics.is_empty()
                && function.error.is_none()
                && function.result == Type::Bool
                && function.params.len() == 2
                && function
                    .params
                    .iter()
                    .all(|(_, ty)| *ty == Type::RecordRef(id, false))
        })
        .map(|(key, _)| key.clone())
}

/// `op`（`<`、`<=`、`>`、`>=`）怎么比较两个 `ty` 类型的值；比不了时返回 None。
pub fn item_order(
    structs: &BTreeMap<String, Struct>,
    functions: &BTreeMap<String, Function>,
    ty: Type,
    op: &str,
) -> Option<ItemOrder> {
    match ty {
        Type::Int | Type::Float | Type::Bool => Some(ItemOrder::Scalar),
        Type::Owned => Some(ItemOrder::Text),
        ty if compared_by_items(ty) => Some(ItemOrder::Items),
        Type::Record(id) => {
            let method = |method| own_comparison(structs, functions, id, method);
            if let Some(found) = method(operator_method(op)?) {
                return Some(ItemOrder::Method(found, false));
            }
            method(reflected_method(op)?).map(|found| ItemOrder::Method(found, true))
        }
        _ => None,
    }
}

/// 检查元组或列表 `ty` 的每一项（含里面的元组、列表的项）都能用 `op` 比较。报错以 `what` 开头
/// （运算符，或 `sort` 这样的方法名），说出比不了的项的位置：`.1` 是元组的一项，`[0]` 是列表的元素。
pub fn items_order(
    structs: &BTreeMap<String, Struct>,
    functions: &BTreeMap<String, Function>,
    ty: Type,
    op: &str,
    what: &str,
) -> Result<(), String> {
    fn unordered(
        structs: &BTreeMap<String, Struct>,
        functions: &BTreeMap<String, Function>,
        ty: Type,
        op: &str,
        path: &str,
    ) -> Option<(String, Type)> {
        let items = match ty {
            Type::List(elem) => vec![(format!("{path}[0]"), elem.ty())],
            ty => tuple_fields(tuple_id(ty)?)
                .unwrap_or_default()
                .into_iter()
                .enumerate()
                .map(|(index, item)| (format!("{path}.{index}"), item))
                .collect(),
        };
        items.into_iter().find_map(
            |(at, item)| match item_order(structs, functions, item, op) {
                Some(ItemOrder::Items) => unordered(structs, functions, item, op, &at),
                Some(_) => None,
                None => Some((at, item)),
            },
        )
    }
    let Some((at, item)) = unordered(structs, functions, ty, op, "") else {
        return Ok(());
    };
    let kind = items_kind(ty);
    let shown = type_text(item, structs);
    let method = operator_method(op).unwrap_or("__lt__");
    Err(if matches!(item, Type::Record(_)) {
        format!(
            "type mismatch: {what} compares {kind} item by item, and item {at} is {shown}, which has no {method}; add fn {method}(&self, other: &{shown}) -> bool to it"
        )
    } else {
        format!(
            "type mismatch: {what} compares {kind} item by item, and item {at} is {shown}, which has no order; items can be i64, f64, bool, string, tuples, lists, or structs that define {method}"
        )
    })
}

/// 报错里 `compared_by_items` 的类型叫什么。
fn items_kind(ty: Type) -> &'static str {
    if tuple_id(ty).is_some() {
        "tuples"
    } else {
        "lists"
    }
}

/// 结构体可以按右操作数的类型写几个同名的运算符方法（`fn __sub__(&self, other: &DateTime)` 和
/// `fn __sub__(&self, other: &TimeDelta)`）。第二个起在函数表里叫 `__sub__#2`、`__sub__#3`
/// （`#` 写不进源码，不会和用户的名字冲突），见 `add_methods`。
fn is_operator_dunder(method: &str) -> bool {
    ["+", "-", "*", "/", "//", "%", "<", "<=", ">", ">=", "=="]
        .iter()
        .any(|op| operator_method(op) == Some(method) || reflected_method(op) == Some(method))
}

/// `ty` 上名为 `method` 的运算符方法及各个重载：（函数表里的方法名, `other` 参数的类型）。
/// 泛型模板上的方法参数类型还没定，记成 None（按“都能接住”处理）。
fn operator_overloads(
    structs: &BTreeMap<String, Struct>,
    functions: &BTreeMap<String, Function>,
    ty: Type,
    method: &str,
) -> Vec<(String, Option<Type>)> {
    let (Type::Record(id) | Type::RecordRef(id, _)) = ty else {
        return Vec::new();
    };
    let Some(owner) = struct_of(id, structs).map(|(name, _)| name) else {
        return Vec::new();
    };
    let template = instance_of(id).map(|(template, _, _)| template);
    let owner = template.as_ref().unwrap_or(owner);
    let mut found = Vec::new();
    for k in 1.. {
        let name = if k == 1 {
            method.to_owned()
        } else {
            format!("{method}#{k}")
        };
        let Some(function) = functions.get(&format!("{owner}.{name}")) else {
            break;
        };
        let other = if function.generics.is_empty() {
            function.params.get(1).map(|(_, ty)| *ty)
        } else {
            None
        };
        found.push((name, other));
    }
    found
}

/// 运算符方法的参数类型能不能接住实际的操作数：借用与 owned 算同一种，f64 参数也接整数，
/// 字符串的各种借用都算字符串。
fn operand_fits(param: Option<Type>, actual: Option<Type>) -> bool {
    let (Some(param), Some(actual)) = (param, actual) else {
        return true;
    };
    let base = |ty: Type| ty.borrowable().map_or(ty, |(owned, _)| owned);
    match (base(param), base(actual)) {
        (Type::Float, Type::Int) => true,
        (param, actual) => param == actual,
    }
}

/// `a op b` 调用哪个运算符方法（检查器与生成器共用，两边必须选同一个）：先在左边找参数类型接得住
/// 右边的方法，再在右边找接得住左边的反射方法；都不合适时用左边（没有就用右边）的第一个，让
/// 类型检查报出具体哪里不对。返回（接收者类型, 方法名, 是否反射）；不是运算符方法时返回 None。
/// `right` 只在需要时才算，避免长表达式里重复推断类型。
pub fn operator_target(
    structs: &BTreeMap<String, Struct>,
    functions: &BTreeMap<String, Function>,
    op: &str,
    left: Option<Type>,
    right: &dyn Fn() -> Option<Type>,
) -> Option<(Type, String, bool)> {
    let forward_name = operator_method(op)?;
    let forward = left.map_or_else(Vec::new, |ty| {
        operator_overloads(structs, functions, ty, forward_name)
    });
    // 右边的类型最多算一次。
    let cell = std::cell::OnceCell::new();
    let right_ty = || *cell.get_or_init(right);
    let fits = |param: Option<Type>, actual: &dyn Fn() -> Option<Type>| {
        param.is_none() || operand_fits(param, actual())
    };
    if let Some(left_ty) = left {
        if let Some((method, _)) = forward.iter().find(|(_, other)| fits(*other, &right_ty)) {
            return Some((left_ty, method.clone(), false));
        }
    }
    let backward = match (right_ty(), reflected_method(op)) {
        (Some(ty), Some(method)) => operator_overloads(structs, functions, ty, method),
        _ => Vec::new(),
    };
    let left_ty = || left;
    if let Some((method, _)) = backward.iter().find(|(_, other)| fits(*other, &left_ty)) {
        return Some((right_ty()?, method.clone(), true));
    }
    match (left, forward.first(), backward.first()) {
        (Some(left), Some((method, _)), _) => Some((left, method.clone(), false)),
        (_, _, Some((method, _))) => Some((right_ty()?, method.clone(), true)),
        _ => None,
    }
}

/// 运算符方法的返回类型（`!=` 总是 bool）。不是运算符方法时返回 None。
pub fn operator_result(
    structs: &BTreeMap<String, Struct>,
    functions: &BTreeMap<String, Function>,
    op: &str,
    left: Option<Type>,
    right: &dyn Fn() -> Option<Type>,
) -> Option<Type> {
    let (receiver, method, _) = operator_target(structs, functions, op, left, right)?;
    let owned = receiver.borrowable().map_or(receiver, |(owned, _)| owned);
    let (_, function) = record_method_with(structs, functions, owned, &method, &[]).ok()??;
    Some(if op == "!=" {
        Type::Bool
    } else {
        function.result
    })
}

/// `a op b` 写成的方法调用（接收者是变量或字段时是 `Method`，其他是 `Chain`），检查器与生成器都按
/// 这个调用处理；反射时接收者是右边，`2.0 * v` 是 `v.__rmul__(2.0)`。不是运算符方法时返回 None。
pub fn operator_call(
    structs: &BTreeMap<String, Struct>,
    functions: &BTreeMap<String, Function>,
    op: &str,
    left_ty: Option<Type>,
    right_ty: &dyn Fn() -> Option<Type>,
    left: &Expr,
    right: &Expr,
) -> Option<Expr> {
    let (receiver_ty, method, reflected) =
        operator_target(structs, functions, op, left_ty, right_ty)?;
    let (receiver, arg) = if reflected {
        (right, left)
    } else {
        (left, right)
    };
    let call = method_call_on(
        structs,
        functions,
        &method,
        receiver_ty,
        receiver,
        vec![arg.clone()],
    )?;
    Some(if op == "!=" {
        Expr::Unary('!', Box::new(call))
    } else {
        call
    })
}

/// `-x` 的 x 是定义了 `__neg__` 的结构体时，写成方法调用 `x.__neg__()`。
pub fn negation_call(
    structs: &BTreeMap<String, Struct>,
    functions: &BTreeMap<String, Function>,
    ty: Type,
    value: &Expr,
) -> Option<Expr> {
    method_call_on(structs, functions, "__neg__", ty, value, Vec::new())
}

fn method_call_on(
    structs: &BTreeMap<String, Struct>,
    functions: &BTreeMap<String, Function>,
    method: &str,
    ty: Type,
    receiver: &Expr,
    args: Vec<Expr>,
) -> Option<Expr> {
    record_method_with(structs, functions, ty, method, &[]).ok()??;
    Some(match receiver {
        Expr::Variable(name) => Expr::Method(name.clone(), method.into(), args),
        Expr::Field(local, field) => Expr::Method(format!("{local}.{field}"), method.into(), args),
        _ => Expr::Chain(Box::new(receiver.clone()), method.into(), args),
    })
}

/// `p.m(a)` 改写成普通调用 `Owner.m(接收者, a)` 的实参：`&self`、`&mut self` 借用接收者，
/// `self` 把它移进去。检查器与生成器共用。
pub fn method_args(
    receiver: Receiver,
    callee: &Function,
    method: &str,
    args: &[Expr],
) -> Result<Vec<Expr>, String> {
    let Some(self_ty) = callee
        .params
        .first()
        .filter(|(name, _)| name == "self")
        .map(|(_, ty)| *ty)
    else {
        return Err(format!(
            "{method} has no self parameter; call it on the type, such as Point.{method}(...)"
        ));
    };
    let first = match (receiver, self_ty) {
        (Receiver::Path(path, place), Type::RecordRef(_, mutable)) => {
            if place.is_reference() && !path.contains('.') {
                Expr::Variable(path.into())
            } else {
                Expr::Borrow(path.into(), mutable)
            }
        }
        (Receiver::Path(path, _), _) => match path.split_once('.') {
            Some((root, rest)) => Expr::Field(root.into(), rest.into()),
            None => Expr::Variable(path.into()),
        },
        (Receiver::Element(path, index, field), Type::RecordRef(_, mutable)) => {
            Expr::BorrowIndex(path.into(), Box::new(index.clone()), field.into(), mutable)
        }
        // 按值复制的（数字的 Option、只有数字的结构体）直接取出来。
        (Receiver::Element(path, index, field), ty) if copied(ty) => {
            let index = Box::new(index.clone());
            match field {
                "" => Expr::Index(path.into(), index),
                field => Expr::IndexField(path.into(), index, field.into()),
            }
        }
        (Receiver::Element(path, _, _), _) => {
            return Err(format!(
                "cannot move a struct out of {path}[..]: {method} takes self by value; take it out with pop() or copy(&...) first"
            ))
        }
        (Receiver::Temp(expr), _) => expr.clone(),
    };
    let rest = bind_args(method, &callee.params, &callee.defaults, args.to_vec(), 1)?;
    Ok(std::iter::once(first).chain(rest).collect())
}

/// 全局 `copy(&x)`：深复制字符串、列表、字典、结构体与枚举。它对任何类型都成立，
/// 所以不在函数表里，检查器与生成器按名字特判。
pub const COPY: &str = "std/core:copy";

/// `copy(borrowed)`：容器上的 `.copy()` 方法改写成它（检查器与生成器的 string_call 共用）。
pub fn copy_of(borrowed: Expr) -> Expr {
    Expr::Call(COPY.into(), vec![borrowed])
}

/// 字典的键和值的类型；不是字典（集合也不算）时是 None。
pub fn map_items(ty: Type) -> Option<(Elem, Elem)> {
    match ty.container() {
        Some(Type::Map(key, value)) if value != SET => Some((key, value)),
        _ => None,
    }
}

/// 能当字典的键、能放进集合的值：数字、布尔、字符串，以及只由它们组成的元组。Python 里能哈希的
/// 内置类型就是这些；列表和结构体可以改，不能当键。
pub fn key_elem(ty: Type) -> Option<Elem> {
    fn hashable(ty: Type) -> bool {
        match ty {
            Type::Int | Type::Float | Type::Bool | Type::Owned => true,
            Type::Record(id) => {
                tuple_fields(id).is_some_and(|items| items.into_iter().all(hashable))
            }
            _ => false,
        }
    }
    let ty = ty.borrowable().map_or(ty, |(owned, _)| owned);
    elem_from(ty).filter(|_| hashable(ty))
}

const BAD_KEY: &str = "unsupported map key type; a key is a number, a boolean, a string, or a tuple of them, such as (x, y)";
const BAD_SET_ITEM: &str = "unsupported set literal; a set holds numbers, booleans, strings, and tuples of them, such as (x, y)";
const BAD_MAP_VALUE: &str =
    "unsupported map value type; expected i64, f64, bool, string, a struct, a list or a map";

/// `d.items()` 当值用（`sorted(d.items())`、`list(d.items())`）：改写成 `[(k, v) for k, v in d]`。
/// `source` 是字典的路径，或者先存进隐藏变量的表达式。检查器与生成器的 string_call 共用。
pub fn items_of(source: Result<String, Expr>, types: (Elem, Elem), at: SourcePosition) -> Expr {
    let mut body = Vec::new();
    let path = source.unwrap_or_else(|dict| {
        let hidden = "$for_items".to_owned();
        body.push((Instruction::Let(hidden.clone(), false, None, dict), at));
        hidden
    });
    let item = |name: &str, elem: Elem| match copied(elem.ty()) || elem == Elem::Str {
        true => Expr::Variable(name.into()),
        false => copy_of(Expr::Borrow(name.into(), false)),
    };
    let pair = Expr::Tuple(vec![item("$key", types.0), item("$value", types.1)]);
    let emit = Instruction::Call(Expr::Call(EMIT.into(), vec![pair]));
    body.push((
        Instruction::Each(
            "$key".into(),
            Some("$value".into()),
            path,
            false,
            Walk::Items,
            vec![(emit, at)],
        ),
        at,
    ));
    Expr::Collect(Collect::List, "$out_items".into(), body)
}

/// 按值复制、不需要释放的值：数字、布尔、函数值，以及只由它们组成的结构体与枚举（见 `note_plain`）。
pub fn copied(ty: Type) -> bool {
    match ty {
        Type::Int | Type::Float | Type::Bool | Type::Func(_) | Type::FuncRef(_) => true,
        Type::Record(id) => plain(id),
        _ => false,
    }
}

/// 纯数据的结构体与枚举：字段（枚举是各变体的载荷）都是数字、布尔、函数值或别的纯数据类型，
/// 不是 C 句柄、不是接口。它们没有要释放的东西，赋值、传参时复制一份，原来的变量照样能用，
/// 就像数字一样（界面的控件句柄、`Point(x, y)` 都是这样）。链接时按结构体表算出来。
static PLAIN: std::sync::RwLock<BTreeSet<u64>> = std::sync::RwLock::new(BTreeSet::new());

pub fn plain(id: u64) -> bool {
    PLAIN.read().expect("plain types").contains(&id)
}

/// 链接后的结构体表（编号 → 名字与声明）：生成泛型副本时按类型合成函数体要看字段（见 `derive_json`）。
type StructTable = BTreeMap<u64, (String, Struct)>;
static STRUCT_TABLE: std::sync::RwLock<StructTable> = std::sync::RwLock::new(BTreeMap::new());

/// 依赖包的模块 id（标准库以 `std/` 开头，不用登记）。这些模块里有私有字段的结构体不能经
/// JSON 派生读写（`derive_json`），否则 `json.decode` 能伪造 `ui.Label` 的指针；项目自己
/// 模块里的结构体（如 MongoDB 的 `_id`）照常。
static LIBRARY_MODULES: std::sync::RwLock<BTreeSet<String>> =
    std::sync::RwLock::new(BTreeSet::new());

/// 链接前由 project.rs 登记依赖包的模块。
pub fn remember_library_modules(modules: BTreeSet<String>) {
    *LIBRARY_MODULES.write().expect("library modules") = modules;
}

fn library_module(module: &str) -> bool {
    module.starts_with("std/")
        || LIBRARY_MODULES
            .read()
            .expect("library modules")
            .contains(module)
}

/// 按链接后的结构体表重新算纯数据类型（取不动点：字段是结构体时要先知道它是不是纯数据）。
pub fn note_plain(structs: &BTreeMap<String, Struct>) {
    *STRUCT_TABLE.write().expect("struct table") = structs
        .iter()
        .map(|(name, structure)| (record_id(name), (name.clone(), structure.clone())))
        .collect();
    let mut found: BTreeSet<u64> = BTreeSet::new();
    loop {
        let before = found.len();
        for (name, structure) in structs {
            let id = record_id(name);
            if found.contains(&id)
                || !structure.generics.is_empty()
                || structure.handle.is_some()
                || structure.interface
            {
                continue;
            }
            // 枚举的载荷也在 fields 里（variants 只记各变体在其中的位置）。
            let fields = structure.fields.iter().map(|(_, ty)| *ty);
            let simple = |ty: Type| match ty {
                Type::Int | Type::Float | Type::Bool | Type::Func(_) => true,
                Type::Record(other) => found.contains(&other),
                _ => false,
            };
            if fields.clone().all(simple) {
                found.insert(id);
            }
        }
        if found.len() == before {
            break;
        }
    }
    *PLAIN.write().expect("plain types") = found;
}

/// 闭包看见的外层局部变量：owned 的值变成借用，数字、布尔与函数照旧（读写的都是外层变量本身）。
/// `mutable` 是外层变量能不能写（`let mut`，或本身是 `&mut` 借用）：能写时视图是可变借用。
pub fn captured_view(ty: Type, mutable: bool) -> Result<Type, String> {
    Ok(match ty {
        Type::Owned => borrow_of(ty, mutable).expect("strings can be borrowed"),
        Type::Shared | Type::Mutable => ty,
        Type::Record(id) => Type::RecordRef(id, mutable),
        Type::List(elem) => Type::ListRef(elem, mutable),
        Type::Map(key, value) => Type::MapRef(key, value, mutable),
        Type::RecordRef(..) | Type::ListRef(..) | Type::MapRef(..) => ty,
        Type::ArrayInt(_) => {
            return Err("fixed arrays cannot be used inside an anonymous fn; use a list".into())
        }
        other => other,
    })
}

/// 表达式里用到的局部名（路径的根）。闭包据此找出它捕获了哪些外层变量。
pub fn expr_roots(expr: &Expr, out: &mut BTreeSet<String>) {
    let root = |path: &str| path.split('.').next().unwrap_or(path).to_owned();
    match expr {
        Expr::Variable(name) | Expr::Borrow(name, _) => {
            out.insert(root(name));
        }
        Expr::Formatted(inner, _) => expr_roots(inner, out),
        Expr::Field(base, _) => {
            out.insert(root(base));
        }
        Expr::Index(path, index) | Expr::IndexField(path, index, _) => {
            out.insert(root(path));
            expr_roots(index, out);
        }
        Expr::BorrowIndex(path, index, _, _) => {
            out.insert(root(path));
            expr_roots(index, out);
        }
        Expr::Method(path, _, args) | Expr::Apply(path, args) => {
            out.insert(root(path));
            args.iter().for_each(|arg| expr_roots(arg, out));
        }
        Expr::Invoke(callee, args) => {
            expr_roots(callee, out);
            args.iter().for_each(|arg| expr_roots(arg, out));
        }
        Expr::WithTypes(_, inner) => expr_roots(inner, out),
        Expr::ElementMethod(path, index, _, _, args) => {
            out.insert(root(path));
            expr_roots(index, out);
            args.iter().for_each(|arg| expr_roots(arg, out));
        }
        Expr::Chain(inner, _, args) => {
            expr_roots(inner, out);
            args.iter().for_each(|arg| expr_roots(arg, out));
        }
        Expr::Call(_, args)
        | Expr::Variant(_, _, args)
        | Expr::Array(args)
        | Expr::Tuple(args)
        | Expr::Format(args) => args.iter().for_each(|arg| expr_roots(arg, out)),
        Expr::Record(_, fields) => fields.iter().for_each(|(_, v)| expr_roots(v, out)),
        Expr::MapLit(entries) => entries.iter().for_each(|(k, v)| {
            expr_roots(k, out);
            expr_roots(v, out);
        }),
        Expr::SetLit(items) => items.iter().for_each(|item| expr_roots(item, out)),
        Expr::Unary(_, inner) | Expr::Try(inner) | Expr::ByteLen(inner) | Expr::CharLen(inner) => {
            expr_roots(inner, out)
        }
        Expr::Catch(inner, _, body) => {
            expr_roots(inner, out);
            block_roots(body, out);
        }
        Expr::Binary(_, a, b) | Expr::StringEqual(a, b) => {
            expr_roots(a, out);
            expr_roots(b, out);
        }
        Expr::If(c, a, b) => {
            expr_roots(c, out);
            expr_roots(a, out);
            expr_roots(b, out);
        }
        Expr::Match(scrutinee, arms) => {
            expr_roots(scrutinee, out);
            arms.iter().for_each(|(_, v)| expr_roots(v, out));
        }
        Expr::Lambda(_, _, body) | Expr::Collect(_, _, body) => block_roots(body, out),
        Expr::Text(_) | Expr::Int(_) | Expr::Float(_) | Expr::Bool(_) | Expr::FnRef(_) => {}
    }
}

/// `for x in [a, b]:` 生成的隐藏变量：值是非空的列表字面量时返回第一项（按它定元素类型）。
pub fn loop_list<'e>(local: &str, expr: &'e Expr) -> Option<&'e Expr> {
    match expr {
        Expr::Array(items) if local.starts_with("$for") => items.first(),
        _ => None,
    }
}

/// 字符串值上的方法：`s.upper()` 就是 `string.upper(&s)`——std/string 里同名、第一个参数是
/// `&string` 的函数；`s.len()` 是字节数，`s.char_len()` 按字符计。`receiver` 是借用接收者的
/// 表达式（变量写成 `&s`，调用结果原样作临时值）。不是字符串方法时返回 None。检查器与生成器共用。
/// Python 的字符串方法名对应的 std/string 函数：`s.strip()` 是 trim，`s.startswith(p)` 是
/// starts_with，`ljust`/`rjust` 补空格。检查器、生成器与“用到哪些函数”的收集共用。
/// `f().name` 记成 `Chain(f(), "$field.name", [])`：返回字段名。
pub fn call_field(method: &str) -> Option<&str> {
    method.strip_prefix("$field.")
}

pub fn string_alias(method: &str) -> &str {
    match method {
        // `f()[i]`：调用结果是字符串时取第 i 个字符。
        "$at" => "char_at",
        "strip" => "trim",
        "startswith" => "starts_with",
        "endswith" => "ends_with",
        "casefold" => "lower",
        "isdecimal" | "isnumeric" => "isdigit",
        "ljust" => "pad_right",
        "rjust" => "pad_left",
        method => method,
    }
}
/// 字符串方法 `s.m(..)` 对应的 std/string 函数名。按实参个数选版本：`s.find(sub, start)` 是
/// find_from，`s.ljust(width, fill)`、`rjust`、`center` 是带填充字符的 `_with` 版本，
/// `s.split()` 不带分隔符时同 Python 按连续空白切分，就是 words。
/// 检查器与生成器（收集要带上的 C 实现）共用。
pub fn string_function(method: &str, argc: usize) -> String {
    let base = string_alias(method);
    match (base, argc) {
        ("find", 2) => "std/string:find_from".to_owned(),
        ("split", 0) => "std/string:words".to_owned(),
        ("pad_left" | "pad_right" | "center", 2) => format!("std/string:{base}_with"),
        _ => format!("std/string:{base}"),
    }
}

pub fn string_method(
    functions: &BTreeMap<String, Function>,
    receiver: Expr,
    method: &str,
    args: &[Expr],
) -> Option<Expr> {
    match method {
        "byte_len" if args.is_empty() => return Some(Expr::ByteLen(Box::new(receiver))),
        "len" if args.is_empty() => return Some(Expr::CharLen(Box::new(receiver))),
        "char_len" if args.is_empty() => return Some(Expr::CharLen(Box::new(receiver))),
        "join" if args.len() == 1 => {
            return Some(Expr::Call(
                "std/string:join".into(),
                vec![args[0].clone(), receiver],
            ))
        }
        _ => {}
    }
    let name = string_function(method, args.len());
    let function = functions.get(&name)?;
    if function.params.first().map(|(_, ty)| *ty) != Some(Type::Shared) {
        return None;
    }
    Some(Expr::Call(
        name,
        std::iter::once(receiver)
            .chain(args.iter().cloned())
            .collect(),
    ))
}

/// bytes 上的方法：std/bytes 里第一个参数是 `&bytes` 的同名函数（`b.decode()`、`b.hex()`）。
/// 列表自己的方法（len、push、slice……）优先，这里返回 None。
pub fn bytes_method(
    functions: &BTreeMap<String, Function>,
    receiver: Expr,
    method: &str,
    args: &[Expr],
) -> Option<Expr> {
    if method_signature(Type::List(Elem::Byte), method).is_some() {
        return None;
    }
    let name = format!("std/bytes:{method}");
    let function = functions.get(&name)?;
    if function.params.first().map(|(_, ty)| *ty) != Some(Type::ListRef(Elem::Byte, false)) {
        return None;
    }
    Some(Expr::Call(
        name,
        std::iter::once(receiver)
            .chain(args.iter().cloned())
            .collect(),
    ))
}

/// 集合是值为占位的字典：`{i64}` 就是 `Map(Int, SET)`。用户写不出值为 byte 的字典，
/// 所以这个组合只代表集合；哈希、遍历、比较、复制都沿用字典。
pub const SET: Elem = Elem::Byte;

/// `{K}`（owned 或借用）。
pub fn is_set(ty: Type) -> bool {
    matches!(ty, Type::Map(_, SET) | Type::MapRef(_, SET, _))
}

/// `bytes`（owned 或借用）。
pub fn is_bytes(ty: Type) -> bool {
    matches!(ty, Type::List(Elem::Byte) | Type::ListRef(Elem::Byte, _))
}

/// Option 没判断就当里面的值用了。`path` 是变量或字段的写法，没有名字时是 None。
fn maybe_none(path: Option<String>) -> String {
    match path.filter(|path| !path.contains('$')) {
        Some(v) => format!("type mismatch: {v} may be None here; check it first with if {v} is not None:, or write {v}.unwrap_or(default)"),
        None => "type mismatch: this value may be None; store it with let v = ..., then check it with if v is not None:, or add .unwrap_or(default)".into(),
    }
}

/// 字符串类型（owned 或借用）。
pub fn is_string(ty: Type) -> bool {
    matches!(ty, Type::Owned | Type::Shared | Type::Mutable)
}

/// 能接住临时值的只读借用类型：返回被借用的 owned 类型。
pub fn temporary_borrow(expected: Type) -> Option<Type> {
    match expected {
        Type::Shared
        | Type::ListRef(_, false)
        | Type::MapRef(_, _, false)
        | Type::RecordRef(_, false) => expected.borrowable().map(|(owned, _)| owned),
        _ => None,
    }
}

/// 借出去的元组字面量里，这一项是不是只借用：变量、字段、元素和里层的元组不移走；数字按值，
/// 其他的（调用结果、`Option.None`）本来就是临时值。检查器与生成器共用，`ty` 是各自的类型查询。
pub fn lent_item(item: &Expr, field: Type, ty: impl Fn(&Expr) -> Option<Type>) -> bool {
    if copied(field) {
        return false;
    }
    match item {
        Expr::Tuple(_) => tuple_id(field).is_some(),
        Expr::Borrow(..) | Expr::BorrowIndex(..) => true,
        _ => {
            auto_borrow(item).is_some()
                && ty(item)
                    .is_some_and(|ty| ty.borrowable().map_or(ty, |(owned, _)| owned) == field)
        }
    }
}

fn tuple_size(fields: &[Type], items: &[Expr]) -> Result<(), String> {
    if fields.len() == items.len() {
        return Ok(());
    }
    Err(format!(
        "type mismatch: expected a tuple of {} items, found {}",
        fields.len(),
        items.len()
    ))
}

/// 求值得到新值的表达式（不是变量、字段、元素这些已有的位置）。
pub fn produces_value(expr: &Expr) -> bool {
    matches!(
        expr,
        Expr::Call(..)
            | Expr::Try(..)
            | Expr::Chain(..)
            | Expr::Method(..)
            | Expr::ElementMethod(..)
            | Expr::Apply(..)
            | Expr::Invoke(..)
            | Expr::WithTypes(..)
            | Expr::Binary(..)
            | Expr::If(..)
            | Expr::Match(..)
            | Expr::Record(..)
            | Expr::Variant(..)
            | Expr::Tuple(..)
            | Expr::MapLit(..)
            | Expr::SetLit(..)
            | Expr::Collect(..)
    )
}

/// 匿名函数体里的那个表达式（打印语句打印的值，或函数体本身）；函数内部用 `fn name(...):` 定义的
/// 函数体是完整的代码块（尾部的值已经改写成 return），这时是 None。
pub fn lambda_body(body: &Block) -> Option<&Expr> {
    match body.as_slice() {
        [(Instruction::Print(expr) | Instruction::Call(expr), _)] => Some(expr),
        _ => None,
    }
}

/// 代码块里用到的局部名（路径的根），包括赋值、遍历的目标。
pub fn block_roots(block: &Block, out: &mut BTreeSet<String>) {
    let root = |path: &str| path.split('.').next().unwrap_or(path).to_owned();
    for (instruction, _) in block {
        match instruction {
            Instruction::Let(_, _, _, value)
            | Instruction::Print(value)
            | Instruction::Call(value)
            | Instruction::Fail(value)
            | Instruction::Unpack(_, _, value)
            | Instruction::Return(Some(value)) => expr_roots(value, out),
            Instruction::Return(None) | Instruction::Break | Instruction::Continue => {}
            Instruction::Assign(name, value)
            | Instruction::Rebind(name, value)
            | Instruction::AssignField(name, _, value) => {
                out.insert(root(name));
                expr_roots(value, out);
            }
            Instruction::AssignIndex(name, index, value)
            | Instruction::AssignIndexField(name, index, _, value) => {
                out.insert(root(name));
                expr_roots(index, out);
                expr_roots(value, out);
            }
            Instruction::If(condition, yes, no) => {
                expr_roots(condition, out);
                block_roots(yes, out);
                block_roots(no, out);
            }
            Instruction::While(condition, body) => {
                expr_roots(condition, out);
                block_roots(body, out);
            }
            Instruction::For(_, start, end, body) => {
                expr_roots(start, out);
                expr_roots(end, out);
                block_roots(body, out);
            }
            Instruction::Each(_, _, path, _, _, body) => {
                out.insert(root(path));
                block_roots(body, out);
            }
            Instruction::Match(scrutinee, arms) => {
                expr_roots(scrutinee, out);
                for (_, body) in arms {
                    block_roots(body, out);
                }
            }
        }
    }
}

/// 匿名函数体是打印语句：没有返回值。
pub fn lambda_prints(body: &Block) -> bool {
    matches!(body[0].0, Instruction::Print(_))
}

/// 结构体字段里存的函数：`p.on_click(x)` 调用它。不是函数字段时返回 None。
pub fn field_function(
    structs: &BTreeMap<String, Struct>,
    receiver: Type,
    field: &str,
) -> Option<u64> {
    let (Type::Record(id) | Type::RecordRef(id, _)) = receiver else {
        return None;
    };
    let structure = struct_of(id, structs)?.1;
    match structure.fields.iter().find(|(name, _)| name == field)?.1 {
        Type::Func(func) => Some(func),
        _ => None,
    }
}

/// 结构体（含枚举）、列表与字典：有按类型生成的复制、相等与显示函数。
pub fn compound(ty: Type) -> bool {
    matches!(ty, Type::Record(_) | Type::List(_) | Type::Map(_, _))
}

/// 调用后程序就结束、不再返回的函数：代码块写到它就算走完，不用再补 `return`。
pub fn terminates(expr: &Expr) -> bool {
    matches!(expr, Expr::Call(name, _) if name == "std/env:exit")
}

/// `for` 遍历容器时各个名字的（类型, 能否直接赋值）。`&mut` 时元素可改：字符串与结构体元素是
/// `&mut` 借用，整数、浮点、布尔元素是可赋值的别名（写它就是写元素）。检查器与生成器共用。
pub fn each_bindings(
    container: Type,
    pair: bool,
    mutable: bool,
    walk: Walk,
) -> Result<Vec<(Type, bool)>, String> {
    if walk == Walk::Enumerate {
        let mut item = each_bindings(container, false, mutable, Walk::Each)?;
        item.insert(0, (Type::Int, false));
        return Ok(item);
    }
    let item = |elem: Elem| match (elem, mutable) {
        (Elem::Str, true) => (Type::Mutable, false),
        (Elem::Record(id), true) => (Type::RecordRef(id, true), false),
        (Elem::Nested(id), true) => (
            borrow_of(nested(id), true).expect("containers can be borrowed"),
            false,
        ),
        (_, true) => (elem.ty(), true),
        _ => (elem.item(), false),
    };
    if mutable && container == Type::List(Elem::Byte) {
        return Err(
            "for x in &mut over bytes is not supported; assign b[i] = v in a for i in range(len(b)) loop"
                .into(),
        );
    }
    // 二元组拆成两个名字，同 Python。
    let split = |fields: Vec<Type>| match fields.len() {
        2 => Ok(fields
            .into_iter()
            .map(|ty| (borrow_of(ty, false).unwrap_or(ty), false))
            .collect()),
        count => Err(format!(
            "type mismatch: each item is a tuple of {count} values, but the loop has 2 variables"
        )),
    };
    Ok(match (container, pair) {
        (Type::List(elem), false) => vec![item(elem)],
        (Type::List(Elem::Record(id)), true) if tuple_fields(id).is_some() => {
            let names = split(tuple_fields(id).expect("guarded"))?;
            if mutable {
                return Err("type mismatch: a loop over &mut cannot split tuples; write for p in &mut pairs and change p.0".into());
            }
            names
        }
        // `for r, c in cells`：键是元组时拆开的是键；`d.items()` 才是键和值。
        (Type::Map(key, _), true) if splits_keys(key, mutable, walk) => {
            split(tuple_id(key.ty()).and_then(tuple_fields).expect("a tuple key"))?
        }
        (Type::List(_), true) => {
            return Err("type mismatch: a list gives one value at a time, so it cannot fill two loop variables; for an index, write for i, x in enumerate(xs)".into())
        }
        (Type::Map(..), false) if mutable => {
            return Err(
                "for k in &mut m cannot change keys; write for k, v in &mut m to change the values"
                    .into(),
            )
        }
        (Type::Map(_, SET), true) => return Err("a set has no values; write for x in s".into()),
        // Python 走的是键，两个名字会去拆键；要值就写出来。
        (Type::Map(..), true) if !mutable && walk == Walk::Each => {
            return Err("type mismatch: a dict gives its keys, one at a time, so it cannot fill two loop variables; for the values too, write for k, v in d.items()".into())
        }
        (Type::Map(key, _), false) => vec![(key.item(), false)],
        (Type::Map(key, value), true) => vec![(key.item(), false), item(value)],
        _ => unreachable!("container type"),
    })
}

/// 两个循环变量走字典或集合时，拆开的是不是键（键是元组，而且没有写 `.items()`）。
pub fn splits_keys(key: Elem, mutable: bool, walk: Walk) -> bool {
    matches!(key, Elem::Record(_)) && !mutable && walk == Walk::Each
}

/// 容器方法的签名：(是否独占借用接收者, 参数类型, 结果类型)。检查器与代码生成共用。
pub fn method_signature(receiver: Type, method: &str) -> Option<(bool, Vec<Type>, Type)> {
    Some(match (receiver.container()?, method) {
        (_, "len") => (false, Vec::new(), Type::Int),
        // 集合：加入、删除、并交差、子集判断、排好序的列表；没有下标、get、keys、values。
        (Type::Map(key, SET), method) => match method {
            "add" => (true, vec![key.key_arg()], Type::Unit),
            // 同 Python：没有这一项时，remove 停下，discard 什么也不做；都不返回值。
            "remove" | "discard" => (true, vec![key.key_arg()], Type::Unit),
            "pop" => (true, Vec::new(), key.ty()),
            "contains" => (false, vec![key.key_arg()], Type::Bool),
            "clear" => (true, Vec::new(), Type::Unit),
            "union" | "intersection" | "difference" | "symmetric_difference" => (
                false,
                vec![Type::MapRef(key, SET, false)],
                Type::Map(key, SET),
            ),
            // `a < b`、`a > b` 是 `$within`、`$above`。
            "issubset" | "issuperset" | "isdisjoint" | "$within" | "$above" => {
                (false, vec![Type::MapRef(key, SET, false)], Type::Bool)
            }
            "sorted" => (false, Vec::new(), Type::List(key)),
            _ => return None,
        },
        // `append` 是 Python 的写法，与 `push` 相同。
        (Type::List(elem), "push" | "append") => (true, vec![elem.ty()], Type::Unit),
        // 同 Python：`pop()` 取走最后一项，`pop(i)` 取走第 i 项（负数从末尾数；改写成 `$pop_at`，
        // 见 rewrite_block），`remove(x)` 删掉第一个等于 x 的元素，没有时是运行时错误。
        (Type::List(elem), "pop") => (true, Vec::new(), elem.ty()),
        (Type::List(elem), "$pop_at") => (true, vec![Type::Int], elem.ty()),
        // `del xs[a:b]`。
        (Type::List(_), "$cut_out") => (true, vec![Type::Int, Type::Int], Type::Unit),
        (Type::List(_), "swap" | SWAP) => (true, vec![Type::Int, Type::Int], Type::Unit),
        (Type::List(elem), "insert") => (true, vec![Type::Int, elem.ty()], Type::Unit),
        (Type::List(_), "reverse" | "clear") => (true, Vec::new(), Type::Unit),
        // `xs.sort_by(fn(a, b): a.age < b.age)`：`before(a, b)` 为真时 a 排在 b 前面，稳定排序。
        (Type::List(elem), "sort_by") => {
            (true, vec![Type::FuncRef(sort_by_type(elem))], Type::Unit)
        }
        (Type::List(elem), "extend") => (true, vec![Type::List(elem)], Type::Unit),
        (Type::List(elem), crate::desugar::EXTEND) => {
            (true, vec![Type::ListRef(elem, false)], Type::Unit)
        }
        // 排序：元素有没有顺序由检查器另查（Checker::ordered_list），报错才说得清是哪一项。
        (Type::List(elem), "sort") if !elem.function() => (true, Vec::new(), Type::Unit),
        // 查找按 `==` 比较，同 Python；要找的值只读借用。
        (Type::List(elem), "contains") if !elem.function() => {
            (false, vec![elem.shared()], Type::Bool)
        }
        // Python 的名字：`index(x)` 找不到时停下程序（`index_of` 返回 -1），`count(x)` 数相等的元素。
        (Type::List(elem), "index_of" | "index" | "count") if !elem.function() => {
            (false, vec![elem.shared()], Type::Int)
        }
        (Type::List(elem), "remove") if !elem.function() => (true, vec![elem.shared()], Type::Unit),
        (Type::List(elem), "slice") => (false, vec![Type::Int, Type::Int], Type::List(elem)),
        // `xs[a:b:step]`，见解析器的 subscript。
        (Type::List(elem), "$stride") => (false, vec![Type::Int; 4], Type::List(elem)),
        (Type::List(elem @ (Elem::Int | Elem::Float | Elem::Byte)), "sum") => {
            (false, Vec::new(), elem.ty())
        }
        // `sum(x > 1 for x in xs)`：数出有几个 true。
        (Type::List(Elem::Bool), "sum") => (false, Vec::new(), Type::Int),
        // `sum(xs, start)`：小数从 start 加起，先后不同结果可能不同。
        (Type::List(Elem::Float), SUM_FROM | SUM_WHOLE) => (false, vec![Type::Float], Type::Float),
        (Type::List(elem), "min" | "max") if !elem.function() => (false, Vec::new(), elem.ty()),
        (Type::List(elem), "sorted") if !elem.function() => (false, Vec::new(), Type::List(elem)),
        (Type::Map(_, _), "clear") => (true, Vec::new(), Type::Unit),
        (Type::Map(key, _), SWAP) => (true, vec![key.key_arg(), key.key_arg()], Type::Unit),
        (Type::Map(_, value), "values") if value.copyable() => {
            (false, Vec::new(), Type::List(value))
        }
        (Type::Map(key, _), "contains") => (false, vec![key.key_arg()], Type::Bool),
        // `grid[i][j]` 的读写：内层元素按值读（字符串得到副本），写入时替换。
        (Type::List(elem), "$at") if elem.comparable() => (false, vec![Type::Int], elem.ty()),
        (Type::Map(key, value), "$at") if value.comparable() => {
            (false, vec![key.key_arg()], value.ty())
        }
        (Type::Map(key, value), "get") if value.copyable() || copied(value.ty()) => {
            (false, vec![key.key_arg(), value.ty()], value.ty())
        }
        // 值是列表、字典或结构体：给出字典里那一个或默认值的只读借用。
        (Type::Map(key, value), "get") => {
            (false, vec![key.key_arg(), value.shared()], value.shared())
        }
        // `pop(k)`（见 rewrite_block）、`pop(k, 默认值)`、`del d[k]`。
        (Type::Map(key, value), "$pop_at") => (true, vec![key.key_arg()], value.ty()),
        (Type::Map(key, value), "pop") => (true, vec![key.key_arg(), value.ty()], value.ty()),
        (Type::Map(key, _), "$drop_key") => (true, vec![key.key_arg()], Type::Unit),
        // 按序号操作，见 collections.rs：找键是第几项（没有时 -1）、最后一项、找不到就放进去；
        // 读出、取走第几项的值，读出它的键。
        (Type::Map(key, _), "$find") => (false, vec![key.key_arg()], Type::Int),
        (Type::Map(_, _), "$last") => (true, Vec::new(), Type::Int),
        (Type::Map(key, value), "$settle") => (true, vec![key.key_arg(), value.ty()], Type::Int),
        (Type::Map(_, value), "$held") => (false, vec![Type::Int], value.ty()),
        (Type::Map(_, value), "$take") => (true, vec![Type::Int], value.ty()),
        (Type::Map(key, _), "$key") => (false, vec![Type::Int], key.ty()),
        (Type::Map(key, _), "remove") => (true, vec![key.key_arg()], Type::Bool),
        (Type::Map(key, _), "keys") => (false, Vec::new(), Type::List(key)),
        _ => return None,
    })
}

/// `sort_by` 的参数类型：`fn(&T, &T) -> bool`（数字和布尔按值）。
pub fn sort_by_type(elem: Elem) -> u64 {
    func_type(vec![elem.item(), elem.item()], Type::Bool)
}

/// 方法名写错或元素类型不支持时，报错里列出能用的方法。
/// 值的种类，供 `python::method` 查写法。
fn kind_of(ty: Type) -> &'static str {
    let ty = ty.borrowable().map_or(ty, |(owned, _)| owned);
    match ty.container() {
        Some(Type::List(Elem::Byte)) => "bytes",
        Some(Type::List(_)) => "list",
        Some(Type::Map(_, SET)) => "set",
        Some(_) => "dict",
        None if ty == Type::Owned => "string",
        None if matches!(ty, Type::Int | Type::Float) => "number",
        None => "",
    }
}
/// 列表、字典、集合没有这个方法。别的语言的方法名直接给出写法，其他的列出能用的方法。
fn no_method(container: Type, receiver: &str, method: &str) -> String {
    let place = match receiver {
        "" => "value".to_owned(),
        receiver => receiver.replace("[..]", "[i]"),
    };
    match crate::python::method(kind_of(container), &place, method) {
        Some(hint) => format!("unknown function {receiver}.{method}; {hint}"),
        None => format!(
            "unknown function {receiver}.{method}: {}",
            supported_methods(container, method)
        ),
    }
}
/// 只有列表和字典有方法。
fn only_containers(ty: Type, receiver: &str, method: &str) -> String {
    let hint = crate::python::method(kind_of(ty), receiver, method)
        .unwrap_or_else(|| "methods are only available on lists and maps".into());
    let shown = match receiver {
        "" => "this value",
        receiver => receiver,
    };
    format!("type mismatch: {shown} has no method {method}; {hint}")
}
fn supported_methods(container: Type, method: &str) -> &'static str {
    match container {
        Type::List(Elem::Byte) => {
            "bytes support len, push, pop, insert, remove, swap, reverse, clear, extend, append, copy, sort, sorted, contains, index, index_of, count, slice, sum, min, max, decode and hex"
        }
        Type::List(_) if matches!(method, "sum" | SUM_FROM | SUM_WHOLE) => {
            "sum needs i64, f64 or bool elements; to join strings, write \"\".join(xs)"
        }
        Type::List(elem) if elem.function() => {
            "a list of functions has no sort, sorted, min, max, contains, index, index_of, count or remove"
        }
        Type::List(_) => {
            "lists support len, push, pop, insert, remove, swap, reverse, clear, extend, append, copy, sort, sorted, sort_by, contains, index, index_of, count, slice, sum, min and max"
        }
        _ if method.starts_with('$') => {
            "indexing twice, such as grid[i][j], reads i64, f64, bool and string elements; borrow deeper levels with for row in &grid"
        }
        Type::Map(_, SET) => {
            "sets support len, add, remove, discard, pop, update, contains, clear, copy, union, intersection, difference, symmetric_difference, issubset, issuperset, isdisjoint and sorted"
        }
        _ => "maps support len, contains, get, pop, popitem, setdefault, update, remove, keys, values, items, copy and clear",
    }
}

/// `[T]` 的元素与字典的值：标量、字符串或命名结构体（还没有嵌套容器）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Elem {
    Int,
    Float,
    Bool,
    Str,
    Record(u64),
    // 内层是列表或字典（`[[i64]]`、`{string: [string]}`）：编号由内层类型的结构算出，见 `nest`。
    Nested(u64),
    // 函数值 `[fn(i64) -> i64]`：编号是函数类型（`func_sig`）。按值复制，不释放。
    Func(u64),
    // `bytes` 的元素：C 里按 uint8_t 存，Zamak 里读出来是 0–255 的 i64，写入时检查范围。
    Byte,
}

/// 嵌套容器的内层类型表：编号 → 列表或字典类型。编号只取决于类型的结构，同样的类型在任何
/// 模块、任何线程里编号都相同，所以 IR 编码与缓存键是确定的。
static NESTED: std::sync::RwLock<BTreeMap<u64, Type>> = std::sync::RwLock::new(BTreeMap::new());

/// 元组类型表：编号 → （名字, 字段类型）。元组按结构体处理，名字由字段类型拼成（如
/// `(Int, Owned)`），编号是名字的哈希，所以同样的元组类型在所有模块里是同一个类型。
type TupleTable = BTreeMap<u64, (String, Vec<Type>)>;
static TUPLES: std::sync::RwLock<TupleTable> = std::sync::RwLock::new(BTreeMap::new());
/// 字段里的结构体编号已经按模块限定的元组：链接后的模块要带上它们的结构体定义。
static LINKED_TUPLES: std::sync::RwLock<BTreeSet<u64>> = std::sync::RwLock::new(BTreeSet::new());

/// 登记一个元组类型（字段类型可能还没按模块限定）。
pub fn tuple(fields: Vec<Type>) -> (u64, String) {
    let names: Vec<String> = fields.iter().map(|ty| format!("{ty:?}")).collect();
    let name = format!("({})", names.join(", "));
    let id = record_id(&name);
    TUPLES
        .write()
        .expect("tuple table")
        .insert(id, (name.clone(), fields));
    (id, name)
}

/// 登记字段已按模块限定的元组，链接时放进结构体表（泛型模板里还含类型参数的不放）。
pub fn linked_tuple(fields: Vec<Type>) -> u64 {
    let generic = fields.iter().any(|field| mentions_param(*field));
    let (id, _) = tuple(fields);
    if !generic {
        LINKED_TUPLES.write().expect("tuple table").insert(id);
    }
    id
}

/// 元组的字段类型；不是元组时返回 None。
pub fn tuple_fields(id: u64) -> Option<Vec<Type>> {
    TUPLES
        .read()
        .expect("tuple table")
        .get(&id)
        .map(|(_, fields)| fields.clone())
}

/// 链接后的模块要带上的元组：（名字, 字段类型）。
pub fn linked_tuples() -> Vec<(String, Vec<Type>)> {
    let tuples = TUPLES.read().expect("tuple table");
    LINKED_TUPLES
        .read()
        .expect("tuple table")
        .iter()
        .filter_map(|id| tuples.get(id).cloned())
        .collect()
}

/// 已登记的可链接元组个数：检查时新出现的元组类型要重新链接后再检查一遍。
pub fn linked_tuple_count() -> usize {
    LINKED_TUPLES.read().expect("tuple table").len()
}

/// 函数类型表：编号 → （参数类型, 结果类型, 错误类型）。编号是签名文字的哈希，同样的签名在
/// 所有模块里是同一个类型。
type FuncTable = BTreeMap<u64, (Vec<Type>, Type, Option<Type>)>;
static FUNCS: std::sync::RwLock<FuncTable> = std::sync::RwLock::new(BTreeMap::new());

/// 登记一个不会失败的函数类型，返回编号。
pub fn func_type(params: Vec<Type>, result: Type) -> u64 {
    func_type_full(params, result, None)
}

/// 登记一个函数类型（`fn(&string) -> i64!string` 的 error 是 `Some(string)`），返回编号。
pub fn func_type_full(params: Vec<Type>, result: Type, error: Option<Type>) -> u64 {
    let params: Vec<Type> = params
        .into_iter()
        .map(|ty| match ty {
            Type::Func(id) => Type::FuncRef(id),
            other => other,
        })
        .collect();
    let names: Vec<String> = params.iter().map(|ty| format!("{ty:?}")).collect();
    let failure = error.map_or(String::new(), |error| format!("!{error:?}"));
    let id = record_id(&format!("fn({}) -> {result:?}{failure}", names.join(", ")));
    FUNCS
        .write()
        .expect("function types")
        .insert(id, (params, result, error));
    id
}

/// 函数类型的（参数类型, 结果类型）。
pub fn func_sig(id: u64) -> (Vec<Type>, Type) {
    let (params, result, _) = FUNCS.read().expect("function types")[&id].clone();
    (params, result)
}

/// 函数类型的错误类型；不会失败时为 None。
pub fn func_error(id: u64) -> Option<Type> {
    FUNCS.read().expect("function types")[&id].2
}

/// 把列表或字典类型登记为另一个容器的元素。
pub fn nest(container: Type) -> Elem {
    let id = record_id(&format!("nested {container:?}"));
    NESTED
        .write()
        .expect("nested type table")
        .insert(id, container);
    Elem::Nested(id)
}

/// 嵌套元素的内层类型。
pub fn nested(id: u64) -> Type {
    NESTED.read().expect("nested type table")[&id]
}

impl Elem {
    pub fn ty(self) -> Type {
        match self {
            Elem::Int => Type::Int,
            Elem::Float => Type::Float,
            Elem::Bool => Type::Bool,
            Elem::Str => Type::Owned,
            Elem::Record(id) => Type::Record(id),
            Elem::Nested(id) => nested(id),
            Elem::Func(id) => Type::Func(id),
            Elem::Byte => Type::Int,
        }
    }
    /// `for x in &items` 拿到的元素：标量按值，字符串、结构体与内层容器是只读借用。
    pub fn item(self) -> Type {
        match self {
            Elem::Str => Type::Shared,
            Elem::Record(id) => Type::RecordRef(id, false),
            Elem::Nested(id) => borrow_of(nested(id), false).expect("containers can be borrowed"),
            _ => self.ty(),
        }
    }
    /// 能比较、能复制的元素：标量与字符串。
    pub fn comparable(self) -> bool {
        matches!(
            self,
            Elem::Int | Elem::Float | Elem::Bool | Elem::Str | Elem::Byte
        )
    }
    /// 能整个读出来（复制一份）的元素：能比较的元素与函数值。
    pub fn copyable(self) -> bool {
        self.comparable() || matches!(self, Elem::Func(_))
    }
    pub fn function(self) -> bool {
        matches!(self, Elem::Func(_))
    }
    /// 只读传一个元素的参数类型：数字按值，其他只读借用。
    pub fn shared(self) -> Type {
        borrow_of(self.ty(), false).unwrap_or(self.ty())
    }
    /// 字典键作为参数时的类型：数字和布尔按值，字符串和元组只读借用。
    pub fn key_arg(self) -> Type {
        self.shared()
    }
}

use crate::desugar::condition;
use crate::narrow::{narrow, whole, written, written_place, Facts, PAYLOAD};

#[path = "compiler_spec.rs"]
pub mod spec;

#[derive(Clone, Debug)]
pub enum Expr {
    Record(String, Vec<(String, Expr)>),
    Field(String, String),
    Text(String),
    Format(Vec<Expr>),
    // `f"{x:.2f}"` 里的带格式段：值 + 格式说明（`.2f`、`>5`、`08.3f`、`,` 之类）。
    // 只在插值里出现，拼字符串时由生成器按说明格式化这个值。
    Formatted(Box<Expr>, String),
    Variable(String),
    Borrow(String, bool),
    Call(String, Vec<Expr>),
    Try(Box<Expr>),
    Catch(Box<Expr>, String, Block),
    ByteLen(Box<Expr>),
    CharLen(Box<Expr>),
    StringEqual(Box<Expr>, Box<Expr>),
    Int(i64),
    Float(f64),
    Bool(bool),
    Unary(char, Box<Expr>),
    Binary(String, Box<Expr>, Box<Expr>),
    Array(Vec<Expr>),
    Index(String, Box<Expr>),
    // `xs[i].a.b`：读取结构体元素的字段路径。
    IndexField(String, Box<Expr>, String),
    // `&xs[i]`、`&mut xs[i].name`：借用元素或元素的字段（字段路径可为空），只能作为调用参数。
    BorrowIndex(String, Box<Expr>, String, bool),
    // `xs.push(v)`：接收者是局部变量或字段路径，由模块解析把非导入别名的 `a.b(...)` 改写而来。
    Method(String, String, Vec<Expr>),
    // `xs[i].tags.push(v)`：接收者是结构体元素里的容器字段（容器路径, 下标, 字段路径, 方法, 参数）。
    ElementMethod(String, Box<Expr>, String, String, Vec<Expr>),
    // 元组字面量 `(a, b)`：类型由各项的类型决定。
    Tuple(Vec<Expr>),
    // `f().len()`、`xs.slice(0, 2).len()`：在调用结果（临时值）上调用列表或字典的方法，
    // 临时值在语句结束时释放。
    Chain(Box<Expr>, String, Vec<Expr>),
    // `{k: v, ...}` 字典字面量；空字典需要类型标注。
    MapLit(Vec<(Expr, Expr)>),
    // 集合字面量 `{1, 2, 3}`：类型是 `{i64}`，内部是值为占位的字典（见 `is_set`）。
    SetLit(Vec<Expr>),
    // `fn(x: i64) -> i64: x * 2`：匿名函数，函数体是一个表达式；参数类型与返回类型可以省略，
    // 按期望的函数类型补上。用到外层局部变量时是闭包，只能直接当实参传。
    // 函数体存成只有一条语句的代码块：`println(x)` 是打印语句，其他是一个表达式。
    Lambda(Vec<(String, Option<Type>)>, Option<Type>, Block),
    // 把具名函数当值用：`double`、`util.double`（模块解析后是限定名）。
    FnRef(String),
    // 调用函数值：`f(x)`，`f` 是函数类型的局部变量或参数。
    Apply(String, Vec<Expr>),
    // 调用求值得到的函数：`steps[0](x)`、`commands["run"](x)`。先求被调用的值，再求实参。
    Invoke(Box<Expr>, Vec<Expr>),
    // 带显式类型实参的调用：`f[T](x)`、`obj.m[U](x)`。
    WithTypes(Vec<Type>, Box<Expr>),
    // `if c { a } else { b }` 作为值：每个分支是单个表达式，必须有 else。
    If(Box<Expr>, Box<Expr>, Box<Expr>),
    // `Shape.Circle(1.0)`、`Shape.Empty`：构造枚举变体（模块解析后是限定的枚举名）。
    Variant(String, String, Vec<Expr>),
    // `match s { Circle(r) => ... }` 作为值：每个分支是单个表达式。
    Match(Box<Expr>, Vec<(Pattern, Expr)>),
    // 推导式 `[f(x) for x in xs if x > 0]`：（攒成什么, 攒结果的隐藏变量, 循环）。循环是一条嵌套的
    // for / if，最里层是 `$emit(值)`；`collected` 把它展开成普通的代码块。
    Collect(Collect, String, Block),
}

/// 调用链 `s.strip().split(",")[0].upper()` 里每一段的类型。求一段的类型要先问几次前一段的
/// （是不是字符串、列表、字典……），不记下来，链每长一段时间就翻几倍。只在回答最外层的一次
/// `ty` 期间记着：这期间变量的类型不会变。
#[derive(Default)]
pub struct Links {
    known: std::cell::RefCell<BTreeMap<String, Result<Type, String>>>,
    added: std::cell::RefCell<Vec<String>>,
    depth: std::cell::Cell<usize>,
}
impl Links {
    pub fn typed(
        &self,
        expr: &Expr,
        find: impl FnOnce() -> Result<Type, String>,
    ) -> Result<Type, String> {
        // `min(1, min(2, ...))` 也一样：内置函数按实参的类型选版本。
        let nested = |arg: &Expr| matches!(arg, Expr::Call(..) | Expr::Chain(..));
        let long = match expr {
            Expr::Chain(..) => true,
            Expr::Call(_, args) => args.iter().any(nested),
            _ => false,
        };
        let key = long.then(|| format!("{expr:?}"));
        if let Some(known) = key
            .as_ref()
            .and_then(|key| self.known.borrow().get(key).cloned())
        {
            return known;
        }
        self.depth.set(self.depth.get() + 1);
        let found = find();
        self.depth.set(self.depth.get() - 1);
        if let Some(key) = key {
            self.known.borrow_mut().insert(key.clone(), found.clone());
            self.added.borrow_mut().push(key);
        }
        if self.depth.get() == 0 {
            for key in self.added.take() {
                self.known.borrow_mut().remove(&key);
            }
        }
        found
    }
    /// 交给变量更多的副本（求推导式的类型时）：已经知道的类型照样能用。报错不带过去，
    /// 在这里没有的变量，到副本里可能就有了。
    pub fn handed(&self) -> Links {
        let known = self.known.borrow();
        let known = known.iter().filter(|(_, ty)| ty.is_ok());
        Links {
            known: std::cell::RefCell::new(known.map(|(k, v)| (k.clone(), v.clone())).collect()),
            ..Links::default()
        }
    }
}

/// 推导式攒成什么：列表、集合、字典，或 `any(...)`、`all(...)` 的真假。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Collect {
    List,
    Set,
    Map,
    Any,
    All,
    /// 不是推导式：先执行几条语句，再给出一个值（`desugar::block_value`）。
    Value,
}

/// `for` 按什么方式走一个容器。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Walk {
    /// `for x in xs`、`for k, v in &mut m`，以及把二元组列表拆开的 `for a, b in pairs`。
    Each,
    /// `for i, x in enumerate(xs)`：第一个名字是从 0 数起的序号。
    Enumerate,
    /// `for k, v in m.items()`。
    Items,
}

/// 元组这一项的类型：借来的字符串与纯数据自动复制一份，同放进列表时一样。
pub fn tuple_item(ty: Type) -> Type {
    match ty.borrowable() {
        Some((owned, Some(_))) if owned == Type::Owned || copied(owned) => owned,
        _ => ty,
    }
}

/// 推导式里这个类型的值是不是借用来的、要复制一份再放进结果。字符串由放的地方自己复制。
pub fn copied_item(ty: Type) -> bool {
    ty.is_reference() && !is_text(ty) && !matches!(ty, Type::FuncRef(_))
}

/// `for v in x.values()` 里没人用的键、`dict(pairs)` 里的键：按 `x.items()` 那样走字典，x 不是字典时
/// 各有各的走法，见 `items_call`。
const VALUES: &str = "$values";
const PAIRS: &str = "$pairs";

/// `for k, v in x.items()`，x 不是字典：改写成先调用 `x.items()`，再走它返回的列表。
/// `for v in x.values()` 先调用 `x.values()`；`dict(x)` 的 x 本身就是一列键值对。
pub fn items_call(first: &str, second: &Option<String>, path: &str, body: &Block) -> Block {
    let hidden = format!("$for_{first}");
    let at = body
        .first()
        .map_or(SourcePosition::default(), |(_, at)| *at);
    let each = |first: &str, second: &Option<String>, path: &str| {
        let (first, second) = (first.to_owned(), second.clone());
        Instruction::Each(
            first,
            second,
            path.to_owned(),
            false,
            Walk::Each,
            body.clone(),
        )
    };
    if first.starts_with(PAIRS) {
        return vec![(each(first, second, path), at)];
    }
    if first.starts_with(VALUES) {
        let call = Expr::Method(path.into(), "values".into(), Vec::new());
        let item = second.as_deref().expect("the value");
        return vec![
            (Instruction::Let(hidden.clone(), false, None, call), at),
            (each(item, &None, &hidden), at),
        ];
    }
    let call = Expr::Method(path.into(), "items".into(), Vec::new());
    vec![
        (Instruction::Let(hidden.clone(), false, None, call), at),
        (each(first, second, &hidden), at),
    ]
}

/// `dict.fromkeys(xs)`，实参是收成集合的键。
pub const FROM_KEYS: &str = "$fromkeys";

/// 推导式最里层的 `$emit(值)`；`any`、`all` 看的是真假（`any(names)`）。
fn emitted(kind: Collect, values: Vec<Expr>) -> Instruction {
    let values = match kind {
        Collect::Any | Collect::All => values.into_iter().map(condition).collect(),
        _ => values,
    };
    Instruction::Call(Expr::Call(EMIT.into(), values))
}

/// `a + b`；`a` 是 0 时就是 `b`。
fn added(a: Expr, b: Expr) -> Expr {
    match a {
        Expr::Int(0) => b,
        a => Expr::Binary("+".into(), Box::new(a), Box::new(b)),
    }
}

/// 来源的第 `step` 个值（列表的元素复制一份；enumerate、zip 的是元组）。
fn item_value(source: &Source, step: Expr) -> Expr {
    match source {
        Source::Path(path, _) => {
            let item = Expr::BorrowIndex(path.clone(), Box::new(step), String::new(), false);
            Expr::Call("$copy".into(), vec![item])
        }
        Source::Range(from, _, None) => added(from.clone(), step),
        Source::Range(from, _, Some(by)) => added(
            from.clone(),
            Expr::Binary("*".into(), Box::new(step), Box::new(by.clone())),
        ),
        Source::Enumerate(inner, start) => Expr::Tuple(vec![
            added(start.clone(), step.clone()),
            item_value(inner, step),
        ]),
        Source::Zip(sources) => Expr::Tuple(
            sources
                .iter()
                .map(|source| item_value(source, step.clone()))
                .collect(),
        ),
        Source::Reversed(inner, length) => {
            let length = length.clone().expect("counted");
            let last = Expr::Binary("-".into(), Box::new(length), Box::new(Expr::Int(1)));
            item_value(
                inner,
                Expr::Binary("-".into(), Box::new(last), Box::new(step)),
            )
        }
        // map、filter 已经收成列表了（见 `count`）。
        Source::Value(_) | Source::Items(_) | Source::Map(..) | Source::Filter(..) => {
            unreachable!("counted source")
        }
    }
}

/// 推导式最里层交出一个值的地方：`$emit(值)`，字典是 `$emit(键, 值)`。
pub const EMIT: &str = "$emit";

/// 推导式结果的类型，由 `$emit` 的各个值的类型决定。
pub fn collect_type(kind: Collect, types: &[Type]) -> Result<Type, String> {
    let owned = |ty: Type| ty.borrowable().map_or(ty, |(owned, _)| owned);
    if types.contains(&Type::Unit) {
        return Err(
            "a comprehension keeps a value for each step, but this expression has none; write a for loop instead"
                .into(),
        );
    }
    Ok(match (kind, types) {
        (Collect::List, [value]) => Type::List(
            elem_from(owned(*value)).ok_or("unsupported list element type in a comprehension")?,
        ),
        (Collect::Set, [value]) => Type::Map(key_elem(*value).ok_or(BAD_SET_ITEM)?, SET),
        (Collect::Map, [key, value]) => Type::Map(
            key_elem(*key).ok_or(BAD_KEY)?,
            elem_from(owned(*value)).ok_or("unsupported map value type in a comprehension")?,
        ),
        (Collect::Value, [value]) => owned(*value),
        _ => Type::Bool,
    })
}

impl crate::desugar::Scope for Checker<'_> {
    fn place_type(&self, path: &str) -> Option<Type> {
        self.place(path).ok().map(|(_, ty)| ty)
    }
    fn element_type(&self, path: &str, field: &str) -> Option<Type> {
        self.element(path, field).ok().map(|(_, ty)| ty)
    }
    fn field_type(&self, ty: Type, field: &str) -> Option<Type> {
        self.field(ty, field).ok()
    }
    fn owned_type(&self, expr: &Expr) -> Option<Type> {
        self.value_type(expr).ok()
    }
    fn bound(&self, name: &str) -> bool {
        self.locals.contains_key(name)
    }
    fn has_method(&self, ty: Type, method: &str) -> bool {
        record_method_with(self.structs, self.functions, ty, method, &[])
            .is_ok_and(|found| found.is_some())
    }
    fn changes(&self, ty: Type, method: &str) -> bool {
        record_method_with(self.structs, self.functions, ty, method, &[]).is_ok_and(|found| {
            found.is_some_and(|(_, function)| {
                let first = function.params.first();
                first.is_some_and(|(_, ty)| matches!(ty, Type::RecordRef(_, true)))
            })
        })
    }
    fn immutable(&self, ty: Type) -> bool {
        immutable(ty, self.structs)
    }
    fn type_name(&self, ty: Type) -> String {
        type_text(ty, self.structs)
    }
}

/// 期望的类型能不能直接当推导式结果的类型：`let xs: [f64] = [i for i in range(3)]`。
pub fn collect_fits(kind: Collect, expected: Type) -> bool {
    matches!(
        (kind, expected),
        (Collect::List, Type::List(_)) | (Collect::Set, Type::Map(_, SET)) | (Collect::Value, _)
    ) || matches!((kind, expected), (Collect::Map, Type::Map(_, value)) if value != SET)
}

/// 推导式展开成的代码块：先声明攒结果的变量 `name`，再是循环，`$emit(...)` 换成放进结果。
/// `copies` 说明 `$emit` 的各个值是不是借用来的（结构体、列表），是就复制一份再放；循环外面的
/// 字符串每一轮都要放一次，也复制（`desugar::kept`）。
pub fn collected(
    scope: &dyn crate::desugar::Scope,
    kind: Collect,
    name: &str,
    ty: Type,
    copies: &[bool],
    body: &Block,
) -> Block {
    let body = &match kind {
        Collect::Value => body.clone(),
        _ => kept(scope, body),
    };
    fn kept(scope: &dyn crate::desugar::Scope, body: &Block) -> Block {
        let mut body = body.clone();
        for (instruction, _) in &mut body {
            match instruction {
                Instruction::Call(Expr::Call(call, values)) if call == EMIT => {
                    for value in values {
                        *value = crate::desugar::kept(scope, value);
                    }
                }
                Instruction::For(.., nested)
                | Instruction::Each(.., nested)
                | Instruction::If(_, nested, _) => *nested = kept(scope, nested),
                _ => {}
            }
        }
        body
    }
    fn store(kind: Collect, name: &str, copies: &[bool], values: &[Expr]) -> Instruction {
        let mut values: Vec<Expr> = values
            .iter()
            .zip(copies)
            .map(|(value, copy)| match copy {
                true => Expr::Call(COPY.into(), vec![value.clone()]),
                false => value.clone(),
            })
            .collect();
        let found = |condition, value| {
            let at = SourcePosition::default();
            let stop = vec![
                (Instruction::Assign(name.into(), Expr::Bool(value)), at),
                (Instruction::Break, at),
            ];
            Instruction::If(condition, stop, Vec::new())
        };
        match kind {
            Collect::Value => unreachable!("expanded by collected"),
            Collect::List => Instruction::Call(Expr::Method(name.into(), "append".into(), values)),
            Collect::Set => Instruction::Call(Expr::Method(name.into(), "add".into(), values)),
            Collect::Map => {
                let value = values.pop().expect("map value");
                let key = values.pop().expect("map key");
                Instruction::AssignIndex(name.into(), key, value)
            }
            Collect::Any => found(values.pop().expect("condition"), true),
            Collect::All => {
                let condition = values.pop().expect("condition");
                found(Expr::Unary('!', Box::new(condition)), false)
            }
        }
    }
    fn fill(kind: Collect, name: &str, copies: &[bool], body: &Block, inner: bool) -> Block {
        let mut out = Vec::new();
        for (instruction, at) in body {
            let looped = matches!(instruction, Instruction::For(..) | Instruction::Each(..));
            let instruction = match instruction {
                Instruction::Call(Expr::Call(call, values)) if call == EMIT => {
                    store(kind, name, copies, values)
                }
                Instruction::For(local, from, to, nested) => Instruction::For(
                    local.clone(),
                    from.clone(),
                    to.clone(),
                    fill(kind, name, copies, nested, true),
                ),
                Instruction::Each(local, second, path, mutable, walk, nested) => Instruction::Each(
                    local.clone(),
                    second.clone(),
                    path.clone(),
                    *mutable,
                    *walk,
                    fill(kind, name, copies, nested, true),
                ),
                Instruction::If(condition, yes, no) => Instruction::If(
                    condition.clone(),
                    fill(kind, name, copies, yes, inner),
                    no.clone(),
                ),
                other => other.clone(),
            };
            out.push((instruction, *at));
            // `any(... for row in grid for x in row)`：找到以后外层循环也停。
            let result = Expr::Variable(name.into());
            let done = match kind {
                Collect::Any => result,
                Collect::All => Expr::Unary('!', Box::new(result)),
                _ => continue,
            };
            if looped && inner {
                let stop = vec![(Instruction::Break, *at)];
                out.push((Instruction::If(done, stop, Vec::new()), *at));
            }
        }
        out
    }
    let empty = match kind {
        Collect::Value => {
            // 最后的 `$emit(值)` 换成声明结果变量。
            let mut block = body.clone();
            let Some((Instruction::Call(Expr::Call(_, values)), at)) = block.pop() else {
                unreachable!("a value block ends with its value")
            };
            let value = values.into_iter().next().expect("one value");
            let value = match copies[0] {
                true => Expr::Call(COPY.into(), vec![value]),
                false => value,
            };
            block.push((Instruction::Let(name.into(), false, Some(ty), value), at));
            return block;
        }
        Collect::List => Expr::Array(Vec::new()),
        Collect::Set | Collect::Map => Expr::MapLit(Vec::new()),
        Collect::Any => Expr::Bool(false),
        Collect::All => Expr::Bool(true),
    };
    let at = body
        .first()
        .map_or(SourcePosition::default(), |(_, at)| *at);
    let mut block = vec![(Instruction::Let(name.into(), true, Some(ty), empty), at)];
    block.extend(fill(kind, name, copies, body, false));
    block
}

/// 下标是不是 zip、reversed 展开成的循环里的隐藏序号。
pub fn hidden_step(index: &Expr) -> bool {
    matches!(index, Expr::Variable(name) if name.starts_with("$k"))
}

/// 循环展开出来的 `copy` 的实参（`&xs[$k0]`、`$x1`）：元素可能是数字，也照样复制。
fn hidden_item(arg: &Expr) -> bool {
    match arg {
        Expr::BorrowIndex(_, index, _, _) => hidden_step(index),
        Expr::Borrow(name, _) | Expr::Variable(name) => name.starts_with('$'),
        _ => false,
    }
}

/// `&t.0`、`&xs[i]` 借用的是数字或布尔时，按值读：换成读那个位置。
pub fn borrowed_value(expr: &Expr) -> Expr {
    match expr {
        Expr::Borrow(path, _) => match path.split_once('.') {
            Some((root, field)) => Expr::Field(root.into(), field.into()),
            None => Expr::Variable(path.clone()),
        },
        Expr::BorrowIndex(path, index, field, _) if field.is_empty() => {
            Expr::Index(path.clone(), index.clone())
        }
        Expr::BorrowIndex(path, index, field, _) => {
            Expr::IndexField(path.clone(), index.clone(), field.clone())
        }
        other => other.clone(),
    }
}

/// match 分支的模式：变体名（`None` 是 `_`）和按位置绑定的载荷名（`_` 表示不绑定）。
pub type Pattern = (Option<String>, Vec<String>);

#[derive(Clone, Debug)]
pub enum Instruction {
    Let(String, bool, Option<Type>, Expr),
    Assign(String, Expr),
    // 给参数或循环变量赋的第一个新值：从这里起，这个名字是一个能改的新变量，类型不变
    // （见 `rebind`）。原来的值还在调用者或列表那里。
    Rebind(String, Expr),
    AssignField(String, String, Expr),
    AssignIndex(String, Expr, Expr),
    // `xs[i].a.b = v`：写结构体元素的字段。
    AssignIndexField(String, Expr, String, Expr),
    Print(Expr),
    Call(Expr),
    Fail(Expr),
    Return(Option<Expr>),
    If(Expr, Block, Block),
    While(Expr, Block),
    // `for name in start..end`：区间左闭右开，起止只求值一次，循环变量是不可变的 i64。
    For(String, Expr, Expr, Block),
    // `for x in items` / `for i, x in enumerate(items)` / `for k, v in m`，`&mut` 时第二个（或唯一的）
    // 名字可以改元素：（第一个名字, 第二个名字, 容器路径, 是否 &mut, 走法, 循环体）。
    // 循环期间容器被冻结（不能增删或移走），字符串与结构体元素以借用绑定。
    Each(String, Option<String>, String, bool, Walk, Block),
    // `match s { ... }` 语句：分支是代码块或单条语句；匹配期间被匹配的位置冻结。
    Match(Expr, Vec<(Pattern, Block)>),
    // `let (a, b) = expr` / `let mut (a, b) = expr`：把元组的各项移进新变量，`_` 丢弃该项。
    // 右边是 `&t` 时各项是只读借用。
    Unpack(Vec<String>, bool, Expr),
    Break,
    Continue,
}

#[derive(Clone, Debug)]
pub struct Function {
    pub public: bool,
    pub params: Vec<(String, Type)>,
    pub result: Type,
    pub error: Option<Type>,
    pub body: Block,
    pub position: SourcePosition,
    // 标准库函数：只有签名，函数体由原生后端按名字提供；检查器不检查它的空函数体。
    pub builtin: bool,
    // 泛型函数的类型参数（`fn largest[T](...)`）。泛型函数本身不检查也不生成，
    // 调用时按实参类型生成专门的副本（`largest[Int]`）。
    pub generics: Vec<String>,
    // `extern fn sqrt(x: f64) -> f64`：没有函数体，调用同名的 C 函数。
    pub external: bool,
    // `@wrapping`：整数 + - * 与取负按二进制补码回绕，浮点 / // % 按 IEEE 754（不检查除以零）。
    pub wrapping: bool,
    // 参数的默认值（`timeout: f64 = 5.0`），与 params 一一对应；没有默认值的函数是空表。
    // 默认值只能是常量或 `Option.None`，调用时由 `bind_args` 填进没写的位置。
    pub defaults: Vec<Option<Expr>>,
    // 接口里声明的方法（`interface Shape: fn area(&self) -> f64`）：没有函数体，对接口值调用时
    // 经虚表分派到具体类型的同名方法。
    pub dispatch: bool,
    // 类型参数的接口约束（`fn total[T: Shape]`）：（类型参数, 接口类型）。实例化时检查。
    pub bounds: Vec<(String, Type)>,
}

/// 关键字实参 `timeout=2.0` 在归位之前的写法：`Call("$kw:timeout", [值])`。
pub fn keyword_arg(expr: &Expr) -> Option<(&str, &Expr)> {
    match expr {
        Expr::Call(name, args) if args.len() == 1 => {
            name.strip_prefix("$kw:").map(|key| (key, &args[0]))
        }
        _ => None,
    }
}

/// 数字的内置函数：（名字, 实参个数, Python 的参数名, 内建函数）。
#[allow(clippy::type_complexity)]
pub const NUMBER_BUILTINS: &[(&str, usize, &[&str], &str)] = &[
    ("round", 1, &["number"], "std/core:round"),
    ("round", 2, &["number", "ndigits"], "std/core:round_to"),
    ("divmod", 2, &["a", "b"], DIVMOD),
    ("pow", 2, &["base", "exp"], "std/core:pow"),
    ("pow", 3, &["base", "exp", "mod"], "std/core:pow_mod"),
    ("hex", 1, &["n"], "std/core:hex"),
    ("oct", 1, &["n"], "std/core:oct"),
    ("bin", 1, &["n"], "std/core:bin"),
    ("int", 2, &["x", "base"], "std/core:int_base"),
];
/// `divmod(a, b)`：由 `desugar` 写成 `(a // b, a % b)`。
pub const DIVMOD: &str = "std/core:$divmod";

/// `sum(xs, start)` 记成的列表方法，由 `desugar` 按元素的类型改写。
pub const SUM_FROM: &str = "$sum_from";
/// `sum(prices, 2)`：小数的列表从整数加起。
pub const SUM_WHOLE: &str = "$sum_whole";

/// 内置函数的实参按 Python 的参数名归位：`round(x, ndigits=2)`。
/// 实参个数和 `params` 一样多。
pub fn bind_builtin(name: &str, args: &mut [Expr], params: &[&str]) -> Result<(), String> {
    let mut slots: Vec<Option<Expr>> = vec![None; params.len()];
    for (i, arg) in args.iter().enumerate() {
        let (at, value) = match keyword_arg(arg) {
            Some((word, value)) => {
                let at = params.iter().position(|param| *param == word);
                let at = at.ok_or_else(|| {
                    format!(
                        "{name} got an unexpected keyword argument {word}; its parameters are {}",
                        params.join(", ")
                    )
                })?;
                (at, value)
            }
            None => (i, arg),
        };
        if slots[at].replace(value.clone()).is_some() {
            return Err(format!(
                "{name} got multiple values for argument {}",
                params[at]
            ));
        }
    }
    for (arg, slot) in args.iter_mut().zip(slots) {
        *arg = slot.expect("as many arguments as parameters");
    }
    Ok(())
}

/// 内置函数的实参个数不对时的报错；个数对，或者 `name` 不是这些内置函数时返回 None。
pub fn builtin_usage(name: &str, given: usize) -> Option<String> {
    let fits = match name {
        "round" | "sum" | "int" => (1..=2).contains(&given),
        "divmod" => given == 2,
        "pow" => (2..=3).contains(&given),
        "min" | "max" => given > 0,
        _ => given == 1,
    };
    if fits {
        return None;
    }
    let usage = match name {
        "round" => "round(x) or round(x, 2)",
        "divmod" => "divmod(a, b)",
        "pow" => "pow(a, b) or pow(a, b, m)",
        "hex" | "oct" | "bin" | "len" | "str" | "abs" | "ord" | "chr" | "float" => {
            return Some(format!("{name} takes one argument, but got {given}"))
        }
        "int" => "int(x) or int(text, 16)",
        "sum" => "sum(xs) or sum(xs, start)",
        "min" | "max" => {
            return Some(format!(
                "{name} takes a list or several values, such as {name}(xs) or {name}(a, b)"
            ))
        }
        _ => return None,
    };
    Some(format!("{name} got {given} arguments; write it as {usage}"))
}

/// `map(f, xs)`、`filter(f, xs)` 里对隐藏变量 `items` 调用 `f`。匿名函数的参数只在它自己的代码块
/// 里，盖不住外面的同名变量。
fn applied(name: &str, function: Expr, items: &[String]) -> Result<Expr, String> {
    let values = || items.iter().cloned().map(Expr::Variable).collect();
    match function {
        Expr::Variable(function) => Ok(Expr::Call(function, values())),
        Expr::Field(owner, method) if owner == "str" && items.len() == 1 => {
            Ok(Expr::Method(items[0].clone(), method, Vec::new()))
        }
        Expr::Field(owner, function) => Ok(Expr::Call(format!("{owner}.{function}"), values())),
        Expr::Lambda(params, _, body) => {
            if params.len() != items.len() {
                return Err(format!(
                    "{name} gives this function {} arguments, but it has {} parameters",
                    items.len(),
                    params.len()
                ));
            }
            let Some(value) = lambda_body(&body) else {
                return Err(format!(
                    "{name} needs a function that returns a value, such as {name}(fn(x): x * 2, xs)"
                ));
            };
            let bound = params.into_iter().zip(items).map(|((param, ty), item)| {
                let value = match ty {
                    Some(_) => Expr::Variable(item.clone()),
                    None => Expr::Borrow(item.clone(), false),
                };
                Instruction::Let(param, false, ty, value)
            });
            Ok(crate::desugar::block_value(bound.collect(), value.clone()))
        }
        _ => Err(format!(
            "{name} takes a function and a list, such as {name}(f, xs)"
        )),
    }
}

/// 能当值传的内置函数：`key=len`、`key=abs`、`apply(str, n)`。
pub fn function_value(name: &str) -> bool {
    matches!(
        name,
        "len"
            | "abs"
            | "str"
            | "int"
            | "float"
            | "bool"
            | "round"
            | "sum"
            | "min"
            | "max"
            | "sorted"
            | "ord"
            | "chr"
            | "hex"
            | "oct"
            | "bin"
    )
}

/// 只有一个参数 `$arg` 的匿名函数。
pub fn one_argument(body: impl FnOnce(Expr) -> Expr) -> Expr {
    let body = body(Expr::Variable("$arg".into()));
    let body = vec![(Instruction::Call(body), NO_POSITION)];
    Expr::Lambda(vec![("$arg".into(), None)], None, body)
}

/// Python 的 `key=` 与 `reverse=`：用 Zamak 写的泛型函数（`std/_sort.zm`），程序用到这些关键字
/// 实参时才加载（`uses_sort_keywords`）。
pub const SORT_MODULE: &str = "std/_sort";

/// 能带 `key=` / `reverse=` 的名字：全局的 sorted、min、max，列表方法 sort、sorted、min、max。
fn keyed_name(name: &str) -> bool {
    matches!(name, "sort" | "sorted" | "min" | "max")
}

/// 这个方法调用要不要交给 `keyed_call`：只看名字和有没有关键字实参，不算类型。
pub fn keyed_method_call(expr: &Expr) -> bool {
    match expr {
        Expr::Method(_, method, args)
        | Expr::ElementMethod(_, _, _, method, args)
        | Expr::Chain(_, method, args) => {
            keyed_name(method) && args.iter().any(|arg| keyword_arg(arg).is_some())
        }
        _ => false,
    }
}

/// `sorted(xs, key=f, reverse=True)`、`xs.sort(key=f)`、`max(xs, key=f)`：改写成 std/_sort 里的
/// 泛型函数。`list` 是要排的列表（sort 传可写借用，其余只读），`rest` 是列表之后的实参。
/// `rest` 里没有关键字实参时返回 None，照原来的办法处理。全局函数在 project.rs 改写，方法在
/// 检查器与生成器的 string_call 里按接收者类型改写，三处共用这里的规则与报错。
pub fn keyed_call(name: &str, list: Expr, rest: &[Expr]) -> Option<Result<Expr, String>> {
    if !keyed_name(name) || !rest.iter().any(|arg| keyword_arg(arg).is_some()) {
        return None;
    }
    let extreme = matches!(name, "min" | "max");
    let allowed = if extreme {
        "key= and default="
    } else {
        "key= and reverse="
    };
    let mut key = None;
    let mut reverse = None;
    let mut default = None;
    for arg in rest {
        let Some((word, value)) = keyword_arg(arg) else {
            return Some(Err(keyed_usage(name)));
        };
        let slot = match word {
            "key" => &mut key,
            "reverse" if !extreme => &mut reverse,
            "default" if extreme => &mut default,
            _ => {
                return Some(Err(format!(
                    "{name} got an unexpected keyword argument {word}; it takes only {allowed}"
                )))
            }
        };
        if slot.is_some() {
            return Some(Err(format!(
                "{name} got multiple values for argument {word}"
            )));
        }
        *slot = Some(value.clone());
    }
    let mut helper = name.to_owned();
    let mut args = vec![list];
    if let Some(key) = key {
        helper += "_key";
        args.push(match key {
            // `key=d.get`：按字典里的值排。
            Expr::Field(dict, get) if get == "get" => {
                one_argument(|item| Expr::Index(dict, Box::new(item)))
            }
            key => key,
        });
    } else if !extreme {
        // 只写了 reverse=：按元素本身的顺序排。
        helper += "_reverse";
    }
    match default {
        // `max(xs, default=None)`：结果是 Option。
        Some(Expr::Field(owner, none)) if owner == "Option" && none == "None" => helper += "_none",
        Some(Expr::Variant(owner, none, _)) if owner == OPTION && none == "None" => {
            helper += "_none"
        }
        Some(default) => {
            helper += "_default";
            args.push(default);
        }
        None => {}
    }
    if !extreme {
        args.push(reverse.unwrap_or(Expr::Bool(false)));
    }
    Some(Ok(Expr::Call(format!("{SORT_MODULE}:{helper}"), args)))
}

/// 方法接收者 `xs`（局部变量或字段路径）借给 std/_sort：sort 要可写借用。本身已经是借用的
/// 参数直接传（同 `method_args`）。
pub fn keyed_receiver(path: &str, ty: Type, mutable: bool) -> Expr {
    if ty.is_reference() && !path.contains('.') {
        Expr::Variable(path.into())
    } else {
        Expr::Borrow(path.into(), mutable)
    }
}

/// `f().sort(key=g)`：排的是一个马上就丢掉的临时列表。
pub const SORT_TEMPORARY: &str = "sort changes the list in place, so call it on a variable, such as xs.sort(key=fn(x): x.age); to sort the result of a call, use sorted(...)";

/// 带关键字实参时的写法：列表在前、只有一个，后面按名字传 key= 与 reverse=。
pub fn keyed_usage(name: &str) -> String {
    if matches!(name, "min" | "max") {
        format!("{name} takes one list, then key= and default= by name, such as {name}(xs, key=fn(x): x.age)")
    } else if name == "sort" {
        "sort takes key= and reverse= by name, such as xs.sort(key=fn(x): x.age, reverse=True)"
            .into()
    } else {
        format!("{name} takes one list, then key= and reverse= by name, such as sorted(xs, key=fn(x): x.age, reverse=True)")
    }
}

/// 模块里有没有带 `key=` / `reverse=` 的排序或取最值调用：有的话 project.rs 加载 std/_sort。
/// 在解析之后、名字解析之前看语法，所以方法调用可能还是带点的 `Call("self.items.sort")`。
pub fn uses_sort_keywords(module: &mut Module) -> bool {
    let mut found = false;
    for function in module.functions.values_mut() {
        let _ = visit_exprs_mut(&mut function.body, &mut |expr| {
            let (name, args) = match expr {
                Expr::Call(name, args) => (name.rsplit('.').next().unwrap_or(name), args),
                Expr::Method(_, method, args)
                | Expr::ElementMethod(_, _, _, method, args)
                | Expr::Chain(_, method, args) => (method.as_str(), args),
                _ => return Ok(()),
            };
            found |= keyed_name(name) && args.iter().any(|arg| keyword_arg(arg).is_some());
            Ok(())
        });
    }
    found
}

/// `print(a, b, sep=", ", end="", flush=True)` 打印的内置函数：写出拼好的文字，不另加换行。
pub const PRINT_WRITE: &str = "std/_io:write";

/// `print(*xs)` 的一个实参：`$star([str(x) for x in xs])`。
const STAR: &str = "$star";

/// `print(...)` 与 `println(...)` 的打印语句：同 Python 的 print，多个值之间用 sep（默认一个
/// 空格）连成一行，改写成插值 `f"{a}, {b}"`；一个值时原样打印，没有值时打印空行。`print` 还收
/// `end=`（默认换行）和 `flush=`，写了它们就改成调用 `PRINT_WRITE`；`println` 名字就说了换行，
/// 只收 `sep=`。sep 写在每两个值之间，sep 和 end 都只收字符串字面量或变量（别的表达式会被
/// 算好几次，也不一定是字符串）。解析器（语句与匿名函数体）和 project.rs 的 `print` 改写共用。
pub fn print_instruction(callee: &str, args: Vec<Expr>) -> Result<Instruction, String> {
    let short = callee.rsplit('.').next().unwrap_or(callee);
    let python = short == "print";
    let mut values = Vec::new();
    let (mut sep, mut end, mut flush) = (None, None, None);
    let mut keywords = false;
    for arg in args {
        let Some((key, value)) = keyword_arg(&arg) else {
            if keywords {
                return Err(format!(
                    "positional argument follows keyword argument in the call to {short}; write positional arguments first"
                ));
            }
            values.push(arg);
            continue;
        };
        keywords = true;
        let text = matches!(value, Expr::Text(_) | Expr::Variable(_));
        match key {
            "end" if !python => {
                return Err(format!("{short} always ends the line, so it takes no end="))
            }
            "sep" | "end" if !text => {
                return Err(format!(
                    "{short}'s {key}= takes a string literal or a variable"
                ))
            }
            "sep" => sep = Some(value.clone()),
            "end" => end = Some(value.clone()),
            "flush" if python => flush = Some(value.clone()),
            _ if python => {
                return Err(format!(
                    "print got an unexpected keyword argument {key}; it takes only sep=, end= and flush="
                ))
            }
            _ => {
                return Err(format!(
                    "{short} got an unexpected keyword argument {key}; it takes only sep="
                ))
            }
        }
    }
    // `print("a", *xs)`：值的个数运行时才知道，都转成文字放进一个列表，再用 sep 连起来。
    let star = |value: &Expr| match value {
        Expr::Call(name, args) if name == STAR => match args.as_slice() {
            [Expr::Collect(_, name, body)] => Some((name.clone(), body.clone())),
            _ => None,
        },
        _ => None,
    };
    if let Some((name, first)) = values.iter().find_map(star) {
        let at = first[0].1;
        let mut body = Vec::new();
        for value in values {
            match star(&value) {
                Some((_, items)) => body.extend(items),
                None => {
                    let text = Expr::Format(vec![value]);
                    body.push((emitted(Collect::List, vec![text]), at));
                }
            }
        }
        let list = Expr::Collect(Collect::List, name, body);
        let sep = sep.take().unwrap_or_else(|| Expr::Text(" ".into()));
        values = vec![crate::desugar::call_on(&sep, "join", vec![list])];
    }
    let joined = |values: Vec<Expr>, sep: Option<Expr>| {
        let sep = sep.unwrap_or_else(|| Expr::Text(" ".into()));
        let mut parts = Vec::new();
        for (i, value) in values.into_iter().enumerate() {
            if i > 0 {
                parts.push(sep.clone());
            }
            parts.push(value);
        }
        parts
    };
    if end.is_some() || flush.is_some() {
        let several = values.len() > 1;
        let mut parts = joined(values, sep);
        parts.push(end.unwrap_or_else(|| Expr::Text("\n".into())));
        let text = match several {
            true => crate::order::shown(parts),
            false => Expr::Format(parts),
        };
        let flush = flush.unwrap_or(Expr::Bool(false));
        return Ok(Instruction::Call(Expr::Call(
            PRINT_WRITE.into(),
            vec![text, flush],
        )));
    }
    if values.len() <= 1 && sep.is_none() {
        let value = values.pop().unwrap_or_else(|| Expr::Text(String::new()));
        return Ok(Instruction::Print(value));
    }
    if values.is_empty() {
        return Ok(Instruction::Print(Expr::Text(String::new())));
    }
    Ok(Instruction::Print(crate::order::shown(joined(values, sep))))
}

/// 按参数表把实参排好：位置实参在前，关键字实参按名字归位，没写的参数用默认值。
/// `skip` 是已经由接收者占掉的前几个参数（方法的 self）。没有关键字实参、个数也够时原样返回，
/// 个数不对的情况留给检查器报原来的错误。
pub fn bind_args(
    name: &str,
    params: &[(String, Type)],
    defaults: &[Option<Expr>],
    args: Vec<Expr>,
    skip: usize,
) -> Result<Vec<Expr>, String> {
    let short = name.rsplit(':').next().unwrap_or(name);
    let keywords = args.iter().any(|arg| keyword_arg(arg).is_some());
    if !keywords && args.len() + skip >= params.len() {
        return Ok(args);
    }
    let names = &params[skip.min(params.len())..];
    let mut slots: Vec<Option<Expr>> = vec![None; names.len()];
    let mut positional = true;
    for (i, arg) in args.into_iter().enumerate() {
        if let Some((key, value)) = keyword_arg(&arg) {
            positional = false;
            let Some(j) = names.iter().position(|(param, _)| param == key) else {
                return Err(format!(
                    "{short} got an unexpected keyword argument {key}; its parameters are {}",
                    names
                        .iter()
                        .map(|(param, _)| param.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
            };
            if slots[j].is_some() {
                return Err(format!("{short} got multiple values for argument {key}"));
            }
            slots[j] = Some(value.clone());
        } else {
            if !positional {
                return Err(format!(
                    "positional argument follows keyword argument in the call to {short}; write positional arguments first"
                ));
            }
            if i >= slots.len() {
                return Err(format!("argument count mismatch for {name}"));
            }
            slots[i] = Some(arg);
        }
    }
    slots
        .into_iter()
        .enumerate()
        .map(|(j, slot)| match slot {
            Some(value) => Ok(value),
            None => {
                defaults.get(skip + j).cloned().flatten().ok_or_else(|| {
                    format!("missing argument {} in the call to {short}", names[j].0)
                })
            }
        })
        .collect()
}

/// `Point(1, y=2)` 的实参：没写名字的记成 `$0`、`$1`……，写了名字的照旧。
fn positional_fields(name: &str, args: Vec<Expr>) -> Result<Vec<(String, Expr)>, String> {
    let mut named = false;
    args.into_iter()
        .enumerate()
        .map(|(i, arg)| {
            if let Some((key, value)) = keyword_arg(&arg) {
                named = true;
                return Ok((key.to_owned(), value.clone()));
            }
            if named {
                return Err(format!(
                    "positional argument follows keyword argument in the call to {name}; write positional arguments first"
                ));
            }
            Ok((format!("${i}"), arg))
        })
        .collect()
}

/// 名字解析时：把 `$0`、`$1`…… 换成结构体声明里对应的字段名。
pub fn name_fields(
    name: &str,
    declaration: &Struct,
    fields: &mut [(String, Expr)],
) -> Result<(), String> {
    let given = fields.iter().filter(|(f, _)| f.starts_with('$')).count();
    if given == 0 {
        return Ok(());
    }
    if !declaration.variants.is_empty() {
        return Err(format!(
            "type mismatch: {name} is an enum; construct a variant with {name}.Variant(...)"
        ));
    }
    let declared: Vec<&str> = declaration
        .fields
        .iter()
        .map(|(field, _)| field.as_str())
        .collect();
    if given > declared.len() {
        return Err(format!(
            "type mismatch: {name} takes {} value(s) ({}), but {given} are given",
            declared.len(),
            declared.join(", ")
        ));
    }
    for (field, name) in fields.iter_mut().zip(declared) {
        if field.0.starts_with('$') {
            field.0 = name.to_owned();
        }
    }
    Ok(())
}

/// 构造时没写、声明里有默认值的字段。
pub fn default_fields(declaration: &Struct, given: &[(String, Expr)]) -> Vec<(String, Expr)> {
    let fields = declaration.fields.iter().map(|(field, _)| field);
    fields
        .filter(|field| given.iter().all(|(name, _)| name != *field))
        .filter_map(|field| Some((field.clone(), declaration.default_of(field)?.clone())))
        .collect()
}

/// 参数和字段的默认值：常量（字面量、前面的常量与运算）、枚举的变体，以及由它们组成的列表、
/// 字典、集合与元组。每次用到都是新的一份。
fn default_value(expr: &Expr, constants: &BTreeMap<String, Constant>) -> Result<Expr, String> {
    let each = |items: &[Expr]| {
        let items = items.iter().map(|item| default_value(item, constants));
        items.collect::<Result<Vec<_>, _>>()
    };
    Ok(match expr {
        Expr::Variant(owner, variant, args) => {
            Expr::Variant(owner.clone(), variant.clone(), each(args)?)
        }
        // `Color.Red`、`math.pi`：解析时是字段写法，名字解析时才知道是什么，之后再核对类型。
        Expr::Field(..) => expr.clone(),
        Expr::Array(items) => Expr::Array(each(items)?),
        Expr::SetLit(items) => Expr::SetLit(each(items)?),
        Expr::Tuple(items) => Expr::Tuple(each(items)?),
        Expr::MapLit(pairs) => Expr::MapLit(
            pairs
                .iter()
                .map(|(key, value)| {
                    let key = default_value(key, constants)?;
                    Ok((key, default_value(value, constants)?))
                })
                .collect::<Result<_, String>>()?,
        ),
        _ => fold(expr, constants).map_err(|_| {
            "a default value is a constant, such as 5, \"text\", [], (0, 0), Color.Red or None"
        })?,
    })
}

/// `extern fn` 能用的参数与返回类型：数值、布尔、只读字符串参数（C 侧是 `const char *`）、
/// 返回字符串（从 C 的 `const char *` 复制一份）。
pub fn extern_signature(name: &str, params: &[(String, Type)], result: Type) -> Result<(), String> {
    for (param, ty) in params {
        if !matches!(
            ty,
            Type::Int
                | Type::Float
                | Type::Bool
                | Type::Shared
                | Type::ListRef(Elem::Byte, _)
                | Type::RecordRef(_, _)
        ) {
            return Err(format!(
                "unsupported type for parameter {param} of extern fn {name}; extern functions take i64, f64, bool, &string, &bytes, &mut bytes or a C handle such as &Db"
            ));
        }
    }
    if !matches!(
        result,
        Type::Unit | Type::Int | Type::Float | Type::Bool | Type::Owned | Type::Record(_)
    ) {
        return Err(format!(
            "unsupported return type for extern fn {name}; extern functions return nothing, i64, f64, bool, string or Option[Db] for a C handle"
        ));
    }
    Ok(())
}

/// 泛型函数的类型参数在类型里写成一个特殊的结构体编号。
pub fn type_param(name: &str) -> u64 {
    let id = record_id(&format!("$param:{name}"));
    PARAMS.write().expect("type parameters").insert(id);
    id
}
static PARAMS: std::sync::RwLock<BTreeSet<u64>> = std::sync::RwLock::new(BTreeSet::new());

/// 类型里还有没换成具体类型的类型参数（泛型模板里的类型）。
pub fn mentions_param(ty: Type) -> bool {
    let params = PARAMS.read().expect("type parameters");
    mentions_any(ty, &params)
}

/// 类型里是否用到 `params` 中的某个类型参数。
fn mentions_any(ty: Type, params: &BTreeSet<u64>) -> bool {
    fn walk(ty: Type, params: &BTreeSet<u64>) -> bool {
        match ty {
            Type::Record(id) | Type::RecordRef(id, _) => {
                params.contains(&id)
                    || tuple_fields(id)
                        .is_some_and(|fields| fields.into_iter().any(|f| walk(f, params)))
                    || instance_of(id)
                        .is_some_and(|(_, args, _)| args.into_iter().any(|a| walk(a, params)))
            }
            Type::List(elem) | Type::ListRef(elem, _) => walk(elem.ty(), params),
            Type::Map(_, value) | Type::MapRef(_, value, _) => walk(value.ty(), params),
            Type::Func(id) | Type::FuncRef(id) => {
                let (args, result) = func_sig(id);
                args.into_iter().chain([result]).any(|ty| walk(ty, params))
            }
            _ => false,
        }
    }
    walk(ty, params)
}

/// 已生成的泛型函数副本：名字 → 函数。链接时放进函数表。
static INSTANCES: std::sync::RwLock<BTreeMap<String, Function>> =
    std::sync::RwLock::new(BTreeMap::new());

/// 泛型函数副本的类型实参：实例名 `main:f[Record(…)]` → `[P]`，报错时写成 `f[P]`。
static INSTANCE_ARGS: std::sync::RwLock<BTreeMap<String, Vec<Type>>> =
    std::sync::RwLock::new(BTreeMap::new());

/// 谁要了这个副本：实例名 → （请求它的函数, 那条语句的位置）。副本出错时 `function_error`
/// 顺着它找回用户自己的代码。副本是共用的，一次检查里只记第一次请求。
static INSTANCE_SITES: std::sync::RwLock<BTreeMap<String, (String, SourcePosition)>> =
    std::sync::RwLock::new(BTreeMap::new());

/// 每次检查项目前清空 `INSTANCE_SITES`：副本表在语言服务器里一直留着，用户改了代码以后，
/// 要这个副本的语句换了位置，旧的记录会指错行。
pub fn forget_instance_sites() {
    INSTANCE_SITES.write().expect("instance sites").clear();
}

/// 记下当前的 `SITE` 要了 `instance`，新生成和复用的副本都记。
fn note_site(instance: &str) {
    if let Some(site) = SITE.with(|site| site.borrow().clone()) {
        INSTANCE_SITES
            .write()
            .expect("instance sites")
            .entry(instance.to_owned())
            .or_insert(site);
    }
}

thread_local! {
    /// 正在检查或改写的函数与语句位置，`instance_full` 生成新副本时记进 `INSTANCE_SITES`。
    static SITE: std::cell::RefCell<Option<(String, SourcePosition)>> =
        const { std::cell::RefCell::new(None) };
    /// 检查当前函数时新生成的泛型副本。
    static CREATED: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
    /// 正在改写的外部副本（模板在库里或另一个文件里）嵌套了几层：只有最外层（用户直接调用的
    /// 那个）在报错前写上副本名。
    static FOREIGN_DEPTH: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// 删掉检查当前函数时新生成的泛型副本。
fn forget_created() {
    let mut instances = INSTANCES.write().expect("instance table");
    for name in CREATED.with(|created| created.take()) {
        instances.remove(&name);
    }
}

/// 在 `function` 里做事期间把 `SITE` 设成它，结束（包括出错返回）时恢复原值。
struct SiteGuard(Option<(String, SourcePosition)>);

impl SiteGuard {
    fn enter(function: &str, position: SourcePosition) -> SiteGuard {
        SiteGuard(SITE.with(|site| site.replace(Some((function.to_owned(), position)))))
    }
}

impl Drop for SiteGuard {
    fn drop(&mut self) {
        SITE.with(|site| *site.borrow_mut() = self.0.take());
    }
}

/// 当前函数里的语句换了：之后生成的副本记在这一行。
fn site_at(position: SourcePosition) {
    SITE.with(|site| {
        if let Some((_, at)) = site.borrow_mut().as_mut() {
            *at = position;
        }
    });
}

/// 改写外部副本的函数体期间多算一层 `FOREIGN_DEPTH`。
struct ForeignLevel;

impl ForeignLevel {
    fn enter() -> ForeignLevel {
        FOREIGN_DEPTH.with(|depth| depth.set(depth.get() + 1));
        ForeignLevel
    }
}

impl Drop for ForeignLevel {
    fn drop(&mut self) {
        FOREIGN_DEPTH.with(|depth| depth.set(depth.get() - 1));
    }
}

/// 改写外部副本的函数体时出的错：去掉那个文件里的位置，由外层按用户那次调用的位置重新标；
/// 最外层（用户直接调用的副本）在前面写上副本名，例如 `json.decode[ui.Label]: ...`。
fn from_elsewhere(instance: &str, error: String, outermost: bool) -> String {
    let error = match error.split_once(": ") {
        Some((position, rest)) if position.starts_with("line ") => rest.to_owned(),
        _ => error,
    };
    if !outermost {
        return error;
    }
    let structs: BTreeMap<String, Struct> = STRUCT_TABLE
        .read()
        .expect("struct table")
        .values()
        .cloned()
        .collect();
    format!("{}: {error}", function_label(instance, &structs))
}

/// 报错开头的函数：普通函数是 `模块:函数`；泛型副本写成 `模块:f[P]`。副本的模块只供
/// project.rs 找到文件，找到后由 `located_function` 去掉。
fn report_head(name: &str, structs: &BTreeMap<String, Struct>) -> String {
    if INSTANCE_ARGS
        .read()
        .expect("instance args")
        .contains_key(name)
    {
        let module = name.split(':').next().unwrap_or(name);
        format!("{module}:{}", function_label(name, structs))
    } else {
        name.to_owned()
    }
}

/// 检查一个函数出错时的整条报错。标准库或依赖包里泛型函数的副本出错时，用户改不了库的代码，
/// 库里的行号对他没有用：顺着“谁要了这个副本”往回找到用户自己的语句，报在那里，并写出用户
/// 调用的是哪个副本（`json.decode[ui.Label]: ...`）。找不到时报在库的文件和行上。
fn function_error(
    name: &str,
    (line, column): SourcePosition,
    error: &str,
    structs: &BTreeMap<String, Struct>,
) -> String {
    let error = &error
        .replace(DOT_STEP, "[..]")
        .replace(&format!(".{PAYLOAD}"), "");
    let instance = |name: &str| {
        INSTANCE_ARGS
            .read()
            .expect("instance args")
            .contains_key(name)
    };
    let module = |name: &str| name.split(':').next().unwrap_or(name).to_owned();
    if instance(name) && library_module(&module(name)) {
        let sites = INSTANCE_SITES.read().expect("instance sites");
        let mut current = name.to_owned();
        let mut label = function_label(name, structs);
        // 请求者总是比副本先生成，所以链上不会有环；步数上限只是保险。
        for _ in 0..=sites.len() {
            let Some((requester, (line, column))) = sites.get(&current) else {
                break;
            };
            if !library_module(&module(requester)) {
                let head = report_head(requester, structs);
                let error = keyed_error(&current, error, structs).unwrap_or_else(|| error.into());
                return format!("line {line}, column {column}: {head}: {label}: {error}");
            }
            // 库里普通函数要的副本：是库自己的问题，报在库里。
            if !instance(requester) {
                break;
            }
            label = function_label(requester, structs);
            current = requester.clone();
        }
    }
    let head = report_head(name, structs);
    format!("line {line}, column {column}: {head}: {error}")
}

/// `sorted(xs, key=f)` 的 f 返回了没有顺序的值：std/_sort 里比较 key 的 `<` 报错，可用户没写过
/// `<`，改成说 key= 要返回什么、这个 key 返回的是什么。
fn keyed_error(instance: &str, error: &str, structs: &BTreeMap<String, Struct>) -> Option<String> {
    if !instance.starts_with(&format!("{SORT_MODULE}:")) {
        return None;
    }
    let args = INSTANCE_ARGS.read().expect("instance args");
    // `sorted(pairs, reverse=True)` 没有键：std/_sort 里调的是 sort，报错用用户写的名字。
    if args.get(instance)?.len() == 1 {
        let rest = error.strip_prefix("type mismatch: sort ")?;
        return Some(format!("type mismatch: {} {rest}", called(instance)));
    }
    let key = type_text(*args.get(instance)?.get(1)?, structs);
    // 元组键里有一项比不了：说是哪一项，`<` 是 std/_sort 里的写法，用户没写过。
    if let Some((_, item)) = error.split_once(" item by item, and ") {
        let item = item.split_once("; ").map_or(item, |(item, _)| item);
        return Some(format!(
            "key= must return a value with an order; this key returns {key}, and {item}"
        ));
    }
    error.contains(" only support == and !=").then(|| format!(
        "key= must return a value with an order: i64, f64, bool, string, a tuple or list of these, or a struct that defines __lt__; this key returns {key}"
    ))
}

/// 报错开头标出的函数名：泛型函数的副本写成用户看得懂的 `f[P]`、`json.encode[Store]`
/// （实例名里方括号中是内部的类型编号）。其他函数原样返回，由显示层按需去掉模块名。
fn function_label(name: &str, structs: &BTreeMap<String, Struct>) -> String {
    let args = INSTANCE_ARGS.read().expect("instance args");
    match args.get(name) {
        // 用户写的是 `sorted(xs, key=f)`，没有写类型实参：只写 sorted。
        Some(_) if name.starts_with(&format!("{SORT_MODULE}:")) => called(name),
        Some(types) => {
            let types: Vec<String> = types.iter().map(|ty| type_text(*ty, structs)).collect();
            format!("{}[{}]", called(name), types.join(", "))
        }
        None => name.to_owned(),
    }
}

pub fn instances() -> Vec<(String, Function)> {
    INSTANCES
        .read()
        .expect("instance table")
        .iter()
        .map(|(name, function)| (name.clone(), function.clone()))
        .collect()
}

pub fn instance_count() -> usize {
    INSTANCES.read().expect("instance table").len()
}

/// 列表元素或字典值对应的 Elem。
pub fn elem_from(ty: Type) -> Option<Elem> {
    Some(match ty {
        Type::Int => Elem::Int,
        Type::Float => Elem::Float,
        Type::Bool => Elem::Bool,
        Type::Owned => Elem::Str,
        Type::Record(id) => Elem::Record(id),
        Type::List(_) | Type::Map(_, _) => nest(ty),
        Type::Func(id) => Elem::Func(id),
        _ => return None,
    })
}

/// 按实参类型推断类型参数：在形参类型里找到类型参数出现的位置，对上实参类型的同一位置。
fn unify(pattern: Type, actual: Type, params: &BTreeSet<u64>, map: &mut BTreeMap<u64, Type>) {
    match (pattern, actual) {
        (Type::Record(id), _) if params.contains(&id) => {
            map.entry(id).or_insert(actual);
        }
        // `Option[T]` 收到 `5`：值会包成 Some，所以 T 是 i64。
        (Type::Record(_), _)
            if option_inner(pattern).is_some() && option_inner(actual).is_none() =>
        {
            if let Some(inner) = option_inner(pattern) {
                let actual = actual.borrowable().map_or(actual, |(owned, _)| owned);
                unify(inner, actual, params, map);
            }
        }
        (Type::List(p), Type::List(a)) => unify_elem(p, a, params, map),
        (Type::Func(p) | Type::FuncRef(p), Type::Func(a) | Type::FuncRef(a)) => {
            let ((p_args, p_result), (a_args, a_result)) = (func_sig(p), func_sig(a));
            for (p, a) in p_args.into_iter().zip(a_args).chain([(p_result, a_result)]) {
                // `fn(&T)` 对上 `fn(&string)`：按借用的目标类型推断。
                let p = p.borrowable().map_or(p, |(owned, _)| owned);
                let a = a.borrowable().map_or(a, |(owned, _)| owned);
                unify(p, a, params, map);
            }
        }
        (Type::Map(_, p), Type::Map(_, a)) => unify_elem(p, a, params, map),
        (Type::Record(p), Type::Record(a)) | (Type::RecordRef(p, _), Type::RecordRef(a, _)) => {
            if let (Some(p), Some(a)) = (tuple_fields(p), tuple_fields(a)) {
                for (p, a) in p.into_iter().zip(a) {
                    unify(p, a, params, map);
                }
            }
            // 同一个泛型类型的两个实例：`Option[T]` 对上 `Option[Int]`，按位置推断类型实参。
            if let (Some((p_owner, p_args, _)), Some((a_owner, a_args, _))) =
                (instance_of(p), instance_of(a))
            {
                if p_owner == a_owner {
                    for (p, a) in p_args.into_iter().zip(a_args) {
                        unify(p, a, params, map);
                    }
                }
            }
        }
        _ => {}
    }
}

fn unify_elem(pattern: Elem, actual: Elem, params: &BTreeSet<u64>, map: &mut BTreeMap<u64, Type>) {
    match (pattern, actual) {
        (Elem::Nested(p), Elem::Nested(a)) => unify(nested(p), nested(a), params, map),
        _ => unify(pattern.ty(), actual.ty(), params, map),
    }
}

/// 把类型参数换成具体类型。`&T` 遇到 i64、f64、bool 时按值传；`&mut T` 不能是这三种。
fn substitute(ty: Type, map: &BTreeMap<u64, Type>) -> Result<Type, String> {
    Ok(match ty {
        Type::Record(id) if map.contains_key(&id) => map[&id],
        Type::RecordRef(id, mutable) if map.contains_key(&id) => match map[&id] {
            concrete @ (Type::Int | Type::Float | Type::Bool | Type::Func(_)) if !mutable => {
                concrete
            }
            concrete => borrow_of(concrete, mutable).ok_or_else(|| {
                format!("type mismatch: &mut T cannot be {concrete:?}; numbers and booleans are passed by value")
            })?,
        },
        Type::Func(id) | Type::FuncRef(id) => {
            let (args, result) = func_sig(id);
            let args = args
                .into_iter()
                .map(|arg| substitute(arg, map))
                .collect::<Result<Vec<_>, _>>()?;
            let error = func_error(id).map(|error| substitute(error, map)).transpose()?;
            let id = func_type_full(args, substitute(result, map)?, error);
            if matches!(ty, Type::Func(_)) {
                Type::Func(id)
            } else {
                Type::FuncRef(id)
            }
        }
        Type::Record(id) => Type::Record(substituted_record(id, map)?),
        Type::RecordRef(id, mutable) => Type::RecordRef(substituted_record(id, map)?, mutable),
        Type::List(elem) => Type::List(substitute_elem(elem, map)?),
        Type::ListRef(elem, mutable) => Type::ListRef(substitute_elem(elem, map)?, mutable),
        Type::Map(key, value) => Type::Map(key, substitute_elem(value, map)?),
        Type::MapRef(key, value, mutable) => {
            Type::MapRef(key, substitute_elem(value, map)?, mutable)
        }
        other => other,
    })
}

/// 元组与泛型实例里的类型参数也要换掉；普通结构体原样返回。
fn substituted_record(id: u64, map: &BTreeMap<u64, Type>) -> Result<u64, String> {
    if let Some(fields) = tuple_fields(id) {
        return substituted_tuple(fields, map);
    }
    if let Some((template, args, _)) = instance_of(id) {
        let args = args
            .into_iter()
            .map(|arg| substitute(arg, map))
            .collect::<Result<Vec<_>, _>>()?;
        return Ok(struct_instance(&template, args));
    }
    Ok(id)
}

fn substituted_tuple(fields: Vec<Type>, map: &BTreeMap<u64, Type>) -> Result<u64, String> {
    let fields = fields
        .into_iter()
        .map(|field| substitute(field, map))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(linked_tuple(fields))
}

fn substitute_elem(elem: Elem, map: &BTreeMap<u64, Type>) -> Result<Elem, String> {
    match elem {
        Elem::Record(_) | Elem::Nested(_) => {
            let ty = substitute(elem.ty(), map)?;
            elem_from(ty).ok_or_else(|| format!("unsupported element type {ty:?}"))
        }
        other => Ok(other),
    }
}

/// 函数体里写着类型的地方（`let x: T = ...`，包括 if/循环/match/catch 里的）换成具体类型。
fn substitute_block(block: &mut Block, map: &BTreeMap<u64, Type>) -> Result<(), String> {
    for (instruction, _) in block {
        match instruction {
            Instruction::Let(_, _, annotation, value) => {
                if let Some(ty) = annotation {
                    *ty = substitute(*ty, map)?;
                }
                substitute_catch(value, map)?;
            }
            Instruction::If(cond, yes, no) => {
                substitute_catch(cond, map)?;
                substitute_block(yes, map)?;
                substitute_block(no, map)?;
            }
            Instruction::While(cond, body) => {
                substitute_catch(cond, map)?;
                substitute_block(body, map)?;
            }
            Instruction::For(_, start, end, body) => {
                substitute_catch(start, map)?;
                substitute_catch(end, map)?;
                substitute_block(body, map)?;
            }
            Instruction::Each(_, _, _, _, _, body) => substitute_block(body, map)?,
            Instruction::Match(scrutinee, arms) => {
                substitute_catch(scrutinee, map)?;
                for (_, body) in arms {
                    substitute_block(body, map)?;
                }
            }
            Instruction::AssignIndex(_, index, value)
            | Instruction::AssignIndexField(_, index, _, value) => {
                substitute_catch(index, map)?;
                substitute_catch(value, map)?;
            }
            Instruction::Print(value)
            | Instruction::Call(value)
            | Instruction::Fail(value)
            | Instruction::Assign(_, value)
            | Instruction::Rebind(_, value)
            | Instruction::AssignField(_, _, value)
            | Instruction::Return(Some(value))
            | Instruction::Unpack(_, _, value) => substitute_catch(value, map)?,
            _ => {}
        }
    }
    Ok(())
}

fn substitute_catch(expr: &mut Expr, map: &BTreeMap<u64, Type>) -> Result<(), String> {
    match expr {
        Expr::WithTypes(types, inner) => {
            for ty in types.iter_mut() {
                *ty = substitute(*ty, map)?;
            }
            substitute_catch(inner, map)?;
        }
        Expr::Catch(inner, _, block) => {
            substitute_catch(inner, map)?;
            substitute_block(block, map)?;
        }
        Expr::Collect(_, _, block) => substitute_block(block, map)?,
        Expr::Lambda(params, result, block) => {
            for (_, ty) in params.iter_mut() {
                if let Some(ty) = ty {
                    *ty = substitute(*ty, map)?;
                }
            }
            if let Some(result) = result {
                *result = substitute(*result, map)?;
            }
            substitute_block(block, map)?;
        }
        Expr::Call(_, args)
        | Expr::Apply(_, args)
        | Expr::Method(_, _, args)
        | Expr::Variant(_, _, args)
        | Expr::Array(args)
        | Expr::Tuple(args)
        | Expr::Format(args)
        | Expr::SetLit(args) => {
            for arg in args {
                substitute_catch(arg, map)?;
            }
        }
        Expr::Chain(inner, _, args)
        | Expr::Invoke(inner, args)
        | Expr::ElementMethod(_, inner, _, _, args) => {
            substitute_catch(inner, map)?;
            for arg in args {
                substitute_catch(arg, map)?;
            }
        }
        Expr::Try(inner)
        | Expr::Unary(_, inner)
        | Expr::ByteLen(inner)
        | Expr::CharLen(inner)
        | Expr::Formatted(inner, _)
        | Expr::Index(_, inner)
        | Expr::IndexField(_, inner, _)
        | Expr::BorrowIndex(_, inner, _, _) => substitute_catch(inner, map)?,
        Expr::Binary(_, a, b) | Expr::StringEqual(a, b) => {
            substitute_catch(a, map)?;
            substitute_catch(b, map)?;
        }
        Expr::If(a, b, c) => {
            substitute_catch(a, map)?;
            substitute_catch(b, map)?;
            substitute_catch(c, map)?;
        }
        Expr::Record(_, fields) => {
            for (_, value) in fields {
                substitute_catch(value, map)?;
            }
        }
        Expr::MapLit(entries) => {
            for (k, v) in entries {
                substitute_catch(k, map)?;
                substitute_catch(v, map)?;
            }
        }
        Expr::Match(scrutinee, arms) => {
            substitute_catch(scrutinee, map)?;
            for (_, arm) in arms {
                substitute_catch(arm, map)?;
            }
        }
        Expr::Field(..)
        | Expr::Text(_)
        | Expr::Variable(_)
        | Expr::Borrow(..)
        | Expr::Int(_)
        | Expr::Float(_)
        | Expr::Bool(_)
        | Expr::FnRef(_) => {}
    }
    Ok(())
}

/// 泛型函数当值用（`let f: fn(i64) -> i64 = identity`）：按期望的函数类型的参数推断类型参数，
/// 返回专门副本的名字。检查器与生成器共用。
pub fn generic_value(
    functions: &BTreeMap<String, Function>,
    name: &str,
    expected: u64,
) -> Result<String, String> {
    let actuals: Vec<Option<Type>> = func_sig(expected)
        .0
        .into_iter()
        .map(|ty| Some(ty.borrowable().map_or(ty, |(owned, _)| owned)))
        .collect();
    instance(functions, name, &actuals)
}

/// 调用泛型函数：按实参类型（已去掉借用）推断类型参数，返回专门副本的名字，没生成过就生成。
/// 不是泛型函数时原样返回名字。
pub fn instance(
    functions: &BTreeMap<String, Function>,
    name: &str,
    actuals: &[Option<Type>],
) -> Result<String, String> {
    instance_with(functions, name, actuals, &|_, _| None)
}

/// 同 `instance`；`late(i, 参数类型)` 给出第 i 个实参（没写参数类型的匿名函数）在这些参数类型下
/// 的函数类型：先用其他实参推断出的类型参数补全它的参数，再用它的返回类型推断剩下的。
pub fn instance_with(
    functions: &BTreeMap<String, Function>,
    name: &str,
    actuals: &[Option<Type>],
    late: &dyn Fn(usize, Vec<Type>) -> Option<Type>,
) -> Result<String, String> {
    instance_full(functions, name, actuals, late, None, &[], 0)
}

/// 同 `instance_with`，但支持在调用处显式指定类型实参（`f[T](x)`）。
pub fn instance_explicit(
    functions: &BTreeMap<String, Function>,
    name: &str,
    actuals: &[Option<Type>],
    late: &dyn Fn(usize, Vec<Type>) -> Option<Type>,
    explicit: &[Type],
) -> Result<String, String> {
    instance_full(functions, name, actuals, late, None, explicit, 0)
}

/// 同 `instance_with`；`expected` 是调用处期望的结果类型（`let q: Queue[i64] = queue()` 的标注），
/// 用来推断只出现在返回类型里的类型参数；`explicit` 是调用处显式写的类型实参，`skip` 是接收者
/// 结构体自己的类型参数个数。
fn instance_full(
    functions: &BTreeMap<String, Function>,
    name: &str,
    actuals: &[Option<Type>],
    late: &dyn Fn(usize, Vec<Type>) -> Option<Type>,
    expected: Option<Type>,
    explicit: &[Type],
    skip: usize,
) -> Result<String, String> {
    let short = name.split_once(':').map_or(name, |(_, n)| n);
    let Some(template) = functions.get(name) else {
        return Ok(name.to_owned());
    };
    if template.generics.is_empty() {
        if !explicit.is_empty() {
            return Err(format!("{short} does not take type arguments"));
        }
        return Ok(name.to_owned());
    }
    let params: BTreeSet<u64> = template.generics.iter().map(|g| type_param(g)).collect();
    let mut map = BTreeMap::new();
    if !explicit.is_empty() {
        let available = template.generics.len().saturating_sub(skip);
        if available == 0 {
            return Err(format!("{short} does not take type arguments"));
        }
        if explicit.len() != available {
            return Err(format!(
                "type argument count mismatch for {short}: it takes {available}"
            ));
        }
        for (generic, ty) in template.generics[skip..].iter().zip(explicit) {
            map.insert(type_param(generic), *ty);
        }
    }
    for ((_, pattern), actual) in template.params.iter().zip(actuals) {
        let pattern = pattern.borrowable().map_or(*pattern, |(owned, _)| owned);
        if let Some(actual) = actual {
            unify(pattern, *actual, &params, &mut map);
        }
    }
    for (index, ((_, pattern), actual)) in template.params.iter().zip(actuals).enumerate() {
        let (Type::Func(id) | Type::FuncRef(id), None) = (pattern, actual) else {
            continue;
        };
        let known: Result<Vec<Type>, String> = func_sig(*id)
            .0
            .into_iter()
            .map(|arg| substitute(arg, &map))
            .collect();
        let Ok(known) = known else { continue };
        if known.iter().any(|arg| mentions_param(*arg)) {
            continue;
        }
        if let Some(actual) = late(index, known) {
            unify(*pattern, actual, &params, &mut map);
        }
    }
    if let Some(expected) = expected {
        unify(template.result, expected, &params, &mut map);
    }
    let mut types = Vec::new();
    let mut args = Vec::new();
    for generic in &template.generics {
        let ty = map.get(&type_param(generic)).ok_or_else(|| {
            // std/_sort 的类型参数是用户看不见的：说他写的 sorted(..., key=...) 哪里不对。
            if name.starts_with(&format!("{SORT_MODULE}:")) {
                let user = called(name);
                return if generic == "T" {
                    format!("{user} takes a list, a set, a dict or a string")
                } else {
                    "key= takes a fn that gets one item and returns its key, such as key=fn(x): x.age".to_owned()
                };
            }
            let short = name.split_once(':').map_or(name, |(_, n)| n);
            format!("cannot infer {generic} for {short}: {generic} must appear in a parameter type, or in the type annotation of the variable that takes the result, such as let x: Box[i64] = {short}()")
        })?;
        if matches!(ty, Type::ArrayInt(_)) {
            return Err(format!(
                "type mismatch: {generic} cannot be a fixed array; use a list, such as let xs: [i64] = [1, 2]"
            ));
        }
        if matches!(ty, Type::FuncRef(_)) {
            return Err(format!(
                "type mismatch: {generic} cannot be a function parameter that may capture local variables; give the parameter a function type instead"
            ));
        }
        types.push(format!("{ty:?}"));
        args.push(*ty);
    }
    for (generic, bound) in &template.bounds {
        let actual = map
            .get(&type_param(generic))
            .copied()
            .expect("inferred above");
        let Type::Record(interface) = bound else {
            continue;
        };
        if let Err(error) = implements(functions, actual, *interface) {
            let short = name.split_once(':').map_or(name, |(_, n)| n);
            return Err(format!(
                "{short} needs {generic} to satisfy the bound: {error}"
            ));
        }
    }
    let instance = format!("{name}[{}]", types.join(", "));
    note_site(&instance);
    if INSTANCES
        .read()
        .expect("instance table")
        .contains_key(&instance)
    {
        return Ok(instance);
    }
    INSTANCE_ARGS
        .write()
        .expect("instance args")
        .insert(instance.clone(), args);
    let mut function = template.clone();
    function.generics.clear();
    for (_, ty) in &mut function.params {
        *ty = substitute(*ty, &map)?;
    }
    function.result = substitute(function.result, &map)?;
    if let Some(error) = &mut function.error {
        *error = substitute(*error, &map)?;
    }
    substitute_block(&mut function.body, &map)?;
    // `json.to_json[T]` 与 `json.from_json[T]`：函数体按 T 的结构合成。
    if let Some(generic) = template.generics.first() {
        if let Some(body) = derive_json(name, map[&type_param(generic)])? {
            function.body = body;
        }
    }
    CREATED.with(|created| created.borrow_mut().push(instance.clone()));
    // 先登记副本再改写函数体：函数体里又要这个副本时（递归的类型）直接用它，不会无限展开。
    INSTANCES
        .write()
        .expect("instance table")
        .insert(instance.clone(), function.clone());
    // 副本里的 `thread.spawn` 与按标注推断的调用：类型参数换成具体类型之后才能改写。
    // 模板在库里，或者在项目的另一个文件里时，函数体里的行号不属于请求者的文件。
    let module = name.split(':').next().unwrap_or(name);
    let requester = SITE.with(|site| {
        site.borrow()
            .as_ref()
            .map(|(function, _)| function.split(':').next().unwrap_or(function).to_owned())
    });
    let foreign = library_module(module) || requester.is_some_and(|other| other != module);
    let outermost = FOREIGN_DEPTH.with(|depth| depth.get()) == 0;
    let rewritten = {
        let _site = SiteGuard::enter(&instance, template.position);
        let _level = foreign.then(ForeignLevel::enter);
        rewrite_block(functions, &mut function.body)
    };
    if let Err(error) = rewritten {
        // 没改写完的副本不留在表里：否则下一轮检查会再查一遍它的函数体，同一处报两次。
        INSTANCES.write().expect("instance table").remove(&instance);
        return Err(if foreign {
            from_elsewhere(&instance, error, outermost)
        } else {
            error
        });
    }
    INSTANCES
        .write()
        .expect("instance table")
        .insert(instance.clone(), function);
    Ok(instance)
}

const JSON: &str = "std/json:Json";
const TO_JSON: &str = "std/json:to_json";
const FROM_JSON: &str = "std/json:from_json";
const SHAPE: &str = "std/json:shape";

/// `json.shape(sample)` 的种类名：bool、int、float、string、list:种类、option:种类，结构体是
/// struct，其他（字典、枚举、函数值……）是 other。std/cli 按它读命令行。
fn shape_kind(ty: Type, table: &StructTable) -> String {
    match ty {
        Type::Int => "int".into(),
        Type::Float => "float".into(),
        Type::Bool => "bool".into(),
        Type::Owned => "string".into(),
        Type::List(elem) if elem != Elem::Byte => format!("list:{}", shape_kind(elem.ty(), table)),
        Type::Record(id) => match table.get(&id) {
            Some((record, structure)) if record.starts_with(&format!("{OPTION}[")) => {
                let inner = structure.fields.get(1).map_or(Type::Unit, |(_, ty)| *ty);
                format!("option:{}", shape_kind(inner, table))
            }
            Some((_, structure))
                if structure.variants.is_empty()
                    && structure.handle.is_none()
                    && !structure.interface =>
            {
                "struct".into()
            }
            _ => "other".into(),
        },
        _ => "other".into(),
    }
}

/// `json.shape[T]` 的函数体：结构体是 `{"字段": "种类", ...}`（按声明顺序），有默认值的字段是
/// `["种类", 默认值]`；其他类型是种类名。
fn derive_shape(ty: Type) -> Block {
    let at: SourcePosition = (1, 1);
    let table = STRUCT_TABLE.read().expect("struct table").clone();
    let json = |variant: &str, args: Vec<Expr>| Expr::Variant(JSON.into(), variant.into(), args);
    let text = |value: &str| Expr::Text(value.to_owned());
    let ret = |expr: Expr| (Instruction::Return(Some(expr)), at);
    let structure = match ty {
        Type::Record(id) if shape_kind(ty, &table) == "struct" => &table[&id].1,
        _ => return vec![ret(json("Str", vec![text(&shape_kind(ty, &table))]))],
    };
    let mut body = vec![(
        Instruction::Let(
            "fields".into(),
            true,
            Some(Type::Map(Elem::Str, Elem::Record(record_id(JSON)))),
            Expr::MapLit(Vec::new()),
        ),
        at,
    )];
    for (field, field_ty) in &structure.fields {
        let mut shape = json("Str", vec![text(&shape_kind(*field_ty, &table))]);
        if let Some(default) = structure.default_of(field) {
            let local = format!("d_{field}");
            let value = Expr::Call(TO_JSON.into(), vec![Expr::Variable(local.clone())]);
            body.push((
                Instruction::Let(local, false, Some(*field_ty), default.clone()),
                at,
            ));
            shape = json("Array", vec![Expr::Array(vec![shape, value])]);
        }
        body.push((
            Instruction::AssignIndex("fields".into(), text(field), shape),
            at,
        ));
    }
    body.push(ret(json("Object", vec![Expr::Variable("fields".into())])));
    body
}

/// 按类型合成 `json.to_json[T]`（参数 `value: &T`，返回 Json）与 `json.from_json[T]`（参数
/// `value: &Json`，返回 `T!string`）的函数体。结构体是对象，列表是数组，字典是对象，Option 是 null
/// 或值，只有名字的枚举变体是字符串、带载荷的是 `{"type": 变体名, 字段...}`。其他函数返回 None。
fn derive_json(name: &str, ty: Type) -> Result<Option<Block>, String> {
    if name == SHAPE {
        return Ok(Some(derive_shape(ty)));
    }
    if name != TO_JSON && name != FROM_JSON {
        return Ok(None);
    }
    let at: SourcePosition = (1, 1);
    let var = |name: &str| Expr::Variable(name.to_owned());
    let text = |value: &str| Expr::Text(value.to_owned());
    let json = |variant: &str, args: Vec<Expr>| Expr::Variant(JSON.into(), variant.into(), args);
    let to = |arg: Expr| Expr::Call(TO_JSON.into(), vec![arg]);
    let from = |arg: Expr| Expr::Call(FROM_JSON.into(), vec![arg]);
    let method = |receiver: &str, method: &str, args: Vec<Expr>| {
        Expr::Method(receiver.to_owned(), method.to_owned(), args)
    };
    let tried = |expr: Expr| Expr::Try(Box::new(expr));
    let ret = |expr: Expr| (Instruction::Return(Some(expr)), at);
    let json_type = Type::Record(record_id(JSON));
    let fields_type = Type::Map(Elem::Str, Elem::Record(record_id(JSON)));
    let short = |ty: Type| -> String {
        let table = STRUCT_TABLE.read().expect("struct table");
        let structs: BTreeMap<String, Struct> = table.values().cloned().collect();
        type_text(ty, &structs)
    };
    // `let one: T = from_json(source) catch e: fail ...`：出错时在错误前面加上位置，拼成
    // `[0].tags[1]: the JSON value is not a string` 这样的路径（内层的错误以路径开头时直接接上）。
    let read = |binding: &str, target: Type, source: Expr, place: Vec<Expr>| {
        let mut joined = place.clone();
        joined.push(var("e"));
        let mut labelled = place;
        labelled.push(text(": "));
        labelled.push(var("e"));
        let nested = Expr::Binary(
            "||".into(),
            Box::new(Expr::Method(
                "e".into(),
                "starts_with".into(),
                vec![text("[")],
            )),
            Box::new(Expr::Method(
                "e".into(),
                "starts_with".into(),
                vec![text(".")],
            )),
        );
        let message = Expr::If(
            Box::new(nested),
            Box::new(Expr::Format(joined)),
            Box::new(Expr::Format(labelled)),
        );
        (
            Instruction::Let(
                binding.to_owned(),
                false,
                Some(target),
                Expr::Catch(
                    Box::new(from(source)),
                    "e".into(),
                    vec![(Instruction::Fail(message), at)],
                ),
            ),
            at,
        )
    };
    let unsupported = |ty: Type| {
        Err(format!(
            "type mismatch: {} cannot be converted to or from JSON; use numbers, booleans, strings, lists, maps with string or i64 keys, structs, enums and Option",
            short(ty)
        ))
    };
    let table = STRUCT_TABLE.read().expect("struct table").clone();
    // 合成的函数体替调用者读写字段，不受私有字段限制（`Checker::derived`）。标准库与依赖包里
    // 有私有字段的结构体只能由它的模块构造、读取，所以不为它们合成，同 Python 的
    // `json.dumps(date)` 报 TypeError。嵌套在别的类型里时，它自己的副本会在这里被拒绝。
    if let Type::Record(id) = ty {
        if let Some((key, structure)) = table.get(&id) {
            let owner = struct_module(key);
            if structure.variants.is_empty()
                && structure
                    .fields
                    .iter()
                    .any(|(field, _)| field.starts_with('_'))
                && library_module(owner)
            {
                return Err(if name == FROM_JSON {
                    format!(
                        "{} has private fields, so only {owner} can build it",
                        short(ty)
                    )
                } else {
                    format!(
                        "{} has private fields, so it can't be written as JSON; store plain values instead, such as strings and numbers",
                        short(ty)
                    )
                });
            }
        }
    }
    let field_of = |field: &str, optional: bool| {
        if optional {
            tried(method("value", "lookup", vec![text(field)]))
        } else {
            Expr::Catch(
                Box::new(method("value", "get", vec![text(field)])),
                "e".into(),
                vec![(Instruction::Fail(text(&format!(".{field}: missing"))), at)],
            )
        }
    };
    let body: Block = if name == TO_JSON {
        match ty {
            Type::Int => vec![ret(json("Int", vec![var("value")]))],
            Type::Float => vec![ret(json("Float", vec![var("value")]))],
            Type::Bool => vec![ret(json("Bool", vec![var("value")]))],
            Type::Owned => vec![ret(json(
                "Str",
                vec![Expr::Call(COPY.into(), vec![var("value")])],
            ))],
            Type::Record(id) if id == record_id(JSON) => {
                vec![ret(Expr::Call(COPY.into(), vec![var("value")]))]
            }
            Type::List(elem) if elem != Elem::Byte => vec![
                (
                    Instruction::Let(
                        "items".into(),
                        true,
                        Some(Type::List(Elem::Record(record_id(JSON)))),
                        Expr::Array(Vec::new()),
                    ),
                    at,
                ),
                (
                    Instruction::Each(
                        "item".into(),
                        None,
                        "value".into(),
                        false,
                        Walk::Each,
                        vec![(
                            Instruction::Call(method("items", "push", vec![to(var("item"))])),
                            at,
                        )],
                    ),
                    at,
                ),
                ret(json("Array", vec![var("items")])),
            ],
            Type::Map(key, _) if matches!(key, Elem::Str | Elem::Int) && !is_set(ty) => {
                let name = if key == Elem::Str {
                    var("key")
                } else {
                    Expr::Format(vec![var("key")])
                };
                vec![
                    (
                        Instruction::Let(
                            "fields".into(),
                            true,
                            Some(fields_type),
                            Expr::MapLit(Vec::new()),
                        ),
                        at,
                    ),
                    (
                        Instruction::Each(
                            "key".into(),
                            Some("item".into()),
                            "value".into(),
                            false,
                            Walk::Items,
                            vec![(
                                Instruction::AssignIndex("fields".into(), name, to(var("item"))),
                                at,
                            )],
                        ),
                        at,
                    ),
                    ret(json("Object", vec![var("fields")])),
                ]
            }
            Type::Record(id) => {
                let Some((record, structure)) = table.get(&id).cloned() else {
                    return unsupported(ty);
                };
                if structure.handle.is_some() || structure.interface {
                    return unsupported(ty);
                }
                if structure.variants.is_empty() {
                    let mut body = vec![(
                        Instruction::Let(
                            "fields".into(),
                            true,
                            Some(fields_type),
                            Expr::MapLit(Vec::new()),
                        ),
                        at,
                    )];
                    for (field, _) in &structure.fields {
                        body.push((
                            Instruction::AssignIndex(
                                "fields".into(),
                                text(field),
                                to(Expr::Field("value".into(), field.clone())),
                            ),
                            at,
                        ));
                    }
                    body.push(ret(json("Object", vec![var("fields")])));
                    body
                } else if record.starts_with(&format!("{OPTION}[")) {
                    vec![(
                        Instruction::Match(
                            var("value"),
                            vec![
                                (
                                    (Some("Some".into()), vec!["inner".into()]),
                                    vec![ret(to(var("inner")))],
                                ),
                                (
                                    (Some("None".into()), Vec::new()),
                                    vec![ret(json("Null", Vec::new()))],
                                ),
                            ],
                        ),
                        at,
                    )]
                } else {
                    let mut arms = Vec::new();
                    for (variant, first, count) in &structure.variants {
                        let payload: Vec<String> = structure.fields[*first..first + count]
                            .iter()
                            .map(|(field, _)| field.rsplit('$').next().unwrap_or(field).to_owned())
                            .collect();
                        let block = if payload.is_empty() {
                            vec![ret(json("Str", vec![text(variant)]))]
                        } else {
                            let mut block = vec![
                                (
                                    Instruction::Let(
                                        "fields".into(),
                                        true,
                                        Some(fields_type),
                                        Expr::MapLit(Vec::new()),
                                    ),
                                    at,
                                ),
                                (
                                    Instruction::AssignIndex(
                                        "fields".into(),
                                        text("type"),
                                        json("Str", vec![text(variant)]),
                                    ),
                                    at,
                                ),
                            ];
                            for field in &payload {
                                block.push((
                                    Instruction::AssignIndex(
                                        "fields".into(),
                                        text(field),
                                        to(var(&format!("p_{field}"))),
                                    ),
                                    at,
                                ));
                            }
                            block.push(ret(json("Object", vec![var("fields")])));
                            block
                        };
                        arms.push((
                            (
                                Some(variant.clone()),
                                payload.iter().map(|field| format!("p_{field}")).collect(),
                            ),
                            block,
                        ));
                    }
                    vec![(Instruction::Match(var("value"), arms), at)]
                }
            }
            _ => return unsupported(ty),
        }
    } else {
        let _ = json_type;
        match ty {
            Type::Int => vec![ret(tried(method("value", "as_i64", Vec::new())))],
            Type::Float => vec![ret(tried(method("value", "as_f64", Vec::new())))],
            Type::Bool => vec![ret(tried(method("value", "as_bool", Vec::new())))],
            Type::Owned => vec![ret(tried(method("value", "as_str", Vec::new())))],
            Type::Record(id) if id == record_id(JSON) => {
                vec![ret(Expr::Call(COPY.into(), vec![var("value")]))]
            }
            Type::List(elem) if elem != Elem::Byte => vec![
                (
                    Instruction::Let(
                        "items".into(),
                        false,
                        None,
                        tried(method("value", "as_list", Vec::new())),
                    ),
                    at,
                ),
                (
                    Instruction::Let("out".into(), true, Some(ty), Expr::Array(Vec::new())),
                    at,
                ),
                (
                    Instruction::Each(
                        "i".into(),
                        Some("item".into()),
                        "items".into(),
                        false,
                        Walk::Enumerate,
                        vec![
                            read(
                                "one",
                                elem.ty(),
                                var("item"),
                                vec![text("["), var("i"), text("]")],
                            ),
                            (
                                Instruction::Call(method("out", "push", vec![var("one")])),
                                at,
                            ),
                        ],
                    ),
                    at,
                ),
                ret(var("out")),
            ],
            Type::Map(key, item) if matches!(key, Elem::Str | Elem::Int) && !is_set(ty) => {
                let slot = if key == Elem::Str {
                    var("key")
                } else {
                    tried(method("key", "parse_i64", Vec::new()))
                };
                vec![
                    (
                        Instruction::Let(
                            "names".into(),
                            false,
                            None,
                            tried(method("value", "field_names", Vec::new())),
                        ),
                        at,
                    ),
                    (
                        Instruction::Let("out".into(), true, Some(ty), Expr::MapLit(Vec::new())),
                        at,
                    ),
                    (
                        Instruction::Each(
                            "key".into(),
                            None,
                            "names".into(),
                            false,
                            Walk::Each,
                            vec![
                                (
                                    Instruction::Let(
                                        "item".into(),
                                        false,
                                        None,
                                        tried(method("value", "get", vec![var("key")])),
                                    ),
                                    at,
                                ),
                                read("one", item.ty(), var("item"), vec![text("."), var("key")]),
                                (Instruction::AssignIndex("out".into(), slot, var("one")), at),
                            ],
                        ),
                        at,
                    ),
                    ret(var("out")),
                ]
            }
            Type::Record(id) => {
                let Some((record, structure)) = table.get(&id).cloned() else {
                    return unsupported(ty);
                };
                if structure.handle.is_some() || structure.interface {
                    return unsupported(ty);
                }
                let optional = |field_ty: Type| matches!(field_ty, Type::Record(inner) if table.get(&inner).is_some_and(|(n, _)| n.starts_with(&format!("{OPTION}["))));
                if structure.variants.is_empty() {
                    // 先确认是对象，否则报的是第一个字段缺少，让人摸不着头脑。
                    let names = tried(method("value", "field_names", Vec::new()));
                    let mut body = vec![(
                        if structure.defaults.is_empty() {
                            Instruction::Call(names)
                        } else {
                            Instruction::Let("names".into(), false, None, names)
                        },
                        at,
                    )];
                    let mut fields = Vec::new();
                    for (field, field_ty) in &structure.fields {
                        let local = format!("f_{field}");
                        let json = (
                            Instruction::Let(
                                format!("j_{field}"),
                                false,
                                None,
                                field_of(field, optional(*field_ty)),
                            ),
                            at,
                        );
                        let source = var(&format!("j_{field}"));
                        let place = vec![text(&format!(".{field}"))];
                        if let Some(default) = structure.default_of(field) {
                            // 没有这个键时用默认值；有的话照常读，`null` 不算没有。
                            let given = format!("r_{field}");
                            body.push((
                                Instruction::Let(
                                    local.clone(),
                                    true,
                                    Some(*field_ty),
                                    default.clone(),
                                ),
                                at,
                            ));
                            body.push((
                                Instruction::If(
                                    method("names", "contains", vec![text(field)]),
                                    vec![
                                        json,
                                        read(&given, *field_ty, source, place),
                                        (Instruction::Assign(local.clone(), var(&given)), at),
                                    ],
                                    Vec::new(),
                                ),
                                at,
                            ));
                        } else {
                            body.push(json);
                            body.push(read(&local, *field_ty, source, place));
                        }
                        fields.push((field.clone(), var(&local)));
                    }
                    body.push(ret(Expr::Record(record.clone(), fields)));
                    body
                } else if record.starts_with(&format!("{OPTION}[")) {
                    let inner = structure
                        .fields
                        .get(1)
                        .map(|(_, ty)| *ty)
                        .expect("Option has a value");
                    vec![
                        (
                            Instruction::If(
                                method("value", "is_null", Vec::new()),
                                vec![ret(Expr::Variant(OPTION.into(), "None".into(), Vec::new()))],
                                Vec::new(),
                            ),
                            at,
                        ),
                        (
                            Instruction::Let(
                                "inner".into(),
                                false,
                                Some(inner),
                                tried(from(var("value"))),
                            ),
                            at,
                        ),
                        ret(Expr::Variant(
                            OPTION.into(),
                            "Some".into(),
                            vec![var("inner")],
                        )),
                    ]
                } else {
                    let enumeration = record.split('[').next().unwrap_or(&record).to_owned();
                    let mut body = Vec::new();
                    // 只有名字的变体写成字符串。
                    let mut named = Vec::new();
                    for (variant, _, count) in &structure.variants {
                        if *count == 0 {
                            named.push((
                                Instruction::If(
                                    Expr::StringEqual(
                                        Box::new(var("tag")),
                                        Box::new(text(variant)),
                                    ),
                                    vec![ret(Expr::Variant(
                                        enumeration.clone(),
                                        variant.clone(),
                                        Vec::new(),
                                    ))],
                                    Vec::new(),
                                ),
                                at,
                            ));
                        }
                    }
                    let mut unit = vec![(
                        Instruction::Let(
                            "tag".into(),
                            false,
                            None,
                            tried(method("value", "as_str", Vec::new())),
                        ),
                        at,
                    )];
                    unit.extend(named);
                    unit.push((
                        Instruction::Fail(Expr::Format(vec![text("unknown variant "), var("tag")])),
                        at,
                    ));
                    body.push((
                        Instruction::If(method("value", "is_str", Vec::new()), unit, Vec::new()),
                        at,
                    ));
                    // 带载荷的变体是 {"type": 变体名, 字段...}。
                    body.push((
                        Instruction::Let(
                            "kind".into(),
                            false,
                            None,
                            tried(method("value", "get", vec![text("type")])),
                        ),
                        at,
                    ));
                    body.push((
                        Instruction::Let(
                            "tag".into(),
                            false,
                            None,
                            tried(method("kind", "as_str", Vec::new())),
                        ),
                        at,
                    ));
                    for (variant, first, count) in &structure.variants {
                        let mut block = Vec::new();
                        let mut args = Vec::new();
                        for (field, field_ty) in &structure.fields[*first..first + count] {
                            let field = field.rsplit('$').next().unwrap_or(field).to_owned();
                            block.push((
                                Instruction::Let(
                                    format!("j_{field}"),
                                    false,
                                    None,
                                    field_of(&field, optional(*field_ty)),
                                ),
                                at,
                            ));
                            block.push(read(
                                &format!("f_{field}"),
                                *field_ty,
                                var(&format!("j_{field}")),
                                vec![text(&format!(".{field}"))],
                            ));
                            args.push(var(&format!("f_{field}")));
                        }
                        block.push(ret(Expr::Variant(
                            enumeration.clone(),
                            variant.clone(),
                            args,
                        )));
                        body.push((
                            Instruction::If(
                                Expr::StringEqual(Box::new(var("tag")), Box::new(text(variant))),
                                block,
                                Vec::new(),
                            ),
                            at,
                        ));
                    }
                    body.push((
                        Instruction::Fail(Expr::Format(vec![text("unknown variant "), var("tag")])),
                        at,
                    ));
                    body
                }
            }
            _ => return unsupported(ty),
        }
    };
    Ok(Some(body))
}

/// 代码块里的每个表达式（含嵌套的代码块、`catch` 块与匿名函数体），子表达式先于外层。
pub fn visit_exprs_mut(
    block: &mut Block,
    visit: &mut dyn FnMut(&mut Expr) -> Result<(), String>,
) -> Result<(), String> {
    for (instruction, position) in block {
        visit_instruction_mut(instruction, visit).map_err(|error| at_position(error, *position))?;
    }
    Ok(())
}

/// 报错还没带位置时加上语句的位置（最内层的语句先加，外层看到已有位置就不再加）。
fn at_position(error: String, (line, column): SourcePosition) -> String {
    if error.starts_with("line ") || (line, column) == NO_POSITION {
        error
    } else {
        format!("line {line}, column {column}: {error}")
    }
}

fn visit_instruction_mut(
    instruction: &mut Instruction,
    visit: &mut dyn FnMut(&mut Expr) -> Result<(), String>,
) -> Result<(), String> {
    match instruction {
        Instruction::Let(_, _, _, value)
        | Instruction::Assign(_, value)
        | Instruction::Rebind(_, value)
        | Instruction::AssignField(_, _, value)
        | Instruction::Print(value)
        | Instruction::Call(value)
        | Instruction::Fail(value)
        | Instruction::Return(Some(value))
        | Instruction::Unpack(_, _, value) => visit_expr_mut(value, visit),
        Instruction::AssignIndex(_, index, value)
        | Instruction::AssignIndexField(_, index, _, value) => {
            visit_expr_mut(index, visit)?;
            visit_expr_mut(value, visit)
        }
        Instruction::If(condition, yes, no) => {
            visit_expr_mut(condition, visit)?;
            visit_exprs_mut(yes, visit)?;
            visit_exprs_mut(no, visit)
        }
        Instruction::While(condition, body) => {
            visit_expr_mut(condition, visit)?;
            visit_exprs_mut(body, visit)
        }
        Instruction::For(_, start, end, body) => {
            visit_expr_mut(start, visit)?;
            visit_expr_mut(end, visit)?;
            visit_exprs_mut(body, visit)
        }
        Instruction::Each(_, _, _, _, _, body) => visit_exprs_mut(body, visit),
        Instruction::Match(value, arms) => {
            visit_expr_mut(value, visit)?;
            for (_, body) in arms {
                visit_exprs_mut(body, visit)?;
            }
            Ok(())
        }
        Instruction::Return(None) | Instruction::Break | Instruction::Continue => Ok(()),
    }
}

pub fn visit_expr_mut(
    expr: &mut Expr,
    visit: &mut dyn FnMut(&mut Expr) -> Result<(), String>,
) -> Result<(), String> {
    match expr {
        Expr::Record(_, fields) => {
            for (_, value) in fields {
                visit_expr_mut(value, visit)?;
            }
        }
        Expr::Format(items)
        | Expr::Call(_, items)
        | Expr::Apply(_, items)
        | Expr::Method(_, _, items)
        | Expr::Array(items)
        | Expr::Tuple(items)
        | Expr::SetLit(items)
        | Expr::Variant(_, _, items) => {
            for item in items {
                visit_expr_mut(item, visit)?;
            }
        }
        Expr::Formatted(inner, _)
        | Expr::Try(inner)
        | Expr::ByteLen(inner)
        | Expr::CharLen(inner)
        | Expr::Unary(_, inner)
        | Expr::Index(_, inner)
        | Expr::IndexField(_, inner, _)
        | Expr::BorrowIndex(_, inner, _, _)
        | Expr::WithTypes(_, inner) => visit_expr_mut(inner, visit)?,
        Expr::Catch(inner, _, block) => {
            visit_expr_mut(inner, visit)?;
            visit_exprs_mut(block, visit)?;
        }
        Expr::StringEqual(left, right) | Expr::Binary(_, left, right) => {
            visit_expr_mut(left, visit)?;
            visit_expr_mut(right, visit)?;
        }
        Expr::ElementMethod(_, index, _, _, args) => {
            visit_expr_mut(index, visit)?;
            for arg in args {
                visit_expr_mut(arg, visit)?;
            }
        }
        Expr::Chain(receiver, _, args) | Expr::Invoke(receiver, args) => {
            visit_expr_mut(receiver, visit)?;
            for arg in args {
                visit_expr_mut(arg, visit)?;
            }
        }
        Expr::MapLit(pairs) => {
            for (key, value) in pairs {
                visit_expr_mut(key, visit)?;
                visit_expr_mut(value, visit)?;
            }
        }
        Expr::Lambda(_, _, body) | Expr::Collect(_, _, body) => visit_exprs_mut(body, visit)?,
        Expr::If(condition, yes, no) => {
            visit_expr_mut(condition, visit)?;
            visit_expr_mut(yes, visit)?;
            visit_expr_mut(no, visit)?;
        }
        Expr::Match(value, arms) => {
            visit_expr_mut(value, visit)?;
            for (_, arm) in arms {
                visit_expr_mut(arm, visit)?;
            }
        }
        Expr::Field(..)
        | Expr::Text(_)
        | Expr::Variable(_)
        | Expr::Borrow(..)
        | Expr::Int(_)
        | Expr::Float(_)
        | Expr::Bool(_)
        | Expr::FnRef(_) => {}
    }
    visit(expr)
}

/// `thread.spawn` 的占位声明；调用在检查之前改写成按函数签名合成的 `std/thread:spawn[编号]`。
pub const SPAWN: &str = "std/thread:spawn";

/// 检查之前的改写（链接时与生成泛型副本时执行，可以反复执行）：
/// 1. `thread.spawn(work, a, b)` → `std/thread:spawn[编号](work, a, b)`：按 `work` 的签名合成一个函数，
///    参数按值移交给新线程，返回 `Thread`（work 没有返回值）或 `Task[R]`。函数体由原生后端生成。
/// 2. `let x: 标注 = f(...)`，f 的某个类型参数只出现在返回类型里：按标注推断类型参数，改成调用副本。
pub fn rewrite_block(
    functions: &BTreeMap<String, Function>,
    block: &mut Block,
) -> Result<(), String> {
    for (instruction, position) in block.iter_mut() {
        site_at(*position);
        rewrite_let(functions, instruction).map_err(|error| at_position(error, *position))?;
    }
    // `xs.pop(i)`：列表方法按实参个数选版本，带下标的叫 `$pop_at`（结构体自己的 pop 照旧，见
    // record_method_with）。
    visit_exprs_mut(block, &mut |expr| {
        if let Expr::Method(_, method, args)
        | Expr::ElementMethod(_, _, _, method, args)
        | Expr::Chain(_, method, args) = expr
        {
            if method == "pop" && args.len() == 1 {
                *method = "$pop_at".into();
            }
        }
        Ok(())
    })?;
    visit_exprs_mut(block, &mut |expr| {
        let Expr::WithTypes(types, inner) = expr else {
            return Ok(());
        };
        let Expr::Call(name, args) = inner.as_mut() else {
            return Ok(());
        };
        if name != SPAWN {
            return Ok(());
        }
        let Some(Expr::FnRef(target)) = args.first_mut() else {
            return Err("thread.spawn takes the name of a function, then its arguments, such as thread.spawn(work, 1)".into());
        };
        *target = instance_explicit(functions, target, &[], &|_, _| None, types)?;
        *expr = std::mem::replace(inner.as_mut(), Expr::Bool(false));
        Ok(())
    })?;
    visit_exprs_mut(block, &mut |expr| rewrite_spawn(functions, expr))
}

/// 同 `rewrite_block`，改写的是函数 `name` 的函数体：这期间生成的副本记下是这个函数要的。
pub fn rewrite_function(
    functions: &BTreeMap<String, Function>,
    name: &str,
    body: &mut Block,
) -> Result<(), String> {
    let position = functions
        .get(name)
        .map_or((1, 1), |function| function.position);
    let _site = SiteGuard::enter(name, position);
    rewrite_block(functions, body)
}

/// 有类型参数只出现在返回类型里（`fn decode[T](text: &string) -> T`），调用点推断不出来，
/// 要靠接收结果的变量的标注。
fn hidden_generics(template: &Function) -> bool {
    template.generics.iter().any(|g| {
        let param = BTreeSet::from([type_param(g)]);
        !template
            .params
            .iter()
            .any(|(_, ty)| mentions_any(*ty, &param))
    })
}

/// `let notes: [Note] = db.query(sql, [])`：这时还不知道 `db` 的类型，所以按方法名找。
/// 整个程序里只有一个非泛型结构体有叫这个名字、带隐藏类型参数的 `&self` 方法时，返回它在
/// 函数表里的名字（`std/sqlite:Connection.query`）；有歧义或没有时返回 None，照常检查。
fn annotated_method<'f>(
    functions: &'f BTreeMap<String, Function>,
    method: &str,
) -> Option<&'f str> {
    let table = STRUCT_TABLE.read().expect("struct table");
    let mut found = functions.iter().filter(|(name, function)| {
        name.rsplit_once('.').is_some_and(|(owner, m)| {
            m == method
                && table
                    .values()
                    .any(|(n, s)| n == owner && s.generics.is_empty())
        }) && matches!(function.params.first(), Some((s, Type::RecordRef(_, false))) if s == "self")
            && hidden_generics(function)
    });
    let (name, _) = found.next()?;
    found.next().is_none().then_some(name.as_str())
}

fn rewrite_let(
    functions: &BTreeMap<String, Function>,
    instruction: &mut Instruction,
) -> Result<(), String> {
    match instruction {
        Instruction::Let(_, _, Some(annotation), value) => {
            let call = match value {
                Expr::Try(inner) | Expr::Catch(inner, _, _) => inner.as_mut(),
                other => other,
            };
            if let Expr::Method(receiver, method, args) = call {
                let Some(template) = annotated_method(functions, method) else {
                    return Ok(());
                };
                let actuals = vec![None; args.len() + 1];
                let name = instance_full(
                    functions,
                    template,
                    &actuals,
                    &|_, _| None,
                    Some(*annotation),
                    &[],
                    0,
                )?;
                // `&self` 的方法：接收者当第一个实参，传给 `&` 参数时自动借用。
                let first = match receiver.split_once('.') {
                    Some((root, rest)) => Expr::Field(root.into(), rest.into()),
                    None => Expr::Variable(receiver.clone()),
                };
                let args = std::iter::once(first).chain(args.drain(..)).collect();
                *call = Expr::Call(name, args);
                return Ok(());
            }
            let Expr::Call(name, args) = call else {
                return Ok(());
            };
            let Some(template) = functions
                .get(name.as_str())
                .filter(|f| !f.generics.is_empty())
            else {
                return Ok(());
            };
            // 每个类型参数都出现在参数里时照常按实参推断（检查时才知道实参的类型）。
            if !hidden_generics(template) {
                return Ok(());
            }
            let actuals = vec![None; args.len()];
            *name = instance_full(
                functions,
                name,
                &actuals,
                &|_, _| None,
                Some(*annotation),
                &[],
                0,
            )?;
            Ok(())
        }
        Instruction::If(_, yes, no) => {
            for (instruction, position) in yes.iter_mut().chain(no.iter_mut()) {
                site_at(*position);
                rewrite_let(functions, instruction)
                    .map_err(|error| at_position(error, *position))?;
            }
            Ok(())
        }
        Instruction::While(_, body)
        | Instruction::For(_, _, _, body)
        | Instruction::Each(_, _, _, _, _, body) => {
            for (instruction, position) in body.iter_mut() {
                site_at(*position);
                rewrite_let(functions, instruction)
                    .map_err(|error| at_position(error, *position))?;
            }
            Ok(())
        }
        Instruction::Match(_, arms) => {
            for (_, body) in arms {
                for (instruction, position) in body.iter_mut() {
                    site_at(*position);
                    rewrite_let(functions, instruction)
                        .map_err(|error| at_position(error, *position))?;
                }
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

fn rewrite_spawn(functions: &BTreeMap<String, Function>, expr: &mut Expr) -> Result<(), String> {
    let Expr::Call(name, args) = expr else {
        return Ok(());
    };
    if name != SPAWN {
        return Ok(());
    }
    let Some(Expr::FnRef(target)) = args.first() else {
        return Err("thread.spawn takes the name of a function, then its arguments, such as thread.spawn(work, 1)".into());
    };
    let short = target.rsplit(':').next().unwrap_or(target).to_owned();
    let function = functions
        .get(target.as_str())
        .cloned()
        .or_else(|| {
            INSTANCES
                .read()
                .expect("instance table")
                .get(target.as_str())
                .cloned()
        })
        .ok_or_else(|| format!("unknown function {short}"))?;
    if !function.generics.is_empty() {
        return Err(format!(
            "thread.spawn needs a function that isn't generic; {short} has type parameters"
        ));
    }
    if let Some((param, _)) = function.params.iter().find(|(_, ty)| ty.is_reference()) {
        return Err(format!(
            "{short} borrows its parameter {param}; a thread function takes its arguments by value, because the new thread can outlive the values of the thread that starts it"
        ));
    }
    if function.error.is_some_and(|error| error != Type::Owned) {
        return Err(format!(
            "{short} fails with a struct or enum; a thread function fails with a string, such as -> i64!string"
        ));
    }
    if args.len() - 1 != function.params.len() {
        return Err(format!(
            "argument count mismatch: {short} takes {} arguments",
            function.params.len()
        ));
    }
    let types: Vec<Type> = function.params.iter().map(|(_, ty)| *ty).collect();
    let id = func_type_full(types.clone(), function.result, function.error);
    let result = if function.result == Type::Unit {
        Type::Record(record_id("std/thread:Thread"))
    } else {
        Type::Record(struct_instance("std/thread:Task", vec![function.result]))
    };
    let spawn = format!("{SPAWN}[{id}]");
    let mut instances = INSTANCES.write().expect("instance table");
    instances.entry(spawn.clone()).or_insert_with(|| Function {
        public: true,
        params: std::iter::once(("f".to_owned(), Type::Func(id)))
            .chain(
                types
                    .iter()
                    .enumerate()
                    .map(|(i, ty)| (format!("a{i}"), *ty)),
            )
            .collect(),
        result,
        error: None,
        body: Vec::new(),
        position: (1, 1),
        builtin: true,
        generics: Vec::new(),
        external: false,
        wrapping: false,
        defaults: Vec::new(),
        dispatch: false,
        bounds: Vec::new(),
    });
    *name = spawn;
    Ok(())
}

#[derive(Clone, Debug)]
pub struct Struct {
    pub public: bool,
    pub fields: Vec<(String, Type)>,
    // 枚举：每个变体的（名字, 第一个载荷字段的下标, 载荷字段数）。字段 0 是隐藏的标签 `$tag`，
    // 各变体的载荷平铺在后面，名字形如 `Circle$r`；没选中的变体字段保持全零，释放时一并释放也安全。
    pub variants: Vec<(String, usize, usize)>,
    // 泛型结构体或枚举的类型参数（`struct Pair[A, B]`、`enum Option[T]`）。模板本身不生成，
    // 用到的具体类型（`Option[Int]`）按结构生成实例。
    pub generics: Vec<String>,
    // `extern type Db: "sqlite3", close = sqlite3_close`：C 句柄。唯一的字段 `$handle` 存指针，
    // 释放时调用 close；不能在 Zamak 里构造或复制，只能由 extern fn 返回。
    pub handle: Option<Handle>,
    // `interface Shape:`：接口。没有字段；它的值在 C 里是（数据指针, 虚表指针），方法是分派函数。
    pub interface: bool,
    // 各字段的默认值（`retries: i64 = 3`）和它的位置；一个都没有时是空表。
    pub defaults: Vec<Option<(Expr, SourcePosition)>>,
}
impl Struct {
    /// 字段的默认值。
    pub fn default_of(&self, field: &str) -> Option<&Expr> {
        let mut pairs = self.fields.iter().zip(&self.defaults);
        let (_, default) = pairs.find(|((name, _), _)| name == field)?;
        default.as_ref().map(|(value, _)| value)
    }
}

/// C 句柄类型的 C 侧描述。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Handle {
    // 指针指向的 C 类型（`sqlite3` → `sqlite3 *`）。
    pub c_type: String,
    // 释放句柄的 C 函数；没有时 Zamak 不负责释放（例如 stdout 这类借来的句柄）。
    pub close: Option<String>,
}

/// 方法表里的拥有者：`mod:Shape.area` → `mod:Shape`。
fn method_owner(name: &str) -> Option<(&str, &str)> {
    let (owner, method) = name.rsplit_once('.')?;
    owner.contains(':').then_some((owner, method))
}

/// 接口的分派方法：（方法名, 声明）。
pub fn interface_methods(
    functions: &BTreeMap<String, Function>,
    interface: u64,
) -> Vec<(String, &Function)> {
    functions
        .iter()
        .filter(|(_, f)| f.dispatch)
        .filter_map(|(name, f)| {
            let (owner, method) = method_owner(name)?;
            (record_id(owner) == interface).then(|| (method.to_owned(), f))
        })
        .collect()
}

/// 结构体编号 → 名字：检查开始时登记，实例化时报错要用（那里只拿得到函数表）。
static RECORD_NAMES: std::sync::RwLock<BTreeMap<u64, String>> =
    std::sync::RwLock::new(BTreeMap::new());

fn remember_records(structs: &BTreeMap<String, Struct>) {
    let mut names = RECORD_NAMES.write().expect("record names");
    for name in structs.keys() {
        let short = name.rsplit(':').next().unwrap_or(name);
        names.insert(record_id(name), short.to_owned());
    }
}

/// 显示用的类型名。
fn shown_type(functions: &BTreeMap<String, Function>, ty: Type) -> String {
    if let Type::Record(id) = ty {
        if let Some(name) = RECORD_NAMES.read().expect("record names").get(&id) {
            return name.clone();
        }
    }
    match ty {
        Type::Int => "i64".into(),
        Type::Float => "f64".into(),
        Type::Bool => "bool".into(),
        Type::Owned => "string".into(),
        Type::Record(id) => functions
            .keys()
            .filter_map(|name| method_owner(name))
            .find(|(owner, _)| record_id(owner) == id)
            .map(|(owner, _)| owner.rsplit(':').next().unwrap_or(owner).to_owned())
            .unwrap_or_else(|| "this type".into()),
        _ => "this type".into(),
    }
}

/// `actual` 有没有接口 `interface` 的每个方法，而且参数、返回值、错误类型都一样。
/// 接口方法收 `&mut self` 时，具体类型的方法收 `&self` 或 `&mut self` 都可以；收 `&self` 时只能是 `&self`。
pub fn implements(
    functions: &BTreeMap<String, Function>,
    actual: Type,
    interface: u64,
) -> Result<(), String> {
    let wanted = interface_methods(functions, interface);
    let iface = shown_type(functions, Type::Record(interface));
    if actual == Type::Record(interface) {
        return Ok(());
    }
    let shown = shown_type(functions, actual);
    let Type::Record(id) = actual else {
        return Err(format!(
            "{shown} has no methods, so it does not satisfy {iface}"
        ));
    };
    for (method, required) in wanted {
        let found = functions.iter().find(|(name, f)| {
            !f.dispatch
                && f.generics.is_empty()
                && method_owner(name)
                    .is_some_and(|(owner, m)| m == method && record_id(owner) == id)
        });
        let Some((_, found)) = found else {
            return Err(format!(
                "{shown} does not satisfy {iface}: it has no method {method}"
            ));
        };
        let self_ok = match (
            required.params[0].1,
            found.params.first().map(|(n, t)| (n.as_str(), *t)),
        ) {
            (Type::RecordRef(_, wants_mut), Some(("self", Type::RecordRef(_, has_mut)))) => {
                wants_mut || !has_mut
            }
            _ => false,
        };
        let same = self_ok
            && required.params.len() == found.params.len()
            && required.params[1..]
                .iter()
                .zip(&found.params[1..])
                .all(|((_, a), (_, b))| a == b)
            && required.result == found.result
            && required.error == found.error;
        if !same {
            return Err(format!(
                "{shown}.{method} has a different signature from {iface}.{method}"
            ));
        }
    }
    Ok(())
}

/// 类型里是否含有 C 句柄（直接是句柄，或字段、元素里有）：这样的值不能复制。
pub fn holds_handle(ty: Type, structs: &BTreeMap<String, Struct>) -> bool {
    fn walk(ty: Type, structs: &BTreeMap<String, Struct>, seen: &mut BTreeSet<u64>) -> bool {
        match ty {
            Type::Record(id) | Type::RecordRef(id, _) => {
                if !seen.insert(id) {
                    return false;
                }
                let Some((_, structure)) = struct_of(id, structs) else {
                    return false;
                };
                structure.handle.is_some()
                    || structure
                        .fields
                        .iter()
                        .any(|(_, field)| walk(*field, structs, seen))
            }
            Type::List(elem) | Type::ListRef(elem, _) => walk(elem.ty(), structs, seen),
            Type::Map(key, value) | Type::MapRef(key, value, _) => {
                walk(key.ty(), structs, seen) || walk(value.ty(), structs, seen)
            }
            _ => false,
        }
    }
    walk(ty, structs, &mut BTreeSet::new())
}

/// 类型里是否含有接口值。
pub fn holds_interface(ty: Type, structs: &BTreeMap<String, Struct>) -> bool {
    fn walk(ty: Type, structs: &BTreeMap<String, Struct>, seen: &mut BTreeSet<u64>) -> bool {
        match ty {
            Type::Record(id) | Type::RecordRef(id, _) => {
                if !seen.insert(id) {
                    return false;
                }
                let Some((_, structure)) = struct_of(id, structs) else {
                    return false;
                };
                structure.interface
                    || structure
                        .fields
                        .iter()
                        .any(|(_, field)| walk(*field, structs, seen))
            }
            Type::List(elem) | Type::ListRef(elem, _) => walk(elem.ty(), structs, seen),
            Type::Map(key, value) | Type::MapRef(key, value, _) => {
                walk(key.ty(), structs, seen) || walk(value.ty(), structs, seen)
            }
            _ => false,
        }
    }
    walk(ty, structs, &mut BTreeSet::new())
}

/// Python 里改不了的值。`[x] * n` 的各项在 Python 里是同一个对象，只有 x 改不了时，才和 Zamak
/// 各复制一份没有区别。
pub fn immutable(ty: Type, structs: &BTreeMap<String, Struct>) -> bool {
    fn walk(ty: Type, structs: &BTreeMap<String, Struct>, seen: &mut BTreeSet<u64>) -> bool {
        match ty {
            Type::Int | Type::Float | Type::Bool | Type::Owned | Type::Func(_) => true,
            Type::Record(id) => match tuple_fields(id) {
                Some(items) => items.into_iter().all(|item| walk(item, structs, seen)),
                None => {
                    !seen.insert(id)
                        || struct_of(id, structs).is_some_and(|(_, found)| {
                            !found.variants.is_empty()
                                && found
                                    .fields
                                    .iter()
                                    .all(|(_, field)| walk(*field, structs, seen))
                        })
                }
            },
            _ => false,
        }
    }
    walk(ty, structs, &mut BTreeSet::new())
}

/// 编号对应的结构体（名字, 声明）。
pub fn struct_of(id: u64, structs: &BTreeMap<String, Struct>) -> Option<(&String, &Struct)> {
    let known = RECORD_IDS.with_borrow(|known| {
        known
            .names
            .get(&id)
            .and_then(|name| structs.get_key_value(name))
    });
    // 编号是别的线程算的时，本线程还没有记录：逐个算一遍，顺便记住。
    known.or_else(|| structs.iter().find(|(name, _)| record_id(name) == id))
}

/// `Option[句柄]` 的实例：返回句柄的声明。
pub fn option_handle(id: u64, structs: &BTreeMap<String, Struct>) -> Option<&Handle> {
    let (name, structure) = struct_of(id, structs)?;
    if !name.contains(":Option[") || structure.fields.len() != 2 {
        return None;
    }
    let Type::Record(inner) = structure.fields[1].1 else {
        return None;
    };
    struct_of(inner, structs)?.1.handle.as_ref()
}

/// extern fn 的签名里用到 C 句柄时，类型要对得上：参数是 `&Db`、`&mut Db` 或输出参数
/// `&mut Option[Db]`，返回值是 `Option[Db]`（C 返回 NULL 时是 None）。解析时还不知道结构体是不是
/// 句柄，链接后在这里检查。
pub fn check_extern_handles(
    name: &str,
    function: &Function,
    structs: &BTreeMap<String, Struct>,
) -> Result<(), String> {
    let short = name.rsplit(':').next().unwrap_or(name);
    let is_handle = |id: u64| struct_of(id, structs).is_some_and(|(_, s)| s.handle.is_some());
    for (param, ty) in &function.params {
        match *ty {
            Type::RecordRef(id, _) if is_handle(id) => {}
            Type::RecordRef(id, true) if option_handle(id, structs).is_some() => {}
            Type::RecordRef(..) => {
                return Err(format!(
                    "unsupported type for parameter {param} of extern fn {short}; a struct reaches C only as a C handle declared with extern type, such as &Db or &mut Option[Db]"
                ))
            }
            _ => {}
        }
    }
    if let Type::Record(id) = function.result {
        if option_handle(id, structs).is_none() {
            return Err(format!(
                "unsupported return type for extern fn {short}; a C handle is returned as Option[Db], which is None when C returns NULL"
            ));
        }
    }
    Ok(())
}

/// 泛型结构体与枚举的实例：编号 → （模板名, 类型实参, 实例名）。实例名如 `main:Option[Int]`，
/// 编号是它的哈希，所以同样的实例在所有模块里是同一个类型。
type StructInstances = BTreeMap<u64, (String, Vec<Type>, String)>;
static STRUCT_INSTANCES: std::sync::RwLock<StructInstances> =
    std::sync::RwLock::new(BTreeMap::new());

/// 登记一个泛型结构体实例，返回它的编号。
pub fn struct_instance(template: &str, args: Vec<Type>) -> u64 {
    let names: Vec<String> = args.iter().map(|ty| format!("{ty:?}")).collect();
    let name = format!("{template}[{}]", names.join(", "));
    let id = record_id(&name);
    STRUCT_INSTANCES
        .write()
        .expect("struct instances")
        .insert(id, (template.to_owned(), args, name));
    id
}

/// 编号对应的泛型实例：（模板名, 类型实参, 实例名）。
pub fn instance_of(id: u64) -> Option<(String, Vec<Type>, String)> {
    STRUCT_INSTANCES
        .read()
        .expect("struct instances")
        .get(&id)
        .cloned()
}

/// 要链接的实例：类型实参里还有类型参数的（泛型模板内部用到的 `Option[T]`）不生成。
pub fn struct_instances() -> Vec<(String, Vec<Type>, String)> {
    let all: Vec<_> = STRUCT_INSTANCES
        .read()
        .expect("struct instances")
        .values()
        .cloned()
        .collect();
    all.into_iter()
        .filter(|(_, args, _)| !args.iter().any(|arg| mentions_param(*arg)))
        .collect()
}

pub fn struct_instance_count() -> usize {
    STRUCT_INSTANCES.read().expect("struct instances").len()
}

/// 解析时遇到的 `Option[i64]`：编号 → （模板名, 类型实参），链接时换成实例。
type Applications = BTreeMap<u64, (String, Vec<Type>)>;
static APPLICATIONS: std::sync::RwLock<Applications> = std::sync::RwLock::new(BTreeMap::new());

pub fn application(id: u64) -> Option<(String, Vec<Type>)> {
    APPLICATIONS
        .read()
        .expect("type applications")
        .get(&id)
        .cloned()
}

/// 把类型参数换成具体类型（链接实例的字段时用）。
pub fn substitute_fields(
    generics: &[String],
    args: &[Type],
    fields: &[(String, Type)],
) -> Result<Vec<(String, Type)>, String> {
    let map: BTreeMap<u64, Type> = generics
        .iter()
        .map(|g| type_param(g))
        .zip(args.iter().copied())
        .collect();
    fields
        .iter()
        .map(|(name, ty)| Ok((name.clone(), substitute(*ty, &map)?)))
        .collect()
}

/// 构造结构体或枚举的值时实际的类型：普通结构体就是它自己；泛型模板看期望类型（是它的实例
/// 就用期望类型），否则按字段或载荷的类型推断类型实参。`actual` 给出子表达式的类型。
pub fn constructed(
    structs: &BTreeMap<String, Struct>,
    expr: &Expr,
    expected: Option<Type>,
    actual: impl Fn(&Expr) -> Option<Type>,
) -> Result<u64, String> {
    let (Expr::Record(name, _) | Expr::Variant(name, _, _)) = expr else {
        unreachable!("constructor expression")
    };
    let Some(template) = structs.get(name).filter(|s| !s.generics.is_empty()) else {
        return Ok(record_id(name));
    };
    if let Some(Type::Record(id)) = expected {
        if instance_of(id).is_some_and(|(owner, _, _)| owner == *name) {
            return Ok(id);
        }
    }
    let pairs: Vec<(Type, &Expr)> = match expr {
        Expr::Record(_, fields) => fields
            .iter()
            .filter_map(|(field, value)| {
                let pattern = template.fields.iter().find(|(n, _)| n == field)?.1;
                Some((pattern, value))
            })
            .collect(),
        Expr::Variant(_, variant, args) => {
            let Some((_, first, _)) = template.variants.iter().find(|(v, _, _)| v == variant)
            else {
                return Ok(record_id(name));
            };
            template.fields[*first..]
                .iter()
                .zip(args)
                .map(|((_, pattern), arg)| (*pattern, arg))
                .collect()
        }
        _ => unreachable!(),
    };
    let params: BTreeSet<u64> = template.generics.iter().map(|g| type_param(g)).collect();
    let mut map = BTreeMap::new();
    for (pattern, value) in pairs {
        // `[1.5, 2.5]` 本身会被当成定长数组；填进泛型位置时是列表，按第一项推断元素类型。
        let ty = match (pattern, value) {
            (_, Expr::Array(items)) => items
                .first()
                .and_then(&actual)
                .and_then(elem_from)
                .map(Type::List),
            _ => actual(value),
        };
        if let Some(ty) = ty {
            unify(pattern, ty, &params, &mut map);
        }
    }
    let short = name.rsplit(':').next().unwrap_or(name);
    let mut args = Vec::new();
    for generic in &template.generics {
        let ty = *map.get(&type_param(generic)).ok_or_else(|| {
            if name == OPTION && matches!(expr, Expr::Variant(..)) {
                let shown = expected.map(|ty| type_text(ty.borrowable().map_or(ty, |(ty, _)| ty), structs));
                return match shown {
                    Some(shown) => format!("type mismatch: None does not fit {shown}; declare the type as {shown} | None to allow it"),
                    None => "cannot infer the type of None; write the type it stands for, such as let x: i64 | None = None".into(),
                };
            }
            format!("cannot infer {generic} for {short}; annotate the type, such as let x: {short}[i64] = ...")
        })?;
        if ty.is_reference() || matches!(ty, Type::ArrayInt(_) | Type::Unit) {
            return Err(format!(
                "type mismatch: {generic} of {short} must be an owned type such as i64, string or a list"
            ));
        }
        args.push(ty);
    }
    Ok(struct_instance(name, args))
}

/// 内置的 `Option[T]`：`Some(value: T)` 或 `None`，所有模块都能直接用（模块自己声明了
/// `Option` 时用自己的）。链接后叫 `std/core:Option`。
pub const OPTION: &str = "std/core:Option";
pub fn option() -> Struct {
    Struct {
        public: true,
        fields: vec![
            ("$tag".into(), Type::Int),
            ("Some$value".into(), Type::Record(type_param("T"))),
        ],
        variants: vec![("Some".into(), 1, 1), ("None".into(), 2, 0)],
        generics: vec!["T".into()],
        handle: None,
        interface: false,
        defaults: Vec::new(),
    }
}

/// 内置 `Option[T]` 的常用方法：`is_some`、`is_none`、`unwrap`、`unwrap_or`。
pub fn option_methods() -> Vec<(String, Function)> {
    let t = Type::Record(type_param("T"));
    let opt = struct_instance(OPTION, vec![t]);
    let method = |name: &str, params: Vec<(String, Type)>, result: Type| {
        (
            format!("{OPTION}.{name}"),
            Function {
                public: true,
                params,
                result,
                error: None,
                body: Vec::new(),
                position: (0, 0),
                builtin: true,
                generics: vec!["T".into()],
                external: false,
                wrapping: false,
                defaults: Vec::new(),
                dispatch: false,
                bounds: Vec::new(),
            },
        )
    };
    vec![
        method(
            "is_some",
            vec![("self".into(), Type::RecordRef(opt, false))],
            Type::Bool,
        ),
        method(
            "is_none",
            vec![("self".into(), Type::RecordRef(opt, false))],
            Type::Bool,
        ),
        method("unwrap", vec![("self".into(), Type::Record(opt))], t),
        method(
            "unwrap_or",
            vec![("self".into(), Type::Record(opt)), ("default".into(), t)],
            t,
        ),
    ]
}

/// 顶层常量：值在解析时算好，是整数、浮点、布尔或字符串字面量；用到的地方直接换成这个字面量。
#[derive(Clone, Debug)]
pub struct Constant {
    pub public: bool,
    pub value: Expr,
}

#[derive(Clone, Debug)]
pub struct Module {
    pub structs: BTreeMap<String, Struct>,
    pub type_names: BTreeMap<u64, String>,
    pub imports: Vec<String>,
    pub functions: BTreeMap<String, Function>,
    pub constants: BTreeMap<String, Constant>,
    /// 源码里写在点号前面的名字，连同行号：`json.loads(...)` 记下 `json`。标准库模块不用写 `use`，
    /// project.rs 的 `import_std` 按它补上导入。
    pub mentions: BTreeSet<(usize, String)>,
    /// `imports` 里自动补上的那些。同名的局部变量优先于它们。
    pub automatic: BTreeSet<String>,
    /// 字段写在哪里：`Node.next` 的行列。只给报错用，不进缓存键。
    pub field_spots: BTreeMap<String, SourcePosition>,
}

/// 和 `name` 相近的名字，最多 6 个，最像的在前：一个包含另一个、只差几个字母，或开头相同。
pub fn similar<'a>(name: &str, known: impl Iterator<Item = &'a str>) -> Vec<String> {
    let plain = |s: &str| s.to_ascii_lowercase().replace('_', "");
    let name = plain(name);
    let mut found: Vec<(usize, &str)> = known
        .filter_map(|other| {
            let candidate = plain(other);
            let distance = edit_distance(&name, &candidate);
            let longest = name.len().max(candidate.len());
            let shared = name.bytes().zip(candidate.bytes());
            let start = shared.take_while(|(a, b)| a == b).count();
            let inside = name.len().min(candidate.len()) >= 3
                && (name.contains(&candidate) || candidate.contains(&name));
            (inside || distance * 3 <= longest || start >= 4).then_some((distance, other))
        })
        .collect();
    found.sort();
    let names = found.into_iter().map(|(_, name)| name.to_owned());
    names.take(6).collect()
}

/// 两个名字之间最少改几个字母（增、删、换各算一次）。
fn edit_distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.chars().enumerate() {
        let mut corner = row[0];
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let change = corner + usize::from(x != *y);
            corner = row[j + 1];
            row[j + 1] = change.min(corner + 1).min(row[j] + 1);
        }
    }
    row[b.len()]
}

/// 点号前面的名字，它自己前面不再是点号。
fn mentions(tokens: &[Token]) -> impl Iterator<Item = (usize, &String)> {
    tokens.windows(2).enumerate().filter_map(|(at, pair)| {
        let [Token::Word(name), Token::Symbol('.')] = pair else {
            return None;
        };
        (at == 0 || tokens[at - 1] != Token::Symbol('.')).then_some((at, name))
    })
}

/// 常量名全大写（可含数字与下划线），与结构体的大驼峰名区分。
pub fn constant_name(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_uppercase())
        && name
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
}

/// `ord("a")`：参数是恰好一个字符的字面量时，编译期就是它的码点，可以放心写在紧密的循环里。
pub fn code_point(args: &[Expr]) -> Option<Expr> {
    let [Expr::Text(text)] = args else {
        return None;
    };
    let mut chars = text.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) => Some(Expr::Int(i64::from(u32::from(c)))),
        _ => None,
    }
}

/// 整数相除的精确商，只舍入一次（运行时的 `zam_wide_quotient`）。
fn quotient(a: i64, b: i64) -> f64 {
    let (x, y) = (
        u128::from(a.unsigned_abs()) << 64,
        u128::from(b.unsigned_abs()),
    );
    // `x / y` 至少有 2 的 1 次方；再左移到有 56 位以上，最低位记下除不尽。
    let shift = (x / y).leading_zeros().saturating_sub(72);
    let (whole, rest) = (x / y, x % y);
    let whole = (whole << shift) | ((rest << shift) / y);
    let rest = (rest << shift) % y;
    let value = (whole | u128::from(rest != 0)) as f64 / 2f64.powi(64 + shift as i32);
    if (a < 0) != (b < 0) {
        -value
    } else {
        value
    }
}

/// 小数的 `//` 和 `%`，算法同 CPython（运行时的 `zam_ffloordiv_ieee`、`zam_fmod_ieee`）。
fn floor_division(a: f64, b: f64) -> (f64, f64) {
    let mut rest = a % b;
    let mut whole = (a - rest) / b;
    if rest == 0.0 {
        rest = 0f64.copysign(b);
    } else if (rest < 0.0) != (b < 0.0) {
        rest += b;
        whole -= 1.0;
    }
    if whole == 0.0 {
        return (0f64.copysign(a / b), rest);
    }
    let down = whole.floor();
    (if whole - down > 0.5 { down + 1.0 } else { down }, rest)
}

/// 整数和小数比大小，用精确的值（运行时的 `zam_order`）；NaN 是 None。
fn exact_order(n: i64, x: f64) -> Option<std::cmp::Ordering> {
    // 2 的 63 次方以外的小数比所有 i64 都大或都小；以内的整数部分放得进 i64。
    if x.is_nan() || x.abs() >= 9223372036854775808.0 {
        return 0.0.partial_cmp(&x);
    }
    let whole = x.trunc();
    let rest = 0.0.partial_cmp(&(x - whole))?;
    Some(n.cmp(&(whole as i64)).then(rest))
}

/// 小数的 `**`；没有 f64 结果时报错，同运行时。
fn power(x: f64, y: f64) -> Result<f64, String> {
    let result = x.powf(y);
    if result.is_finite() || !x.is_finite() || !y.is_finite() {
        return Ok(result);
    }
    Err(match (x < 0.0 && y.fract() != 0.0, x == 0.0) {
        (true, _) => "x ** y: x is negative and y is not a whole number",
        (_, true) => "x ** y: x is 0 and y is negative",
        _ => "x ** y: the result does not fit in f64",
    }
    .into())
}

/// 在编译期算出常量表达式：只能用字面量、前面声明过的常量和运算符。整数溢出、除零、
/// 移位量越界在这里直接报错，与运行时的规则一致。
fn fold(expr: &Expr, constants: &BTreeMap<String, Constant>) -> Result<Expr, String> {
    let fail = || "constants can only use literals, earlier constants and operators".to_owned();
    let overflow = || {
        "a constant does not fit in i64, which ends at 9223372036854775807; start with a float such as 2.0 ** 70, or use smaller numbers".to_owned()
    };
    Ok(match expr {
        Expr::Int(_) | Expr::Float(_) | Expr::Bool(_) | Expr::Text(_) => expr.clone(),
        Expr::Call(name, args) if name == "ord" => code_point(args).ok_or_else(fail)?,
        // 列表与字典常量：元素也都是常量。用到的地方得到一份新的（同写一遍字面量）。
        Expr::Array(items) => Expr::Array(
            items
                .iter()
                .map(|item| fold(item, constants))
                .collect::<Result<_, _>>()?,
        ),
        Expr::MapLit(pairs) => Expr::MapLit(
            pairs
                .iter()
                .map(|(key, value)| Ok((fold(key, constants)?, fold(value, constants)?)))
                .collect::<Result<_, String>>()?,
        ),
        Expr::Variable(name) => constants
            .get(name)
            .map(|constant| constant.value.clone())
            .ok_or_else(|| format!("unknown constant {name}; {}", fail()))?,
        Expr::Unary(op, value) => match (op, fold(value, constants)?) {
            ('-', Expr::Int(n)) => Expr::Int(n.checked_neg().ok_or_else(overflow)?),
            ('-', Expr::Float(x)) => Expr::Float(-x),
            ('~', Expr::Int(n)) => Expr::Int(!n),
            ('!', Expr::Bool(b)) => Expr::Bool(!b),
            ('f', Expr::Int(n)) => Expr::Float(n as f64),
            _ => return Err("type mismatch in constant".into()),
        },
        // `2 ** 10`
        Expr::Call(name, args) if name == "$pow" && args.len() == 2 => {
            match (fold(&args[0], constants)?, fold(&args[1], constants)?) {
                (Expr::Int(_), Expr::Int(y)) if y < 0 => {
                    return Err(
                        "negative exponent in an integer power; use floats such as 2.0 ** -1.0"
                            .into(),
                    )
                }
                (Expr::Int(x), Expr::Int(y)) => {
                    let power = u32::try_from(y).ok().and_then(|y| x.checked_pow(y));
                    // 底数是 0、1、-1 时，指数多大都不会溢出。
                    Expr::Int(match (power, x) {
                        (Some(power), _) => power,
                        (None, 0 | 1) => x,
                        (None, -1) => 1 - 2 * (y % 2),
                        _ => return Err(overflow()),
                    })
                }
                (Expr::Int(x), Expr::Float(y)) => Expr::Float(power(x as f64, y)?),
                (Expr::Float(x), Expr::Int(y)) => Expr::Float(power(x, y as f64)?),
                (Expr::Float(x), Expr::Float(y)) => Expr::Float(power(x, y)?),
                _ => return Err("type mismatch in constant".into()),
            }
        }
        Expr::Binary(op, left, right) => {
            let (a, b) = (fold(left, constants)?, fold(right, constants)?);
            let compare = |order: std::cmp::Ordering| {
                use std::cmp::Ordering::*;
                Expr::Bool(match op.as_str() {
                    "==" => order == Equal,
                    "!=" => order != Equal,
                    "<" => order == Less,
                    "<=" => order != Greater,
                    ">" => order == Greater,
                    _ => order != Less,
                })
            };
            let comparison = matches!(op.as_str(), "==" | "!=" | "<" | "<=" | ">" | ">=");
            match (a, b) {
                (Expr::Int(x), Expr::Int(y)) if comparison => compare(x.cmp(&y)),
                (Expr::Int(x), Expr::Int(y)) if op == "/" => {
                    if y == 0 {
                        return Err("division by zero in a constant".into());
                    }
                    Expr::Float(quotient(x, y))
                }
                (Expr::Int(_), Expr::Int(0)) if op == "//" || op == "%" => {
                    return Err("division by zero in a constant".into())
                }
                (Expr::Int(_), Expr::Int(y))
                    if matches!(op.as_str(), "<<" | ">>") && !(0..64).contains(&y) =>
                {
                    return Err("a constant is shifted by a count outside 0 to 63".into())
                }
                (Expr::Int(x), Expr::Int(y)) => Expr::Int(
                    match op.as_str() {
                        "+" => x.checked_add(y),
                        "-" => x.checked_sub(y),
                        "*" => x.checked_mul(y),
                        "/" => x.checked_div(y),
                        "//" => x
                            .checked_div_euclid(y)
                            .map(|_| x.div_euclid(y))
                            .and_then(|_| {
                                let q = x.checked_div(y)?;
                                Some(if x % y != 0 && (x < 0) != (y < 0) {
                                    q - 1
                                } else {
                                    q
                                })
                            }),
                        "%" if y == -1 => Some(0),
                        "%" => x.checked_rem(y).map(|r| {
                            if r != 0 && (r < 0) != (y < 0) {
                                r + y
                            } else {
                                r
                            }
                        }),
                        "&" => Some(x & y),
                        "|" => Some(x | y),
                        "^" => Some(x ^ y),
                        "<<" => Some(((x as u64) << y) as i64),
                        ">>" => Some(x >> y),
                        _ => return Err("type mismatch in constant".into()),
                    }
                    .ok_or_else(overflow)?,
                ),
                (Expr::Float(x), Expr::Float(y)) if comparison => {
                    // NaN 与任何数比较都不成立，只有 != 为真。
                    match x.partial_cmp(&y) {
                        Some(order) => compare(order),
                        None => Expr::Bool(op == "!="),
                    }
                }
                (Expr::Float(x), Expr::Float(y)) => Expr::Float(match op.as_str() {
                    "+" => x + y,
                    "-" => x - y,
                    "*" => x * y,
                    "/" | "//" | "%" if y == 0.0 => {
                        return Err("division by zero in a constant".into())
                    }
                    "/" => x / y,
                    "//" => floor_division(x, y).0,
                    "%" => floor_division(x, y).1,
                    _ => return Err("type mismatch in constant".into()),
                }),
                (Expr::Bool(x), Expr::Bool(y)) => Expr::Bool(match op.as_str() {
                    "&&" => x && y,
                    "||" => x || y,
                    "==" => x == y,
                    "!=" => x != y,
                    _ => return Err("type mismatch in constant".into()),
                }),
                (Expr::Text(x), Expr::Text(y)) if comparison => compare(x.cmp(&y)),
                (Expr::Text(x), Expr::Text(y)) if op == "+" => Expr::Text(x + &y),
                // 比大小用精确的值；NaN 与任何数比较都不成立，只有 != 为真。
                (Expr::Int(x), Expr::Float(y)) if comparison => match exact_order(x, y) {
                    Some(order) => compare(order),
                    None => Expr::Bool(op == "!="),
                },
                (Expr::Float(x), Expr::Int(y)) if comparison => match exact_order(y, x) {
                    Some(order) => compare(order.reverse()),
                    None => Expr::Bool(op == "!="),
                },
                // 整数与小数混用：整数变成小数（与 Python 相同）。
                (Expr::Int(x), Expr::Float(y)) => {
                    return fold(
                        &Expr::Binary(
                            op.clone(),
                            Box::new(Expr::Float(x as f64)),
                            Box::new(Expr::Float(y)),
                        ),
                        constants,
                    )
                }
                (Expr::Float(x), Expr::Int(y)) => {
                    return fold(
                        &Expr::Binary(
                            op.clone(),
                            Box::new(Expr::Float(x)),
                            Box::new(Expr::Float(y as f64)),
                        ),
                        constants,
                    )
                }
                _ => return Err("type mismatch in constant".into()),
            }
        }
        _ => return Err(fail()),
    })
}

/// 常量字面量的类型。
fn literal_type(expr: &Expr) -> Type {
    match expr {
        Expr::Int(_) => Type::Int,
        Expr::Float(_) => Type::Float,
        Expr::Bool(_) => Type::Bool,
        _ => Type::Owned,
    }
}

pub type SourcePosition = (usize, usize);
/// 改写出来的语句没有自己的位置：报错用外面那条语句的。
pub const NO_POSITION: SourcePosition = (0, 0);
// 语句序列：每条语句带上它在源码中的起始位置，供语义错误定位。
pub type Block = Vec<(Instruction, SourcePosition)>;

struct TripleString {
    start: SourcePosition,
    /// 开头用的引号，`"` 或 `'`；只有同一种引号才结束字符串。
    quote: char,
    /// 三引号字符串的这一行以单个反斜杠结尾：下一行直接接上，不算换行（同 Python）。
    joined: bool,
    raw: bool,
    raw_bytes: bool,
    interpolates: bool,
    depth: usize,
    text: String,
}

impl TripleString {
    fn token(self) -> Token {
        if self.interpolates {
            Token::Format(self.text)
        } else {
            Token::Text(self.text)
        }
    }

    /// 转义写出来的字符：f 串里 `\x7b` 是字面的花括号，不是插值的开头。
    fn push(&mut self, c: char) {
        if self.interpolates && matches!(c, '{' | '}') {
            self.text.push(c);
        }
        self.text.push(c);
    }
}

/// f 串里没有闭合的 `{`。
const OPEN_BRACE: &str = "this f\"...\" string has a { that is never closed; write {{ for a literal brace, or drop the f prefix if nothing is inserted";

/// 扫描单行字符切片里的字符串内容；返回 `Some(下一字符下标)` 表示字符串在本行闭合，
/// `None` 表示三引号字符串延伸到下一行。
fn scan_string_line(
    chars: &[char],
    mut j: usize,
    line: usize,
    last: bool,
    triple: bool,
    state: &mut TripleString,
) -> Result<Option<usize>, String> {
    let start = state.start;
    let error = |message: &str| format!("line {}, column {}: {message}", start.0, start.1);
    let line_error = |message: &str| format!("line {line}, column {}: {message}", start.1);
    let at = |k: usize| chars.get(k).copied();
    let quote = state.quote;
    loop {
        match at(j) {
            None if triple => {
                if last {
                    return Err(error("unterminated triple-quoted string literal"));
                }
                return Ok(None);
            }
            None => {
                return Err(line_error("this string has no closing quote on its line; add the quote, or use three quotes for text on several lines"))
            }
            // 插值里的字符串，两种引号都行：`f"{d["a"]}"`、`f"{d['a']}"`。
            Some(inner @ ('"' | '\'')) if state.depth > 0 => {
                state.text.push(inner);
                j += 1;
                loop {
                    match at(j) {
                        None => return Err(error(OPEN_BRACE)),
                        Some('\\') => {
                            state.text.push('\\');
                            if let Some(next) = at(j + 1) {
                                state.text.push(next);
                            }
                            j += 2;
                        }
                        Some(c) if c == inner => {
                            state.text.push(c);
                            j += 1;
                            break;
                        }
                        Some(c) => {
                            state.text.push(c);
                            j += 1;
                        }
                    }
                }
            }
            Some(c) if c == quote && triple => {
                if at(j + 1) == Some(quote) && at(j + 2) == Some(quote) {
                    return Ok(Some(j + 3));
                }
                state.text.push(c);
                j += 1;
            }
            Some('{') if state.interpolates => {
                if state.depth == 0 && at(j + 1) == Some('{') {
                    state.text.push_str("{{");
                    j += 2;
                } else {
                    state.depth += 1;
                    state.text.push('{');
                    j += 1;
                }
            }
            Some('}') if state.depth > 0 => {
                state.depth -= 1;
                state.text.push('}');
                j += 1;
            }
            Some('\\') if state.depth > 0 => {
                state.text.push('\\');
                if let Some(next) = at(j + 1) {
                    state.text.push(next);
                }
                j += 2;
            }
            Some(c) if c == quote => return Ok(Some(j + 1)),
            // 原始字符串里 `\"` 也不结束字符串，两个字符都保留（同 Python）。
            Some('\\') if state.raw => {
                state.text.push('\\');
                if let Some(next) = at(j + 1) {
                    state.text.push(next);
                    j += 2;
                } else {
                    j += 1;
                }
            }
            Some('\\') if at(j + 1) == Some('x') => {
                // `\xNN`：码点 U+00NN（与 Python 相同）；bytes 字面量里就是那个字节。
                let digits: String = (j + 2..j + 4).filter_map(at).collect();
                let value = u32::from_str_radix(&digits, 16)
                    .ok()
                    .filter(|_| digits.len() == 2)
                    .ok_or_else(|| error("\\x takes two hex digits, such as \\x0a or \\xff"))?;
                state.push(char::from_u32(value).expect("below 256"));
                j += 4;
            }
            Some('\\') if matches!(at(j + 1), Some('u' | 'U')) => {
                // `\uXXXX`、`\UXXXXXXXX`：Unicode 码点（与 Python 相同）；bytes 字面量里没有。
                let width = if at(j + 1) == Some('u') { 4 } else { 8 };
                if state.raw_bytes {
                    return Err(error(
                        "bytes literals take \\xNN escapes, not \\u; use \"...\".encode() for Unicode text",
                    ));
                }
                let digits: String = (j + 2..j + 2 + width).filter_map(at).collect();
                let value = u32::from_str_radix(&digits, 16)
                    .ok()
                    .filter(|_| digits.len() == width)
                    .ok_or_else(|| {
                        error("\\u takes four hex digits and \\U eight, such as \\u00e9 or \\U0001f600")
                    })?;
                state
                    .push(char::from_u32(value).ok_or_else(|| {
                        error("this \\u escape is not a valid Unicode character")
                    })?);
                j += 2 + width;
            }
            Some('\\') if triple && at(j + 1).is_none() && !last => {
                state.joined = true;
                return Ok(None);
            }
            Some('\\') => {
                state.text.push(match at(j + 1) {
                    Some('n') => '\n',
                    Some('r') => '\r',
                    Some('t') => '\t',
                    // Python 的 `\012` 是八进制：宁可报错，也不当成 `\0` 后面跟着 12。
                    Some('0') if at(j + 2).is_some_and(|c| c.is_ascii_digit()) => {
                        return Err(error(
                            "octal escapes such as \\012 aren't supported; write the character in hex, such as \\x0a",
                        ))
                    }
                    Some('0') => '\0',
                    Some('a') => '\x07',
                    Some('b') => '\x08',
                    Some('f') => '\x0c',
                    Some('v') => '\x0b',
                    Some(c @ ('"' | '\'' | '\\')) => c,
                    Some(c) => {
                        return Err(error(&format!(
                            "unknown escape \\{c} in a string; write \\\\ for a backslash, or put r before the quote to keep every backslash, as in r\"\\{c}\""
                        )))
                    }
                    None => return Err(error("this string has no closing quote on its line; add the quote, or use three quotes for text on several lines")),
                });
                j += 2;
            }
            Some(c) if state.raw_bytes && !c.is_ascii() => {
                return Err(error(
                    "bytes literals hold ASCII characters only; write other bytes as \\xNN, or use \"...\".encode() for UTF-8 text",
                ));
            }
            Some(c) => {
                state.text.push(c);
                j += 1;
            }
        }
    }
}

/// 词法分析。括号外的每个逻辑行以 `Newline` 结束；行首缩进比上一层深时产生 `Indent`，
/// 变浅时按缩进栈逐层产生 `Dedent`。括号里的换行和缩进不算，空行与只有注释的行跳过。
/// 返回记号、每个记号的起始位置，以及整个文件是否几乎没有缩进（缺缩进时据此提示复制丢了缩进）。
fn lex(source: &str) -> Result<(Vec<Token>, Vec<SourcePosition>, bool), String> {
    let (tokens, lines, flat, _) = lex_with(source)?;
    Ok((tokens, lines, flat))
}

type Lexed = (Vec<Token>, Vec<SourcePosition>, bool, Vec<bool>);

fn lex_with(source: &str) -> Result<Lexed, String> {
    let physical: Vec<&str> = source.split('\n').collect();
    let count = physical.len();
    let mut tokens = Vec::new();
    let mut lines = Vec::new();
    let mut indents = vec![0usize];
    // 还没闭合的括号：（括号字符, 位置）。括号层数就是它的长度。
    let mut open: Vec<(char, SourcePosition)> = Vec::new();
    let mut pending = false;
    let (mut code, mut indented) = (0usize, 0usize);
    let mut in_triple: Option<TripleString> = None;
    let mut multiline = Vec::with_capacity(count);
    for (index, raw) in physical.iter().enumerate() {
        let line = index + 1;
        let chars: Vec<char> = raw.trim_end_matches('\r').chars().collect();
        let last = index + 1 == count;
        let mut i = 0;
        let continues_triple = in_triple.is_some();
        multiline.push(continues_triple);
        if let Some(mut state) = in_triple.take() {
            if !std::mem::take(&mut state.joined) {
                state.text.push('\n');
            }
            match scan_string_line(&chars, 0, line, last, true, &mut state)? {
                Some(next_i) => {
                    lines.push(state.start);
                    tokens.push(state.token());
                    pending = true;
                    i = next_i;
                }
                None => {
                    in_triple = Some(state);
                    continue;
                }
            }
        } else if open.is_empty() {
            let start = chars
                .iter()
                .position(|c| !c.is_whitespace())
                .unwrap_or(chars.len());
            let rest = &chars[start..];
            if rest.is_empty() || rest[0] == '#' {
                continue;
            }
            if let Some(tab) = chars[..start].iter().position(|c| *c == '\t') {
                return Err(format!(
                    "line {line}, column {}: indentation contains a tab; run `zam fmt` to replace tabs with spaces",
                    tab + 1
                ));
            }
            code += 1;
            indented += usize::from(start > 0);
            if start > *indents.last().unwrap() {
                indents.push(start);
                tokens.push(Token::Indent);
                lines.push((line, start + 1));
            } else {
                while start < *indents.last().unwrap() {
                    indents.pop();
                    tokens.push(Token::Dedent);
                    lines.push((line, start + 1));
                }
                if start != *indents.last().unwrap() {
                    return Err(format!(
                        "line {line}, column {}: unindent does not match any outer indentation level",
                        start + 1
                    ));
                }
            }
            i = start;
        }
        while i < chars.len() {
            let c = chars[i];
            let column = i + 1;
            let error = |message: &str| format!("line {line}, column {column}: {message}");
            let at = |j: usize| chars.get(j).copied();
            let token = match c {
                c if c.is_whitespace() => {
                    i += 1;
                    continue;
                }
                '#' => break,
                '/' if at(i + 1) == Some('/') && chars[..i].iter().all(|c| c.is_whitespace()) => {
                    return Err(error(
                        "comments start with #; // is floor division, as in 7 // 2",
                    ));
                }
                '"' | '\'' => {
                    // 紧贴引号的前缀（同 Python）：`f"..."` 插值，`r"..."` 原始字符串（反斜杠原样
                    // 保留，写正则方便），`b"..."` 是 bytes，`rf`、`rb` 是两者合起来。
                    let prefix = match tokens.last() {
                        Some(Token::Word(word))
                            if lines.last() == Some(&(line, column.wrapping_sub(word.len()))) =>
                        {
                            word.to_ascii_lowercase()
                        }
                        _ => String::new(),
                    };
                    let known =
                        matches!(prefix.as_str(), "f" | "r" | "b" | "rf" | "fr" | "rb" | "br");
                    let raw = known && prefix.contains('r');
                    let raw_bytes = known && prefix.contains('b');
                    let interpolates = known && prefix.contains('f');
                    if raw_bytes {
                        *tokens.last_mut().expect("checked") = Token::Word("$bytes".into());
                    } else if interpolates {
                        tokens.pop();
                        lines.pop();
                    } else if raw {
                        *tokens.last_mut().expect("checked") = Token::Word("$raw".into());
                    }
                    // `"""..."""`、`'''...'''`：可以直接跨越多行并保留原始换行（同 Python）。
                    let triple = at(i + 1) == Some(c) && at(i + 2) == Some(c);
                    let start_j = if triple { i + 3 } else { i + 1 };
                    let mut state = TripleString {
                        start: (line, column),
                        quote: c,
                        joined: false,
                        raw,
                        raw_bytes,
                        interpolates,
                        depth: 0,
                        text: String::new(),
                    };
                    match scan_string_line(&chars, start_j, line, last, triple, &mut state)? {
                        Some(next_i) => {
                            i = next_i;
                            state.token()
                        }
                        None => {
                            in_triple = Some(state);
                            break;
                        }
                    }
                }
                c if c.is_ascii_alphabetic() || c == '_' => {
                    let mut j = i;
                    while at(j).is_some_and(|c| c.is_ascii_alphanumeric() || c == '_') {
                        j += 1;
                    }
                    let word = chars[i..j].iter().collect();
                    i = j;
                    Token::Word(word)
                }
                // `0xFF`、`0b1010`、`0o17`：与 Python 一样的进制前缀，数字之间可以有单个 `_`。
                // 记号里存十进制文本，后面按普通整数处理（超出 i64 照常报溢出）。
                '0' if matches!(at(i + 1), Some('x' | 'X' | 'b' | 'B' | 'o' | 'O')) => {
                    let radix = match at(i + 1) {
                        Some('x' | 'X') => 16,
                        Some('b' | 'B') => 2,
                        _ => 8,
                    };
                    let mut j = i + 2;
                    while at(j).is_some_and(|c| c.is_ascii_alphanumeric() || c == '_') {
                        j += 1;
                    }
                    let text: String = chars[i + 2..j].iter().collect();
                    if text.starts_with('_') || text.ends_with('_') || text.contains("__") {
                        return Err(error("integer separators must occur between digits"));
                    }
                    let digits = text.replace('_', "");
                    let value = u128::from_str_radix(&digits, radix).map_err(|_| {
                        error(&format!(
                            "invalid base-{radix} integer literal {}",
                            chars[i..j].iter().collect::<String>()
                        ))
                    })?;
                    i = j;
                    Token::Number(value.to_string())
                }
                c if c.is_ascii_digit() => {
                    let mut j = i;
                    let digits = |j: &mut usize| {
                        while at(*j).is_some_and(|c| c.is_ascii_digit() || c == '_') {
                            *j += 1;
                        }
                    };
                    digits(&mut j);
                    let integer: String = chars[i..j].iter().collect();
                    if integer.ends_with('_') || integer.contains("__") {
                        return Err(error("integer separators must occur between digits"));
                    }
                    let mut float = false;
                    // `1.5` 是浮点数；`0..n` 的点后面不是数字，整数照旧，点交给区间。
                    if at(j) == Some('.') && at(j + 1).is_some_and(|c| c.is_ascii_digit()) {
                        float = true;
                        j += 1;
                        digits(&mut j);
                    }
                    if matches!(at(j), Some('e' | 'E')) {
                        float = true;
                        j += 1;
                        if matches!(at(j), Some('+' | '-')) {
                            j += 1;
                        }
                        if !at(j).is_some_and(|c| c.is_ascii_digit()) {
                            return Err(error(
                                "expected digits in the f64 exponent, such as 1e9 or 2.5e-3",
                            ));
                        }
                        while at(j).is_some_and(|c| c.is_ascii_digit()) {
                            j += 1;
                        }
                    }
                    let number: String = chars[i..j].iter().collect();
                    i = j;
                    if !float {
                        Token::Number(number.replace('_', ""))
                    } else {
                        let bytes = number.as_bytes();
                        if (0..bytes.len()).any(|k| {
                            bytes[k] == b'_'
                                && !(bytes[k - 1].is_ascii_digit()
                                    && bytes.get(k + 1).is_some_and(u8::is_ascii_digit))
                        }) {
                            return Err(error("digit separators must occur between digits"));
                        }
                        let text = number.replace('_', "");
                        if !text.parse::<f64>().is_ok_and(f64::is_finite) {
                            return Err(error("f64 literal is out of range"));
                        }
                        Token::Float(text)
                    }
                }
                '(' | ')' | '{' | '}' | '[' | ']' | '/' | '.' | ':' | ',' | '=' | '&' | '-'
                | '>' | '<' | '+' | '*' | '%' | '!' | '|' | ';' | '?' | '^' | '~' | '@' => {
                    match c {
                        '(' | '[' | '{' => open.push((c, (line, column))),
                        ')' | ']' | '}' => {
                            open.pop();
                        }
                        _ => {}
                    }
                    i += 1;
                    Token::Symbol(c)
                }
                _ => return Err(error(&format!("unexpected character {c:?}"))),
            };
            tokens.push(token);
            lines.push((line, column));
            pending = true;
        }
        if in_triple.is_none() && open.is_empty() && pending {
            tokens.push(Token::Newline);
            lines.push((line, chars.len() + 1));
            pending = false;
        }
    }
    if let Some((c, (line, column))) = open.last() {
        return Err(format!(
            "line {line}, column {column}: '{c}' was never closed"
        ));
    }
    let end = (
        count,
        physical[count - 1].trim_end_matches('\r').chars().count() + 1,
    );
    if pending {
        tokens.push(Token::Newline);
        lines.push(end);
    }
    while indents.len() > 1 {
        indents.pop();
        tokens.push(Token::Dedent);
        lines.push(end);
    }
    lines.push(end);
    Ok((tokens, lines, code >= 2 && indented * 10 <= code, multiline))
}

/// 行首空白里的 Tab 展开成空格（补到下一个 4 的倍数）；行内其他位置的 Tab 不动。
pub fn expand_tabs(source: &str) -> String {
    source
        .split('\n')
        .map(|line| {
            let mut out = String::new();
            let mut column = 0;
            let mut chars = line.chars().peekable();
            while let Some(&c) = chars.peek() {
                match c {
                    ' ' => column += 1,
                    '\t' => {
                        let width = 4 - column % 4;
                        out.push_str(&" ".repeat(width));
                        column += width;
                        chars.next();
                        continue;
                    }
                    _ => break,
                }
                out.push(c);
                chars.next();
            }
            out.extend(chars);
            out
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// 一个逻辑行在格式化时需要的信息。
struct Logical {
    first: usize,
    last: usize,
    depth: usize,
    head: String,
    // 末尾是 `:` 且下一行缩进进去：后面跟着一个缩进块。
    opens: bool,
}

/// 格式化：缩进统一成 4 个空格，括号里的续行按括号层数缩进，注释按上下文的层级缩进；
/// 多行形式的 if/for/while/match 前后各留一个空行（块里第一条、前一行是注释、块结束处除外），
/// 连续空行压成一个，顶层声明之间留一个空行。注释和字符串原样保留，换行风格不变。
pub fn format(source: &str) -> Result<String, String> {
    if source.trim().is_empty() {
        return Ok(String::new());
    }
    let newline = if source.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let normalized = source.replace("\r\n", "\n");
    let text = expand_tabs(&normalized);
    parse(&text)?;
    let (tokens, positions, _, multiline) = lex_with(&text)?;
    let original: Vec<&str> = normalized.split('\n').collect();
    let physical: Vec<&str> = text.split('\n').collect();
    // 逻辑行：从 Indent/Dedent 之后的第一个记号到 Newline。
    let mut logical: Vec<Logical> = Vec::new();
    let mut depth = 0usize;
    let mut start: Option<usize> = None;
    for (i, token) in tokens.iter().enumerate() {
        match token {
            Token::Indent => depth += 1,
            Token::Dedent => depth -= 1,
            Token::Newline => {
                let first = start.take().expect("logical line has tokens");
                logical.push(Logical {
                    first: positions[first].0 - 1,
                    last: positions[i].0 - 1,
                    depth,
                    // `pub const` 的开头按 `const` 算，连续的常量之间不加空行。
                    head: match (&tokens[first], tokens.get(first + 1)) {
                        (Token::Word(word), Some(Token::Word(next))) if word == "pub" => {
                            next.clone()
                        }
                        (Token::Word(word), _) => word.clone(),
                        (Token::Symbol('@'), _) => "@".into(),
                        _ => String::new(),
                    },
                    opens: tokens.get(i + 1) == Some(&Token::Indent),
                });
            }
            _ => {
                if start.is_none() {
                    start = Some(i);
                }
            }
        }
    }
    // 每个物理行属于哪个逻辑行，以及续行行首的括号层数（行首是闭括号时少一层）。
    let mut owner: Vec<Option<usize>> = vec![None; physical.len()];
    let mut nesting = vec![0usize; physical.len()];
    let mut by_line: Vec<Vec<&Token>> = vec![Vec::new(); physical.len()];
    for (i, token) in tokens.iter().enumerate() {
        if !matches!(token, Token::Indent | Token::Dedent | Token::Newline) {
            by_line[positions[i].0 - 1].push(token);
        }
    }
    for (index, line) in logical.iter().enumerate() {
        let mut bracket = 0usize;
        for number in line.first..=line.last {
            owner[number] = Some(index);
            let closes = by_line[number]
                .first()
                .is_some_and(|t| matches!(t, Token::Symbol(')' | ']' | '}')));
            nesting[number] = bracket.saturating_sub(usize::from(closes));
            for token in &by_line[number] {
                match token {
                    Token::Symbol('(' | '[' | '{') => bracket += 1,
                    Token::Symbol(')' | ']' | '}') => bracket = bracket.saturating_sub(1),
                    _ => {}
                }
            }
        }
    }
    #[derive(Clone, PartialEq)]
    enum Entry {
        Blank,
        Comment(usize, String),
        // 物理行文字、缩进层级、所属逻辑行、是否是逻辑行的第一行。
        Code(usize, String, usize, bool),
        // 跨行三引号字符串的续行与闭合行：原样保留，不改缩进也不压缩空行。
        Verbatim(String),
    }
    let mut entries: Vec<Entry> = Vec::new();
    // 每层缩进在原文里的列，用来给注释找层级。
    let mut columns: Vec<usize> = vec![0];
    let mut previous: Option<usize> = None;
    for (number, raw) in physical.iter().enumerate() {
        if multiline[number] {
            entries.push(Entry::Verbatim(original[number].to_owned()));
            continue;
        }
        let trimmed = raw.trim();
        if let Some(index) = owner[number] {
            let line = &logical[index];
            if number == line.first {
                let column = raw.len() - raw.trim_start().len();
                columns.truncate(line.depth);
                columns.push(column);
                previous = Some(index);
                entries.push(Entry::Code(line.depth, trimmed.to_owned(), index, true));
            } else if trimmed.is_empty() {
                entries.push(Entry::Blank);
            } else {
                entries.push(Entry::Code(
                    line.depth + nesting[number],
                    trimmed.to_owned(),
                    index,
                    false,
                ));
            }
            continue;
        }
        if trimmed.is_empty() {
            entries.push(Entry::Blank);
            continue;
        }
        // 注释行：紧跟块头时属于块；否则取原文列不超过它的最深一层，夹在前后两行的层级之间。
        let next = (number..physical.len())
            .find_map(|n| owner[n])
            .map(|i| logical[i].depth);
        let before = previous.map_or(0, |i| logical[i].depth);
        let after = next.unwrap_or(0);
        let column = raw.len() - raw.trim_start().len();
        let level = if after > before {
            after
        } else {
            (after..=before)
                .rev()
                .find(|&k| columns.get(k).is_some_and(|&c| c <= column))
                .unwrap_or(after)
        };
        entries.push(Entry::Comment(level, trimmed.to_owned()));
    }
    // 语句的范围：if 连同它的 elif/else，一直到下一条同层或更浅的语句之前。
    let end_of = |index: usize| {
        let depth = logical[index].depth;
        // 循环也能有 else（循环没有被 break 打断时执行）。
        let chain = match logical[index].head.as_str() {
            "if" => &["elif", "else"][..],
            "for" | "while" => &["else"][..],
            _ => &[],
        };
        let mut end = index;
        for (k, line) in logical.iter().enumerate().skip(index + 1) {
            if line.depth < depth || (line.depth == depth && !chain.contains(&line.head.as_str())) {
                break;
            }
            end = k;
        }
        end
    };
    let mut before_line: BTreeSet<usize> = BTreeSet::new();
    // 语句结束的物理行 → 语句的层级；空行加在之后第一个不比它深的行前面（块内的尾注释留在块里）。
    let mut after_line: BTreeMap<usize, usize> = BTreeMap::new();
    for (index, line) in logical.iter().enumerate() {
        if !matches!(line.head.as_str(), "if" | "for" | "while" | "match") {
            continue;
        }
        let end = end_of(index);
        if !(index..=end).any(|k| logical[k].opens) {
            continue;
        }
        let first_in_block = index == 0 || logical[index - 1].depth < line.depth;
        if !first_in_block {
            before_line.insert(line.first);
        }
        let next = logical.get(end + 1);
        if next.is_some_and(|next| next.depth == line.depth) {
            after_line.insert(logical[end].last, line.depth);
        }
    }
    // 顶层声明之间（连续的 use、const、extern fn 除外），空行放在声明前面紧挨着的注释之前。
    let top: Vec<usize> = (0..logical.len())
        .filter(|&i| logical[i].depth == 0)
        .collect();
    for pair in top.windows(2) {
        let (a, b) = (&logical[pair[0]], &logical[pair[1]]);
        if a.head == b.head && matches!(a.head.as_str(), "use" | "const" | "extern") {
            continue;
        }
        // 装饰器紧贴着它下面的 fn。
        if a.head == "@" {
            continue;
        }
        before_line.insert(b.first);
    }
    let mut out: Vec<Entry> = Vec::new();
    let mut pending: Option<usize> = None;
    for (number, entry) in entries.into_iter().enumerate() {
        if let Some(depth) = pending {
            match &entry {
                Entry::Blank => pending = None,
                Entry::Comment(level, _) if *level > depth => {}
                _ => {
                    if out.last() != Some(&Entry::Blank) {
                        out.push(Entry::Blank);
                    }
                    pending = None;
                }
            }
        }
        let wants_blank = before_line.contains(&number);
        if wants_blank {
            // 往回跳过紧挨着的注释，空行放在注释前面；前一行已经是注释时不加（顶层除外）。
            let top_level = owner[number].is_some_and(|i| logical[i].depth == 0);
            let mut at = out.len();
            if top_level {
                while at > 0 && matches!(out[at - 1], Entry::Comment(..)) {
                    at -= 1;
                }
            }
            if at > 0 && matches!(out[at - 1], Entry::Code(..)) {
                out.insert(at, Entry::Blank);
            }
        }
        if entry == Entry::Blank && (out.is_empty() || out.last() == Some(&Entry::Blank)) {
            continue;
        }
        out.push(entry);
        if let Some(&depth) = after_line.get(&number) {
            pending = Some(depth);
        }
    }
    while out.last() == Some(&Entry::Blank) {
        out.pop();
    }
    let mut formatted = String::new();
    for entry in &out {
        match entry {
            Entry::Blank => {}
            Entry::Comment(level, text) | Entry::Code(level, text, _, _) => {
                formatted.push_str(&"    ".repeat(*level));
                formatted.push_str(text);
            }
            Entry::Verbatim(raw) => {
                formatted.push_str(raw);
            }
        }
        formatted.push_str(newline);
    }
    Ok(formatted)
}

struct Parser {
    tokens: Vec<Token>,
    lines: Vec<SourcePosition>,
    position: usize,
    type_names: BTreeMap<u64, String>,
    // 当前函数的上下文；`catch` 的代码块出现在表达式位置，需要它来解析语句。
    imports: Vec<String>,
    result: Type,
    // 块末尾的调用被暂当作隐式返回值的语句位置；函数体解析完后由 `untail` 按尾部位置修正。
    implicit: BTreeSet<SourcePosition>,
    // 写了 `return` 关键字的语句位置。其他 Return 来自块尾的裸表达式：catch 块里它是回退值。
    explicit: BTreeSet<SourcePosition>,
    // `x += e` 这类语句的位置：解析出来和 `x = x + e` 一样，但它是改原来的列表，不是新建一个。
    compound: BTreeSet<SourcePosition>,
    // 整个文件几乎没有缩进：缺缩进块的报错里提示可能是复制时丢了缩进。
    flat: bool,
    // 要插在当前语句前面的语句：对调用结果做字面量 match 时，先把值存进隐藏变量。
    pending: Vec<Instruction>,
    temps: usize,
    // 正在解析的泛型函数的类型参数：这些名字是类型参数，不是结构体。
    type_params: Vec<String>,
    // 正在解析的泛型结构体或枚举的类型参数：方法的 self 是 `Owner[T]`。
    owner_generics: Vec<String>,
    // 源码各行：`assert` 失败时把条件原文写进报错。
    text: Vec<String>,
    // 刚解析完的参数表里各参数的默认值；`take_defaults` 取走。
    defaults: Vec<Option<Expr>>,
    // 已声明的常量：参数默认值可以用它们。
    constants: BTreeMap<String, Constant>,
    // 刚解析的类型参数上的接口约束（`[T: Shape]`）。
    bounds: Vec<(String, Type)>,
    // 普通字符串里像插值的 `{...}`：位置、原文、里面提到的名字。函数解析完，名字确实在作用域里
    // 的，就是忘了写 f（见 `missing_prefix`）。
    suspects: Vec<(SourcePosition, String, BTreeSet<String>)>,
    /// 已经确认漏写 f 的字符串，解析完一起报。
    unprefixed: Vec<String>,
    /// 见 `Module::mentions`。
    mentions: BTreeSet<(usize, String)>,
    /// 这个文件自己定义的顶层函数：`zip`、`any` 之类重名时用自己的。
    own: BTreeSet<String>,
    /// 正在解析的各层循环：后面跟着 `else` 的，记下“有没有 break”的隐藏变量和它用没用到。
    loops: Vec<Option<(String, bool)>>,
}

/// 循环的 `else` 块；循环里有 break 时带上记着“break 过”的隐藏变量。
type LoopElse = (Option<String>, Block);

/// 没有 break 的循环后面的 `else` 块的条件：块总会执行，块里返回就是一定返回。用户写的
/// `if true:` 不是这个样子，照旧按可能不执行算。
fn always() -> Expr {
    Expr::Unary('b', Box::new(Expr::Bool(true)))
}
pub fn is_always(condition: &Expr) -> bool {
    matches!(condition, Expr::Unary('b', inner) if matches!(**inner, Expr::Bool(true)))
}

/// `a = b = 0`。
/// 别的语言的匿名函数：`(x) => x + 1`、`|x| x + 1`。
const ARROW: &str =
    "a short function is written fn(x): x + 1, with its parameters in parentheses and a colon";
const REST: &str =
    "let cannot take the rest of a list with *rest; write let first = xs[0] and let rest = xs[1:]";
const ONE_ASSIGNMENT: &str =
    "expected one = in an assignment; assign each variable on its own line";
/// `xs[i], xs[j] = xs[j], xs[i]` 改写成的内部方法。
pub const SWAP: &str = "$swap";

const SLICE_ASSIGNMENT: &str = "cannot assign to a slice; assign the items one by one, such as xs[i] = v, or build a new list, such as xs = xs[:1] + ys + xs[3:]";
/// `xs[1:3]`、`xs[::2]`：切片在语法树里是方法调用。
fn is_slice(target: &Expr) -> bool {
    let (Expr::Method(_, method, _)
    | Expr::ElementMethod(_, _, _, method, _)
    | Expr::Chain(_, method, _)) = target
    else {
        return false;
    };
    matches!(method.as_str(), "slice" | "$stride")
}

/// `目标 = 值` 的语句。
fn assignment(target: Expr, value: Expr) -> Result<Instruction, String> {
    Ok(match target {
        target if is_slice(&target) => return Err(SLICE_ASSIGNMENT.into()),
        Expr::Variable(name) => Instruction::Assign(name, value),
        Expr::Field(local, field) => Instruction::AssignField(local, field, value),
        Expr::Index(local, index) => Instruction::AssignIndex(local, *index, value),
        Expr::IndexField(local, index, field) => {
            Instruction::AssignIndexField(local, *index, field, value)
        }
        target if crate::collections::assignable(&target) => {
            let put = crate::collections::PUT.to_owned();
            Instruction::Call(Expr::Chain(Box::new(target), put, vec![value]))
        }
        _ => return Err("expected a variable, field or index before =".into()),
    })
}

/// `for` 后面的循环变量：一个名字，或要拆开的 `a, b`、`i, (a, b)`。
#[derive(Clone)]
enum Target {
    Name(String),
    Tuple(Vec<Target>),
}

impl Target {
    fn names(&self) -> Vec<String> {
        match self {
            Target::Name(name) => vec![name.clone()],
            Target::Tuple(items) => items.iter().flat_map(Target::names).collect(),
        }
    }
}

/// `in` 后面的东西。`enumerate`、`zip`、`reversed`、`range`、`map`、`filter` 只在这里认，展开成
/// 普通循环。
enum Source {
    /// `xs`、`&xs`、`&mut xs`。
    Path(String, bool),
    /// 其他表达式：先算出来放进隐藏变量，再走它。
    Value(Expr),
    /// `range(a, b, step)`、`a..b`。
    Range(Expr, Expr, Option<Expr>),
    /// `enumerate(xs, start)`。
    Enumerate(Box<Source>, Expr),
    Zip(Vec<Source>),
    /// `reversed(xs)`；第二项是长度，`count` 算好后填上。
    Reversed(Box<Source>, Option<Expr>),
    /// `m.items()`：只在有两个循环变量时用；里面是字典的路径，或算出字典的表达式。
    Items(Box<Source>),
    /// `map(f, xs)`：里面的循环变量、来源，和每一步给出的值。
    Map(Target, Box<Source>, Expr),
    /// `filter(f, xs)`：里面的循环变量、来源，和留下它的条件。
    Filter(String, Box<Source>, Expr),
}

impl Source {
    /// `&mut xs`、`enumerate(&mut xs)`。
    fn mutable(&self) -> bool {
        match self {
            Source::Path(_, mutable) => *mutable,
            Source::Enumerate(inner, _) | Source::Reversed(inner, _) | Source::Items(inner) => {
                inner.mutable()
            }
            Source::Zip(sources) => sources.iter().any(Source::mutable),
            Source::Map(_, inner, _) | Source::Filter(_, inner, _) => inner.mutable(),
            Source::Value(_) | Source::Range(..) => false,
        }
    }
}

fn lazy_value(name: &str) -> String {
    format!("{name}(...) gives its values one at a time; loop over it with for, or write list({name}(...)) to store them")
}

const RANGE_USAGE: &str =
    "range takes one to three arguments, such as range(n), range(a, b) or range(a, b, step)";

/// match 的一个分支：枚举变体、字面量（`1 | 2`、`"a"`、`true`）或 `_`。
enum Arm {
    Variant(Pattern),
    Values(Vec<Expr>),
    Wildcard,
}
impl Arm {
    fn pattern(self) -> Pattern {
        match self {
            Arm::Variant(pattern) => pattern,
            _ => (None, Vec::new()),
        }
    }
}

/// 没有调用的表达式：重复求值不会产生额外副作用（复合赋值的下标用它判断）。
fn pure(expr: &Expr) -> bool {
    match expr {
        Expr::Int(_)
        | Expr::Float(_)
        | Expr::Bool(_)
        | Expr::Text(_)
        | Expr::Variable(_)
        | Expr::Borrow(_, _)
        | Expr::Field(_, _) => true,
        Expr::Format(segments) => segments.iter().all(pure),
        Expr::Unary(_, inner) | Expr::Index(_, inner) | Expr::IndexField(_, inner, _) => {
            pure(inner)
        }
        Expr::Binary(_, left, right) => pure(left) && pure(right),
        Expr::Tuple(items) => items.iter().all(pure),
        _ => false,
    }
}

fn is_text(ty: Type) -> bool {
    matches!(ty, Type::Owned | Type::Shared | Type::Mutable)
}

/// 算术运算的结果类型：左操作数是 f64 就是 f64，否则按 i64 检查。
/// 位运算：只用于 i64，结果也是 i64。
pub fn bitwise(op: &str) -> bool {
    matches!(op, "&" | "|" | "^" | "<<" | ">>")
}

pub fn numeric(ty: Type) -> Type {
    if ty == Type::Float {
        Type::Float
    } else {
        Type::Int
    }
}

/// 只有函数尾部的调用才是隐式返回值：函数体的最后一条，以及尾部 if/else 分支的最后一条。
/// 循环体与非尾部分支里的末尾调用只求值、不返回（否则 `while c { f() }` 会在第一轮就返回）。
/// `catch` 代码块必须返回，保持原样。
/// `call() catch e: value` 的回退值：catch 块只有一个表达式语句时就是它。检查器与生成器共用。
/// 空的列表或字典字面量（`[]`、`{}`）当回退值时，类型就是调用成功时的类型。
pub fn empty_fallback(value: &Expr, success: Type) -> bool {
    match value {
        Expr::Array(items) => items.is_empty() && matches!(success, Type::List(_)),
        Expr::MapLit(items) => items.is_empty() && matches!(success, Type::Map(_, _)),
        _ => false,
    }
}

/// catch 块的（前面几行, 最后那个值, 它的位置），见 `catch_tail`。
pub type CatchTail<'a> = (
    &'a [(Instruction, SourcePosition)],
    &'a Expr,
    SourcePosition,
);

/// 多行的 catch 块：最后一行是单独的值（不是调用）时，它就是出错时的值，前面几行先执行：
///
/// ```text
/// let port = int(text) catch e:
///     println(f"bad port: {e}")
///     8080
/// ```
///
/// 单独的值在别处不能成句，所以这样认不会改变已有代码的意思。检查器与生成器共用。
/// 字面量当接收者（`[2, 3, 5][i]`、`[2, 3].index_of(3)`，列表常量代入后就是这样）：整数字面量
/// 平时是定长数组，这里当列表用，才有下标和列表方法。检查器与生成器共用。
pub fn literal_list(ty: Type, receiver: &Expr) -> Type {
    match (ty, receiver) {
        (Type::ArrayInt(_), Expr::Array(_)) => Type::List(Elem::Int),
        (ty, _) => ty,
    }
}

/// 枚举没有这个变体：列出它有的。
fn unknown_variant(declaration: &Struct, short: &str, variant: &str) -> String {
    let names = declaration
        .variants
        .iter()
        .map(|(name, _, _)| name.as_str());
    let names: Vec<&str> = names.collect();
    format!(
        "unknown variant {variant} of {short}; the variants of {short} are {}",
        names.join(", ")
    )
}

/// 结构体没有这个字段：列出它有的。`shown` 是报错里写的类型名，`name` 是声明的名字。
fn unknown_field(declaration: &Struct, shown: &str, name: &str, field: &str) -> String {
    if !declaration.variants.is_empty() {
        return format!("unknown field {field}; {shown} is an enum, so read its values with match");
    }
    let names: Vec<&str> = declaration.fields.iter().map(|(n, _)| n.as_str()).collect();
    if tuple_id(Type::Record(record_id(name))).is_some() {
        let last = names.len().saturating_sub(1);
        return format!("unknown field {field}; the last item of this tuple is t[{last}]");
    }
    if names.is_empty() {
        return format!("unknown field {field}; {shown} has no fields");
    }
    format!(
        "unknown field {field}; the fields of {shown} are {}",
        names.join(", ")
    )
}

/// 参数或字段 `name` 的默认值对不上它的类型时的报错。
fn default_error(
    name: &str,
    default: &Expr,
    ty: Type,
    structs: &BTreeMap<String, Struct>,
) -> Option<String> {
    if default_fits(default, ty, structs) {
        return None;
    }
    if let Expr::Variant(owner, variant, _) = default {
        let known = |s: &Struct| s.variants.iter().any(|(v, _, _)| v == variant);
        if let Some(declaration) = structs.get(owner).filter(|s| !known(s)) {
            let short = owner.rsplit(':').next().unwrap_or(owner);
            return Some(unknown_variant(declaration, short, variant));
        }
    }
    Some(format!(
        "type mismatch: the default value of {name} is not {}",
        type_text(ty, structs)
    ))
}

/// 默认值的类型：数字、布尔、字符串、`Option.None`，以及由它们组成的列表与字典（`= []`、`= {}`）。
fn default_fits(default: &Expr, ty: Type, structs: &BTreeMap<String, Struct>) -> bool {
    let owned = temporary_borrow(ty).unwrap_or(ty);
    match (default, owned) {
        (Expr::Int(_), Type::Int | Type::Float) => true,
        (Expr::Float(_), Type::Float) => true,
        (Expr::Bool(_), Type::Bool) => true,
        (Expr::Text(_), Type::Owned | Type::Shared) => true,
        (Expr::Array(items), Type::List(elem)) => items
            .iter()
            .all(|item| default_fits(item, elem.ty(), structs)),
        // `set()` 和 `{}` 都是空的集合。
        (Expr::MapLit(pairs), Type::Map(_, SET)) => pairs.is_empty(),
        (Expr::MapLit(pairs), Type::Map(key, value)) => pairs.iter().all(|(k, v)| {
            default_fits(k, key.ty(), structs) && default_fits(v, value.ty(), structs)
        }),
        (Expr::SetLit(items), Type::Map(key, SET)) => {
            let mut items = items.iter();
            items.all(|item| default_fits(item, key.ty(), structs))
        }
        (Expr::Tuple(items), Type::Record(id)) if tuple_fields(id).is_some() => {
            let fields = tuple_fields(id).unwrap_or_default();
            let mut pairs = items.iter().zip(&fields);
            items.len() == fields.len()
                && pairs.all(|(item, field)| default_fits(item, *field, structs))
        }
        (Expr::Variant(name, variant, args), Type::Record(id))
            if name != OPTION && option_inner(owned).is_none() =>
        {
            let Some((declared, structure)) = struct_of(id, structs) else {
                return true;
            };
            let declared = instance_of(id).map_or(declared.clone(), |(template, _, _)| template);
            let found = structure.variants.iter().find(|(v, _, _)| v == variant);
            *name == declared
                && found.is_some_and(|(_, first, count)| {
                    let fields = &structure.fields[*first..first + count];
                    let mut pairs = args.iter().zip(fields);
                    args.len() == *count
                        && pairs.all(|(arg, (_, ty))| default_fits(arg, *ty, structs))
                })
        }
        _ => match option_inner(owned) {
            Some(inner) => {
                matches!(default, Expr::Variant(name, variant, _) if name == OPTION && variant == "None")
                    || default_fits(default, inner, structs)
            }
            // 类型参数：用到时才知道是什么。
            None => matches!(owned, Type::Record(id) if struct_of(id, structs).is_none()),
        },
    }
}

pub fn catch_tail(block: &Block) -> Option<CatchTail<'_>> {
    let ((Instruction::Call(value), position), prefix) = block.split_last()? else {
        return None;
    };
    let called = match value {
        Expr::Call(name, _) => name != crate::sharing::SHARED,
        Expr::Method(..)
        | Expr::ElementMethod(..)
        | Expr::Chain(..)
        | Expr::Catch(..)
        | Expr::Try(..) => true,
        _ => false,
    };
    (!prefix.is_empty() && !called).then_some((prefix, value, *position))
}

pub fn catch_fallback(block: &Block) -> Option<&Expr> {
    match block.as_slice() {
        [(Instruction::Call(value), _)] => Some(value),
        _ => None,
    }
}
/// 回退值的类型能不能当作调用的成功值：同类型，整数当小数，借用的字符串会复制成 owned。
pub fn fallback_fits(found: Type, success: Type) -> bool {
    found == success
        || (found == Type::Int && success == Type::Float)
        || (success == Type::Owned && is_string(found))
        || matches!((found, success), (Type::RecordRef(a, _), Type::Record(b)) if a == b && copied(success))
}
/// 元素（或元素里 `field` 路径上的值）的路径。
fn element_path(path: &str, field: &str) -> String {
    match field {
        "" => format!("{path}.{STEP}"),
        field => format!("{path}.{STEP}.{field}"),
    }
}
/// `for` 的各个循环变量指着 `place` 里的哪里；序号不指着任何东西。
fn each_origins(place: &str, container: Type, pair: bool, walk: Walk) -> Vec<Option<String>> {
    let map = matches!(container, Type::Map(..));
    let item = Some(match map {
        true => format!("{place}.{KEY}"),
        false => format!("{place}.{STEP}"),
    });
    match (walk, pair) {
        (Walk::Enumerate, _) => vec![None, item],
        (Walk::Items, _) if map => vec![item, Some(format!("{place}.{STEP}"))],
        (_, false) => vec![item],
        (_, true) => (0..2)
            .map(|at| item.as_ref().map(|item| format!("{item}.{at}")))
            .collect(),
    }
}
/// 位置表达式的路径（`grid[r]` 是 `grid.[]`）；不是位置时是 None。
fn place_path(expr: &Expr) -> Option<String> {
    Some(match expr {
        Expr::Variable(path) | Expr::Borrow(path, false) => path.clone(),
        Expr::Field(root, field) => format!("{root}.{field}"),
        Expr::Index(path, _) => format!("{path}.{STEP}"),
        Expr::BorrowIndex(path, _, field, false) if field.is_empty() => format!("{path}.{STEP}"),
        Expr::IndexField(path, _, field) | Expr::BorrowIndex(path, _, field, false) => {
            format!("{path}.{STEP}.{field}")
        }
        Expr::Call(name, args) if name == crate::desugar::SEQUENCE => place_path(args.first()?)?,
        _ => return None,
    })
}
/// `for i, w in enumerate(ws): ws[i] = w.upper()`：循环体换掉正在走的元素。Python 的循环变量一直是
/// 换之前的那个值，借来的循环变量做不到，所以先复制一份。只看写法；借用检查另外保证安全，
/// 这里漏掉的写法会报错，不会出错。`places` 是各个名字借自哪里。
fn own_items(body: &mut Block, places: &mut BTreeMap<String, String>) {
    fn origin(places: &BTreeMap<String, String>, path: &str) -> String {
        let (root, rest) = path.split_at(path.find('.').unwrap_or(path.len()));
        match places.get(root) {
            Some(place) => format!("{place}{rest}"),
            None => path.to_owned(),
        }
    }
    // 循环体里有没有换掉 `list` 的元素。`d[k] = ...`（k 是循环自己的键）不算：键没有变。
    fn replaces(
        body: &[(Instruction, SourcePosition)],
        places: &BTreeMap<String, String>,
        list: &str,
        keys: &[&String],
    ) -> bool {
        let own = |index: &Expr| match index {
            Expr::Variable(name) => keys == [name],
            Expr::Tuple(items) => {
                items.len() == keys.len()
                    && items
                        .iter()
                        .zip(keys)
                        .all(|(item, key)| matches!(item, Expr::Variable(name) if name == *key))
            }
            _ => false,
        };
        body.iter().any(|(instruction, _)| match instruction {
            Instruction::AssignIndex(path, index, _) => {
                origin(places, path) == list && !own(index_steps(path, index).1)
            }
            // `xs[i], xs[j] = xs[j], xs[i]`
            Instruction::Call(Expr::Call(name, _)) => name
                .strip_suffix(SWAP)
                .and_then(|path| path.strip_suffix('.'))
                .is_some_and(|path| origin(places, path) == list),
            Instruction::Call(Expr::ElementMethod(path, _, field, method, _)) if method == SWAP => {
                origin(places, &element_path(path, field)) == list
            }
            Instruction::If(_, yes, no) => {
                replaces(yes, places, list, keys) || replaces(no, places, list, keys)
            }
            Instruction::While(_, nested)
            | Instruction::For(_, _, _, nested)
            | Instruction::Each(_, _, _, _, _, nested) => replaces(nested, places, list, keys),
            Instruction::Match(_, arms) => arms
                .iter()
                .any(|(_, arm)| replaces(arm, places, list, keys)),
            _ => false,
        })
    }
    // `name` 是 `item` 的一份副本，用起来和借来的一样。
    fn copied(name: &str, item: Expr) -> [Instruction; 2] {
        let own = format!("{OWN}{name}");
        let copy = Expr::Call("$copy".into(), vec![item]);
        [
            Instruction::Let(own.clone(), false, None, copy),
            Instruction::Let(name.to_owned(), false, None, Expr::Borrow(own, false)),
        ]
    }
    let mut index = 0;
    while index < body.len() {
        let (before, rest) = body.split_at_mut(index + 1);
        let (instruction, at) = &mut before[index];
        let at = *at;
        match instruction {
            Instruction::Let(name, mutable, _, value) => {
                let place = match mutable {
                    true => None,
                    false => place_path(value).map(|path| origin(places, &path)),
                };
                let stepped = matches!(&*value, Expr::BorrowIndex(_, step, field, false) if field.is_empty() && hidden_step(step));
                let list = place
                    .as_deref()
                    .and_then(|place| place.strip_suffix(STEP)?.strip_suffix('.'));
                if stepped && list.is_some_and(|list| replaces(rest, places, list, &[])) {
                    let name = name.clone();
                    let item = std::mem::replace(value, Expr::Bool(false));
                    places.remove(&name);
                    let copies = copied(&name, item).map(|instruction| (instruction, at));
                    body.splice(index..=index, copies);
                    index += 2;
                    continue;
                }
                match place {
                    Some(place) => places.insert(name.clone(), place),
                    None => places.remove(name),
                };
            }
            Instruction::Unpack(names, _, value) => {
                let place = place_path(value).map(|path| origin(places, &path));
                for (at, name) in names.iter().enumerate() {
                    match &place {
                        Some(place) => places.insert(name.clone(), format!("{place}.{at}")),
                        None => places.remove(name),
                    };
                }
            }
            Instruction::Rebind(name, _) => {
                places.remove(name);
            }
            Instruction::If(_, yes, no) => {
                own_items(yes, places);
                own_items(no, places);
            }
            Instruction::Match(_, arms) => {
                for (_, arm) in arms {
                    own_items(arm, places);
                }
            }
            Instruction::While(_, nested) => own_items(nested, places),
            Instruction::For(name, _, _, nested) => {
                places.remove(name);
                own_items(nested, places);
            }
            Instruction::Each(first, second, path, mutable, walk, nested) => {
                let list = origin(places, path);
                // 元素绑定到哪些名字上：`enumerate` 的序号、`items()` 的键不是。
                let items: Vec<&mut String> = match (*walk, second) {
                    (Walk::Each, None) => vec![first],
                    (Walk::Each, Some(second)) => vec![first, second],
                    (_, second) => {
                        places.remove(first);
                        second.iter_mut().collect()
                    }
                };
                let keys: Vec<&String> = match walk {
                    Walk::Items => Vec::new(),
                    _ => items.iter().map(|name| &**name).collect(),
                };
                let copies = !*mutable && replaces(nested, places, &list, &keys);
                let split = items.len() == 2;
                let mut first = Vec::new();
                for (at, name) in items.into_iter().enumerate() {
                    if copies {
                        let item = format!("{EACH}{name}");
                        places.remove(name);
                        first.extend(copied(name, Expr::Variable(item.clone())));
                        *name = item;
                    } else if *mutable {
                        places.remove(name);
                    } else {
                        let place = match split {
                            true => format!("{list}.{STEP}.{at}"),
                            false => format!("{list}.{STEP}"),
                        };
                        places.insert(name.clone(), place);
                    }
                }
                own_items(nested, places);
                nested.splice(0..0, first.into_iter().map(|instruction| (instruction, at)));
            }
            _ => {}
        }
        index += 1;
    }
}
/// 代码块里整个赋值的名字，和每个名字第一次赋值的位置。里面定义的函数不算：它有自己的变量。
fn assigned(
    body: &mut [(Instruction, SourcePosition)],
    out: &mut BTreeMap<String, SourcePosition>,
) {
    for (instruction, at) in body {
        match instruction {
            Instruction::Assign(name, _) => {
                out.entry(name.clone()).or_insert(*at);
            }
            Instruction::If(_, yes, no) => {
                assigned(yes, out);
                assigned(no, out);
            }
            Instruction::While(_, body)
            | Instruction::For(_, _, _, body)
            | Instruction::Each(_, _, _, _, _, body) => assigned(body, out),
            Instruction::Match(_, arms) => arms.iter_mut().for_each(|(_, arm)| assigned(arm, out)),
            _ => {}
        }
        // `f() catch e:` 的代码块。
        let _ = visit_instruction_mut(instruction, &mut |expr| {
            if let Expr::Catch(_, _, body) = expr {
                assigned(body, out);
            }
            Ok(())
        });
    }
}
/// 给参数、循环变量 `names` 赋值（`s = s.strip()`），同 Python：这个名字从此是新的值，调用者手里的、
/// 列表里的都不变。第一次赋值就在 `body` 这一层时，那条语句改成 `Rebind`；第一次赋值在里层的代码块
/// 里、是在原来的值上接着改（`xs += ...`，位置在 `compound` 里），或者名字被里面定义的函数用到时，先在
/// 开头换成自己的一份（见 `desugar::rebound`），后面的赋值就和 `let mut` 的变量一样。`parameter` 只
/// 影响报错的说法。
fn rebind(
    names: &[String],
    body: &mut Block,
    compound: &BTreeSet<SourcePosition>,
    parameter: bool,
) {
    if names.is_empty() {
        return;
    }
    let mut found = BTreeMap::new();
    assigned(body, &mut found);
    for name in names {
        let Some(at) = found.get(name) else { continue };
        let mut captured = false;
        let _ = visit_exprs_mut(body, &mut |expr| {
            if let Expr::Lambda(params, _, body) = expr {
                let mut roots = BTreeSet::new();
                block_roots(body, &mut roots);
                captured |= roots.contains(name) && params.iter().all(|(param, _)| param != name);
            }
            Ok(())
        });
        let first = body.iter_mut().find_map(|statement| {
            let mut inner = BTreeMap::new();
            assigned(std::slice::from_mut(statement), &mut inner);
            inner.contains_key(name).then_some(statement)
        });
        if let Some((statement, position)) = first {
            let own = captured || compound.contains(position);
            if let (false, Instruction::Assign(_, value)) = (own, &mut *statement) {
                if !matches!(value, Expr::Catch(..)) {
                    let value = std::mem::replace(value, Expr::Bool(false));
                    *statement = Instruction::Rebind(name.clone(), value);
                    continue;
                }
            }
        }
        let own = vec![Expr::Variable(name.clone()), Expr::Bool(parameter)];
        let own = Expr::Call(crate::desugar::REBIND.into(), own);
        body.insert(0, (Instruction::Rebind(name.clone(), own), *at));
    }
}
fn untail(body: &mut Block, tail: bool, implicit: &BTreeSet<SourcePosition>) {
    let last = body.len().saturating_sub(1);
    for (index, (instruction, position)) in body.iter_mut().enumerate() {
        let here = tail && index == last;
        match instruction {
            Instruction::Return(Some(expr)) if !here && implicit.contains(position) => {
                *instruction = Instruction::Call(expr.clone());
            }
            Instruction::If(_, yes, no) => {
                untail(yes, here, implicit);
                untail(no, here, implicit);
            }
            Instruction::Match(_, arms) => {
                for (_, arm) in arms {
                    untail(arm, here, implicit);
                }
            }
            Instruction::While(_, nested)
            | Instruction::For(_, _, _, nested)
            | Instruction::Each(_, _, _, _, _, nested) => untail(nested, false, implicit),
            _ => {}
        }
    }
}
impl Parser {
    /// 取走刚解析的参数默认值：全都没有时是空表，否则与参数一一对应。
    fn take_defaults(&mut self, count: usize) -> Vec<Option<Expr>> {
        let mut defaults = std::mem::take(&mut self.defaults);
        if defaults.iter().all(Option::is_none) {
            return Vec::new();
        }
        defaults.resize(count, None);
        defaults
    }
    fn at(&self) -> SourcePosition {
        self.lines[self.position.min(self.lines.len() - 1)]
    }
    /// 从第 `start` 个记号到当前位置之前的源码原文（跨行时只取第一行）。
    fn snippet(&self, start: usize) -> String {
        let (line, column) = self.lines[start];
        let Some(text) = self.text.get(line.wrapping_sub(1)) else {
            return String::new();
        };
        let chars: Vec<char> = text.chars().collect();
        let from = column.saturating_sub(1).min(chars.len());
        let to = match self.lines.get(self.position) {
            Some((end_line, end_column)) if *end_line == line => {
                end_column.saturating_sub(1).clamp(from, chars.len())
            }
            _ => chars.len(),
        };
        chars[from..to].iter().collect::<String>().trim().to_owned()
    }
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.position)
    }
    fn take(&mut self) -> Option<Token> {
        let token = self.peek().cloned();
        self.position += usize::from(token.is_some());
        token
    }
    fn symbol(&mut self, c: char) -> bool {
        if self.peek() == Some(&Token::Symbol(c)) {
            self.take();
            true
        } else {
            false
        }
    }
    fn keyword(&mut self, word: &str) -> bool {
        if self.peek() == Some(&Token::Word(word.into())) {
            self.take();
            true
        } else {
            false
        }
    }
    fn expect(&mut self, c: char) -> Result<(), String> {
        if self.symbol(c) {
            Ok(())
        } else {
            Err(format!("expected {c:?}, found {}", shown(self.peek())))
        }
    }
    fn word(&mut self) -> Result<String, String> {
        match self.take() {
            Some(Token::Word(word)) if matches!(word.as_str(), "and" | "or" | "not" | "assert") => {
                Err(format!(
                    "expected identifier, found the reserved word {word}"
                ))
            }
            Some(Token::Word(word)) => Ok(word),
            token => Err(format!(
                "expected identifier, found {}",
                shown(token.as_ref())
            )),
        }
    }
    fn newlines(&mut self) {
        while self.peek() == Some(&Token::Newline) {
            self.take();
        }
    }
    /// 语句之间：换行；以缩进块结尾的语句（上一个记号是 Dedent）后面不再有换行。
    fn separator(&mut self) -> Result<(), String> {
        match self.peek() {
            Some(Token::Newline) => {
                self.take();
                Ok(())
            }
            None | Some(Token::Dedent) => Ok(()),
            _ if self.ended_block() => Ok(()),
            token => {
                let next = self.tokens.get(self.position + 1);
                let follows = |symbol| next == Some(&Token::Symbol(symbol));
                let before = self.position.checked_sub(1).map(|at| &self.tokens[at]);
                let hint = match token {
                    Some(Token::Symbol(';')) => "; put each statement on its own line",
                    Some(Token::Symbol('?')) => "; write a if test else b to choose a value",
                    Some(Token::Symbol('=')) if follows('>') => return Err(ARROW.into()),
                    Some(Token::Symbol('=')) => return Err(ONE_ASSIGNMENT.into()),
                    Some(Token::Symbol(',')) if follows('*') => return Err(REST.into()),
                    Some(Token::Symbol(':')) if follows(':') => {
                        return Err("Zamak has no `::`; write a dot, such as math.sqrt(x)".into())
                    }
                    Some(Token::Symbol(':')) if follows('=') => match before {
                        Some(Token::Word(name)) => {
                            return Err(format!("Zamak has no `:=`; write let {name} = ..."))
                        }
                        _ => "",
                    },
                    Some(Token::Symbol('!')) if follows('(') => "; call it without the !",
                    // `int x = 5`、`const x = 5`。
                    Some(Token::Word(name)) if follows('=') => {
                        return Err(format!(
                            "expected newline between statements, found `{name}`; declare a variable with let {name} = ..."
                        ))
                    }
                    _ => "",
                };
                Err(format!(
                    "expected newline between statements, found {}{hint}",
                    shown(token)
                ))
            }
        }
    }
    /// 语句（`start`）或值以别的语言的词开头：`raise`、`with open(...)`、`lambda x: x`。这些词不是
    /// 保留字，后面跟着不能接在变量后面的东西才算。
    fn foreign(&self, start: bool) -> Result<(), String> {
        let (Some(Token::Word(word)), next) = (self.peek(), self.tokens.get(self.position + 1))
        else {
            return Ok(());
        };
        let used = match next {
            Some(Token::Word(next)) => !matches!(
                next.as_str(),
                "and" | "or" | "in" | "not" | "is" | "if" | "else" | "catch" | "for" | "as"
            ),
            Some(Token::Text(_) | Token::Format(_) | Token::Number(_) | Token::Float(_)) => true,
            Some(Token::Symbol(':')) => {
                word == "lambda"
                    || start
                        && matches!(word.as_str(), "try" | "except" | "finally" | "loop" | "do")
            }
            Some(Token::Newline) | None => {
                start && matches!(word.as_str(), "raise" | "yield" | "throw")
            }
            _ => false,
        };
        match crate::python::no_word(word) {
            Some(error) if used => Err(error),
            _ => Ok(()),
        }
    }
    /// 顶层这一行不是声明：说出该怎么写。
    fn stray(&self) -> String {
        let expected = "expected use, const, struct, enum, fn or extern fn declaration";
        let Some(Token::Word(word)) = self.peek() else {
            return expected.into();
        };
        if let Some(error) = crate::python::no_word(word) {
            return error;
        }
        let next = |offset: usize| self.tokens.get(self.position + offset);
        let main = word == "main" && next(1) == Some(&Token::Symbol('('));
        let guard = word == "if" && next(1) == Some(&Token::Word("__name__".into()));
        if main || guard {
            return format!("{expected}; zam runs fn main() on its own, so delete this line");
        }
        if matches!(next(1), Some(Token::Symbol('=' | ':'))) {
            return format!(
                "{expected}; write const {} = ... for a constant, or let {word} = ... inside fn main():",
                word.to_uppercase()
            );
        }
        format!("{expected}; put statements inside a function, such as fn main():")
    }
    /// 这一行只写了一个字符串时：它占几个记号，后面还有没有别的语句。
    fn lone_text(&self) -> Option<(usize, bool)> {
        let raw = usize::from(self.peek() == Some(&Token::Word("$raw".into())));
        let at = |offset: usize| self.tokens.get(self.position + raw + offset);
        let alone =
            matches!(at(0), Some(Token::Text(_))) && matches!(at(1), Some(Token::Newline) | None);
        alone.then(|| (raw + 2, !matches!(at(2), Some(Token::Dedent) | None)))
    }
    /// 单独一行的字符串，写在函数、结构体或文件的开头：Python 的说明文字，运行时什么也不做。
    /// `value` 时块里只有它一行就不是说明，是函数的返回值。
    fn docstring(&mut self, value: bool) {
        if let Some((tokens, more)) = self.lone_text() {
            if more || !value {
                self.position += tokens;
            }
        }
    }
    /// 刚读完一个缩进块：后面的记号属于下一条语句，不能再接着当运算符读。
    fn ended_block(&self) -> bool {
        self.position > 0 && self.tokens[self.position - 1] == Token::Dedent
    }
    /// 块头末尾的冒号。
    fn colon(&mut self, header: &str) -> Result<(), String> {
        if self.symbol(':') {
            return Ok(());
        }
        if self.peek() == Some(&Token::Symbol('{')) {
            return Err(format!(
                "expected ':' at the end of the {header} line; blocks are indented, not wrapped in braces"
            ));
        }
        Err(format!(
            "expected ':' at the end of the {header} line, found {}",
            shown(self.peek())
        ))
    }
    /// 冒号之后换行、缩进进去的一块。
    fn indent(&mut self, header: &str) -> Result<(), String> {
        if self.peek() == Some(&Token::Indent) {
            self.take();
            return Ok(());
        }
        let mut message = format!("expected an indented block after the {header} line");
        if self.flat {
            message.push_str("; the indentation may have been lost when the code was copied");
        }
        Err(message)
    }
    /// 冒号之后：同一行写一条语句（`pass` 表示空），或者换行缩进写一块。
    fn suite(&mut self, imports: &[String], result: Type, header: &str) -> Result<Block, String> {
        self.colon(header)?;
        let mut body = Vec::new();
        if self.peek() != Some(&Token::Newline) {
            let position = self.at();
            if let Some(instruction) = self.statement(imports, result, Some(true))? {
                body.extend(self.pending.drain(..).map(|hoisted| (hoisted, position)));
                body.push((instruction, position));
            }
            return Ok(body);
        }
        self.take();
        self.indent(header)?;
        if header == "fn" {
            self.docstring(result != Type::Unit);
        }
        while !matches!(self.peek(), Some(Token::Dedent) | None) {
            let position = self.at();
            // Python 里有人拿字符串当注释写在中间。
            if self.lone_text().is_some_and(|(_, more)| more) {
                return Err("a string on a line of its own does nothing here; write a comment with # instead".into());
            }
            if let Some(instruction) = self.statement(imports, result, None)? {
                body.extend(self.pending.drain(..).map(|hoisted| (hoisted, position)));
                body.push((instruction, position));
            }
            self.separator()?;
        }
        self.take();
        Ok(body)
    }
    /// 值位置的块头之后：同一行一个值，或换行缩进的一行值。
    fn value_suite(&mut self, header: &str) -> Result<Expr, String> {
        self.colon(header)?;
        if self.peek() != Some(&Token::Newline) {
            return self.expr();
        }
        self.take();
        self.indent(header)?;
        let value = self.expr();
        let single = value.is_ok()
            && self.peek() == Some(&Token::Newline)
            && self.tokens.get(self.position + 1) == Some(&Token::Dedent);
        if !single {
            return Err(if header == "match arm" {
                "expected a single value: a match expression arm holds a single value; compute it with let before the match, or write the match as a statement".into()
            } else {
                "expected a single value: an if expression branch holds a single value; compute it with let before the if".into()
            });
        }
        self.take();
        self.take();
        value
    }
    fn symbol_dedent(&mut self) -> bool {
        if self.peek() == Some(&Token::Dedent) {
            self.take();
            true
        } else {
            false
        }
    }
    /// 单行分支后面的换行：下一行是 elif / else 时跳过它，接着读同一条 if。
    fn continues_with(&mut self, words: &[&str]) {
        if self.peek() == Some(&Token::Newline)
            && matches!(self.tokens.get(self.position + 1), Some(Token::Word(w)) if words.contains(&w.as_str()))
        {
            self.take();
        }
    }
    /// 类型名：`i64`、`Point` 或跨模块的 `model.Point`。
    fn type_name(&mut self) -> Result<String, String> {
        let mut name = self.word()?;
        while self.symbol('.') {
            name.push('.');
            name.push_str(&self.word()?);
        }
        Ok(name)
    }
    /// 类型名是别的语言的（`int`、`List[str]`、`Vec<i64>`）时报错。
    fn known_type(&self, name: &str) -> Result<(), String> {
        let angle = self.peek() == Some(&Token::Symbol('<'));
        let declared = || {
            let keywords = ["struct", "enum", "interface", "type"];
            self.type_params.iter().any(|param| param == name)
                || self.tokens.windows(2).any(|pair| {
                    matches!(&pair[0], Token::Word(word) if keywords.contains(&word.as_str()))
                        && matches!(&pair[1], Token::Word(word) if word == name)
                })
        };
        if (angle || crate::python::foreign_type(name)) && !declared() {
            return Err(format!("unknown type {name}"));
        }
        Ok(())
    }
    /// 从 `start` 开始的类型里有不认识的名字：把整个类型换成 Zamak 的写法。里层的类型先报错，
    /// 一层层往外都换一遍，最后说的是最外面的那个。
    fn unknown_type(&mut self, mut start: usize, error: String) -> String {
        while matches!(self.tokens.get(start), Some(Token::Symbol('&')))
            || self.tokens.get(start) == Some(&Token::Word("mut".into()))
        {
            start += 1;
        }
        let mut end = start;
        let zamak = crate::python::zamak_type(&self.tokens, &mut end);
        // 里层已经给出改法，外层却换不出来：留着里层的。
        if zamak.is_none() && error.contains("; ") {
            return error;
        }
        let name = match self.tokens.get(start) {
            Some(Token::Word(name)) => name.clone(),
            _ => String::new(),
        };
        self.position = if zamak.is_some() { end } else { start + 1 };
        let source = self.snippet(start);
        self.position = start;
        crate::python::unknown_type(&source, &name, zamak.as_deref())
    }
    /// 首字母大写的类型名是结构体：记下名字，返回它的 id。
    fn record(&mut self, name: &str) -> Option<u64> {
        if self.type_params.iter().any(|param| param == name) {
            let id = type_param(name);
            self.type_names.insert(id, format!("$param:{name}"));
            return Some(id);
        }
        if !name
            .rsplit('.')
            .next()
            .is_some_and(|n| n.starts_with(char::is_uppercase))
        {
            return None;
        }
        let id = record_id(name);
        self.type_names.insert(id, name.to_owned());
        Some(id)
    }
    /// 列表元素与字典值：标量、字符串或结构体。
    /// 元素类型本身是列表或字典：`[[i64]]` 里的 `[i64]`、`{string: [string]}` 里的 `[string]`。
    fn inner_container(&mut self) -> Result<Option<Elem>, String> {
        // 函数类型的元素：`[fn(i64) -> i64]`、`{string: fn()}`。
        if self.peek() != Some(&Token::Word("fn".into()))
            && !matches!(self.peek(), Some(Token::Symbol('[' | '{' | '(')))
        {
            return Ok(None);
        }
        elem_from(self.ty()?).map(Some).ok_or_else(|| {
            "unsupported element type: fixed arrays cannot be stored in lists or maps".into()
        })
    }
    /// 类型名后面的 `[T, U]`：泛型结构体或枚举的类型实参，如 `Option[i64]`、`Pair[string, i64]`。
    fn applied(&mut self, name: &str) -> Result<Option<u64>, String> {
        if self.peek() != Some(&Token::Symbol('['))
            || !name
                .rsplit('.')
                .next()
                .is_some_and(|n| n.starts_with(char::is_uppercase))
        {
            return Ok(None);
        }
        self.take();
        let mut args = Vec::new();
        loop {
            let arg = self.ty()?;
            if arg.is_reference() || matches!(arg, Type::Unit | Type::ArrayInt(_)) {
                return Err("type arguments are owned types, such as Option[string]".into());
            }
            args.push(arg);
            if self.symbol(']') {
                break;
            }
            self.expect(',')?;
        }
        Ok(Some(self.apply(name, args)))
    }
    /// 登记 `Name[args]`（名字还没按模块限定），链接时换成泛型实例。
    fn apply(&mut self, name: &str, args: Vec<Type>) -> u64 {
        let names: Vec<String> = args.iter().map(|ty| format!("{ty:?}")).collect();
        let text = format!("{name}[{}]", names.join(", "));
        let id = record_id(&format!("apply {text}"));
        self.type_names.insert(id, text);
        APPLICATIONS
            .write()
            .expect("type applications")
            .insert(id, (name.to_owned(), args));
        id
    }
    /// 列表元素、字典值后面的 `| None`。
    fn optional_elem(&mut self, elem: Elem) -> Result<Elem, String> {
        Ok(match self.optional(elem.ty())? {
            Type::Record(id) => Elem::Record(id),
            _ => elem,
        })
    }
    /// `T | None` 就是 `Option[T]`，同 Python。
    fn optional(&mut self, ty: Type) -> Result<Type, String> {
        if self.symbol('?') {
            return Err("a type that can be None is written i64 | None, not i64?".into());
        }
        if !self.symbol('|') {
            return Ok(ty);
        }
        if !self.keyword("None") {
            return Err("a type can only be joined with None, as in i64 | None; for a value of several types, declare an enum".into());
        }
        if ty.is_reference() {
            return Err(
                "a borrow can't be None; write string | None instead of &string | None".into(),
            );
        }
        if matches!(ty, Type::Unit | Type::ArrayInt(_)) {
            return Err("type arguments are owned types, such as Option[string]".into());
        }
        // `Option[i64] | None` 还是 `Option[i64]`。
        if let Type::Record(id) = ty {
            if application(id).is_some_and(|(name, _)| name == "Option") {
                return Ok(ty);
            }
        }
        Ok(Type::Record(self.apply("Option", vec![ty])))
    }
    fn elem(&mut self, name: &str) -> Option<Elem> {
        Some(match name {
            "i64" => Elem::Int,
            "f64" => Elem::Float,
            "bool" => Elem::Bool,
            "string" => Elem::Str,
            "bytes" => nest(Type::List(Elem::Byte)),
            _ => Elem::Record(self.record(name)?),
        })
    }
    fn ty(&mut self) -> Result<Type, String> {
        let start = self.position;
        self.any_type()
            .map_err(|error| match error.starts_with("unknown type ") {
                true => self.unknown_type(start, error),
                false => error,
            })
    }
    fn any_type(&mut self) -> Result<Type, String> {
        if self.keyword("None") {
            return Err(
                "write None last, as in i64 | None; a function that returns nothing has no ->"
                    .into(),
            );
        }
        let ty = self.one_type()?;
        self.optional(ty)
    }
    /// 不带 `| None` 的类型。
    fn one_type(&mut self) -> Result<Type, String> {
        // 函数类型 `fn(i64, &string) -> bool`；没有 `->` 时没有返回值。
        if self.keyword("fn") {
            self.expect('(')?;
            let mut params = Vec::new();
            while !self.symbol(')') {
                let param = self.ty()?;
                if matches!(param, Type::ArrayInt(_)) {
                    return Err("arrays are only supported as local values".into());
                }
                params.push(param);
                if self.symbol(')') {
                    break;
                }
                self.expect(',')?;
            }
            let result = if self.symbol('-') {
                self.expect('>')?;
                // `-> !E`：没有成功值，只会失败。
                let result = if self.peek() == Some(&Token::Symbol('!')) {
                    Type::Unit
                } else {
                    self.ty()?
                };
                if result.is_reference() || matches!(result, Type::ArrayInt(_)) {
                    return Err("function types return owned values".into());
                }
                result
            } else {
                Type::Unit
            };
            let error = if self.symbol('!') {
                Some(self.ty()?)
            } else {
                None
            };
            return Ok(Type::Func(func_type_full(params, result, error)));
        }
        let ty = if self.symbol('&') {
            if self.keyword("mut") {
                Type::Mutable
            } else {
                Type::Shared
            }
        } else {
            Type::Owned
        };
        // 元组类型 `(i64, string)`。
        if self.symbol('(') {
            let mut fields = Vec::new();
            loop {
                let field = self.ty()?;
                if field.is_reference() || matches!(field, Type::ArrayInt(_)) {
                    return Err("tuples hold owned values, such as (string, i64)".into());
                }
                fields.push(field);
                if self.symbol(')') {
                    break;
                }
                self.expect(',')?;
            }
            // `(fn(i64) -> i64) | None`、`&(string | None)`：括号只是分组。
            match (fields.as_slice(), ty) {
                ([one], Type::Owned) => return Ok(*one),
                ([Type::Record(id)], _) => return Ok(Type::RecordRef(*id, ty == Type::Mutable)),
                ([_], _) => {
                    return Err(
                        "a tuple type lists at least two types, such as (i64, string)".into(),
                    )
                }
                _ => {}
            }
            let (id, name) = tuple(fields);
            self.type_names.insert(id, name);
            return Ok(match ty {
                Type::Owned => Type::Record(id),
                Type::Shared => Type::RecordRef(id, false),
                _ => Type::RecordRef(id, true),
            });
        }
        if self.peek() == Some(&Token::Symbol('{')) {
            self.take();
            let key = match self.peek() {
                Some(Token::Symbol('(')) => self.ty().map(key_elem)?,
                Some(Token::Symbol(_)) => None,
                _ => {
                    let name = self.word()?;
                    self.known_type(&name)?;
                    match name.as_str() {
                        "i64" => Some(Elem::Int),
                        "f64" => Some(Elem::Float),
                        "bool" => Some(Elem::Bool),
                        "string" => Some(Elem::Str),
                        _ => None,
                    }
                }
            }
            .ok_or(BAD_KEY)?;
            if self.peek() == Some(&Token::Symbol('|')) {
                return Err(BAD_KEY.into());
            }
            // `{i64}`、`{string}`：集合。
            if self.symbol('}') {
                return Ok(match ty {
                    Type::Owned => Type::Map(key, SET),
                    Type::Shared => Type::MapRef(key, SET, false),
                    _ => Type::MapRef(key, SET, true),
                });
            }
            self.expect(':')?;
            let value = match self.inner_container()? {
                Some(value) => value,
                None => {
                    let name = self.type_name()?;
                    self.known_type(&name)?;
                    let value = match self.applied(&name)? {
                        Some(id) => Elem::Record(id),
                        None => self.elem(&name).ok_or(BAD_MAP_VALUE)?,
                    };
                    self.optional_elem(value)?
                }
            };
            self.expect('}')?;
            return Ok(match ty {
                Type::Owned => Type::Map(key, value),
                Type::Shared => Type::MapRef(key, value, false),
                _ => Type::MapRef(key, value, true),
            });
        }
        if self.peek() == Some(&Token::Symbol('[')) {
            self.take();
            if let Some(elem) = self.inner_container()? {
                self.expect(']')?;
                return Ok(match ty {
                    Type::Owned => Type::List(elem),
                    Type::Shared => Type::ListRef(elem, false),
                    _ => Type::ListRef(elem, true),
                });
            }
            let element = self.type_name()?;
            self.known_type(&element)?;
            if !self.symbol(';') {
                let elem = match self.applied(&element)? {
                    Some(id) => Elem::Record(id),
                    None => self.elem(&element).ok_or(
                        "unsupported list element type; expected [i64], [f64], [bool], [string] or a struct such as [Point]",
                    )?,
                };
                let elem = self.optional_elem(elem)?;
                self.expect(']')?;
                return Ok(match ty {
                    Type::Owned => Type::List(elem),
                    Type::Shared => Type::ListRef(elem, false),
                    _ => Type::ListRef(elem, true),
                });
            }
            if element != "i64" {
                return Err("only [i64; N] arrays are supported".into());
            }
            if ty != Type::Owned {
                return Err("arrays are only supported as local values".into());
            }
            let length = match self.take() {
                Some(Token::Number(number)) => {
                    number.parse().map_err(|_| "invalid array length")?
                }
                _ => return Err("array length must be an integer".into()),
            };
            if length == 0 || length > 1024 {
                return Err("array length must be between 1 and 1024".into());
            }
            self.expect(']')?;
            return Ok(Type::ArrayInt(length));
        }
        let name = self.type_name()?;
        self.known_type(&name)?;
        if let Some(id) = self.applied(&name)? {
            return Ok(match ty {
                Type::Owned => Type::Record(id),
                _ => Type::RecordRef(id, ty == Type::Mutable),
            });
        }
        match name.as_str() {
            "string" => Ok(ty),
            "bytes" => Ok(match ty {
                Type::Owned => Type::List(Elem::Byte),
                _ => Type::ListRef(Elem::Byte, ty == Type::Mutable),
            }),
            "i64" if ty == Type::Owned => Ok(Type::Int),
            "f64" if ty == Type::Owned => Ok(Type::Float),
            "bool" if ty == Type::Owned => Ok(Type::Bool),
            _ => match (self.record(&name), ty) {
                (Some(id), Type::Owned) => Ok(Type::Record(id)),
                (Some(id), _) => Ok(Type::RecordRef(id, ty == Type::Mutable)),
                (None, _) => Err(format!("unknown type {name}")),
            },
        }
    }
    /// 点号后面是字段名：标识符，或元组的项号 `t.0`。
    fn member_follows(&self) -> bool {
        self.peek() == Some(&Token::Symbol('.'))
            && matches!(
                self.tokens.get(self.position + 1),
                Some(Token::Word(_) | Token::Number(_))
            )
    }
    fn member(&mut self) -> Result<String, String> {
        if let Some(Token::Number(number)) = self.peek().cloned() {
            self.take();
            return Ok(number);
        }
        self.word()
    }
    /// 元素后面的字段路径 `.a.b`；没有字段时为空串。`..` 不是字段访问。
    fn field_path(&mut self) -> Result<String, String> {
        let mut path = String::new();
        while self.member_follows() {
            self.take();
            if !path.is_empty() {
                path.push('.');
            }
            path.push_str(&self.member()?);
        }
        Ok(path)
    }
    fn expr(&mut self) -> Result<Expr, String> {
        let value = self.binary(0)?;
        // Python 的条件表达式 `a if c else b`，等于 `if c: a else: b`。
        if self.peek() == Some(&Token::Word("if".into())) && !self.ended_block() {
            self.take();
            let condition = condition(self.binary(0)?);
            if !self.keyword("else") {
                return Err(format!(
                    "expected `else` in a if c else b, found {}",
                    shown(self.peek())
                ));
            }
            let otherwise = self.expr()?;
            return Ok(Expr::If(
                Box::new(condition),
                Box::new(value),
                Box::new(otherwise),
            ));
        }
        Ok(value)
    }
    /// 当前位置是不是复合赋值 `op=`：返回运算符和要跳过的记号数。
    fn compound(&self) -> Option<(String, usize)> {
        let at = |offset: usize| match self.tokens.get(self.position + offset) {
            Some(Token::Symbol(c)) => Some(*c),
            _ => None,
        };
        match (at(0)?, at(1), at(2)) {
            ('/', Some('/'), Some('=')) => Some(("//".to_owned(), 3)),
            ('*', Some('*'), Some('=')) => Some(("**".to_owned(), 3)),
            (c @ ('+' | '-' | '*' | '/' | '%' | '&' | '|' | '^'), Some('='), _) => {
                Some((c.to_string(), 2))
            }
            (c @ ('<' | '>'), Some(d), Some('=')) if c == d => Some((format!("{c}{c}"), 3)),
            _ => None,
        }
    }
    /// 优先级与 Python 相同，从低到高：`or`、`and`、`not`、比较、`|`、`^`、`&`、移位、加减、乘除。
    /// `not` 比比较运算松：`not a == b` 是 `not (a == b)`，所以它不能出现在比较或算术运算的右边。
    fn binary(&mut self, minimum: u8) -> Result<Expr, String> {
        let mut left = if self.peek() == Some(&Token::Word("not".into())) {
            if minimum > 3 {
                return Err(
                    "expected an operand: `not` cannot follow a comparison or arithmetic operator; wrap it in parentheses, such as a == (not b)"
                        .into(),
                );
            }
            self.take();
            Expr::Unary('!', Box::new(condition(self.binary(3)?)))
        } else {
            self.atom()?
        };
        // `0 <= x < 10`：连在一起的比较先收着，收完再拼（见 `desugar::chained`）。
        let mut compared: Vec<(String, Expr)> = Vec::new();
        loop {
            if self.ended_block() {
                break;
            }
            // `x += 1`、`x <<= 2` 里的运算符是复合赋值，不是二元运算。
            if self.compound().is_some() {
                break;
            }
            let next = self.tokens.get(self.position + 1);
            let (op, priority, width) = match self.peek() {
                Some(Token::Word(word)) if word == "and" => ("&&".to_owned(), 2, 1),
                Some(Token::Word(word)) if word == "or" => ("||".to_owned(), 1, 1),
                Some(Token::Symbol(c @ ('&' | '|'))) if next == Some(&Token::Symbol(*c)) => {
                    let word = if *c == '&' { "and" } else { "or" };
                    return Err(format!("expected `{word}` instead of `{c}{c}`"));
                }
                Some(Token::Symbol('|')) => ("|".to_owned(), 4, 1),
                Some(Token::Symbol('^')) => ("^".to_owned(), 5, 1),
                Some(Token::Symbol('&')) => ("&".to_owned(), 6, 1),
                Some(Token::Symbol(c @ ('<' | '>'))) if next == Some(&Token::Symbol(*c)) => {
                    (format!("{c}{c}"), 7, 2)
                }
                Some(Token::Symbol(c @ ('=' | '!' | '<' | '>'))) => {
                    let equal = self.tokens.get(self.position + 1) == Some(&Token::Symbol('='));
                    if matches!(c, '=' | '!') && !equal {
                        break;
                    }
                    (
                        format!("{c}{}", if equal { "=" } else { "" }),
                        3,
                        if equal { 2 } else { 1 },
                    )
                }
                Some(Token::Word(word)) if word == "in" => ("in".to_owned(), 3, 1),
                Some(Token::Word(word)) if word == "is" => ("is".to_owned(), 3, 1),
                Some(Token::Word(word))
                    if word == "not" && next == Some(&Token::Word("in".into())) =>
                {
                    ("not in".to_owned(), 3, 2)
                }
                Some(Token::Symbol(c @ ('+' | '-'))) => (c.to_string(), 8, 1),
                Some(Token::Symbol('*')) if next == Some(&Token::Symbol('*')) => {
                    ("**".to_owned(), 10, 2)
                }
                Some(Token::Symbol('/')) if next == Some(&Token::Symbol('/')) => {
                    ("//".to_owned(), 9, 2)
                }
                Some(Token::Symbol(c @ ('*' | '/' | '%'))) => (c.to_string(), 9, 1),
                _ => break,
            };
            if priority < minimum {
                break;
            }
            self.position += width;
            if op == "is" {
                let method = match self.keyword("not") {
                    true => crate::desugar::IS_SOME,
                    false => crate::desugar::IS_NONE,
                };
                if !self.keyword("None") {
                    return Err("expected None after `is`; use == to compare values".into());
                }
                left = self.method_of(left, method);
                continue;
            }
            if op == "**" {
                // 右结合：`2 ** 3 ** 2` 是 `2 ** (3 ** 2)`；整数与浮点按第一个操作数选内建版本。
                let right = self.binary(priority)?;
                left = Expr::Call("$pow".into(), vec![left, right]);
                continue;
            }
            let within = op.ends_with("in")
                && self.lazy_follows()
                && self.peek() == Some(&Token::Word("range".into()));
            let right = match within {
                // `i in range(n)`：只算范围，不收成列表。
                true => {
                    self.position += 2;
                    let (from, to, step) = self.range_args()?;
                    let step = step.unwrap_or(Expr::Int(1));
                    Expr::Call(crate::desugar::WITHIN.into(), vec![from, to, step])
                }
                false => self.binary(priority + 1)?,
            };
            if priority == 3 {
                if matches!(compared.last(), Some((_, Expr::Call(name, _))) if name == crate::desugar::WITHIN)
                {
                    return Err(lazy_value("range"));
                }
                compared.push((op, right));
                continue;
            }
            // 后面的 `and`、`or` 用的是前面整个比较的结果。
            left = self.compare(left, std::mem::take(&mut compared));
            left = Expr::Binary(op, Box::new(left), Box::new(right));
        }
        Ok(self.compare(left, compared))
    }
    fn compare(&mut self, first: Expr, rest: Vec<(String, Expr)>) -> Expr {
        let own_len = self.own.contains("len");
        let simple = |value: &Expr| match value {
            // `0 <= i < len(xs)`：取长度没有副作用。
            Expr::Call(name, args) => name == "len" && !own_len && args.iter().all(pure),
            value => pure(value),
        };
        let mut temps = self.temps;
        let chain = crate::desugar::chained(first, rest, &simple, &mut || {
            temps += 1;
            format!("$c{}", temps - 1)
        });
        self.temps = temps;
        chain
    }
    /// 在解析好的值上调一个内部方法；`p`、`p.items` 上的方法调用解析成带点的调用名。
    fn method_of(&self, value: Expr, method: &str) -> Expr {
        match value {
            Expr::Variable(name) => Expr::Call(format!("{name}.{method}"), Vec::new()),
            Expr::Field(root, field) => Expr::Call(format!("{root}.{field}.{method}"), Vec::new()),
            value => crate::desugar::call_on(&value, method, Vec::new()),
        }
    }
    /// 单目运算的操作数后面紧跟 `**` 时，先算乘方（右边照常右结合）。
    fn power_tail(&mut self, base: Expr) -> Result<Expr, String> {
        if self.peek() == Some(&Token::Symbol('*'))
            && self.tokens.get(self.position + 1) == Some(&Token::Symbol('*'))
        {
            self.position += 2;
            let exponent = self.binary(10)?;
            return Ok(Expr::Call("$pow".into(), vec![base, exponent]));
        }
        Ok(base)
    }
    fn atom(&mut self) -> Result<Expr, String> {
        self.foreign(false)?;
        // `fn(x: i64) -> i64: x * 2`、`fn(a, b): a < b`：匿名函数，冒号后是一个表达式。
        if self.keyword("fn") {
            self.expect('(')?;
            let mut params = Vec::new();
            while !self.symbol(')') {
                let name = self.word()?;
                let ty = if self.symbol(':') {
                    let ty = self.ty()?;
                    if matches!(ty, Type::ArrayInt(_)) {
                        return Err("arrays are only supported as local values".into());
                    }
                    Some(match ty {
                        Type::Func(id) => Type::FuncRef(id),
                        ty => ty,
                    })
                } else {
                    None
                };
                if params.iter().any(|(other, _)| *other == name) {
                    return Err(format!("duplicate parameter {name}"));
                }
                params.push((name, ty));
                if self.symbol(')') {
                    break;
                }
                self.expect(',')?;
            }
            let result = if self.symbol('-') {
                self.expect('>')?;
                let result = self.ty()?;
                if result.is_reference() || matches!(result, Type::ArrayInt(_)) {
                    return Err("function types return owned values".into());
                }
                Some(result)
            } else {
                None
            };
            if self.peek() == Some(&Token::Symbol('=')) {
                return Err(ARROW.into());
            }
            if !self.symbol(':') {
                return Err(
                    "expected ':' and an expression after the parameters of fn(...)".into(),
                );
            }
            if matches!(self.peek(), Some(Token::Newline | Token::Indent)) {
                return Err("an anonymous fn holds one expression on the same line; declare a named fn for longer code".into());
            }
            let position = self.at();
            // `fn(s): fail "..."`：函数体是一条 fail（函数类型要带错误类型）。
            if self.keyword("fail") {
                let error = self.expr()?;
                return Ok(Expr::Lambda(
                    params,
                    result,
                    vec![(Instruction::Fail(error), position)],
                ));
            }
            let body = self.expr()?;
            let statement = match body {
                Expr::Call(name, args)
                    if matches!(name.as_str(), "println" | "io.println" | "fmt.println") =>
                {
                    print_instruction(&name, args)?
                }
                body => Instruction::Call(body),
            };
            return Ok(Expr::Lambda(params, result, vec![(statement, position)]));
        }
        if self.symbol('(') {
            let expr = self.expr()?;
            // `(a, b)` 是元组；`(a)` 只是括号。
            if self.symbol(',') {
                let mut items = vec![expr];
                while !self.symbol(')') {
                    items.push(self.expr()?);
                    if self.symbol(')') {
                        break;
                    }
                    self.expect(',')?;
                }
                return self.indexed(Expr::Tuple(items));
            }
            if self.for_follows() {
                return Err("a generator (f(x) for x in xs) can only be an argument, such as sum(f(x) for x in xs); to store the values, write [f(x) for x in xs]".into());
            }
            self.expect(')')?;
            // `(a + b).upper()`：括号里的值也能接方法调用、`?` 和 `catch`。
            return self.after_call(expr);
        }
        // 与 Python 相同，`**` 比单目 `-`、`~` 结合得紧：`-2 ** 2` 是 `-(2 ** 2)`。
        if self.symbol('-') {
            let power_follows = |p: &Self| {
                p.tokens.get(p.position + 1) == Some(&Token::Symbol('*'))
                    && p.tokens.get(p.position + 2) == Some(&Token::Symbol('*'))
            };
            if let Some(Token::Number(number)) = self.peek().cloned() {
                if !power_follows(self) {
                    self.take();
                    return Ok(Expr::Int(
                        format!("-{number}")
                            .parse()
                            .map_err(|_| "i64 literal overflow")?,
                    ));
                }
            }
            if let Some(Token::Float(text)) = self.peek().cloned() {
                if !power_follows(self) {
                    self.take();
                    return Ok(Expr::Float(-text.parse::<f64>().expect("lexed float")));
                }
            }
            let twice = self.position > 1 && self.tokens[self.position - 2] == Token::Symbol('-');
            if twice
                && matches!(
                    self.peek(),
                    None | Some(Token::Newline | Token::Symbol(')'))
                )
            {
                return Err("Zamak has no `--`; write x -= 1 on its own line".into());
            }
            let operand = self.atom()?;
            let operand = self.power_tail(operand)?;
            return Ok(Expr::Unary('-', Box::new(operand)));
        }
        if self.symbol('~') {
            let operand = self.atom()?;
            let operand = self.power_tail(operand)?;
            return Ok(Expr::Unary('~', Box::new(operand)));
        }
        if self.peek() == Some(&Token::Symbol('*')) {
            return Err("* unpacks a list only in print(...), [...] and {...}".into());
        }
        let before = |back: usize| self.position.checked_sub(back).map(|at| &self.tokens[at]);
        if self.peek() == Some(&Token::Symbol('|')) {
            return Err(ARROW.into());
        }
        if self.peek() == Some(&Token::Symbol('>')) && before(1) == Some(&Token::Symbol('<')) {
            return Err("Zamak has no `<>`; write != to compare two values".into());
        }
        if self.peek() == Some(&Token::Symbol('+')) {
            return Err(match before(1) {
                Some(Token::Symbol('+')) => {
                    "Zamak has no `++`; write x += 1 on its own line".into()
                }
                _ => "a + in front of a value does nothing; leave it out".into(),
            });
        }
        // `a === b`。
        if self.peek() == Some(&Token::Symbol('='))
            && before(1) == Some(&Token::Symbol('='))
            && matches!(before(2), Some(Token::Symbol('=' | '!')))
        {
            return Err("Zamak has no `===`; write == or != to compare two values".into());
        }
        if self.peek() == Some(&Token::Symbol('!')) {
            return Err(
                "expected `not` instead of `!`; `!` only marks error types such as i64!string"
                    .into(),
            );
        }
        if let Some(Token::Number(number)) = self.peek().cloned() {
            self.take();
            return Ok(Expr::Int(
                number.parse().map_err(|_| "i64 literal overflow")?,
            ));
        }
        if let Some(Token::Float(text)) = self.peek().cloned() {
            self.take();
            return Ok(Expr::Float(text.parse().expect("lexed float")));
        }
        if self.keyword("if") {
            return self.if_value();
        }
        if self.keyword("match") {
            return self.match_value();
        }
        // Python 的 `True`、`False` 也可以。
        if self.keyword("true") || self.keyword("True") {
            return Ok(Expr::Bool(true));
        }
        if self.keyword("false") || self.keyword("False") {
            return Ok(Expr::Bool(false));
        }
        // `None` 就是 `Option.None`。
        if self.keyword("None") {
            return Ok(Expr::Field("Option".into(), "None".into()));
        }
        // `r"..."`：原始字符串，文字原样，不做插值。
        if self.peek() == Some(&Token::Word("$raw".into())) {
            if let Some(Token::Text(text)) = self.tokens.get(self.position + 1).cloned() {
                self.take();
                self.take();
                let value = Expr::Text(text);
                if self.member_follows() {
                    self.take();
                    let method = self.member()?;
                    if !self.symbol('(') {
                        return Err(format!("expected ( after .{method}"));
                    }
                    let args = self.arguments()?;
                    return self.after_call(Expr::Chain(Box::new(value), method, args));
                }
                return self.indexed(value);
            }
        }
        // `b"..."`：每个字节写成两位十六进制交给 `std/core:bytes_literal`，不做插值。
        if self.peek() == Some(&Token::Word("$bytes".into())) {
            if let Some(Token::Text(text)) = self.tokens.get(self.position + 1).cloned() {
                self.take();
                self.take();
                let hex: String = text.chars().map(|c| format!("{:02x}", c as u32)).collect();
                return self.after_call(Expr::Call("$bytes".into(), vec![Expr::Text(hex)]));
            }
        }
        if let Some(token @ (Token::Text(_) | Token::Format(_))) = self.peek().cloned() {
            let position = self.at();
            self.take();
            let value = match token {
                Token::Format(text) => self.literal(&text)?,
                Token::Text(text) => {
                    self.missing_prefix(&text, position);
                    Expr::Text(text)
                }
                _ => unreachable!("matched above"),
            };
            let raw = |token: Option<&Token>| {
                matches!(token, Some(Token::Text(_) | Token::Format(_)))
                    || matches!(token, Some(Token::Word(word)) if word == "$raw")
            };
            if raw(self.peek()) {
                return Err("two strings stand side by side; put + between them to join them, or a comma to keep them apart".into());
            }
            // `"a,b".split(",")`、`", ".join(words)`：字面量上调用字符串方法。
            if self.member_follows() {
                self.take();
                let method = self.member()?;
                if !self.symbol('(') {
                    let hint =
                        crate::python::method("string", "text", &method).unwrap_or_else(|| {
                            "a string has methods such as \"a,b\".split(\",\")".into()
                        });
                    return Err(format!("expected ( after .{method}; {hint}"));
                }
                let args = self.arguments()?;
                return self.after_call(Expr::Chain(Box::new(value), method, args));
            }
            return self.indexed(value);
        }
        if self.symbol('{') {
            if self.unpacks() {
                let value = self.unpacked_braces()?;
                return self.after_call(value);
            }
            // 字典字面量：`{k: v, k2: v2}`，条目之间用逗号，可以分行写。
            let mut entries = Vec::new();
            self.newlines();
            while !self.symbol('}') {
                let at = self.at();
                let key = self.expr()?;
                // 第一项后面不是冒号：集合字面量 `{1, 2, 3}`。
                if entries.is_empty() && self.peek() != Some(&Token::Symbol(':')) {
                    self.newlines();
                    if self.for_follows() {
                        let set = self.comprehension(Collect::Set, vec![key], at)?;
                        self.newlines();
                        self.expect('}')?;
                        return self.after_call(set);
                    }
                    let mut items = vec![key];
                    while !self.symbol('}') {
                        self.expect(',')?;
                        self.newlines();
                        if self.symbol('}') {
                            break;
                        }
                        items.push(self.expr()?);
                        self.newlines();
                    }
                    return self.after_call(Expr::SetLit(items));
                }
                self.expect(':')?;
                let value = self.expr()?;
                self.newlines();
                if entries.is_empty() && self.for_follows() {
                    let map = self.comprehension(Collect::Map, vec![key, value], at)?;
                    self.newlines();
                    self.expect('}')?;
                    return self.after_call(map);
                }
                entries.push((key, value));
                if self.symbol('}') {
                    break;
                }
                self.expect(',')?;
                self.newlines();
            }
            return self.after_call(Expr::MapLit(entries));
        }
        if self.symbol('[') {
            if self.unpacks() {
                let value = self.unpacked_list()?;
                return self.after_call(value);
            }
            let mut values = Vec::new();
            // 与 Python 相同，最后一项后面可以多写一个逗号：`[a, b,]`。
            while !self.symbol(']') {
                let at = self.at();
                values.push(self.expr()?);
                if values.len() == 1 && self.for_follows() {
                    let list = self.comprehension(Collect::List, values, at)?;
                    self.expect(']')?;
                    return self.after_call(list);
                }
                if self.symbol(']') {
                    break;
                }
                self.expect(',')?;
            }
            return self.indexed(Expr::Array(values));
        }
        if self.symbol('&') {
            let mutable = self.keyword("mut");
            let start = self.position;
            let mut name = self.word()?;
            while self.symbol('.') {
                name.push('.');
                name.push_str(&self.word()?);
            }
            // `&env.arg(0)?`、`&make()`：借调用结果就是把临时值传过去，与不写 & 相同。
            if self.peek() == Some(&Token::Symbol('(')) {
                if mutable {
                    return Err(
                        "cannot mutably borrow a call result; store it with let mut first".into(),
                    );
                }
                self.position = start;
                return self.atom();
            }
            if self.symbol('[') {
                let index = self.expr()?;
                let mut index = Box::new(self.index_end(index)?);
                let mut field = self.field_path()?;
                while self.symbol('[') {
                    let next = self.expr()?;
                    let next = self.index_end(next)?;
                    (name, index) = deeper(&name, *index, &field, next);
                    field = self.field_path()?;
                }
                if self.peek() == Some(&Token::Symbol('(')) {
                    return Err(
                        "expected a field after &xs[..]; references cannot point at call results"
                            .into(),
                    );
                }
                return Ok(Expr::BorrowIndex(name, index, field, mutable));
            }
            return Ok(Expr::Borrow(name, mutable));
        }
        let mut name = self.word()?;
        // 只有点号后面跟标识符才是字段路径；`a..b` 里的 `..` 留给 for 区间。
        while self.member_follows() {
            self.take();
            name.push('.');
            name.push_str(&self.member()?);
        }
        if !self.symbol('(') {
            if !name
                .rsplit('.')
                .next()
                .is_some_and(|n| n.starts_with(char::is_uppercase))
            {
                if let Some(types) = self.try_call_type_args() {
                    self.expect('(')?;
                    let args = self.arguments()?;
                    return self
                        .after_call(Expr::WithTypes(types, Box::new(Expr::Call(name, args))));
                }
            }
            if self.symbol('[') {
                return self.element(name);
            }
            if let Some((local, field)) = name.split_once('.') {
                return Ok(Expr::Field(local.into(), field.into()));
            }
            return Ok(Expr::Variable(name));
        }
        // 首字母大写的名字后面跟括号：`Point(x: 1, y: 2)` 是结构体字面量，
        // `Shape.Circle(1.0)` 是枚举变体（按位置传值）。
        if name
            .rsplit('.')
            .next()
            .is_some_and(|n| n.starts_with(char::is_uppercase))
        {
            // `Point(x: 1, y: 2)`；像 Python 那样写的 `Point(1, 2)`、`Point(x=1, y=2)` 在下面。
            let named = matches!(self.peek(), Some(Token::Word(_)))
                && self.tokens.get(self.position + 1) == Some(&Token::Symbol(':'));
            if named {
                let mut fields = Vec::new();
                loop {
                    let field = self.word()?;
                    if !self.symbol('=') {
                        self.expect(':')?;
                    }
                    fields.push((field, self.expr()?));
                    if self.symbol(')') {
                        break;
                    }
                    self.expect(',')?;
                    if self.symbol(')') {
                        break;
                    }
                }
                // 字面量后面也能接方法：`Point(x: 1, y: 2).norm()`。
                return self.after_call(Expr::Record(name, fields));
            }
            let args = self.arguments()?;
            let keywords = args.iter().any(|arg| keyword_arg(arg).is_some());
            return match name.rsplit_once('.') {
                Some((enumeration, variant)) if !keywords => {
                    self.after_call(Expr::Variant(enumeration.into(), variant.into(), args))
                }
                // `Point(1, 2)`、`Point(1, y=2)`：没写名字的值先记成第几个，名字解析时按声明的
                // 顺序换成字段名（见 `positional_fields`）。
                _ => {
                    let fields = positional_fields(&name, args)?;
                    self.after_call(Expr::Record(name, fields))
                }
            };
        }
        if matches!(name.as_str(), "list" | "set" | "dict" | "any" | "all")
            && !self.own.contains(&name)
        {
            let value = self.gathered(&name)?;
            return self.after_call(value);
        }
        if name == "dict.fromkeys" && !self.own.contains("dict") {
            let value = self.keyed()?;
            return self.after_call(value);
        }
        if self.lazy_name(&name) {
            return Err(lazy_value(&name));
        }
        let mut args = self.arguments()?;
        // `bool(x)`：和写在条件里一样判断真假。
        if name == "bool"
            && args.len() == 1
            && keyword_arg(&args[0]).is_none()
            && !self.own.contains("bool")
        {
            return self.after_call(condition(args.remove(0)));
        }
        self.after_call(Expr::Call(name, args))
    }
    fn hidden(&mut self, kind: &str) -> String {
        let name = format!("${kind}{}", self.temps);
        self.temps += 1;
        name
    }
    fn for_follows(&self) -> bool {
        self.peek() == Some(&Token::Word("for".into()))
    }
    /// 一个值，或逗号隔开的几个值 `a, b`（同 Python，等于元组 `(a, b)`）。
    fn values(&mut self) -> Result<Expr, String> {
        let first = self.expr()?;
        if self.peek() != Some(&Token::Symbol(',')) {
            return Ok(first);
        }
        let mut items = vec![first];
        while self.symbol(',') {
            items.push(self.expr()?);
        }
        Ok(Expr::Tuple(items))
    }
    /// 一次给一个值的内置函数，只能放在 `for` 后面或当实参。
    fn lazy_name(&self, name: &str) -> bool {
        matches!(
            name,
            "enumerate" | "zip" | "reversed" | "range" | "map" | "filter"
        ) && !self.own.contains(name)
    }
    fn lazy_follows(&self) -> bool {
        self.tokens.get(self.position + 1) == Some(&Token::Symbol('('))
            && matches!(self.peek(), Some(Token::Word(name)) if self.lazy_name(name))
    }
    /// `for` 与 `:`（推导式里是下一个子句）之间的部分：`x in xs`、`i, x in enumerate(xs)`。
    fn loop_head(&mut self, inline: bool) -> Result<(Target, Source), String> {
        let mut items = vec![self.target()?];
        while self.symbol(',') {
            if self.peek() == Some(&Token::Word("in".into())) {
                break;
            }
            items.push(self.target()?);
        }
        let target = match items.len() {
            1 => items.remove(0),
            _ => Target::Tuple(items),
        };
        if !self.keyword("in") {
            return Err("expected `in` after the for loop variable".into());
        }
        let pair = matches!(&target, Target::Tuple(items) if items.len() == 2);
        let source = self.source(pair, inline)?;
        Self::loop_fits(&target, &source)?;
        Ok((target, source))
    }
    /// 循环变量的个数对不对：能在解析时看出来的在这里报，位置正好是 for 这一行。
    fn loop_fits(target: &Target, source: &Source) -> Result<(), String> {
        match (target, source) {
            (Target::Tuple(_), Source::Range(..)) => {
                Err("a range has one loop variable: for i in range(n)".into())
            }
            (Target::Tuple(items), Source::Zip(sources)) => {
                if items.len() != sources.len() {
                    return Err(format!(
                        "zip gives {} values at a time, but the loop has {} variables",
                        sources.len(),
                        items.len()
                    ));
                }
                items
                    .iter()
                    .zip(sources)
                    .try_for_each(|(item, source)| Self::loop_fits(item, source))
            }
            (Target::Tuple(items), Source::Enumerate(inner, _)) => match items.as_slice() {
                [_, item] => Self::loop_fits(item, inner),
                _ => Err(format!(
                    "enumerate gives an index and a value, but the loop has {} variables; write for i, x in enumerate(xs)",
                    items.len()
                )),
            },
            (target, Source::Reversed(inner, _)) => Self::loop_fits(target, inner),
            _ => Ok(()),
        }
    }
    fn target(&mut self) -> Result<Target, String> {
        if self.symbol('(') {
            let mut items = vec![self.target()?];
            while !self.symbol(')') {
                self.expect(',')?;
                if self.symbol(')') {
                    break;
                }
                items.push(self.target()?);
            }
            return Ok(match items.len() {
                1 => items.remove(0),
                _ => Target::Tuple(items),
            });
        }
        let name = self.word()?;
        // `_` 是不用的值，可以出现好几次：各给一个隐藏的名字。
        Ok(Target::Name(match name.as_str() {
            "_" => self.hidden("_"),
            _ => name,
        }))
    }
    /// 路径 `xs`、`self.items` 后面就是来源的结尾：返回路径和它占的记号数。
    fn plain_path(&self, inline: bool) -> Option<(String, usize)> {
        let mut at = self.position;
        let Some(Token::Word(first)) = self.tokens.get(at) else {
            return None;
        };
        let mut path = first.clone();
        at += 1;
        while self.tokens.get(at) == Some(&Token::Symbol('.')) {
            let (Some(Token::Word(field)) | Some(Token::Number(field))) = self.tokens.get(at + 1)
            else {
                return None;
            };
            path.push('.');
            path.push_str(field);
            at += 2;
        }
        let ends = match self.tokens.get(at) {
            None | Some(Token::Newline | Token::Symbol(':' | ',' | ')' | ']' | '}')) => true,
            Some(Token::Word(word)) => inline && (word == "for" || word == "if"),
            _ => false,
        };
        ends.then_some((path, at - self.position))
    }
    /// `in` 后面的来源。`pair` 是有两个循环变量，`inline` 是在推导式里（后面的 `if` 是筛选条件）。
    fn source(&mut self, pair: bool, inline: bool) -> Result<Source, String> {
        if self.lazy_follows() {
            let name = self.word()?;
            self.take();
            if name == "range" {
                let (from, to, step) = self.range_args()?;
                return Ok(Source::Range(from, to, step));
            }
            if name == "map" || name == "filter" {
                return self.mapped(&name);
            }
            if name == "zip" {
                let mut sources = Vec::new();
                while !self.symbol(')') {
                    if self.symbol('*') {
                        let from = self.position;
                        self.source(false, false)?;
                        let rows = self.snippet(from);
                        return Err(format!(
                            "zip(*{rows}) needs a fixed number of rows; to turn rows into columns, write [[row[i] for row in {rows}] for i in range(len({rows}[0]))]"
                        ));
                    }
                    sources.push(self.source(false, false)?);
                    if self.symbol(')') {
                        break;
                    }
                    self.expect(',')?;
                }
                if sources.len() < 2 {
                    return Err("zip takes two or more lists, such as zip(names, ages)".into());
                }
                return Ok(Source::Zip(sources));
            }
            let inner = self.source(false, false)?;
            if name == "reversed" {
                self.expect(')')?;
                return Ok(Source::Reversed(Box::new(inner), None));
            }
            let mut start = Expr::Int(0);
            if self.symbol(',') {
                if self.peek() == Some(&Token::Word("start".into()))
                    && self.tokens.get(self.position + 1) == Some(&Token::Symbol('='))
                {
                    self.position += 2;
                }
                start = self.expr()?;
            }
            self.expect(')')?;
            return Ok(Source::Enumerate(Box::new(inner), start));
        }
        let borrowed = self.symbol('&');
        let mutable = borrowed && self.keyword("mut");
        if let Some((path, width)) = self.plain_path(inline) {
            self.position += width;
            return Ok(Source::Path(path, mutable));
        }
        if mutable {
            return Err("for x in &mut ... needs a list or map variable".into());
        }
        let start = if inline {
            self.binary(0)?
        } else {
            self.expr()?
        };
        if self.symbol('.') {
            self.expect('.')?;
            return Ok(Source::Range(start, self.binary(0)?, None));
        }
        let start = match start {
            // `for x in (1, 2, 3):`：同列表。
            Expr::Tuple(items) => Expr::Array(items),
            Expr::Call(call, args) if pair && args.is_empty() && call.ends_with(".items") => {
                let path = call.trim_end_matches(".items").to_owned();
                return Ok(Source::Items(Box::new(Source::Path(path, false))));
            }
            Expr::ElementMethod(path, index, field, method, args)
                if pair && args.is_empty() && method == "items" =>
            {
                let dict = Expr::BorrowIndex(path, index, field, false);
                return Ok(Source::Items(Box::new(Source::Value(dict))));
            }
            Expr::Chain(dict, method, args) if pair && args.is_empty() && method == "items" => {
                return Ok(Source::Items(Box::new(Source::Value(*dict))));
            }
            other => other,
        };
        Ok(Source::Value(match start {
            // `for x in graph[node]:`：借用那个元素，不复制。
            Expr::Index(path, index) => Expr::BorrowIndex(path, index, String::new(), false),
            Expr::IndexField(path, index, field) => Expr::BorrowIndex(path, index, field, false),
            value => value,
        }))
    }
    /// `map(f, xs)`、`map(f, xs, ys)`、`filter(f, xs)`，左括号已经读掉。
    fn mapped(&mut self, name: &str) -> Result<Source, String> {
        let function = if self.peek() == Some(&Token::Symbol(')')) {
            return Err(format!(
                "{name} takes a function and a list, such as {name}(f, xs)"
            ));
        } else {
            self.expr()?
        };
        let mut sources = Vec::new();
        while !self.symbol(')') {
            self.expect(',')?;
            if self.symbol(')') {
                break;
            }
            sources.push(self.source(false, false)?);
        }
        let fits = match name {
            "map" => !sources.is_empty(),
            _ => sources.len() == 1,
        };
        if !fits {
            return Err(format!(
                "{name} takes a function and a list, such as {name}(f, xs)"
            ));
        }
        let items: Vec<String> = sources.iter().map(|_| self.hidden("x")).collect();
        let nothing =
            matches!(&function, Expr::Field(owner, none) if owner == "Option" && none == "None");
        // `filter(None, xs)`：留下算作真的。
        let value = match nothing && name == "filter" {
            true => Expr::Variable(items[0].clone()),
            false => applied(name, function, &items)?,
        };
        if name == "filter" {
            let source = Box::new(sources.remove(0));
            let item = items.into_iter().next().expect("one list");
            return Ok(Source::Filter(item, source, condition(value)));
        }
        let mut targets: Vec<Target> = items.into_iter().map(Target::Name).collect();
        let (target, source) = match sources.len() {
            1 => (targets.remove(0), sources.remove(0)),
            _ => (Target::Tuple(targets), Source::Zip(sources)),
        };
        Ok(Source::Map(target, Box::new(source), value))
    }
    /// `range` 括号里的：从哪里开始、到哪里为止、每步多少。
    fn range_args(&mut self) -> Result<(Expr, Expr, Option<Expr>), String> {
        let mut args = self.arguments()?;
        if args.is_empty() || args.len() > 3 || args.iter().any(|a| keyword_arg(a).is_some()) {
            return Err(RANGE_USAGE.into());
        }
        let step = (args.len() == 3).then(|| args.remove(2));
        let to = args.pop().expect("checked count");
        let from = args.pop().unwrap_or(Expr::Int(0));
        Ok((from, to, step))
    }
    /// `xs[f()] += 1`：下标写两遍以前，要算的部分先存进隐藏变量。`grid[n][f()]` 的 `n` 会被 `f`
    /// 改到时也先存。
    fn settle(&mut self, index: &mut Expr) {
        let items = match index {
            Expr::Tuple(items) => items.as_mut_slice(),
            index => std::slice::from_mut(index),
        };
        for i in 0..items.len() {
            let (item, later) = items[i..].split_first_mut().expect("an index");
            let value = match pure(item) {
                true if crate::order::untouched(item, later) => continue,
                _ => crate::order::kept(item.clone()),
            };
            let name = self.hidden("at");
            *item = Expr::Variable(name.clone());
            self.pending
                .push(Instruction::Let(name, false, None, value));
        }
    }
    /// 见 `collections::hoisted`。
    fn hoisted(
        &mut self,
        value: Expr,
        kind: &str,
        before: &mut Vec<Instruction>,
        any: bool,
    ) -> Expr {
        crate::collections::hoisted(value, &mut || self.hidden(kind), before, any)
    }
    /// 拼出循环。循环前要先算好的隐藏变量放进 `before`。
    fn walk(
        &mut self,
        target: Target,
        source: Source,
        mut body: Block,
        at: SourcePosition,
        before: &mut Vec<Instruction>,
    ) -> Result<Instruction, String> {
        // 循环体开头要先声明的变量。
        let mut first = Vec::new();
        let head = |first: Vec<Instruction>, body: &mut Block| -> Block {
            first
                .into_iter()
                .map(|instruction| (instruction, at))
                .chain(std::mem::take(body))
                .collect()
        };
        Ok(match (target, source) {
            // `list(dict.fromkeys(xs))`：只看键，值是什么都一样。
            (target, Source::Value(Expr::Call(name, mut set))) if name == FROM_KEYS => {
                let set = Source::Value(set.remove(0));
                return self.walk(target, set, body, at, before);
            }
            // `for v in d.values()`：直接在字典上走，不先把值复制成列表。
            (target, Source::Value(value)) if crate::collections::values_of(&value).is_some() => {
                let path = match crate::collections::values_of(&value).expect("guarded") {
                    Expr::Borrow(path, _) => path,
                    dict => {
                        let dict = self.hoisted(dict, "for", before, true);
                        let hidden = self.hidden("for");
                        before.push(Instruction::Let(hidden.clone(), false, None, dict));
                        hidden
                    }
                };
                let item = self.named(target, &mut first);
                let body = head(first, &mut body);
                let key = self.hidden(&VALUES[1..]);
                Instruction::Each(key, Some(item), path, false, Walk::Items, body)
            }
            (target, Source::Value(value)) => {
                let value = self.hoisted(value, "for", before, true);
                let hidden = self.hidden("for");
                before.push(Instruction::Let(hidden.clone(), false, None, value));
                return self.walk(target, Source::Path(hidden, false), body, at, before);
            }
            (Target::Name(name), Source::Path(path, mutable)) => {
                Instruction::Each(name, None, path, mutable, Walk::Each, body)
            }
            (Target::Name(name), Source::Range(from, to, None)) => {
                Instruction::For(name, from, to, body)
            }
            (Target::Tuple(mut items), Source::Path(path, mutable)) if items.len() == 2 => {
                let second = items.pop().expect("two names");
                let name = items.pop().expect("two names");
                if let (Target::Name(name), Target::Name(second)) = (&name, &second) {
                    // `dict(d)`：d 是字典时逐对复制。
                    let walk = match name.starts_with(PAIRS) {
                        true => Walk::Items,
                        false => Walk::Each,
                    };
                    return Ok(Instruction::Each(
                        name.clone(),
                        Some(second.clone()),
                        path,
                        mutable,
                        walk,
                        body,
                    ));
                }
                let name = self.named(name, &mut first);
                let second = self.named(second, &mut first);
                let body = head(first, &mut body);
                Instruction::Each(name, Some(second), path, mutable, Walk::Each, body)
            }
            (target @ Target::Tuple(_), Source::Path(path, false)) => {
                let item = self.named(target, &mut first);
                let body = head(first, &mut body);
                Instruction::Each(item, None, path, false, Walk::Each, body)
            }
            (Target::Tuple(mut items), Source::Items(dict)) => {
                let path = match *dict {
                    Source::Path(path, _) => path,
                    Source::Value(value) => {
                        let value = self.hoisted(value, "for", before, true);
                        let hidden = self.hidden("for");
                        before.push(Instruction::Let(hidden.clone(), false, None, value));
                        hidden
                    }
                    _ => unreachable!("a path or a value"),
                };
                let value = items.pop().expect("two names");
                let key = items.pop().expect("two names");
                let key = self.named(key, &mut first);
                let value = self.named(value, &mut first);
                let body = head(first, &mut body);
                Instruction::Each(key, Some(value), path, false, Walk::Items, body)
            }
            (Target::Tuple(mut items), Source::Enumerate(inner, start))
                if items.len() == 2 && matches!(*inner, Source::Path(..) | Source::Value(_)) =>
            {
                let item = items.pop().expect("two names");
                let index = self.named(items.pop().expect("two names"), &mut first);
                let item = self.named(item, &mut first);
                let (path, mutable) = match *inner {
                    Source::Path(path, mutable) => (path, mutable),
                    Source::Value(value) => {
                        let value = self.hoisted(value, "for", before, true);
                        let hidden = self.hidden("for");
                        before.push(Instruction::Let(hidden.clone(), false, None, value));
                        (hidden, false)
                    }
                    _ => unreachable!("guarded"),
                };
                let start = self.fixed(start, before);
                let mut counted = index.clone();
                if !matches!(start, Expr::Int(0)) {
                    counted = self.hidden("i");
                    let from = Expr::Variable(counted.clone());
                    let sum = Expr::Binary("+".into(), Box::new(from), Box::new(start));
                    first.insert(0, Instruction::Let(index, false, None, sum));
                }
                let body = head(first, &mut body);
                Instruction::Each(counted, Some(item), path, mutable, Walk::Enumerate, body)
            }
            // `for p in enumerate(xs)`、`list(enumerate(s))`：每一步拼出 (序号, 值)。
            (Target::Name(name), Source::Enumerate(inner, start))
                if matches!(*inner, Source::Path(..) | Source::Value(_)) =>
            {
                let (index, item) = (self.hidden("i"), self.hidden("x"));
                let copied = Expr::Call("$copy".into(), vec![Expr::Variable(item.clone())]);
                let pair = Expr::Tuple(vec![Expr::Variable(index.clone()), copied]);
                body.insert(0, (Instruction::Let(name, false, None, pair), at));
                let target = Target::Tuple(vec![Target::Name(index), Target::Name(item)]);
                return self.walk(target, Source::Enumerate(inner, start), body, at, before);
            }
            // 每走一步算一个值，同 Python：f 里有打印时，和循环体的打印交替出现。
            (target, Source::Map(item, inner, value)) => {
                let name = self.named(target, &mut first);
                first.insert(0, Instruction::Let(name, false, None, value));
                let body = head(first, &mut body);
                return self.walk(item, *inner, body, at, before);
            }
            (target, Source::Filter(item, inner, keep)) => {
                let name = self.named(target, &mut first);
                let same = Expr::Borrow(item.clone(), false);
                first.insert(0, Instruction::Let(name, false, None, same));
                let body = head(first, &mut body);
                let body = vec![(Instruction::If(keep, body, Vec::new()), at)];
                return self.walk(Target::Name(item), *inner, body, at, before);
            }
            // 其余的按下标走：先算出一共几个，再在循环体开头取出各项。
            (target, mut source) => {
                let count = self.count(&mut source, before)?;
                let step = self.hidden("k");
                self.bind(target, &source, Expr::Variable(step.clone()), &mut first)?;
                let body = head(first, &mut body);
                Instruction::For(step, Expr::Int(0), count, body)
            }
        })
    }
    /// 循环变量的名字；要拆开的 `(a, b)` 先用一个隐藏变量接住，再在循环体开头拆。
    fn named(&mut self, target: Target, first: &mut Vec<Instruction>) -> String {
        match target {
            Target::Name(name) => name,
            Target::Tuple(items) => {
                let hidden = self.hidden("item");
                self.unpack(items, &hidden, first);
                hidden
            }
        }
    }
    fn unpack(&mut self, items: Vec<Target>, path: &str, first: &mut Vec<Instruction>) {
        let mut inner = Vec::new();
        let names = items
            .into_iter()
            .map(|item| self.named(item, &mut inner))
            .collect();
        first.push(Instruction::Unpack(
            names,
            false,
            Expr::Borrow(path.into(), false),
        ));
        first.extend(inner);
    }
    /// 只在循环前求一次的值：字面量照用，其他的先存进隐藏变量。
    fn fixed(&mut self, value: Expr, before: &mut Vec<Instruction>) -> Expr {
        if matches!(value, Expr::Int(_)) {
            return value;
        }
        let hidden = self.hidden("from");
        before.push(Instruction::Let(hidden.clone(), false, None, value));
        Expr::Variable(hidden)
    }
    /// 来源一共有几个值；要先算好的东西放进 `before`，`source` 换成引用它们的样子。
    fn count(
        &mut self,
        source: &mut Source,
        before: &mut Vec<Instruction>,
    ) -> Result<Expr, String> {
        match source {
            Source::Path(path, _) => *source = Source::Value(crate::desugar::place(path)),
            // 要知道一共几个：先收成列表。
            Source::Map(..) | Source::Filter(..) => {
                let inner = std::mem::replace(source, Source::Zip(Vec::new()));
                let at = self.at();
                *source = Source::Value(self.stored(Collect::List, inner, at)?);
            }
            _ => {}
        }
        Ok(match source {
            Source::Value(value) => {
                let hidden = self.hidden("for");
                let value = std::mem::replace(value, Expr::Bool(false));
                let value = self.hoisted(value, "for", before, true);
                let value = Expr::Call(crate::desugar::SEQUENCE.into(), vec![value]);
                before.push(Instruction::Let(hidden.clone(), false, None, value));
                *source = Source::Path(hidden.clone(), false);
                Expr::Method(hidden, "len".into(), Vec::new())
            }
            Source::Path(..) => unreachable!("replaced above"),
            Source::Range(from, to, step) => {
                let mut fix = |value: &mut Expr| {
                    let taken = std::mem::replace(value, Expr::Bool(false));
                    *value = self.fixed(taken, before);
                    value.clone()
                };
                let args = vec![
                    fix(from),
                    fix(to),
                    step.as_mut().map_or(Expr::Int(1), &mut fix),
                ];
                Expr::Call("$range_count".into(), args)
            }
            Source::Enumerate(inner, start) => {
                let taken = std::mem::replace(start, Expr::Bool(false));
                *start = self.fixed(taken, before);
                self.count(inner, before)?
            }
            Source::Zip(sources) => {
                let mut counts = Vec::new();
                for source in sources {
                    counts.push(self.count(source, before)?);
                }
                counts
                    .into_iter()
                    .reduce(|a, b| Expr::Call("$min".into(), vec![a, b]))
                    .expect("two or more")
            }
            Source::Reversed(inner, length) => {
                let count = self.count(inner, before)?;
                let count = self.fixed(count, before);
                *length = Some(count.clone());
                count
            }
            Source::Items(_) => unreachable!("only a whole loop walks items() directly"),
            Source::Map(..) | Source::Filter(..) => unreachable!("stored above"),
        })
    }
    /// 循环体开头：把来源的第 `step` 个值绑定到循环变量上。
    fn bind(
        &mut self,
        target: Target,
        source: &Source,
        step: Expr,
        first: &mut Vec<Instruction>,
    ) -> Result<(), String> {
        match (target, source) {
            (Target::Name(name), Source::Path(path, _)) => {
                let item = Expr::BorrowIndex(path.clone(), Box::new(step), String::new(), false);
                first.push(Instruction::Let(name, false, None, item));
            }
            (Target::Tuple(items), Source::Path(..)) => {
                let hidden = self.hidden("item");
                self.bind(Target::Name(hidden.clone()), source, step, first)?;
                self.unpack(items, &hidden, first);
            }
            (Target::Tuple(items), Source::Enumerate(inner, start)) if items.len() == 2 => {
                let mut items = items.into_iter();
                let index = self.named(items.next().expect("two names"), first);
                let sum = added(start.clone(), step.clone());
                first.push(Instruction::Let(index, false, None, sum));
                self.bind(items.next().expect("two names"), inner, step, first)?;
            }
            (Target::Tuple(items), Source::Zip(sources)) => {
                for (item, source) in items.into_iter().zip(sources) {
                    self.bind(item, source, step.clone(), first)?;
                }
            }
            (target, Source::Reversed(inner, length)) => {
                let last = Expr::Binary(
                    "-".into(),
                    Box::new(length.clone().expect("counted")),
                    Box::new(Expr::Int(1)),
                );
                let hidden = self.hidden("k");
                let at = Expr::Binary("-".into(), Box::new(last), Box::new(step));
                first.push(Instruction::Let(hidden.clone(), false, None, at));
                self.bind(target, inner, Expr::Variable(hidden), first)?;
            }
            (Target::Name(name), source) => {
                let value = item_value(source, step);
                first.push(Instruction::Let(name, false, None, value));
            }
            (Target::Tuple(_), _) => unreachable!("checked by loop_fits"),
        }
        Ok(())
    }
    /// 推导式从 `for` 开始的部分；`values` 是前面的值（字典是键和值）。
    fn comprehension(
        &mut self,
        kind: Collect,
        values: Vec<Expr>,
        at: SourcePosition,
    ) -> Result<Expr, String> {
        enum Clause {
            For(Target, Box<Source>),
            If(Expr),
        }
        let mut clauses = Vec::new();
        loop {
            self.newlines();
            if self.keyword("for") {
                let (target, source) = self.loop_head(true)?;
                clauses.push(Clause::For(target, Box::new(source)));
            } else if self.keyword("if") {
                clauses.push(Clause::If(condition(self.binary(0)?)));
            } else {
                break;
            }
        }
        let mut body = vec![(emitted(kind, values), at)];
        for clause in clauses.into_iter().rev() {
            body = match clause {
                Clause::If(condition) => vec![(Instruction::If(condition, body, Vec::new()), at)],
                Clause::For(target, source) => {
                    let mut before = Vec::new();
                    let looped = self.walk(target, *source, body, at, &mut before)?;
                    before.push(looped);
                    before.into_iter().map(|i| (i, at)).collect()
                }
            };
        }
        let name = self.hidden("out");
        Ok(Expr::Collect(kind, name, body))
    }
    /// 把一个来源的值全部收进列表：`list(zip(a, b))`、当实参的 `reversed(xs)`。
    fn stored(
        &mut self,
        kind: Collect,
        source: Source,
        at: SourcePosition,
    ) -> Result<Expr, String> {
        let (target, values) = if kind == Collect::Map {
            let (key, value) = (self.hidden(&PAIRS[1..]), self.hidden("value"));
            (
                Target::Tuple(vec![Target::Name(key.clone()), Target::Name(value.clone())]),
                vec![Expr::Variable(key), Expr::Variable(value)],
            )
        } else {
            let item = self.hidden("x");
            (Target::Name(item.clone()), vec![Expr::Variable(item)])
        };
        Self::loop_fits(&target, &source).map_err(|_| {
            "dict takes pairs, such as dict(a=1, b=2) or dict(zip(keys, values))".to_owned()
        })?;
        let body = vec![(emitted(kind, values), at)];
        let mut before = Vec::new();
        let looped = self.walk(target, source, body, at, &mut before)?;
        before.push(looped);
        let body = before.into_iter().map(|i| (i, at)).collect();
        let name = self.hidden("out");
        Ok(Expr::Collect(kind, name, body))
    }
    /// `dict.fromkeys(keys, value)`，左括号已经读掉。没写值时 Python 的值全是 None，看不出类型；
    /// `list(dict.fromkeys(xs))` 这样只要键的，收成集合就行（集合也按放进去的顺序）。
    fn keyed(&mut self) -> Result<Expr, String> {
        let at = self.at();
        let source = self.source(false, false)?;
        let value = match self.symbol(',') && self.peek() != Some(&Token::Symbol(')')) {
            true => Some(self.expr()?),
            false => None,
        };
        self.expect(')')?;
        let value = match value {
            None => {
                let keys = self.stored(Collect::Set, source, at)?;
                return Ok(Expr::Call(FROM_KEYS.into(), vec![keys]));
            }
            Some(
                Expr::Array(_) | Expr::MapLit(_) | Expr::SetLit(_) | Expr::Collect(..),
            ) => return Err("dict.fromkeys would put the same value under every key, and in Python changing one would change them all; build each one, such as {k: [] for k in keys}".into()),
            Some(value) => value,
        };
        let mut before = Vec::new();
        let value = self.fixed(value, &mut before);
        let key = self.hidden("key");
        let value = match value {
            value @ Expr::Variable(_) => Expr::Call("$copy".into(), vec![value]),
            value => value,
        };
        let values = vec![Expr::Variable(key.clone()), value];
        let body = vec![(emitted(Collect::Map, values), at)];
        let looped = self.walk(Target::Name(key), source, body, at, &mut before)?;
        before.push(looped);
        let body = before.into_iter().map(|i| (i, at)).collect();
        Ok(Expr::Collect(Collect::Map, self.hidden("out"), body))
    }
    /// `list(...)`、`set(...)`、`dict(...)`、`any(...)`、`all(...)`，左括号已经读掉。
    fn gathered(&mut self, name: &str) -> Result<Expr, String> {
        let at = self.at();
        let kind = match name {
            "list" => Collect::List,
            "set" => Collect::Set,
            "dict" => Collect::Map,
            "any" => Collect::Any,
            _ => Collect::All,
        };
        if self.symbol(')') {
            return match kind {
                Collect::List => Ok(Expr::Array(Vec::new())),
                Collect::Set | Collect::Map => Ok(Expr::MapLit(Vec::new())),
                _ => Err(format!(
                    "{name} takes a list, such as {name}(x > 0 for x in xs)"
                )),
            };
        }
        // `dict(a=1, b=2)`。
        if kind == Collect::Map
            && matches!(self.peek(), Some(Token::Word(_)))
            && self.tokens.get(self.position + 1) == Some(&Token::Symbol('='))
        {
            let entries = self
                .arguments()?
                .iter()
                .map(|arg| {
                    keyword_arg(arg)
                        .map(|(key, value)| (Expr::Text(key.into()), value.clone()))
                        .ok_or(
                            "dict takes pairs, such as dict(a=1, b=2) or dict(zip(keys, values))",
                        )
                })
                .collect::<Result<_, _>>()?;
            return Ok(Expr::MapLit(entries));
        }
        let value = if self.generator_ahead() {
            let value = self.expr()?;
            let values = match (kind, value) {
                (Collect::Map, Expr::Tuple(pair)) if pair.len() == 2 => pair,
                (Collect::Map, _) => {
                    return Err(
                        "dict takes pairs, such as dict((x, f(x)) for x in xs) or {x: f(x) for x in xs}"
                            .into(),
                    )
                }
                (_, value) => vec![value],
            };
            self.comprehension(kind, values, at)?
        } else {
            let source = self.source(false, false)?;
            self.stored(kind, source, at)?
        };
        if self.symbol(',') && self.peek() != Some(&Token::Symbol(')')) {
            return Err(format!("{name} takes one argument"));
        }
        self.expect(')')?;
        Ok(value)
    }
    /// 实参是带括号的 `(f(x) for x in xs)`，括号外面没有别的东西。
    fn generator_follows(&self) -> bool {
        if self.peek() != Some(&Token::Symbol('(')) {
            return false;
        }
        let mut depth = 0;
        let mut looped = false;
        for (at, token) in self.tokens.iter().enumerate().skip(self.position) {
            match token {
                Token::Symbol('(' | '[' | '{') => depth += 1,
                Token::Symbol(')' | ']' | '}') => {
                    depth -= 1;
                    if depth == 0 {
                        let next = self.tokens.get(at + 1);
                        return looped && matches!(next, Some(Token::Symbol(',' | ')')));
                    }
                }
                Token::Word(word) if depth == 1 && word == "for" => looped = true,
                _ => {}
            }
        }
        false
    }
    /// 到这一层的右括号之前有没有 `for`：实参是 `f(x) for x in xs`。
    fn generator_ahead(&self) -> bool {
        let mut depth = 0;
        for token in &self.tokens[self.position..] {
            match token {
                Token::Symbol('(' | '[' | '{') => depth += 1,
                Token::Symbol(')' | ']' | '}') if depth == 0 => return false,
                Token::Symbol(')' | ']' | '}') => depth -= 1,
                Token::Word(word) if depth == 0 && word == "for" => return true,
                _ => {}
            }
        }
        false
    }
    /// 调用点处的显式类型实参 `[T, U]`（后面必须紧跟 `(` 才是 `f[T](...)`，否则回退成下标/切片）。
    fn try_call_type_args(&mut self) -> Option<Vec<Type>> {
        if self.peek() != Some(&Token::Symbol('[')) {
            return None;
        }
        let saved_pos = self.position;
        let saved_names = self.type_names.clone();
        self.take();
        let mut args = Vec::new();
        loop {
            let Ok(arg) = self.ty() else {
                self.position = saved_pos;
                self.type_names = saved_names;
                return None;
            };
            if arg.is_reference() || matches!(arg, Type::Unit | Type::ArrayInt(_)) {
                self.position = saved_pos;
                self.type_names = saved_names;
                return None;
            }
            args.push(arg);
            if self.symbol(']') {
                break;
            }
            if !self.symbol(',') {
                self.position = saved_pos;
                self.type_names = saved_names;
                return None;
            }
        }
        if !args.is_empty() && self.peek() == Some(&Token::Symbol('(')) {
            Some(args)
        } else {
            self.position = saved_pos;
            self.type_names = saved_names;
            None
        }
    }
    /// `name[` 后面的部分：几层下标、字段都行（`c[0].items[1][2].tag`），最后可以是切片或方法调用。
    fn element(&mut self, mut name: String) -> Result<Expr, String> {
        let (mut index, mut field) = (None, String::new());
        loop {
            let (method, mut args) = self.subscript()?;
            if method != "$at" {
                return self.after_call(match index {
                    None => Expr::Method(name, method.into(), args),
                    Some(index) => Expr::ElementMethod(name, index, field, method.into(), args),
                });
            }
            let next = args.remove(0);
            let place = match index {
                None => Box::new(next),
                Some(outer) => {
                    let (path, index) = deeper(&name, *outer, &field, next);
                    name = path;
                    index
                }
            };
            field = self.field_path()?;
            if !field.is_empty() {
                let types = self.try_call_type_args();
                if types.is_some() || self.peek() == Some(&Token::Symbol('(')) {
                    self.expect('(')?;
                    let args = self.arguments()?;
                    let (field, method) = field.rsplit_once('.').unwrap_or(("", &field));
                    let call =
                        Expr::ElementMethod(name, place, field.to_owned(), method.to_owned(), args);
                    // 和普通调用一样，后面可以接 `?`、`catch` 与链式方法：`args[1].parse_i64()?`。
                    return self.after_call(match types {
                        Some(types) => Expr::WithTypes(types, Box::new(call)),
                        None => call,
                    });
                }
            }
            if self.symbol('[') {
                index = Some(place);
                continue;
            }
            if !field.is_empty() {
                return Ok(Expr::IndexField(name, place, field));
            }
            let element = Expr::Index(name, place);
            // `steps[0](x)`：元素是函数时直接调用。
            if self.symbol('(') {
                let args = self.arguments()?;
                return self.after_call(Expr::Invoke(Box::new(element), args));
            }
            return Ok(element);
        }
    }
    /// 调用后面可以接 `?`、`catch e:`，或在结果上接着调用方法。
    fn after_call(&mut self, mut call: Expr) -> Result<Expr, String> {
        // `?` 只作用于调用；其他位置的 `?` 不是合法语法。
        if self.symbol('?') {
            call = Expr::Try(Box::new(call));
        } else if self.keyword("catch") {
            // `call catch e: ...` 就地处理错误，不传播。
            let binding = self.word()?;
            let imports = self.imports.clone();
            let mut block = self.suite(&imports, self.result, "catch")?;
            // 块尾的裸表达式不是函数的隐式返回：`f() catch e: 0` 里的 0 是出错时的值。
            if let Some((Instruction::Return(Some(value)), position)) = block.last() {
                if !self.explicit.contains(position) {
                    let value = value.clone();
                    let last = block.len() - 1;
                    block[last].0 = Instruction::Call(value);
                }
            }
            return Ok(Expr::Catch(Box::new(call), binding, block));
        }
        // 调用结果上接着调用方法：`string.split(&s, ",").len()`；也可以取下标或切片：
        // `line.split(",")[0]`、`name.upper()[:3]`（同 Python）。
        let mut chained = false;
        loop {
            if self.peek() == Some(&Token::Symbol('.'))
                && matches!(self.tokens.get(self.position + 1), Some(Token::Word(_)))
                && self.tokens.get(self.position + 2) == Some(&Token::Symbol('('))
            {
                self.take();
                let method = self.word()?;
                self.expect('(')?;
                let args = self.arguments()?;
                call = Expr::Chain(Box::new(call), method, args);
                chained = true;
            } else if self.peek() == Some(&Token::Symbol('.'))
                && matches!(self.tokens.get(self.position + 1), Some(Token::Word(_)))
                && self.tokens.get(self.position + 2) == Some(&Token::Symbol('['))
            {
                let saved_pos = self.position;
                self.take();
                let method = self.word()?;
                if let Some(types) = self.try_call_type_args() {
                    self.expect('(')?;
                    let args = self.arguments()?;
                    call =
                        Expr::WithTypes(types, Box::new(Expr::Chain(Box::new(call), method, args)));
                    chained = true;
                } else {
                    self.position = saved_pos;
                    self.take();
                    let field = self.word()?;
                    call = Expr::Chain(Box::new(call), format!("$field.{field}"), Vec::new());
                    chained = true;
                }
            } else if self.peek() == Some(&Token::Symbol('.'))
                && matches!(self.tokens.get(self.position + 1), Some(Token::Word(_)))
            {
                // `user().name`：调用结果的字段，记成 `$field.name`（见 `call_field`）。
                self.take();
                let field = self.word()?;
                call = Expr::Chain(Box::new(call), format!("$field.{field}"), Vec::new());
                chained = true;
            } else if self.symbol('[') {
                let (method, args) = self.subscript()?;
                call = Expr::Chain(Box::new(call), method.into(), args);
                chained = true;
            } else {
                break;
            }
        }
        // 链尾的调用也能接 `?` 或 `catch`：`buf[:n].decode() catch e: "?"`。
        if chained {
            return self.after_call(call);
        }
        Ok(call)
    }
    /// `fn` 之后的函数声明：名字、参数、返回类型与函数体。`owner` 是方法所在的结构体或枚举，
    /// 这时第一个参数可以写 `self`（移入）、`&self` 或 `&mut self`。
    fn function(
        &mut self,
        public: bool,
        start: SourcePosition,
        imports: &[String],
        owner: Option<&str>,
    ) -> Result<(String, Function), String> {
        let name = self.word()?;
        // 首字母大写的名字留给结构体与枚举：`Point(x: 1)` 是结构体字面量，不是调用。
        if name.starts_with(char::is_uppercase) {
            return Err(format!(
                "function names must start with a lowercase letter: {name}; uppercase names are for structs and enums"
            ));
        }
        if let Some(error) = owner.and_then(|_| unused_method(&name)) {
            return Err(error);
        }
        // `i64(x)`、`f64(n)` 是内建的数值转换。
        if matches!(name.as_str(), "i64" | "f64") {
            return Err(format!("reserved type name {name}"));
        }
        // `fn largest[T](xs: &[T]) -> T`：类型参数首字母大写，函数体里也能用。
        // 泛型结构体或枚举里的方法还带上外层的类型参数（`Stack[T]` 的 `push` 也是泛型函数）。
        let mut generics = self.type_params.clone();
        for generic in self.generics()? {
            if generics.contains(&generic) {
                return Err(format!("duplicate type parameter {generic}"));
            }
            generics.push(generic);
        }
        let bounds = std::mem::take(&mut self.bounds);
        let outer = std::mem::replace(&mut self.type_params, generics.clone());
        let parsed = self.function_rest(public, start, imports, owner, name, generics);
        self.type_params = outer;
        parsed.map(|(name, mut function)| {
            function.bounds = bounds;
            (name, function)
        })
    }
    /// 函数名（与类型参数）之后：参数表、返回类型与函数体。
    fn function_rest(
        &mut self,
        public: bool,
        start: SourcePosition,
        imports: &[String],
        owner: Option<&str>,
        name: String,
        generics: Vec<String>,
    ) -> Result<(String, Function), String> {
        let (params, result, error) = self.signature(owner)?;
        let defaults = self.take_defaults(params.len());
        self.imports = imports.to_vec();
        self.result = result;
        let mut body = self.suite(imports, result, "fn")?;
        untail(&mut body, true, &self.implicit);
        own_items(&mut body, &mut BTreeMap::new());
        // `&mut` 参数赋值写的是调用者的变量；函数、定长数组和 self 不能换。
        let names: Vec<String> = params
            .iter()
            .filter(|(name, ty)| {
                name != "self"
                    && !ty
                        .borrowable()
                        .is_some_and(|(_, by_ref)| by_ref == Some(true))
                    && !matches!(ty, Type::Func(_) | Type::FuncRef(_) | Type::ArrayInt(_))
            })
            .map(|(name, _)| name.clone())
            .collect();
        rebind(&names, &mut body, &self.compound, true);
        if !self.suspects.is_empty() {
            let mut scope: BTreeSet<String> = self.constants.keys().cloned().collect();
            scope.extend(params.iter().map(|(name, _)| name.clone()));
            crate::project::declared(&body, &mut scope);
            self.check_prefixes(&scope);
        }
        Ok((
            name,
            Function {
                public,
                params,
                result,
                error,
                body,
                position: start,
                builtin: false,
                generics,
                external: false,
                wrapping: false,
                defaults,
                dispatch: false,
                bounds: Vec::new(),
            },
        ))
    }
    /// `extern fn name(...) -> T`：只有签名，没有函数体。
    fn external(
        &mut self,
        public: bool,
        start: SourcePosition,
    ) -> Result<(String, Function), String> {
        if !self.keyword("fn") {
            return Err("expected fn after extern, such as extern fn sqrt(x: f64) -> f64".into());
        }
        let name = self.word()?;
        if name.starts_with(char::is_uppercase) {
            return Err(format!(
                "function names must start with a lowercase letter: {name}; wrap the C function in a small C function with a lowercase name"
            ));
        }
        if self.peek() == Some(&Token::Symbol('[')) {
            return Err(format!("extern fn {name} cannot have type parameters"));
        }
        let (params, result, error) = self.signature(None)?;
        let defaults = self.take_defaults(params.len());
        if error.is_some() {
            return Err(format!(
                "extern fn {name} cannot declare an error type; return a status value and check it in Zamak"
            ));
        }
        extern_signature(&name, &params, result)?;
        if self.symbol(':') {
            return Err(format!(
                "extern fn {name} has no body; its code is the C function {name}"
            ));
        }
        Ok((
            name,
            Function {
                public,
                params,
                result,
                error: None,
                body: Vec::new(),
                position: start,
                builtin: false,
                generics: Vec::new(),
                external: true,
                wrapping: false,
                defaults,
                dispatch: false,
                bounds: Vec::new(),
            },
        ))
    }
    /// 参数列表与返回类型（`(a: i64) -> T!E`）。
    #[allow(clippy::type_complexity)]
    fn signature(
        &mut self,
        owner: Option<&str>,
    ) -> Result<(Vec<(String, Type)>, Type, Option<Type>), String> {
        self.expect('(')?;
        self.defaults.clear();
        let mut params = Vec::new();
        if !self.symbol(')') {
            loop {
                let receiver = match owner {
                    Some(owner) if params.is_empty() => self.self_param(owner)?,
                    _ => None,
                };
                if let Some(ty) = receiver {
                    params.push(("self".to_owned(), ty));
                } else {
                    if self.symbol('*') {
                        return Err(match self.symbol('*') {
                            true => "a function takes a fixed number of parameters; take a dict instead of **, such as options: &{string: string}",
                            false => "a function takes a fixed number of parameters; take a list instead of *, such as values: &[i64]",
                        }
                        .into());
                    }
                    let param = self.word()?;
                    if param == "self" {
                        return Err("self can only be the first parameter of a method declared inside a struct or enum".into());
                    }
                    if matches!(self.peek(), Some(Token::Symbol(',' | ')' | '='))) {
                        return Err(format!(
                            "parameter {param} needs a type, such as {param}: i64"
                        ));
                    }
                    self.expect(':')?;
                    // `handler: kept fn(i64)`：函数会被保存下来（比如界面的回调），只收不捕获局部变量的
                    // 函数，与能存进字段的函数值一样。`kept` 后面不是 fn 时它只是普通的名字。
                    let kept = self.peek() == Some(&Token::Word("kept".into()))
                        && self.tokens.get(self.position + 1) == Some(&Token::Word("fn".into()));
                    if kept {
                        self.take();
                    }
                    let ty = match self.ty()? {
                        Type::Func(id) if kept => Type::Func(id),
                        // 参数位置的函数类型可以接收闭包，按借用对待。
                        Type::Func(id) => Type::FuncRef(id),
                        ty => ty,
                    };
                    if matches!(ty, Type::ArrayInt(_)) {
                        return Err("arrays are only supported as local values".into());
                    }
                    // `timeout: f64 = 5.0`：默认值，之后的参数也都要有默认值（同 Python）。
                    let default = if self.symbol('=') {
                        Some(default_value(&self.expr()?, &self.constants)?)
                    } else {
                        None
                    };
                    if default.is_none() && self.defaults.iter().any(Option::is_some) {
                        return Err(format!(
                            "parameter {param} needs a default value because an earlier parameter has one"
                        ));
                    }
                    while self.defaults.len() < params.len() {
                        self.defaults.push(None);
                    }
                    self.defaults.push(default);
                    params.push((param, ty));
                }
                if self.symbol(')') {
                    break;
                }
                self.expect(',')?;
            }
        }
        let (result, error) = if self.symbol('-') {
            self.expect('>')?;
            // `-> !E` 表示没有成功值、只有错误值。
            if self.symbol('!') {
                let error = self.ty()?;
                (Type::Unit, Some(error))
            } else {
                let ty = self.ty()?;
                if ty.is_reference() {
                    return Err("borrow escape: functions cannot return references".into());
                }
                if matches!(ty, Type::ArrayInt(_)) {
                    return Err("arrays are only supported as local values".into());
                }
                let error = if self.symbol('!') {
                    Some(self.ty()?)
                } else {
                    None
                };
                (ty, error)
            }
        } else {
            if self.peek() == Some(&Token::Symbol('!')) {
                return Err("an error type goes after ->; write -> !string".into());
            }
            (Type::Unit, None)
        };
        Ok((params, result, error))
    }
    /// 名字后面的 `[T, U]`：类型参数列表，没有时为空。
    fn generics(&mut self) -> Result<Vec<String>, String> {
        let mut generics = Vec::new();
        self.bounds.clear();
        if self.symbol('[') {
            loop {
                let generic = self.word()?;
                if !generic.starts_with(char::is_uppercase) {
                    return Err(format!(
                        "type parameter names start with an uppercase letter, such as T; found {generic}"
                    ));
                }
                if generics.contains(&generic) {
                    return Err(format!("duplicate type parameter {generic}"));
                }
                // `T: Shape`：T 要有 Shape 的全部方法。
                if self.symbol(':') {
                    let bound = self.ty()?;
                    if !matches!(bound, Type::Record(_)) {
                        return Err(format!(
                            "a bound names an interface, such as {generic}: Shape"
                        ));
                    }
                    self.bounds.push((generic.clone(), bound));
                }
                generics.push(generic);
                if self.symbol(']') {
                    break;
                }
                self.expect(',')?;
            }
        }
        Ok(generics)
    }
    /// 方法的第一个参数 `self` / `&self` / `&mut self`；不是时退回原位置。
    fn self_param(&mut self, owner: &str) -> Result<Option<Type>, String> {
        let at = self.position;
        let borrowed = self.symbol('&');
        let mutable = borrowed && self.keyword("mut");
        if self.keyword("self") {
            // 泛型结构体的方法：self 是 `Stack[T]`。
            let id = if self.owner_generics.is_empty() {
                self.record(owner)
                    .expect("struct and enum names are uppercase")
            } else {
                let args = self
                    .owner_generics
                    .clone()
                    .iter()
                    .map(|g| Type::Record(self.record(g).expect("type parameter")))
                    .collect();
                self.apply(owner, args)
            };
            return Ok(Some(if borrowed {
                Type::RecordRef(id, mutable)
            } else {
                Type::Record(id)
            }));
        }
        self.position = at;
        Ok(None)
    }
    /// 结构体或枚举块里的下一行是方法声明。
    fn method_start(&self) -> bool {
        let word = |offset: usize, text: &str| {
            self.tokens.get(self.position + offset) == Some(&Token::Word(text.into()))
        };
        word(0, "fn") || (word(0, "pub") && word(1, "fn"))
    }
    /// 结构体或枚举里的方法：在函数表里叫 `Owner.name`。
    fn method(&mut self, owner: &str, imports: &[String]) -> Result<(String, Function), String> {
        let start = self.at();
        let public = self.keyword("pub");
        self.keyword("fn");
        let (name, function) = self.function(public, start, imports, Some(owner))?;
        Ok((format!("{owner}.{name}"), function))
    }
    /// 字面量后面接着的下标或切片：`"abc"[::-1]`、`["no", "yes"][n]`。
    fn indexed(&mut self, literal: Expr) -> Result<Expr, String> {
        match self.peek() {
            Some(Token::Symbol('[')) => self.after_call(literal),
            _ if matches!(literal, Expr::Array(_)) && self.member_follows() => {
                self.after_call(literal)
            }
            _ => Ok(literal),
        }
    }
    /// `[` 之后到 `]` 为止，写成方法名和实参：`[i]` 是 `$at(i)`；`[a:b]` 是 `slice(a, b)`，复制出
    /// 一段；`[a:b:step]` 是 `$stride(a, b, step, 省略)`，省略的 1 表示没写 a，2 表示没写 b（走的
    /// 方向不同，默认的起点和终点也不同，见 C 里的 zam_stride）。
    fn subscript(&mut self) -> Result<(&'static str, Vec<Expr>), String> {
        let bound = |parser: &mut Self| match parser.peek() {
            Some(Token::Symbol(':' | ']')) => Ok(None),
            _ => parser.expr().map(Some),
        };
        let from = bound(self)?;
        if !self.symbol(':') {
            let index = from.ok_or("expected an index or a slice inside [ ]")?;
            return Ok(("$at", vec![self.index_end(index)?]));
        }
        let to = bound(self)?;
        let step = match self.symbol(':') {
            true => bound(self)?,
            false => None,
        };
        self.expect(']')?;
        let Some(step) = step else {
            let from = from.unwrap_or(Expr::Int(0));
            return Ok(("slice", vec![from, to.unwrap_or(Expr::Int(i64::MAX))]));
        };
        let left_out = i64::from(from.is_none()) + 2 * i64::from(to.is_none());
        let zero = || Expr::Int(0);
        let args = vec![
            from.unwrap_or_else(zero),
            to.unwrap_or_else(zero),
            step,
            Expr::Int(left_out),
        ];
        Ok(("$stride", args))
    }
    /// 下标读到 `]` 为止。`d[r, c]` 是 `d[(r, c)]`，同 Python。
    fn index_end(&mut self, first: Expr) -> Result<Expr, String> {
        if self.symbol(']') {
            return Ok(first);
        }
        let mut items = vec![first];
        while self.symbol(',') {
            if self.peek() == Some(&Token::Symbol(']')) {
                break;
            }
            items.push(self.expr()?);
        }
        self.expect(']')?;
        Ok(Expr::Tuple(items))
    }
    /// 左括号之后的实参列表，读到右括号为止。
    fn arguments(&mut self) -> Result<Vec<Expr>, String> {
        let start = self.position;
        let mut args = Vec::new();
        while !self.symbol(')') {
            if self.symbol('*') {
                args.push(self.unpacked_argument(start)?);
                if self.symbol(')') {
                    break;
                }
                self.expect(',')?;
                continue;
            }
            // `timeout=2.0`：关键字实参（`==` 是比较，不算）。
            if let (Some(Token::Word(key)), Some(Token::Symbol('=')), next) = (
                self.peek().cloned(),
                self.tokens.get(self.position + 1),
                self.tokens.get(self.position + 2),
            ) {
                if next != Some(&Token::Symbol('=')) {
                    self.take();
                    self.take();
                    args.push(Expr::Call(format!("$kw:{key}"), vec![self.expr()?]));
                    if self.symbol(')') {
                        break;
                    }
                    self.expect(',')?;
                    continue;
                }
            }
            let at = self.at();
            // `sorted(zip(a, b))`、`sum(range(n))`：一次给一个值的内置函数当实参时先收成列表。
            if self.lazy_follows() {
                let source = self.source(false, false)?;
                args.push(self.stored(Collect::List, source, at)?);
            } else if self.generator_follows() {
                self.expect('(')?;
                let value = self.expr()?;
                args.push(self.comprehension(Collect::List, vec![value], at)?);
                self.expect(')')?;
            } else {
                let value = self.expr()?;
                // `sum(x * x for x in xs)`：同样先收成列表。
                args.push(match self.for_follows() {
                    true => self.comprehension(Collect::List, vec![value], at)?,
                    false => value,
                });
            }
            if self.symbol(')') {
                break;
            }
            self.expect(',')?;
        }
        Ok(args)
    }
    /// 实参里的 `*xs`，星号已经读掉，`start` 是左括号后面的位置。只有 print 能收：几个值都转成
    /// 文字，记成 `$star(列表)`，由 `print_instruction` 连起来。别的函数的参数个数是固定的，报错。
    fn unpacked_argument(&mut self, start: usize) -> Result<Expr, String> {
        let before = |back: usize| match start.checked_sub(back).map(|at| &self.tokens[at]) {
            Some(Token::Word(word)) => word.as_str(),
            Some(Token::Symbol('.')) => ".",
            _ => "",
        };
        let name = before(2).to_owned();
        let plain = before(3) != ".";
        let module = matches!(before(4), "io" | "fmt");
        let prints = !self.own.contains(&name)
            && (name == "print" && plain || name == "println" && (plain || module));
        if self.symbol('*') {
            return Err(format!(
                "cannot unpack a dict into the arguments of {name}; pass each one by name, such as {name}(a=1, b=2)"
            ));
        }
        let at = self.at();
        let from = self.position;
        let source = self.source(false, false)?;
        if prints {
            let item = self.hidden("x");
            let text = Expr::Format(vec![Expr::Variable(item.clone())]);
            let body = self.unpacked(Target::Name(item), source, vec![text], at)?;
            let list = Expr::Collect(Collect::List, self.hidden("out"), body);
            return Ok(Expr::Call(STAR.into(), vec![list]));
        }
        let list = self.snippet(from);
        if !plain && name == "append" {
            return Err(format!(
                "append adds one item; write extend({list}) to add every item of a list"
            ));
        }
        if plain && matches!(name.as_str(), "min" | "max") {
            return Err(format!(
                "{name} takes the list itself; write {name}({list})"
            ));
        }
        Err(format!(
            "cannot unpack a list into the arguments of {name}, because its length is only known at run time; pass the items one by one, such as {name}({list}[0], {list}[1])"
        ))
    }
    /// 走一遍 `source`，每一步交出 `values`：`*xs`、`**d` 展开成的循环。
    fn unpacked(
        &mut self,
        target: Target,
        source: Source,
        values: Vec<Expr>,
        at: SourcePosition,
    ) -> Result<Block, String> {
        let body = vec![(emitted(Collect::List, values), at)];
        let mut before = Vec::new();
        let looped = self.walk(target, source, body, at, &mut before)?;
        before.push(looped);
        Ok(before.into_iter().map(|i| (i, at)).collect())
    }
    /// 刚读过左括号的字面量里有没有 `*xs` 或 `**d` 这样的项。
    fn unpacks(&self) -> bool {
        let mut depth = 0;
        let mut first = true;
        for token in &self.tokens[self.position..] {
            match token {
                Token::Symbol('*') if first && depth == 0 => return true,
                Token::Symbol('(' | '[' | '{') => depth += 1,
                Token::Symbol(')' | ']' | '}') if depth == 0 => return false,
                Token::Symbol(')' | ']' | '}') => depth -= 1,
                Token::Symbol(',') if depth == 0 => {
                    first = true;
                    continue;
                }
                Token::Newline => continue,
                _ => {}
            }
            first = false;
        }
        false
    }
    /// `[*xs, y]`，左括号已经读掉：各段分别成列表，用 `+` 连起来。
    fn unpacked_list(&mut self) -> Result<Expr, String> {
        let mut parts = Vec::new();
        let mut plain = Vec::new();
        while !self.symbol(']') {
            let at = self.at();
            if self.symbol('*') {
                if !plain.is_empty() {
                    parts.push(Expr::Array(std::mem::take(&mut plain)));
                }
                let source = self.source(false, false)?;
                parts.push(self.stored(Collect::List, source, at)?);
            } else {
                plain.push(self.expr()?);
            }
            if self.symbol(']') {
                break;
            }
            self.expect(',')?;
        }
        if !plain.is_empty() {
            parts.push(Expr::Array(plain));
        }
        Ok(parts
            .into_iter()
            .reduce(|a, b| Expr::Binary("+".into(), Box::new(a), Box::new(b)))
            .expect("a literal with *"))
    }
    /// `{**a, "k": v}`、`{*xs, y}`，左括号已经读掉：从左到右一项项放进新的字典或集合，后面的
    /// 覆盖前面的。
    fn unpacked_braces(&mut self) -> Result<Expr, String> {
        let copy = |name: &str| Expr::Call("$copy".into(), vec![Expr::Variable(name.into())]);
        let mut kind = None;
        let mut body = Vec::new();
        self.newlines();
        while !self.symbol('}') {
            let at = self.at();
            let (here, items) = if self.symbol('*') {
                if self.symbol('*') {
                    let source = self.source(false, false)?;
                    if !matches!(source, Source::Path(..) | Source::Value(_)) {
                        return Err("** unpacks a dict, such as {**a, \"k\": 1}".into());
                    }
                    let (key, value) = (self.hidden("key"), self.hidden("value"));
                    let values = vec![copy(&key), copy(&value)];
                    let target = Target::Tuple(vec![Target::Name(key), Target::Name(value)]);
                    let source = Source::Items(Box::new(source));
                    (Collect::Map, self.unpacked(target, source, values, at)?)
                } else {
                    let source = self.source(false, false)?;
                    let item = self.hidden("x");
                    let values = vec![copy(&item)];
                    let looped = self.unpacked(Target::Name(item), source, values, at)?;
                    (Collect::Set, looped)
                }
            } else {
                let key = self.expr()?;
                let (kind, values) = match self.symbol(':') {
                    true => (Collect::Map, vec![key, self.expr()?]),
                    false => (Collect::Set, vec![key]),
                };
                (kind, vec![(emitted(kind, values), at)])
            };
            if *kind.get_or_insert(here) != here {
                return Err(
                    "a { } literal is a dict or a set, not both; a dict takes ** and k: v, a set takes * and values"
                        .into(),
                );
            }
            body.extend(items);
            self.newlines();
            if self.symbol('}') {
                break;
            }
            self.expect(',')?;
            self.newlines();
        }
        let kind = kind.expect("a literal with *");
        Ok(Expr::Collect(kind, self.hidden("out"), body))
    }
    /// `if` 出现在表达式位置：`if c: a elif d: b else: e`，分支各是一个值。
    fn if_value(&mut self) -> Result<Expr, String> {
        let condition = self.condition("if")?;
        let yes = self.value_suite("if")?;
        self.continues_with(&["elif", "else"]);
        let no = if self.keyword("elif") {
            self.if_value()?
        } else if self.keyword("else") {
            if self.peek() == Some(&Token::Word("if".into())) {
                return Err("expected `elif` instead of `else if`".into());
            }
            self.value_suite("else")?
        } else {
            return Err("expected else: an if expression needs an else branch".into());
        };
        Ok(Expr::If(Box::new(condition), Box::new(yes), Box::new(no)))
    }
    /// 普通字符串里的花括号就是花括号（同 Python）。但 `"{name}"` 里的 name 是个变量时，几乎总是
    /// 忘了写 f：Python 会默默打印出 `{name}` 几个字，这里先记下来，函数解析完再对照作用域报错。
    fn missing_prefix(&mut self, text: &str, position: SourcePosition) {
        for (at, _) in text.match_indices('{') {
            let rest = &text[at + 1..];
            let Some(end) = rest
                .find(['{', '}'])
                .filter(|&end| rest[end..].starts_with('}'))
            else {
                continue;
            };
            let inner = &rest[..end];
            let group = format!("{{{inner}}}");
            // `{}`、`{"a": 1}`、`{3}` 之类里没有名字，或者根本不是一个表达式：就是普通文字。
            let Ok((tokens, _, _)) = lex(inner) else {
                continue;
            };
            let mut names = BTreeSet::new();
            for (index, token) in tokens.iter().enumerate() {
                if let Token::Word(word) = token {
                    if index == 0 || tokens[index - 1] != Token::Symbol('.') {
                        names.insert(word.clone());
                    }
                }
            }
            if !names.is_empty() && self.literal(&group).is_ok() {
                self.suspects.push((position, group, names));
            }
        }
    }
    /// `missing_prefix` 记下的字符串里，提到 `scope` 中名字的第一处报错；其余留给外层函数再看。
    fn check_prefixes(&mut self, scope: &BTreeSet<String>) {
        for ((line, column), group, names) in std::mem::take(&mut self.suspects) {
            if names.iter().any(|name| scope.contains(name)) {
                self.unprefixed.push(format!(
                    "line {line}, column {column}: this string has no f prefix, so {group} is plain text; write f\"...\" to insert the value, or r\"...\" to keep the braces"
                ));
            }
        }
    }
    /// f 串里的 `{...}`：变量或字段路径照旧；其他内容按表达式解析。
    fn literal(&mut self, text: &str) -> Result<Expr, String> {
        let Expr::Format(segments) = literal(text)? else {
            return literal(text);
        };
        let mut parsed = Vec::with_capacity(segments.len());
        for segment in segments {
            // `{x + 1:.2f}`：带格式的段里也可能是表达式，拆出来按表达式解析再装回去。
            let (segment, spec) = match segment {
                Expr::Formatted(inner, spec) => (*inner, Some(spec)),
                other => (other, None),
            };
            let value = match segment {
                Expr::Call(source, _) => {
                    let (tokens, lines, _) = lex(&source)
                        .map_err(|error| format!("in interpolation {{{source}}}: {error}"))?;
                    let count = tokens
                        .iter()
                        .position(|token| *token == Token::Newline)
                        .unwrap_or(tokens.len());
                    let line = self.at().0;
                    self.mentions
                        .extend(mentions(&tokens).map(|(_, name)| (line, name.clone())));
                    let mut inner = Parser {
                        tokens,
                        lines,
                        position: 0,
                        type_names: BTreeMap::new(),
                        imports: self.imports.clone(),
                        result: self.result,
                        implicit: BTreeSet::new(),
                        explicit: BTreeSet::new(),
                        compound: BTreeSet::new(),
                        flat: false,
                        pending: Vec::new(),
                        temps: self.temps,
                        type_params: self.type_params.clone(),
                        owner_generics: Vec::new(),
                        text: Vec::new(),
                        defaults: Vec::new(),
                        constants: self.constants.clone(),
                        bounds: Vec::new(),
                        suspects: Vec::new(),
                        unprefixed: Vec::new(),
                        mentions: BTreeSet::new(),
                        own: self.own.clone(),
                        loops: Vec::new(),
                    };
                    let expr = inner
                        .expr()
                        .map_err(|error| format!("in interpolation {{{source}}}: {error}"))?;
                    if inner.position != count {
                        let hint = match &inner.tokens[inner.position..count] {
                            [Token::Symbol('!'), Token::Word(kind)] => {
                                let value = source.trim_end_matches(kind.as_str());
                                let value = value.trim_end_matches('!');
                                format!("; leave out !{kind} and write {{{value}}}")
                            }
                            [Token::Symbol('=')] => {
                                let value = source.trim_end_matches('=');
                                format!("; write {value}={{{value}}}")
                            }
                            _ => String::new(),
                        };
                        return Err(format!(
                            "unsupported interpolation {{{source}}}: expected one expression{hint}"
                        ));
                    }
                    self.temps = inner.temps;
                    self.type_names.extend(inner.type_names);
                    self.mentions
                        .extend(inner.mentions.into_iter().map(|(_, name)| (line, name)));
                    expr
                }
                other => other,
            };
            parsed.push(match spec {
                Some(spec) => Expr::Formatted(Box::new(value), spec),
                None => value,
            });
        }
        Ok(Expr::Format(parsed))
    }
    /// `if`/`while` 的条件。新手常把比较写成 `if score = 60`，在这里直接指出要用 `==`。
    fn condition(&mut self, keyword: &str) -> Result<Expr, String> {
        let condition = condition(self.expr()?);
        if self.peek() == Some(&Token::Symbol('=')) {
            return Err(format!(
                "expected `==` to compare in the {keyword} condition; a single `=` assigns a value"
            ));
        }
        Ok(condition)
    }
    /// 当前这个循环（读到了块头的冒号）的循环体之后有没有 `else`。
    fn loop_else(&self) -> bool {
        let mut depth = 0;
        let mut rest = self.tokens[self.position..].iter().peekable();
        while let Some(token) = rest.next() {
            match token {
                Token::Indent => depth += 1,
                Token::Dedent if depth <= 1 => {
                    rest.next_if(|token| **token == Token::Newline);
                    return rest.peek() == Some(&&Token::Word("else".into()));
                }
                Token::Dedent => depth -= 1,
                Token::Newline if depth == 0 && rest.peek() != Some(&&Token::Indent) => {
                    return rest.peek() == Some(&&Token::Word("else".into()));
                }
                _ => {}
            }
        }
        false
    }
    /// 循环体，和后面的 `else` 块（同 Python，循环没有被 break 打断才执行）。
    fn loop_suite(
        &mut self,
        imports: &[String],
        result: Type,
        header: &str,
    ) -> Result<(Block, Option<LoopElse>), String> {
        let flag = self.loop_else().then(|| (self.hidden("broke"), false));
        self.loops.push(flag);
        let nested = self.suite(imports, result, header);
        let flag = self.loops.pop().flatten();
        let nested = nested?;
        let Some((flag, used)) = flag else {
            return Ok((nested, None));
        };
        self.continues_with(&["else"]);
        self.keyword("else");
        let no_break = self.suite(imports, result, "else")?;
        Ok((nested, Some((used.then_some(flag), no_break))))
    }
    /// 循环语句，带上它的 `else` 块：循环放进 `pending`，else 块成为它后面的 if。
    fn looped(&mut self, looped: Instruction, no_break: Option<LoopElse>) -> Instruction {
        let Some((flag, no_break)) = no_break else {
            return looped;
        };
        let condition = match flag {
            Some(flag) => {
                let clear = Expr::Bool(false);
                self.pending
                    .push(Instruction::Let(flag.clone(), true, None, clear));
                Expr::Unary('!', Box::new(Expr::Variable(flag)))
            }
            None => always(),
        };
        self.pending.push(looped);
        Instruction::If(condition, no_break, Vec::new())
    }
    fn if_statement(&mut self, imports: &[String], result: Type) -> Result<Instruction, String> {
        let condition = self.condition("if")?;
        let yes = self.suite(imports, result, "if")?;
        self.continues_with(&["elif", "else"]);
        let position = self.at();
        let no = if self.keyword("elif") {
            vec![(self.if_statement(imports, result)?, position)]
        } else if self.keyword("else") {
            if self.peek() == Some(&Token::Word("if".into())) {
                return Err("expected `elif` instead of `else if`".into());
            }
            self.suite(imports, result, "else")?
        } else {
            Vec::new()
        };
        Ok(Instruction::If(condition, yes, no))
    }
    /// 后面（跳过换行）就是块的结尾：当前语句是代码块的最后一条。
    fn at_end(&self) -> bool {
        matches!(
            self.tokens[self.position..]
                .iter()
                .find(|token| **token != Token::Newline),
            None | Some(Token::Dedent)
        )
    }
    /// 一条语句；`pass` 没有指令。`last` 指定它是不是所在代码块的最后一条（写在块头同一行的
    /// 语句总是）；为 `None` 时看后面是不是块的结尾。
    fn statement(
        &mut self,
        imports: &[String],
        result: Type,
        last: Option<bool>,
    ) -> Result<Option<Instruction>, String> {
        let position = self.at();
        if self.keyword("pass") {
            return Ok(None);
        }
        self.foreign(true)?;
        match self.peek() {
            Some(Token::Indent) => {
                return Err(
                    "unexpected indent; indent only the lines inside a block that ends with ':'"
                        .into(),
                )
            }
            Some(Token::Word(word)) if word == "elif" => {
                return Err(
                    "unexpected elif: it must follow an if block at the same indentation".into(),
                )
            }
            Some(Token::Word(word)) if word == "else" => return Err(
                "unexpected else: it must follow an if, for or while block at the same indentation"
                    .into(),
            ),
            _ => {}
        }
        // `del d[k]`、`del xs[i], xs[j]`。`del` 不是保留字：后面紧跟一个名字才是这条语句。
        if self.peek() == Some(&Token::Word("del".into()))
            && matches!(self.tokens.get(self.position + 1), Some(Token::Word(_)))
        {
            self.take();
            loop {
                let target = crate::collections::deletion(self.expr()?)?;
                if !self.symbol(',') {
                    return Ok(Some(Instruction::Call(target)));
                }
                self.pending.push(Instruction::Call(target));
            }
        }
        Ok(Some(if self.keyword("if") {
            self.if_statement(imports, result)?
        } else if self.keyword("match") {
            self.match_statement(imports, result)?
        } else if self.keyword("while") {
            let condition = self.condition("while")?;
            let (nested, no_break) = self.loop_suite(imports, result, "while")?;
            self.looped(Instruction::While(condition, nested), no_break)
        } else if self.keyword("for") {
            let (target, source) = self.loop_head(false)?;
            let (mut nested, no_break) = self.loop_suite(imports, result, "for")?;
            // `for x in &mut xs`：给 x 赋值写的是列表里的元素。`enumerate(&mut xs)` 的序号不是。
            let names = match (&source, &target) {
                (Source::Enumerate(..), Target::Tuple(items)) if source.mutable() => {
                    items[0].names()
                }
                _ if source.mutable() => Vec::new(),
                _ => target.names(),
            };
            rebind(&names, &mut nested, &self.compound, false);
            // 循环体先解析完再登记隐藏变量，免得被循环体里的第一条语句拿走。
            let mut before = Vec::new();
            let looped = self.walk(target, source, nested, position, &mut before)?;
            self.pending.extend(before);
            self.looped(looped, no_break)
        } else if self.peek() == Some(&Token::Word("fn".into()))
            && matches!(self.tokens.get(self.position + 1), Some(Token::Word(_)))
        {
            // 函数里定义的函数：可以读写外层的局部变量（闭包），只在这个函数里用。
            self.take();
            let outer_result = self.result;
            let outer_generics = self.type_params.len();
            let (name, function) = self.function(false, position, imports, None)?;
            self.result = outer_result;
            if function.generics.len() > outer_generics {
                return Err(format!(
                    "a fn declared inside a function cannot have type parameters; declare {name} at the top level"
                ));
            }
            // 会失败的函数：完整的函数类型（带错误类型）记在 let 的标注上，函数体按它检查。
            let annotation = function.error.map(|error| {
                Type::Func(func_type_full(
                    function.params.iter().map(|(_, ty)| *ty).collect(),
                    function.result,
                    Some(error),
                ))
            });
            let params = function
                .params
                .into_iter()
                .map(|(param, ty)| (param, Some(ty)))
                .collect();
            Instruction::Let(
                name,
                false,
                annotation,
                Expr::Lambda(params, Some(function.result), function.body),
            )
        } else if self.keyword("break") {
            if let Some(Some((flag, used))) = self.loops.last_mut() {
                *used = true;
                let set = Instruction::Assign(flag.clone(), Expr::Bool(true));
                self.pending.push(set);
            }
            Instruction::Break
        } else if self.keyword("continue") {
            Instruction::Continue
        } else if self.keyword("let") {
            let mutable = self.keyword("mut");
            if self.symbol('(') {
                let mut names = Vec::new();
                loop {
                    names.push(self.word()?);
                    if self.symbol(')') {
                        break;
                    }
                    self.expect(',')?;
                }
                self.expect('=')?;
                return Ok(Some(Instruction::Unpack(names, mutable, self.expr()?)));
            }
            let local = self.word()?;
            // `let a, b = f()`、`let a, b = 1, 2`：同 `let (a, b) = ...`。
            if self.symbol(',') {
                let mut names = vec![local];
                loop {
                    if self.symbol('*') {
                        let rest = self.word()?;
                        return Err(format!(
                            "let cannot take the rest of a list with *{rest}; write let {} = xs[0] and let {rest} = xs[1:]",
                            names[0]
                        ));
                    }
                    names.push(self.word()?);
                    if !self.symbol(',') {
                        break;
                    }
                }
                self.expect('=')?;
                let value = self.values()?;
                return Ok(Some(Instruction::Unpack(names, mutable, value)));
            }
            let annotation = if self.symbol(':') {
                if self.peek() == Some(&Token::Symbol('=')) {
                    return Err(format!("Zamak has no `:=`; write let {local} = ..."));
                }
                Some(self.ty()?)
            } else {
                None
            };
            if annotation.is_some_and(Type::is_reference) {
                return Err(format!(
                    "borrow escape: a local cannot be declared with a reference type; borrow without a type, such as let {local} = &value"
                ));
            }
            self.expect('=')?;
            let mut value = self.expr()?;
            if !mutable && annotation.is_none() {
                let mut before = Vec::new();
                value = self.hoisted(value, "got", &mut before, false);
                self.pending.extend(before);
            }
            Instruction::Let(local, mutable, annotation, value)
        } else if self.keyword("return") {
            let expr = if matches!(
                self.peek(),
                None | Some(Token::Newline | Token::Dedent | Token::Symbol(')' | ']' | ','))
            ) {
                None
            } else {
                Some(self.values()?)
            };
            self.explicit.insert(position);
            Instruction::Return(expr)
        } else if self.keyword("fail") {
            // `fail e` 在声明了错误类型的函数里返回错误值。
            Instruction::Fail(self.expr()?)
        } else if self.keyword("assert") {
            // `assert 条件` / `assert 条件, 说明`：展开成 `if not 条件: 报错并退出`。报错带条件原文；
            // `a == b` 两边是变量、字段、元素或字面量时再显示两边的值（只在失败时求第二次）。
            let (line, _) = self.lines[self.position - 1];
            let start = self.position;
            let condition = condition(self.expr()?);
            let text = self.snippet(start);
            let mut parts = vec![Expr::Text(format!(":{line}: assertion failed: {text}"))];
            if self.symbol(',') {
                parts.push(Expr::Text(": ".into()));
                parts.push(self.expr()?);
            }
            if let Expr::Binary(op, left, right) = &condition {
                let plain = |expr: &Expr| {
                    matches!(
                        expr,
                        Expr::Variable(_)
                            | Expr::Field(_, _)
                            | Expr::Index(_, _)
                            | Expr::IndexField(_, _, _)
                            | Expr::Int(_)
                            | Expr::Float(_)
                            | Expr::Bool(_)
                            | Expr::Text(_)
                    )
                };
                if matches!(op.as_str(), "==" | "!=") && plain(left) && plain(right) {
                    parts.push(Expr::Text("\n  left:  ".into()));
                    parts.push((**left).clone());
                    parts.push(Expr::Text("\n  right: ".into()));
                    parts.push((**right).clone());
                }
            }
            let at = self.lines[start];
            Instruction::If(
                Expr::Unary('!', Box::new(condition)),
                vec![(
                    Instruction::Call(Expr::Call("$assert".into(), vec![Expr::Format(parts)])),
                    at,
                )],
                Vec::new(),
            )
        } else {
            let mut expr = self.expr()?;
            if let Some(statement) = self.assign_several(&expr)? {
                return Ok(Some(statement));
            }
            if let Some((op, width)) = self.compound() {
                {
                    if let Expr::Index(_, index) | Expr::IndexField(_, index, _) = &mut expr {
                        self.settle(index);
                    }
                    // `x op= e` 等价于 `x = x op e`；下标里有调用时先存起来，只求一次。
                    self.position += width;
                    self.compound.insert(position);
                    // `xs += range(3)`、`xs += zip(a, b)`：先收成列表。
                    let value = match op == "+" && self.lazy_follows() {
                        true => {
                            let source = self.source(false, false)?;
                            self.stored(Collect::List, source, position)?
                        }
                        false => self.expr()?,
                    };
                    if op != "**" && crate::collections::assignable(&expr) {
                        let put = crate::collections::PUT.to_owned();
                        let args = vec![value, Expr::Text(op)];
                        let call = Expr::Chain(Box::new(expr), put, args);
                        return Ok(Some(Instruction::Call(call)));
                    }
                    let combined = match op.as_str() {
                        "**" => Expr::Call("$pow".into(), vec![expr.clone(), value]),
                        _ => Expr::Binary(op.clone(), Box::new(expr.clone()), Box::new(value)),
                    };
                    return Ok(Some(match expr {
                        Expr::Variable(name) => Instruction::Assign(name, combined),
                        Expr::Field(local, field) => {
                            Instruction::AssignField(local, field, combined)
                        }
                        Expr::Index(local, index) => {
                            Instruction::AssignIndex(local, *index, combined)
                        }
                        Expr::IndexField(local, index, field) => {
                            Instruction::AssignIndexField(local, *index, field, combined)
                        }
                        expr if is_slice(&expr) => return Err(SLICE_ASSIGNMENT.into()),
                        _ => {
                            return Err(format!("expected a variable, field or index before {op}="))
                        }
                    }));
                }
            }
            if self.peek() == Some(&Token::Symbol('='))
                && self.tokens.get(self.position + 1) != Some(&Token::Symbol('='))
            {
                self.take();
                let value = self.values()?;
                if self.peek() == Some(&Token::Symbol('=')) {
                    return Err(ONE_ASSIGNMENT.into());
                }
                assignment(expr, value)?
            } else if let Expr::Call(callee, args) = &expr {
                if matches!(callee.as_str(), "println" | "io.println" | "fmt.println") {
                    print_instruction(callee, args.clone())?
                } else if result != Type::Unit
                    && last.unwrap_or_else(|| self.at_end())
                    && (callee != "print" || self.own.contains(callee))
                {
                    self.implicit.insert(position);
                    Instruction::Return(Some(expr))
                } else {
                    Instruction::Call(expr)
                }
            } else if matches!(
                expr,
                Expr::Try(_)
                    | Expr::Catch(_, _, _)
                    | Expr::ElementMethod(_, _, _, _, _)
                    | Expr::Chain(_, _, _)
                    | Expr::Invoke(_, _)
                    | Expr::WithTypes(_, _)
            ) {
                // `write(&p)?` 这类语句：不是函数的最后一个值表达式，就只求值、不返回。
                if result != Type::Unit && last.unwrap_or_else(|| self.at_end()) {
                    self.implicit.insert(position);
                    Instruction::Return(Some(expr))
                } else {
                    Instruction::Call(expr)
                }
            } else {
                Instruction::Return(Some(expr))
            }
        }))
    }
    /// `a, b = b, a`、`xs[i], xs[j] = xs[j], xs[i]`、`a, b = f()`：右边的值先全部算出来放进隐藏
    /// 变量，再从左到右一个个赋值，同 Python。不是这种语句时返回 None，不读走任何记号。
    fn assign_several(&mut self, first: &Expr) -> Result<Option<Instruction>, String> {
        let start = self.position;
        let targets = match first {
            Expr::Tuple(items) => items.clone(),
            first if self.peek() == Some(&Token::Symbol(',')) => {
                let mut items = vec![first.clone()];
                while self.symbol(',') {
                    match self.atom() {
                        Ok(item) => items.push(item),
                        Err(_) => break,
                    }
                }
                items
            }
            _ => return Ok(None),
        };
        if !self.symbol('=') || self.peek() == Some(&Token::Symbol('=')) {
            self.position = start;
            return Ok(None);
        }
        let value = self.values()?;
        if self.peek() == Some(&Token::Symbol('=')) {
            return Err(ONE_ASSIGNMENT.into());
        }
        let hidden: Vec<String> = targets.iter().map(|_| self.hidden("v")).collect();
        match value {
            Expr::Tuple(values) => {
                if values.len() != targets.len() {
                    return Err(format!(
                        "type mismatch: {} names on the left of =, but {} values on the right",
                        targets.len(),
                        values.len()
                    ));
                }
                // `xs[i], xs[j] = xs[j], xs[i]`：原地交换，元素是什么类型都行。
                if let (
                    [Expr::Index(a, i), Expr::Index(b, j)],
                    [Expr::Index(c, k), Expr::Index(d, l)],
                ) = (targets.as_slice(), values.as_slice())
                {
                    let same = |x: &Expr, y: &Expr| pure(x) && format!("{x:?}") == format!("{y:?}");
                    let whole = [b, c, d].iter().all(|path| *path == a) && same(i, l) && same(j, k);
                    // `grid[r][i], grid[r][j] = grid[r][j], grid[r][i]`：同一行里的两项。
                    let (row, first) = index_steps(a, i);
                    let (other, second) = index_steps(a, j);
                    if whole && !row.is_empty() && format!("{row:?}") == format!("{other:?}") {
                        let row = place_at(a, row);
                        let args = vec![first.clone(), second.clone()];
                        return Ok(Some(Instruction::Call(crate::desugar::call_on(
                            &row, SWAP, args,
                        ))));
                    }
                    if whole && row.is_empty() {
                        let args = vec![(**i).clone(), (**j).clone()];
                        return Ok(Some(Instruction::Call(Expr::Call(
                            format!("{a}.{SWAP}"),
                            args,
                        ))));
                    }
                }
                for (name, value) in hidden.iter().zip(values) {
                    self.pending
                        .push(Instruction::Let(name.clone(), false, None, value));
                }
            }
            value => self
                .pending
                .push(Instruction::Unpack(hidden.clone(), false, value)),
        }
        let mut assigned = Vec::new();
        for (target, name) in targets.into_iter().zip(hidden) {
            // `a, _ = f()`：不要的值。
            if matches!(&target, Expr::Variable(name) if name == "_") {
                continue;
            }
            assigned.push(assignment(target, Expr::Variable(name))?);
        }
        let last = assigned
            .pop()
            .ok_or("expected a variable, field or index before =")?;
        self.pending.extend(assigned);
        Ok(Some(last))
    }
    /// `match` 的分支模式：`Circle(r)`、`Rect(w, _)`、`Shape.Empty`、字面量 `1 | 2`、`"a"`、`true`
    /// 或 `_`，后接 `:`。
    fn pattern(&mut self) -> Result<Arm, String> {
        let literal = matches!(
            self.peek(),
            Some(
                Token::Number(_)
                    | Token::Float(_)
                    | Token::Text(_)
                    | Token::Format(_)
                    | Token::Symbol('-')
            )
        ) || matches!(
            self.peek(),
            Some(Token::Word(word)) if matches!(word.as_str(), "true" | "false" | "True" | "False" | "$raw")
                || (word == "ord"
                    && self.tokens.get(self.position + 1) == Some(&Token::Symbol('(')))
        );
        let pattern = if self.keyword("_") {
            Arm::Wildcard
        } else if literal {
            let mut values = Vec::new();
            loop {
                let mut value = self.atom()?;
                if let Expr::Call(name, args) = &value {
                    if name == "ord" {
                        value = code_point(args).unwrap_or(value);
                    }
                }
                if !matches!(
                    value,
                    Expr::Int(_) | Expr::Float(_) | Expr::Bool(_) | Expr::Text(_)
                ) {
                    return Err(
                        "match patterns are literals such as 1, -2, \"text\", True or ord(\"a\"), without interpolation"
                            .into(),
                    );
                }
                values.push(value);
                if !self.symbol('|') {
                    break;
                }
            }
            Arm::Values(values)
        } else {
            let name = self.type_name()?;
            let variant = name.rsplit('.').next().unwrap_or(&name).to_owned();
            if !variant.starts_with(char::is_uppercase) {
                let hint = match name == "case" {
                    true => "; leave out case and write only the value, such as 1: or _:",
                    false => "",
                };
                return Err(format!(
                    "expected an enum variant such as Circle(r), or _, in a match arm; found {name}{hint}"
                ));
            }
            let mut bindings = Vec::new();
            if self.symbol('(') && !self.symbol(')') {
                loop {
                    bindings.push(self.word()?);
                    if self.symbol(')') {
                        break;
                    }
                    self.expect(',')?;
                }
            }
            if self.peek() == Some(&Token::Symbol('|')) {
                return Err(
                    "only literal patterns can be combined with |; write one arm per variant"
                        .into(),
                );
            }
            Arm::Variant((Some(variant), bindings))
        };
        if self.peek() == Some(&Token::Symbol('='))
            && self.tokens.get(self.position + 1) == Some(&Token::Symbol('>'))
        {
            return Err(
                "expected ':' after the match pattern; arms are written Circle(r): value, not =>"
                    .into(),
            );
        }
        Ok(pattern)
    }
    /// match 的分支在冒号后面换行缩进，每行一个分支。
    fn arms(&mut self) -> Result<(), String> {
        self.colon("match")?;
        if self.peek() != Some(&Token::Newline) {
            return Err("expected the match arms on the following lines, indented".into());
        }
        self.take();
        self.indent("match")
    }
    /// 语句形式的 match：分支是同一行的一条语句或缩进的一块。
    fn match_statement(&mut self, imports: &[String], result: Type) -> Result<Instruction, String> {
        let position = self.at();
        let scrutinee = self.expr()?;
        self.arms()?;
        let mut arms = Vec::new();
        while !matches!(self.peek(), Some(Token::Dedent) | None) {
            let pattern = self.pattern()?;
            let body = self.suite(imports, result, "match arm")?;
            arms.push((pattern, body));
            self.separator()?;
        }
        self.take();
        if !literal_arms(&arms)? {
            let arms = arms
                .into_iter()
                .map(|(arm, body)| (arm.pattern(), body))
                .collect();
            return Ok(Instruction::Match(scrutinee, arms));
        }
        // 字面量 match 展开成 if/elif/else：每个分支的条件是 `值 == 字面量`，`|` 连成 or。
        let subject = self.subject(scrutinee);
        let mut tail: Block = Vec::new();
        for (arm, body) in arms.into_iter().rev() {
            tail = match arm {
                Arm::Values(values) => vec![(
                    Instruction::If(literal_test(&subject, values), body, tail),
                    position,
                )],
                _ => body,
            };
        }
        Ok(match tail.pop() {
            Some((instruction, _)) if tail.is_empty() => instruction,
            _ => unreachable!("literal match has a value arm first"),
        })
    }
    /// 表达式形式的 match：`let v = match s:` 下面每行一个 `Pattern: 值`。
    fn match_value(&mut self) -> Result<Expr, String> {
        let scrutinee = self.expr()?;
        self.arms()?;
        let mut arms = Vec::new();
        while !matches!(self.peek(), Some(Token::Dedent) | None) {
            let pattern = self.pattern()?;
            arms.push((pattern, self.value_suite("match arm")?));
            self.separator()?;
        }
        self.take();
        if !literal_arms(&arms)? {
            let arms = arms
                .into_iter()
                .map(|(arm, value)| (arm.pattern(), value))
                .collect();
            return Ok(Expr::Match(Box::new(scrutinee), arms));
        }
        // 值要有着落：最后是 `_`，或者布尔值的 true、false 都列出了。
        let wildcard = matches!(arms.last(), Some((Arm::Wildcard, _)));
        let mut booleans = BTreeSet::new();
        for (arm, _) in &arms {
            if let Arm::Values(values) = arm {
                for value in values {
                    if let Expr::Bool(b) = value {
                        booleans.insert(*b);
                    }
                }
            }
        }
        if !wildcard && booleans.len() < 2 {
            return Err("a match expression needs a _ arm for the values no pattern lists".into());
        }
        let subject = self.subject(scrutinee);
        let mut arms = arms.into_iter().rev();
        let mut value = arms.next().expect("match has arms").1;
        for (arm, branch) in arms {
            let Arm::Values(values) = arm else {
                unreachable!("_ is the last arm")
            };
            value = Expr::If(
                Box::new(literal_test(&subject, values)),
                Box::new(branch),
                Box::new(value),
            );
        }
        Ok(value)
    }
    /// 字面量 match 反复比较的值：变量、字段、元素直接用；调用等其他表达式先存进隐藏变量
    /// （插在当前语句前面求值一次）。
    fn subject(&mut self, scrutinee: Expr) -> Expr {
        if pure(&scrutinee) && !matches!(scrutinee, Expr::Borrow(_, _)) {
            return scrutinee;
        }
        let name = format!("$match{}", self.temps);
        self.temps += 1;
        self.pending
            .push(Instruction::Let(name.clone(), false, None, scrutinee));
        Expr::Variable(name)
    }
}

/// 把结构体或枚举里声明的方法放进函数表。
/// 运算符方法可以按右操作数的类型重载：同名的第二个起改名成 `__sub__#2`、`__sub__#3`
/// （见 `operator_target`）；两个重载收同一种类型时由 `check_operator_overloads` 报错。
fn add_methods(module: &mut Module, methods: Vec<(String, Function)>) -> Result<(), String> {
    for (name, function) in methods {
        let method = name.rsplit('.').next().unwrap_or(&name);
        if module.functions.contains_key(&name) && is_operator_dunder(method) {
            let free = (2..)
                .map(|k| format!("{name}#{k}"))
                .find(|candidate| !module.functions.contains_key(candidate))
                .expect("free overload name");
            module.functions.insert(free, function);
            continue;
        }
        if module.functions.insert(name.clone(), function).is_some() {
            return Err(format!("duplicate method {name}"));
        }
    }
    Ok(())
}

/// 同一个运算符方法的两个重载收同一种右操作数时，`a op b` 不知道该调哪个：报错。
fn check_operator_overloads(module: &Module, errors: &mut Vec<String>) {
    for (name, function) in &module.functions {
        let Some((base, _)) = name.rsplit_once('#') else {
            continue;
        };
        let other = function.params.get(1).map(|(_, ty)| *ty);
        let earlier = std::iter::once(base.to_owned()).chain((2..).map(|k| format!("{base}#{k}")));
        for sibling in earlier.take_while(|sibling| sibling != name) {
            let Some(previous) = module.functions.get(&sibling) else {
                break;
            };
            let previous = previous.params.get(1).map(|(_, ty)| *ty);
            let base_of = |ty: Option<Type>| ty.map(|ty| ty.borrowable().map_or(ty, |(o, _)| o));
            if base_of(other) == base_of(previous) {
                let (line, column) = function.position;
                let method = called(base);
                let ty = other.map_or("nothing".to_owned(), |ty| type_text(ty, &module.structs));
                errors.push(format!(
                    "line {line}, column {column}: duplicate method {method}: two versions take {ty}; each version of an operator method must take a different type"
                ));
                break;
            }
        }
    }
}

/// 分支是不是字面量模式（要展开成 if 链）。不能和枚举变体混用；`_` 只能在最后；字面量不能重复。
fn literal_arms<T>(arms: &[(Arm, T)]) -> Result<bool, String> {
    let literal = arms.iter().any(|(arm, _)| matches!(arm, Arm::Values(_)));
    let mut seen = BTreeSet::new();
    for (index, (arm, _)) in arms.iter().enumerate() {
        match arm {
            Arm::Variant(_) if literal => {
                return Err("this match mixes enum variants and literal patterns".into())
            }
            Arm::Wildcard if index + 1 < arms.len() => {
                return Err("unreachable match arm after _".into())
            }
            Arm::Values(values) => {
                for value in values {
                    if !seen.insert(format!("{value:?}")) {
                        return Err(format!("duplicate match arm {value:?}"));
                    }
                }
            }
            _ => {}
        }
    }
    Ok(literal)
}

/// 字面量分支的条件：`subject == v1 or subject == v2 ...`。
fn literal_test(subject: &Expr, values: Vec<Expr>) -> Expr {
    values
        .into_iter()
        .map(|value| Expr::Binary("==".into(), Box::new(subject.clone()), Box::new(value)))
        .reduce(|a, b| Expr::Binary("||".into(), Box::new(a), Box::new(b)))
        .expect("a literal arm lists at least one value")
}

/// f 串里的 `{}`：Python 的 `"{}".format(x)` 常被这样抄过来。
const EMPTY_BRACES: &str = "an f\"...\" string has an empty {}; put the value inside the braces, as in f\"{x}\", or write {{}} for literal braces";

// f 串：`{name}` 读取变量或字段，`{{`/`}}` 输出字面大括号。
// ponytail: 花括号内只接受变量与字段路径；需要任意表达式时把插值下沉到代码生成。
fn literal(text: &str) -> Result<Expr, String> {
    let mut segments = Vec::new();
    let mut literal = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '{' if chars.peek() == Some(&'{') => {
                chars.next();
                literal.push('{');
            }
            '}' if chars.peek() == Some(&'}') => {
                chars.next();
                literal.push('}');
            }
            '{' => {
                if !literal.is_empty() {
                    segments.push(Expr::Text(std::mem::take(&mut literal)));
                }
                // 插值的内容：里面可以有字符串字面量（引号里的括号不算），以及成对的花括号。
                let mut inner = String::new();
                let mut depth = 0usize;
                let mut quoted: Option<char> = None;
                loop {
                    match chars.next() {
                        Some('\\') if quoted.is_some() => {
                            inner.push('\\');
                            if let Some(next) = chars.next() {
                                inner.push(next);
                            }
                        }
                        Some(c) if quoted.is_some_and(|quote| quote == c) => {
                            quoted = None;
                            inner.push(c);
                        }
                        Some(c) if quoted.is_some() => inner.push(c),
                        Some(c @ ('"' | '\'')) => {
                            quoted = Some(c);
                            inner.push(c);
                        }
                        Some('{') => {
                            depth += 1;
                            inner.push('{');
                        }
                        Some('}') if depth > 0 => {
                            depth -= 1;
                            inner.push('}');
                        }
                        Some('}') => break,
                        Some(c) => inner.push(c),
                        None => return Err(OPEN_BRACE.into()),
                    }
                }
                let path = inner.trim();
                if path.is_empty() {
                    return Err(EMPTY_BRACES.into());
                }
                // `{x:.2f}`：冒号后面是格式说明。只认括号外面的第一个冒号，切片
                // `{s[:n]}`、`{f(a[1:])}` 里的冒号属于表达式；字符串里的冒号也不算。
                let mut depth = 0i32;
                let mut quote: Option<char> = None;
                let split = path.char_indices().find(|&(_, c)| {
                    match (quote, c) {
                        (Some(q), c) if c == q => quote = None,
                        (Some(_), _) => {}
                        (None, '"' | '\'') => quote = Some(c),
                        (None, '(' | '[' | '{') => depth += 1,
                        (None, ')' | ']' | '}') => depth -= 1,
                        (None, ':') if depth == 0 => return true,
                        _ => {}
                    }
                    false
                });
                let (path, spec) = match split {
                    // 说明原样保留（同 Python）：`{n: d}` 里的空格是“正数前留空格”。
                    Some((at, _)) => (path[..at].trim(), Some(&path[at + 1..])),
                    None => (path, None),
                };
                if path.is_empty() {
                    return Err(EMPTY_BRACES.into());
                }
                let simple = path.split('.').all(|part| {
                    part.starts_with(|c: char| c.is_alphabetic() || c == '_')
                        && part.chars().all(|c| c.is_alphanumeric() || c == '_')
                });
                let value = if !simple {
                    // 由 Parser::literal 按表达式解析。
                    Expr::Call(path.into(), Vec::new())
                } else {
                    match path.split_once('.') {
                        Some((root, field)) => Expr::Field(root.into(), field.into()),
                        None => Expr::Variable(path.into()),
                    }
                };
                segments.push(match spec {
                    Some(spec) => Expr::Formatted(Box::new(value), spec.to_owned()),
                    None => value,
                });
            }
            '}' => {
                return Err(
                    "this f\"...\" string has a } without a {; write }} for a literal brace".into(),
                )
            }
            c => literal.push(c),
        }
    }
    if !literal.is_empty() || segments.is_empty() {
        segments.push(Expr::Text(literal));
    }
    // 没有插进任何值的 f 串就是普通的文字。
    if let [Expr::Text(text)] = segments.as_slice() {
        return Ok(Expr::Text(text.clone()));
    }
    Ok(Expr::Format(segments))
}

/// 顶层 `fn 名字` 的名字。
fn own_functions(tokens: &[Token]) -> BTreeSet<String> {
    let mut depth = 0;
    let mut names = BTreeSet::new();
    for pair in tokens.windows(2) {
        match pair {
            [Token::Indent, _] => depth += 1,
            [Token::Dedent, _] => depth -= 1,
            [Token::Word(word), Token::Word(name)] if depth == 0 && word == "fn" => {
                names.insert(name.clone());
            }
            _ => {}
        }
    }
    names
}

fn decorator(name: &str) -> String {
    crate::python::no_word(&format!("@{name}"))
        .unwrap_or_else(|| format!("unknown decorator @{name}; the only decorator is @wrapping"))
}

pub fn parse(source: &str) -> Result<Module, String> {
    let (tokens, lines, flat) = lex(source)?;
    let mentions = mentions(&tokens)
        .map(|(at, name)| (lines[at].0, name.clone()))
        .collect();
    let own = own_functions(&tokens);
    let mut p = Parser {
        tokens,
        lines,
        position: 0,
        type_names: BTreeMap::new(),
        imports: Vec::new(),
        result: Type::Unit,
        implicit: BTreeSet::new(),
        explicit: BTreeSet::new(),
        compound: BTreeSet::new(),
        flat,
        pending: Vec::new(),
        temps: 0,
        type_params: Vec::new(),
        owner_generics: Vec::new(),
        text: source.lines().map(str::to_owned).collect(),
        defaults: Vec::new(),
        constants: BTreeMap::new(),
        bounds: Vec::new(),
        suspects: Vec::new(),
        unprefixed: Vec::new(),
        mentions,
        own,
        loops: Vec::new(),
    };
    let result = (|| {
        let mut module = Module {
            structs: BTreeMap::new(),
            type_names: BTreeMap::new(),
            imports: Vec::new(),
            functions: BTreeMap::new(),
            constants: BTreeMap::new(),
            mentions: BTreeSet::new(),
            automatic: BTreeSet::new(),
            field_spots: BTreeMap::new(),
        };
        p.newlines();
        p.docstring(false);
        while p.peek().is_some() {
            if p.peek() == Some(&Token::Indent) {
                return Err(
                    "unexpected indent; top-level declarations start at the beginning of the line"
                        .into(),
                );
            }
            if p.keyword("use") {
                let mut path = p.word()?;
                while p.symbol('/') {
                    path.push('/');
                    path.push_str(&p.word()?);
                }
                if module.imports.contains(&path) {
                    return Err(format!("duplicate import {path}"));
                }
                module.imports.push(path);
                p.separator()?;
                continue;
            }
            // `import json, helpers`：Python 的写法。标准库模块等于 `use std/json`，别的等于 `use helpers`。
            if p.keyword("import") {
                loop {
                    let name = p.word()?;
                    if crate::python::module(&name).is_some() {
                        return Err(format!("missing module {name}"));
                    }
                    if p.peek() == Some(&Token::Symbol('.')) {
                        return Err(format!(
                            "import takes a module name; write use {name}/... for a module in a folder"
                        ));
                    }
                    if p.keyword("as") {
                        return Err(format!(
                            "a module keeps its own name; write import {name} and call its functions as {name}.f()"
                        ));
                    }
                    let path = if crate::project::std_module(&name) {
                        format!("std/{name}")
                    } else {
                        name
                    };
                    if !module.imports.contains(&path) {
                        module.imports.push(path);
                    }
                    if !p.symbol(',') {
                        break;
                    }
                }
                p.separator()?;
                continue;
            }
            // `from math import sqrt`：函数总是带着模块名调用。
            if p.keyword("from") {
                let name = p.word()?;
                if crate::python::module(&name).is_some() {
                    return Err(format!("missing module {name}"));
                }
                return Err(format!(
                    "from {name} import isn't supported; functions keep their module's name, such as {name}.f(), and standard library modules need no import"
                ));
            }
            // `@wrapping` 写在 fn 的上一行：这个函数里的算术局部关闭溢出检查。
            let mut wrapping = false;
            while p.symbol('@') {
                let name = p.type_name()?;
                if name != "wrapping" {
                    return Err(decorator(&name));
                }
                wrapping = true;
                p.separator()?;
            }
            let public = p.keyword("pub");
            let start = p.at();
            if wrapping && !matches!(p.peek(), Some(Token::Word(word)) if word == "fn") {
                return Err("@wrapping applies only to a fn declaration".into());
            }
            // `const LIMIT = 100`、`const NAME: string = "x"`：解析时就算出值。
            if p.keyword("const") {
                let name = p.word()?;
                if !constant_name(&name) {
                    return Err(format!(
                        "constant names are written in UPPER_CASE, such as {}",
                        name.to_uppercase()
                    ));
                }
                let annotation = if p.symbol(':') { Some(p.ty()?) } else { None };
                p.expect('=')?;
                let mut value = fold(&p.expr()?, &module.constants)?;
                p.check_prefixes(&module.constants.keys().cloned().collect());
                if let Some(ty) = annotation {
                    // `const RATE: f64 = 1`：同 `let`，整数存成小数。
                    if let (Type::Float, Expr::Int(n)) = (ty, &value) {
                        value = Expr::Float(*n as f64);
                    }
                    if ty != literal_type(&value) {
                        return Err(format!(
                            "type mismatch: constant {name} does not have the declared type"
                        ));
                    }
                }
                p.constants.insert(
                    name.clone(),
                    Constant {
                        public,
                        value: value.clone(),
                    },
                );
                if module.structs.contains_key(&name)
                    || module
                        .constants
                        .insert(name.clone(), Constant { public, value })
                        .is_some()
                {
                    return Err(format!("duplicate declaration {name}"));
                }
                p.separator()?;
                continue;
            }
            // `interface Shape:` 下面每行一个方法签名（没有函数体）。有这些方法的类型自动满足它，
            // 不用声明；接口既能约束类型参数（`fn total[T: Shape]`），也能当类型存放不同的值。
            if p.keyword("interface") {
                let name = p.word()?;
                if !name.starts_with(char::is_uppercase) {
                    return Err(
                        "interface names must start with an uppercase letter, such as Shape".into(),
                    );
                }
                if p.peek() == Some(&Token::Symbol('[')) {
                    return Err(format!("interface {name} cannot have type parameters yet"));
                }
                p.colon("interface")?;
                if p.peek() != Some(&Token::Newline) {
                    return Err(format!("interface {name} lists its methods on indented lines, such as fn area(&self) -> f64"));
                }
                p.take();
                p.indent("interface")?;
                p.docstring(false);
                let mut methods = Vec::new();
                loop {
                    if matches!(p.peek(), Some(Token::Dedent) | None) {
                        p.take();
                        break;
                    }
                    let at = p.at();
                    if !p.keyword("fn") {
                        return Err(format!("interface {name} contains only method signatures, such as fn area(&self) -> f64"));
                    }
                    let method = p.word()?;
                    let (params, result, error) = p.signature(Some(&name))?;
                    p.take_defaults(params.len());
                    match params.first() {
                        Some((first, Type::RecordRef(_, _))) if first == "self" => {}
                        _ => {
                            return Err(format!(
                                "interface method {name}.{method} takes &self or &mut self first"
                            ))
                        }
                    }
                    if p.symbol(':') {
                        return Err(format!(
                            "interface method {name}.{method} has no body; the types that have this method provide it"
                        ));
                    }
                    methods.push((
                        format!("{name}.{method}"),
                        Function {
                            public,
                            params,
                            result,
                            error,
                            body: Vec::new(),
                            position: at,
                            builtin: false,
                            generics: Vec::new(),
                            external: false,
                            wrapping: false,
                            defaults: Vec::new(),
                            dispatch: true,
                            bounds: Vec::new(),
                        },
                    ));
                    p.separator()?;
                }
                if methods.is_empty() {
                    return Err(format!("interface {name} needs at least one method"));
                }
                if module.functions.contains_key(&name)
                    || module.constants.contains_key(&name)
                    || module
                        .structs
                        .insert(
                            name.clone(),
                            Struct {
                                public,
                                fields: Vec::new(),
                                variants: Vec::new(),
                                generics: Vec::new(),
                                handle: None,
                                interface: true,
                                defaults: Vec::new(),
                            },
                        )
                        .is_some()
                {
                    return Err(format!("duplicate declaration {name}"));
                }
                add_methods(&mut module, methods)?;
                continue;
            }
            if p.keyword("struct") {
                let name = p.word()?;
                if matches!(name.as_str(), "string" | "i64" | "f64" | "bool") {
                    return Err(format!("reserved type name {name}"));
                }
                if !name.starts_with(char::is_uppercase) {
                    return Err("struct names must start with an uppercase letter".into());
                }
                // `struct Pair[A, B]:`：字段和方法里可以用 A、B。
                let generics = p.generics()?;
                p.type_params = generics.clone();
                p.owner_generics = generics.clone();
                if p.peek() == Some(&Token::Symbol('(')) {
                    return Err(format!(
                        "a struct has no base class; write struct {name}: with one field per line, such as x: i64"
                    ));
                }
                p.colon("struct")?;
                let mut fields = Vec::new();
                let mut defaults = Vec::new();
                let mut names = BTreeSet::new();
                let mut methods = Vec::new();
                let block = p.peek() == Some(&Token::Newline);
                if block {
                    p.take();
                    p.indent("struct")?;
                    p.docstring(false);
                }
                loop {
                    if block && matches!(p.peek(), Some(Token::Dedent) | None) {
                        p.take();
                        break;
                    }
                    if p.keyword("pass") {
                        if !block {
                            break;
                        }
                        p.separator()?;
                        continue;
                    }
                    if block && p.method_start() {
                        methods.push(p.method(&name, &module.imports.clone())?);
                        p.separator()?;
                        continue;
                    }
                    if p.symbol('@') {
                        return Err(decorator(&p.type_name()?));
                    }
                    p.foreign(true)?;
                    let spot = p.at();
                    let field = p.word()?;
                    if !names.insert(field.clone()) {
                        return Err(format!("duplicate field {name}.{field}"));
                    }
                    module.field_spots.insert(format!("{name}.{field}"), spot);
                    p.expect(':')?;
                    let ty = p.ty()?;
                    if ty.is_reference() {
                        return Err("borrow escape: structs cannot store references".into());
                    }
                    if matches!(ty, Type::ArrayInt(_)) {
                        return Err("arrays are only supported as local values".into());
                    }
                    // `retries: i64 = 3`：默认值，之后的字段也都要有（同 Python 的 dataclass）。
                    let position = p.at();
                    if p.symbol('=') {
                        let value = default_value(&p.expr()?, &p.constants)?;
                        defaults.resize(fields.len(), None);
                        defaults.push(Some((value, position)));
                    } else if !defaults.is_empty() {
                        return Err(format!(
                            "field {field} needs a default value because an earlier field has one"
                        ));
                    }
                    fields.push((field, ty));
                    if !block {
                        break;
                    }
                    p.separator()?;
                }
                if module.functions.contains_key(&name)
                    || module.constants.contains_key(&name)
                    || module
                        .structs
                        .insert(
                            name.clone(),
                            Struct {
                                public,
                                fields,
                                variants: Vec::new(),
                                generics,
                                handle: None,
                                interface: false,
                                defaults,
                            },
                        )
                        .is_some()
                {
                    return Err(format!("duplicate declaration {name}"));
                }
                add_methods(&mut module, methods)?;
                p.type_params.clear();
                p.owner_generics.clear();
                p.separator()?;
                continue;
            }
            if p.keyword("enum") {
                let name = p.word()?;
                if matches!(name.as_str(), "string" | "i64" | "f64" | "bool") {
                    return Err(format!("reserved type name {name}"));
                }
                if !name.starts_with(char::is_uppercase) {
                    return Err("enum names must start with an uppercase letter".into());
                }
                let generics = p.generics()?;
                p.type_params = generics.clone();
                p.owner_generics = generics.clone();
                p.colon("enum")?;
                if p.keyword("pass") {
                    return Err(format!("expected at least one variant in enum {name}"));
                }
                if p.peek() != Some(&Token::Newline) {
                    return Err(format!(
                        "expected the variants of enum {name} on the following lines, indented"
                    ));
                }
                p.take();
                p.indent("enum")?;
                p.docstring(false);
                let mut fields = vec![("$tag".to_owned(), Type::Int)];
                let mut variants: Vec<(String, usize, usize)> = Vec::new();
                let mut methods = Vec::new();
                while !p.symbol_dedent() {
                    if p.peek().is_none() {
                        break;
                    }
                    if p.method_start() {
                        methods.push(p.method(&name, &module.imports.clone())?);
                        p.separator()?;
                        continue;
                    }
                    let variant = p.word()?;
                    if !variant.starts_with(char::is_uppercase) {
                        return Err("enum variant names must start with an uppercase letter".into());
                    }
                    if variants.iter().any(|(other, _, _)| *other == variant) {
                        return Err(format!("duplicate variant {name}.{variant}"));
                    }
                    let first = fields.len();
                    if p.symbol('(') && !p.symbol(')') {
                        let mut names = BTreeSet::new();
                        loop {
                            let spot = p.at();
                            let field = p.word()?;
                            if !names.insert(field.clone()) {
                                return Err(format!("duplicate field {variant}.{field}"));
                            }
                            let place = format!("{name}.{variant}${field}");
                            module.field_spots.insert(place, spot);
                            p.expect(':')?;
                            let ty = p.ty()?;
                            if ty.is_reference() {
                                return Err("borrow escape: enums cannot store references".into());
                            }
                            if matches!(ty, Type::ArrayInt(_)) {
                                return Err("arrays are only supported as local values".into());
                            }
                            fields.push((format!("{variant}${field}"), ty));
                            if p.symbol(')') {
                                break;
                            }
                            p.expect(',')?;
                        }
                    }
                    if p.peek() == Some(&Token::Symbol('=')) {
                        return Err(format!(
                            "a variant has no number of its own; write {variant} alone, and give each variant a value with match"
                        ));
                    }
                    variants.push((variant, first, fields.len() - first));
                    p.separator()?;
                }
                if variants.is_empty() {
                    return Err(format!("expected at least one variant in enum {name}"));
                }
                if module.functions.contains_key(&name)
                    || module.constants.contains_key(&name)
                    || module
                        .structs
                        .insert(
                            name.clone(),
                            Struct {
                                public,
                                fields,
                                variants,
                                generics,
                                handle: None,
                                interface: false,
                                defaults: Vec::new(),
                            },
                        )
                        .is_some()
                {
                    return Err(format!("duplicate declaration {name}"));
                }
                add_methods(&mut module, methods)?;
                p.type_params.clear();
                p.owner_generics.clear();
                p.separator()?;
                continue;
            }
            // `extern type Db: "sqlite3", close = sqlite3_close`：C 句柄类型，唯一的字段存指针。
            if p.peek() == Some(&Token::Word("extern".into()))
                && p.tokens.get(p.position + 1) == Some(&Token::Word("type".into()))
            {
                p.take();
                p.take();
                let name = p.word()?;
                if !name.starts_with(char::is_uppercase) {
                    return Err(format!(
                        "C handle type names start with an uppercase letter, such as extern type Db: \"sqlite3\", not {name}"
                    ));
                }
                p.expect(':')?;
                let c_type = match p.take() {
                    Some(Token::Text(text))
                        if !text.trim().is_empty()
                            && text
                                .chars()
                                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == ' ') =>
                    {
                        text.trim().to_owned()
                    }
                    _ => {
                        return Err(
                            "expected the C type in quotes, such as extern type Db: \"sqlite3\" for sqlite3 *"
                                .into(),
                        )
                    }
                };
                let close = if p.symbol(',') {
                    if p.word()? != "close" {
                        return Err(
                            "expected close = function after the C type, such as extern type Db: \"sqlite3\", close = sqlite3_close"
                                .into(),
                        );
                    }
                    p.expect('=')?;
                    Some(p.word()?)
                } else {
                    None
                };
                if module.functions.contains_key(&name)
                    || module.constants.contains_key(&name)
                    || module
                        .structs
                        .insert(
                            name.clone(),
                            Struct {
                                public,
                                fields: vec![("$handle".into(), Type::Int)],
                                variants: Vec::new(),
                                generics: Vec::new(),
                                handle: Some(Handle { c_type, close }),
                                interface: false,
                                defaults: Vec::new(),
                            },
                        )
                        .is_some()
                {
                    return Err(format!("duplicate declaration {name}"));
                }
                p.separator()?;
                continue;
            }
            let (name, function) = if p.keyword("extern") {
                p.external(public, start)?
            } else if p.keyword("fn") {
                let imports = module.imports.clone();
                let (name, mut function) = p.function(public, start, &imports, None)?;
                function.wrapping = wrapping;
                p.suspects.clear();
                (name, function)
            } else {
                return Err(p.stray());
            };
            if module.structs.contains_key(&name) {
                return Err(format!("duplicate declaration {name}"));
            }
            if module.functions.insert(name.clone(), function).is_some() {
                return Err(format!("duplicate function {name}"));
            }
            p.separator()?;
        }
        module.type_names = std::mem::take(&mut p.type_names);
        module.mentions = std::mem::take(&mut p.mentions);
        Ok(module)
    })();
    let module = result.map_err(|error: String| {
        let (line, column) = p.at();
        format!("line {line}, column {column}: {error}")
    })?;
    if p.unprefixed.is_empty() {
        Ok(module)
    } else {
        Err(p.unprefixed.join(&DIAGNOSTIC_SEPARATOR.to_string()))
    }
}

/// 给一次失败里的每条诊断加上文件路径（或模块名）。
pub fn located(path: impl std::fmt::Display, error: &str) -> String {
    error
        .split(DIAGNOSTIC_SEPARATOR)
        .map(|one| format!("{path}: {one}"))
        .collect::<Vec<_>>()
        .join(&DIAGNOSTIC_SEPARATOR.to_string())
}

// Stable, path-free checked IR for module cache validation.
pub fn encode(module: &Module) -> Vec<u8> {
    let declarations: Vec<_> = module
        .structs
        .iter()
        .map(|(name, structure)| {
            (
                name,
                structure.public,
                &structure.fields,
                &structure.variants,
                &structure.generics,
                structure
                    .defaults
                    .iter()
                    .map(|default| default.as_ref().map(|(value, _)| value))
                    .collect::<Vec<_>>(),
            )
        })
        .collect();
    let constants: Vec<_> = module
        .constants
        .iter()
        .map(|(name, constant)| (name, constant.public, &constant.value))
        .collect();
    format!(
        "ZAM-IR-55\n{declarations:?}\n{constants:?}\n{:?}\n{:?}\n{:?}\n",
        module.type_names, module.imports, module.functions
    )
    .into_bytes()
}

#[derive(Clone)]
struct Binding {
    ty: Type,
    mutable: bool,
    live: bool,
    // 借来的局部变量和循环变量指着哪里：`for row in grid` 的 `row` 是 `grid.[]`，字典的键是
    // `d.$key`。别的变量是 None。
    origin: Option<String>,
}
/// 循环或借用正在用的位置，从这里到循环或代码块结束。
#[derive(Clone)]
struct Held {
    place: String,
    kind: Hold,
}
#[derive(Clone, Copy, PartialEq)]
enum Hold {
    /// 这个位置上的值不能换掉、增删或移走；它里面的元素和字段另算。
    Shared,
    /// `for x in &mut xs`：借走期间别处什么也不能改。
    Exclusive,
    /// 循环变量是元素的一份副本（见 `own_items`）：元素可以整个换掉，但不能就地改它的一部分，
    /// 因为 Python 里循环变量会跟着变，副本不会。
    Copied,
}
impl Held {
    /// 改写 `place`（`replaces`：整个换成新值，而不是就地改）会不会碰到正在用的东西。
    fn stops(&self, place: &str, replaces: bool) -> bool {
        let (held, place): (Vec<&str>, Vec<&str>) =
            (self.place.split('.').collect(), place.split('.').collect());
        if held.iter().zip(&place).any(|(a, b)| a != b) {
            return false;
        }
        match self.kind {
            Hold::Shared => place.len() <= held.len(),
            Hold::Exclusive => true,
            Hold::Copied => place.len() > held.len() || place.len() == held.len() && !replaces,
        }
    }
}
/// 字典的键在路径里的写法：`for k in d` 的 `k` 指着 `d.$key`。
const KEY: &str = "$key";
/// 只用来复制出循环变量的隐藏元素（见 `own_items`）。
const EACH: &str = "$each_";
const OWN: &str = "$own_";
pub fn record_id(name: &str) -> u64 {
    RECORD_IDS.with_borrow_mut(|known| {
        if let Some(id) = known.ids.get(name) {
            return *id;
        }
        let id = u64::from_str_radix(&crate::project::hash(&[name.as_bytes()])[..16], 16).unwrap();
        known.ids.insert(name.to_owned(), id);
        known.names.insert(id, name.to_owned());
        id
    })
}

/// 本线程算过的结构体编号，两个方向都记。编号是名字的 SHA-256，检查器几乎每个表达式都要按
/// 编号找结构体，不记住的话每次都要把整张表的名字重新哈希一遍。
#[derive(Default)]
struct RecordIds {
    ids: std::collections::HashMap<String, u64>,
    names: std::collections::HashMap<u64, String>,
}

thread_local! {
    static RECORD_IDS: std::cell::RefCell<RecordIds> = Default::default();
}

/// 要取下标的不是列表或字典；`path` 以 `STEP` 结尾时，它自己就是下标取出来的。
fn not_indexable(path: &str) -> String {
    let again = match path.ends_with(DOT_STEP) {
        true => ", so it cannot be indexed again",
        false => "",
    };
    format!("type mismatch: {path} is not a list or map{again}")
}
/// 列表元素、字典值的类型。
pub fn item_type(ty: Type) -> Option<Type> {
    match ty.container()? {
        Type::Map(_, SET) => None,
        Type::List(elem) | Type::Map(_, elem) => Some(elem.ty()),
        _ => None,
    }
}
pub fn field_path(
    structs: &BTreeMap<String, Struct>,
    mut ty: Type,
    path: &str,
) -> Result<(Vec<usize>, Type), String> {
    // 借用的结构体按它指向的结构体取字段。
    if let Type::RecordRef(id, _) = ty {
        ty = Type::Record(id);
    }
    let mut indices = Vec::new();
    for field in path.split('.') {
        if field == STEP {
            ty = item_type(ty).ok_or("this value is not a list or map, so it cannot be indexed")?;
            continue;
        }
        let (owner, structure) = structs
            .iter()
            .find(|(name, _)| ty == Type::Record(record_id(name)))
            .ok_or_else(|| {
                let kind = kind_of(ty);
                let hint = match kind {
                    "dict" => Some(format!("write the key in brackets, such as d[\"{field}\"]")),
                    _ if field == "len" => Some("write len(x)".into()),
                    kind => crate::python::method(kind, "x", field),
                };
                format!(
                    "type mismatch: {} has no field {field}; {}",
                    type_text(ty, structs),
                    hint.unwrap_or_else(|| "only structs have fields".into())
                )
            })?;
        let (index, (_, field_ty)) = structure
            .fields
            .iter()
            .enumerate()
            .find(|(_, (name, _))| name == field)
            .ok_or_else(|| unknown_field(structure, &type_text(ty, structs), owner, field))?;
        indices.push(index);
        ty = *field_ty;
    }
    Ok((indices, ty))
}

struct Checker<'a> {
    structs: &'a BTreeMap<String, Struct>,
    functions: &'a BTreeMap<String, Function>,
    locals: BTreeMap<String, Binding>,
    loops: Vec<(BTreeMap<String, Binding>, Expr)>,
    position: SourcePosition,
    // 当前函数的错误类型（`-> T!E` 的 E）；`?`/`fail` 依赖它。
    error: Option<Type>,
    // 当前函数的成功类型；`catch` 的代码块按它检查 return。
    result: Type,
    // 循环正在走、局部变量正借着的位置：这期间不能换掉、增删或移走它们。
    frozen: Vec<Held>,
    // 当前函数所在的模块：调用别的模块的方法要求它是 pub。
    module: &'a str,
    // 正在检查单独成句的 `f() catch e:`：调用的值没人用，catch 块处理完可以接着往下走。
    discarded: bool,
    // 检查期间被写过的根（赋值、可变借用、改容器都经过 `thawed`）：闭包据此分出哪些捕获要可变借用。
    written: std::cell::RefCell<BTreeSet<String>>,
    // 绑定到名字上的闭包（`fn helper(...):`、`let f = fn(...): ...`）：它用到的外层变量与是否写它们。
    // 每次调用或转传闭包时，这些变量在那条语句里被借用。
    closures: BTreeMap<String, Vec<(String, bool)>>,
    // 正在检查泛型函数的副本：`copy(v)` 对 i64、f64、bool 也成立（T 可能是任何类型）。
    generic: bool,
    // 块内声明的每个局部量的类型（`block` 退出时会从 `locals` 删掉它们，这里留一份）。
    // 编辑器（`local_type`）靠它拿到光标处变量的类型。
    declared: BTreeMap<String, Type>,
    // 外层 catch 块的错误变量名：嵌套的 `catch e:` 可以遮住它们（普通局部变量不能被遮住）。
    caught: Vec<String>,
    // 正在检查 `json.to_json[T]`/`from_json[T]`/`shape[T]` 合成的函数体：它替调用者读写 T 的
    // 字段，不受私有字段限制；能不能为 T 合成由 `derive_json` 按 T 的所有者决定。
    derived: bool,
    links: Links,
    // 已经由 `sharing::share` 加上复制的名字，和这一遍新发现要加的。
    shared: std::rc::Rc<crate::sharing::Names>,
    reused: std::rc::Rc<std::cell::RefCell<BTreeSet<String>>>,
    // 这一遍看到的、`narrow` 要知道的事。
    facts: std::rc::Rc<std::cell::RefCell<Facts>>,
}
impl<'a> Checker<'a> {
    /// `name` 移走之后还要用，或者正借着就要移走。改不了的值记下来，先当它还在：检查完由
    /// `sharing::share` 补上复制，再检查一遍。返回 false 时照常报错。
    fn reuse(&self, name: &str) -> bool {
        let known = self.locals.get(name);
        let fixed = known.is_some_and(|binding| {
            !copied(binding.ty)
                && matches!(binding.ty, Type::Owned | Type::Record(_))
                && immutable(binding.ty, self.structs)
        });
        let again = fixed && self.shared.get(name) != Some(&true);
        if again {
            self.reused.borrow_mut().insert(name.to_owned());
        }
        again
    }
    /// 条件里直接写着的 Option（`if name:`）记下来：条件为真时它不是 None。
    fn tested(&self, condition: &Expr) {
        match condition {
            Expr::Unary('!', inner) => self.tested(inner),
            Expr::Unary('b', inner) => match written_place(inner) {
                Some(path) => {
                    let ty = crate::desugar::Scope::owned_type(self, inner);
                    if ty.and_then(option_inner).is_some() {
                        let at = (self.position, path);
                        self.facts.borrow_mut().tested.insert(at);
                    }
                }
                None => self.tested(inner),
            },
            Expr::Binary(op, left, right) if op == "&&" || op == "||" => {
                self.tested(left);
                self.tested(right);
            }
            _ => {}
        }
    }
    /// 给 Option 变量或字段赋的值不是 None 时记下来。`at` 是这条语句的位置。
    fn filled(&self, at: SourcePosition, path: &str, value: &Expr, ty: Type) {
        fn some(checker: &Checker, value: &Expr, ty: Type) -> bool {
            if let Expr::If(_, yes, no) = value {
                return some(checker, yes, ty) && some(checker, no, ty);
            }
            whole(checker, value, ty).is_some()
                || auto_some(value, || checker.ty(value).ok(), ty).is_some()
        }
        // 嵌套的 Option 是 Zamak 自己的写法，不自动拆开。
        let Some(inner) = option_inner(ty) else {
            return;
        };
        let at = (at, written(path));
        let mut facts = self.facts.borrow_mut();
        match option_inner(inner).is_none() && some(self, value, ty) {
            true => facts.filled.insert(at),
            false => facts.emptied.insert(at),
        };
    }
    /// `ty` 的方法的参数类型（不含 self），交给 `each`。
    fn arguments(
        &self,
        ty: Type,
        method: &str,
        each: &dyn Fn(&[Type]) -> Option<String>,
    ) -> Option<String> {
        let ty = ty.borrowable().map_or(ty, |(owned, _)| owned);
        if is_string(ty) {
            return each(&[]);
        }
        if ty.container().is_some() {
            return each(&method_signature(ty, method)?.1);
        }
        let owner = self
            .structs
            .keys()
            .find(|name| ty == Type::Record(record_id(name)))?;
        let function = self.functions.get(&format!("{owner}.{method}"))?;
        let params: Vec<Type> = function.params.iter().skip(1).map(|(_, ty)| *ty).collect();
        each(&params)
    }
    /// 出错的那条语句里，有没有哪个 Option 还没判断就当里面的值用了：那才是要改的地方。
    fn unchecked(&self, body: &Block) -> Option<String> {
        // 一条语句可能改写成了几条，位置都相同。
        fn find(body: &Block, at: SourcePosition, out: &mut Vec<Instruction>) {
            for (instruction, position) in body {
                match instruction {
                    Instruction::If(_, yes, no) => {
                        find(yes, at, out);
                        find(no, at, out);
                    }
                    Instruction::While(_, body)
                    | Instruction::For(.., body)
                    | Instruction::Each(.., body) => find(body, at, out),
                    Instruction::Match(_, arms) => {
                        arms.iter().for_each(|(_, body)| find(body, at, out));
                    }
                    _ => {}
                }
                if *position != at {
                    continue;
                }
                out.push(match instruction {
                    Instruction::If(value, ..)
                    | Instruction::While(value, _)
                    | Instruction::Match(value, _) => Instruction::Call(value.clone()),
                    Instruction::For(_, start, end, _) => {
                        let (start, end) = (Box::new(start.clone()), Box::new(end.clone()));
                        Instruction::Call(Expr::Binary("-".into(), start, end))
                    }
                    // `for x in v:`：同在 v 上调用方法。
                    Instruction::Each(_, _, path, ..) => {
                        Instruction::Call(Expr::Method(path.clone(), "$each".into(), Vec::new()))
                    }
                    other => other.clone(),
                });
            }
        }
        let mut statements = Vec::new();
        find(body, self.position, &mut statements);
        statements
            .into_iter()
            .find_map(|statement| self.unchecked_in(statement))
    }
    fn unchecked_in(&self, mut statement: Instruction) -> Option<String> {
        use crate::desugar::Scope;
        let report = |path: Option<&str>| maybe_none(path.map(written));
        let owned = |ty: Type| ty.borrowable().map_or(ty, |(owned, _)| owned);
        let option = |ty: Option<Type>| ty.map(owned).and_then(option_inner);
        // `v` 自己，或者 `v.name.first` 里前面的某一段。
        let place = |path: &str, last: bool| {
            let ends = path.match_indices('.').map(|(at, _)| at);
            let ends = ends.chain(last.then_some(path.len()));
            let bare = |end: usize| !path[end..].starts_with(&format!(".{PAYLOAD}"));
            let mut ends = ends.filter(|end| bare(*end));
            ends.find(|end| option(self.place_type(&path[..*end])).is_some())
                .map(|end| report(Some(&path[..end])))
        };
        let held = |value: &Expr| match value {
            Expr::Variable(path) | Expr::Borrow(path, _) => place(path, true),
            Expr::Field(root, field) => place(&format!("{root}.{field}"), true),
            _ => option(self.owned_type(value)).map(|_| report(None)),
        };
        // 要 T 的位置给了 `Option[T]`。
        let given = |value: &Expr, expected: Type| {
            let inner = option(self.owned_type(value))?;
            (inner == owned(expected)).then(|| held(value))?
        };
        // 没有参数类型（字符串方法）时，任何 Option 都不对。
        let each = |args: &[Expr], params: &[Type]| {
            if params.is_empty() {
                return args.iter().find_map(held);
            }
            let mut pairs = args.iter().zip(params);
            pairs.find_map(|(arg, ty)| given(arg, *ty))
        };
        let known = [
            "is_some",
            "is_none",
            "unwrap",
            "unwrap_or",
            "$is_some",
            "$is_none",
            "copy",
        ];
        let expected = match &statement {
            Instruction::Return(Some(value)) => Some((value, self.result)),
            Instruction::Let(_, _, Some(ty), value) => Some((value, *ty)),
            Instruction::Assign(path, value) | Instruction::Rebind(path, value) => {
                self.place_type(path).map(|ty| (value, ty))
            }
            Instruction::AssignField(root, field, value) => self
                .place_type(&format!("{root}.{field}"))
                .map(|ty| (value, ty)),
            Instruction::AssignIndex(path, _, value) => {
                self.element_type(path, "").map(|ty| (value, ty))
            }
            _ => None,
        };
        if let Some(found) = expected.and_then(|(value, ty)| given(value, ty)) {
            return Some(found);
        }
        let mut visit = |expr: &mut Expr| {
            let found = match &*expr {
                Expr::Binary(op, left, right) if op == "in" || op == "not in" => held(right)
                    .or_else(|| {
                        given(
                            left,
                            match self.owned_type(right)? {
                                Type::List(item) | Type::Map(item, _) => item.ty(),
                                _ => Type::Owned,
                            },
                        )
                    }),
                Expr::Binary(op, left, right)
                    if !matches!(op.as_str(), "&&" | "||" | "==" | "!=") =>
                {
                    held(left).or_else(|| held(right))
                }
                Expr::Unary('-' | '~', value) | Expr::ByteLen(value) | Expr::CharLen(value) => {
                    held(value)
                }
                Expr::Field(root, field) => place(&format!("{root}.{field}"), false),
                Expr::Index(path, index)
                | Expr::IndexField(path, index, _)
                | Expr::BorrowIndex(path, index, _, _) => place(path, true).or_else(|| held(index)),
                // `[1, v]`
                Expr::Array(items) if items.iter().any(|item| held(item).is_none()) => {
                    items.iter().find_map(held)
                }
                Expr::Method(path, method, args) => {
                    let ty = self.place_type(path);
                    place(path, !known.contains(&method.as_str()))
                        .or_else(|| self.arguments(ty?, method, &|params| each(args, params)))
                }
                Expr::Chain(value, method, args) => {
                    let ty = self.owned_type(value);
                    held(value)
                        .filter(|_| !known.contains(&method.as_str()))
                        .or_else(|| self.arguments(ty?, method, &|params| each(args, params)))
                }
                Expr::Apply(path, args) => match self.place_type(path) {
                    Some(Type::Func(id) | Type::FuncRef(id)) => each(args, &func_sig(id).0),
                    _ => None,
                },
                // `f"{v:>5}"`：Python 里 None 不能带格式。
                Expr::Formatted(value, _) => held(value),
                Expr::Call(name, args) => self.functions.get(name).and_then(|function| {
                    // `int(v)`、`s.find(v)`：内建函数的参数不会是 Option。
                    let plain = |ty: Type| matches!(ty, Type::Int | Type::Float | Type::Shared);
                    let mut pairs = args.iter().zip(&function.params);
                    pairs.find_map(|(arg, (_, ty))| match function.builtin && plain(*ty) {
                        true => held(arg),
                        false => given(arg, *ty),
                    })
                }),
                Expr::Record(name, fields) => self.structs.get(name).and_then(|declared| {
                    fields.iter().find_map(|(field, value)| {
                        let (_, ty) = declared.fields.iter().find(|(name, _)| name == field)?;
                        given(value, *ty)
                    })
                }),
                _ => None,
            };
            found.map_or(Ok(()), Err)
        };
        let found = visit_instruction_mut(&mut statement, &mut visit).err()?;
        // 匿名函数体里的语句会加上自己的位置，外面还要再加一次。
        Some(found[found.find("type mismatch")?..].to_owned())
    }
    /// 就地改 `place` 上的值、独占借用它或移走它之前调用。
    fn thawed(&self, place: &str) -> Result<(), String> {
        self.write(place, false)
    }
    /// 移走变量的值。
    fn take(&mut self, name: &str) -> Result<(), String> {
        self.thawed(name)
            .or_else(|error| self.reuse(name).then_some(()).ok_or(error))?;
        self.locals.get_mut(name).expect("bound").live = false;
        Ok(())
    }
    /// 改 `place` 之前调用：没有循环或借用正在用它。`replaces` 是整个换成新值。
    fn write(&self, place: &str, replaces: bool) -> Result<(), String> {
        let root = place.split('.').next().unwrap_or(place);
        self.written.borrow_mut().insert(root.to_owned());
        match self.frozen.iter().find(|held| held.stops(place, replaces)) {
            Some(held) if held.kind == Hold::Copied => Err(format!(
                "borrow conflict: this loop replaces elements of {root}, so its loop variable is a copy, and changing part of an element would not show in it"
            )),
            Some(_) => Err(format!(
                "borrow conflict: {root} is borrowed by an enclosing for loop or a borrowed local such as let x = &{root}[i]"
            )),
            None => Ok(()),
        }
    }
    /// 路径换成它借自的位置：`row` 借自 `grid[0]` 时，`row.[]` 是 `grid.[].[]`。
    fn origin(&self, path: &str) -> String {
        let (root, rest) = path.split_at(path.find('.').unwrap_or(path.len()));
        match self
            .locals
            .get(root)
            .and_then(|binding| binding.origin.as_ref())
        {
            Some(place) => format!("{place}{rest}"),
            None => path.to_owned(),
        }
    }
    fn hold(&mut self, place: String, kind: Hold) {
        self.frozen.push(Held { place, kind });
    }
    /// `root` 和它借自的变量，在这条语句里已经借出去的方式。
    fn lent(&self, loans: &BTreeMap<String, Type>, root: &str) -> Option<Type> {
        let origin = self.origin(root);
        let source = origin.split('.').next().unwrap_or(root);
        let found = [loans.get(root), loans.get(source)];
        match found.contains(&Some(&Type::Mutable)) {
            true => Some(Type::Mutable),
            false => found.into_iter().flatten().next().copied(),
        }
    }
    /// 在这条语句里借出 `root`；它是借来的时候，连同它借自的变量。
    fn lend(&self, loans: &mut BTreeMap<String, Type>, root: &str, mutable: bool) {
        let origin = self.origin(root);
        for name in [root, origin.split('.').next().unwrap_or(root)] {
            match mutable {
                true => loans.insert(name.to_owned(), Type::Mutable),
                false => Some(*loans.entry(name.to_owned()).or_insert(Type::Shared)),
            };
        }
    }
    /// `d[k] = v` 会不会加进新的键：`k` 是正在走 `d` 的循环自己的键时，一定已经在里面。
    fn own_key(&self, path: &str, index: &Expr) -> bool {
        let key = format!("{path}.{KEY}");
        let named = |expr: &Expr, place: &str| match expr {
            Expr::Variable(name) | Expr::Borrow(name, false) => self
                .locals
                .get(name)
                .is_some_and(|binding| binding.origin.as_deref() == Some(place)),
            _ => false,
        };
        match index_steps(path, index).1 {
            Expr::Tuple(items) => items
                .iter()
                .enumerate()
                .all(|(at, item)| named(item, &format!("{key}.{at}"))),
            index => named(index, &key),
        }
    }
    /// 局部变量或字段路径的根名与类型；根必须仍然有效。
    /// `f"{x:.2f}"` 的格式说明：数字可以写类型字母、符号、千位分隔与精度，其余类型只能写对齐与宽度。
    /// 返回值的类型（只用来判断哪些说明合法）。
    fn format_type(&self, inner: &Expr, spec: &str) -> Result<Type, String> {
        let ty = self.value_type(inner)?;
        // None 不能带格式，同 Python；数字和字符串的对齐也不同，要先知道是哪种。
        if option_inner(ty).is_some() {
            return Err(maybe_none(None));
        }
        spec::check(spec, ty)?;
        Ok(ty)
    }
    fn place(&self, path: &str) -> Result<(String, Type), String> {
        let (root, field) = path
            .split_once('.')
            .map_or((path, None), |(root, field)| (root, Some(field)));
        let binding = self.binding(root)?;
        let ty = match field {
            Some(field) => self.field(binding.ty, field)?,
            None => binding.ty,
        };
        Ok((root.to_owned(), ty))
    }
    /// `field_path` 再加上私有字段的检查：读、写、借用字段都经过这里。
    fn field(&self, ty: Type, path: &str) -> Result<Type, String> {
        let found = field_path(self.structs, ty, path)?.1;
        self.private_field(ty, path)?;
        Ok(found)
    }
    /// 名字以 `_` 开头的字段只属于定义这个结构体的模块（Python 的约定，Zamak 强制执行）：
    /// 别的模块不能读、写、借用它。`ui.Label._id` 存着 C 指针，`datetime.Date._days` 保证日期合法。
    fn private_field(&self, mut ty: Type, path: &str) -> Result<(), String> {
        if self.derived {
            return Ok(());
        }
        for field in path.split('.') {
            if let Type::RecordRef(id, _) = ty {
                ty = Type::Record(id);
            }
            if field == STEP {
                let Some(item) = item_type(ty) else {
                    return Ok(());
                };
                ty = item;
                continue;
            }
            let Some((name, structure)) = self
                .structs
                .iter()
                .find(|(name, _)| ty == Type::Record(record_id(name)))
            else {
                return Ok(());
            };
            let Some((_, field_ty)) = structure.fields.iter().find(|(n, _)| n == field) else {
                return Ok(());
            };
            let owner = struct_module(name);
            if field.starts_with('_') && owner != self.module {
                return Err(format!(
                    "{}.{field} is private to {owner}",
                    record_text(record_id(name), self.structs)
                ));
            }
            ty = *field_ty;
        }
        Ok(())
    }
    /// 这个结构体在当前模块里是不是封住的：有私有字段，而且定义在别的模块。封住的结构体在
    /// 这里不能用字面量构造，字段也都只读（同 Python 不可变的 date）；否则缓存的 `_days`
    /// 会因为 `d.year = 2027` 过期，`d.month = 13` 也能造出非法日期。
    fn foreign_sealed(&self, name: &str, declaration: &Struct) -> bool {
        struct_module(name) != self.module
            && declaration.variants.is_empty()
            && declaration
                .fields
                .iter()
                .any(|(field, _)| field.starts_with('_'))
    }
    /// 写 `ty` 里 `path` 这条字段路径之前调用：路径经过的任何一个封住的结构体都不能改。
    fn read_only(&self, mut ty: Type, path: &str) -> Result<(), String> {
        if self.derived {
            return Ok(());
        }
        for field in path.split('.') {
            if let Type::RecordRef(id, _) = ty {
                ty = Type::Record(id);
            }
            if field == STEP {
                let Some(item) = item_type(ty) else {
                    return Ok(());
                };
                ty = item;
                continue;
            }
            let Some((name, structure)) = self
                .structs
                .iter()
                .find(|(name, _)| ty == Type::Record(record_id(name)))
            else {
                return Ok(());
            };
            let Some((_, field_ty)) = structure.fields.iter().find(|(n, _)| n == field) else {
                return Ok(());
            };
            if self.foreign_sealed(name, structure) {
                let id = record_id(name);
                let owner = struct_module(name);
                let text = record_text(id, self.structs);
                return Err(format!(
                    "{text}.{field} is read-only outside {owner}{}",
                    self.makers(owner, id)
                ));
            }
            ty = *field_ty;
        }
        Ok(())
    }
    /// 要写 `root.a.b` 这个位置时调用（赋值、`&mut` 借用、改容器字段）；只有根时不用查。
    fn writable_path(&self, path: &str) -> Result<(), String> {
        match path.split_once('.') {
            Some((root, field)) => self.read_only(self.binding(root)?.ty, field),
            None => Ok(()),
        }
    }
    /// `owner` 模块里返回 `id` 这个结构体的公开函数，写成 "; use a(...), b(...) or c(...)"。
    fn makers(&self, owner: &str, id: u64) -> String {
        let alias = owner.rsplit('/').next().unwrap_or(owner);
        let makers: Vec<String> = self
            .functions
            .iter()
            .filter_map(|(key, function)| {
                let short = key.strip_prefix(owner)?.strip_prefix(':')?;
                (function.public
                    && function.generics.is_empty()
                    && !short.contains('.')
                    && function.result == Type::Record(id))
                .then(|| format!("{alias}.{short}(...)"))
            })
            .collect();
        let Some((last, rest)) = makers.split_last() else {
            return String::new();
        };
        if rest.is_empty() {
            format!("; use {last}")
        } else {
            format!("; use {} or {last}", rest.join(", "))
        }
    }
    /// 有私有字段的结构体只能在它自己的模块里用字面量构造。报错列出那个模块里返回它的公开函数。
    fn sealed(&self, name: &str, id: u64, declaration: &Struct) -> Result<(), String> {
        if self.derived || !self.foreign_sealed(name, declaration) {
            return Ok(());
        }
        let owner = struct_module(name);
        Err(format!(
            "{} has private fields, so only {owner} can build it{}",
            record_text(id, self.structs),
            self.makers(owner, id)
        ))
    }
    /// 把路径当容器借用一次：检查可变性、冻结与已有借用，返回背后的 owned 容器类型
    /// （`[T]` 或 `{K: V}`）。不记录借用，调用方按需要把根写进 `loans`。
    fn container(
        &self,
        path: &str,
        mutable: bool,
        loans: &BTreeMap<String, Type>,
    ) -> Result<Type, String> {
        self.container_for(path, mutable.then_some((path, false)), loans)
    }
    /// 同 `container`；`change` 是要改的位置（在 `path` 里面），和它是不是整个换成新值。
    fn container_for(
        &self,
        path: &str,
        change: Option<(&str, bool)>,
        loans: &BTreeMap<String, Type>,
    ) -> Result<Type, String> {
        let mutable = change.is_some();
        let (root, ty) = self.place(path)?;
        let (Some(base), Some((_, by_ref))) = (ty.container(), ty.borrowable()) else {
            return Err(not_indexable(path));
        };
        if let Some((place, replaces)) = change {
            if !by_ref.unwrap_or(self.writable(&root)) {
                let name = if stepped(path) { &root } else { path };
                let hint = self.immutable(&root);
                return Err(format!(
                    "cannot mutably borrow immutable value {name}{hint}"
                ));
            }
            self.writable_path(path)?;
            self.write(place, replaces)?;
        }
        if self
            .lent(loans, &root)
            .is_some_and(|old| old == Type::Mutable || mutable)
        {
            return Err(format!("borrow conflict: {path}"));
        }
        Ok(base)
    }
    /// 检查 `path[index]` 的下标；路径里还有外层下标时（见 `STEP`）从外到里逐个检查。
    fn index(
        &mut self,
        path: &str,
        index: &Expr,
        loans: &mut BTreeMap<String, Type>,
    ) -> Result<(), String> {
        let (outer, last) = index_steps(path, index);
        for ((at, _), step) in path.match_indices(STEP).zip(outer) {
            let (key, _) = self.element(&path[..at - 1], "")?;
            self.key(step, key, loans)?;
        }
        let (key, _) = self.element(path, "")?;
        self.key(last, key, loans)
    }
    /// 一层下标。键只在查找时用一下：`for k in d: d[k] += 1` 里，借自 `d` 的 `k` 不算占着 `d`。
    fn key(
        &mut self,
        key: &Expr,
        ty: Type,
        loans: &mut BTreeMap<String, Type>,
    ) -> Result<(), String> {
        // 字典的第几项，见 collections.rs。
        if let Expr::Call(name, at) = key {
            if name == crate::collections::ENTRY {
                return self.expr(&at[0], Type::Int, loans);
            }
        }
        let source = match key {
            Expr::Variable(name) | Expr::Borrow(name, false) => {
                let place = self.origin(name);
                let source = place.split('.').next().unwrap_or(name).to_owned();
                (source != *name && !loans.contains_key(&source)).then_some(source)
            }
            _ => None,
        };
        self.expr(key, ty, loans)?;
        if let Some(source) = source {
            loans.remove(&source);
        }
        Ok(())
    }
    /// 容器下标的（键类型, 元素类型）：列表用 i64 下标，字典用键。
    fn subscript(container: Type) -> (Type, Elem) {
        match container {
            Type::List(elem) => (Type::Int, elem),
            Type::Map(key, value) => (key.key_arg(), value),
            _ => unreachable!("container type"),
        }
    }
    /// `ty` 是枚举或枚举的借用时，返回（限定名, 声明）。
    fn enumeration(&self, ty: Type) -> Option<(&'a String, &'a Struct)> {
        let (Type::Record(id) | Type::RecordRef(id, _)) = ty else {
            return None;
        };
        self.structs
            .iter()
            .find(|(name, structure)| record_id(name) == id && !structure.variants.is_empty())
    }
    /// match 被匹配值的类型，不求值（位置按位置取类型）。
    fn scrutinee_ty(&self, expr: &Expr) -> Result<Type, String> {
        match &*self.placed(expr)? {
            Expr::Variable(name) => Ok(self.place(name)?.1),
            Expr::Field(local, field) => Ok(self.place(&format!("{local}.{field}"))?.1),
            Expr::Index(path, _) if self.place(path)?.1.container().is_some() => {
                Ok(self.element(path, "")?.1)
            }
            Expr::IndexField(path, _, field) => Ok(self.element(path, field)?.1),
            _ => self.ty(expr),
        }
    }
    /// 检查 match 的被匹配值：变量、字段与元素只借用（返回匹配期间要冻结的位置），
    /// 其他表达式求值成临时值。
    fn scrutinee(
        &mut self,
        expr: &Expr,
        loans: &mut BTreeMap<String, Type>,
    ) -> Result<(u64, Option<String>), String> {
        let expr = &*self.placed(expr)?;
        let ty = self.scrutinee_ty(expr)?;
        let Some((name, _)) = self.enumeration(ty) else {
            return Err("type mismatch: match requires an enum value, or literal patterns such as 1, \"a\" or true".into());
        };
        let id = record_id(name);
        let root = match expr {
            Expr::Variable(_) | Expr::Field(..) => place_path(expr),
            Expr::Index(path, index) | Expr::IndexField(path, index, _)
                if self.place(path)?.1.container().is_some() =>
            {
                self.container(path, false, loans)?;
                self.index(path, index, loans)?;
                place_path(expr)
            }
            _ => {
                self.expr(expr, ty, loans)?;
                None
            }
        };
        if let Some(place) = &root {
            let root = place.split('.').next().unwrap_or(place);
            if self.lent(loans, root) == Some(Type::Mutable) {
                return Err(format!("borrow conflict: {root}"));
            }
        }
        Ok((id, root.map(|place| self.origin(&place))))
    }
    /// 一个分支绑定的变量：标量载荷按值，其他载荷是只读借用。`owned` 时（match 语句匹配的是
    /// 调用结果之类的临时值）载荷归绑定所有：可以修改、移走，分支结束时释放。
    fn arm_bindings(
        &self,
        id: u64,
        pattern: &Pattern,
        owned: bool,
    ) -> Result<Vec<(String, Type)>, String> {
        let (name, declaration) = self.enumeration(Type::Record(id)).expect("checked enum");
        let Some(variant) = &pattern.0 else {
            return Ok(Vec::new());
        };
        let short = name.rsplit(':').next().unwrap_or(name);
        let (_, first, count) = declaration
            .variants
            .iter()
            .find(|(other, _, _)| other == variant)
            .ok_or_else(|| unknown_variant(declaration, short, variant))?;
        if pattern.1.len() != *count {
            return Err(format!(
                "type mismatch: {short}.{variant} has {count} field(s), but the pattern binds {}",
                pattern.1.len()
            ));
        }
        let mut bindings: Vec<(String, Type)> = Vec::new();
        for (binding, (_, ty)) in pattern.1.iter().zip(&declaration.fields[*first..]) {
            if binding == "_" {
                continue;
            }
            if self.locals.contains_key(binding) || bindings.iter().any(|(b, _)| b == binding) {
                return Err(format!("duplicate binding {binding}"));
            }
            let ty = if copied(*ty) || owned {
                *ty
            } else {
                borrow_of(*ty, false).expect("enum payloads are owned values")
            };
            bindings.push((binding.clone(), ty));
        }
        Ok(bindings)
    }
    /// 分支要覆盖所有变体（或有 `_`），不能重复，`_` 之后不能再有分支。
    fn arms_cover<'p>(
        &self,
        id: u64,
        patterns: impl Iterator<Item = &'p Pattern>,
    ) -> Result<(), String> {
        let (name, declaration) = self.enumeration(Type::Record(id)).expect("checked enum");
        let short = name.rsplit(':').next().unwrap_or(name);
        let mut seen = BTreeSet::new();
        let mut wildcard = false;
        for (variant, _) in patterns {
            if wildcard {
                return Err("unreachable match arm after _".into());
            }
            match variant {
                None => wildcard = true,
                Some(variant) => {
                    if !declaration.variants.iter().any(|(v, _, _)| v == variant) {
                        return Err(unknown_variant(declaration, short, variant));
                    }
                    if !seen.insert(variant) {
                        return Err(format!("duplicate match arm {variant}"));
                    }
                }
            }
        }
        let missing: Vec<&str> = declaration
            .variants
            .iter()
            .filter(|(v, _, _)| !seen.contains(v))
            .map(|(v, _, _)| v.as_str())
            .collect();
        if !wildcard && !missing.is_empty() {
            return Err(format!(
                "match on {short} does not cover {}; add an arm for each or a _ arm",
                missing.join(", ")
            ));
        }
        Ok(())
    }
    /// 根绑定能否经由它写：`let mut` 局部，或 `&mut` 借用。
    fn writable(&self, root: &str) -> bool {
        let borrowed = |ty: Type| {
            ty.borrowable()
                .is_some_and(|(_, by_ref)| by_ref == Some(true))
        };
        self.locals
            .get(root)
            .is_some_and(|b| b.mutable || borrowed(b.ty))
    }
    /// `path[..]` 的元素，或元素里 `field` 路径上的值：（键类型, 目标类型）。
    fn element(&self, path: &str, field: &str) -> Result<(Type, Type), String> {
        let Some(container) = self.place(path)?.1.container() else {
            return Err(not_indexable(path));
        };
        let (key, elem) = Self::subscript(container);
        let target = if field.is_empty() {
            elem.ty()
        } else {
            self.field(elem.ty(), field)?
        };
        Ok((key, target))
    }
    /// `path[..].field.method(...)` 的（是否独占借用接收者, 参数类型, 结果类型）。
    fn element_method(
        &self,
        path: &str,
        field: &str,
        method: &str,
    ) -> Result<(bool, Vec<Type>, Type), String> {
        let (_, target) = self.element(path, field)?;
        let dot = if field.is_empty() { "" } else { "." };
        let receiver = format!("{path}[..]{dot}{field}");
        if method.starts_with('$') && target.container().is_none() {
            return Err(format!(
                "type mismatch: {path}[..] is not a list or map, so it cannot be indexed again"
            ));
        }
        let Some(container) = target.container() else {
            return Err(only_containers(target, &receiver, method));
        };
        let (mutable, params, result) = method_signature(target, method)
            .ok_or_else(|| no_method(container, &receiver, method))?;
        self.ordered_list(container, method)?;
        // `bags[0].items.append(1)` 改的是元素里的字段，同 `AssignIndexField`。
        if mutable && !field.is_empty() {
            if let Some(outer) = self.place(path)?.1.container() {
                self.read_only(Self::subscript(outer).1.ty(), field)?;
            }
        }
        Ok((mutable, params, result))
    }
    /// 被调函数的实际名字：`abs`/`min`/`max` 按第一个参数的类型选版本，泛型函数按实参类型
    /// 与显式类型实参选（并生成）专门的副本。推断失败时返回原名，由调用处报错。
    fn callee(&self, name: &str, args: &[Expr]) -> String {
        self.callee_with(name, args, &[])
    }
    fn callee_with(&self, name: &str, args: &[Expr], explicit: &[Type]) -> String {
        self.resolve_callee(name, args, explicit)
            .unwrap_or_else(|_| name.to_owned())
    }
    fn resolve_callee(
        &self,
        name: &str,
        args: &[Expr],
        explicit: &[Type],
    ) -> Result<String, String> {
        // `2 ** 0.5`：乘方只要有一边是浮点数就按浮点算，与 Python 相同。
        let float_power = name == "std/core:pow"
            && args
                .iter()
                .any(|arg| self.ty(arg).ok() == Some(Type::Float));
        let first = if float_power {
            Some(Type::Float)
        } else {
            args.first().and_then(|arg| self.ty(arg).ok())
        };
        let name = overload(name, first);
        self.generic_instance_with(name, args, explicit)
    }
    /// 泛型函数推断不出或显式类型实参有误时的报错。
    fn generic_error(&self, name: &str, args: &[Expr]) -> Option<String> {
        self.generic_instance_with(name, args, &[]).err()
    }
    fn generic_instance_with(
        &self,
        name: &str,
        args: &[Expr],
        explicit: &[Type],
    ) -> Result<String, String> {
        let actuals: Vec<Option<Type>> = args.iter().map(|arg| self.value_type(arg).ok()).collect();
        // 没写参数类型的匿名函数：参数类型由其他实参推断出的类型参数决定，返回类型由函数体决定。
        // 函数体本身有错（`key=fn(p): p.nme`）时类型参数推不出来；报函数体的错，那才是要改的地方。
        let failed = std::cell::RefCell::new(None);
        let late = |index: usize, params: Vec<Type>| {
            let Expr::Lambda(names, result, body) = &args[index] else {
                return None;
            };
            match self
                .fork()
                .lambda(names, *result, body, Some((params, None, None)))
            {
                Ok((id, _)) => Some(Type::FuncRef(id)),
                Err(error) => {
                    failed.borrow_mut().get_or_insert(error);
                    None
                }
            }
        };
        // 只在“推断不出”时改报：别的报错才是根源，匿名函数的错是它的后果。两个实参把同一个类型
        // 参数推成了不同类型（`apply(&s, &p, fn(q): q.name)`）时，T 按第一个定下来，匿名函数按错的
        // 类型检查；这时报冲突本身。
        instance_explicit(self.functions, name, &actuals, &late, explicit).map_err(|error| {
            let inference =
                error.starts_with("cannot infer") || error.starts_with("key= takes a fn");
            match failed.take() {
                Some(inner) if inference => self.param_conflict(name, &actuals).unwrap_or(inner),
                _ => error,
            }
        })
    }
    /// 泛型函数的两个参数都写成 `T`（或 `&T`），实参却是两种类型时的报错。
    fn param_conflict(&self, name: &str, actuals: &[Option<Type>]) -> Option<String> {
        let template = self.functions.get(name)?;
        let params: BTreeSet<u64> = template.generics.iter().map(|g| type_param(g)).collect();
        let owned = |ty: Type| ty.borrowable().map_or(ty, |(owned, _)| owned);
        let mut first: BTreeMap<u64, (&str, Type)> = BTreeMap::new();
        for ((param, pattern), actual) in template.params.iter().zip(actuals) {
            let (Type::Record(id), Some(actual)) = (owned(*pattern), actual) else {
                continue;
            };
            if !params.contains(&id) {
                continue;
            }
            let actual = owned(*actual);
            match first.get(&id) {
                None => {
                    first.insert(id, (param.as_str(), actual));
                }
                Some((other, seen)) if *seen != actual => {
                    let short = called(name);
                    let generic = template
                        .generics
                        .iter()
                        .find(|g| type_param(g) == id)
                        .map_or("T", String::as_str);
                    return Some(format!(
                        "type mismatch: {other} and {param} of {short} have the same type {generic}, but {other} is {} and {param} is {}",
                        type_text(*seen, self.structs),
                        type_text(actual, self.structs)
                    ));
                }
                Some(_) => {}
            }
        }
        None
    }
    /// 调用的目标函数与实参：普通调用原样返回；结构体的方法改写成 `Owner.m(接收者, ...)`。
    /// 列表、字典的方法与不是调用的表达式返回 None。
    fn call_target(&self, expr: &Expr) -> Result<Option<(String, Vec<Expr>)>, String> {
        let (explicit, inner) = match expr {
            Expr::WithTypes(types, inner) => (types.as_slice(), inner.as_ref()),
            other => (&[][..], other),
        };
        // `text.parse_i64()?`、`data.decode()?`：字符串与 bytes 上的方法就是标准库函数。
        if let Ok(Some(Expr::Call(name, args))) = self.string_call(inner) {
            if !explicit.is_empty() {
                let method = match inner {
                    Expr::Method(_, m, _)
                    | Expr::ElementMethod(_, _, _, m, _)
                    | Expr::Chain(_, m, _) => m.as_str(),
                    _ => name.as_str(),
                };
                return Err(format!("{method} does not take type arguments"));
            }
            return Ok(Some((self.callee(&name, &args), args)));
        }
        let (receiver, ty, method, args) = match inner {
            Expr::Call(name, args) => {
                let resolved = self.resolve_callee(name, args, explicit)?;
                return Ok(Some((resolved, args.clone())));
            }
            Expr::Method(path, method, args) => {
                let ty = self.place(path)?.1;
                (Receiver::Path(path, ty), ty, method, args)
            }
            Expr::ElementMethod(path, index, field, method, args) => (
                Receiver::Element(path, index, field),
                self.element(path, field)?.1,
                method,
                args,
            ),
            Expr::Chain(_, method, _) if call_field(method).is_some() => return Ok(None),
            Expr::Chain(receiver, method, args) => {
                (Receiver::Temp(receiver), self.ty(receiver)?, method, args)
            }
            _ => return Ok(None),
        };
        // 方法自己的类型参数（`fn map[U](&self, f: fn(T) -> U) -> Box[U]`）要从实参推断；
        // 没写参数类型的匿名函数在这里还看不出来，先当作未知。
        let actuals: Vec<Option<Type>> = args.iter().map(|arg| self.value_type(arg).ok()).collect();
        // 实参已经被移走时先报这个：否则泛型方法会报“推断不出类型参数”，让人摸不着头脑。
        for arg in args {
            if let Err(error) = self.value_type(arg) {
                if error.starts_with("use after move") {
                    return Err(error);
                }
            }
        }
        let Some((name, callee)) =
            record_method_explicit(self.structs, self.functions, ty, method, &actuals, explicit)?
        else {
            if !explicit.is_empty() {
                return Err(format!("{method} does not take type arguments"));
            }
            return Ok(None);
        };
        // `__lt__`、`__add__` 这类运算符方法给运算符用，同 Python 没有私有之分：别的模块
        // 拿到这个值也能用 `<` 比较它（`sorted(apps, key=fn(a): a.version)` 在 std/_sort 里比较）。
        let operator = method.starts_with("__") && method.ends_with("__");
        if !callee.public && !operator && name.split(':').next() != Some(self.module) {
            let short = name.split_once(':').map_or(name.as_str(), |(_, n)| n);
            return Err(format!("private method {short}; declare it with pub fn"));
        }
        Ok(Some((
            name.clone(),
            method_args(receiver, callee, method, args)?,
        )))
    }
    /// 结构体方法调用（不是列表、字典的方法）。
    fn record_call(&self, expr: &Expr) -> bool {
        let inner = match expr {
            Expr::WithTypes(_, inner) => inner.as_ref(),
            other => other,
        };
        if self.field_call(inner).is_some() {
            return false;
        }
        matches!(
            inner,
            Expr::Method(..) | Expr::ElementMethod(..) | Expr::Chain(..)
        ) && !matches!(self.call_target(expr), Ok(None))
    }
    /// 调用结果上的方法不存在：列出能用的方法。
    fn chain_error(&self, ty: Type, method: &str) -> String {
        match ty.container() {
            Some(container) => no_method(container, "", method),
            None => only_containers(ty, "", method),
        }
    }
    /// 只读使用一个值时它的 owned 类型：`&x`、`&xs[i]` 与借用参数都换成被借用的类型。
    fn value_type(&self, expr: &Expr) -> Result<Type, String> {
        let expr = &*self.placed(expr)?;
        let ty = match expr {
            Expr::Borrow(path, _) => self.place(path)?.1,
            Expr::BorrowIndex(path, _, field, _) => self.element(path, field)?.1,
            _ => self.ty(expr)?,
        };
        Ok(ty.borrowable().map_or(ty, |(owned, _)| owned))
    }
    /// `d.get(k, [])` 给出的是借用，要自己拥有的一份时得写 copy。
    fn not_lent(&self, found: Type, expected: Type) -> Result<(), String> {
        match found.borrowable() {
            Some((owned, _)) if found.is_reference() && owned == expected => Err(
                "borrow escape: get gives the value inside the dict, and it stays there; write copy(d.get(...)) to take a copy"
                    .into(),
            ),
            _ => Ok(()),
        }
    }
    /// 只读使用一个值（比较、打印、复制）：变量、字段、元素与借用都不移动；
    /// 其他表达式（调用、字面量）求值成临时值，语句结束时释放。
    fn read(
        &mut self,
        expr: &Expr,
        ty: Type,
        loans: &mut BTreeMap<String, Type>,
    ) -> Result<(), String> {
        let shared = borrow_of(ty, false).unwrap_or(ty);
        let expr = &*self.placed(expr)?;
        match expr {
            Expr::Variable(name) => self.binding(name).map(|_| ()),
            Expr::Field(_, _) => self.ty(expr).map(|_| ()),
            Expr::Borrow(_, false) | Expr::BorrowIndex(_, _, _, false) => {
                self.expr(expr, shared, &mut loans.clone())
            }
            Expr::Index(local, index) if self.place(local)?.1.container().is_some() => self.expr(
                &Expr::BorrowIndex(local.clone(), index.clone(), String::new(), false),
                shared,
                &mut loans.clone(),
            ),
            Expr::IndexField(local, index, field) => self.expr(
                &Expr::BorrowIndex(local.clone(), index.clone(), field.clone(), false),
                shared,
                &mut loans.clone(),
            ),
            // `d.get(k, [])` 本来就是借用。
            _ if crate::collections::lent(self, expr)
                || crate::collections::inner_borrow(self, expr) =>
            {
                self.expr(expr, shared, &mut loans.clone())
            }
            _ => self.expr(expr, ty, loans),
        }
    }
    fn method(&self, path: &str, method: &str) -> Result<(bool, Vec<Type>, Type), String> {
        let root = path.split('.').next().unwrap_or(path);
        if !self.locals.contains_key(root) {
            return Err(format!("no variable or module is named {path}"));
        }
        let ty = self.place(path)?.1;
        let Some(container) = ty.container() else {
            return Err(only_containers(ty, path, method));
        };
        self.ordered_list(container, method)?;
        method_signature(ty, method).ok_or_else(|| no_method(container, path, method))
    }
    /// 列表的 sort、sorted、min、max 用 `<` 比较元素，同 Python；没有顺序的元素说清原因和改法。
    /// 其他容器与方法不用查。
    fn ordered_list(&self, container: Type, method: &str) -> Result<(), String> {
        let (Type::List(elem), "sort" | "sorted" | "min" | "max") = (container, method) else {
            return Ok(());
        };
        let ty = elem.ty();
        if elem.function() {
            return Ok(());
        }
        // sort 只移动元素，其他的要复制。
        if method != "sort" {
            self.copyable(ty)?;
        }
        match item_order(self.structs, self.functions, ty, "<") {
            Some(ItemOrder::Items) => items_order(self.structs, self.functions, ty, "<", method),
            Some(_) => Ok(()),
            None => {
                let shown = type_text(ty, self.structs);
                let missing = if matches!(ty, Type::Record(_)) {
                    format!("{shown} defines no __lt__")
                } else {
                    format!("{shown} has none")
                };
                Err(format!(
                    "type mismatch: {method} needs elements with an order, but {missing}; pass a key, such as xs.sort(key=fn(p): p.age) or max(xs, key=fn(p): p.age)"
                ))
            }
        }
    }
    fn binding(&self, name: &str) -> Result<&Binding, String> {
        let binding = self
            .locals
            .get(name)
            .ok_or_else(|| self.unknown_variable(name))?;
        if !binding.live && !self.reuse(name) {
            return Err(format!("use after move: {name}"));
        }
        Ok(binding)
    }
    /// 改不了的变量该怎么改：借来的参数要写成 `&mut`，借来的循环变量要走 `&mut xs`。普通变量
    /// 写 `let mut` 就行，由 `zam` 的帮助去说。
    fn immutable(&self, name: &str) -> String {
        let Some(binding) = self.locals.get(name) else {
            return String::new();
        };
        if name == "self" {
            return "; write &mut self in the parameters, so the method can change it".into();
        }
        let Some((owned, Some(false))) = binding.ty.borrowable() else {
            return String::new();
        };
        match binding
            .origin
            .as_deref()
            .and_then(|origin| origin.split_once(".["))
        {
            Some((list, _)) if list.starts_with('$') => {
                "; to change the items, put them in a let mut variable first and loop over &mut xs"
                    .into()
            }
            Some((list, _)) => format!("; to change the items, write for {name} in &mut {list}:"),
            None => {
                let shown = type_text(owned, self.structs);
                format!("; it is a shared borrow, so declare the parameter as {name}: &mut {shown} and pass &mut")
            }
        }
    }
    fn unknown_variable(&self, name: &str) -> String {
        let unknown = format!("unknown variable {name}");
        // 方法里直接写了字段名。
        let field = self.locals.contains_key("self") && self.place(&format!("self.{name}")).is_ok();
        match field {
            true => {
                format!("{unknown}; a method reads its fields through self, so write self.{name}")
            }
            false => unknown,
        }
    }
    /// 构造表达式的类型编号与（实例化后的）声明：泛型结构体与枚举按期望类型或字段推断类型实参。
    fn constructor(
        &self,
        expr: &Expr,
        expected: Option<Type>,
    ) -> Result<(u64, &'a Struct), String> {
        let (Expr::Record(name, _) | Expr::Variant(name, _, _)) = expr else {
            unreachable!("constructor expression")
        };
        self.structs
            .get(name)
            .ok_or_else(|| format!("unknown struct {name}"))?;
        let id = constructed(self.structs, expr, expected, |e| self.ty(e).ok())?;
        let (declared, declaration) = self
            .structs
            .iter()
            .find(|(name, _)| record_id(name) == id)
            .ok_or_else(|| format!("unknown struct {name}"))?;
        self.sealed(declared, id, declaration)?;
        if declaration.interface {
            let short = name.rsplit(':').next().unwrap_or(name);
            return Err(format!(
                "{short} is an interface; build a value of a type that has its methods"
            ));
        }
        if declaration.handle.is_some() {
            let short = name.rsplit(':').next().unwrap_or(name);
            return Err(format!(
                "{short} is a C handle; get one from an extern fn that returns Option[{short}]"
            ));
        }
        Ok((id, declaration))
    }
    /// 带着当前局部变量的副本：求类型时要在里面试着检查（匿名函数、match 分支）。
    fn fork(&self) -> Checker<'a> {
        Checker {
            structs: self.structs,
            functions: self.functions,
            locals: self.locals.clone(),
            loops: Vec::new(),
            position: self.position,
            error: self.error,
            result: self.result,
            frozen: self.frozen.clone(),
            module: self.module,
            generic: self.generic,
            declared: Default::default(),
            caught: Vec::new(),
            discarded: false,
            written: Default::default(),
            closures: self.closures.clone(),
            derived: self.derived,
            links: self.links.handed(),
            shared: self.shared.clone(),
            reused: self.reused.clone(),
            facts: self.facts.clone(),
        }
    }
    /// 具名函数当值用时的类型。泛型函数、会失败的函数暂时不能当值。
    fn fn_value(&self, name: &str) -> Result<Type, String> {
        let function = self
            .functions
            .get(name)
            .ok_or_else(|| format!("unknown function {name}"))?;
        let short = name.rsplit(':').next().unwrap_or(name);
        if !function.generics.is_empty() {
            return Err(format!(
                "generic function {short} needs a known function type to be used as a value; annotate it, such as let f: fn(i64) -> i64 = {short}"
            ));
        }
        let params = function.params.iter().map(|(_, ty)| *ty).collect();
        Ok(Type::Func(func_type_full(
            params,
            function.result,
            function.error,
        )))
    }
    /// 函数值的签名：`f` 是函数类型的局部变量或参数，`p.on_click` 是结构体里的函数字段。
    fn apply_sig(&self, path: &str) -> Result<(Vec<Type>, Type), String> {
        match self.place(path)?.1 {
            Type::Func(id) | Type::FuncRef(id) => Ok(func_sig(id)),
            _ => Err(format!("type mismatch: {path} is not a function")),
        }
    }
    /// `p.on_click(x)`：调用结构体里存的函数（没有同名方法时）。
    fn field_call(&self, expr: &Expr) -> Option<(String, Vec<Expr>)> {
        let Expr::Method(path, method, args) = expr else {
            return None;
        };
        let receiver = self.place(path).ok()?.1;
        field_function(self.structs, receiver, method)?;
        Some((format!("{path}.{method}"), args.clone()))
    }
    /// 匿名函数：参数类型取标注或 `hint`，函数体在只读看见外层局部变量的环境里检查。
    /// 返回函数类型的编号与捕获的外层变量。
    fn lambda(
        &mut self,
        params: &[(String, Option<Type>)],
        result: Option<Type>,
        block: &Block,
        hint: Option<(Vec<Type>, Option<Type>, Option<Type>)>,
    ) -> Result<(u64, Vec<(String, bool)>), String> {
        self.lambda_named(params, result, block, hint, None)
    }

    /// `self_name`：函数里定义的 fn 自己的名字。函数体里写这个名字就是调用它自己（递归），
    /// 所以要先按参数与返回类型把签名定下来，再检查函数体。
    fn lambda_named(
        &mut self,
        params: &[(String, Option<Type>)],
        result: Option<Type>,
        block: &Block,
        hint: Option<(Vec<Type>, Option<Type>, Option<Type>)>,
        self_name: Option<&str>,
    ) -> Result<(u64, Vec<(String, bool)>), String> {
        let body = lambda_body(block);
        let prints = lambda_prints(block);
        let failure = hint.as_ref().and_then(|(_, _, error)| *error);
        if let Some((types, _, _)) = &hint {
            if types.len() != params.len() {
                return Err(format!(
                    "argument count mismatch: the function takes {} parameter(s), but this fn has {}",
                    types.len(),
                    params.len()
                ));
            }
        }
        let mut types = Vec::new();
        for (index, (name, annotated)) in params.iter().enumerate() {
            let wanted = hint.as_ref().map(|(types, _, _)| types[index]);
            let ty = match (*annotated, wanted) {
                (Some(ty), Some(wanted)) if ty != wanted => {
                    return Err(format!(
                        "type mismatch: parameter {name} of this fn has a different type than the expected function type"
                    ))
                }
                (Some(ty), _) | (None, Some(ty)) => ty,
                (None, None) => {
                    return Err(format!(
                        "cannot infer the type of parameter {name}; write it, such as fn({name}: i64): ..."
                    ))
                }
            };
            if self.locals.contains_key(name) {
                return Err(format!(
                    "{name} is already declared; give the fn parameter another name"
                ));
            }
            types.push(ty);
        }
        let mut roots = BTreeSet::new();
        block_roots(block, &mut roots);
        let captures: Vec<String> = roots
            .into_iter()
            .filter(|name| self.locals.contains_key(name) && !params.iter().any(|(p, _)| p == name))
            // 函数里定义的 fn 自己不算捕获：它由下面的 `self_name` 绑定。
            .filter(|name| Some(name.as_str()) != self_name)
            .collect();
        let mut inner = BTreeMap::new();
        for name in &captures {
            let binding = self.binding(name)?;
            let writable = binding.mutable
                || binding
                    .ty
                    .borrowable()
                    .is_some_and(|(_, by_ref)| by_ref == Some(true));
            inner.insert(
                name.clone(),
                Binding {
                    ty: captured_view(binding.ty, writable)?,
                    mutable: binding.mutable,
                    live: true,
                    origin: binding.origin.clone(),
                },
            );
        }
        for ((name, _), ty) in params.iter().zip(&types) {
            inner.insert(
                name.clone(),
                Binding {
                    ty: *ty,
                    mutable: false,
                    live: true,
                    origin: None,
                },
            );
        }
        // 递归：函数里定义的 fn 要在自己的函数体里能调用自己。签名（参数与返回类型）这时
        // 已经定得下来——参数来自标注或 hint，返回类型要有标注——所以直接放进函数体的
        // 局部表里。放进 `inner` 而不是检查中途插入，是因为 `block` 退出时会清掉块内声明，
        // 中途插入的绑定活不到嵌套的 if/while 里。
        if let Some(name) = self_name {
            let typed = result.or(hint.as_ref().and_then(|(_, result, _)| *result));
            let result = match typed {
                Some(ty) => ty,
                None if prints => Type::Unit,
                // 没有返回类型标注：递归时推不出来，让后面那句报错指出要写什么。
                None => Type::Unit,
            };
            let id = func_type_full(types.clone(), result, failure);
            inner.insert(
                name.to_owned(),
                Binding {
                    ty: Type::FuncRef(id),
                    mutable: false,
                    live: true,
                    origin: None,
                },
            );
        }
        let outer = std::mem::replace(&mut self.locals, inner);
        let error = std::mem::replace(&mut self.error, failure);
        let loops = std::mem::take(&mut self.loops);
        let frozen = std::mem::take(&mut self.frozen);
        let outer_result = self.result;
        let closures = std::mem::take(&mut self.closures);
        let written = self.written.take();
        let checked = (|| {
            let wanted = hint.as_ref().and_then(|(_, result, _)| *result);
            let result = match (result, wanted) {
                (Some(ty), Some(wanted)) if ty != wanted => {
                    return Err("type mismatch: this fn returns a different type than the expected function type".to_owned())
                }
                (Some(ty), _) | (None, Some(ty)) => ty,
                (None, None) if prints => Type::Unit,
                (None, None) => match body {
                    Some(body) => self.ty(body)?,
                    None => return Err("write the return type of this fn, such as -> i64".to_owned()),
                },
            };
            if result.is_reference() {
                return Err("borrow escape: an anonymous fn returns owned values; copy the value, such as copy(&x)".to_owned());
            }
            let Some(body) = body else {
                // 函数里定义的函数：完整的代码块，return 从它自己返回。
                self.result = result;
                let returned = self.block(block, result)?;
                if result != Type::Unit && !returned {
                    return Err(self.missing_return(result));
                }
                return Ok(func_type_full(types, result, failure));
            };
            if prints || result == Type::Unit {
                if prints && result != Type::Unit {
                    return Err(
                        "type mismatch: println has no value, but the function type returns one"
                            .to_owned(),
                    );
                }
                self.block(block, Type::Unit)?;
            } else {
                self.expr(body, result, &mut BTreeMap::new())?;
            }
            Ok(func_type_full(types, result, failure))
        })();
        self.locals = outer;
        self.error = error;
        self.loops = loops;
        self.frozen = frozen;
        self.result = outer_result;
        let inner_closures = std::mem::replace(&mut self.closures, closures);
        let wrote = self.written.replace(written);
        self.written.borrow_mut().extend(wrote.iter().cloned());
        let id = checked?;
        // 函数体里调用的闭包用到的变量，也算这个函数用到的。
        let mut result: Vec<(String, bool)> = captures
            .iter()
            .map(|name| (name.clone(), wrote.contains(name)))
            .collect();
        for name in &captures {
            for (inner, writes) in self.closures.get(name).cloned().unwrap_or_default() {
                match result.iter_mut().find(|(other, _)| *other == inner) {
                    Some(entry) => entry.1 |= writes,
                    None => result.push((inner, writes)),
                }
            }
        }
        drop(inner_closures);
        Ok((id, result))
    }
    /// 调用或转传一个闭包：它用到的变量必须还有效，在这条语句里被借用（写的要可变借用）。
    fn capture_loans(
        &self,
        user: &str,
        captures: &[(String, bool)],
        loans: &mut BTreeMap<String, Type>,
    ) -> Result<(), String> {
        for (name, writes) in captures {
            let binding = self
                .locals
                .get(name)
                .ok_or_else(|| format!("unknown variable {name}"))?;
            if !binding.live && !self.reuse(name) {
                return Err(format!("use after move: {name} (the fn {user} uses it)"));
            }
            if *writes {
                self.thawed(name)?;
            }
            match self.lent(loans, name) {
                Some(Type::Mutable) => {
                    return Err(format!("borrow conflict: {name} (the fn {user} uses it)"))
                }
                Some(_) if *writes => {
                    return Err(format!(
                        "borrow conflict: {name} (the fn {user} changes it)"
                    ))
                }
                _ => {}
            }
            self.lend(loans, name, *writes);
        }
        Ok(())
    }
    /// `s.upper()`、`string.trim(&s).upper()`：字符串上的方法改写成 std/string 的调用。接收者不是
    /// 字符串时返回 None；是字符串但没有这个方法时报错。
    fn bytes_call(&self, expr: &Expr) -> Option<Expr> {
        let (receiver, method, args) = match expr {
            Expr::Method(path, method, args)
                if self.place(path).is_ok_and(|(_, ty)| is_bytes(ty)) =>
            {
                (Expr::Borrow(path.clone(), false), method, args)
            }
            Expr::Chain(inner, method, args) if self.ty(inner).is_ok_and(is_bytes) => {
                ((**inner).clone(), method, args)
            }
            Expr::ElementMethod(path, index, field, method, args)
                if self.element(path, field).is_ok_and(|(_, ty)| is_bytes(ty)) =>
            {
                (
                    Expr::BorrowIndex(path.clone(), index.clone(), field.clone(), false),
                    method,
                    args,
                )
            }
            _ => return None,
        };
        bytes_method(self.functions, receiver, method, args)
    }
    /// `xs.sort(key=f, reverse=True)`、`rows[0].max(key=f)`：列表方法带 key= / reverse= 时改写成
    /// std/_sort 的泛型函数（`keyed_call`）。生成器的 `keyed_method` 做同样的判断。
    fn keyed_method(&self, expr: &Expr) -> Option<Result<Expr, String>> {
        if !keyed_method_call(expr) {
            return None;
        }
        let list = |ty: Type| matches!(ty.container(), Some(Type::List(_)));
        match expr {
            Expr::Method(path, method, args) => {
                let (_, ty) = self.place(path).ok().filter(|(_, ty)| list(*ty))?;
                keyed_call(method, keyed_receiver(path, ty, method == "sort"), args)
            }
            Expr::ElementMethod(path, index, field, method, args) => {
                self.element(path, field).ok().filter(|(_, ty)| list(*ty))?;
                let element =
                    Expr::BorrowIndex(path.clone(), index.clone(), field.clone(), method == "sort");
                keyed_call(method, element, args)
            }
            Expr::Chain(inner, method, args) => {
                self.ty(inner).ok().filter(|ty| list(*ty))?;
                let call = keyed_call(method, (**inner).clone(), args)?;
                Some(if method == "sort" {
                    Err(SORT_TEMPORARY.into())
                } else {
                    call
                })
            }
            _ => None,
        }
    }

    /// `pair[0]` 换成 `pair.0`；其他表达式原样返回。直接按 `Index`、`BorrowIndex` 的写法处理
    /// 位置的地方（不经过 `string_call`）先调用它。
    fn placed<'e>(&self, expr: &'e Expr) -> Result<std::borrow::Cow<'e, Expr>, String> {
        use std::borrow::Cow;
        match expr {
            Expr::Index(..) | Expr::IndexField(..) | Expr::BorrowIndex(..) => {
                match crate::desugar::rewrite(self, expr) {
                    Some(place) => place.map(Cow::Owned),
                    None => Ok(Cow::Borrowed(expr)),
                }
            }
            _ => Ok(Cow::Borrowed(expr)),
        }
    }
    fn string_call(&self, expr: &Expr) -> Result<Option<Expr>, String> {
        if let Some(rewritten) = crate::desugar::rewrite(self, expr) {
            return rewritten.map(Some);
        }
        if matches!(expr, Expr::Index(..)) {
            return Ok(None);
        }
        if let Expr::Binary(op, item, other) = expr {
            if op != "in" && op != "not in" {
                return Ok(match (self.ty(item), self.ty(other)) {
                    (Ok(left), Ok(right)) => promote(expr, left, right),
                    _ => None,
                });
            }
            return Ok(membership(expr, self.ty(item).is_ok_and(is_text)));
        }
        // `xs.copy()`、`m.copy()`、`rows[0].copy()`：Python 容器的 copy 方法就是 `copy(&xs)`。
        // Zamak 的值之间不共享，所以和 Python 的浅拷贝看不出区别。接收者是结构体时不改写，
        // 它自己定义的 copy 方法照常调用。生成器的 string_call 做同样的判断。
        let container = |ty: Type| ty.container().is_some();
        if let Some(call) = self.keyed_method(expr) {
            return call.map(Some);
        }
        match expr {
            Expr::Method(path, method, args)
                if method == "copy"
                    && args.is_empty()
                    && self.place(path).is_ok_and(|(_, ty)| container(ty)) =>
            {
                return Ok(Some(copy_of(Expr::Borrow(path.clone(), false))));
            }
            Expr::ElementMethod(path, index, field, method, args)
                if method == "copy"
                    && args.is_empty()
                    && self.element(path, field).is_ok_and(|(_, ty)| container(ty)) =>
            {
                let element = Expr::BorrowIndex(path.clone(), index.clone(), field.clone(), false);
                return Ok(Some(copy_of(element)));
            }
            Expr::Method(path, method, args) if method == "items" && args.is_empty() => {
                if let Ok((_, ty)) = self.place(path) {
                    if let Some(types) = map_items(ty) {
                        return Ok(Some(items_of(Ok(path.clone()), types, self.position)));
                    }
                }
            }
            Expr::ElementMethod(path, index, field, method, args)
                if method == "items" && args.is_empty() =>
            {
                if let Some(types) = self.element(path, field).ok().and_then(|e| map_items(e.1)) {
                    let element =
                        Expr::BorrowIndex(path.clone(), index.clone(), field.clone(), false);
                    return Ok(Some(items_of(Err(element), types, self.position)));
                }
            }
            Expr::Chain(dict, method, args) if method == "items" && args.is_empty() => {
                if let Some(types) = self.ty(dict).ok().and_then(map_items) {
                    return Ok(Some(items_of(Err((**dict).clone()), types, self.position)));
                }
            }
            _ => {}
        }
        if let Some(call) = self.bytes_call(expr) {
            return Ok(Some(call));
        }
        let (receiver, method, args) = match expr {
            Expr::Method(path, method, args) => {
                if !self.place(path).is_ok_and(|(_, ty)| is_string(ty)) {
                    return Ok(None);
                }
                (Expr::Borrow(path.clone(), false), method, args)
            }
            Expr::Chain(inner, method, args) => {
                if !self.ty(inner).is_ok_and(is_string) {
                    return Ok(None);
                }
                ((**inner).clone(), method, args)
            }
            // `s[i].upper()`、`len(s[i])`、`"x" in s[i]`：s 本身是字符串时 s[i] 是第 i 个字符，
            // 一个临时字符串，按调用结果上的方法处理。生成器的 string_call 做同样的判断。
            Expr::ElementMethod(path, index, field, method, args)
                if field.is_empty() && self.place(path).is_ok_and(|(_, ty)| is_string(ty)) =>
            {
                (char_at(path, index), method, args)
            }
            // `parts[0].strip()`、`rows[i].name.upper()`：字符串元素或字段借给 std/string 函数。
            Expr::ElementMethod(path, index, field, method, args) => {
                if !self.element(path, field).is_ok_and(|(_, ty)| is_string(ty)) {
                    return Ok(None);
                }
                (
                    Expr::BorrowIndex(path.clone(), index.clone(), field.clone(), false),
                    method,
                    args,
                )
            }
            _ => return Ok(None),
        };
        let place = match &receiver {
            Expr::Borrow(path, _) | Expr::Variable(path) => path.clone(),
            Expr::Field(path, field) => format!("{path}.{field}"),
            _ => "text".into(),
        };
        string_method(self.functions, receiver, method, args)
            .map(Some)
            .ok_or_else(|| {
                let hint = crate::python::method("string", &place, method).unwrap_or_else(|| {
                    "string methods are the std/string functions, such as s.len(), s.upper(), s.split(\",\") or s.contains(\"x\")".into()
                });
                format!("unknown method .{method} for a string; {hint}")
            })
    }
    fn ty(&self, expr: &Expr) -> Result<Type, String> {
        self.links.typed(expr, || self.find_ty(expr))
    }
    fn find_ty(&self, expr: &Expr) -> Result<Type, String> {
        // 条件恒为 bool，不用先算里面的类型（嵌套起来会越算越多）。
        if matches!(expr, Expr::Unary('b', _)) {
            return Ok(Type::Bool);
        }
        // 二元运算单独算：两边的类型各算一次。经过 string_call 会先算一遍两边、改写后再算一遍，
        // `a + b + c + ...` 每多一项时间翻倍。
        if let Expr::Binary(op, left, right) = expr {
            if op != "in" && op != "not in" {
                return self.binary_ty(op, left, right);
            }
        }
        if let Some(call) = self.string_call(expr)? {
            return self.ty(&call);
        }
        match expr {
            Expr::FnRef(name) => self.fn_value(name),
            Expr::Invoke(callee, _) => match self.value_type(callee)? {
                Type::Func(id) | Type::FuncRef(id) => Ok(func_sig(id).1),
                _ => Err("type mismatch: only a function value can be called".into()),
            },
            Expr::Lambda(params, result, body) => {
                let (id, _) = self.fork().lambda(params, *result, body, None)?;
                Ok(Type::Func(id))
            }
            Expr::Apply(path, _) => Ok(self.apply_sig(path)?.1),
            Expr::Method(..) if self.field_call(expr).is_some() => {
                let (path, _) = self.field_call(expr).expect("field call");
                Ok(self.apply_sig(&path)?.1)
            }
            _ if self.record_call(expr) => {
                let (name, _) = self.call_target(expr)?.expect("record method");
                Ok(self.functions[&name].result)
            }
            Expr::Record(_, _) | Expr::Variant(_, _, _) => {
                Ok(Type::Record(self.constructor(expr, None)?.0))
            }
            // 分支的值可能用到绑定：在带上第一个分支绑定的副本里求类型。
            Expr::Match(scrutinee, arms) => {
                let ty = self.scrutinee_ty(scrutinee)?;
                let Some((name, _)) = self.enumeration(ty) else {
                    return Err("type mismatch: match requires an enum value, or literal patterns such as 1, \"a\" or true".into());
                };
                let (pattern, value) = arms.first().ok_or("a match needs at least one arm")?;
                let mut locals = self.locals.clone();
                for (binding, ty) in self.arm_bindings(record_id(name), pattern, false)? {
                    locals.insert(
                        binding,
                        Binding {
                            ty,
                            mutable: false,
                            live: true,
                            origin: None,
                        },
                    );
                }
                Checker {
                    structs: self.structs,
                    functions: self.functions,
                    locals,
                    loops: Vec::new(),
                    position: self.position,
                    error: self.error,
                    result: self.result,
                    frozen: Vec::new(),
                    module: self.module,
                    generic: self.generic,
                    declared: Default::default(),
                    caught: Vec::new(),
            discarded: false,
            written: Default::default(),
            closures: BTreeMap::new(),
            derived: self.derived,
            links: self.links.handed(),
            shared: self.shared.clone(),
            reused: self.reused.clone(),
            facts: self.facts.clone(),
                }
                .value_type(value)
            }
            Expr::Field(local, field) => self.field(self.binding(local)?.ty, field),
            Expr::Array(values) if values.is_empty() => Err(
                "type mismatch: an empty list literal needs a type annotation, such as let xs: [i64] = []"
                    .into(),
            ),
            // 没写标注的列表字面量按第一项的类型推断成列表，和 Python 一样：`[1, 2]` 是 `[i64]`，
            // `["a", "b"]` 是 `[string]`。定长数组要写标注：`let a: [i64; 2] = [1, 2]`。
            Expr::Array(values) => match self.ty(&values[0])? {
                Type::Int => Ok(Type::List(Elem::Int)),
                first => {
                    let first = match first.borrowable().map_or(first, |(owned, _)| owned) {
                        // `[[1, 2], [3]]`：内层的整数字面量也是列表。
                        Type::ArrayInt(_) => Type::List(Elem::Int),
                        first => first,
                    };
                    Ok(elem_from(first).map_or(Type::ArrayInt(values.len()), Type::List))
                }
            },
            Expr::Index(local, _) => match self.place(local)?.1 {
                Type::ArrayInt(_) => Ok(Type::Int),
                Type::List(elem) | Type::ListRef(elem, _) => Ok(elem.ty()),
                ty if is_set(ty) => Err("a set has no index; test membership with x in s, and add values with s.add(x)".into()),
                Type::Map(_, value) | Type::MapRef(_, value, _) => Ok(value.ty()),
                ty if is_text(ty) => Err(
                    "index requires an array, list or map; take one character of a string with s.slice(i, i + 1)"
                        .into(),
                ),
                _ if stepped(local) => Err(not_indexable(local)),
                _ => Err("index requires an array, list or map".into()),
            },
            Expr::Collect(kind, _, body) => {
                let types = self.fork().emitted(body)?;
                collect_type(*kind, &types)
            }
            Expr::SetLit(items) => match key_elem(self.ty(&items[0])?) {
                Some(key) => Ok(Type::Map(key, SET)),
                None => Err(BAD_SET_ITEM.into()),
            },
            Expr::MapLit(entries) => {
                let Some((key, value)) = entries.first() else {
                    return Err("type mismatch: an empty map literal needs a type annotation, such as let m: {string: i64} = {}, or let s: {i64} = set() for a set".into());
                };
                let elem = |ty| match ty {
                    Type::Int => Some(Elem::Int),
                    Type::Float => Some(Elem::Float),
                    Type::Bool => Some(Elem::Bool),
                    Type::Owned | Type::Shared | Type::Mutable => Some(Elem::Str),
                    Type::Record(id) => Some(Elem::Record(id)),
                    Type::List(_) | Type::Map(_, _) => Some(nest(ty)),
                    _ => None,
                };
                let key = key_elem(self.ty(key)?).ok_or(BAD_KEY)?;
                let value = elem(self.ty(value)?).ok_or(BAD_MAP_VALUE)?;
                Ok(Type::Map(key, value))
            }
            Expr::IndexField(path, _, field) => Ok(self.element(path, field)?.1),
            Expr::BorrowIndex(path, _, field, mutable) => {
                borrow_of(self.element(path, field)?.1, *mutable)
                    .ok_or_else(|| "scalar references are not supported".into())
            }
            Expr::Method(path, method, _) => self.method(path, method).map(|(_, _, ty)| ty),
            Expr::Tuple(items) => {
                let mut fields = Vec::new();
                for item in items {
                    let ty = tuple_item(self.ty(item)?);
                    if ty.is_reference() || matches!(ty, Type::Unit | Type::ArrayInt(_)) {
                        return Err("tuples hold owned values; copy borrowed values first, such as copy(p)".into());
                    }
                    fields.push(ty);
                }
                Ok(Type::Record(linked_tuple(fields)))
            }
            Expr::Chain(receiver, method, _) if call_field(method).is_some() => {
                let field = call_field(method).expect("guarded");
                self.field(self.ty(receiver)?, field)
            }
            Expr::Chain(receiver, method, _) => {
                let ty = literal_list(self.ty(receiver)?, receiver);
                method_signature(ty, method)
                    .map(|(_, _, result)| result)
                    .ok_or_else(|| self.chain_error(ty, method))
            }
            Expr::ElementMethod(path, _, field, method, _) => self
                .element_method(path, field, method)
                .map(|(_, _, ty)| ty),
            Expr::Text(_) => Ok(Type::Owned),
            Expr::Format(_) => Ok(Type::Owned),
            // `f"{x:.2f}"` 里的带格式段本身是字符串：拼进 f-string 时按字符串处理。
            Expr::Formatted(inner, spec) => {
                self.format_type(inner, spec)?;
                Ok(Type::Owned)
            }
            Expr::Int(_) | Expr::ByteLen(_) | Expr::CharLen(_) => Ok(Type::Int),
            Expr::Float(_) => Ok(Type::Float),
            Expr::Bool(_) | Expr::StringEqual(_, _) => Ok(Type::Bool),
            Expr::Variable(name) => Ok(self.binding(name)?.ty),
            Expr::Borrow(_, mutable) => Ok(if *mutable {
                Type::Mutable
            } else {
                Type::Shared
            }),
            Expr::Call(name, args) if name == COPY => match args.as_slice() {
                [arg] => self.value_type(arg),
                _ => Err("argument count mismatch for copy".into()),
            },
            Expr::Call(name, args) => self
                .functions
                .get(&self.callee(name, args))
                .map(|f| f.result)
                .ok_or_else(|| format!("unknown function {name}")),
            Expr::WithTypes(types, inner) => match inner.as_ref() {
                Expr::Call(name, _) if name == COPY => {
                    Err("copy does not take type arguments".into())
                }
                Expr::Call(name, args) => {
                    let resolved = self.resolve_callee(name, args, types)?;
                    self.functions
                        .get(&resolved)
                        .map(|f| f.result)
                        .ok_or_else(|| format!("unknown function {name}"))
                }
                Expr::Method(_, method, _)
                | Expr::ElementMethod(_, _, _, method, _)
                | Expr::Chain(_, method, _) => Err(format!("{method} does not take type arguments")),
                Expr::Apply(path, _) => Err(format!("{path} does not take type arguments")),
                Expr::Invoke(..) => Err("this function value does not take type arguments".into()),
                _ => self.ty(inner),
            },
            // `?` 的值就是被调函数的成功值。
            Expr::Try(inner) => self.ty(inner),
            // `catch` 的成功路径同样拿到被调函数的成功值。
            Expr::Catch(inner, _, _) => self.ty(inner),
            Expr::Unary('!', _) => Ok(Type::Bool),
            Expr::Unary('~', _) => Ok(Type::Int),
            Expr::Unary('f', _) => Ok(Type::Float),
            // 操作数的类型每层只算一次，运算符方法与结果类型都用它：否则 `a + b + c + ...` 每多一层
            // 计算量翻倍，长表达式会让检查卡住。
            Expr::Unary(op, value) => {
                let ty = self.ty(value)?;
                let owned = ty.borrowable().map_or(ty, |(owned, _)| owned);
                if *op == '-' {
                    if let Ok(Some((_, function))) =
                        record_method_with(self.structs, self.functions, owned, "__neg__", &[])
                    {
                        return Ok(function.result);
                    }
                }
                Ok(numeric(ty))
            }
            Expr::Binary(op, left, right) => self.binary_ty(op, left, right),
            Expr::If(condition, yes, _) => {
                self.tested(condition);
                self.value_type(yes)
            }
        }
    }
    /// 列表的 `xs + ys` 和 `xs * n`：两边只读，得到新的列表。不是列表运算时是 None。
    fn sequence(
        &mut self,
        op: &str,
        left: &Expr,
        right: &Expr,
        expected: Type,
        loans: &mut BTreeMap<String, Type>,
    ) -> Result<Option<()>, String> {
        if op != "+" && op != "*" {
            return Ok(None);
        }
        let types = (self.value_type(left).ok(), self.value_type(right).ok());
        let is_list = |ty: Option<Type>| matches!(ty, Some(Type::List(_)));
        if [types.0, types.1]
            .into_iter()
            .flatten()
            .any(|ty| tuple_id(ty).is_some())
            && !is_list(types.0)
            && !is_list(types.1)
        {
            return Err(format!(
                "type mismatch: a tuple has a fixed length, so {op} does not work on it; write every item, such as (t[0], t[1], 3), or use a list"
            ));
        }
        let ty = match joined_type(op, left, right, types.0, &|| types.1) {
            // `1 + xs`：左边不是列表，在下面报错。
            None if op == "+" && is_list(types.1) => types.1.expect("checked list"),
            // 只有字面量时跟着标注走：`let xs: [f64] = [0] * n`、`[None] * n`。
            found if literal_sequence(left) || literal_sequence(right) => match (expected, found) {
                (Type::List(_), _) => expected,
                (_, Some(ty)) => ty,
                _ => return Ok(None),
            },
            Some(ty @ Type::List(_)) => ty,
            _ => return Ok(None),
        };
        let Type::List(elem) = ty else {
            return Ok(None);
        };
        self.copyable(ty)?;
        // 左边借着的时候算右边：右边不能移走或改动它。
        let mut frame = loans.clone();
        let sides = [(left, types.0), (right, types.1)];
        if op == "*" {
            if is_list(types.0) && is_list(types.1) {
                return Err("type mismatch: * repeats a list a number of times, but both sides are lists; use a loop to multiply them item by item".into());
            }
            if !immutable(elem.ty(), self.structs) {
                return Err(format!(
                    "type mismatch: * would put the same {} in the list several times, and in Python changing one would change them all; build each one, such as [[0] * 3 for _ in range(2)]",
                    type_text(elem.ty(), self.structs)
                ));
            }
        }
        for (side, found) in sides {
            if literal_sequence(side) {
                self.expr(side, ty, &mut frame)?;
                continue;
            }
            let found = match found {
                Some(found) => found,
                None => self.value_type(side)?,
            };
            if op == "*" && !matches!(found, Type::List(_)) {
                if found != Type::Int {
                    return Err(format!(
                        "type mismatch: * repeats a list a whole number of times, but the other side is {}",
                        type_text(found, self.structs)
                    ));
                }
                self.expr(side, Type::Int, &mut frame)?;
                continue;
            }
            if !matches!(found, Type::List(_)) {
                return Err(format!(
                    "type mismatch: + joins two lists, but one side is {}; to add one item, write xs + [x] or xs.append(x)",
                    type_text(found, self.structs)
                ));
            }
            if found != ty {
                return Err(
                    if is_list(types.0) && is_list(types.1) && op == "+" && types.0 != types.1 {
                        format!(
                        "type mismatch: + joins two lists of the same type; the left is {} and the right is {}",
                        type_text(types.0.expect("checked list"), self.structs),
                        type_text(types.1.expect("checked list"), self.structs)
                    )
                    } else {
                        self.mismatch(found, ty)
                    },
                );
            }
            let shared = borrow_of(ty, false).unwrap_or(ty);
            let place = self.placed(side)?.into_owned();
            match auto_borrow(&place) {
                Some(borrow) => self.expr(&borrow, shared, &mut frame)?,
                None if matches!(place, Expr::Borrow(..) | Expr::BorrowIndex(..)) => {
                    self.expr(&place, shared, &mut frame)?;
                }
                None if crate::collections::lent(self, side)
                    || crate::collections::inner_borrow(self, side) =>
                {
                    self.expr(side, shared, &mut frame)?;
                }
                None => self.expr(side, ty, &mut frame)?,
            }
        }
        if expected != ty {
            return Err(self.mismatch(ty, expected));
        }
        Ok(Some(()))
    }
    /// 复制得了吗：接口值里装的可能复制不了，C 句柄复制了会关两次。
    fn copyable(&self, ty: Type) -> Result<(), String> {
        if holds_interface(ty, self.structs) {
            return Err(
                "an interface value cannot be copied: the value inside may not be copyable; pass it as &value to share it"
                    .into(),
            );
        }
        if holds_handle(ty, self.structs) {
            return Err(
                "a C handle cannot be copied: two copies would close it twice; pass it as &value to share it"
                    .into(),
            );
        }
        Ok(())
    }
    /// 二元运算两边一个是 i64、一个是 f64 时的报错：没有隐式转换。
    fn mixed(&self, op: &str, left: &Expr, right: &Expr) -> Option<String> {
        let types = (self.ty(left).ok()?, self.ty(right).ok()?);
        if op == "+" && matches!(types.0, Type::Int | Type::Float) && is_text(types.1) {
            return Some("type mismatch: + adds two numbers or joins two strings; write f\"{n}{s}\" to join a number and a string".into());
        }
        if !matches!(types, (Type::Int, Type::Float) | (Type::Float, Type::Int)) {
            return None;
        }
        let literal = |expr: &Expr| match expr {
            Expr::Int(value) => Some(*value),
            _ => None,
        };
        Some(match literal(left).or(literal(right)) {
            Some(value) => format!(
                "type mismatch: {op} mixes i64 and f64; write the integer {value} as {value}.0"
            ),
            None => format!(
                "type mismatch: {op} mixes i64 and f64; convert one side with f64(n) or i64(x)"
            ),
        })
    }
    /// 字符串运算（`+`、比较）与插值读取的操作数：变量、字段与元素只读，临时值移入。
    fn text_operand(
        &mut self,
        expr: &Expr,
        loans: &mut BTreeMap<String, Type>,
    ) -> Result<(), String> {
        let expr = &*self.placed(expr)?;
        match expr {
            Expr::Variable(name) if is_text(self.binding(name)?.ty) => Ok(()),
            Expr::Field(_, _) if self.ty(expr)? == Type::Owned => Ok(()),
            Expr::Borrow(_, _) => self.expr(expr, Type::Shared, &mut loans.clone()),
            Expr::Index(local, index)
                if self.ty(expr)? == Type::Owned && self.place(local)?.1.container().is_some() =>
            {
                self.expr(
                    &Expr::BorrowIndex(local.clone(), index.clone(), String::new(), false),
                    Type::Shared,
                    &mut loans.clone(),
                )
            }
            Expr::IndexField(local, index, field) if self.ty(expr)? == Type::Owned => self.expr(
                &Expr::BorrowIndex(local.clone(), index.clone(), field.clone(), false),
                Type::Shared,
                &mut loans.clone(),
            ),
            _ if self.ty(expr)? == Type::Owned => self.expr(expr, Type::Owned, loans),
            _ => Err(
                "type mismatch: expected a string; to join other values, write f\"{s}{n}\"".into(),
            ),
        }
    }
    fn expr(
        &mut self,
        expr: &Expr,
        expected: Type,
        loans: &mut BTreeMap<String, Type>,
    ) -> Result<(), String> {
        // 条件里已经是 bool 的值照原样检查。
        if let Expr::Unary('b', value) = expr {
            self.tested(expr);
            if matches!(self.ty(value), Ok(Type::Bool)) {
                return self.expr(value, expected, loans);
            }
        }
        if let Some(whole) = whole(self, expr, expected) {
            return self.expr(&whole, expected, loans);
        }
        if !expected.is_reference() && crate::collections::inner_borrow(self, expr) {
            return Err(crate::collections::INNER_BORROW.into());
        }
        if let Some(call) = self.string_call(expr)? {
            return self.expr(&call, expected, loans);
        }
        // 期望接口值的位置给了具体类型的值：按具体类型检查（值被移进接口值），生成器负责装箱。
        if let Type::Record(interface) = expected {
            if struct_of(interface, self.structs).is_some_and(|(_, s)| s.interface) {
                if let Ok(Type::Record(concrete)) = self.ty(expr) {
                    if concrete != interface {
                        implements(self.functions, Type::Record(concrete), interface)?;
                        return self.expr(expr, Type::Record(concrete), loans);
                    }
                }
            }
        }
        // 期望 `Option[T]` 的位置给了 `T` 的值（`pick(b=5)`、`Task(due="today")`）：按
        // `Option.Some(值)` 检查，生成器做同样的改写。
        if let Some(wrapped) = auto_some(expr, || self.ty(expr).ok(), expected) {
            return self.expr(&wrapped, expected, loans);
        }
        // 期望 f64 的位置给整数（`let x: f64 = 1`、`area(2)`）：与 Python 一样当小数用。
        // C 侧这些位置都是赋值、带原型的参数、return 或字段初始化，int64_t 自动转成 double。
        if expected == Type::Float && matches!(self.ty(expr), Ok(Type::Int)) {
            return self.expr(expr, Type::Int, loans);
        }
        // 只读借用参数：变量、字段与元素自动借用（`show(name)` 等于 `show(&name)`）。
        if temporary_borrow(expected).is_some() {
            if let Some(borrow) = auto_borrow(expr) {
                return self.expr(&borrow, expected, loans);
            }
        }
        // 求出来的值（调用结果、字符串拼接、if/match 的值）借给只读借用参数：先成为临时值，
        // 语句结束时释放，例如 `string.parse_i64(string.trim(&line))`、`total(&xs.slice(0, 2))`。
        if let Some(owned) = temporary_borrow(expected) {
            // 元组字面量借给 `&(string, i64)`：`(name, 1) in seen`、`d[(name, 1)]` 只看一眼，
            // 里面的变量之后照样能用，所以各项也只借用。
            if let (Expr::Tuple(items), Some(fields)) =
                (expr, tuple_id(owned).and_then(tuple_fields))
            {
                tuple_size(&fields, items)?;
                for (item, field) in items.iter().zip(fields) {
                    let wanted = match lent_item(item, field, |item| self.ty(item).ok()) {
                        true => borrow_of(field, false).unwrap_or(field),
                        false => field,
                    };
                    self.expr(item, wanted, loans)?;
                }
                return Ok(());
            }
            if produces_value(expr)
                && !crate::collections::lent(self, expr)
                && self.value_type(expr).is_ok_and(|ty| ty == owned)
            {
                return self.expr(expr, owned, loans);
            }
            // 列表字面量借给 `&[T]`：`", ".join(["a", "b"])`、`total([1, 2])`。
            if matches!(expr, Expr::Array(_)) && matches!(owned, Type::List(_)) {
                return self.expr(expr, owned, loans);
            }
            // 字典字面量借给 `&{K: V}`：`show(extra={})`，默认值 `= {}` 也是这样传进来的。
            // 空的 `set()` 也是它。
            if matches!(expr, Expr::MapLit(entries)
                if matches!(owned, Type::Map(_, value) if value != SET || entries.is_empty()))
            {
                return self.expr(expr, owned, loans);
            }
        }
        match expr {
            Expr::FnRef(name) => {
                let generic = self
                    .functions
                    .get(name)
                    .is_some_and(|function| !function.generics.is_empty());
                let name = &match expected {
                    Type::Func(id) | Type::FuncRef(id) if generic => {
                        generic_value(self.functions, name, id)?
                    }
                    _ => name.clone(),
                };
                let Type::Func(found) = self.fn_value(name)? else {
                    unreachable!("function value")
                };
                let short = name.rsplit(':').next().unwrap_or(name);
                match expected {
                    Type::Func(id) | Type::FuncRef(id) if id == found => Ok(()),
                    Type::Func(id) | Type::FuncRef(id)
                        if func_error(found).is_some() && func_error(id).is_none() =>
                    {
                        Err(format!(
                            "type mismatch: {short} can fail, but the expected function type has no !E; add the error type, such as fn(&string) -> i64!string"
                        ))
                    }
                    _ => Err(format!(
                        "type mismatch: {short} has a different function type"
                    )),
                }
            }
            Expr::Variable(name) if matches!(expected, Type::Func(_) | Type::FuncRef(_)) => {
                if let Some(captures) = self.closures.get(name).cloned() {
                    self.capture_loans(name, &captures, loans)?;
                }
                match (self.binding(name)?.ty, expected) {
                    (Type::Func(a), Type::Func(b) | Type::FuncRef(b))
                    | (Type::FuncRef(a), Type::FuncRef(b))
                        if a == b =>
                    {
                        Ok(())
                    }
                    (Type::FuncRef(_), Type::Func(_)) if self.closures.contains_key(name) => {
                        Err(format!(
                            "borrow escape: {name} uses local variables of this function, so it can only be called or passed as an argument, not stored or returned"
                        ))
                    }
                    (Type::FuncRef(_), Type::Func(_)) => Err(format!(
                        "borrow escape: {name} may capture local variables of its caller; it can only be called or passed as an argument"
                    )),
                    _ => Err(format!("type mismatch: {name} has a different function type")),
                }
            }
            Expr::Lambda(params, result, body) => {
                let hint = match expected {
                    Type::Func(id) | Type::FuncRef(id) => {
                        let (types, result) = func_sig(id);
                        Some((types, Some(result), func_error(id)))
                    }
                    _ => {
                        return Err(
                            "type mismatch: an anonymous fn is a function value, but another type is expected"
                                .into(),
                        )
                    }
                };
                let (id, captures) = self.lambda(params, *result, body, hint)?;
                if !matches!(expected, Type::Func(want) | Type::FuncRef(want) if want == id) {
                    return Err("type mismatch: this fn has a different function type".into());
                }
                if matches!(expected, Type::Func(_)) && !captures.is_empty() {
                    return Err(format!(
                        "borrow escape: this fn uses the local variable {}, so it can only be passed directly as an argument or bound with let",
                        captures[0].0
                    ));
                }
                self.capture_loans("this fn", &captures, loans)
            }
            Expr::Apply(path, args) => self.apply(path, args, expected, loans),
            Expr::Invoke(callee, args) => {
                let ty = self.value_type(callee)?;
                let (Type::Func(id) | Type::FuncRef(id)) = ty else {
                    return Err("type mismatch: only a function value can be called".into());
                };
                if func_error(id).is_some() {
                    return Err(
                        "fallible call this function value must be handled with ? or catch".into(),
                    );
                }
                let (params, result) = func_sig(id);
                // 被调用的值先求出来（函数值按值复制），实参在同一个调用帧里检查。
                let mut frame = loans.clone();
                self.expr(callee, ty, &mut frame)?;
                let callee = Function {
                    public: true,
                    params: params.into_iter().map(|ty| (String::new(), ty)).collect(),
                    result,
                    error: None,
                    body: Vec::new(),
                    position: self.position,
                    builtin: false,
                    generics: Vec::new(),
                    external: false,
                    wrapping: false,
                    defaults: Vec::new(),
                    dispatch: false,
                    bounds: Vec::new(),
                };
                self.call("this function value", &callee, args, expected, &mut frame)
            }
            Expr::Method(..) if self.field_call(expr).is_some() => {
                let (path, args) = self.field_call(expr).expect("field call");
                self.apply(&path, &args, expected, loans)
            }
            _ if self.record_call(expr) => {
                let (name, args) = self.call_target(expr)?.expect("record method");
                let callee = self.functions[&name].clone();
                if callee.error.is_some() {
                    return Err(format!("fallible call {name} must be handled with ?"));
                }
                self.call(&name, &callee, &args, expected, loans)
            }
            Expr::Record(name, _)
                if self
                    .structs
                    .get(name)
                    .is_some_and(|s| !s.variants.is_empty()) =>
            {
                let short = name.rsplit(':').next().unwrap_or(name);
                Err(format!(
                    "type mismatch: {short} is an enum; construct a variant with {short}.Variant(...)"
                ))
            }
            Expr::Variant(name, variant, args) => {
                let short = name.rsplit(':').next().unwrap_or(name);
                if self
                    .structs
                    .get(name)
                    .ok_or_else(|| format!("unknown struct {name}"))?
                    .variants
                    .is_empty()
                {
                    return Err(format!("type mismatch: {short} is a struct, not an enum"));
                }
                let (id, declaration) = self.constructor(expr, Some(expected))?;
                if expected != Type::Record(id) {
                    return Err(format!("type mismatch: {short}.{variant} is a {short}"));
                }
                let (_, first, count) = declaration
                    .variants
                    .iter()
                    .find(|(other, _, _)| other == variant)
                    .ok_or_else(|| unknown_variant(declaration, short, variant))?;
                if args.len() != *count {
                    return Err(format!(
                        "argument count mismatch for {short}.{variant}: it takes {count} value(s)"
                    ));
                }
                let fields = declaration.fields[*first..first + count].to_vec();
                for (arg, (_, ty)) in args.iter().zip(&fields) {
                    self.expr(arg, *ty, loans)?;
                }
                Ok(())
            }
            Expr::Match(scrutinee, arms) => {
                if expected.is_reference() || matches!(expected, Type::ArrayInt(_) | Type::Unit) {
                    return Err(
                        "type mismatch: a match expression produces an owned value, not a borrow or fixed array"
                            .into(),
                    );
                }
                let (id, root) = self.scrutinee(scrutinee, loans)?;
                self.arms_cover(id, arms.iter().map(|(pattern, _)| pattern))?;
                let before = self.locals.clone();
                let mut states = Vec::new();
                for (pattern, value) in arms {
                    self.locals = before.clone();
                    let bindings = self.arm_bindings(id, pattern, false)?;
                    for (name, ty) in &bindings {
                        self.locals.insert(
                            name.clone(),
                            Binding {
                                ty: *ty,
                                mutable: false,
                                live: true,
                                origin: None,
                            },
                        );
                    }
                    if let Some(place) = &root {
                        self.hold(place.clone(), Hold::Shared);
                    }
                    self.expr(value, expected, &mut loans.clone())?;
                    if root.is_some() {
                        self.frozen.pop();
                    }
                    for (name, _) in &bindings {
                        self.locals.remove(name);
                    }
                    states.push(self.locals.clone());
                }
                self.locals = before;
                for (name, binding) in &mut self.locals {
                    binding.live &= states.iter().all(|state| state[name].live);
                }
                Ok(())
            }
            Expr::Record(name, fields) => {
                let (id, declaration) = self.constructor(expr, Some(expected))?;
                if expected != Type::Record(id) {
                    return Err(self.mismatch(Type::Record(id), expected));
                }
                let declaration = declaration.fields.clone();
                let mut seen = BTreeSet::new();
                for (field, value) in fields {
                    if !seen.insert(field) {
                        return Err(format!("duplicate initializer {field}"));
                    }
                    let ty = declaration
                        .iter()
                        .find(|(n, _)| n == field)
                        .ok_or_else(|| {
                            let short = name.rsplit(':').next().unwrap_or(name);
                            unknown_field(&self.structs[name], short, name, field)
                        })?
                        .1;
                    self.expr(value, ty, loans)?;
                }
                let missing: Vec<&str> = declaration
                    .iter()
                    .map(|(field, _)| field)
                    .filter(|field| !seen.contains(field))
                    .map(String::as_str)
                    .collect();
                if !missing.is_empty() {
                    return Err(format!("missing struct field {}", missing.join(", ")));
                }
                Ok(())
            }
            Expr::SetLit(items) => {
                let Type::Map(key, SET) = expected else {
                    return Err("type mismatch: unexpected set literal".into());
                };
                // 每个值复制一份放进集合，原来的变量照样能用。
                for item in items {
                    self.expr(item, key.key_arg(), &mut loans.clone())?;
                }
                Ok(())
            }
            Expr::MapLit(entries) => {
                let Type::Map(key, value) = expected else {
                    return Err(match self.ty(expr) {
                        Ok(found) => self.mismatch(found, expected),
                        Err(error) => error,
                    });
                };
                // 键复制一份放进字典，值移进去。算值的时候键还借着。
                for (k, v) in entries {
                    let mut entry = loans.clone();
                    self.expr(k, key.key_arg(), &mut entry)?;
                    self.expr(v, value.ty(), &mut entry)?;
                }
                Ok(())
            }
            Expr::Array(values) if matches!(expected, Type::List(_)) => {
                let Type::List(elem) = expected else {
                    unreachable!()
                };
                for value in values {
                    self.expr(value, elem.ty(), loans)?;
                }
                Ok(())
            }
            Expr::Array(values) => {
                if !matches!(expected, Type::ArrayInt(n) if n == values.len()) {
                    return Err(match self.ty(expr) {
                        Ok(found @ Type::List(_)) => self.mismatch(found, expected),
                        _ => "array length or element type mismatch".into(),
                    });
                }
                for value in values {
                    self.expr(value, Type::Int, loans)?;
                }
                Ok(())
            }
            Expr::Index(local, index) if self.place(local)?.1.container().is_some() => {
                let (_, elem) = Self::subscript(self.container(local, false, loans)?);
                // 读出一个字符串元素（`let arg = args[i]`）得到它的副本，列表不变；纯数据的结构体
                // 元素同样按值复制。
                if (elem == Elem::Str && expected == Type::Owned) || copied(elem.ty()) {
                    if elem.ty() != expected {
                        return Err("type mismatch: element type differs".into());
                    }
                    return self.index(local, index, loans);
                }
                if elem == Elem::Str {
                    return Err(format!(
                        "cannot move a string out of {local}[..]; borrow it with &{local}[..] or copy it with string.copy(&{local}[..])"
                    ));
                }
                if let Elem::Record(_) = elem {
                    return Err(format!(
                        "cannot move a struct out of {local}[..]; borrow it with &{local}[..] or read a field with {local}[..].field"
                    ));
                }
                if let Elem::Nested(_) = elem {
                    return Err(format!(
                        "cannot move a list or map out of {local}[..]; borrow it with &{local}[..], call methods such as {local}[..].len(), or read an element with {local}[i][j]"
                    ));
                }
                if elem.ty() != expected {
                    return Err("type mismatch: element type differs".into());
                }
                self.index(local, index, loans)
            }
            Expr::IndexField(path, index, field) => {
                let (_, target) = self.element(path, field)?;
                if target != expected {
                    return Err("field type mismatch".into());
                }
                // 字符串字段读出来是副本；数字、布尔与纯数据结构体按值复制。
                if !copied(target) && target != Type::Owned {
                    return Err(format!(
                        "owned field moves are not supported; borrow it with &{path}[..].{field}"
                    ));
                }
                self.container(path, false, loans)?;
                self.index(path, index, loans)
            }
            Expr::Index(local, index) => {
                if expected != Type::Int {
                    return Err("type mismatch: array indexing returns i64".into());
                }
                let length = match self.binding(local)?.ty {
                    Type::ArrayInt(length) => length,
                    _ => return Err("index requires an array or list".into()),
                };
                if let Expr::Int(value) = index.as_ref() {
                    // 与 Python 相同，负下标从末尾数：-1 是最后一个。
                    if (*value as i128) < -(length as i128) || (*value as i128) >= length as i128 {
                        return Err("array index out of bounds".into());
                    }
                }
                self.expr(index, Type::Int, loans)
            }
            Expr::Field(root, _) => {
                if self.ty(expr)? != expected {
                    return Err("field type mismatch".into());
                }
                // 字符串字段读出来是副本（`let why = c.error`），结构体不变；纯数据的值按值复制。
                // 列表、字典与其他结构体字段从自己拥有的局部结构体里移出来（`store.tasks`），
                // 这会用掉整个结构体，其余字段照常释放；借来的结构体不能移出字段。
                if !copied(expected)
                    && matches!(expected, Type::Record(_) | Type::List(_) | Type::Map(_, _))
                {
                    let owner = self.binding(root)?.ty;
                    if matches!(owner, Type::Record(_)) {
                        if loans.contains_key(root.as_str()) {
                            return Err(format!(
                                "borrow conflict: cannot move a field of {root} during a borrow"
                            ));
                        }
                        self.thawed(root)?;
                        self.locals.get_mut(root.as_str()).expect("bound").live = false;
                        return Ok(());
                    }
                    return Err("owned field moves are not supported; borrow the field, or copy it with copy(&x.field)".into());
                }
                Ok(())
            }
            Expr::Variable(_name) if matches!(expected, Type::ArrayInt(_)) => {
                Err("array values cannot be moved or copied yet".into())
            }
            Expr::Variable(name) if matches!(expected, Type::Record(_)) => {
                let ty = self.binding(name)?.ty;
                // 借来的纯数据值和改不了的值，在要值的地方自动复制（`today` 是 `&Date` 参数时，
                // `let d = today`），同字符串。
                if (copied(expected) || immutable(expected, self.structs))
                    && matches!((ty, expected), (Type::RecordRef(a, _), Type::Record(b)) if a == b)
                {
                    return Ok(());
                }
                if ty.is_reference() {
                    return Err(format!("cannot move borrowed value {name}"));
                }
                if ty != expected {
                    return Err(self.mismatch(ty, expected));
                }
                if copied(ty) {
                    return Ok(());
                }
                if loans.contains_key(name) && !self.reuse(name) {
                    return Err("borrow conflict".into());
                }
                self.take(name)
            }
            Expr::Variable(name) if matches!(expected, Type::List(_) | Type::Map(_, _)) => {
                let ty = self.binding(name)?.ty;
                if ty.is_reference() {
                    return Err(format!("cannot move borrowed value {name}"));
                }
                if ty != expected {
                    return Err("type mismatch: container element types differ".into());
                }
                if loans.contains_key(name) {
                    return Err(format!(
                        "borrow conflict: cannot move {name} during a borrow"
                    ));
                }
                self.thawed(name)?;
                self.locals.get_mut(name).unwrap().live = false;
                Ok(())
            }
            Expr::StringEqual(left, right) => {
                if expected != Type::Bool {
                    return Err("equal returns bool".into());
                }
                let mut frame = loans.clone();
                self.expr(left, Type::Shared, &mut frame)?;
                self.expr(right, Type::Shared, &mut frame)
            }
            Expr::ByteLen(value) => {
                if expected != Type::Int {
                    return Err("byte_len returns i64".into());
                }
                self.expr(value, Type::Shared, &mut loans.clone())
            }
            Expr::CharLen(value) => {
                if expected != Type::Int {
                    return Err("char_len returns i64".into());
                }
                self.expr(value, Type::Shared, &mut loans.clone())
            }
            Expr::Format(segments) if expected == Type::Owned => {
                for segment in segments {
                    // `{x:.2f}`：先确认格式说明与值的类型搭，再按普通段检查里面的值。
                    let segment = match segment {
                        Expr::Formatted(inner, spec) => {
                            self.format_type(inner, spec)?;
                            &**inner
                        }
                        other => other,
                    };
                    // 结构体、列表与字典按 println 的格式插入，同样只读。
                    let value = self.value_type(segment)?;
                    if compound(value) {
                        self.read(segment, value, loans)?;
                        continue;
                    }
                    // 插值只读取变量、字段与元素，不移动；其他表达式求值后插入。
                    let ty = self.ty(segment)?;
                    if !matches!(
                        ty,
                        Type::Owned
                            | Type::Shared
                            | Type::Mutable
                            | Type::Int
                            | Type::Float
                            | Type::Bool
                    ) {
                        return Err("cannot interpolate this value".into());
                    }
                    match segment {
                        Expr::Text(_) | Expr::Variable(_) | Expr::Field(_, _) => {}
                        _ if is_text(ty) => self.text_operand(segment, loans)?,
                        _ => self.expr(segment, ty, &mut loans.clone())?,
                    }
                }
                Ok(())
            }
            Expr::If(condition, yes, no) => {
                if expected.is_reference() || matches!(expected, Type::ArrayInt(_) | Type::Unit) {
                    return Err(
                        "type mismatch: an if expression produces an owned value, not a borrow or fixed array"
                            .into(),
                    );
                }
                self.expr(condition, Type::Bool, loans)?;
                let before = self.locals.clone();
                self.expr(yes, expected, &mut loans.clone())?;
                let after_yes = std::mem::replace(&mut self.locals, before);
                self.expr(no, expected, &mut loans.clone())?;
                for (name, binding) in &mut self.locals {
                    binding.live &= after_yes.get(name).is_none_or(|other| other.live);
                }
                Ok(())
            }
            Expr::Text(_) if expected == Type::Owned => Ok(()),
            // 字面量与插值可以直接传给 `&string` 参数：借用一个只活到语句结束的临时字符串。
            Expr::Text(_) | Expr::Format(_) if expected == Type::Shared => {
                self.expr(expr, Type::Owned, loans)
            }
            Expr::Int(_) if expected == Type::Int => Ok(()),
            Expr::Float(_) if expected == Type::Float => Ok(()),
            Expr::Bool(_) if expected == Type::Bool => Ok(()),
            Expr::Int(value) if expected == Type::Float => Err(format!(
                "type mismatch: expected f64, found the integer {value}; write {value}.0"
            )),
            Expr::Float(_) if expected == Type::Int => {
                Err("type mismatch: expected i64, found an f64 literal; convert with i64(x)".into())
            }
            Expr::Variable(name) if matches!(expected, Type::Int | Type::Float | Type::Bool) => {
                match (self.binding(name)?.ty, expected) {
                    (found, expected) if found == expected => Ok(()),
                    (Type::Int, Type::Float) => Err(format!(
                        "type mismatch: {name} is i64 but f64 is expected; convert with f64({name})"
                    )),
                    (Type::Float, Type::Int) => Err(format!(
                        "type mismatch: {name} is f64 but i64 is expected; convert with i64({name})"
                    )),
                    (found, expected) => Err(self.mismatch(found, expected)),
                }
            }
            Expr::Unary(op, value) => {
                if let Some(call) = self.negated(*op, value) {
                    return self.expr(&call, expected, loans);
                }
                let ty = match op {
                    '!' => Type::Bool,
                    '~' => Type::Int,
                    'f' => {
                        if expected != Type::Float {
                            return Err(self.mismatch(Type::Float, expected));
                        }
                        return self.expr(value, Type::Int, loans);
                    }
                    _ => numeric(self.ty(value)?),
                };
                if *op == '~' && self.ty(value)? != Type::Int {
                    return Err("type mismatch: ~ requires an i64 operand".into());
                }
                if expected != ty {
                    return Err(self.mismatch(ty, expected));
                }
                self.expr(value, ty, loans)
            }
            Expr::Binary(op, left, right) => {
                if let Some(call) = self.overloaded(op, left, right) {
                    return self.expr(&call, expected, loans);
                }
                if self.sequence(op, left, right, expected, loans)?.is_some() {
                    return Ok(());
                }
                // 左边自己看不出类型时（`Option.None == x`）不在这里报错，后面按另一边的类型检查。
                let left_ty = self.value_type(left).ok();
                // 结构体可以自己定义运算符：报错里说出要定义的方法名。
                let define = match (left_ty, operator_method(op)) {
                    // == 和 != 没有 __eq__ 时逐项比较，不报错。
                    _ if matches!(op.as_str(), "==" | "!=") => String::new(),
                    (Some(Type::Record(_)), Some(method)) => {
                        format!("; define fn {method}(&self, other: ...) in the struct to use {op}")
                    }
                    _ => String::new(),
                };
                // `(1, "b") < (1, "c")`、`[1, 2] < [1, 3]`：逐项比较，同 Python。两边都只读，不移动。
                // 空的 `[]` 看不出类型，按另一边的。
                let right_ty = || self.value_type(right);
                if let (true, Some(ty)) = (
                    matches!(op.as_str(), "<" | "<=" | ">" | ">="),
                    left_ty
                        .or_else(|| right_ty().ok().filter(|_| empty_literal(left)))
                        .filter(|ty| compared_by_items(*ty)),
                ) {
                    let right_ty = if empty_literal(right) {
                        ty
                    } else {
                        right_ty()?
                    };
                    if right_ty != ty {
                        return Err(format!(
                            "type mismatch: {op} compares two {} of the same type; the left is {} and the right is {}",
                            items_kind(ty),
                            type_text(ty, self.structs),
                            type_text(right_ty, self.structs)
                        ));
                    }
                    items_order(self.structs, self.functions, ty, op, op)?;
                    if expected != Type::Bool {
                        return Err(self.mismatch(Type::Bool, expected));
                    }
                    self.read(left, ty, loans)?;
                    return self.read(right, ty, loans);
                }
                if matches!(op.as_str(), "<" | "<=" | ">" | ">=") && left_ty.is_some_and(compound) {
                    return Err(format!(
                        "type mismatch: {op} compares numbers, strings, tuples and lists; structs, enums and maps only support == and !={define}"
                    ));
                }
                if matches!(left_ty, Some(Type::Record(_))) && !define.is_empty() {
                    return Err(format!("type mismatch: {op} needs numbers{define}"));
                }
                if op == "%" && left_ty == Some(Type::Owned) {
                    return Err("type mismatch: % needs numbers, but the left side is a string; to put values into a string, write f\"{name}: {count}\"".into());
                }
                // `5 - p`：左边不是结构体，右边的结构体没有合适的反射方法（Python 的 __rsub__）。
                if !matches!(op.as_str(), "==" | "!=")
                    && !matches!(left_ty, Some(Type::Record(_) | Type::RecordRef(..)))
                {
                    if let (Ok(Type::Record(_) | Type::RecordRef(..)), Some(method)) =
                        (self.value_type(right), reflected_method(op))
                    {
                        return Err(format!(
                            "type mismatch: {op} needs numbers; define fn {method}(&self, other: ...) in the struct to use {op} with it on the right"
                        ));
                    }
                }
                // 结构体、枚举、列表、字典的 == / !=：逐项比较，两边都只读，不移动。一边自己看不出
                // 类型时（`x == Option.None`）按另一边的类型构造。
                let shared = match (self.value_type(left), self.value_type(right)) {
                    (Ok(ty), other) | (other, Ok(ty)) if compound(ty) => {
                        if other.as_ref().is_ok_and(|other| *other != ty) {
                            return Err(format!(
                                "type mismatch: {op} compares two values of the same type"
                            ));
                        }
                        Some(ty)
                    }
                    _ => None,
                };
                if let (true, Some(ty)) = (matches!(op.as_str(), "==" | "!="), shared) {
                    if expected != Type::Bool {
                        return Err(self.mismatch(Type::Bool, expected));
                    }
                    self.read(left, ty, loans)?;
                    return self.read(right, ty, loans);
                }
                if bitwise(op) {
                    if self.ty(left)? != Type::Int || self.ty(right)? != Type::Int {
                        return Err(format!(
                            "type mismatch: {op} requires i64 operands; combine conditions with and, or, not"
                        ));
                    }
                    if expected != Type::Int {
                        return Err(self.mismatch(Type::Int, expected));
                    }
                    self.expr(left, Type::Int, loans)?;
                    return self.expr(right, Type::Int, loans);
                }
                if let Some(error) = self.mixed(op, left, right) {
                    return Err(error);
                }
                if matches!(op.as_str(), "-" | "/" | "//" | "%") {
                    for side in [left, right] {
                        let found = self.value_type(side)?;
                        if matches!(found, Type::Owned | Type::List(_) | Type::Map(..)) {
                            return Err(format!(
                                "type mismatch: {op} needs numbers, but one side is {}",
                                type_text(found, self.structs)
                            ));
                        }
                    }
                }
                let ty = self.ty(expr)?;
                if expected != ty {
                    return Err(match (ty, expected) {
                        (Type::Int, Type::Float) => "type mismatch: this i64 expression is used as f64; convert it with f64(...)".into(),
                        (Type::Float, Type::Int) if op == "/" => "type mismatch: / always gives f64 (as in Python); use // for integer division".into(),
                        (Type::Float, Type::Int) => "type mismatch: this f64 expression is used as i64; convert it with i64(...)".into(),
                        _ => self.mismatch(ty, expected),
                    });
                }
                if matches!(op.as_str(), "&&" | "||") {
                    self.expr(left, Type::Bool, loans)?;
                    let before = self.locals.clone();
                    self.expr(right, Type::Bool, &mut loans.clone())?;
                    for (name, binding) in &mut self.locals {
                        binding.live &= before[name].live;
                    }
                    return Ok(());
                }
                let comparison = matches!(op.as_str(), "==" | "!=" | "<" | "<=" | ">" | ">=");
                if (op == "+" || comparison) && is_text(self.ty(left)?) {
                    // 字符串拼接与比较：两边都只读，不移动变量。
                    self.text_operand(left, loans)?;
                    return self.text_operand(right, loans);
                }
                // 同 Python：布尔也能比大小，false 排在 true 前面（`key=fn(t): t.done` 要用）。
                // 只限比较：`true + 1` 照样报错。
                let operand = match self.ty(left)? {
                    ty if matches!(op.as_str(), "==" | "!=") => ty,
                    Type::Bool if comparison => Type::Bool,
                    ty => numeric(ty),
                };
                if !matches!(operand, Type::Int | Type::Float | Type::Bool) {
                    return Err("comparison requires i64, f64, bool or string; structs, enums and maps only support == and !=".into());
                }
                self.expr(left, operand, loans)?;
                self.expr(right, operand, loans)
            }
            Expr::Variable(name) if expected == Type::Owned => {
                // 借用的字符串（参数、for 循环变量、借用局部）：复制一份，不移动。
                if matches!(self.binding(name)?.ty, Type::Shared | Type::Mutable) {
                    return Ok(());
                }
                match self.binding(name)?.ty {
                    Type::Owned => {}
                    ty if ty.is_reference() => {
                        return Err(format!("cannot move borrowed value {name}"))
                    }
                    ty => {
                        return Err(format!(
                            "type mismatch: {name} is {}, but string is expected",
                            type_text(ty, self.structs)
                        ))
                    }
                }
                if loans.contains_key(name) && !self.reuse(name) {
                    return Err(format!(
                        "borrow conflict: cannot move {name} during a borrow"
                    ));
                }
                self.take(name)
            }
            Expr::Variable(name) | Expr::Borrow(name, _) if expected.is_reference() => {
                // 借用的目标：`&string` 借字符串，`&[T]`、`&{K: V}` 借同类型的容器。
                let (want, Some(want_mutable)) = expected.borrowable().expect("reference type")
                else {
                    unreachable!("reference types are borrows")
                };
                let (root, ty) = self.place(name)?;
                // 位置本身已是借用（参数、for 循环变量）时，记下它是否允许修改。
                let Some((base, by_ref)) = ty.borrowable() else {
                    return Err("scalar references are not supported".into());
                };
                if base != want {
                    return Err(format!("borrow type mismatch for {name}"));
                }
                let requested = match expr {
                    Expr::Borrow(_, mutable) => *mutable,
                    _ if by_ref.is_some() => want_mutable,
                    _ => {
                        return Err(format!(
                            "expected explicit borrow of {name}; write &mut {name} to let the function change it"
                        ))
                    }
                };
                if requested != want_mutable {
                    return Err(format!("borrow type mismatch for {name}"));
                }
                if requested && !by_ref.unwrap_or(self.writable(&root)) {
                    let hint = self.immutable(&root);
                    return Err(format!(
                        "cannot mutably borrow immutable value {name}{hint}"
                    ));
                }
                if requested {
                    self.writable_path(name)?;
                    self.thawed(name)?;
                }
                if self
                    .lent(loans, &root)
                    .is_some_and(|old| old == Type::Mutable || requested)
                {
                    return Err(format!("borrow conflict: {name}"));
                }
                // ponytail: loans cover the root; split field loans if disjoint mutation is needed.
                self.lend(loans, &root, requested);
                Ok(())
            }
            Expr::BorrowIndex(path, index, field, mutable) => {
                if !expected.is_reference() {
                    return Err("borrow escape: references only belong in call arguments".into());
                }
                let (_, target) = self.element(path, field)?;
                let Some(borrowed) = borrow_of(target, *mutable) else {
                    return Err("scalar references are not supported".into());
                };
                if borrowed != expected {
                    return Err(format!("borrow type mismatch for {path}[..]"));
                }
                let item = element_path(path, field);
                self.container_for(path, mutable.then_some((&item, false)), loans)?;
                self.index(path, index, loans)?;
                self.lend(loans, path.split('.').next().unwrap_or(path), *mutable);
                Ok(())
            }
            Expr::Method(path, method, args) => {
                let (mutable, params, result) = self.method(path, method)?;
                self.not_lent(result, expected)?;
                if result != expected {
                    return Err(format!("return type mismatch for {path}.{method}"));
                }
                if params.len() != args.len() {
                    return Err(format!("argument count mismatch for {path}.{method}"));
                }
                // 参数先求值（与 C 侧一致），再借用接收者。
                let mut frame = loans.clone();
                for (arg, ty) in args.iter().zip(&params) {
                    self.expr(arg, *ty, &mut frame)?;
                }
                // 闭包在整个调用期间都读它捕获的变量：方法要改的容器不能被它读。
                let root = path.split('.').next().unwrap_or(path);
                if mutable
                    && args.iter().any(|arg| {
                        let mut roots = BTreeSet::new();
                        if let Expr::Lambda(_, _, body) = arg {
                            block_roots(body, &mut roots);
                        }
                        roots.contains(root)
                    })
                {
                    return Err(format!(
                        "borrow conflict: the fn reads {root} while .{method} changes it"
                    ));
                }
                // 交换两个元素：列表的长短、字典的键都不变。
                let change = match method == SWAP {
                    true => (element_path(path, ""), true),
                    false => (path.clone(), false),
                };
                self.container_for(path, mutable.then_some((&change.0, change.1)), loans)?;
                if result.is_reference() {
                    self.lend(loans, root, false);
                }
                Ok(())
            }
            // 调用结果（临时结构体）借给 `&T` 参数：只活到语句结束，比如 `make().norm()`。
            Expr::Call(_, _) | Expr::Try(_) | Expr::Chain(_, _, _) | Expr::WithTypes(_, _)
                if matches!(expected, Type::RecordRef(_, _)) =>
            {
                let owned = expected.borrowable().expect("reference").0;
                self.expr(expr, owned, loans)
            }
            Expr::Tuple(items) => {
                let fields = match expected {
                    Type::Record(id) => tuple_fields(id),
                    _ => None,
                };
                let Some(fields) = fields else {
                    return Err(self.mismatch(self.value_type(expr)?, expected));
                };
                tuple_size(&fields, items)?;
                for (item, field) in items.iter().zip(fields) {
                    self.expr(item, field, loans)?;
                }
                Ok(())
            }
            // 调用结果的字段：数字、纯数据值按值复制，字符串得到副本；结构体、列表、字典要先绑定。
            Expr::Chain(receiver, method, _) if call_field(method).is_some() => {
                let field = call_field(method).expect("guarded");
                let ty = self.ty(receiver)?;
                let found = self.field(ty, field)?;
                if found != expected {
                    return Err("field type mismatch".into());
                }
                if !copied(found) && found != Type::Owned {
                    return Err(format!(
                        "take a struct, list or map field from a call result by binding the result first: let value = ...; then use value.{field}"
                    ));
                }
                self.expr(receiver, ty, loans)
            }
            Expr::Chain(receiver, method, args) => {
                // 先求值调用结果（临时值，语句结束时释放），再求实参，然后调用方法。
                let ty = literal_list(self.ty(receiver)?, receiver);
                let (_, params, result) =
                    method_signature(ty, method).ok_or_else(|| self.chain_error(ty, method))?;
                if !matches!(ty, Type::List(_) | Type::Map(_, _)) {
                    return Err(self.chain_error(ty, method));
                }
                self.ordered_list(ty, method)?;
                if result != expected {
                    return Err(format!("return type mismatch for .{method}"));
                }
                if params.len() != args.len() {
                    return Err(format!("argument count mismatch for .{method}"));
                }
                self.expr(receiver, ty, loans)?;
                let mut frame = loans.clone();
                for (arg, ty) in args.iter().zip(&params) {
                    self.expr(arg, *ty, &mut frame)?;
                }
                Ok(())
            }
            Expr::ElementMethod(path, index, field, method, args) => {
                let (mutable, params, result) = self.element_method(path, field, method)?;
                self.not_lent(result, expected)?;
                if result != expected {
                    return Err(format!(
                        "return type mismatch for {path}[..].{field}.{method}"
                    ));
                }
                if params.len() != args.len() {
                    return Err(format!(
                        "argument count mismatch for {path}[..].{field}.{method}"
                    ));
                }
                // 参数、下标依次求值，最后借用接收者所在的容器。
                let mut frame = loans.clone();
                for (arg, ty) in args.iter().zip(&params) {
                    self.expr(arg, *ty, &mut frame)?;
                }
                self.index(path, index, loans)?;
                let item = element_path(path, field);
                let change = match method == SWAP {
                    true => (element_path(&item, ""), true),
                    false => (item, false),
                };
                self.container_for(path, mutable.then_some((&change.0, change.1)), loans)?;
                if result.is_reference() {
                    self.lend(loans, path.split('.').next().unwrap_or(path), false);
                }
                Ok(())
            }
            Expr::Call(name, args) if name == COPY => {
                let [arg] = args.as_slice() else {
                    return Err(
                        "argument count mismatch for copy: copy takes one borrowed value, such as copy(&x)"
                            .into(),
                    );
                };
                let ty = self.value_type(arg)?;
                self.copyable(ty)?;
                match ty {
                    Type::Owned | Type::Record(_) | Type::List(_) | Type::Map(_, _) => {}
                    Type::Int | Type::Float | Type::Bool
                        if self.generic
                            || hidden_item(arg) =>
                    {
                        if expected != ty {
                            return Err("type mismatch: copy returns a value of the borrowed type".into());
                        }
                        let value = match arg {
                            Expr::Borrow(path, _) => match path.split_once('.') {
                                Some((root, field)) => Expr::Field(root.into(), field.into()),
                                None => Expr::Variable(path.clone()),
                            },
                            Expr::BorrowIndex(path, index, field, false) if field.is_empty() => {
                                Expr::Index(path.clone(), index.clone())
                            }
                            Expr::BorrowIndex(path, index, field, false) => {
                                Expr::IndexField(path.clone(), index.clone(), field.clone())
                            }
                            other => other.clone(),
                        };
                        return self.expr(&value, ty, loans);
                    }
                    Type::Int | Type::Float | Type::Bool => {
                        return Err("type mismatch: copy is for strings, lists, maps, structs and enums; i64, f64 and bool values are already copied by assignment, such as let b = a".into())
                    }
                    _ => {
                        return Err(
                            "type mismatch: copy is for strings, lists, maps, structs and enums"
                                .into(),
                        )
                    }
                }
                let borrowed = matches!(
                    arg,
                    Expr::Borrow(_, false) | Expr::BorrowIndex(_, _, _, false)
                ) || self.ty(arg)?.is_reference();
                if !borrowed {
                    return Err(
                        "expected explicit borrow: write copy(&x), copy(&xs[i]) or copy(&p.field)"
                            .into(),
                    );
                }
                if expected != ty {
                    return Err("type mismatch: copy returns a value of the borrowed type".into());
                }
                self.read(arg, ty, loans)
            }
            Expr::Call(name, args) => {
                let name = &self.callee(name, args);
                if let Some(error) = self.generic_error(name, args) {
                    return Err(error);
                }
                let callee = self
                    .functions
                    .get(name)
                    .ok_or_else(|| format!("unknown function {name}"))?
                    .clone();
                // 会失败的调用必须先被 `?` 或 `catch` 处理，错误值不会静默丢弃。
                if callee.error.is_some() {
                    let short = called(name);
                    // `map(int, xs)`：实参都是展开出来的隐藏变量，没有地方写 `?`。
                    let mapped = !args.is_empty()
                        && args
                            .iter()
                            .all(|arg| matches!(arg, Expr::Variable(x) if x.starts_with("$x")));
                    return Err(match mapped {
                        true => format!("fallible call {short} must be handled with ?, and map and filter have no place for it; write a comprehension, such as [{short}(x)? for x in xs]"),
                        false => format!("fallible call {short} must be handled with ?"),
                    });
                }
                self.call(name, &callee, args, expected, loans)
            }
            Expr::WithTypes(types, inner) => match inner.as_ref() {
                Expr::Call(name, _) if name == COPY => {
                    Err("copy does not take type arguments".into())
                }
                Expr::Call(name, args) => {
                    let resolved = self.resolve_callee(name, args, types)?;
                    let callee = self
                        .functions
                        .get(&resolved)
                        .ok_or_else(|| format!("unknown function {resolved}"))?
                        .clone();
                    if callee.error.is_some() {
                        return Err(format!(
                            "fallible call {} must be handled with ?",
                            called(&resolved)
                        ));
                    }
                    self.call(&resolved, &callee, args, expected, loans)
                }
                Expr::Method(_, method, _)
                | Expr::ElementMethod(_, _, _, method, _)
                | Expr::Chain(_, method, _) => {
                    Err(format!("{method} does not take type arguments"))
                }
                Expr::Apply(path, _) => Err(format!("{path} does not take type arguments")),
                Expr::Invoke(..) => Err("this function value does not take type arguments".into()),
                _ => self.expr(inner, expected, loans),
            },
            Expr::Try(inner) => {
                if let Some((label, error, _)) = self.value_call(inner, expected, loans)? {
                    if Some(error) != self.error {
                        return Err(self.cannot_propagate(&label));
                    }
                    return Ok(());
                }
                let Some((name, args)) = self.call_target(inner)? else {
                    return Err("? requires a function call".into());
                };
                let (name, args) = (&name, &args);
                let callee = self
                    .functions
                    .get(name)
                    .ok_or_else(|| format!("unknown function {name}"))?
                    .clone();
                let error = callee.error.ok_or_else(|| {
                    format!(
                        "? requires a fallible call, but {} cannot fail",
                        called(name)
                    )
                })?;
                if Some(error) != self.error {
                    return Err(self.cannot_propagate(name));
                }
                self.call(name, &callee, args, expected, loans)
            }
            Expr::Catch(inner, binding, block) => {
                // `int(env.var("PORT") catch e: "8080")`：catch 的值是临时值，传给只读借用的参数时
                // 先按拥有的类型检查，再借出去（同普通调用的结果）。
                let expected = match expected {
                    Type::Shared => Type::Owned,
                    Type::RecordRef(id, false) => Type::Record(id),
                    Type::ListRef(elem, false) => Type::List(elem),
                    Type::MapRef(key, value, false) => Type::Map(key, value),
                    other => other,
                };
                let discarded = std::mem::take(&mut self.discarded);
                let at = self.position;
                let (name, error, success) = match self.value_call(inner, expected, loans)? {
                    Some(found) => found,
                    None => {
                        let Some((name, args)) = self.call_target(inner)? else {
                            return Err("catch requires a function call".into());
                        };
                        let callee = self
                            .functions
                            .get(&name)
                            .ok_or_else(|| format!("unknown function {name}"))?
                            .clone();
                        let error = callee.error.ok_or_else(|| {
                            format!(
                                "catch requires a fallible call, but {} cannot fail",
                                called(&name)
                            )
                        })?;
                        self.call(&name, &callee, &args, expected, loans)?;
                        (name, error, callee.result)
                    }
                };
                let name = &name;
                // 错误值只在 catch 的代码块里可见。嵌套的 `catch e: g() catch e: ...` 里，内层的 e
                // 遮住外层 catch 的 e，块结束后外层的照旧可用；普通局部变量不能被遮住。
                if self.locals.contains_key(binding) && !self.caught.contains(binding) {
                    return Err(format!("duplicate binding {binding}"));
                }
                let shadowed = self.locals.remove(binding);
                if shadowed.is_some() {
                    self.links = Links::default();
                }
                self.caught.push(binding.clone());
                self.locals.insert(
                    binding.clone(),
                    Binding {
                        ty: error,
                        mutable: false,
                        live: true,
                        origin: None,
                    },
                );
                // 多行的块以单独的值结尾：前面几行先执行，最后的值是出错时的值。
                if let Some((prefix, value, position)) = catch_tail(block) {
                    if success == Type::Unit {
                        return Err("the catch block ends with a value, but the call returns nothing for it to replace; remove the last line".into());
                    }
                    let prefix: Block = prefix.to_vec();
                    self.block_tail(&prefix, self.result, Some((value, success, position)))?;
                    self.position = at;
                    self.locals.remove(binding);
                    if let Some(outer) = shadowed.clone() {
                        self.locals.insert(binding.clone(), outer);
                    }
                    self.caught.pop();
                    return Ok(());
                }
                // `f() catch e: default`：块只有一个表达式、类型合乎成功值时，它就是出错时的值。
                if let Some(value) = catch_fallback(block) {
                    if success != Type::Unit
                        && (empty_fallback(value, success)
                            || self.ty(value).is_ok_and(|ty| fallback_fits(ty, success)))
                    {
                        let checked = self.expr(value, success, loans);
                        self.locals.remove(binding);
                        if let Some(outer) = shadowed.clone() {
                            self.locals.insert(binding.clone(), outer);
                        }
                        self.caught.pop();
                        return checked;
                    }
                }
                let before = self.locals.clone();
                let returned = self.block(block, self.result)?;
                self.position = at;
                self.locals.remove(binding);
                if let Some(outer) = shadowed.clone() {
                    self.locals.insert(binding.clone(), outer);
                }
                self.caught.pop();
                // 在循环里用 break / continue 收尾也算走完：控制流离开了这次调用所在的语句。
                let jumped = matches!(
                    block.last(),
                    Some((Instruction::Break | Instruction::Continue, _))
                );
                // 块以 return、fail、break、continue 收尾时，块里的移动只发生在离开的那条路上，
                // 不影响后面的代码（与 if 的分支一样）：`catch e: fail bad` 可以写好几次。
                if returned || jumped {
                    for (name, binding) in &before {
                        if let Some(current) = self.locals.get_mut(name) {
                            current.live = binding.live;
                        }
                    }
                }
                // 没有成功值的调用（`fs.remove(p) catch e:`）或单独成句、值没人用的调用：处理完错误
                // 可以接着往下走，块里移走的变量之后照旧算移走。值要用时块必须离开，否则表达式没有值。
                if !returned && !jumped && success != Type::Unit && !discarded {
                    return Err(format!("catch block for {name} must return a value"));
                }
                Ok(())
            }
            Expr::Collect(..) => self.collect(expr, expected, loans),
            Expr::Borrow(_, _) => {
                Err("borrow escape: references only belong in call arguments".into())
            }
            // 其他组合都是类型对不上：说出两边各是什么，例如给 &P 参数传了 5。
            _ => Err(match self.value_type(expr) {
                Ok(found) => self.mismatch(found, expected),
                Err(_) => "type mismatch".into(),
            }),
        }
    }
    /// 类型对不上时的报错：说出值是什么、这里要什么（借用参数说它借的类型）。
    fn mismatch(&self, found: Type, expected: Type) -> String {
        let wanted = expected.borrowable().map_or(expected, |(owned, _)| owned);
        let shown = type_text(found, self.structs);
        // `grid[r, c]`：列表里的列表要一层一层取。
        let hint = match wanted == Type::Int && shown.starts_with("(i64, ") {
            true => "; to index a list inside a list, write grid[row][column]",
            false => "",
        };
        format!(
            "type mismatch: this value is {shown}, but {} is expected{hint}",
            type_text(wanted, self.structs)
        )
    }
    /// 函数值（局部变量、参数、结构体字段）的错误类型。
    fn value_error(&self, path: &str) -> Result<Option<Type>, String> {
        match self.place(path)?.1 {
            Type::Func(id) | Type::FuncRef(id) => Ok(func_error(id)),
            _ => Ok(None),
        }
    }
    /// 二元运算的结果类型。左边的类型只算一次；右边只在整数遇到小数时才看（Python 的规则：
    /// 整数与小数混用、或者 `/`，结果是小数）。
    fn binary_ty(&self, op: &str, left: &Expr, right: &Expr) -> Result<Type, String> {
        let left_ty = self.ty(left);
        // `name or "guest"` 是两个值之一，类型同左边；两边都是 bool 时就是 bool。
        if op == "&&" || op == "||" {
            return left_ty.map(|ty| crate::desugar::chosen(op, ty, || self.ty(right).ok()));
        }
        // 两边的类型各算一次：重算会让 `t1 + t2 + t3 + ...` 变成指数级。
        let cell = std::cell::OnceCell::new();
        let right_ty = || cell.get_or_init(|| self.ty(right)).clone();
        if operator_method(op).is_some() {
            // 结果类型直接取方法声明的返回类型，不再按方法调用重算一遍。
            if let Some(result) = operator_result(
                self.structs,
                self.functions,
                op,
                left_ty.clone().ok(),
                &|| right_ty().ok(),
            ) {
                return Ok(result);
            }
        }
        let known = left_ty.clone().ok();
        if let Some(ty) = crate::collections::combined_type(op, left, known, &|| right_ty().ok()) {
            return Ok(ty);
        }
        if bitwise(op) {
            return Ok(Type::Int);
        }
        if !matches!(op, "+" | "-" | "*" | "/" | "//" | "%") {
            return Ok(Type::Bool);
        }
        let known = left_ty.clone().ok();
        if let Some(ty) = joined_type(op, left, right, known, &|| right_ty().ok()) {
            return Ok(ty);
        }
        let left_ty = left_ty?;
        if op == "+" && is_text(left_ty) {
            return Ok(Type::Owned);
        }
        let left_ty = numeric(left_ty);
        if left_ty == Type::Int && (op == "/" || right_ty() == Ok(Type::Float)) {
            return Ok(Type::Float);
        }
        Ok(left_ty)
    }
    /// `a - b` 的左边定义了合适的 `__sub__` 时按 `a.__sub__(b)` 检查；左边没有、右边定义了
    /// `__rsub__` 时按 `b.__rsub__(a)` 检查（见 `operator_target`）。
    fn overloaded(&self, op: &str, left: &Expr, right: &Expr) -> Option<Expr> {
        // and、or、in 这些没有方法：不用算类型。
        operator_method(op)?;
        let left_ty = self.value_type(left).ok();
        operator_call(
            self.structs,
            self.functions,
            op,
            left_ty,
            &|| self.value_type(right).ok(),
            left,
            right,
        )
    }
    /// `-x` 的 x 是定义了 `__neg__` 的结构体时，按 `x.__neg__()` 检查。
    fn negated(&self, op: char, value: &Expr) -> Option<Expr> {
        if op != '-' {
            return None;
        }
        let ty = self.value_type(value).ok()?;
        negation_call(self.structs, self.functions, ty, value)
    }
    /// `?` 传不出去：当前函数不会失败，或者错误类型对不上。两种情况各给一个改法。
    fn cannot_propagate(&self, name: &str) -> String {
        let name = called(name);
        if self.error.is_none() {
            format!(
                "? cannot propagate the error of {name}: this function can't fail; declare an error type, such as -> !string, or handle the error with catch"
            )
        } else {
            format!(
                "? cannot propagate the error of {name}: its error type differs from this function's; handle the error with catch"
            )
        }
    }
    /// `?`、`catch` 包着的是对函数值的调用（`f(x)?`、`steps[0](x) catch e:`）：检查调用，返回
    /// （显示用的名字, 错误类型, 结果类型）。不是函数值调用时返回 None，按普通调用处理。
    fn value_call(
        &mut self,
        inner: &Expr,
        expected: Type,
        loans: &mut BTreeMap<String, Type>,
    ) -> Result<Option<(String, Type, Type)>, String> {
        let (label, id, args) = match inner {
            Expr::Apply(path, args) => match self.place(path)?.1 {
                Type::Func(id) | Type::FuncRef(id) => (path.clone(), id, args),
                _ => return Ok(None),
            },
            Expr::Method(..) if self.field_call(inner).is_some() => {
                let (path, _) = self.field_call(inner).expect("field call");
                let Expr::Method(_, _, args) = inner else {
                    unreachable!("field call")
                };
                match self.place(&path)?.1 {
                    Type::Func(id) | Type::FuncRef(id) => (path, id, args),
                    _ => return Ok(None),
                }
            }
            Expr::Invoke(callee, args) => match self.value_type(callee)? {
                Type::Func(id) | Type::FuncRef(id) => {
                    self.expr(callee, Type::Func(id), loans)?;
                    ("this function value".to_owned(), id, args)
                }
                _ => return Err("type mismatch: only a function value can be called".into()),
            },
            _ => return Ok(None),
        };
        let Some(error) = func_error(id) else {
            return Err(format!("{label} cannot fail, so it needs no ? or catch"));
        };
        let mut frame = loans.clone();
        if let Some(captures) = self.closures.get(&label).cloned() {
            self.capture_loans(&label, &captures, &mut frame)?;
        }
        let (params, result) = func_sig(id);
        let callee = Function {
            public: true,
            params: params.into_iter().map(|ty| (String::new(), ty)).collect(),
            result,
            error: Some(error),
            body: Vec::new(),
            position: self.position,
            builtin: false,
            generics: Vec::new(),
            external: false,
            wrapping: false,
            defaults: Vec::new(),
            dispatch: false,
            bounds: Vec::new(),
        };
        self.call(&label, &callee, args, expected, &mut frame)?;
        Ok(Some((label, error, result)))
    }
    /// 调用函数值：参数与返回值按它的函数类型检查。
    fn apply(
        &mut self,
        path: &str,
        args: &[Expr],
        expected: Type,
        loans: &mut BTreeMap<String, Type>,
    ) -> Result<(), String> {
        let (params, result) = self.apply_sig(path)?;
        if self.value_error(path)?.is_some() {
            return Err(format!(
                "fallible call {path} must be handled with ? or catch"
            ));
        }
        // 闭包用到的变量只借到这次调用结束：`bump() + bump()`。
        let mut frame = loans.clone();
        if let Some(captures) = self.closures.get(path).cloned() {
            self.capture_loans(path, &captures, &mut frame)?;
        }
        let callee = Function {
            public: true,
            params: params.into_iter().map(|ty| (String::new(), ty)).collect(),
            result,
            error: None,
            body: Vec::new(),
            position: self.position,
            builtin: false,
            generics: Vec::new(),
            external: false,
            wrapping: false,
            defaults: Vec::new(),
            dispatch: false,
            bounds: Vec::new(),
        };
        self.call(path, &callee, args, expected, &mut frame)
    }
    fn call(
        &mut self,
        name: &str,
        callee: &Function,
        args: &[Expr],
        expected: Type,
        loans: &mut BTreeMap<String, Type>,
    ) -> Result<(), String> {
        if callee.result != expected {
            if name == "std/core:bytes_literal" {
                return Err(format!(
                    "type mismatch: b\"...\" is bytes, but {} is expected",
                    type_text(expected, self.structs)
                ));
            }
            return Err(format!("return type mismatch for {name}"));
        }
        if callee.params.len() != args.len() {
            return Err(format!("argument count mismatch for {name}"));
        }
        // Nested calls inherit outer loans; their own loans end when they return.
        let mut frame = loans.clone();
        for (arg, (_, ty)) in args.iter().zip(&callee.params) {
            self.expr(arg, *ty, &mut frame).map_err(|error| {
                match name == "std/json:dumps" && error.contains("Json is expected") {
                    true => "json.dumps takes a Json value; write json.encode(x)? for a list, dict or struct".into(),
                    false => error,
                }
            })?;
        }
        Ok(())
    }
    /// `let x = &place` 的类型：被借用的值的只读借用；数字与布尔按值读，类型就是它自己。
    fn local_borrow(&self, expr: &Expr) -> Result<Type, String> {
        let owned = match &*self.placed(expr)? {
            Expr::Borrow(path, _) => self.place(path)?.1,
            Expr::BorrowIndex(path, _, field, _) => self.element(path, field)?.1,
            _ => unreachable!("borrow expression"),
        };
        let owned = owned.borrowable().map_or(owned, |(owned, _)| owned);
        Ok(borrow_of(owned, false).unwrap_or(owned))
    }
    /// `let local = expr` 里值的类型。`for n in [3, 1, 2]:` 的隐藏变量是列表，元素类型看第一项。
    fn let_type(&self, local: &str, expr: &Expr) -> Result<Type, String> {
        if let Some(list) = crate::desugar::sequence(self, expr) {
            return self.let_type(local, &list?);
        }
        if matches!(
            expr,
            Expr::Borrow(_, false) | Expr::BorrowIndex(_, _, _, false)
        ) {
            return self.local_borrow(expr);
        }
        match loop_list(local, expr) {
            Some(first) => Ok(Type::List(
                elem_from(literal_list(self.ty(first)?, first))
                    .ok_or("unsupported list element type in for loop")?,
            )),
            // `let word = w`，w 是借来的字符串：复制一份。
            None => self.ty(expr).map(|ty| match is_text(ty) {
                true => Type::Owned,
                false => ty,
            }),
        }
    }
    /// `for` 走的容器：列表、字典、集合；字符串当成字符的列表。`m.items()` 里的 m 是用户自己的
    /// 结构体时返回 None，这时调用它的 items 方法。
    fn walked(&self, path: &str, walk: Walk) -> Result<Option<Type>, String> {
        let (_, ty) = self.place(path)?;
        if walk == Walk::Items {
            return Ok(map_items(ty).and(ty.container()));
        }
        if is_string(ty) {
            return Ok(Some(Type::List(Elem::Str)));
        }
        ty.container().map(Some).ok_or_else(|| {
            if path.starts_with("$for") {
                "type mismatch: for x in VALUE needs a list or map; to count, write a range such as for i in range(n)".to_owned()
            } else if ty == Type::Int {
                format!("type mismatch: {path} is not a list or map; to count, write for i in range({path})")
            } else {
                format!("type mismatch: {path} is not a list or map")
            }
        })
    }
    /// 循环结束：循环前的隐藏变量不再借用这些位置。
    fn thaw(&mut self, places: &mut Vec<String>) {
        for place in places.drain(..) {
            if let Some(at) = self.frozen.iter().rposition(|held| held.place == place) {
                self.frozen.remove(at);
            }
        }
    }
    /// 推导式里 `$emit` 的各个值的类型：沿着循环往里走，边走边登记循环变量。
    fn emitted(&mut self, body: &Block) -> Result<Vec<Type>, String> {
        let bind = |checker: &mut Self, name: &str, ty: Type| {
            checker.locals.insert(
                name.to_owned(),
                Binding {
                    ty,
                    mutable: false,
                    live: true,
                    origin: None,
                },
            );
        };
        for (instruction, position) in body {
            if *position != NO_POSITION {
                self.position = *position;
            }
            match instruction {
                Instruction::Call(Expr::Call(name, values)) if name == EMIT => {
                    return values.iter().map(|value| self.ty(value)).collect();
                }
                Instruction::Let(name, _, annotation, value) => {
                    let ty = match annotation {
                        Some(ty) => *ty,
                        None => self.let_type(name, value)?,
                    };
                    bind(self, name, ty);
                }
                Instruction::Unpack(names, _, value) => {
                    for (name, ty) in names.iter().zip(self.unpacked(value)?) {
                        bind(self, name, ty);
                    }
                }
                Instruction::If(condition, yes, _) => {
                    self.tested(condition);
                    return self.emitted(yes);
                }
                Instruction::For(name, _, _, nested) => {
                    bind(self, name, Type::Int);
                    return self.emitted(nested);
                }
                Instruction::Each(first, second, path, mutable, walk, nested) => {
                    let Some(container) = self.walked(path, *walk)? else {
                        return self.emitted(&items_call(first, second, path, nested));
                    };
                    let names = std::iter::once(first).chain(second);
                    let types = each_bindings(container, second.is_some(), *mutable, *walk)?;
                    for (name, (ty, _)) in names.zip(types) {
                        bind(self, name, ty);
                    }
                    return self.emitted(nested);
                }
                _ => {}
            }
        }
        Err("a comprehension needs a value".into())
    }
    /// `let (a, b) = 值` 里各项的类型；`&t` 的各项是只读借用（数字与布尔按值）。
    fn unpacked(&self, value: &Expr) -> Result<Vec<Type>, String> {
        let borrowed = matches!(value, Expr::Borrow(_, false));
        let ty = if borrowed {
            self.value_type(value)?
        } else {
            self.ty(value)?
        };
        let fields = match ty {
            Type::Record(id) => tuple_fields(id),
            _ => None,
        }
        .ok_or("type mismatch: let (a, b) = ... needs a tuple value")?;
        Ok(fields
            .into_iter()
            .map(|ty| match borrowed {
                true => borrow_of(ty, false).unwrap_or(ty),
                false => ty,
            })
            .collect())
    }
    /// 推导式：展开成代码块检查（它读写的外层变量不能正被同一条语句可变借用）。
    fn collect(
        &mut self,
        expr: &Expr,
        expected: Type,
        loans: &BTreeMap<String, Type>,
    ) -> Result<(), String> {
        let Expr::Collect(kind, name, body) = expr else {
            unreachable!("comprehension")
        };
        let types = self.fork().emitted(body)?;
        let found = collect_type(*kind, &types)?;
        let ty = match collect_fits(*kind, expected) {
            true => expected,
            false if found == expected => found,
            false => return Err(self.mismatch(found, expected)),
        };
        let copies: Vec<bool> = types.iter().map(|ty| copied_item(*ty)).collect();
        let block = collected(self, *kind, name, ty, &copies, body);
        let mut roots = BTreeSet::new();
        block_roots(body, &mut roots);
        let written = self.written.take();
        let tail = Expr::Variable(name.clone());
        let position = self.position;
        let checked = self.block_tail(&block, self.result, Some((&tail, ty, position)));
        let wrote = self.written.replace(written);
        self.written.borrow_mut().extend(wrote.iter().cloned());
        checked?;
        self.position = position;
        site_at(position);
        for name in roots {
            let conflict = match self.lent(loans, &name) {
                Some(Type::Mutable) => true,
                Some(_) => wrote.contains(&name),
                None => false,
            };
            if conflict {
                return Err(format!("borrow conflict: {name}"));
            }
        }
        Ok(())
    }
    fn block(&mut self, body: &Block, result: Type) -> Result<bool, String> {
        self.block_tail(body, result, None)
    }
    fn missing_return(&self, result: Type) -> String {
        format!(
            "missing return: this function returns {}, but one path ends without a value",
            type_text(result, self.structs)
        )
    }
    /// 代码块；`tail` 是 catch 块最后那个当作值的表达式（见 `catch_tail`），在块里的变量还在时检查。
    fn block_tail(
        &mut self,
        body: &Block,
        result: Type,
        tail: Option<(&Expr, Type, SourcePosition)>,
    ) -> Result<bool, String> {
        let outer_names: BTreeSet<String> = self.locals.keys().cloned().collect();
        // 代码块里 `let x = &...` 冻结的根到块尾解冻。
        let outer_frozen = self.frozen.len();
        let mut returned = false;
        let mut terminated = false;
        // 循环前的隐藏变量（`for x in grid[0]:` 的 `$for0`）借用着的根：循环一结束就解冻。
        let mut hidden: Vec<String> = Vec::new();
        for (instruction, position) in body {
            if *position != NO_POSITION {
                self.position = *position;
            }
            site_at(*position);
            if returned || terminated {
                return Err("unreachable statement after return".into());
            }
            let at = self.position;
            let rewritten = crate::desugar::statement(self, instruction).transpose()?;
            let instruction = rewritten.as_ref().unwrap_or(instruction);
            let mut loans = BTreeMap::new();
            match instruction {
                Instruction::If(condition, yes, no) => {
                    self.expr(condition, Type::Bool, &mut loans)?;
                    let before = self.locals.clone();
                    let yes_returns = self.block(yes, result)?;
                    let yes_state = self.locals.clone();
                    self.locals = before;
                    let no_returns = self.block(no, result)?;
                    for (name, binding) in &mut self.locals {
                        binding.live = if yes_returns {
                            binding.live
                        } else if no_returns {
                            yes_state[name].live
                        } else {
                            binding.live && yes_state[name].live
                        };
                    }
                    returned = yes_returns && (no_returns || is_always(condition));
                }
                Instruction::While(condition, nested) => {
                    let before = self.locals.clone();
                    self.expr(condition, Type::Bool, &mut loans)?;
                    self.loops.push((before.clone(), condition.clone()));
                    let returns = self.block(nested, result)?;
                    self.loops.pop();
                    if !returns {
                        self.expr(condition, Type::Bool, &mut BTreeMap::new())?;
                        for (name, binding) in &before {
                            if binding.live && !self.locals[name].live && !self.reuse(name) {
                                return Err(format!(
                                    "loop moves value without reinitialization: {name}"
                                ));
                            }
                        }
                    }
                    self.locals = before;
                    self.expr(condition, Type::Bool, &mut BTreeMap::new())?;
                    returned = false;
                }
                Instruction::Each(local, second, path, _, Walk::Items, nested)
                    if self.walked(path, Walk::Items)?.is_none() =>
                {
                    returned = self.block(&items_call(local, second, path, nested), result)?;
                }
                Instruction::Each(local, second, path, mutable, walk, nested) => {
                    // 列表遍历元素，字典遍历键（两个名字时还有值），都按插入顺序。
                    // `for ch in s:`：逐个字符（与 Python 相同），按字符串列表的规则绑定；字符串被冻结。
                    let string = self.place(path).is_ok_and(|(_, ty)| is_string(ty));
                    if string && *mutable {
                        return Err(
                            "a string cannot be changed through a for loop; build a new string instead"
                                .into(),
                        );
                    }
                    if string {
                        self.expr(
                            &Expr::Borrow(path.clone(), false),
                            Type::Shared,
                            &mut loans.clone(),
                        )?;
                    }
                    let container = self.walked(path, *walk)?.expect("guarded");
                    if !string {
                        self.container(path, *mutable, &loans)?;
                    }
                    let names = each_bindings(container, second.is_some(), *mutable, *walk)?;
                    let bound: Vec<&String> = std::iter::once(local).chain(second).collect();
                    let place = self.origin(path);
                    let origins = each_origins(&place, container, second.is_some(), *walk);
                    let kind = match mutable {
                        true => Hold::Exclusive,
                        false => Hold::Shared,
                    };
                    let mut held = vec![(place, kind)];
                    for ((name, (ty, assignable)), origin) in bound.iter().zip(names).zip(origins) {
                        if self.locals.contains_key(*name) {
                            return Err(format!("duplicate binding {name}"));
                        }
                        // `&mut` 的循环变量自己就能写，别处不能；隐藏元素只用来复制一次。
                        let origin = origin.filter(|_| !*mutable);
                        if ty.is_reference() && !name.starts_with(EACH) {
                            held.extend(origin.clone().map(|place| (place, Hold::Shared)));
                        }
                        self.locals.insert(
                            (*name).clone(),
                            Binding {
                                ty,
                                mutable: assignable,
                                live: true,
                                origin,
                            },
                        );
                    }
                    // 循环变量每一轮都是新的，可以移走，不用留到下一轮。
                    let mut before = self.locals.clone();
                    before.retain(|name, _| !bound.contains(&name));
                    self.loops.push((before.clone(), Expr::Bool(true)));
                    let outer_frozen = self.frozen.len();
                    for (place, kind) in held {
                        self.hold(place, kind);
                    }
                    let returns = self.block(nested, result)?;
                    self.frozen.truncate(outer_frozen);
                    self.loops.pop();
                    if !returns {
                        for (name, binding) in &before {
                            if binding.live && !self.locals[name].live && !self.reuse(name) {
                                return Err(format!(
                                    "loop moves value without reinitialization: {name}"
                                ));
                            }
                        }
                    }
                    self.locals = before;
                    for name in bound {
                        self.locals.remove(name);
                    }
                    self.thaw(&mut hidden);
                    returned = false;
                }
                Instruction::Match(scrutinee, arms) => {
                    let (id, root) = self.scrutinee(scrutinee, &mut loans)?;
                    self.arms_cover(id, arms.iter().map(|(pattern, _)| pattern))?;
                    let before = self.locals.clone();
                    let mut states = Vec::new();
                    // 匹配临时值（`match jobs.get():`）时，绑定拥有载荷：没有别人能看到这个值。
                    let owned = root.is_none();
                    for (pattern, body) in arms {
                        self.locals = before.clone();
                        let bindings = self.arm_bindings(id, pattern, owned)?;
                        for (name, ty) in &bindings {
                            self.locals.insert(
                                name.clone(),
                                Binding {
                                    ty: *ty,
                                    mutable: owned,
                                    live: true,
                                    origin: None,
                                },
                            );
                        }
                        if let Some(place) = &root {
                            self.hold(place.clone(), Hold::Shared);
                        }
                        let returns = self.block(body, result)?;
                        if root.is_some() {
                            self.frozen.pop();
                        }
                        for (name, _) in &bindings {
                            self.locals.remove(name);
                        }
                        states.push((returns, self.locals.clone()));
                    }
                    self.locals = before;
                    // 没有返回的分支各自的所有权状态取交集。
                    for (name, binding) in &mut self.locals {
                        binding.live = states
                            .iter()
                            .filter(|(returns, _)| !returns)
                            .all(|(_, state)| state[name].live);
                    }
                    returned = states.iter().all(|(returns, _)| *returns);
                }
                Instruction::For(local, start, end, nested) => {
                    self.expr(start, Type::Int, &mut loans)?;
                    self.expr(end, Type::Int, &mut loans)?;
                    if self.locals.contains_key(local) {
                        return Err(format!("duplicate binding {local}"));
                    }
                    self.locals.insert(
                        local.clone(),
                        Binding {
                            ty: Type::Int,
                            mutable: false,
                            live: true,
                            origin: None,
                        },
                    );
                    let mut before = self.locals.clone();
                    before.remove(local);
                    // 上界在进入循环前已求值，continue 不需要再检查任何条件。
                    self.loops.push((before.clone(), Expr::Bool(true)));
                    let returns = self.block(nested, result)?;
                    self.loops.pop();
                    if !returns {
                        for (name, binding) in &before {
                            if binding.live && !self.locals[name].live && !self.reuse(name) {
                                return Err(format!(
                                    "loop moves value without reinitialization: {name}"
                                ));
                            }
                        }
                    }
                    self.locals = before;
                    self.locals.remove(local);
                    self.thaw(&mut hidden);
                    returned = false;
                }
                Instruction::Break | Instruction::Continue => {
                    let (before, condition) = self
                        .loops
                        .last()
                        .cloned()
                        .ok_or("loop jump outside while")?;
                    // ponytail: preserve loop-entry owners even on break; merge exit states if move-and-break is needed.
                    for (name, binding) in &before {
                        if binding.live && !self.locals[name].live && !self.reuse(name) {
                            return Err(format!(
                                "loop jump moves value without reinitialization: {name}"
                            ));
                        }
                    }
                    if matches!(instruction, Instruction::Continue) {
                        self.expr(&condition, Type::Bool, &mut BTreeMap::new())?;
                    }
                    terminated = true;
                }
                Instruction::Let(local, mutable, annotation, expr) => {
                    if self.locals.contains_key(local) {
                        return Err(format!("duplicate binding {local}"));
                    }
                    self.closures.remove(local);
                    // `let entry = &entries[i]`、`let name = &p.name`：只读借用存进局部变量。从这里到代码块
                    // 结束，被借用的根冻结（不能改、不能移走，与 for 遍历相同）；借用不能返回或存进别处。
                    if let (
                        None,
                        Expr::Borrow(path, false) | Expr::BorrowIndex(path, _, _, false),
                    ) = (annotation, expr)
                    {
                        if *mutable {
                            return Err(format!(
                                "a borrowed local cannot be mut; write let {local} = &..."
                            ));
                        }
                        let ty = self.local_borrow(expr)?;
                        let place = self.origin(&place_path(expr).expect("a place"));
                        if !ty.is_reference() {
                            self.expr(&borrowed_value(expr), ty, &mut loans)?;
                            // `for a, b in zip(xs, ys):`：循环体里不能增删 xs，同 `for a in xs:`。
                            if matches!(expr, Expr::BorrowIndex(_, index, _, _) if hidden_step(index))
                            {
                                self.hold(self.origin(path), Hold::Shared);
                            }
                            self.locals.insert(
                                local.clone(),
                                Binding {
                                    ty,
                                    mutable: false,
                                    live: true,
                                    origin: None,
                                },
                            );
                            continue;
                        }
                        self.expr(expr, ty, &mut loans)?;
                        if local.starts_with("$for") {
                            hidden.push(place.clone());
                        }
                        self.hold(place.clone(), Hold::Shared);
                        self.locals.insert(
                            local.clone(),
                            Binding {
                                ty,
                                mutable: false,
                                live: true,
                                origin: Some(place),
                            },
                        );
                        continue;
                    }
                    // `let xs = d.get(k, [])`：借着字典里的那一项，或者默认值。
                    if annotation.is_none() && crate::collections::lent(self, expr) {
                        let ty = self.ty(expr)?;
                        self.expr(expr, ty, &mut loans)?;
                        let (item, default) = match expr {
                            Expr::Method(path, _, args) => (element_path(path, ""), &args[1]),
                            Expr::ElementMethod(path, _, field, _, args) => {
                                (element_path(&element_path(path, field), ""), &args[1])
                            }
                            _ => unreachable!("a dict in place"),
                        };
                        let place = self.origin(&item);
                        if local.starts_with("$for") {
                            hidden.push(place.clone());
                        }
                        self.hold(place.clone(), Hold::Shared);
                        if let Some(default) = auto_borrow(default).as_ref().and_then(place_path) {
                            self.hold(self.origin(&default), Hold::Shared);
                        }
                        self.locals.insert(
                            local.clone(),
                            Binding {
                                ty,
                                mutable: false,
                                live: true,
                                origin: Some(place),
                            },
                        );
                        continue;
                    }
                    // 用到外层变量的匿名函数（含函数里定义的 fn）绑定到名字上：不借用，等到调用或
                    // 转传它时，再在那条语句里借用它用到的变量。它不能存起来或返回，活不过那些变量。
                    if let Expr::Lambda(params, result, body) = expr {
                        let hint = match annotation {
                            Some(Type::Func(id) | Type::FuncRef(id)) => {
                                let (types, result) = func_sig(*id);
                                Some((types, Some(result), func_error(*id)))
                            }
                            Some(_) => {
                                return Err(
                                    "type mismatch: an anonymous fn is a function value, but another type is expected"
                                        .into(),
                                )
                            }
                            None => None,
                        };
                        let (id, captures) =
                            self.lambda_named(params, *result, body, hint, Some(local))?;
                        if annotation.is_some_and(|ty| !matches!(ty, Type::Func(want) | Type::FuncRef(want) if want == id)) {
                            return Err("type mismatch: this fn has a different function type".into());
                        }
                        if !captures.is_empty() {
                            if *mutable {
                                return Err(format!(
                                    "{local} uses local variables, so it cannot be declared mut; bind another fn with a new name"
                                ));
                            }
                            self.locals.insert(
                                local.clone(),
                                Binding {
                                    ty: Type::FuncRef(id),
                                    mutable: false,
                                    live: true,
                                    origin: None,
                                },
                            );
                            self.closures.insert(local.clone(), captures);
                            continue;
                        }
                        // 不捕获外层变量：类型已经算出来了，直接绑定，别再让下面的 `ty(expr)`
                        // 把同一个函数体重新检查一遍——那一遍拿不到“这是我自己”的信息，
                        // 递归调用会报未知变量。
                        self.locals.insert(
                            local.clone(),
                            Binding {
                                ty: Type::Func(id),
                                mutable: false,
                                live: true,
                                origin: None,
                            },
                        );
                        continue;
                    }
                    let ty = match annotation {
                        Some(ty) => *ty,
                        None => self.let_type(local, expr)?,
                    };
                    if ty == Type::Unit {
                        return Err(format!(
                            "{local} would hold no value: the call returns nothing; call it on its own line, without let"
                        ));
                    }
                    if ty.is_reference() {
                        return Err(match expr {
                            Expr::Variable(name) => format!(
                                "borrow escape: {name} is borrowed, so a mutable local needs its own copy; write let mut {local} = copy({name})"
                            ),
                            _ => "borrow escape: locals require an owned value".into(),
                        });
                    }
                    self.filled(at, local, expr, ty);
                    self.expr(expr, ty, &mut loans)?;
                    // 循环变量的副本：列表和结构体能就地改，那样的改动副本看不见。
                    if let (true, Expr::Call(_, args)) = (local.starts_with(OWN), expr) {
                        if matches!(ty, Type::Record(_) | Type::List(_) | Type::Map(..)) {
                            if let Some(place) = args.first().and_then(place_path) {
                                self.hold(self.origin(&place), Hold::Copied);
                            }
                        }
                    }
                    self.locals.insert(
                        local.clone(),
                        Binding {
                            ty,
                            mutable: *mutable,
                            live: true,
                            origin: None,
                        },
                    );
                }
                Instruction::AssignIndex(local, index, expr)
                    if self.place(local)?.1.container().is_some() =>
                {
                    let container = self.place(local)?.1.container().expect("guarded");
                    if is_set(container) {
                        return Err("a set has no index; test membership with x in s, and add values with s.add(x)".into());
                    }
                    let (_, elem) = Self::subscript(container);
                    self.index(local, index, &mut loans)?;
                    let item = element_path(local, "");
                    // `d[k] = v` 可能加一个键，字典的存储会搬家。
                    let grows = matches!(container, Type::Map(..)) && !self.own_key(local, index);
                    if grows && self.write(&item, true).is_ok() && self.thawed(local).is_err() {
                        let name = local.split('.').next().unwrap_or(local);
                        return Err(format!("borrow conflict: a loop is walking {name}, so {name}[...] = ... could add a key"));
                    }
                    let change = if grows { local } else { &item };
                    self.container_for(local, Some((change, true)), &loans)?;
                    self.expr(expr, elem.ty(), &mut loans)?;
                    self.place(local)?;
                }
                Instruction::AssignIndexField(local, index, field, expr) => {
                    let (_, target) = self.element(local, field)?;
                    if let Some(container) = self.place(local)?.1.container() {
                        self.read_only(Self::subscript(container).1.ty(), field)?;
                    }
                    self.index(local, index, &mut loans)?;
                    let item = element_path(local, field);
                    self.container_for(local, Some((&item, true)), &loans)?;
                    self.expr(expr, target, &mut loans)?;
                    self.place(local)?;
                }
                Instruction::AssignIndex(local, index, expr) => {
                    // `t[0] = 1`：元组不能改，报错由改写给出。
                    self.placed(&Expr::Index(local.clone(), Box::new(index.clone())))?;
                    let (_, ty) = self.place(local)?;
                    if tuple_id(ty.borrowable().map_or(ty, |(owned, _)| owned)).is_some() {
                        return Err(crate::desugar::FIXED_TUPLE.into());
                    }
                    if stepped(local) && !is_string(ty) {
                        return Err(not_indexable(local));
                    }
                    if is_string(ty) {
                        return Err(format!("a string cannot be changed in place; build a new one, such as {local} = {local}[:i] + \"x\" + {local}[i + 1:]"));
                    }
                    if !self.binding(local)?.mutable {
                        return Err(format!("cannot assign immutable value {local}"));
                    }
                    if !matches!(self.binding(local)?.ty, Type::ArrayInt(_)) {
                        return Err("index requires i64 array".into());
                    }
                    self.expr(
                        &Expr::Index(local.clone(), Box::new(index.clone())),
                        Type::Int,
                        &mut loans,
                    )?;
                    self.expr(expr, Type::Int, &mut loans)?;
                    self.binding(local)?;
                }
                Instruction::AssignField(local, field, expr) => {
                    self.binding(local)?;
                    if !self.writable(local) {
                        let hint = self.immutable(local);
                        return Err(format!("cannot assign immutable value {local}{hint}"));
                    }
                    self.write(&format!("{local}.{field}"), true)?;
                    let ty = self.ty(&Expr::Field(local.clone(), field.clone()))?;
                    self.read_only(self.locals[local].ty, field)?;
                    self.filled(at, &format!("{local}.{field}"), expr, ty);
                    self.expr(expr, ty, &mut loans)?;
                    // Replacing a field cannot reinitialize a moved whole struct.
                    self.binding(local)?;
                }
                Instruction::Rebind(local, expr) => {
                    // 原来的值已经移走也行：`let ys = xs`，再 `xs = []`。
                    let ty = self
                        .locals
                        .get(local)
                        .ok_or_else(|| format!("unknown variable {local}"))?
                        .ty;
                    let ty = ty.borrowable().map_or(ty, |(owned, _)| owned);
                    self.thawed(local)?;
                    if !matches!(expr, Expr::Call(call, _) if call == crate::desugar::REBIND) {
                        self.filled(at, local, expr, ty);
                    }
                    self.expr(expr, ty, &mut loans)?;
                    self.declared.insert(local.clone(), ty);
                    let binding = Binding {
                        ty,
                        mutable: true,
                        live: true,
                        origin: None,
                    };
                    self.locals.insert(local.clone(), binding);
                }
                Instruction::Assign(local, expr) => {
                    let binding = self.locals.get(local).ok_or_else(|| {
                        let unknown = self.unknown_variable(local);
                        match unknown.contains("; ") || local.starts_with('$') {
                            true => unknown,
                            false => format!(
                                "{unknown}; a new variable starts with let, such as let {local} = ..., or let mut {local} = ... if its value changes later"
                            ),
                        }
                    })?;
                    let by_ref = binding.ty.is_reference();
                    if !(binding.mutable
                        || binding.ty.borrowable().is_some_and(|b| b.1 == Some(true)))
                    {
                        let hint = self.immutable(local);
                        return Err(format!("cannot assign immutable value {local}{hint}"));
                    }
                    // 通过 `&mut` 参数赋值时写的是被借用的值。
                    let ty = if by_ref {
                        binding.ty.borrowable().expect("reference type").0
                    } else {
                        binding.ty
                    };
                    self.thawed(local)?;
                    if matches!(ty, Type::ArrayInt(_)) {
                        return Err("array values cannot be moved or copied yet".into());
                    }
                    self.filled(at, local, expr, ty);
                    self.expr(expr, ty, &mut loans)?;
                    self.locals.get_mut(local).unwrap().live = true;
                }
                Instruction::Print(expr) if self.value_type(expr).is_ok_and(compound) => {
                    let value = self.value_type(expr)?;
                    self.read(expr, value, &mut loans)?;
                }
                Instruction::Print(expr) => {
                    let ty = self.ty(expr)?;
                    if !matches!(
                        ty,
                        Type::Owned
                            | Type::Shared
                            | Type::Mutable
                            | Type::Int
                            | Type::Float
                            | Type::Bool
                    ) {
                        if matches!(ty, Type::Func(_) | Type::FuncRef(_)) {
                            return Err("type mismatch: function values cannot be printed; call the function and print its result".into());
                        }
                        return Err("cannot print void or a fixed array".into());
                    }
                    let expr = &*self.placed(expr)?;
                    if let Expr::Variable(local) = expr {
                        self.binding(local)?;
                    } else if let Expr::Field(_, _) = expr {
                        self.ty(expr)?;
                    } else if matches!(expr, Expr::Index(_, _) | Expr::IndexField(_, _, _))
                        && ty == Type::Owned
                        && self.string_call(expr)?.is_none()
                    {
                        self.text_operand(expr, &mut loans)?;
                    } else if let Expr::BorrowIndex(_, _, _, _) = expr {
                        self.expr(expr, ty, &mut loans)?;
                    } else if let Expr::Borrow(local, mutable) = expr {
                        self.expr(
                            expr,
                            if *mutable {
                                Type::Mutable
                            } else {
                                Type::Shared
                            },
                            &mut loans,
                        )?;
                        self.binding(local.split('.').next().unwrap())?;
                    } else {
                        let ty = self.ty(expr)?;
                        self.expr(expr, ty, &mut loans)?;
                    }
                }
                Instruction::Call(expr) => {
                    let ty = if matches!(expr, Expr::Call(callee, _) if callee == COPY) {
                        self.ty(expr)?
                    } else if let Expr::Call(callee, args) = expr {
                        self.functions
                            .get(&self.callee(callee, args))
                            .ok_or_else(|| format!("unknown function {callee}"))?
                            .result
                    } else if matches!(
                        expr,
                        Expr::ByteLen(_)
                            | Expr::CharLen(_)
                            | Expr::StringEqual(_, _)
                            | Expr::Try(_)
                            | Expr::Catch(_, _, _)
                            | Expr::Method(_, _, _)
                            | Expr::ElementMethod(_, _, _, _, _)
                            | Expr::Chain(_, _, _)
                            | Expr::Apply(_, _)
                            | Expr::Invoke(_, _)
                            | Expr::WithTypes(_, _)
                    ) {
                        self.ty(expr)?
                    } else {
                        // 单独一行的值什么也不做；最常见的是多行 catch 块最后写了回退值。
                        return Err("expected function call: this line is only a value, so it does nothing; a catch block gives a fallback value only when the value is the whole block, such as f() catch e: 0".into());
                    };
                    self.discarded = matches!(expr, Expr::Catch(..));
                    let checked = self.expr(expr, ty, &mut loans);
                    self.discarded = false;
                    checked?;
                    if terminates(expr) {
                        returned = true;
                    }
                }
                Instruction::Unpack(names, mutable, expr) => {
                    let fields = self.unpacked(expr)?;
                    if fields.len() != names.len() {
                        return Err(format!(
                            "type mismatch: the tuple has {} items, but the pattern names {}",
                            fields.len(),
                            names.len()
                        ));
                    }
                    let mut place = None;
                    if let Expr::Borrow(path, false) = expr {
                        self.binding(path.split('.').next().unwrap_or(path))?;
                        place = Some(self.origin(path));
                        self.hold(self.origin(path), Hold::Shared);
                    } else {
                        let ty = self.ty(expr)?;
                        self.expr(expr, ty, &mut loans)?;
                    }
                    for (at, (name, field)) in names.iter().zip(fields).enumerate() {
                        if name == "_" {
                            continue;
                        }
                        if self.locals.contains_key(name) {
                            return Err(format!("duplicate binding {name}"));
                        }
                        let origin = place.as_ref().map(|place| format!("{place}.{at}"));
                        if field.is_reference() {
                            if let Some(origin) = &origin {
                                self.hold(origin.clone(), Hold::Shared);
                            }
                        }
                        self.locals.insert(
                            name.clone(),
                            Binding {
                                ty: field,
                                mutable: *mutable,
                                live: true,
                                origin,
                            },
                        );
                    }
                }
                Instruction::Fail(expr) => {
                    let error = self
                        .error
                        .ok_or("fail requires a function that declares an error type")?;
                    self.expr(expr, error, &mut loans)?;
                    returned = true;
                }
                Instruction::Return(expr) => {
                    if let Some(expr) = expr {
                        if result == Type::Unit {
                            let written = match self.ty(expr) {
                                Ok(ty) if ty != Type::Unit => {
                                    let owned = ty.borrowable().map_or(ty, |(owned, _)| owned);
                                    type_text(owned, self.structs)
                                }
                                _ => return Err("void function cannot return a value".into()),
                            };
                            return Err(format!(
                                "this function declares no return type, so it cannot return a value; write -> {written} after its parameters"
                            ));
                        }
                        self.expr(expr, result, &mut loans)?;
                    } else if result != Type::Unit {
                        return Err(self.missing_return(result));
                    }
                    returned = true;
                }
            }
        }
        if let Some((value, ty, position)) = tail {
            self.position = position;
            if returned || terminated {
                return Err("unreachable statement after return".into());
            }
            if !(empty_fallback(value, ty)
                || self.ty(value).is_ok_and(|found| fallback_fits(found, ty)))
            {
                return Err("type mismatch: the last line of the catch block is the value used when the call fails, so it needs the type of the call's result".into());
            }
            let mut loans = BTreeMap::new();
            self.expr(value, ty, &mut loans)?;
        }
        // 块内声明的变量在退出时从 `locals` 删掉（它们不能逃出块），但编辑器要按位置查它们
        // 的类型，所以在删之前留一份快照。
        let declared: Vec<(String, Type)> = self
            .locals
            .iter()
            .filter(|(name, _)| !outer_names.contains(*name))
            .map(|(name, binding)| (name.clone(), binding.ty))
            .collect();
        for (name, ty) in declared {
            self.declared.insert(name, ty);
        }
        let outer: BTreeSet<_> = outer_names;
        self.locals.retain(|name, _| outer.contains(name));
        self.frozen.truncate(outer_frozen);
        Ok(returned)
    }
}

pub fn record_order(module: &Module, roots: &BTreeSet<String>) -> Result<Vec<String>, String> {
    fn visit(
        module: &Module,
        name: &str,
        active: &mut Vec<(String, String, Type)>,
        done: &mut BTreeSet<String>,
        order: &mut Vec<String>,
    ) -> Result<(), String> {
        if done.contains(name) {
            return Ok(());
        }
        if let Some(start) = active.iter().position(|(owner, _, _)| owner == name) {
            return Err(endless(module, &active[start..]));
        }
        for (field, ty) in &module.structs[name].fields {
            // 还没链接进来的泛型实例下一轮检查再看。
            if let Type::Record(id) = ty {
                if let Some(child) = struct_of(*id, &module.structs).map(|(name, _)| name) {
                    active.push((name.into(), field.clone(), *ty));
                    visit(module, child, active, done, order)?;
                    active.pop();
                }
            }
        }
        done.insert(name.into());
        order.push(name.into());
        Ok(())
    }
    /// `next: Node | None`：值直接放在字段里，一个 Node 里永远还有一个 Node。`cycle` 是绕回来的
    /// 那一圈（所在结构体、字段、字段类型），报在其中有源码位置的第一个字段上。
    fn endless(module: &Module, cycle: &[(String, String, Type)]) -> String {
        let written = cycle.iter().find_map(|(owner, field, ty)| {
            let spot = module.field_spots.get(&format!("{owner}.{field}"))?;
            Some((owner, field, *ty, spot))
        });
        let Some((owner, field, ty, (line, column))) = written else {
            return format!("recursive struct layout: {}", cycle[0].0);
        };
        let held = match ty {
            Type::Record(id) => match instance_of(id) {
                Some((template, args, _)) if template == OPTION => args[0],
                _ => ty,
            },
            _ => ty,
        };
        let held = type_text(held, &module.structs);
        let short = record_name_text(owner);
        let place = field.replace('$', ".");
        let field = field.rsplit('$').next().unwrap_or(field);
        format!(
            "line {line}, column {column}: {owner}: recursive struct layout: every {short} holds another {short} in {place}, without end; write {field}: [{held}] instead, a list that can be empty"
        )
    }
    let mut order = Vec::new();
    let mut active = Vec::new();
    let mut done = BTreeSet::new();
    for name in roots {
        visit(module, name, &mut active, &mut done, &mut order)?;
    }
    Ok(order)
}

/// 多条诊断放进同一个错误字符串时用的分隔符（ASCII 记录分隔符），由命令行拆开逐条输出。
pub const DIAGNOSTIC_SEPARATOR: char = '\u{1e}';

/// 逐个函数独立检查：每个出错的函数报它的第一条错误，互不影响；全部检查完再一起返回。
/// 改不了的值移走之后还在用时，在函数体里补上复制（`sharing`），生成代码要用补过的模块。
pub fn check(module: &mut Module, entry: &str) -> Result<(), String> {
    // 泛型模板的字段里还有类型参数，不排布局；用到的实例各自排。
    let concrete = module
        .structs
        .iter()
        .filter(|(_, s)| s.generics.is_empty())
        .map(|(name, _)| name.clone())
        .collect();
    record_order(module, &concrete)?;
    // `zam test` 不需要 main：入口传空串。
    if !entry.is_empty() {
        let main = module.functions.get(entry).ok_or("missing main function")?;
        if !main.params.is_empty() || main.result != Type::Unit {
            return Err("main must have no parameters or return value".into());
        }
    }
    remember_records(&module.structs);
    let mut errors = Vec::new();
    let mut bodies = Vec::new();
    check_operator_overloads(module, &mut errors);
    // 默认值在声明处就核对类型：没有用到它时也能发现写错。
    for (name, structure) in &module.structs {
        if instance_of(record_id(name)).is_some() {
            continue;
        }
        for ((field, ty), default) in structure.fields.iter().zip(&structure.defaults) {
            let Some((default, (line, column))) = default else {
                continue;
            };
            if let Some(error) = default_error(field, default, *ty, &module.structs) {
                errors.push(format!("line {line}, column {column}: {name}: {error}"));
            }
        }
    }
    for (name, function) in &module.functions {
        for ((param, ty), default) in function.params.iter().zip(&function.defaults) {
            let Some(default) = default else { continue };
            if let Some(error) = default_error(param, default, *ty, &module.structs) {
                let (line, column) = function.position;
                errors.push(format!("line {line}, column {column}: {name}: {error}"));
            }
        }
        if function.external {
            if let Err(error) = check_extern_handles(name, function, &module.structs) {
                let (line, column) = function.position;
                let name = function_label(name, &module.structs);
                errors.push(format!("line {line}, column {column}: {name}: {error}"));
            }
        }
        if function.builtin
            || function.external
            || function.dispatch
            || !function.generics.is_empty()
        {
            continue;
        }
        let _site = SiteGuard::enter(name, function.position);
        let mut shared = crate::sharing::Names::new();
        let mut facts = Facts::default();
        let mut body = std::borrow::Cow::Borrowed(&function.body);
        let mut trusted = crate::narrow::Places::new();
        if let Some((narrowed, trusts)) = narrow(&module.functions, &facts, &function.body) {
            (body, trusted) = (std::borrow::Cow::Owned(narrowed), trusts);
        }
        // 假设循环里赋的值不是 None 时的报错：不这样假设也通不过，就报它。
        let mut doubted = None;
        let (result, position) = loop {
            let found = std::rc::Rc::<std::cell::RefCell<Facts>>::default();
            CREATED.with(|created| created.borrow_mut().clear());
            let reused = std::rc::Rc::<std::cell::RefCell<BTreeSet<String>>>::default();
            let mut checker = Checker {
                structs: &module.structs,
                functions: &module.functions,
                locals: BTreeMap::new(),
                loops: Vec::new(),
                position: function.position,
                error: function.error,
                result: function.result,
                frozen: Vec::new(),
                module: name.split(':').next().unwrap_or(name),
                generic: name.ends_with(']'),
                declared: Default::default(),
                caught: Vec::new(),
                discarded: false,
                written: Default::default(),
                links: Links::default(),
                shared: std::rc::Rc::new(shared.clone()),
                reused: reused.clone(),
                facts: found.clone(),
                closures: BTreeMap::new(),
                derived: [TO_JSON, FROM_JSON, SHAPE]
                    .iter()
                    .any(|derive| name.starts_with(&format!("{derive}["))),
            };
            let result = (|| {
                // 错误类型是字符串、结构体或枚举；C 侧结果结构体按（成功类型, 错误类型）区分。
                if function
                    .error
                    .is_some_and(|ty| !matches!(ty, Type::Owned | Type::Record(_)))
                {
                    return Err(
                    "unsupported error type; errors are a string, a struct or an enum, such as -> i64!ParseError"
                        .into(),
                );
                }
                let mut names = BTreeSet::new();
                for (param, ty) in &function.params {
                    if !names.insert(param.clone()) {
                        return Err(format!("duplicate binding {param}"));
                    }
                    checker.locals.insert(
                        param.clone(),
                        Binding {
                            ty: *ty,
                            mutable: false,
                            live: true,
                            origin: None,
                        },
                    );
                }
                let returned = checker.block(&body, function.result)?;
                checker.position = function.position;
                if function.result != Type::Unit && !returned {
                    return Err(checker.missing_return(function.result));
                }
                Ok(())
            })();
            let mut reused = reused.take();
            if facts.extend(found.take()) {
                // 知道了更多，有些值的类型会变：按旧类型生成的泛型副本不要了。
                forget_created();
                reused.clear();
            } else if reused.is_empty() {
                let result = result.map_err(|error| checker.unchecked(&body).unwrap_or(error));
                // 新生成的泛型副本还没链接进来：现在的报错不算，外面会从头再检查一遍。
                let unlinked = CREATED.with(|created| !created.borrow().is_empty());
                if result.is_ok() || unlinked || !facts.unseen(&trusted) {
                    break match (doubted, result) {
                        (Some(doubted), Err(_)) => doubted,
                        (_, result) => (result, checker.position),
                    };
                }
                doubted.get_or_insert((result, checker.position));
                forget_created();
            }
            // 第一次按“后面还用不用”复制，还不够的名字，下一次每处都复制。
            for name in reused {
                let again = shared.contains_key(&name);
                shared.insert(name, again);
            }
            let (mut marked, trusts) = narrow(&module.functions, &facts, &function.body)
                .unwrap_or_else(|| (function.body.clone(), Default::default()));
            trusted = trusts;
            crate::sharing::share(&module.functions, &shared, &mut marked);
            body = std::borrow::Cow::Owned(marked);
        };
        if let std::borrow::Cow::Owned(body) = body {
            bodies.push((name.clone(), body));
        }
        if let Err(error) = result {
            errors.push(function_error(name, position, &error, &module.structs));
        }
    }
    for (name, body) in bodies {
        module.functions.get_mut(&name).expect("checked").body = body;
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join(&DIAGNOSTIC_SEPARATOR.to_string()))
    }
}

/// 编辑器用：推断光标处的变量在所在函数里的静态类型，返回源码写法的类型名。
///
/// 走的是和检查器同一套 `locals` 绑定，所以 `let p = Point(...)` 之后 `p` 就是 `Point`，
/// 不需要按字面猜。只要光标之前的代码能检查通过（正常写着的文件都满足），拿到的就是真实
/// 类型；检查不通过（代码写到一半、有错）时返回 None，调用方退回文字推断。
///
/// `name` 由编辑器从光标左侧取出；它不在 `locals` 里（字段名、模块名、函数名）也返回 None，
/// 那些不是“变量 `x.` 后面该列出什么”的问题。
pub fn local_type(module: &Module, line: usize, name: &str) -> Option<String> {
    // 包含这一行的函数：从它的声明行开始，到下一个函数声明前结束。
    let mut starts: Vec<(usize, &String)> = module
        .functions
        .iter()
        .filter(|(_, f)| !f.builtin && !f.external && f.generics.is_empty())
        .map(|(function, f)| (f.position.0, function))
        .collect();
    starts.sort_unstable();
    let index = starts.iter().rposition(|(start, _)| *start <= line)?;
    let (_, function_name) = starts[index];
    let end = starts.get(index + 1).map(|(next, _)| *next);
    if end.is_some_and(|end| line >= end) {
        return None;
    }
    let function = &module.functions[function_name];
    let mut checker = Checker {
        structs: &module.structs,
        functions: &module.functions,
        locals: BTreeMap::new(),
        loops: Vec::new(),
        position: function.position,
        error: function.error,
        result: function.result,
        frozen: Vec::new(),
        module: function_name.split(':').next().unwrap_or(function_name),
        generic: false,
        declared: BTreeMap::new(),
        caught: Vec::new(),
        discarded: false,
        written: Default::default(),
        links: Links::default(),
        closures: BTreeMap::new(),
        derived: false,
        shared: Default::default(),
        reused: Default::default(),
        facts: Default::default(),
    };
    for (param, ty) in &function.params {
        checker.locals.insert(
            param.clone(),
            Binding {
                ty: *ty,
                mutable: false,
                live: true,
                origin: None,
            },
        );
    }
    // 用整个函数体检查一遍；`block` 退出时会从 `locals` 删掉块内声明的变量，但它们已经
    // 记进 `declared`，所以照样查得到。中途报错也没关系，前面的绑定仍然有效。
    let _ = checker.block(&function.body, function.result);
    let ty = *checker
        .locals
        .get(name)
        .map(|binding| &binding.ty)
        .or_else(|| checker.declared.get(name))?;
    Some(type_text(ty, &module.structs))
}

/// 把类型写成源码里的样子（`&mut Point`、`[string]`、`{string: i64}`），供编辑器显示。
pub fn type_text(ty: Type, structs: &BTreeMap<String, Struct>) -> String {
    match ty {
        Type::Owned => "string".to_owned(),
        Type::Shared => "&string".to_owned(),
        Type::Mutable => "&mut string".to_owned(),
        Type::Unit => "()".to_owned(),
        Type::Int => "i64".to_owned(),
        Type::Float => "f64".to_owned(),
        Type::Bool => "bool".to_owned(),
        Type::Record(id) => record_text(id, structs),
        Type::RecordRef(id, mutable) => format!(
            "&{}{}",
            if mutable { "mut " } else { "" },
            record_text(id, structs)
        ),
        Type::ArrayInt(n) => format!("[i64; {n}]"),
        Type::List(Elem::Byte) => "bytes".to_owned(),
        Type::ListRef(Elem::Byte, mutable) => {
            format!("&{}bytes", if mutable { "mut " } else { "" })
        }
        Type::List(elem) => format!("[{}]", elem_text(elem, structs)),
        Type::ListRef(elem, mutable) => format!(
            "&{}[{}]",
            if mutable { "mut " } else { "" },
            elem_text(elem, structs)
        ),
        Type::Map(key, SET) => format!("{{{}}}", elem_text(key, structs)),
        Type::MapRef(key, SET, mutable) => format!(
            "&{}{{{}}}",
            if mutable { "mut " } else { "" },
            elem_text(key, structs)
        ),
        Type::Map(key, value) => format!(
            "{{{}: {}}}",
            elem_text(key, structs),
            elem_text(value, structs)
        ),
        Type::MapRef(key, value, mutable) => format!(
            "&{}{{{}: {}}}",
            if mutable { "mut " } else { "" },
            elem_text(key, structs),
            elem_text(value, structs)
        ),
        Type::Func(id) | Type::FuncRef(id) => func_text(id, structs),
    }
}

fn elem_text(elem: Elem, structs: &BTreeMap<String, Struct>) -> String {
    match elem {
        Elem::Int => "i64".to_owned(),
        Elem::Float => "f64".to_owned(),
        Elem::Bool => "bool".to_owned(),
        Elem::Str => "string".to_owned(),
        Elem::Record(id) => record_text(id, structs),
        Elem::Nested(id) => type_text(nested(id), structs),
        Elem::Func(id) => func_text(id, structs),
        Elem::Byte => "byte".to_owned(),
    }
}

/// 结构体 id → 显示用的名字：在结构体表里找编号对得上的那个（表里的键是 `模块:名字`）。
/// 报错里的结构体名写成用户写类型时的样子：自己模块和依赖里的是 `P`，标准库里的是
/// `datetime.DateTime`。
/// 结构体所在的模块：`std/datetime:Date` → `std/datetime`，泛型实例 `std/thread:Queue[...]` 也一样。
fn struct_module(name: &str) -> &str {
    name.split_once(':').map_or(name, |(module, _)| module)
}

fn record_text(id: u64, structs: &BTreeMap<String, Struct>) -> String {
    // 泛型实例的名字里，类型实参是内部写法（`Option[Int]`），显示时按源码写法重拼：`Option[i64]`。
    if let Some((template, args, _)) = instance_of(id) {
        let args: Vec<String> = args.iter().map(|ty| type_text(*ty, structs)).collect();
        return format!("{}[{}]", record_name_text(&template), args.join(", "));
    }
    // 元组的名字也是内部写法（`(Int, Owned)`）：按项重拼成 `(i64, string)`。
    if let Some(items) = tuple_fields(id) {
        let items: Vec<String> = items.iter().map(|ty| type_text(*ty, structs)).collect();
        return format!("({})", items.join(", "));
    }
    let Some(name) = struct_of(id, structs).map(|(name, _)| name) else {
        return format!("#{id}");
    };
    record_name_text(name)
}

/// 结构体全名的显示写法：内置的和本模块的只写短名，标准库的写成 `datetime.Date`。
fn record_name_text(name: &str) -> String {
    match name.split_once(':') {
        Some((module, short)) => match module.strip_prefix("std/") {
            Some("core") | None => short.to_owned(),
            Some(module) => format!("{}.{short}", module.trim_start_matches('_')),
        },
        None => name.to_owned(),
    }
}

fn func_text(id: u64, structs: &BTreeMap<String, Struct>) -> String {
    let (params, result) = func_sig(id);
    let params = params
        .iter()
        .map(|ty| type_text(*ty, structs))
        .collect::<Vec<_>>()
        .join(", ");
    format!("fn({params}) -> {}", type_text(result, structs))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_struct_is_found_by_an_id_from_another_thread() {
        // 编号在本线程里记着；语言服务器与并行构建会把别的线程算出的编号拿来查。
        let id = std::thread::spawn(|| record_id("main:Point"))
            .join()
            .unwrap();
        let structs = BTreeMap::from([
            ("main:Line".to_owned(), option()),
            ("main:Point".to_owned(), option()),
        ]);
        for _ in 0..2 {
            assert_eq!(struct_of(id, &structs).unwrap().0, "main:Point");
        }
        assert!(struct_of(id, &BTreeMap::new()).is_none());
    }

    #[test]
    fn format_reindents_to_four_spaces_and_keeps_comments_and_text() {
        let source = "fn main():\n  #块里的注释\n  let x =1\n  if true:\n      println(x)  #行尾注释\n      #井号注释\n  let y = {\n  \"a\": 1,\n      }\n";
        assert_eq!(
            format(source).unwrap(),
            "fn main():\n    #块里的注释\n    let x =1\n\n    if true:\n        println(x)  #行尾注释\n        #井号注释\n\n    let y = {\n        \"a\": 1,\n    }\n"
        );
    }

    #[test]
    fn format_expands_tabs_and_keeps_line_endings() {
        let source = "fn main():\r\n\tlet text = \"你好\"\r\n\tif true:\r\n\t\tprintln(&text)\r\n";
        let once = format(source).unwrap();
        assert_eq!(
            once,
            "fn main():\r\n    let text = \"你好\"\r\n\r\n    if true:\r\n        println(&text)\r\n"
        );
        assert_eq!(format(&once).unwrap(), once);
        let unix = format(&source.replace("\r\n", "\n")).unwrap();
        assert!(!unix.contains('\r'));
        assert_eq!(format(&unix).unwrap(), unix);
    }

    #[test]
    fn format_spaces_multi_line_statements_and_top_level_declarations() {
        let source = "use std/io\nuse std/string\nstruct P:\n    x: i64\n# 说明\nfn f(n: i64) -> i64:\n    if n < 1: return n\n    let a = 1\n    while a < n:\n        a = a + 1\n    # 结束\n    for i in 0..n:\n        println(i)\n    if a > 1:\n        println(1)\n    elif a > 0:\n        println(2)\n    else:\n        println(3)\n\n\n    a\nfn main():\n    match f(3):\n        _: pass\n";
        assert_eq!(
            format(source).unwrap(),
            "use std/io\nuse std/string\n\nstruct P:\n    x: i64\n\n# 说明\nfn f(n: i64) -> i64:\n    if n < 1: return n\n    let a = 1\n\n    while a < n:\n        a = a + 1\n\n    # 结束\n    for i in 0..n:\n        println(i)\n\n    if a > 1:\n        println(1)\n    elif a > 0:\n        println(2)\n    else:\n        println(3)\n\n    a\n\nfn main():\n    match f(3):\n        _: pass\n"
        );
        let once = format(source).unwrap();
        assert_eq!(format(&once).unwrap(), once);
    }

    #[test]
    fn format_keeps_decorators_next_to_their_function() {
        assert_eq!(
            format("fn f() -> i64: 1\n@wrapping\nfn g(n: i64) -> i64: n * 3\n").unwrap(),
            "fn f() -> i64: 1\n\n@wrapping\nfn g(n: i64) -> i64: n * 3\n"
        );
    }

    /// AST 的调试输出去掉源码位置 `(行, 列)`，只比较结构。
    fn shape(module: &Module) -> String {
        let text = format!(
            "{:?}{:?}{:?}{:?}",
            module.structs, module.type_names, module.imports, module.functions
        );
        let chars: Vec<char> = text.chars().collect();
        let mut out = String::new();
        let mut i = 0;
        while i < chars.len() {
            // 位置是 `(数字, 数字)`；AST 里别的元组都带字符串或名字，不会这样匹配。
            if chars[i] == '(' {
                let mut j = i + 1;
                while j < chars.len() && chars[j].is_ascii_digit() {
                    j += 1;
                }
                if j > i + 1 && chars.get(j) == Some(&',') && chars.get(j + 1) == Some(&' ') {
                    let mut k = j + 2;
                    while k < chars.len() && chars[k].is_ascii_digit() {
                        k += 1;
                    }
                    if k > j + 2 && chars.get(k) == Some(&')') {
                        out.push_str("(_)");
                        i = k + 1;
                        continue;
                    }
                }
            }
            out.push(chars[i]);
            i += 1;
        }
        out
    }

    /// 缩进决定代码块，所以缩进丢了的代码不能悄悄变成另一个程序：把示例与文档代码块的
    /// 行首空白全部删掉之后，要么报错，要么解析出完全相同的 AST。
    #[test]
    fn stripping_indentation_never_changes_meaning() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut sources: Vec<(String, String)> = Vec::new();
        fn walk(dir: &std::path::Path, out: &mut Vec<(String, String)>) {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    if path.file_name().is_some_and(|n| n != "build") {
                        walk(&path, out);
                    }
                } else if path.extension().is_some_and(|e| e == "zm") {
                    let text = std::fs::read_to_string(&path).unwrap();
                    out.push((path.display().to_string(), text));
                }
            }
        }
        walk(&root.join("examples"), &mut sources);
        walk(&root.join("bench/ai/live/solutions"), &mut sources);
        for (doc, bare) in [
            ("README.md", false),
            ("README.zh-CN.md", false),
            (".agents/skills/zamak/SKILL.md", false),
            ("bench/ai/live/zamak-reference.md", true),
        ] {
            let text = std::fs::read_to_string(root.join(doc)).unwrap();
            let mut block: Option<String> = None;
            for (number, line) in text.lines().enumerate() {
                let fence = line.trim_end();
                match &mut block {
                    None if fence == "```zamak"
                        || fence == "```zam"
                        || (bare && fence == "```") =>
                    {
                        block = Some(String::new());
                    }
                    Some(body) if fence == "```" => {
                        sources.push((format!("{doc}:{number}"), std::mem::take(body)));
                        block = None;
                    }
                    Some(body) => {
                        body.push_str(line);
                        body.push('\n');
                    }
                    None => {}
                }
            }
        }
        let mut checked = 0;
        for (name, source) in &sources {
            let Ok(module) = parse(source) else { continue };
            checked += 1;
            let flat: String = source
                .lines()
                .map(|line| line.trim_start().to_owned() + "\n")
                .collect();
            if let Ok(stripped) = parse(&flat) {
                assert_eq!(shape(&stripped), shape(&module), "{name}");
            }
        }
        assert!(checked >= 60, "too few sources checked: {checked}");
    }

    #[test]
    fn format_drops_trailing_blank_lines_and_reports_broken_source() {
        assert_eq!(
            format("fn main(): pass\n\n\n").unwrap(),
            "fn main(): pass\n"
        );
        assert!(format("fn main():\nprintln(\"open\n").is_err());
        assert!(format("fn main():\nprintln(1)\n").is_err());
    }
}
