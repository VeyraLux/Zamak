//! `if v is not None:` 里面，`v` 就是它装着的那个值，同 Python。
//!
//! 从前往后走一遍函数体，记着此刻哪些变量和字段肯定不是 None，用到它们的地方改成读里面的值
//! （`v` → `v.Some$value`），检查器和生成器照普通字段处理。`is None` 的判断、`and`/`or`、三元、
//! 提前 `return`/`continue`/`break`、`assert` 都算；重新赋值、别的代码可能改到它，就不再算。
//! 要看类型才知道的（赋的值是不是 None、条件是不是 Option）由检查器记进 `Facts`，再走一遍。
//! 判断错了会读到空的内容，所以拿不准的一律不算。

use std::collections::{BTreeMap, BTreeSet};

use crate::compiler::{
    is_always, option_inner, terminates, Block, Expr, Function, Instruction, SourcePosition, Type,
    NO_POSITION,
};
use crate::desugar::{place, Scope, IS_NONE, IS_SOME, REBIND};
use crate::sharing::SHARED;

/// `Option.Some` 装着的值，在 `Option` 的字段里叫这个名字。
pub const PAYLOAD: &str = "Some$value";

/// （语句的位置, 变量或字段）。
pub type Places = BTreeSet<(SourcePosition, String)>;

/// 检查器看了类型才知道的事。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Facts {
    /// 赋给它的值不是 None。
    pub filled: Places,
    /// 它是 Option，直接写在条件里：`if name:`。
    pub tested: Places,
    /// 赋给它的值可能是 None。
    pub emptied: Places,
}

impl Facts {
    pub fn len(&self) -> usize {
        self.filled.len() + self.tested.len()
    }
    /// 并入检查器这一遍看到的，返回有没有变。先假设循环里赋的值都不是 None，看完一遍、再也没有
    /// 新的发现时，可能是 None 的才记进 `emptied`；按错的假设得出的 `filled` 都不要了，重新来。
    pub fn extend(&mut self, other: Facts) -> bool {
        let known = self.len();
        self.filled.extend(other.filled);
        self.tested.extend(other.tested);
        self.len() > known || self.doubt(other.emptied)
    }
    /// 这些地方赋的值可能是 None，返回是不是新知道的。
    fn doubt(&mut self, places: Places) -> bool {
        let known = self.emptied.len();
        self.emptied.extend(places);
        if self.emptied.len() > known {
            self.filled.clear();
            self.tested.clear();
            return true;
        }
        false
    }
    /// 检查器遇到错误就停下，后面的赋值还没看到：那些不再假设不是 None。返回有没有这样的。
    pub fn unseen(&mut self, trusted: &Places) -> bool {
        self.doubt(trusted.difference(&self.filled).cloned().collect())
    }
}

/// 变过的变量或字段。
#[derive(Clone)]
struct Change {
    path: String,
    /// 是不是整个换成别的值。
    whole: bool,
    /// 赋值语句的位置；借出去改的、方法改的没有。
    assigned: Option<SourcePosition>,
}

/// 肯定不是 None 的变量和字段，按源码的写法（`v`、`user.email`）。
type Known = BTreeSet<String>;

/// 去掉路径里读 Option 内容的那几段，得到源码的写法。
pub fn written(path: &str) -> String {
    let parts: Vec<&str> = path.split('.').filter(|part| *part != PAYLOAD).collect();
    parts.join(".")
}

/// 变量或字段的路径，按源码的写法。
pub fn written_place(expr: &Expr) -> Option<String> {
    match expr {
        Expr::Variable(name) | Expr::Borrow(name, false) => Some(written(name)),
        Expr::Field(root, field) => Some(written(&format!("{root}.{field}"))),
        _ => None,
    }
}

/// 要 `Option[T]`（或者借它）的地方给了判断过的 `v`：用整个 `v`，不是里面的值。
pub fn whole(scope: &dyn Scope, expr: &Expr, expected: Type) -> Option<Expr> {
    let owned = |ty: Type| ty.borrowable().map_or(ty, |(owned, _)| owned);
    option_inner(owned(expected))?;
    if let Expr::Call(name, args) = expr {
        let shared = (name == SHARED).then(|| whole(scope, &args[0], expected))??;
        return Some(Expr::Call(SHARED.into(), vec![shared]));
    }
    let path = match expr {
        Expr::Field(root, field) => format!("{root}.{field}"),
        Expr::Borrow(path, _) => path.clone(),
        _ => return None,
    };
    let path = path.strip_suffix(PAYLOAD)?.strip_suffix('.')?;
    let same = owned(scope.place_type(path)?) == owned(expected);
    same.then(|| match expr {
        Expr::Borrow(_, mutable) => Expr::Borrow(path.to_owned(), *mutable),
        _ => place(path),
    })
}

fn root(path: &str) -> &str {
    path.split('.').next().unwrap_or(path)
}

fn both(a: &Known, b: &Known) -> Known {
    a.intersection(b).cloned().collect()
}

/// 参数是 Option（或者借它）；`mutable` 只问 `&mut Option[T]`。
fn takes_option(ty: Type, mutable: bool) -> bool {
    let (owned, by) = ty.borrowable().unwrap_or((ty, None));
    option_inner(owned).is_some() && (!mutable || by == Some(true))
}

struct Narrow<'a> {
    functions: &'a BTreeMap<String, Function>,
    facts: &'a Facts,
    position: SourcePosition,
    known: Known,
    /// 第一遍只收集改过什么，不改写。
    first: bool,
    /// 有没有写 `is None`。
    asked: bool,
    /// 每个循环（按先后）里改过的，第一遍记下；`next` 是第二遍走到第几个。
    loops: Vec<Vec<Change>>,
    next: usize,
    /// 外面每层循环：各个 break 处都知道的；还没遇到 break 时是 None。
    breaks: Vec<Option<Known>>,
    /// 到目前为止改过的。
    changes: Vec<Change>,
    /// 循环里假设赋的值不是 None 的地方。
    trusted: Places,
    /// 在匿名函数里改过的变量：什么时候改说不准，一律不算。
    unsure: BTreeSet<String>,
    lambdas: usize,
    /// 会改 self 的方法。
    changers: BTreeSet<&'a str>,
    /// 收 `&mut Option[T]` 的方法参数：（方法名, 第几个），self 是第 0 个。
    fills: BTreeSet<(&'a str, usize)>,
}

/// 改写过的函数体，和循环里假设赋的值不是 None 的地方；用不着改写时是 None。
pub fn narrow(
    functions: &BTreeMap<String, Function>,
    facts: &Facts,
    body: &Block,
) -> Option<(Block, Places)> {
    let mut narrow = Narrow {
        functions,
        facts,
        position: NO_POSITION,
        known: Known::new(),
        first: true,
        asked: false,
        loops: Vec::new(),
        next: 0,
        breaks: Vec::new(),
        changes: Vec::new(),
        trusted: Places::new(),
        unsure: BTreeSet::new(),
        lambdas: 0,
        changers: BTreeSet::new(),
        fills: BTreeSet::new(),
    };
    let mut body = body.clone();
    narrow.block(&mut body);
    if !narrow.asked && facts.len() == 0 {
        return None;
    }
    for (name, function) in functions {
        let Some((_, method)) = name.rsplit_once('.') else {
            continue;
        };
        for (at, (_, ty)) in function.params.iter().enumerate() {
            if at == 0 && ty.borrowable().is_some_and(|(_, by)| by == Some(true)) {
                narrow.changers.insert(method);
            }
            if takes_option(*ty, true) {
                narrow.fills.insert((method, at));
            }
        }
    }
    // 会改 self 的方法现在才知道，再收集一次。
    for first in [true, false] {
        narrow.first = first;
        narrow.next = 0;
        narrow.position = NO_POSITION;
        if first {
            narrow.loops.clear();
            narrow.changes.clear();
        }
        narrow.block(&mut body);
    }
    Some((body, narrow.trusted))
}

impl Narrow<'_> {
    /// 改写一条路径：中间经过的 Option 都读里面的值；`inner` 说明最后一段也读。
    fn path(&self, path: &str, inner: bool) -> String {
        if self.known.is_empty() {
            return path.to_owned();
        }
        let mut source = String::new();
        let mut out = String::new();
        let parts: Vec<&str> = path.split('.').collect();
        for (at, part) in parts.iter().enumerate() {
            if at > 0 {
                source.push('.');
                out.push('.');
            }
            source.push_str(part);
            out.push_str(part);
            if (inner || at + 1 < parts.len()) && self.known.contains(&source) {
                out.push('.');
                out.push_str(PAYLOAD);
            }
        }
        out
    }

    /// `path` 要变了。`whole` 是整个换成别的值；否则只是里面的字段可能变，它自己是不是 None 不变。
    fn change(&mut self, path: &str, whole: bool) {
        let path = written(path);
        if self.lambdas > 0 {
            self.unsure.insert(root(&path).to_owned());
        }
        self.forget(&path, whole);
        self.changes.push(Change {
            path,
            whole,
            assigned: None,
        });
    }

    fn forget(&mut self, path: &str, whole: bool) {
        let inside = format!("{path}.");
        self.known
            .retain(|known| !(known.starts_with(&inside) || whole && known == path));
    }

    /// 新声明的名字：同名的旧变量已经不在了。
    fn declare(&mut self, name: &str) {
        self.forget(name, true);
    }

    /// `at` 处的语句声明了 `path` 或给它赋了值；检查器说它不是 None 时记下来。
    fn assigned(&mut self, at: SourcePosition, path: &str) {
        let at = (at, path.to_owned());
        let filled = self.facts.filled.contains(&at) && !self.facts.emptied.contains(&at);
        if filled && !self.first && !self.unsure.contains(root(path)) {
            self.known.insert(at.1);
        }
    }

    /// `at` 处的语句把 `path` 整个换成别的值。
    fn assign(&mut self, at: SourcePosition, path: &str) {
        self.change(path, true);
        self.changes.last_mut().expect("just pushed").assigned = Some(at);
        self.assigned(at, path);
    }

    /// 条件（已经改写过）的结果是 `truth` 时，肯定不是 None 的。
    fn implied(&self, condition: &Expr, truth: bool) -> Known {
        let mut found = Known::new();
        if self.first {
            return found;
        }
        match condition {
            Expr::Method(path, method, _)
                if method == IS_SOME && truth || method == IS_NONE && !truth =>
            {
                found.insert(written(path));
            }
            Expr::Unary('!', inner) => return self.implied(inner, !truth),
            Expr::Unary('b', inner) => match written_place(inner) {
                Some(path) => {
                    let at = (self.position, path);
                    if truth && self.facts.tested.contains(&at) {
                        found.insert(at.1);
                    }
                }
                None => return self.implied(inner, truth),
            },
            Expr::Binary(op, left, right) if op == "&&" || op == "||" => {
                // `a and b` 为真：两个都为真。为假：a 为假，或者 a 为真、b 为假。`or` 反过来。
                let on = op == "&&";
                found = self.implied(left, on);
                found.extend(self.implied(right, truth));
                if truth != on {
                    found = both(&found, &self.implied(left, truth));
                }
            }
            _ => {}
        }
        found.retain(|path| !self.unsure.contains(root(path)));
        found
    }

    /// 求过条件之后，结果是真、是假时各知道些什么。
    fn split(&mut self, condition: &mut Expr) -> (Known, Known) {
        let before = self.changes.len();
        self.expr(condition);
        let state = |truth| {
            let mut known = self.implied(condition, truth);
            // `n.next is not None and n.advance()`：后一半可能又改了它。
            for Change { path, whole, .. } in &self.changes[before..] {
                let inside = format!("{path}.");
                known.retain(|known| !(known.starts_with(&inside) || *whole && known == path));
            }
            known.extend(self.known.iter().cloned());
            known
        };
        (state(true), state(false))
    }

    /// 走代码块。返回 false 说明走不到末尾。
    fn block(&mut self, body: &mut Block) -> bool {
        for (instruction, position) in body {
            if *position != NO_POSITION {
                self.position = *position;
            }
            if !self.statement(instruction) {
                return false;
            }
        }
        true
    }

    fn statement(&mut self, instruction: &mut Instruction) -> bool {
        let at = self.position;
        match instruction {
            Instruction::Let(name, _, _, value) => {
                self.expr(value);
                self.declare(name);
                self.assigned(at, name);
            }
            Instruction::Unpack(names, _, value) => {
                self.expr(value);
                names.iter().for_each(|name| self.declare(name));
            }
            // 换成自己的一份：值没变，是不是 None 也没变。
            Instruction::Rebind(_, Expr::Call(call, _)) if call == REBIND => {}
            Instruction::Assign(name, value) | Instruction::Rebind(name, value) => {
                self.expr(value);
                self.assign(at, name);
            }
            Instruction::AssignField(root, field, value) => {
                self.expr(value);
                let source = format!("{root}.{field}");
                let path = self.path(&source, false);
                if let Some((first, rest)) = path.split_once('.').filter(|_| path != source) {
                    (*root, *field) = (first.to_owned(), rest.to_owned());
                }
                self.assign(at, &written(&source));
            }
            Instruction::AssignIndex(path, index, value)
            | Instruction::AssignIndexField(path, index, _, value) => {
                *path = self.path(path, true);
                self.expr(index);
                self.expr(value);
            }
            Instruction::Print(value) => self.expr(value),
            Instruction::Call(value) => {
                self.expr(value);
                return !terminates(value)
                    && !matches!(value, Expr::Call(name, _) if name == "std/core:assert_failed");
            }
            Instruction::Fail(value) | Instruction::Return(Some(value)) => {
                self.expr(value);
                return false;
            }
            Instruction::Return(None) | Instruction::Continue => return false,
            Instruction::Break => {
                if let Some(state) = self.breaks.last_mut() {
                    *state = Some(match state {
                        Some(known) => both(known, &self.known),
                        None => self.known.clone(),
                    });
                }
                return false;
            }
            Instruction::If(condition, yes, no) => {
                let always = is_always(condition);
                let (on, off) = self.split(condition);
                self.known = on;
                let reaches = self.block(yes);
                let after = std::mem::replace(&mut self.known, off);
                let skips = self.block(no) && !always;
                if reaches {
                    self.known = match skips {
                        true => both(&after, &self.known),
                        false => after,
                    };
                }
                return reaches || skips;
            }
            Instruction::Match(value, arms) => {
                let options = arms.iter().map(|((variant, _), _)| variant);
                self.matched(value, options);
                let before = self.known.clone();
                let mut reached: Option<Known> = None;
                for ((_, names), body) in arms {
                    self.known.clone_from(&before);
                    names.iter().for_each(|name| self.declare(name));
                    if self.block(body) {
                        reached = Some(match reached {
                            Some(known) => both(&known, &self.known),
                            None => self.known.clone(),
                        });
                    }
                }
                let falls = reached.is_some();
                self.known = reached.unwrap_or(before);
                return falls;
            }
            Instruction::While(condition, body) => {
                let entered = self.enter();
                let always = is_always(condition) || matches!(condition, Expr::Bool(true));
                let (on, off) = self.split(condition);
                self.breaks.push(None);
                self.known = on;
                self.block(body);
                self.known = match (self.breaks.pop().flatten(), always) {
                    (Some(known), true) => known,
                    (Some(known), false) => both(&known, &off),
                    (None, _) => off,
                };
                self.leave(entered);
            }
            Instruction::For(name, start, end, body) => {
                self.expr(start);
                self.expr(end);
                self.looped(&[name], body);
            }
            Instruction::Each(first, second, path, .., body) => {
                *path = self.path(path, true);
                let names: Vec<&String> = [&*first].into_iter().chain(second.as_ref()).collect();
                self.looped(&names, body);
            }
        }
        true
    }

    /// 进入循环：循环体可能再来一轮，里面会改的都先忘掉。里面只是重新赋值的，先假设赋的都不是
    /// None（`n -= 1`），检查器看到可能是 None 的会记进 `emptied`，再走一遍。
    fn enter(&mut self) -> (usize, usize) {
        let id = self.next;
        self.next += 1;
        if self.first {
            self.loops.push(Vec::new());
        } else {
            for change in self.loops[id].clone() {
                let place = change.assigned.map(|at| (at, change.path.clone()));
                let kept = place.filter(|place| !self.facts.emptied.contains(place));
                self.forget(&change.path, change.whole && kept.is_none());
                self.trusted
                    .extend(kept.filter(|(_, path)| self.known.contains(path)));
            }
        }
        (id, self.changes.len())
    }

    fn leave(&mut self, (id, before): (usize, usize)) {
        if self.first {
            self.loops[id] = self.changes[before..].to_vec();
        }
    }

    fn looped(&mut self, names: &[&String], body: &mut Block) {
        let entered = self.enter();
        let known = self.known.clone();
        names.iter().for_each(|name| self.declare(name));
        self.breaks.push(None);
        self.block(body);
        self.breaks.pop();
        self.known = known;
        self.leave(entered);
    }

    /// `match v:`，分支写的是 `Some(x)`、`None`：要看整个 Option。
    fn matched<'n>(
        &mut self,
        value: &mut Expr,
        mut variants: impl Iterator<Item = &'n Option<String>>,
    ) {
        match variants.any(|name| matches!(name.as_deref(), Some("Some" | "None"))) {
            true => self.outer(value),
            false => self.expr(value),
        }
    }

    /// 要整个 Option 的地方：只改写中间经过的。
    fn outer(&mut self, value: &mut Expr) {
        match value {
            Expr::Variable(_) => {}
            Expr::Field(root, field) => {
                let source = format!("{root}.{field}");
                let path = self.path(&source, false);
                if path != source {
                    *value = place(&path);
                }
            }
            Expr::Borrow(path, mutable) => {
                *path = self.path(path, false);
                if *mutable {
                    let path = path.clone();
                    self.change(&path, true);
                }
            }
            _ => self.expr(value),
        }
    }

    fn expr(&mut self, expr: &mut Expr) {
        match expr {
            Expr::Variable(name) => {
                if self.known.contains(name.as_str()) {
                    *expr = place(&self.path(name, true));
                }
            }
            Expr::Field(root, field) => {
                let source = format!("{root}.{field}");
                let path = self.path(&source, true);
                if path != source {
                    *expr = place(&path);
                }
            }
            Expr::Borrow(path, mutable) => {
                *path = self.path(path, true);
                if *mutable {
                    let path = path.clone();
                    self.change(&path, false);
                }
            }
            Expr::Index(path, index)
            | Expr::IndexField(path, index, _)
            | Expr::BorrowIndex(path, index, _, _) => {
                *path = self.path(path, true);
                self.expr(index);
            }
            Expr::Call(name, args) => {
                let function = self.functions.get(name.as_str());
                for (at, arg) in args.iter_mut().enumerate() {
                    let param = function.and_then(|function| function.params.get(at));
                    match param.is_some_and(|(_, ty)| takes_option(*ty, false)) {
                        true => self.outer(arg),
                        false => self.expr(arg),
                    }
                }
            }
            Expr::Method(path, method, args) => {
                let option = matches!(
                    method.as_str(),
                    IS_NONE | IS_SOME | "is_none" | "is_some" | "unwrap" | "unwrap_or"
                );
                self.asked |= method == IS_NONE || method == IS_SOME;
                *path = self.path(path, !option);
                let path = path.clone();
                self.method(method, args);
                if self.changers.contains(method.as_str()) {
                    self.change(&path, false);
                }
            }
            Expr::ElementMethod(path, index, _, method, args) => {
                *path = self.path(path, true);
                self.expr(index);
                self.method(method, args);
            }
            Expr::Chain(value, method, args) => {
                self.expr(value);
                self.method(method, args);
            }
            Expr::Apply(path, args) => {
                *path = self.path(path, true);
                self.values(args);
            }
            Expr::Invoke(callee, args) => {
                self.expr(callee);
                self.values(args);
            }
            Expr::Binary(op, left, right) if op == "&&" || op == "||" => {
                let on = op == "&&";
                let (yes, no) = self.split(left);
                let before = self.known.clone();
                self.known = if on { yes } else { no };
                self.expr(right);
                self.known = both(&before, &self.known);
            }
            Expr::Binary(_, left, right) | Expr::StringEqual(left, right) => {
                self.expr(left);
                self.expr(right);
            }
            // 条件里的 `v` 看整个 Option：None 也是假。
            Expr::Unary('b', inner) => self.outer(inner),
            Expr::Unary(_, inner)
            | Expr::ByteLen(inner)
            | Expr::CharLen(inner)
            | Expr::Formatted(inner, _)
            | Expr::WithTypes(_, inner)
            | Expr::Try(inner) => self.expr(inner),
            Expr::Format(items)
            | Expr::Array(items)
            | Expr::Tuple(items)
            | Expr::SetLit(items)
            | Expr::Variant(_, _, items) => items.iter_mut().for_each(|item| self.expr(item)),
            Expr::Record(_, fields) => fields.iter_mut().for_each(|(_, item)| self.expr(item)),
            Expr::MapLit(entries) => entries.iter_mut().for_each(|(key, value)| {
                self.expr(key);
                self.expr(value);
            }),
            Expr::If(condition, yes, no) => {
                let (on, off) = self.split(condition);
                self.known = on;
                self.expr(yes);
                let after = std::mem::replace(&mut self.known, off);
                self.expr(no);
                self.known = both(&after, &self.known);
            }
            Expr::Match(value, arms) => {
                let options = arms.iter().map(|((variant, _), _)| variant);
                self.matched(value, options);
                let before = self.known.clone();
                let mut after = before.clone();
                for ((_, names), arm) in arms {
                    self.known.clone_from(&before);
                    names.iter().for_each(|name| self.declare(name));
                    self.expr(arm);
                    after = both(&after, &self.known);
                }
                self.known = after;
            }
            Expr::Catch(inner, name, body) => {
                self.expr(inner);
                let after = self.known.clone();
                self.declare(name);
                let position = self.position;
                let falls = self.block(body);
                self.position = position;
                let caught = std::mem::replace(&mut self.known, after);
                if falls {
                    self.known = both(&caught, &self.known);
                }
            }
            // 匿名函数什么时候调用说不准：外面的变量在别处会改的话，里面不能当它不是 None。
            Expr::Lambda(params, _, body) => {
                let (before, position) = (self.known.clone(), self.position);
                let changed: BTreeSet<String> = self
                    .changes
                    .iter()
                    .map(|change| root(&change.path).to_owned())
                    .collect();
                changed.iter().for_each(|root| self.forget(root, true));
                params.iter().for_each(|(name, _)| self.declare(name));
                let breaks = std::mem::take(&mut self.breaks);
                self.lambdas += 1;
                self.block(body);
                self.lambdas -= 1;
                self.breaks = breaks;
                self.known = before;
                self.position = position;
            }
            Expr::Collect(_, _, body) => {
                let (before, position) = (self.known.clone(), self.position);
                self.block(body);
                self.known = both(&before, &self.known);
                self.position = position;
            }
            Expr::Text(_) | Expr::Int(_) | Expr::Float(_) | Expr::Bool(_) | Expr::FnRef(_) => {}
        }
    }

    fn method(&mut self, method: &str, args: &mut [Expr]) {
        for (at, arg) in args.iter_mut().enumerate() {
            match self.fills.contains(&(method, at + 1)) {
                true => self.outer(arg),
                false => self.expr(arg),
            }
        }
    }

    /// 传给函数值的实参：不知道它的参数是什么类型，借出去改的都当成可能变成 None。
    fn values(&mut self, args: &mut [Expr]) {
        for arg in args {
            match arg {
                Expr::Borrow(_, true) => self.outer(arg),
                _ => self.expr(arg),
            }
        }
    }
}
