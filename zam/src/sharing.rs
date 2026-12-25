//! 字符串、元组这类改不了的值，放进列表、存进结构体、传给函数之后还能接着用，同 Python。
//!
//! 所有权检查照旧：最后一次使用把值移走，不复制。检查器发现某个改不了的值移走之后还在用，就记下
//! 名字交给 `share`：它从后往前走一遍函数体，把后面还要用到这个名字的地方标成 `$shared(name)`，再
//! 重新检查；检查器和生成器看到这个记号就复制一份。能改的值（列表、字典、结构体）不这样做：Python
//! 里两个名字是同一个对象，复制了结果就不一样，所以仍然报错。

use std::collections::{BTreeMap, BTreeSet};

use crate::compiler::{
    auto_borrow, block_roots, copied, copy_of, expr_roots, keyword_arg, Block, Expr, Function,
    Instruction, Type, COPY, EMIT,
};
use crate::desugar::{kept, Rewritten, Scope};
use crate::narrow::PAYLOAD;

/// `$shared(name)`：给出 name 的值，name 照样能用。
pub const SHARED: &str = "$shared";

/// 要共用的名字。true 是每一处都复制：按“后面还用不用”来分不够，比如值还被闭包或循环借着。
pub type Names = BTreeMap<String, bool>;

/// 从某处往后还会用到的名字。
type Live = BTreeSet<String>;

/// 会把实参留下来的容器方法：（方法名, 第几个实参）。
const KEEPS: &[(&str, usize)] = &[
    ("append", 0),
    ("push", 0),
    ("insert", 0),
    ("insert", 1),
    ("add", 0),
    ("setdefault", 0),
    ("setdefault", 1),
    ("get", 1),
    ("pop", 1),
];

/// `$shared(name)` 换成副本。名字在别的代码块里可以是别的类型，那时照原来的写法处理。
/// 结构体里、列表里改不了的值（`node.pair`、`pairs[0]`）读出来也是副本，同字符串，原来的地方不动。
pub fn rewrite(scope: &dyn Scope, expr: &Expr) -> Rewritten {
    let shared = |expr: &Expr| match expr {
        Expr::Call(name, args) if name == SHARED => Some(kept(scope, &args[0])),
        _ => None,
    };
    if let Expr::Chain(receiver, method, args) = expr {
        return shared(receiver).map(|value| {
            Ok(match value {
                Expr::Variable(name) => Expr::Method(name, method.clone(), args.clone()),
                value => Expr::Chain(Box::new(value), method.clone(), args.clone()),
            })
        });
    }
    let (ty, place) = match expr {
        Expr::Field(root, field) => {
            let path = format!("{root}.{field}");
            (scope.place_type(&path), Expr::Borrow(path, false))
        }
        Expr::Index(path, _) | Expr::IndexField(path, _, _) => {
            let place = auto_borrow(expr)?;
            let Expr::BorrowIndex(_, _, field, _) = &place else {
                return None;
            };
            (scope.element_type(path, field), place)
        }
        _ => return shared(expr).map(Ok),
    };
    let copies = matches!(ty, Some(ty @ Type::Record(_)) if !copied(ty) && scope.immutable(ty));
    copies.then(|| Ok(copy_of(place)))
}

struct Share<'a> {
    functions: &'a BTreeMap<String, Function>,
    names: &'a Names,
    /// 结构体里按值收参数的方法：（方法名, 第几个参数），self 是第 0 个。
    methods: BTreeSet<(&'a str, usize)>,
    /// 外面每层循环：这一轮结束或跳出循环时要还在的名字。
    loops: Vec<Live>,
}

/// 在函数体里标出要复制的地方。
pub fn share(functions: &BTreeMap<String, Function>, names: &Names, body: &mut Block) {
    let mut methods = BTreeSet::new();
    for (name, function) in functions {
        let Some((_, method)) = name.rsplit_once('.') else {
            continue;
        };
        for (at, (_, ty)) in function.params.iter().enumerate() {
            if !ty.is_reference() {
                methods.insert((method, at));
            }
        }
    }
    let mut share = Share {
        functions,
        names,
        methods,
        loops: Vec::new(),
    };
    share.block(body, &mut Live::new());
}

/// 代码块里声明的名字。
fn declared(body: &Block, out: &mut Live) {
    for (instruction, _) in body {
        match instruction {
            Instruction::Let(name, ..) => {
                out.insert(name.clone());
            }
            Instruction::Unpack(names, ..) => out.extend(names.iter().cloned()),
            Instruction::If(_, yes, no) => {
                declared(yes, out);
                declared(no, out);
            }
            Instruction::While(_, body) => declared(body, out),
            Instruction::For(name, _, _, body) => {
                out.insert(name.clone());
                declared(body, out);
            }
            Instruction::Each(first, second, .., body) => {
                out.insert(first.clone());
                out.extend(second.clone());
                declared(body, out);
            }
            Instruction::Match(_, arms) => {
                for ((_, names), body) in arms {
                    out.extend(names.iter().cloned());
                    declared(body, out);
                }
            }
            _ => {}
        }
    }
}

impl Share<'_> {
    fn used(&self, path: &str, live: &mut Live) {
        let root = path.split('.').next().unwrap_or(path);
        if self.names.contains_key(root) {
            live.insert(root.to_owned());
        }
    }

    /// 从后往前走代码块：进来时 `live` 是代码块之后还会用到的，出去时从代码块开头算起。
    fn block(&mut self, body: &mut Block, live: &mut Live) {
        for (instruction, _) in body.iter_mut().rev() {
            self.statement(instruction, live);
        }
    }

    fn statement(&mut self, instruction: &mut Instruction, live: &mut Live) {
        match instruction {
            Instruction::Let(name, _, _, value)
            | Instruction::Assign(name, value)
            | Instruction::Rebind(name, value) => {
                live.remove(name);
                self.value(value, true, live);
            }
            Instruction::Unpack(names, _, value) => {
                live.retain(|name| !names.contains(name));
                self.value(value, true, live);
            }
            Instruction::AssignField(path, _, value) => {
                self.used(path, live);
                self.value(value, true, live);
            }
            Instruction::AssignIndex(path, index, value)
            | Instruction::AssignIndexField(path, index, _, value) => {
                self.used(path, live);
                self.value(index, true, live);
                self.value(value, true, live);
            }
            Instruction::Print(value) => self.value(value, false, live),
            // catch 块最后单独一个名字是整块的值。
            Instruction::Call(value) => self.value(value, true, live),
            Instruction::Fail(value) | Instruction::Return(Some(value)) => {
                live.clear();
                self.value(value, true, live);
            }
            Instruction::Return(None) => live.clear(),
            Instruction::Break | Instruction::Continue => {
                *live = self.loops.last().cloned().unwrap_or_default();
            }
            Instruction::If(condition, yes, no) => {
                let mut other = live.clone();
                self.block(yes, &mut other);
                self.block(no, live);
                live.extend(other);
                self.value(condition, false, live);
            }
            Instruction::Match(value, arms) => {
                let after = std::mem::take(live);
                for ((_, names), body) in arms {
                    let mut other = after.clone();
                    self.block(body, &mut other);
                    other.retain(|name| !names.contains(name));
                    live.extend(other);
                }
                self.value(value, false, live);
            }
            Instruction::While(condition, body) => {
                self.repeated(Some(condition), &[], body, live);
            }
            Instruction::For(name, start, end, body) => {
                self.repeated(None, &[name], body, live);
                self.value(end, false, live);
                self.value(start, false, live);
            }
            Instruction::Each(first, second, path, .., body) => {
                let names: Vec<&String> = [&*first].into_iter().chain(second.as_ref()).collect();
                self.repeated(None, &names, body, live);
                self.used(path, live);
            }
        }
    }

    /// 循环体可能再来一轮，所以每一轮结束时，循环外面声明的名字都要还在；检查器也是这样要求的。
    fn repeated(
        &mut self,
        condition: Option<&mut Expr>,
        bound: &[&String],
        body: &mut Block,
        live: &mut Live,
    ) {
        let mut inner: Live = bound.iter().map(|name| (*name).clone()).collect();
        declared(body, &mut inner);
        let mut used = BTreeSet::new();
        block_roots(body, &mut used);
        used.iter()
            .filter(|name| !inner.contains(*name))
            .for_each(|name| self.used(name, live));
        let outer: Live = self
            .names
            .keys()
            .filter(|name| !inner.contains(*name))
            .cloned()
            .collect();
        if let Some(condition) = condition {
            expr_roots(condition, &mut used);
            used.iter()
                .filter(|name| !inner.contains(*name))
                .for_each(|name| self.used(name, live));
            self.value(condition, false, &mut outer.clone());
        }
        self.loops.push(outer.clone());
        self.block(body, &mut outer.clone());
        self.loops.pop();
    }

    /// 从后往前走一个表达式。`kept` 说明它的值会留下来：存起来、返回，或者按值传走。
    fn value(&mut self, expr: &mut Expr, kept: bool, live: &mut Live) {
        match expr {
            Expr::Variable(name) => {
                let name = name.clone();
                if kept && self.shared(&name, live) {
                    *expr = Expr::Call(SHARED.into(), vec![Expr::Variable(name.clone())]);
                }
                self.used(&name, live);
            }
            // 判断过的 `v` 放进要 Option 的地方：整个 v 都交出去。
            Expr::Field(root, field) if field == PAYLOAD => {
                let root = root.clone();
                if kept && self.shared(&root, live) {
                    let value = std::mem::replace(expr, Expr::Bool(false));
                    *expr = Expr::Call(SHARED.into(), vec![value]);
                }
                self.used(&root, live);
            }
            Expr::Borrow(path, _) | Expr::Field(path, _) => self.used(path, live),
            Expr::Index(path, index)
            | Expr::IndexField(path, index, _)
            | Expr::BorrowIndex(path, index, _, _) => {
                self.used(path, live);
                self.value(index, false, live);
            }
            Expr::Call(name, args) if name == COPY => {
                args.iter_mut().for_each(|arg| self.value(arg, false, live));
            }
            Expr::Call(name, args) => {
                let keyword = name.starts_with("$kw:");
                let params = self.functions.get(name.as_str()).map(|f| &f.params);
                let takes = (0..args.len()).map(|at| match params {
                    Some(params) => params.get(at).is_some_and(|(_, ty)| !ty.is_reference()),
                    None => name == EMIT || keyword && kept,
                });
                let takes: Vec<bool> = takes.collect();
                self.args(args, |at| takes[at], live);
            }
            Expr::Method(path, method, args) => {
                self.method(method, args, live);
                if self.methods.contains(&(method.as_str(), 0)) && self.shared(path, live) {
                    let value = Expr::Call(SHARED.into(), vec![Expr::Variable(path.clone())]);
                    self.used(path, live);
                    *expr = Expr::Chain(
                        Box::new(value),
                        std::mem::take(method),
                        std::mem::take(args),
                    );
                    return;
                }
                self.used(path, live);
            }
            Expr::ElementMethod(path, index, _, method, args) => {
                self.method(method, args, live);
                self.used(path, live);
                self.value(index, false, live);
            }
            Expr::Chain(receiver, method, args) => {
                self.method(method, args, live);
                self.value(receiver, false, live);
            }
            // 函数值的参数按不按值收，要看它的类型，这里不知道。
            Expr::Apply(path, args) => {
                self.args(args, |_| false, live);
                self.used(path, live);
            }
            Expr::Invoke(callee, args) => {
                self.args(args, |_| false, live);
                self.value(callee, false, live);
            }
            Expr::WithTypes(_, inner) | Expr::Try(inner) => self.value(inner, kept, live),
            Expr::Catch(inner, _, body) => {
                let mut other = live.clone();
                self.block(body, &mut other);
                live.extend(other);
                self.value(inner, kept, live);
            }
            Expr::Unary(_, inner)
            | Expr::ByteLen(inner)
            | Expr::CharLen(inner)
            | Expr::Formatted(inner, _) => self.value(inner, false, live),
            Expr::Binary(_, left, right) | Expr::StringEqual(left, right) => {
                self.value(right, false, live);
                self.value(left, false, live);
            }
            Expr::Format(items) => self.all(items.iter_mut(), false, live),
            Expr::Array(items)
            | Expr::Tuple(items)
            | Expr::SetLit(items)
            | Expr::Variant(_, _, items) => self.all(items.iter_mut(), true, live),
            Expr::Record(_, fields) => {
                self.all(fields.iter_mut().map(|(_, value)| value), true, live);
            }
            Expr::MapLit(entries) => {
                let items = entries.iter_mut().flat_map(|(key, value)| [key, value]);
                let items: Vec<&mut Expr> = items.collect();
                self.all(items.into_iter(), true, live);
            }
            Expr::If(condition, yes, no) => {
                let mut other = live.clone();
                self.value(yes, kept, &mut other);
                self.value(no, kept, live);
                live.extend(other);
                self.value(condition, false, live);
            }
            Expr::Match(value, arms) => {
                let after = std::mem::take(live);
                for ((_, names), arm) in arms {
                    let mut other = after.clone();
                    self.value(arm, kept, &mut other);
                    other.retain(|name| !names.contains(name));
                    live.extend(other);
                }
                self.value(value, false, live);
            }
            // 函数体自成一段；它用到的外层变量，在写出它的地方就算用到了。
            Expr::Lambda(_, _, body) => {
                let loops = std::mem::take(&mut self.loops);
                self.block(body, &mut Live::new());
                self.loops = loops;
                let mut used = BTreeSet::new();
                block_roots(body, &mut used);
                used.iter().for_each(|name| self.used(name, live));
            }
            Expr::Collect(_, _, body) => self.block(body, live),
            Expr::Text(_) | Expr::Int(_) | Expr::Float(_) | Expr::Bool(_) | Expr::FnRef(_) => {}
        }
    }

    fn all<'e>(
        &mut self,
        items: impl DoubleEndedIterator<Item = &'e mut Expr>,
        kept: bool,
        live: &mut Live,
    ) {
        items.rev().for_each(|item| self.value(item, kept, live));
    }

    /// 这里取走 `name` 的值，要不要复制一份。
    fn shared(&self, name: &str, live: &Live) -> bool {
        self.names
            .get(name)
            .is_some_and(|always| *always || live.contains(name))
    }

    fn method(&mut self, method: &str, args: &mut [Expr], live: &mut Live) {
        let takes = (0..args.len())
            .map(|at| KEEPS.contains(&(method, at)) || self.methods.contains(&(method, at + 1)));
        let takes: Vec<bool> = takes.collect();
        self.args(args, |at| takes[at], live);
    }

    fn args(&mut self, args: &mut [Expr], takes: impl Fn(usize) -> bool, live: &mut Live) {
        for (at, arg) in args.iter_mut().enumerate().rev() {
            let value = keyword_arg(arg).map_or(&*arg, |(_, value)| value);
            let always =
                matches!(value, Expr::Variable(name) if self.names.get(name) == Some(&true));
            self.value(arg, takes(at) || always, live);
        }
    }
}
