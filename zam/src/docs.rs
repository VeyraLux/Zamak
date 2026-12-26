//! `zam docs` 和 MCP 的 `docs` 工具：给 AI 看的手册，按需查。
//!
//! 手册是两个文件。`docs/core.md` 是一页核心，写 Zamak 之前读一遍；`docs/topics.md` 按主题分节，
//! 用到哪节取哪节。整本一次塞给助手要占五万多字节上下文，其中大部分这次用不上，所以这里按问题
//! 只给答得上的那一小段：主题名或别名给整节，函数名给签名和提到它的几条，错误码给含义和改法，
//! 几个词的问题给最像的一节。标准库的签名从源码现取，不在手册里抄第二份。

use crate::{lsp, project, python};
use std::sync::OnceLock;

/// 一页核心：语法、和 Python 不同的地方、主题目录。
pub fn core() -> &'static str {
    static TEXT: OnceLock<String> = OnceLock::new();
    TEXT.get_or_init(|| unix(include_str!("../docs/core.md")))
}

/// 错误码表，也是 Book 的附录。
pub fn diagnostics() -> &'static str {
    static TEXT: OnceLock<String> = OnceLock::new();
    TEXT.get_or_init(|| unix(include_str!("../../book/en/src/appendix-diagnostics.md")))
}

/// Windows 上检出的文件可能是 CRLF，给出去的一律是 LF。
fn unix(text: &str) -> String {
    text.replace("\r\n", "\n")
}

pub struct Topic {
    pub name: String,
    /// 这一节讲的标准库模块，回答时附上它们的签名。
    modules: Vec<String>,
    /// 能找到这一节的其他说法（Python 的名字、别的语言的叫法、中文）。
    keys: Vec<String>,
    pub body: String,
}

impl Topic {
    /// 正文第一段：一句话说明这一节讲什么。
    fn summary(&self) -> &str {
        self.body.lines().next().unwrap_or_default()
    }
}

pub fn topics() -> &'static [Topic] {
    static TOPICS: OnceLock<Vec<Topic>> = OnceLock::new();
    TOPICS.get_or_init(|| {
        let text = unix(include_str!("../docs/topics.md"));
        let sections = text.split("\n## ").skip(1);
        sections
            .map(|section| {
                let (name, rest) = section.split_once('\n').unwrap_or((section, ""));
                let (meta, body) = rest
                    .trim_start()
                    .strip_prefix("<!--")
                    .and_then(|rest| rest.split_once("-->"))
                    .unwrap_or(("", rest));
                let list = |label: &str| -> Vec<String> {
                    let part = meta
                        .split(';')
                        .find_map(|part| part.trim().strip_prefix(label));
                    let items = part.unwrap_or_default().split(',').map(str::trim);
                    items
                        .filter(|item| !item.is_empty())
                        .map(str::to_lowercase)
                        .collect()
                };
                Topic {
                    name: name.trim().to_owned(),
                    modules: list("modules:"),
                    keys: list("keys:"),
                    body: body.trim().to_owned(),
                }
            })
            .collect()
    })
}

/// 回答一个问题。查不到时是 Err，里面写着有哪些主题。
pub fn lookup(query: &str) -> Result<String, String> {
    let query = query.trim();
    if query.is_empty() {
        return Ok(core().to_owned());
    }
    // `lists, dicts`：一次问几样。
    let parts: Vec<&str> = query.split(',').map(str::trim).collect();
    if parts.len() > 1 && parts.iter().all(|part| !part.is_empty()) && !query.contains('(') {
        let answers: Vec<_> = parts.iter().take(5).map(|part| one(part)).collect();
        if answers.iter().any(Result::is_ok) {
            let texts: Vec<String> = answers
                .into_iter()
                .map(|a| a.unwrap_or_else(|e| e))
                .collect();
            return Ok(texts.join("\n"));
        }
    }
    one(query)
}

fn one(query: &str) -> Result<String, String> {
    // 照抄来的代码片段：去掉反引号、括号里的参数和开头的 import。
    let query = query.trim_matches(|c: char| "`'\"?!.:".contains(c) || c.is_whitespace());
    let query = ["import ", "use "]
        .iter()
        .find_map(|word| query.strip_prefix(word))
        .unwrap_or(query);
    let query = query.strip_prefix("std/").unwrap_or(query);
    let query = match query.find('(') {
        Some(at) if at > 0 => query[..at].trim_end(),
        _ => query,
    };
    if is_code(query) {
        return explain(query);
    }
    if !query.contains(char::is_whitespace) {
        if let Some(answer) = symbol(query) {
            return Ok(answer);
        }
    }
    phrase(query)
}

fn is_code(query: &str) -> bool {
    query.len() == 5
        && query[..2].eq_ignore_ascii_case("zm")
        && query[2..].bytes().all(|b| b.is_ascii_digit())
}

/// 错误码的含义，常见的几个附上改法。
fn explain(code: &str) -> Result<String, String> {
    let code = code.to_ascii_uppercase();
    let rows = || {
        diagnostics()
            .lines()
            .filter_map(|line| line.strip_prefix("| `")?.split_once("` |"))
    };
    let Some((_, row)) = rows().find(|(known, _)| *known == code) else {
        let known: Vec<&str> = rows().map(|(known, _)| known).collect();
        return Err(format!(
            "unknown diagnostic code {code}; known codes: {}",
            known.join(", ")
        ));
    };
    let mut cells = row.trim_end_matches('|').split('|').map(str::trim);
    let category = cells.next().unwrap_or_default();
    let meaning = cells.next().unwrap_or_default();
    let advice = match code.as_str() {
        "ZM110" => "Read the message: it names the token that's wrong. Common causes are a missing `:` at the end of an `if`, `for`, `while`, `fn`, or `match` line, uneven indentation, `else if` instead of `elif`, `&&` instead of `and`, and `=` where `==` belongs.",
        "ZM200" => "Make the value's type match the declared type. `/` always gives an f64; use `//` for integer division. Convert with `int(x)` or `float(n)`. Annotate empty lists and dicts, such as `let mut xs: [i64] = []`.",
        "ZM201" | "ZM203" => "Check the spelling. Standard modules need no import, your own modules need `use name`, and only `pub` items of another module are visible.",
        "ZM301" => "Assigning, storing, or passing a list, dict, set, or struct moves it. Write `copy(x)` where it moves to keep using it, take `&T` in a function that only reads it, or move it only after its last use. See the topic `ownership`.",
        "ZM302" | "ZM424" => "Declare the variable with `let mut` if you assign to it or pass it as `&mut`.",
        "ZM421" => "Don't add or remove elements while a `for` loop or a borrowed local reads the same list or dict. Loop over a copy, such as `for x in list(xs)`, or collect the changes and apply them after the loop.",
        "ZM422" => "Functions return owned values, not borrows. Return `copy(x)`, an index, or a new value.",
        "ZM425" => "Write `&mut value` to let the function change it. A `&T` parameter takes the value without `&`.",
        "ZM500" => "The call can fail (its type has `!E`). Add `?` to pass the error up (the function must also declare `!E`), or handle it with `catch e: fallback`. See the topic `errors`.",
        "ZM511" => "Add an arm for every variant, or end the match with `_:`; remove arms after `_`.",
        _ => "",
    };
    Ok(format!("{code} ({category}): {meaning}\n{advice}")
        .trim_end()
        .to_owned()
        + "\n")
}

/// 一个词或带点的名字。
fn symbol(query: &str) -> Option<String> {
    let mut parts = query.split('.');
    let (first, rest) = (parts.next()?, parts.collect::<Vec<_>>());
    // `json.loads`、`ui.Painter`、`datetime.Date.replace`。
    if project::std_module(first) && !rest.is_empty() {
        let name = rest.join(".");
        if let Some(signature) = member(first, &name) {
            return Some(with_mentions(&signature, first, rest[rest.len() - 1]));
        }
        // 模块里没有这个名字：Python 有而这里写法不同的给写法，再给整个模块。
        let hint = python::function(query).map(|hint| format!("; {hint}"));
        let note = format!("`{first}` has no `{name}`{}.\n\n", hint.unwrap_or_default());
        let topic = topics()
            .iter()
            .find(|t| t.modules.iter().any(|m| m == first))?;
        return Some(note + &page(topic));
    }
    let hint = python::word(query).or_else(|| python::module(query));
    // `copy` 在 Python 里是模块，在 Zamak 里是内置函数。
    let hint = hint.filter(|_| query != "copy");
    let hint = hint.map(|hint| format!("Zamak has no `{query}`: {hint}.\n\n"));
    if let Some(topic) = named(query) {
        return Some(hint.unwrap_or_default() + &page(topic));
    }
    // `str.zfill`、`xs.append`、`os.walk`：前面是类型、变量或 Python 的模块，看后面的词。
    if let Some(last) = rest.last() {
        // `os.path.join` 去掉第一截就是 Zamak 的写法。
        if rest.len() > 1 && project::std_module(rest[0]) {
            return symbol(&rest.join("."));
        }
        let found = symbol(last).or_else(|| named(first).map(page))?;
        return Some(hint.unwrap_or_default() + &found);
    }
    // 只写了函数名：哪个模块有就给哪个。
    let found: Vec<(&String, String)> = project::std_modules()
        .iter()
        .filter_map(|module| Some((module, member(module, query)?)))
        .collect();
    match found.as_slice() {
        [(module, signature)] => return Some(with_mentions(signature, module, query)),
        [] => {}
        several => {
            let signatures: String = several.iter().map(|(_, text)| text.as_str()).collect();
            return Some(signatures);
        }
    }
    let mut mentioned = String::new();
    for topic in topics() {
        let lines = mentions(topic, query);
        if !lines.is_empty() && mentioned.len() + lines.len() < 2500 {
            mentioned.push_str(&format!("From `{}`:\n\n{lines}\n", topic.name));
        }
    }
    if mentioned.is_empty() {
        let other = python::function(query)
            .or_else(|| python::type_name(query))
            .map(|hint| format!("Zamak has no `{query}`: {hint}.\n"));
        return hint.or(other);
    }
    Some(hint.unwrap_or_default() + mentioned.trim_end() + "\n")
}

/// 名字或别名正好是这个词的主题；单复数都行。
fn named(query: &str) -> Option<&'static Topic> {
    let wanted = query.to_lowercase();
    let same = |name: &str| name == wanted || stem(name) == stem(&wanted);
    let modules = |topic: &&Topic| topic.modules.contains(&wanted);
    topics()
        .iter()
        .find(|topic| same(&topic.name))
        .or_else(|| topics().iter().find(modules))
        .or_else(|| topics().iter().find(|topic| topic.keys.contains(&wanted)))
        .or_else(|| {
            topics()
                .iter()
                .find(|topic| topic.keys.iter().any(|key| same(key)))
        })
}

/// 一节的全文，加上它讲的模块的签名。
fn page(topic: &Topic) -> String {
    let mut text = format!("# {}\n\n{}\n", topic.name, topic.body);
    for module in &topic.modules {
        text.push_str(&format!("\n{}", signatures(module)));
    }
    text
}

/// 一个模块的公开函数和类型。东西太多时方法只列名字，细节再查 `模块.类型`。
fn signatures(module: &str) -> String {
    const ROOM: usize = 2600;
    let mut functions: Vec<String> = Vec::new();
    let mut names = Vec::new();
    for (name, signature) in lsp::std_functions(module) {
        if !name.starts_with('_') {
            functions.push(signature);
            names.push(name);
        }
    }
    functions.sort();
    names.sort();
    let mut types = Vec::new();
    let mut short = Vec::new();
    let mut kinds = Vec::new();
    for item in lsp::std_items(module) {
        match item.kind {
            "fn" => {
                functions.push(qualified(module, &item.name, &item.signature));
                names.push(item.name);
            }
            "const" => names.push(item.name),
            _ => {
                types.push(listing(module, &item));
                let members: Vec<&str> = visible(&item).map(|(name, _)| name).collect();
                short.push(format!("{module}.{}: {}\n", item.name, members.join(", ")));
                kinds.push(item.name.clone());
            }
        }
    }
    let functions = functions.iter().map(|line| format!("{line}\n"));
    let functions: String = functions.collect();
    let types: String = types.concat();
    if functions.len() + types.len() <= ROOM {
        return format!("Signatures of `{module}`:\n\n```text\n{functions}{types}```\n");
    }
    if functions.len() + short.concat().len() <= ROOM {
        return format!(
            "Signatures of `{module}`; for the methods, look up the type, such as `{module}.{}`:\n\n```text\n{functions}{}```\n",
            short[0].split([':', '.']).nth(1).unwrap_or_default(),
            short.concat()
        );
    }
    names.extend(kinds);
    format!(
        "`{module}` has {}. Look up a name, such as `{module}.{}`, for its signature.\n",
        names.join(", "),
        names
            .iter()
            .find(|name| name.starts_with(char::is_lowercase))
            .unwrap_or(&names[0])
    )
}

/// 类型的字段、变体和方法里给用户用的那些：不列私有字段、双下划线方法和没写 `pub` 的方法。
fn visible(item: &lsp::Declaration) -> impl Iterator<Item = (&str, &str)> {
    let members = item.members.iter();
    members
        .filter(|(name, signature)| !name.starts_with('_') && !signature.starts_with("fn "))
        .map(|(name, signature)| (name.as_str(), signature.as_str()))
}

/// `struct json.Json` 和它的成员，每行一个。
fn listing(module: &str, item: &lsp::Declaration) -> String {
    let mut text = format!("{} {module}.{}\n", item.kind, item.name);
    for (_, signature) in visible(item) {
        let signature = signature.strip_prefix("pub ").unwrap_or(signature);
        text.push_str(&format!("    {}\n", tidy(module, signature)));
    }
    text
}

/// `模块.名字` 的签名；`名字` 可以是函数、常量、类型或 `类型.方法`。
fn member(module: &str, name: &str) -> Option<String> {
    let functions = lsp::std_functions(module);
    if let Some((_, signature)) = functions.iter().find(|(known, _)| known == name) {
        return Some(format!("{signature}\n"));
    }
    let (outer, inner) = match name.split_once('.') {
        Some((outer, inner)) => (outer, Some(inner)),
        None => (name, None),
    };
    let items = lsp::std_items(module);
    if let Some(item) = items.iter().find(|item| item.name == outer) {
        return match (item.kind, inner) {
            ("fn", None) => Some(qualified(module, name, &item.signature) + "\n"),
            ("const", None) => Some(format!("{module}.{name}\n")),
            (_, None) => Some(listing(module, item)),
            (_, Some(method)) => visible(item)
                .find(|(known, _)| *known == method)
                .map(|(_, signature)| of_type(module, item, signature)),
        };
    }
    if inner.is_none() {
        let known = visible_constants(module).any(|constant| constant == name);
        if known {
            return Some(format!("{module}.{name}\n"));
        }
        // 只写了方法名：`add_days`。
        let found: String = items
            .iter()
            .flat_map(|item| visible(item).map(move |found| (item, found)))
            .filter(|(_, (known, signature))| *known == name && signature.contains('('))
            .map(|(item, (_, signature))| of_type(module, item, signature))
            .collect();
        return (!found.is_empty()).then_some(found);
    }
    None
}

fn visible_constants(module: &str) -> impl Iterator<Item = &'static str> {
    let math = crate::math::CONSTANTS.iter().map(|(name, _)| *name);
    let string = crate::strings::CONSTANTS.iter().map(|(name, _)| *name);
    let (math, string) = (
        math.filter(move |_| module == "math"),
        string.filter(move |_| module == "string"),
    );
    math.chain(string).collect::<Vec<_>>().into_iter()
}

/// `datetime.Date: fn add_days(&self, n: i64) -> datetime.Date`。
fn of_type(module: &str, item: &lsp::Declaration, signature: &str) -> String {
    let signature = signature.strip_prefix("pub ").unwrap_or(signature);
    format!("{module}.{}: {}\n", item.name, tidy(module, signature))
}

/// `pub fn loads(text: &string) -> Json!string` → `json.loads(text: &string) -> json.Json!string`。
fn qualified(module: &str, name: &str, signature: &str) -> String {
    let rest = signature.split_once(name).map_or("", |(_, rest)| rest);
    format!("{module}.{name}{}", tidy(module, rest))
}

/// 源码里的写法换成外面用时的写法：本模块的类型带上模块名。
fn tidy(module: &str, signature: &str) -> String {
    let mut text = signature
        .replace("kept fn(", "fn(")
        .replace("Option.None", "None")
        .replace("false", "False")
        .replace("true", "True");
    for item in lsp::std_items(module) {
        if item.kind != "fn" && item.kind != "const" {
            text = replace_word(&text, &item.name, &format!("{module}.{}", item.name));
        }
    }
    text
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// 整词出现的位置；前面有 `.` 的不算（已经带了模块名）。
fn words<'a>(text: &'a str, word: &'a str) -> impl Iterator<Item = usize> + 'a {
    text.match_indices(word).filter_map(move |(at, _)| {
        let before = text[..at].chars().next_back();
        let after = text[at + word.len()..].chars().next();
        let alone = !before.is_some_and(is_word) && !after.is_some_and(is_word);
        alone.then_some(at)
    })
}

fn replace_word(text: &str, word: &str, with: &str) -> String {
    let mut out = String::new();
    let mut from = 0;
    for at in words(text, word) {
        if text[..at].ends_with('.') {
            continue;
        }
        out.push_str(&text[from..at]);
        out.push_str(with);
        from = at + word.len();
    }
    out + &text[from..]
}

/// 签名后面接上手册里提到这个名字的几条，再指明整节在哪里。
fn with_mentions(signature: &str, module: &str, name: &str) -> String {
    let mut text = signature.to_owned();
    // `ui.Painter` 属于 ui，讲它的却是 canvas 那一节：先找写着全名的。
    let full = format!("{module}.{name}");
    let own = |topic: &&Topic| topic.modules.iter().any(|m| m == module) || topic.name == module;
    let topic = topics()
        .iter()
        .find(|topic| own(topic) && words(&topic.body, &full).next().is_some())
        .or_else(|| {
            let mut all = topics().iter();
            all.find(|topic| words(&topic.body, &full).next().is_some())
        })
        .or_else(|| topics().iter().find(own))
        .or_else(|| named(module));
    let Some(topic) = topic else {
        return text;
    };
    let lines = mentions(topic, name);
    if !lines.is_empty() {
        text.push_str(&format!("\n{lines}"));
    }
    text.push_str(&format!("\nThe whole topic: `{}`\n", topic.name));
    text
}

/// 一节里提到这个词的条目，例子里最多取两行。
fn mentions(topic: &Topic, word: &str) -> String {
    let mut text = String::new();
    let mut code = Vec::new();
    let mut fence: Option<&str> = None;
    for line in topic.body.lines() {
        if let Some(info) = line.strip_prefix("```") {
            fence = match fence {
                Some(_) => None,
                None => Some(info),
            };
            continue;
        }
        if words(line, word).next().is_none() {
            continue;
        }
        match fence {
            None => text.push_str(&format!("{line}\n")),
            Some(info) if info.starts_with("zamak") && code.len() < 2 => code.push(line.trim()),
            Some(_) => {}
        }
    }
    if !code.is_empty() {
        text.push_str(&format!("\n```zamak\n{}\n```\n", code.join("\n")));
    }
    text.trim_start().to_owned()
}

/// 词干：够把 files 和 file、parsing 和 parse 对上就行。
fn stem(word: &str) -> String {
    let word = word.to_lowercase();
    if !word.is_ascii() || word.len() < 4 {
        return word;
    }
    if let Some(head) = word.strip_suffix("ies") {
        return format!("{head}y");
    }
    let head = ["ing", "es", "ed", "s", "e"]
        .iter()
        .find_map(|end| word.strip_suffix(end).filter(|head| head.len() >= 3))
        .filter(|_| !word.ends_with("ss"))
        .unwrap_or(&word);
    // `running`、`mapped`：双写的末字母只留一个。
    let mut tail = head.chars().rev();
    match (tail.next(), tail.next()) {
        (Some(a), Some(b)) if a == b && head.len() < word.len() && a != 's' => {
            head[..head.len() - 1].to_owned()
        }
        _ => head.to_owned(),
    }
}

/// 几个词的问题：`read a file`、`try except`、`怎么读文件`。按命中的词打分，给最像的一节。
fn phrase(query: &str) -> Result<String, String> {
    const COMMON: &[&str] = &[
        "a", "an", "the", "to", "of", "in", "on", "is", "are", "it", "how", "do", "does", "i",
        "you", "can", "my", "with", "from", "using", "use", "into", "for", "and", "or", "not",
        "if", "as", "by", "what", "zamak", "python", "write", "make", "get",
    ];
    let all: Vec<String> = query
        .split(|c: char| !is_word(c))
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect();
    let mut tokens: Vec<&String> = all
        .iter()
        .filter(|word| !COMMON.contains(&word.as_str()))
        .collect();
    if tokens.is_empty() {
        tokens = all.iter().collect();
    }
    let whole = query.to_lowercase();
    let mut ranked: Vec<(usize, &Topic)> = topics()
        .iter()
        .map(|topic| (score(topic, &whole, &tokens), topic))
        .filter(|(score, _)| *score > 0)
        .collect();
    ranked.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
    let Some((_, best)) = ranked.first() else {
        let names: Vec<&str> = topics().iter().map(|topic| topic.name.as_str()).collect();
        return Err(format!(
            "nothing in the docs matches \"{query}\"; topics: {}",
            names.join(", ")
        ));
    };
    let mut text = page(best);
    let others: Vec<String> = ranked[1..]
        .iter()
        .take(3)
        .map(|(_, topic)| format!("- `{}`: {}", topic.name, topic.summary()))
        .collect();
    if !others.is_empty() {
        text.push_str(&format!("\nOther topics:\n\n{}\n", others.join("\n")));
    }
    Ok(text)
}

fn score(topic: &Topic, whole: &str, tokens: &[&String]) -> usize {
    let mut total = 0;
    // 整个别名出现在问题里：词越多越可信。中文别名没有空格，也走这里。
    for key in &topic.keys {
        let several = key.contains(' ') || !key.is_ascii();
        if several && words_or_cjk(whole, key) {
            total += 6 * key.split(' ').count().max(2);
        }
    }
    let summary = topic.summary().to_lowercase();
    let body = topic.body.to_lowercase();
    for token in tokens {
        let stemmed = stem(token);
        let same = |name: &str| stem(name) == stemmed;
        if same(&topic.name) || topic.modules.iter().any(|module| same(module)) {
            total += 8;
        } else if topic.keys.iter().any(|key| same(key)) {
            total += 6;
        } else if topic
            .keys
            .iter()
            .any(|key| key.split([' ', '.', '-']).any(same))
        {
            total += 3;
        }
        if summary.split(|c: char| !is_word(c)).any(same) {
            total += 2;
        }
        if words(&body, token).next().is_some() {
            total += 1;
        }
    }
    total
}

fn words_or_cjk(text: &str, key: &str) -> bool {
    match key.is_ascii() {
        true => words(text, key).next().is_some(),
        false => text.contains(key),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 答案里第一节的标题；前面可以有一句“Zamak 没有这个，该写什么”。
    fn heading(query: &str) -> String {
        let answer = lookup(query).unwrap_or_else(|error| error);
        let heading = answer.lines().find(|line| line.starts_with("# "));
        heading.unwrap_or(&answer).to_owned()
    }

    /// 助手会带着 Python 的说法来问，这些说法要直接找到对的一节。
    #[test]
    fn python_words_find_their_topic() {
        let mut wrong = Vec::new();
        for (query, topic) in [
            ("lists", "lists"),
            ("list", "lists"),
            ("array", "lists"),
            ("dict", "dicts"),
            ("hashmap", "dicts"),
            ("enumerate", "loops"),
            ("read a file", "files"),
            ("how do I read a file", "files"),
            ("write to a file", "files"),
            ("try except", "errors"),
            ("exceptions", "errors"),
            ("error handling", "errors"),
            ("f-string", "formatting"),
            ("print", "formatting"),
            ("sorted", "sorting"),
            ("sort by two keys", "sorting"),
            ("list comprehension", "comprehensions"),
            ("operator overloading", "operators"),
            ("command line arguments", "cli"),
            ("argparse", "cli"),
            ("subprocess", "process"),
            ("run a command", "process"),
            ("sqlite3", "sqlite"),
            ("parse json", "json"),
            ("web server", "http"),
            ("download a page", "http"),
            ("regular expression", "re"),
            ("asyncio", "thread"),
            ("optional", "none"),
            ("option", "none"),
            ("use after move", "ownership"),
            ("borrow", "ownership"),
            ("lifetime", "ownership"),
            ("isinstance", "builtins"),
            ("unit test", "testing"),
            ("pytest", "testing"),
            ("dataclass", "structs"),
            ("pattern matching", "enums"),
            ("protocol", "interfaces"),
            ("shuffle", "random"),
            ("copy", "ownership"),
            ("linked list", "ownership"),
            ("remove duplicates", "sets"),
            ("comments", "syntax"),
            ("convert string to int", "numbers"),
            ("std/json", "json"),
            ("import json", "json"),
            ("open", "files"),
            ("window", "ui"),
            ("animation", "canvas"),
            ("怎么读文件", "files"),
            ("字典", "dicts"),
        ] {
            let found = heading(query);
            if found != format!("# {topic}") {
                wrong.push(format!("{query}: {found}, not {topic}"));
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    /// Python 有、Zamak 没有的词：先说该写什么，再给那一节。
    #[test]
    fn missing_python_words_say_what_to_write() {
        for (query, start, topic) in [
            (
                "class",
                "Zamak has no `class`: write struct Point:",
                "structs",
            ),
            (
                "lambda",
                "Zamak has no `lambda`: write fn(x): x + 1",
                "closures",
            ),
            ("try", "Zamak has no `try`: put catch after", "errors"),
            ("os", "Zamak has no `os`: use fs for files", "files"),
            (
                "sys.argv",
                "Zamak has no `sys.argv`: use env.args()",
                "# env",
            ),
            ("os.path.join", "path.join(", "files"),
            (
                "random.choice",
                "`random` has no `choice`; write xs[",
                "random",
            ),
        ] {
            let answer = lookup(query).unwrap();
            assert!(answer.starts_with(start), "{query}: {answer}");
            assert!(answer.contains(topic), "{query}: {answer}");
        }
    }

    #[test]
    fn names_give_signatures_and_the_lines_about_them() {
        let loads = lookup("json.loads(text)").unwrap();
        assert!(
            loads.starts_with("json.loads(text: &string) -> json.Json!string\n"),
            "{loads}"
        );
        assert!(loads.contains("Unknown shape"), "{loads}");
        assert!(loads.len() < 1200, "{loads}");
        // 只写函数名、方法名，或者写成变量的方法。
        assert!(lookup("b64encode")
            .unwrap()
            .starts_with("base64.b64encode("));
        assert!(lookup("add_days")
            .unwrap()
            .starts_with("datetime.Date: fn add_days(&self, n: i64) -> datetime.Date\n"));
        assert!(lookup("s.expandtabs").unwrap().contains("expandtabs"));
        // 类型给出全部方法，方法名带上类型。
        let painter = lookup("ui.Painter").unwrap();
        assert!(painter.starts_with("struct ui.Painter\n"), "{painter}");
        assert!(painter
            .contains("    fn fill_circle(&self, cx: f64, cy: f64, r: f64, color: &ui.Color)\n"));
        assert!(!painter.contains("_context"), "{painter}");
        assert!(!lookup("datetime.DateTime")
            .unwrap()
            .contains("fn epoch_microseconds"));
        assert!(lookup("math.tau").unwrap().starts_with("math.tau\n"));
    }

    /// 标准库里每个公开的函数和类型都查得到，不会有写了却没人找得到的。
    #[test]
    fn every_library_name_can_be_looked_up() {
        for module in project::std_modules() {
            let mut names: Vec<String> = Vec::new();
            names.extend(lsp::std_functions(module).into_iter().map(|(name, _)| name));
            names.extend(lsp::std_items(module).into_iter().map(|item| item.name));
            for name in names.iter().filter(|name| !name.starts_with('_')) {
                let query = format!("{module}.{name}");
                let answer = lookup(&query).unwrap();
                assert!(answer.contains(&query), "{query}: {answer}");
            }
            assert!(lookup(module).unwrap().starts_with("# "), "{module}");
        }
    }

    /// 手册存在的理由就是小：核心页和任何一次回答都有上限。
    #[test]
    fn answers_stay_small() {
        assert!(core().len() <= 8_000, "core is {} bytes", core().len());
        for topic in topics() {
            let answer = lookup(&topic.name).unwrap();
            assert!(answer.starts_with(&format!("# {}\n", topic.name)));
            assert!(answer.len() <= 7_000, "{}: {}", topic.name, answer.len());
            assert!(!answer.contains("<!--"), "{answer}");
            assert!(topic.summary().ends_with('.'), "{}", topic.name);
            // 核心页的目录要列全，否则助手不知道有这一节。
            assert!(
                core().contains(&format!("`{}`", topic.name)),
                "{}",
                topic.name
            );
        }
    }

    #[test]
    fn codes_are_explained_and_unknown_questions_list_the_topics() {
        let moved = lookup("zm301").unwrap();
        assert!(
            moved.starts_with("ZM301 (ownership): A value used after it was moved."),
            "{moved}"
        );
        assert!(moved.contains("copy(x)"));
        assert!(lookup("ZM000").unwrap_err().contains("ZM301"));
        let unknown = lookup("zebra quux").unwrap_err();
        assert!(unknown.contains("ownership"), "{unknown}");
        // 一次问几样。
        let two = lookup("sets, tuples").unwrap();
        assert!(two.contains("# sets\n") && two.contains("# tuples\n"));
    }
}
