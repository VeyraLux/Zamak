//! 字符串方法的 Python 写法里实参可多可少的那些：`s.split(",", 1)`、`s.strip("/")`、
//! `s.find("a", 2, 9)`、`s.startswith(("http://", "https://"))`。改写成 `native.rs` 里 `$` 开头的
//! 内建函数。参数最少的写法（`s.split(",")`、`s.strip()`）不经过这里，由 `compiler::string_method`
//! 直接对到 std/string。检查器与生成器经 `desugar` 共用。

use crate::collections::{is_none, keep, method_of, part, steady};
use crate::compiler::{
    char_at, is_bytes, is_string, keyword_arg, tuple_fields, Expr, Instruction, Type,
};
use crate::desugar::{binary, block_value, borrowed_place, Rewritten, Scope};

/// 一个方法：参数名、其中能写成 `name=value` 的、至少要几个、`std/string` 里现成的写法收几个，
/// 报错里给的用法。
pub struct Method {
    pub name: &'static str,
    params: &'static [&'static str],
    pub keywords: &'static [&'static str],
    pub required: usize,
    plain: &'static [usize],
    pub usage: &'static str,
}

pub const fn method(
    name: &'static str,
    params: &'static [&'static str],
    keywords: &'static [&'static str],
    required: usize,
    plain: &'static [usize],
    usage: &'static str,
) -> Method {
    Method {
        name,
        params,
        keywords,
        required,
        plain,
        usage,
    }
}

const RANGE: &[&str] = &["sub", "start", "end"];
const AFFIX: &[&str] = &["prefix", "start", "end"];
const SPLIT: &[&str] = &["sep", "maxsplit"];

#[rustfmt::skip]
const METHODS: &[Method] = &[
    method("split", SPLIT, SPLIT, 0, &[0, 1], "s.split(), s.split(sep), s.split(sep, maxsplit)"),
    method("rsplit", SPLIT, SPLIT, 0, &[], "s.rsplit(), s.rsplit(sep), s.rsplit(sep, maxsplit)"),
    method("splitlines", &["keepends"], &["keepends"], 0, &[], "s.splitlines(), s.splitlines(True)"),
    method("partition", &["sep"], &[], 1, &[], "s.partition(sep)"),
    method("rpartition", &["sep"], &[], 1, &[], "s.rpartition(sep)"),
    method("strip", &["chars"], &[], 0, &[0], "s.strip(), s.strip(chars)"),
    method("lstrip", &["chars"], &[], 0, &[0], "s.lstrip(), s.lstrip(chars)"),
    method("rstrip", &["chars"], &[], 0, &[0], "s.rstrip(), s.rstrip(chars)"),
    method("replace", &["old", "new", "count"], &["count"], 2, &[2], "s.replace(old, new), s.replace(old, new, count)"),
    method("find", RANGE, &[], 1, &[1, 2], "s.find(sub), s.find(sub, start), s.find(sub, start, end)"),
    method("rfind", RANGE, &[], 1, &[1], "s.rfind(sub), s.rfind(sub, start), s.rfind(sub, start, end)"),
    method("index", RANGE, &[], 1, &[1], "s.index(sub), s.index(sub, start), s.index(sub, start, end)"),
    method("rindex", RANGE, &[], 1, &[], "s.rindex(sub), s.rindex(sub, start), s.rindex(sub, start, end)"),
    method("count", RANGE, &[], 1, &[1], "s.count(sub), s.count(sub, start), s.count(sub, start, end)"),
    method("startswith", AFFIX, &[], 1, &[1], "s.startswith(prefix), s.startswith(prefix, start, end)"),
    method("endswith", AFFIX, &[], 1, &[1], "s.endswith(suffix), s.endswith(suffix, start, end)"),
    method("expandtabs", &["tabsize"], &["tabsize"], 0, &[1], "s.expandtabs(), s.expandtabs(tabsize)"),
    method("encode", &["encoding"], &["encoding"], 0, &[0], "s.encode()"),
    method("ljust", &["width", "fillchar"], &[], 1, &[1, 2], "s.ljust(width), s.ljust(width, fillchar)"),
    method("rjust", &["width", "fillchar"], &[], 1, &[1, 2], "s.rjust(width), s.rjust(width, fillchar)"),
    method("center", &["width", "fillchar"], &[], 1, &[1, 2], "s.center(width), s.center(width, fillchar)"),
    method("zfill", &["width"], &[], 1, &[1], "s.zfill(width)"),
    method("removeprefix", &["prefix"], &[], 1, &[1], "s.removeprefix(prefix)"),
    method("removesuffix", &["suffix"], &[], 1, &[1], "s.removesuffix(suffix)"),
    method("lower", &[], &[], 0, &[0], "s.lower()"),
    method("upper", &[], &[], 0, &[0], "s.upper()"),
    method("casefold", &[], &[], 0, &[0], "s.casefold()"),
    method("swapcase", &[], &[], 0, &[0], "s.swapcase()"),
    method("title", &[], &[], 0, &[0], "s.title()"),
    method("capitalize", &[], &[], 0, &[0], "s.capitalize()"),
    method("isalpha", &[], &[], 0, &[0], "s.isalpha()"),
    method("isdigit", &[], &[], 0, &[0], "s.isdigit()"),
    method("isdecimal", &[], &[], 0, &[0], "s.isdecimal()"),
    method("isnumeric", &[], &[], 0, &[0], "s.isnumeric()"),
    method("isalnum", &[], &[], 0, &[0], "s.isalnum()"),
    method("isspace", &[], &[], 0, &[0], "s.isspace()"),
    method("isupper", &[], &[], 0, &[0], "s.isupper()"),
    method("islower", &[], &[], 0, &[0], "s.islower()"),
    method("istitle", &[], &[], 0, &[0], "s.istitle()"),
    method("isascii", &[], &[], 0, &[0], "s.isascii()"),
    method("isidentifier", &[], &[], 0, &[0], "s.isidentifier()"),
    method("isprintable", &[], &[], 0, &[0], "s.isprintable()"),
];

/// Python 的 `string` 模块里的常量：`string.digits`。
pub const CONSTANTS: &[(&str, &str)] = &[
    ("ascii_lowercase", "abcdefghijklmnopqrstuvwxyz"),
    ("ascii_uppercase", "ABCDEFGHIJKLMNOPQRSTUVWXYZ"),
    (
        "ascii_letters",
        "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ",
    ),
    ("digits", "0123456789"),
    ("hexdigits", "0123456789abcdefABCDEF"),
    ("octdigits", "01234567"),
    ("punctuation", "!\"#$%&'()*+,-./:;<=>?@[\\]^_`{|}~"),
    ("whitespace", " \t\n\r\u{b}\u{c}"),
    (
        "printable",
        "0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ!\"#$%&'()*+,-./:;<=>?@[\\]^_`{|}~ \t\n\r\u{b}\u{c}",
    ),
];

fn known(name: &str) -> Option<&'static Method> {
    METHODS.iter().find(|method| method.name == name)
}

/// 不看类型就知道 std/string 里有现成的写法。
fn plain(method: &Method, args: &[Expr]) -> bool {
    let simple = |arg: &Expr| keyword_arg(arg).is_none() && !is_none(arg);
    method.plain.contains(&args.len()) && args.iter().all(simple)
}

/// 改写后会调用的内建函数，生成器按这个把它们的 C 实现带上。
pub fn helpers(name: &str, args: &[Expr]) -> &'static [&'static str] {
    match known(name) {
        Some(method) if !plain(method, args) => match name {
            "split" => &["words", "split", "$words_n", "$split_n"],
            "rsplit" => &["words", "$rwords_n", "$rsplit_n"],
            "splitlines" => &["$splitlines"],
            "partition" | "rpartition" => &["$cut_at", "$part"],
            "strip" | "lstrip" | "rstrip" => &["$strip"],
            "replace" => &["$replace_n"],
            "find" | "rfind" | "index" | "rindex" | "count" => &["$find_in"],
            "startswith" | "endswith" => &["$match_in"],
            "expandtabs" => &["expandtabs"],
            _ => &[],
        },
        _ => &[],
    }
}

/// 报错里 `$split_n` 这类内建函数写成用户写的方法名。
pub fn written_as(helper: &str) -> Option<&'static str> {
    Some(match helper {
        "$words_n" | "$split_n" => "split",
        "$rwords_n" | "$rsplit_n" => "rsplit",
        "$splitlines" => "splitlines",
        "$cut_at" | "$part" => "partition",
        "$strip" => "strip",
        "$replace_n" => "replace",
        "$find_in" => "find",
        "$match_in" => "startswith",
        _ => return None,
    })
}

/// 接收者是字符串时，把它写成实参（借用、临时值、第 i 个字符）。
fn receiver(scope: &dyn Scope, expr: &Expr) -> Option<Expr> {
    let text = |ty: Option<Type>| ty.is_some_and(is_string);
    match expr {
        Expr::Method(path, ..) => {
            text(scope.place_type(path)).then(|| Expr::Borrow(path.clone(), false))
        }
        Expr::ElementMethod(path, index, field, ..) => {
            if field.is_empty() && text(scope.place_type(path)) {
                return Some(char_at(path, index));
            }
            text(scope.element_type(path, field))
                .then(|| Expr::BorrowIndex(path.clone(), index.clone(), field.clone(), false))
        }
        Expr::Chain(value, ..) => text(scope.owned_type(value)).then(|| (**value).clone()),
        _ => None,
    }
}

fn call(name: &str, args: Vec<Expr>) -> Expr {
    Expr::Call(format!("std/string:{name}"), args)
}

/// 写两遍也只算一次的字符串：字面量、位置；别的先存进隐藏变量。
fn reused(scope: &dyn Scope, value: &Expr, lets: &mut Vec<Instruction>) -> Expr {
    match value {
        Expr::Text(_) => value.clone(),
        value => match borrowed_place(scope, value) {
            Some(place) => steady(scope, &place, lets),
            None => Expr::Variable(keep(scope, "text", value.clone(), lets)),
        },
    }
}

/// 要写的方法不是最简单的写法时改写。
pub fn rewrite(scope: &dyn Scope, expr: &Expr) -> Rewritten {
    let (name, args) = method_of(expr)?;
    if name == "decode" {
        return decoded(scope, expr, args);
    }
    let method = known(name)?;
    if plain(method, args) {
        // `s.startswith(prefixes)`：prefixes 是一个元组。
        return match (name, args) {
            ("startswith" | "endswith", [affix]) if !matches!(affix, Expr::Text(_)) => {
                if let Some(error) = listed_affixes(scope, name, affix) {
                    return receiver(scope, expr).map(|_| Err(error));
                }
                let affixes = tuple_items(scope, affix)?;
                Some(any_affix(
                    scope,
                    &receiver(scope, expr)?,
                    name,
                    affixes,
                    &[],
                ))
            }
            _ => None,
        };
    }
    let text = receiver(scope, expr)?;
    let mut args = match bound(method, args) {
        Ok(args) => args,
        Err(error) => return Some(Err(error)),
    };
    // 写了 None 的实参同没写。
    for arg in &mut args {
        if arg.as_ref().is_some_and(is_none) {
            *arg = None;
        }
    }
    if args.iter().take(method.required).any(Option::is_none) {
        return None;
    }
    let mut args = args.into_iter();
    let mut next = || args.next().flatten();
    Some(Ok(match name {
        "split" | "rsplit" => {
            let right = name == "rsplit";
            match (next(), next()) {
                (None, None) => call("words", vec![text]),
                (None, Some(count)) => {
                    let name = if right { "$rwords_n" } else { "$words_n" };
                    call(name, vec![text, count])
                }
                (Some(sep), None) if !right => call("split", vec![text, sep]),
                (Some(sep), count) => {
                    let name = if right { "$rsplit_n" } else { "$split_n" };
                    call(name, vec![text, sep, count.unwrap_or(Expr::Int(-1))])
                }
            }
        }
        "splitlines" => call(
            "$splitlines",
            vec![text, next().unwrap_or(Expr::Bool(false))],
        ),
        "partition" | "rpartition" => {
            let mut lets = Vec::new();
            let text = reused(scope, &text, &mut lets);
            let sep = reused(scope, &next()?, &mut lets);
            let last = Expr::Bool(name == "rpartition");
            let cut = call("$cut_at", vec![text.clone(), sep.clone(), last]);
            let at = Expr::Variable(keep(scope, "at", cut, &mut lets));
            let piece = |which| {
                let args = vec![text.clone(), sep.clone(), at.clone(), Expr::Int(which)];
                call("$part", args)
            };
            block_value(lets, Expr::Tuple((0..3).map(piece).collect()))
        }
        "strip" | "lstrip" | "rstrip" => match next() {
            None if name == "strip" => call("trim", vec![text]),
            None => call(name, vec![text]),
            Some(chars) => {
                let sides = ["lstrip", "rstrip", "strip"]
                    .iter()
                    .position(|m| *m == name)?
                    + 1;
                call("$strip", vec![text, chars, Expr::Int(sides as i64)])
            }
        },
        "replace" => {
            let (old, new) = (next()?, next()?);
            match next() {
                None => call("replace", vec![text, old, new]),
                Some(count) => call("$replace_n", vec![text, old, new, count]),
            }
        }
        "find" | "rfind" | "index" | "rindex" | "count" => {
            let modes = ["find", "rfind", "index", "rindex", "count"];
            let mode = modes.iter().position(|mode| *mode == name)? as i64;
            let sub = next()?;
            let start = next().unwrap_or(Expr::Int(0));
            let end = next().unwrap_or(Expr::Int(i64::MAX));
            call("$find_in", vec![text, sub, start, end, Expr::Int(mode)])
        }
        "startswith" | "endswith" => {
            let affix = next()?;
            let start = next().unwrap_or(Expr::Int(0));
            let range = [start, next().unwrap_or(Expr::Int(i64::MAX))];
            let affixes = match &affix {
                Expr::Text(_) => None,
                affix => tuple_items(scope, affix),
            };
            match affixes {
                Some(affixes) => return Some(any_affix(scope, &text, name, affixes, &range)),
                None => matched(text, affix, name, &range),
            }
        }
        "expandtabs" => call("expandtabs", vec![text, next().unwrap_or(Expr::Int(8))]),
        "encode" => match next() {
            Some(encoding) if !utf8(&encoding) => return Some(Err(ENCODING.into())),
            _ => call("encode", vec![text]),
        },
        _ => return None,
    }))
}

const ENCODING: &str = "type mismatch: strings are UTF-8, so encode and decode take no other encoding; write s.encode() and b.decode()";

fn utf8(encoding: &Expr) -> bool {
    matches!(encoding, Expr::Text(name) if matches!(name.to_ascii_lowercase().as_str(), "utf-8" | "utf8" | "utf_8"))
}

/// `b.decode("utf-8")` 就是 `b.decode()`。
fn decoded(scope: &dyn Scope, expr: &Expr, args: &[Expr]) -> Rewritten {
    let encoding = match args {
        [arg] => keyword_arg(arg).map_or(arg, |(_, value)| value),
        _ => return None,
    };
    let bytes = |ty: Option<Type>| ty.is_some_and(is_bytes);
    let mut bare = expr.clone();
    let here = match &mut bare {
        Expr::Method(path, _, args) => {
            args.clear();
            bytes(scope.place_type(path))
        }
        Expr::ElementMethod(path, _, field, _, args) => {
            args.clear();
            bytes(scope.element_type(path, field))
        }
        Expr::Chain(value, _, args) => {
            args.clear();
            bytes(scope.owned_type(value))
        }
        _ => false,
    };
    here.then(|| match utf8(encoding) {
        true => Ok(bare),
        false => Err(ENCODING.into()),
    })
}

/// 实参按参数名归位，没写的是 None。
pub fn bound(method: &Method, args: &[Expr]) -> Result<Vec<Option<Expr>>, String> {
    let (name, usage) = (method.name, method.usage);
    let count = || format!("argument count mismatch: {name} is called as {usage}");
    let mut slots = vec![None; method.params.len()];
    let mut named = false;
    for (i, arg) in args.iter().enumerate() {
        let (at, value) = match keyword_arg(arg) {
            None if named => {
                return Err(format!(
                    "positional argument follows keyword argument in the call to {name}; write positional arguments first"
                ))
            }
            None => (i, arg),
            Some(_) if method.keywords.is_empty() => {
                return Err(format!(
                    "{name} takes no keyword arguments; it is called as {usage}"
                ))
            }
            Some((word, value)) => {
                named = true;
                let known = method.keywords.contains(&word);
                let at = method.params.iter().position(|param| *param == word);
                match at.filter(|_| known) {
                    Some(at) => (at, value),
                    None => {
                        return Err(format!(
                            "{name} got an unexpected keyword argument {word}; it takes only {}=",
                            method.keywords.join("=, ")
                        ))
                    }
                }
            }
        };
        let slot: &mut Option<Expr> = slots.get_mut(at).ok_or_else(count)?;
        if slot.replace(value.clone()).is_some() {
            return Err(format!(
                "{name} got multiple values for argument {}",
                method.params[at]
            ));
        }
    }
    match slots.iter().take(method.required).any(Option::is_none) {
        true => Err(count()),
        false => Ok(slots),
    }
}

/// 元组的各项；不是元组时是 None。
pub fn tuple_items(scope: &dyn Scope, value: &Expr) -> Option<Vec<Expr>> {
    if let Expr::Tuple(items) = value {
        return Some(items.clone());
    }
    let Type::Record(id) = scope.owned_type(value)? else {
        return None;
    };
    let count = tuple_fields(id)?.len();
    let place = borrowed_place(scope, value)?;
    Some(
        (0..count)
            .map(|i| part(place.clone(), &i.to_string()))
            .collect(),
    )
}

/// `s.startswith(["a", "b"])`：Python 也只收元组。
fn listed_affixes(scope: &dyn Scope, name: &str, affix: &Expr) -> Option<String> {
    match scope.owned_type(affix)? {
        ty @ Type::List(_) => Some(format!(
            "type mismatch: {name} takes a string or a tuple of strings, but this value is {}; write a tuple, such as (\"a\", \"b\")",
            scope.type_name(ty)
        )),
        _ => None,
    }
}

/// `s.startswith(affix, start, end)`。
fn matched(text: Expr, affix: Expr, name: &str, range: &[Expr]) -> Expr {
    let end = name == "endswith";
    let mut args = vec![text, affix];
    if range.is_empty() {
        return call(if end { "ends_with" } else { "starts_with" }, args);
    }
    args.extend_from_slice(range);
    args.push(Expr::Bool(end));
    call("$match_in", args)
}

/// `s.startswith((a, b))`：有一个对得上就行。
fn any_affix(
    scope: &dyn Scope,
    text: &Expr,
    name: &str,
    affixes: Vec<Expr>,
    range: &[Expr],
) -> Result<Expr, String> {
    let other = affixes
        .iter()
        .filter_map(|affix| scope.owned_type(affix))
        .find(|ty| *ty != Type::Owned);
    if let Some(ty) = other {
        return Err(format!(
            "type mismatch: {name} takes a string or a tuple of strings, but this item is {}",
            scope.type_name(ty)
        ));
    }
    let mut lets = Vec::new();
    let text = reused(scope, text, &mut lets);
    let range: Vec<Expr> = range
        .iter()
        .map(|at| match at {
            Expr::Int(_) => at.clone(),
            at => Expr::Variable(keep(scope, "from", at.clone(), &mut lets)),
        })
        .collect();
    let affixes: Vec<Expr> = affixes
        .iter()
        .map(|affix| reused(scope, affix, &mut lets))
        .collect();
    let found = affixes
        .into_iter()
        .map(|affix| matched(text.clone(), affix, name, &range))
        .reduce(|all, one| binary("||", all, one))
        .unwrap_or(Expr::Bool(false));
    Ok(match lets.is_empty() {
        true => found,
        false => block_value(lets, found),
    })
}
