//! 求值先后。Python 从左到右求每个值，赋值先求 `=` 右边，`print` 求完所有的值才转成文字。生成的
//! 代码大多数时候换个先后也看不出来，所以平时不管；一边会调用函数、改变量，另一边看得出区别时，
//! 才按 Python 的先后把值存进隐藏变量。检查器与生成器经 `desugar` 共用。

use std::collections::BTreeSet;

use crate::collections::{keep, steady};
use crate::compiler::{
    auto_borrow, borrowed_value, copied, copy_of, keyword_arg, visit_expr_mut, Collect, Expr,
    Instruction, Type, COPY, EMIT, NO_POSITION, PRINT_WRITE, SORT_MODULE,
};
use crate::desugar::{block_value, Rewritten, Scope};

/// 解析器给 `print(xs, xs.pop())` 拼好的文字套上的记号：几个值先都求完，再转成文字。
pub const TOGETHER: &str = "$together";
/// `$kept(n)`：变量现在的值，类型知道以后再定要不要复制，见 `taken`。
pub const KEPT: &str = "$kept";
/// 关键字实参按书写顺序先求好的调用，见 `keywords`。
const ORDERED: &str = "$ordered";

/// 求一个表达式的值，会带来什么。
#[derive(Default)]
struct Effect {
    /// 调用函数：可能打印、读输入。
    acts: bool,
    /// 调用闭包：可能改外面任何一个变量。
    any: bool,
    /// 会改里面内容的变量。
    changes: BTreeSet<String>,
    /// 读到的变量。
    reads: BTreeSet<String>,
}

impl Effect {
    /// 求 `self` 会不会改到 `other` 读的东西。
    fn reaches(&self, other: &Effect) -> bool {
        self.any && !other.reads.is_empty() || !self.changes.is_disjoint(&other.reads)
    }
    fn quiet(&self) -> bool {
        !self.acts && !self.any && self.changes.is_empty()
    }
}

/// 改接收者的内置方法。
const CHANGING: [&str; 27] = [
    "add",
    "append",
    "clear",
    "difference_update",
    "discard",
    "extend",
    "insert",
    "intersection_update",
    "pop",
    "popitem",
    "push",
    "remove",
    "reverse",
    "setdefault",
    "sort",
    "sort_by",
    "swap",
    "symmetric_difference_update",
    "update",
    "$cut",
    "$del",
    "$extend",
    "$pop_at",
    "$put",
    "$settle",
    "$swap",
    "$take",
];

/// 只看不改的内置方法，解析时不知道接收者的类型，用名字判断。
const READING: [&str; 38] = [
    "center",
    "contains",
    "copy",
    "count",
    "decode",
    "difference",
    "encode",
    "endswith",
    "find",
    "get",
    "index",
    "intersection",
    "isalnum",
    "isalpha",
    "isdigit",
    "isdisjoint",
    "isspace",
    "issubset",
    "issuperset",
    "items",
    "join",
    "keys",
    "len",
    "ljust",
    "lower",
    "lstrip",
    "replace",
    "rfind",
    "rjust",
    "rstrip",
    "split",
    "splitlines",
    "startswith",
    "strip",
    "title",
    "union",
    "upper",
    "values",
];

/// 从里到外看每个表达式。
fn visit_exprs(expr: &Expr, visit: &mut dyn FnMut(&Expr)) {
    let _ = visit_expr_mut(&mut expr.clone(), &mut |expr| {
        visit(expr);
        Ok(())
    });
}

fn root(path: &str) -> String {
    path.split('.').next().unwrap_or(path).to_owned()
}

/// 内置函数里只算一个值的那些；用户的函数、读写文件的函数都不算。
fn plain_call(name: &str) -> bool {
    if name.starts_with('$') {
        return true;
    }
    let Some((module, short)) = name.split_once(':') else {
        return matches!(
            name,
            "len"
                | "str"
                | "abs"
                | "min"
                | "max"
                | "int"
                | "float"
                | "bool"
                | "round"
                | "ord"
                | "chr"
                | "sum"
                | "sorted"
        );
    };
    match module {
        "std/core" => !matches!(short, "input" | "assert_failed"),
        "std/string" | "std/math" | "std/path" => true,
        _ => name.starts_with(SORT_MODULE),
    }
}

/// `scope` 是 None 时还不知道类型（解析和名字解析时）：方法只按名字判断，不认识的当成会改接收者。
fn effect(scope: Option<&dyn Scope>, expr: &Expr) -> Effect {
    let mut found = Effect::default();
    // 隐藏变量只写一次，谁也改不到它。
    let read = |found: &mut Effect, path: &str| {
        if !path.starts_with('$') {
            found.reads.insert(root(path));
        }
    };
    visit_exprs(expr, &mut |expr| {
        // 接收者的路径和类型；`p.next()` 改不改 p 要看方法怎么声明。
        let method = |found: &mut Effect, path: Option<&str>, ty: Option<Type>, name: &str| {
            let changing = CHANGING.contains(&name);
            let changes = match (scope, ty) {
                (Some(scope), Some(ty)) if scope.has_method(ty, name) => {
                    found.acts = true;
                    scope.changes(ty, name)
                }
                (Some(_), Some(_)) => changing,
                _ => {
                    let reading = READING.contains(&name) || name.starts_with('$') && !changing;
                    found.acts |= !reading;
                    !reading
                }
            };
            if let Some(path) = path {
                read(found, path);
                if changes {
                    found.changes.insert(root(path));
                }
            }
            found.acts |= changes;
        };
        match expr {
            Expr::Variable(name) => {
                read(&mut found, name);
                // 把闭包交给别的函数去调用。
                let ty = scope.and_then(|scope| scope.place_type(name));
                found.any |= matches!(ty, Some(Type::Func(_) | Type::FuncRef(_)));
            }
            Expr::Field(path, _) | Expr::Index(path, _) | Expr::IndexField(path, ..) => {
                read(&mut found, path);
            }
            Expr::Borrow(path, mutable) | Expr::BorrowIndex(path, _, _, mutable) => {
                read(&mut found, path);
                if *mutable {
                    found.changes.insert(root(path));
                }
            }
            Expr::Method(path, name, _) => {
                let ty = scope.and_then(|scope| scope.place_type(path));
                method(&mut found, Some(path), ty, name);
            }
            Expr::ElementMethod(path, _, field, name, _) => {
                let ty = scope.and_then(|scope| scope.element_type(path, field));
                method(&mut found, Some(path), ty, name);
            }
            // 临时值上的方法改的是临时值；只按名字看，长链才不会越查越慢。
            Expr::Chain(_, name, _) => method(&mut found, None, None, name),
            Expr::Call(name, _) if plain_call(name) || name == COPY => {}
            // 解析时 `d.pop(k)` 还是名字带点的调用。
            Expr::Call(name, _) if !name.contains(':') && name.contains('.') => {
                let (path, name) = name.rsplit_once('.').expect("a dot");
                method(&mut found, Some(path), None, name);
            }
            Expr::Call(name, _) => {
                found.acts = true;
                found.any |= !name.contains(':');
            }
            Expr::Apply(..) | Expr::Invoke(..) => {
                found.acts = true;
                found.any = true;
            }
            // 里面有好几条语句的闭包、catch：不细看。
            Expr::Lambda(_, _, body) | Expr::Catch(_, _, body) if body.len() > 1 => {
                found.acts = true;
                found.any = true;
            }
            _ => {}
        }
    });
    found
}

/// 先求 `first` 再求 `second`，和反过来求，结果会不会不同。
fn matters(first: &Effect, second: &Effect) -> bool {
    first.acts && second.acts || first.reaches(second) || second.reaches(first)
}

/// 一眼看得出先后没有关系的值：字面量和变量，不用往下查。
fn still(expr: &Expr) -> bool {
    match expr {
        Expr::Int(_) | Expr::Float(_) | Expr::Bool(_) | Expr::Text(_) | Expr::Variable(_) => true,
        Expr::Tuple(items) => items.iter().all(still),
        Expr::Unary(_, value) => still(value),
        Expr::Binary(_, left, right) => still(left) && still(right),
        _ => false,
    }
}

fn block(mut lets: Vec<Instruction>, last: Instruction) -> Instruction {
    lets.push(last);
    let body = lets.into_iter().map(|line| (line, NO_POSITION)).collect();
    Instruction::If(Expr::Bool(true), body, Vec::new())
}

/// `xs[i] = value`：Python 先求右边，再求下标。
fn assigned(scope: &dyn Scope, index: &Expr, value: &Expr) -> bool {
    if still(index) && still(value) {
        return false;
    }
    let (at, right) = (effect(Some(scope), index), effect(Some(scope), value));
    if !matters(&at, &right) {
        return false;
    }
    // `d[p.next_key()] = p`：p 移进字典以前要先求下标。存进去的就是 p 自己，先后看不出区别。
    let mut names = Vec::new();
    stored(value, &mut names);
    let own = |name: &str| {
        let ty = scope.place_type(name);
        ty.is_some_and(|ty| !ty.is_reference() && !scope.immutable(ty))
    };
    let moved = right
        .reads
        .iter()
        .all(|name| names.contains(name) && own(name));
    !(moved && right.quiet())
}

/// 原样放进结果里的变量：`p`、`(p, q)`、`Pair(p, q)`。
fn stored(value: &Expr, names: &mut Vec<String>) {
    match value {
        Expr::Variable(name) => names.push(name.clone()),
        Expr::Tuple(items) | Expr::Array(items) | Expr::Variant(_, _, items) => {
            items.iter().for_each(|item| stored(item, names));
        }
        Expr::Record(_, fields) => fields.iter().for_each(|(_, item)| stored(item, names)),
        _ => {}
    }
}

/// 整条语句的改写。
pub fn statement(
    scope: &dyn Scope,
    instruction: &Instruction,
) -> Option<Result<Instruction, String>> {
    let hold = |ty: Option<Type>, value: &Expr| {
        let name = crate::desugar::hidden(scope, "right");
        let line = Instruction::Let(name.clone(), true, ty, value.clone());
        (vec![line], Expr::Variable(name))
    };
    match instruction {
        // `xs[i] += f()` 先读 `xs[i]`，写成的 `xs[i] = xs[i] + f()` 照原来的先后。
        Instruction::AssignIndex(path, index, value) => {
            let same = |old: &Expr| matches!(old, Expr::Index(other, at) if other == path && format!("{at:?}") == format!("{index:?}"));
            if updated(value, &same) || !assigned(scope, index, value) {
                return None;
            }
            let (lets, value) = hold(scope.element_type(path, ""), value);
            let last = Instruction::AssignIndex(path.clone(), index.clone(), value);
            Some(Ok(block(lets, last)))
        }
        Instruction::AssignIndexField(path, index, field, value) => {
            let same = |old: &Expr| matches!(old, Expr::IndexField(other, at, name) if other == path && name == field && format!("{at:?}") == format!("{index:?}"));
            if updated(value, &same) || !assigned(scope, index, value) {
                return None;
            }
            let (lets, value) = hold(scope.element_type(path, field), value);
            let last =
                Instruction::AssignIndexField(path.clone(), index.clone(), field.clone(), value);
            Some(Ok(block(lets, last)))
        }
        Instruction::Print(Expr::Call(name, args)) if name == TOGETHER => Some(
            together(scope, args).map(|(lets, text)| match lets.is_empty() {
                true => Instruction::Print(text),
                false => block(lets, Instruction::Print(text)),
            }),
        ),
        Instruction::Call(Expr::Call(write, args)) if write == PRINT_WRITE => {
            let [Expr::Call(name, parts), flush] = args.as_slice() else {
                return None;
            };
            if name != TOGETHER {
                return None;
            }
            Some(together(scope, parts).map(|(lets, text)| {
                let write = Expr::Call(write.clone(), vec![text, flush.clone()]);
                match lets.is_empty() {
                    true => Instruction::Call(write),
                    false => block(lets, Instruction::Call(write)),
                }
            }))
        }
        Instruction::Call(call) => {
            if let Expr::Collect(Collect::Value, name, body) = call {
                if name == ORDERED {
                    let mut lets: Vec<_> = body.iter().map(|(line, _)| line.clone()).collect();
                    let last = emitted(lets.pop()?)?;
                    return Some(Ok(block(lets, Instruction::Call(last))));
                }
            }
            let (lets, call) = arranged(scope, call)?;
            Some(Ok(block(lets, Instruction::Call(call))))
        }
        _ => None,
    }
}

/// `xs[i] = xs[i] + v`、`xs[i] = xs[i] ** v`：左边那一项就是要改的位置。
fn updated(value: &Expr, same: &dyn Fn(&Expr) -> bool) -> bool {
    match value {
        Expr::Binary(_, left, _) => same(left),
        Expr::Call(_, args) => args.len() == 2 && same(&args[0]),
        _ => false,
    }
}

fn emitted(line: Instruction) -> Option<Expr> {
    match line {
        Instruction::Call(Expr::Call(name, mut args)) if name == EMIT => args.pop(),
        _ => None,
    }
}

/// `print(a, b, c)` 的几个值。有一个会改到别的值时，先把它们都求出来：Python 打印的列表是改过以后的
/// 样子（几个值里放的是同一个列表），数字和字符串是当时的样子。
fn together(scope: &dyn Scope, args: &[Expr]) -> Result<(Vec<Instruction>, Expr), String> {
    let [Expr::Format(parts)] = args else {
        unreachable!("the text of a print")
    };
    let plain = || Ok((Vec::new(), Expr::Format(parts.clone())));
    let effects: Vec<_> = parts.iter().map(|part| effect(Some(scope), part)).collect();
    let Some(last) = effects.iter().enumerate().rposition(|(i, one)| {
        let others = effects.iter().enumerate().filter(|(j, _)| *j != i);
        others.into_iter().any(|(_, other)| one.reaches(other))
    }) else {
        return plain();
    };
    let mut lets = Vec::new();
    let mut shown = parts.clone();
    for i in 0..=last {
        let part = &parts[i];
        // 后面的值改不到它，它自己也不改什么：什么时候求都一样。
        let settled = effects[i + 1..]
            .iter()
            .all(|later| !later.reaches(&effects[i]));
        if effects[i].quiet() && settled {
            continue;
        }
        let Some(ty) = scope.owned_type(part) else {
            return plain();
        };
        shown[i] = match auto_borrow(part) {
            Some(place) if !copied(ty) && scope.immutable(ty) => {
                Expr::Variable(keep(scope, "shown", copy_of(place), &mut lets))
            }
            Some(_) if !copied(ty) => match part {
                Expr::Variable(_) | Expr::Field(..) => continue,
                _ => return Err(SHOWN.into()),
            },
            _ => Expr::Variable(keep(scope, "shown", part.clone(), &mut lets)),
        };
    }
    Ok((lets, Expr::Format(shown)))
}

const SHOWN: &str = "type mismatch: print works out every value before it writes the first one, and a later value here changes the list or dict that an earlier one is taken from; store the values with let first, one per line";

/// 表达式的改写。
pub fn rewrite(scope: &dyn Scope, expr: &Expr) -> Rewritten {
    match expr {
        Expr::Call(name, args) if name == TOGETHER => Some(together(scope, args).map(
            |(lets, text)| match lets.is_empty() {
                true => text,
                false => block_value(lets, text),
            },
        )),
        Expr::Call(name, args) if name == KEPT => Some(Ok(taken(scope, &args[0]))),
        // `f() in g()`：Python 先求左边。
        Expr::Binary(op, item, container)
            if (op == "in" || op == "not in") && !still(item) && !still(container) =>
        {
            let (one, all) = (effect(Some(scope), item), effect(Some(scope), container));
            if !matters(&one, &all) {
                return None;
            }
            let mut lets = Vec::new();
            let item = Expr::Variable(keep(scope, "item", (**item).clone(), &mut lets));
            let test = Expr::Binary(op.clone(), Box::new(item), container.clone());
            Some(Ok(block_value(lets, test)))
        }
        _ => {
            let (lets, call) = arranged(scope, expr)?;
            Some(Ok(block_value(lets, call)))
        }
    }
}

/// `grid[f()].append(g())`：Python 先求下标，再求实参。`p.move(y=f(), x=g())`：按书写顺序。
/// 后面跟着的 `?`、`catch` 也一起包进去。
fn arranged(scope: &dyn Scope, expr: &Expr) -> Option<(Vec<Instruction>, Expr)> {
    let mut lets = Vec::new();
    match expr {
        Expr::Try(inner) => {
            let (lets, inner) = arranged(scope, inner)?;
            Some((lets, Expr::Try(Box::new(inner))))
        }
        Expr::Catch(inner, name, body) => {
            let (lets, inner) = arranged(scope, inner)?;
            Some((
                lets,
                Expr::Catch(Box::new(inner), name.clone(), body.clone()),
            ))
        }
        Expr::ElementMethod(path, index, _, _, args)
            if still(index) && args.iter().all(|arg| apart(arg, path)) =>
        {
            None
        }
        Expr::Method(path, _, args) if args.iter().all(|arg| apart(arg, path)) => None,
        Expr::ElementMethod(path, index, field, method, args) => {
            let mut call = (index.clone(), args.clone());
            if !args.iter().all(still) || !still(index) {
                let at = effect(Some(scope), index);
                let after = args.iter().map(|arg| effect(Some(scope), arg));
                if !still_index(index) && after.into_iter().any(|arg| matters(&at, &arg)) {
                    let items = match &mut *call.0 {
                        Expr::Tuple(items) => items.as_mut_slice(),
                        index => std::slice::from_mut(index),
                    };
                    for item in items.iter_mut().filter(|item| !still_index(item)) {
                        *item = Expr::Variable(keep(scope, "step", taken(scope, item), &mut lets));
                    }
                }
            }
            named(scope, &mut call.1, &mut lets);
            let ty = scope.element_type(path, field);
            freed(scope, path, ty, method, &mut call.1, &mut lets);
            let (index, args) = call;
            let call =
                Expr::ElementMethod(path.clone(), index, field.clone(), method.clone(), args);
            (!lets.is_empty()).then_some((lets, call))
        }
        Expr::Method(path, method, args) => {
            let mut args = args.clone();
            named(scope, &mut args, &mut lets);
            freed(
                scope,
                path,
                scope.place_type(path),
                method,
                &mut args,
                &mut lets,
            );
            (!lets.is_empty()).then(|| (lets, Expr::Method(path.clone(), method.clone(), args)))
        }
        Expr::Call(name, args) if args.iter().any(|arg| lent(arg).is_some()) => {
            let mut args = args.clone();
            let mut roots: Vec<_> = args.iter().filter_map(lent).map(root).collect();
            let quick = |arg: &Expr, root: &String| lent(arg).is_some() || apart(arg, root);
            roots.retain(|root| !args.iter().all(|arg| quick(arg, root)));
            for root in roots {
                released(scope, &root, &mut args, false, &mut lets);
            }
            (!lets.is_empty()).then(|| (lets, Expr::Call(name.clone(), args)))
        }
        _ => None,
    }
}

/// 一眼看得出和变量 `path` 没有关系、也不调用什么的实参，多数调用到这里就不用往下查了。
fn apart(arg: &Expr, path: &str) -> bool {
    let other = |place: &str| root(place) != root(path);
    match arg {
        Expr::Int(_) | Expr::Float(_) | Expr::Bool(_) | Expr::Text(_) | Expr::Lambda(..) => true,
        Expr::Variable(name) | Expr::Field(name, _) | Expr::Borrow(name, _) => other(name),
        Expr::Unary(_, value) => apart(value, path),
        Expr::Binary(_, left, right) => apart(left, path) && apart(right, path),
        Expr::Format(parts) => parts.iter().all(|part| apart(part, path)),
        _ => false,
    }
}

/// `&mut xs`、`&mut rows[i]` 借的是哪个位置。
fn lent(arg: &Expr) -> Option<&str> {
    match arg {
        Expr::Borrow(path, true) | Expr::BorrowIndex(path, _, _, true) => Some(path),
        _ => None,
    }
}

/// `s.push(s.pop() + s.pop())`：方法要改接收者，实参又用到它。实参先求好，再借接收者。
fn freed(
    scope: &dyn Scope,
    path: &str,
    ty: Option<Type>,
    method: &str,
    args: &mut [Expr],
    lets: &mut Vec<Instruction>,
) {
    let Some(ty) = ty else {
        return;
    };
    let own = scope.has_method(ty, method);
    if own && scope.changes(ty, method) || !own && CHANGING.contains(&method) {
        released(scope, &root(path), args, !own, lets);
    }
}

/// 用到变量 `root` 的实参先求好，存进隐藏变量；排在它们前面的也一起，先后不变。内置方法的实参只读
/// 接收者时本来就行，`changed` 时只管会改它的。
fn released(
    scope: &dyn Scope,
    root: &str,
    args: &mut [Expr],
    changed: bool,
    lets: &mut Vec<Instruction>,
) {
    // 不用存的：前面刚存好的值，写明了 `&x` 的借用，还有接收者里的一块（不是数字、字符串）。后两种
    // 真的冲突，照原样报错。
    let stays = |arg: &Expr| {
        still_index(arg)
            || matches!(
                arg,
                Expr::Lambda(..) | Expr::Borrow(..) | Expr::BorrowIndex(..)
            )
            || auto_borrow(arg).is_some()
                && !scope.owned_type(arg).is_some_and(|ty| scope.immutable(ty))
    };
    let uses = |arg: &Expr| {
        let arg = keyword_arg(arg).map_or(arg, |(_, value)| value);
        if stays(arg) {
            return false;
        }
        let found = effect(Some(scope), arg);
        match changed {
            true => found.changes.contains(root),
            false => found.reads.contains(root),
        }
    };
    let Some(last) = args.iter().rposition(uses) else {
        return;
    };
    let effects: Vec<_> = args.iter().map(|arg| effect(Some(scope), arg)).collect();
    for i in 0..=last {
        let arg = match &mut args[i] {
            Expr::Call(name, inner) if name.starts_with("$kw:") => &mut inner[0],
            arg => arg,
        };
        let later = &effects[i + 1..=last];
        let settled = effects[i].quiet() && !later.iter().any(|later| later.reaches(&effects[i]));
        if stays(arg) || settled && !uses(arg) {
            continue;
        }
        *arg = Expr::Variable(keep(scope, "arg", taken(scope, arg), lets));
    }
}

/// 存进隐藏变量的值：位置里的字符串、列表复制一份，不从原处移走。
fn taken(scope: &dyn Scope, value: &Expr) -> Expr {
    let place = borrowed_value(value);
    match auto_borrow(&place) {
        Some(borrow) if scope.owned_type(value).is_some_and(|ty| !copied(ty)) => copy_of(borrow),
        _ => place,
    }
}

/// 解析时：求 `later` 改不到 `item` 用到的变量。
pub fn untouched(item: &Expr, later: &[Expr]) -> bool {
    let item = effect(None, item);
    later
        .iter()
        .all(|later| !effect(None, later).reaches(&item))
}

/// 位置里的下标有调用时，先算好存起来。
pub fn settled(scope: &dyn Scope, place: &Expr, lets: &mut Vec<Instruction>) -> Expr {
    match place {
        Expr::BorrowIndex(_, index, ..) if !still(index) && !effect(Some(scope), index).quiet() => {
            steady(scope, place, lets)
        }
        place => place.clone(),
    }
}

/// 存过一次的下标：再问一遍时不用再存。
fn still_index(index: &Expr) -> bool {
    match index {
        Expr::Tuple(items) => items.iter().all(still_index),
        Expr::Variable(name) => name.starts_with('$'),
        Expr::Int(_) | Expr::Text(_) | Expr::Bool(_) => true,
        _ => false,
    }
}

/// 方法的关键字实参：检查时按参数顺序排，这里先按书写顺序求好。
fn named(scope: &dyn Scope, args: &mut [Expr], lets: &mut Vec<Instruction>) {
    if !args.iter().any(|arg| keyword_arg(arg).is_some()) {
        return;
    }
    let written: Vec<_> = (0..args.len()).collect();
    let mut name = |lets: &mut Vec<Instruction>, value: Expr| keep(scope, "arg", value, lets);
    hoist(Some(scope), args, &written, false, &mut name, lets);
}

/// 实参按书写顺序求好，存进隐藏变量。`places[i]` 是第 i 个实参最后排在第几位；`moved` 时只管位置
/// 换过的。先后没有关系就什么也不做。
fn hoist(
    scope: Option<&dyn Scope>,
    args: &mut [Expr],
    places: &[usize],
    moved: bool,
    name: &mut dyn FnMut(&mut Vec<Instruction>, Expr) -> String,
    lets: &mut Vec<Instruction>,
) {
    let value =
        |arg: &Expr| keyword_arg(arg).map_or_else(|| arg.clone(), |(_, value)| value.clone());
    let effects: Vec<_> = args.iter().map(|arg| effect(scope, &value(arg))).collect();
    let swapped = |i: usize, j: usize| !moved || places[i] > places[j];
    let last = (0..args.len())
        .rev()
        .find(|&j| (0..j).any(|i| swapped(i, j) && matters(&effects[i], &effects[j])));
    let Some(last) = last else {
        return;
    };
    for i in 0..=last {
        let held = match &mut args[i] {
            Expr::Call(name, inner) if name.starts_with("$kw:") => &mut inner[0],
            arg => arg,
        };
        // 借用的变量传的是它自己；后面的值改不到它的，什么时候求都一样。
        let settled = effects[i].quiet()
            && !effects[i + 1..=last]
                .iter()
                .any(|later| later.reaches(&effects[i]));
        if matches!(held, Expr::Borrow(..) | Expr::Lambda(..)) || settled {
            continue;
        }
        let taken = kept(std::mem::replace(held, Expr::Bool(false)));
        *held = Expr::Variable(name(lets, taken));
    }
}

/// 变量、字段、元素现在的值；别的表达式就是它自己。
pub fn kept(value: Expr) -> Expr {
    match auto_borrow(&value) {
        Some(_) => Expr::Call(KEPT.into(), vec![value]),
        None => value,
    }
}

/// 名字解析时：普通函数的关键字实参马上要按参数顺序排好，先后有关系的先存起来。`params` 是参数名。
pub fn keywords(params: &[&str], args: &mut [Expr]) -> Vec<Instruction> {
    let mut lets = Vec::new();
    let place = |(i, arg): (usize, &Expr)| match keyword_arg(arg) {
        Some((key, _)) => params.iter().position(|name| *name == key),
        None => Some(i),
    };
    let Some(places) = args
        .iter()
        .enumerate()
        .map(place)
        .collect::<Option<Vec<_>>>()
    else {
        return lets;
    };
    if places.is_sorted() {
        return lets;
    }
    // 实参里还有这样的调用时，名字不能和它的重复。
    let text = format!("{args:?}");
    let depth = (0..)
        .find(|depth| !text.contains(&format!("$arg{depth}_")))
        .expect("a free name");
    let mut name = |lets: &mut Vec<Instruction>, value: Expr| {
        let name = format!("$arg{depth}_{}", lets.len());
        lets.push(Instruction::Let(name.clone(), false, None, value));
        name
    };
    hoist(None, args, &places, true, &mut name, &mut lets);
    lets
}

/// `keywords` 存好的值和调用合成一个表达式。
pub fn ordered(lets: Vec<Instruction>, call: Expr) -> Expr {
    if lets.is_empty() {
        return call;
    }
    match block_value(lets, call) {
        Expr::Collect(kind, _, body) => Expr::Collect(kind, ORDERED.into(), body),
        _ => unreachable!("a block"),
    }
}

/// `f(b=x(), a=y())?`：`?` 和 `catch` 跟着调用走，不留在外面。
pub fn lifted(expr: &mut Expr) {
    let inner = match expr {
        Expr::Try(inner) | Expr::Catch(inner, ..) | Expr::WithTypes(_, inner) => inner,
        _ => return,
    };
    let Expr::Collect(Collect::Value, name, body) = &mut **inner else {
        return;
    };
    if name != ORDERED {
        return;
    }
    let mut body = std::mem::take(body);
    let Some((Instruction::Call(Expr::Call(_, args)), _)) = body.last_mut() else {
        unreachable!("the value of a block")
    };
    let call = std::mem::replace(&mut args[0], Expr::Bool(false));
    let whole = std::mem::replace(expr, Expr::Bool(false));
    args[0] = match whole {
        Expr::Try(_) => Expr::Try(Box::new(call)),
        Expr::Catch(_, name, handler) => Expr::Catch(Box::new(call), name, handler),
        Expr::WithTypes(types, _) => Expr::WithTypes(types, Box::new(call)),
        _ => unreachable!("checked above"),
    };
    *expr = Expr::Collect(Collect::Value, ORDERED.into(), body);
}

/// 解析 `print` 时：几个值里有调用，可能会改到别的值，等知道类型再定。
pub fn shown(parts: Vec<Expr>) -> Expr {
    let calls = parts.iter().any(|part| !effect(None, part).quiet());
    let text = Expr::Format(parts);
    match calls {
        true => Expr::Call(TOGETHER.into(), vec![text]),
        false => text,
    }
}
