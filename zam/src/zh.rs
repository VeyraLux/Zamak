//! 中文报错（D8）。
//!
//! 编译器内部的报错都是英文句子（`project::Result<T> = Result<T, String>`），JSON 诊断与测试都依赖
//! 这些原文，所以不改它们，只在终端显示时翻译：按下面的句式表逐条匹配，`%` 处是名字、类型等
//! 原样保留的部分（它们本身若也是表里的句子，比如 “the end of the line”，会一并翻译）。
//! 整句对不上时按 “; ” 拆开分别翻译；仍然对不上的部分保留英文，不会丢信息。
//!
//! 语言：`ZAMAK_LANG=zh`（或 zh-CN、zh_CN）用中文，`ZAMAK_LANG=en` 用英文；不设时跟随系统语言
//! （Unix 看 LC_ALL、LC_MESSAGES、LANG，Windows 看用户界面语言）。`--json` 的输出始终是英文，
//! 给编辑器与 AI 工具一个稳定的格式。

use std::sync::OnceLock;

/// 当前是否用中文显示报错。
pub fn enabled() -> bool {
    static ZH: OnceLock<bool> = OnceLock::new();
    *ZH.get_or_init(|| match std::env::var("ZAMAK_LANG") {
        Ok(lang) if !lang.trim().is_empty() => chinese(&lang),
        _ => system_chinese(),
    })
}

fn chinese(lang: &str) -> bool {
    lang.trim().to_ascii_lowercase().starts_with("zh")
}

fn system_chinese() -> bool {
    for key in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(value) = std::env::var(key) {
            if !value.is_empty() {
                return chinese(&value);
            }
        }
    }
    windows_chinese()
}

#[cfg(windows)]
fn windows_chinese() -> bool {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetUserDefaultUILanguage() -> u16;
    }
    // 语言 ID 的低 10 位是主语言，0x04 是中文（简体与繁体都算）。
    unsafe { GetUserDefaultUILanguage() & 0x3ff == 0x04 }
}

#[cfg(not(windows))]
fn windows_chinese() -> bool {
    false
}

/// 终端上的固定用语。
pub fn word(en: &'static str) -> &'static str {
    if !enabled() {
        return en;
    }
    match en {
        "error" => "错误",
        "help" => "提示",
        _ => en,
    }
}

/// `zam: N errors`。
pub fn error_count(count: usize) -> String {
    if enabled() {
        format!("zam：共 {count} 个错误")
    } else {
        format!("zam: {count} errors")
    }
}

/// 翻译一条报错或建议；不是中文模式时原样返回。
pub fn text(en: &str) -> String {
    if !enabled() {
        return en.to_string();
    }
    translate(en)
}

/// `zam --help`：每个子命令一行说明，跟随 `ZAMAK_LANG`。末尾的换行由调用方负责。
pub fn help(version: &str) -> String {
    // （命令与参数, 英文说明, 中文说明）
    const COMMANDS: &[(&str, &str, &str)] = &[
        (
            "check [project|file]",
            "type-check without building",
            "只做类型与所有权检查，不构建",
        ),
        (
            "build [project|file] [--noconsole] [--icon F]",
            "compile into a native executable (--noconsole and --icon: Windows only)",
            "编译成原生可执行文件（--noconsole 去掉控制台窗口，--icon 设图标，仅 Windows）",
        ),
        (
            "run [project|file] [-- args...]",
            "build and run; arguments after -- go to the program",
            "构建并运行；-- 之后的参数交给程序",
        ),
        (
            "test [project|file] [filter]",
            "run the test_ functions",
            "运行所有 test_ 开头的测试函数",
        ),
        (
            "fmt [project|file]",
            "reindent the sources in place",
            "就地整理缩进",
        ),
        (
            "new <directory> [--template ai]",
            "create a project skeleton",
            "新建项目骨架",
        ),
        (
            "add <name> [version|git-url|directory] [rev]",
            "add a dependency to zam.toml",
            "给 zam.toml 添加依赖",
        ),
        ("remove <name>", "remove a dependency", "删除一个依赖"),
        (
            "update [project]",
            "re-resolve the git dependencies",
            "重新解析 git 依赖",
        ),
        (
            "search [word]",
            "search the package index",
            "在包索引里搜索",
        ),
        (
            "publish [project]",
            "publish a version to the package index",
            "把当前版本发布到包索引",
        ),
        (
            "doc [project|file] [directory]",
            "write an API page from the pub declarations",
            "从 pub 声明生成 API 页面（HTML）",
        ),
        (
            "docs [topic|name|code|words]",
            "print the language reference, or the part that answers",
            "查语言手册：主题、函数名、错误码或几个词",
        ),
        (
            "lsp",
            "run the language server on stdio",
            "在 stdio 上启动语言服务器",
        ),
        (
            "mcp",
            "run the MCP server for AI coding agents",
            "启动给 AI 编程助手用的 MCP 服务器",
        ),
        (
            "upgrade",
            "update an npm-installed zam",
            "更新用 npm 安装的 zam",
        ),
        (
            "demo",
            "write and run a small sample project",
            "生成并运行一个示例项目",
        ),
        ("--version", "print the version", "显示版本号"),
    ];
    let chinese = enabled();
    let mut out = format!("zam {version}\n");
    for (usage, en, zh) in COMMANDS {
        let line = if chinese { zh } else { en };
        out.push_str(&format!("  zam {usage:<48}{line}\n"));
    }
    if chinese {
        out.push_str(
            "\n环境变量：ZAMAK_LANG=zh|en 切换界面语言，ZAMAK_JOBS 控制并行编译数，ZAMAK_CACHE_DIR 指定缓存目录。\n",
        );
    } else {
        out.push_str(
            "\nEnvironment: ZAMAK_LANG=zh|en picks the language, ZAMAK_JOBS controls parallel compiles, ZAMAK_CACHE_DIR sets the cache directory.\n",
        );
    }
    out
}

fn translate(en: &str) -> String {
    if let Some(zh) = whole(en) {
        return zh;
    }
    if en.contains("; ") {
        // 句子里带着补充说明（“…; 改法”）：分开翻译。但 `[T; N]` 这类类型写法里的分号不是
        // 句子分隔符，照抄会让中文里冒出 `[T；N]`；写成方括号里且有 `;` 时整句不拆。
        if en.split_once('[').is_some_and(|(_, rest)| {
            rest.split_once(']')
                .is_some_and(|(inner, _)| inner.contains(';'))
        }) {
            return en.to_string();
        }
        return en.split("; ").map(translate).collect::<Vec<_>>().join("；");
    }
    // 位置或模块前缀（“src/main.zm: …”“geo: …”“total[i64, string]: …”）：保留前缀，翻译后半句。
    if let Some((head, tail)) = en.split_once(": ") {
        if is_prefix(head) {
            if let Some(zh) = whole(tail) {
                return format!("{head}：{zh}");
            }
        }
    }
    en.to_string()
}

/// 报错开头的名字前缀（文件、模块、函数、泛型副本）：里面没有空格，只有类型实参的
/// 方括号里可以有（`total[i64, string]`、`Box[Pair[i64, string]]`）。
fn is_prefix(head: &str) -> bool {
    let mut depth = 0usize;
    for ch in head.chars() {
        match ch {
            '[' => depth += 1,
            ']' => depth = depth.saturating_sub(1),
            ' ' if depth == 0 => return false,
            _ => {}
        }
    }
    true
}

/// 整句匹配句式表；有多条能匹配时取原文字面部分最长的那条（最具体）。
fn whole(en: &str) -> Option<String> {
    let mut best: Option<(usize, &str, Vec<&str>)> = None;
    for (pattern, zh) in TABLE.iter().copied().chain(crate::python::translations()) {
        if let Some(captures) = capture(pattern, en) {
            let literal = pattern.len() - captures.len();
            if best.as_ref().is_none_or(|(len, ..)| literal > *len) {
                best = Some((literal, zh, captures));
            }
        }
    }
    let (_, zh, captures) = best?;
    let mut out = zh.to_string();
    for (index, value) in captures.iter().enumerate() {
        // 占位处若本身也是表里的句子（如 “the end of the line”），一并翻译。
        let shown = translate(value);
        out = out.replace(&format!("{{{index}}}"), &shown);
    }
    Some(tidy(&out))
}

/// 占位两边为英文名字留的空格，换进来的是中文时去掉（“却是 文件结尾” → “却是文件结尾”）。
fn tidy(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let cjk =
        |c: char| ('\u{3000}'..='\u{9FFF}').contains(&c) || ('\u{FF00}'..='\u{FFEF}').contains(&c);
    chars
        .iter()
        .enumerate()
        .filter(|&(i, &c)| {
            !(c == ' ' && i > 0 && i + 1 < chars.len() && cjk(chars[i - 1]) && cjk(chars[i + 1]))
        })
        .map(|(_, &c)| c)
        .collect()
}

/// `pattern` 里的 `%` 匹配任意非空文字；字面部分按从左到右第一次出现对齐。
fn capture<'a>(pattern: &str, text: &'a str) -> Option<Vec<&'a str>> {
    let parts: Vec<&str> = pattern.split('%').collect();
    let mut rest = text.strip_prefix(parts[0])?;
    let mut captures = Vec::new();
    for (index, part) in parts.iter().enumerate().skip(1) {
        let last = index == parts.len() - 1;
        let at = if last {
            if part.is_empty() {
                rest.len()
            } else {
                rest.strip_suffix(part).map(str::len)?
            }
        } else {
            // 占位至少一个字符。
            rest.get(1..)?.find(part)? + 1
        };
        if at == 0 {
            return None;
        }
        if rest[..at].contains("; ") {
            return None;
        }
        captures.push(&rest[..at]);
        rest = &rest[at + part.len()..];
    }
    (parts.len() > 1 || rest.is_empty()).then_some(captures)
}

/// 句式表：英文原文（`%` 为原样保留的部分；原文里没有 %，花括号又常出现在报错里）→ 中文（`{0}`、`{1}`… 依次对应）。
/// 写法：主动、简短；代码、类型名与命令保留原样，中英文之间留空格。
static TABLE: &[(&str, &str)] = &[
    // ---- 词法与语法 ----
    ("unexpected character %", "无法识别的字符 {0}"),
    ("unexpected character %: comments start with #", "无法识别的字符 {0}：注释以 # 开头"),
    ("% got an unexpected keyword argument %", "{0} 没有名为 {1} 的参数"),
    ("% needs % to satisfy the bound: % does not satisfy %: it has no method %", "{0} 要求 {1} 满足约束：{2} 不满足 {3}，它没有方法 {4}"),
    ("% needs % to satisfy the bound: % has a different signature from %", "{0} 要求 {1} 满足约束：{2} 的签名与 {3} 不同"),
    ("% needs % to satisfy the bound: % has no methods, so it does not satisfy %", "{0} 要求 {1} 满足约束：{2} 没有方法，所以不满足 {3}"),
    ("% does not satisfy %: it has no method %", "{0} 不满足 {1}，它没有方法 {2}"),
    ("an interface value cannot be copied: the value inside may not be copyable", "接口值不能复制：里面的值不一定能复制"),
    ("% needs % to satisfy the bound", "{0} 要求 {1} 满足约束"),
    ("% does not satisfy %", "{0} 不满足 {1}"),
    ("it has no method %", "它没有方法 {0}"),
    ("% has no methods, so it does not satisfy %", "{0} 没有方法，所以不满足 {1}"),
    ("% has a different signature from %", "{0} 的签名与 {1} 不同"),
    ("% is an interface", "{0} 是接口"),
    ("build a value of a type that has its methods", "要构造的是具备这些方法的某个类型的值"),
    ("an interface value cannot be copied", "接口值不能复制"),
    ("the value inside may not be copyable", "里面的值不一定能复制"),
    ("pass it as &value to share it", "要共用就传 &value"),
    ("interface method % takes &self or &mut self first", "接口方法 {0} 的第一个参数要是 &self 或 &mut self"),
    ("interface method % has no body", "接口方法 {0} 没有函数体"),
    ("the types that have this method provide it", "由具备这个方法的类型提供"),
    ("interface names must start with an uppercase letter, such as Shape", "接口名以大写字母开头，例如 Shape"),
    ("interface % lists its methods on indented lines, such as fn area(&self) -> f64", "接口 {0} 的方法要写在缩进的行里，例如 fn area(&self) -> f64"),
    ("interface % contains only method signatures, such as fn area(&self) -> f64", "接口 {0} 里只能写方法签名，例如 fn area(&self) -> f64"),
    ("interface % needs at least one method", "接口 {0} 至少要有一个方法"),
    ("interface % cannot have type parameters yet", "接口 {0} 暂时不能带类型参数"),
    ("a bound names an interface, such as %: Shape", "约束要写接口名，例如 {0}: Shape"),
    ("a set has no index", "集合没有下标"),
    ("test membership with x in s, and add values with s.add(x)", "用 x in s 判断是否包含，用 s.add(x) 加入"),
    ("a set has no values", "集合只有元素，没有值"),
    ("a string cannot be changed in place", "字符串不能就地修改"),
    ("build a new one, such as %", "拼一个新的，例如 {0}"),
    ("cannot assign to a slice", "不能给切片赋值"),
    (
        "assign the items one by one, such as xs[i] = v, or build a new list, such as xs = xs[:1] + ys + xs[3:]",
        "逐项赋值，例如 xs[i] = v，或者拼一个新列表，例如 xs = xs[:1] + ys + xs[3:]",
    ),
    (
        "a dict gives its keys, one at a time, so it cannot fill two loop variables",
        "直接遍历字典每次只得到一个键，填不满两个循环变量",
    ),
    ("for the values too, write for k, v in d.items()", "也要值，就写 for k, v in d.items()"),
    ("write for x in s", "写 for x in s"),
    ("unsupported set literal", "不支持的集合字面量"),
    ("a set holds numbers, booleans, strings, and tuples of them, such as (x, y)", "集合里能放数字、布尔值、字符串，以及它们组成的元组，例如 (x, y)"),
    ("type mismatch: unexpected set literal", "类型不匹配：这里不该是集合字面量"),
    ("sets support len, add, remove, discard, pop, update, contains, clear, copy, union, intersection, difference, symmetric_difference, issubset, issuperset, isdisjoint and sorted", "集合支持 len、add、remove、discard、pop、update、contains、clear、copy、union、intersection、difference、symmetric_difference、issubset、issuperset、isdisjoint、sorted"),
    ("borrow escape: get gives the value inside the dict, and it stays there", "借用逃逸：get 给出的是字典里的那个值，它还留在字典里"),
    ("write copy(d.get(...)) to take a copy", "要自己的一份，就写 copy(d.get(...))"),
    ("borrow escape: get gives the value inside the dict, so % needs its own copy", "借用逃逸：get 给出的是字典里的那个值，所以 {0} 要有自己的一份"),
    ("write let % = copy(d.get(...))", "写成 let {0} = copy(d.get(...))"),
    ("borrow escape: this value stays inside the dict that get or setdefault reads", "借用逃逸：这个值还留在 get 或 setdefault 读的字典里"),
    ("store the outer part first, such as let inner = d.get(k, {}), then use inner, or write copy(...) to take a copy", "先把外层存下来，例如 let inner = d.get(k, {})，再用 inner；或者写 copy(...) 要自己的一份"),
    ("type mismatch: get does not store its default, so .% on it would be lost when the key is missing", "类型不匹配：get 不会把默认值存进字典，键不在的时候，在它上面调用 .{0} 的结果就丢了"),
    ("use d.setdefault(k, []).%(...), which stores it first", "改用 d.setdefault(k, []).{0}(...)，它会先存进去"),
    ("type mismatch: get does not store its default, so assigning to an item of it would be lost when the key is missing", "类型不匹配：get 不会把默认值存进字典，键不在的时候，给它的一项赋值就丢了"),
    ("use d.setdefault(k, {})[j] = v, which stores it first", "改用 d.setdefault(k, {})[j] = v，它会先存进去"),
    ("argument count mismatch: pop on a dict needs a key, such as d.pop(k) or d.pop(k, default)", "参数个数不对：字典的 pop 要写键，例如 d.pop(k) 或 d.pop(k, 默认值)"),
    ("popitem() takes the last pair", "popitem() 取走最后一对"),
    ("borrow escape: setdefault gives the % inside the dict", "借用逃逸：setdefault 给出的是字典里的那个 {0}"),
    ("call a method on it, such as d.setdefault(k, []).append(x), or write d.setdefault(k, []) on its own line and then use d[k]", "直接在它上面调用方法，例如 d.setdefault(k, []).append(x)；或者让 d.setdefault(k, []) 单独占一行，再用 d[k]"),
    ("argument count mismatch: setdefault takes a key and the value to store when the key is missing, such as d.setdefault(k, 0)", "参数个数不对：setdefault 要写键和键不在时存进去的值，例如 d.setdefault(k, 0)"),
    ("type mismatch: update changes the dict or set and gives nothing back", "类型不匹配：update 直接改这个字典或集合，没有返回值"),
    ("call it on its own line, or write a | b to get a new one", "让它单独占一行；要一个新的，就写 a | b"),
    ("type mismatch: get(k) without a default would have to copy the % out of the dict", "类型不匹配：get(k) 不写默认值时，得把字典里的 {0} 复制一份出来"),
    ("give a default, such as d.get(k, []), or check if k in d: and then use d[k]", "写上默认值，例如 d.get(k, [])；或者先判断 if k in d:，再用 d[k]"),
    ("type mismatch: | merges two dicts of the same type, but they are % and %", "类型不匹配：| 合并两个类型相同的字典，这里却是 {0} 和 {1}"),
    ("type mismatch: % needs a set on both sides, but they are % and %", "类型不匹配：{0} 两边都要是集合，这里却是 {1} 和 {2}"),
    ("make a set first, such as set(xs)", "先变成集合，例如 set(xs)"),
    ("type mismatch: % does not work on dicts, but the two sides are % and %", "类型不匹配：{0} 不能用在字典上，这里两边是 {1} 和 {2}"),
    ("use a | b to merge two dicts, or compare the keys, such as d.keys() - e.keys()", "合并两个字典用 a | b；要比较键，写 d.keys() - e.keys()"),
    ("type mismatch: del removes an item of a list or a key of a dict, and this is a set", "类型不匹配：del 删除列表的一项或字典的一个键，这里却是集合"),
    ("write s.remove(x)", "写 s.remove(x)"),
    ("type mismatch: del removes an item of a list or a key of a dict, but this value is %", "类型不匹配：del 删除列表的一项或字典的一个键，这个值却是 {0}"),
    ("type mismatch: update takes a dict", "类型不匹配：update 要的是字典"),
    ("write d.update({\"name\": value}), or d[\"name\"] = value", "写 d.update({\"name\": value})，或者 d[\"name\"] = value"),
    ("type mismatch: update takes a set, a list or a string, but this value is %", "类型不匹配：集合的 update 要集合、列表或字符串，这个值却是 {0}"),
    ("type mismatch: update takes a dict or a list of pairs, but this value is %", "类型不匹配：字典的 update 要字典或一列键值对，这个值却是 {0}"),
    ("cannot delete a slice with a step", "不能删除带步长的切片"),
    ("keep the items you want instead, such as xs = [x for i, x in enumerate(xs) if i % 2 == 1]", "改成留下想要的，例如 xs = [x for i, x in enumerate(xs) if i {0} 2 == 1]"),
    ("del removes an item, such as del d[k] or del xs[i]", "del 用来删除一项，例如 del d[k] 或 del xs[i]"),
    ("% is released at the end of its block, so leave this line out", "{0} 到代码块末尾会自动释放，这一行可以去掉"),
    ("del removes an item, such as del d[k], del xs[i] or del xs[1:3]", "del 用来删除一项，例如 del d[k]、del xs[i]、del xs[1:3]"),
    ("dict.fromkeys would put the same value under every key, and in Python changing one would change them all", "dict.fromkeys 会让每个键共用同一个值，在 Python 里改一个就全变了"),
    ("build each one, such as %", "给每个键各建一个，例如 {0}"),
    ("dict.fromkeys(keys) gives every key the value None, and None has no type here", "dict.fromkeys(keys) 让每个键的值都是 None，在这里看不出 None 是什么类型"),
    ("give a value, such as dict.fromkeys(keys, 0), or write list(dict.fromkeys(xs)) to drop duplicates", "写上值，例如 dict.fromkeys(keys, 0)；只想去重，就写 list(dict.fromkeys(xs))"),
    ("its parameters are %", "它的参数是 {0}"),
    ("% got multiple values for argument %", "{0} 的参数 {1} 传了不止一次"),
    ("positional argument follows keyword argument in the call to %", "调用 {0} 时位置实参写在了关键字实参后面"),
    ("write positional arguments first", "先写位置实参"),
    ("missing argument % in the call to %", "调用 {1} 时缺少参数 {0}"),
    ("keyword argument %=... only goes in a call to a function or method declared with fn", "关键字实参 {0}=... 只能用在调用 fn 声明的函数或方法时"),
    ("% takes positional arguments only", "{0} 只接受位置实参"),
    ("keyword arguments work with functions declared with fn", "关键字实参只能用于 fn 声明的函数"),
    ("parameter % needs a default value because an earlier parameter has one", "参数 {0} 前面的参数有默认值，所以它也要有默认值"),
    ("field % needs a default value because an earlier field has one", "字段 {0} 前面的字段有默认值，所以它也要有默认值"),
    ("a default value is a constant, such as 5, \"text\", [], (0, 0), Color.Red or None", "默认值只能是常量，例如 5、\"text\"、[]、(0, 0)、Color.Red 或 None"),
    ("type mismatch: the default value of % is not %", "类型不匹配：{0} 的默认值不是 {1}"),
    ("pass positional arguments first, then name=value for the parameters you want to set", "先写位置实参，再用 名字=值 指定想设置的参数"),
    ("\\x takes two hex digits, such as \\x0a or \\xff", "\\x 后面要跟两位十六进制数字，例如 \\x0a 或 \\xff"),
    ("bytes literals hold ASCII characters only; write other bytes as \\xNN, or use \"...\".encode() for UTF-8 text", "bytes 字面量里只能写 ASCII 字符；其他字节写成 \\xNN，UTF-8 文本用 \"...\".encode()"),
    ("for x in &mut over bytes is not supported; assign b[i] = v in a for i in range(len(b)) loop", "bytes 不支持 for x in &mut；在 for i in range(len(b)) 循环里写 b[i] = v"),
    ("type mismatch: b\"...\" is bytes, but % is expected", "类型不匹配：b\"...\" 是 bytes，这里需要 {0}"),
    ("type mismatch: % is %, but string is expected", "类型不匹配：{0} 是 {1}，这里需要 string"),
    ("bytes support len, push, pop, insert, remove, swap, reverse, clear, extend, append, copy, sort, sorted, contains, index, index_of, count, slice, sum, min, max, decode and hex", "bytes 支持 len、push、pop、insert、remove、swap、reverse、clear、extend、append、copy、sort、sorted、contains、index、index_of、count、slice、sum、min、max、decode、hex"),
    ("digit separators must occur between digits", "数字分隔符只能写在两个数字之间"),
    ("integer separators must occur between digits", "整数分隔符只能写在两个数字之间"),
    ("expected digits in the f64 exponent, such as 1e9 or 2.5e-3", "f64 的指数部分缺少数字，例如 1e9 或 2.5e-3"),
    ("invalid base-% integer literal %", "{1} 不是合法的 {0} 进制整数"),
    ("i64 literal overflow", "整数字面量超出 i64 的范围"),
    ("f64 literal is out of range", "f64 字面量超出范围"),
    ("this string has no closing quote on its line", "这个字符串在这一行里没有结束引号"),
    ("add the quote, or use three quotes for text on several lines", "补上引号；要写多行文字就用三个引号"),
    ("unterminated triple-quoted string literal", "三引号字符串没有结束引号"),
    ("this string has no f prefix, so {%} is plain text", "这个字符串前面没有 f，所以 {{0}} 只是普通文字"),
    ("write f\"...\" to insert the value, or r\"...\" to keep the braces", "要插入值就写 f\"...\"，要保留花括号就写 r\"...\""),
    ("this f\"...\" string has a { that is never closed", "这个 f\"...\" 字符串里有一个 { 没有配对的 }"),
    ("write {{ for a literal brace, or drop the f prefix if nothing is inserted", "要输出花括号本身就写 {{；不需要插值就去掉前面的 f"),
    ("this f\"...\" string has a } without a {", "这个 f\"...\" 字符串里有一个 } 没有配对的 {"),
    ("write }} for a literal brace", "要输出花括号本身就写 }}"),
    ("an f\"...\" string has an empty {}", "f\"...\" 字符串里有空的 {}"),
    ("put the value inside the braces, as in f\"{x}\", or write {{}} for literal braces", "把值写在花括号里，例如 f\"{x}\"；要输出花括号本身就写 {{}}"),
    ("octal escapes such as \\012 aren't supported", "不支持 \\012 这样的八进制转义"),
    ("write the character in hex, such as \\x0a", "请用十六进制写这个字符，例如 \\x0a"),
    ("unknown escape \\% in a string", "字符串里有不认识的转义 \\{0}"),
    ("write \\\\ for a backslash, or put r before the quote to keep every backslash, as in r\"\\%\"", "要输出反斜杠就写 \\\\，或者在引号前加 r 让反斜杠都原样保留，例如 r\"\\{0}\""),
    ("match patterns are literals such as 1, -2, \"text\", True or ord(\"a\"), without interpolation", "match 的模式只能是字面量，例如 1、-2、\"text\"、True 或 ord(\"a\")，不能插值"),
    ("put f right before the opening quote", "在开头的引号前面加上 f"),
    ("byte_len returns i64", "byte_len 返回 i64"),
    ("char_len returns i64", "char_len 返回 i64"),
    ("equal returns bool", "equal 返回 bool"),
    ("array index out of bounds", "数组下标越界"),
    ("unsupported interpolation {%}: expected one expression", "不支持的插值 {{0}}：花括号里只能有一个表达式"),
    ("in interpolation {%}: %", "插值 {{0}} 中：{1}"),
    ("cannot interpolate this value", "这个值不能插进字符串"),
    ("'%' was never closed", "'{0}' 没有闭合"),
    ("indentation contains a tab", "缩进里有制表符"),
    ("run `zam fmt` to replace tabs with spaces", "运行 `zam fmt` 把制表符换成空格"),
    ("unindent does not match any outer indentation level", "取消缩进后的位置与外层任何一级缩进都对不上"),
    ("unexpected indent", "多余的缩进"),
    ("indent only the lines inside a block that ends with ':'", "只有以 ':' 结尾的那一行下面的代码块才缩进"),
    ("top-level declarations start at the beginning of the line", "顶层声明从行首开始写"),
    ("expected an indented block after the % line", "{0} 这一行后面需要一个缩进的代码块"),
    ("expected ':' at the end of the % line, found %", "{0} 这一行末尾应该是 ':'，却是 {1}"),
    ("expected ':' at the end of the % line", "{0} 这一行末尾应该是 ':'"),
    ("blocks are indented, not wrapped in braces", "代码块靠缩进表示，不用大括号"),
    ("expected ':' after the match pattern", "match 的模式后面应该是 ':'"),
    ("arms are written Circle(r): value, not =>", "分支写成 Circle(r): 值，不用 =>"),
    ("expected ':' and an expression after the parameters of fn(...)", "fn(...) 的参数后面应该是 ':' 和一个表达式"),
    ("expected `..` in for range: for name in start..end, or iterate a list with for x in items", "for 的区间缺少 `..`：写成 for name in start..end，或用 for x in items 遍历列表"),
    ("expected `==` to compare in the % condition", "{0} 的条件里比较要用 `==`"),
    ("a single `=` assigns a value", "单个 `=` 是赋值"),
    ("expected `elif` instead of `else if`", "应该写 `elif`，不是 `else if`"),
    ("expected `else` in a if c else b, found %", "a if c else b 里缺少 `else`，却是 {0}"),
    ("expected `in` after the for loop variable", "for 的循环变量后面应该是 `in`"),
    ("expected `not` instead of `!`", "应该写 `not`，不是 `!`"),
    ("`!` only marks error types such as i64!string", "`!` 只用来标记错误类型，例如 i64!string"),
    ("expected `%` instead of `%`", "应该写 `{0}`，不是 `{1}`"),
    ("expected ( after .%", ".{0} 后面应该是 ("),
    (r#"a string has methods such as "a,b".split(",")"#, r#"字符串有这样的方法："a,b".split(",")"#),
    ("expected a field after &xs[..]", "&xs[..] 后面应该跟一个字段"),
    ("references cannot point at call results", "借用不能指向函数调用的结果"),
    ("expected a single value: a match expression arm holds a single value", "这里只能是一个值：match 表达式的每个分支只能是一个值"),
    ("compute it with let before the match, or write the match as a statement", "先在 match 前用 let 算好，或把 match 写成语句"),
    ("expected a single value: an if expression branch holds a single value", "这里只能是一个值：if 表达式的每个分支只能是一个值"),
    ("compute it with let before the if", "先在 if 前用 let 算好"),
    ("expected a variable, field or index before %=", "{0}= 前面应该是变量、字段或下标"),
    ("expected an enum variant such as Circle(r), or _, in a match arm", "match 的分支应该是枚举变体（例如 Circle(r)）或 _"),
    ("found %", "却是 {0}"),
    ("expected an operand: `not` cannot follow a comparison or arithmetic operator", "缺少操作数：`not` 不能直接跟在比较或算术运算符后面"),
    ("wrap it in parentheses, such as a == (not b)", "加上括号，例如 a == (not b)"),
    ("expected at least one variant in enum %", "枚举 {0} 至少要有一个变体"),
    ("expected else: an if expression needs an else branch", "缺少 else：if 表达式必须有 else 分支"),
    ("expected field names in the struct literal, such as %(x: 1, y: 2)", "结构体字面量要写字段名，例如 {0}(x: 1, y: 2)"),
    ("expected fn after extern, such as extern fn sqrt(x: f64) -> f64", "extern 后面应该是 fn，例如 extern fn sqrt(x: f64) -> f64"),
    ("expected function call", "这里应该是一个函数调用"),
    ("expected function call: this line is only a value, so it does nothing", "这里应该是一个函数调用：这一行只有一个值，什么也不做"),
    ("a catch block gives a fallback value only when the value is the whole block, such as f() catch e: 0", "只有当 catch 块里只有这个值时，它才是回退值，例如 f() catch e: 0"),
    ("use the value in a let or a call, or make the value the only line of the catch block", "把这个值用在 let 或函数调用里，或者让它成为 catch 块里唯一的一行"),
    ("walk the indexes instead: for i in range(len(xs)):", "改成走下标：for i in range(len(xs)):"),
    ("assign only to the loop's own key, or walk a copy of the keys: for k in list(d):", "只给循环自己的键赋值，或者走键的一份副本：for k in list(d):"),
    ("finish the loop or the borrow first: collect the changes in another list, then apply them after the loop", "先结束循环或借用：把要做的修改记在另一个列表里，循环结束后再改"),
    ("expected identifier, found the reserved word %", "这里应该是名字，却是保留字 {0}"),
    ("expected identifier, found %", "这里应该是名字，却是 {0}"),
    ("expected newline between statements, found %", "两条语句之间应该换行，却是 {0}"),
    ("expected the match arms on the following lines, indented", "match 的分支应该写在下面几行，并且缩进"),
    ("expected the variants of enum % on the following lines, indented", "枚举 {0} 的变体应该写在下面几行，并且缩进"),
    ("expected use, const, struct, enum, fn or extern fn declaration", "顶层只能写 use、const、struct、enum、fn 或 extern fn 声明"),
    ("expected %, found %", "这里应该是 {0}，却是 {1}"),
    ("unexpected elif: it must follow an if block at the same indentation", "多余的 elif：它必须紧跟在同一缩进的 if 代码块后面"),
    ("unexpected else: it must follow an if, for or while block at the same indentation", "多余的 else：它必须紧跟在同一缩进的 if、for 或 while 代码块后面"),
    ("the end of the block", "代码块结尾"),
    ("the end of the file", "文件结尾"),
    ("the end of the line", "行尾"),
    ("an indented line", "一行缩进的代码"),
    ("the number %", "数字 {0}"),
    (r#"the string "%""#, r#"字符串 "{0}""#),
    ("Symbol('%')", "符号 '{0}'"),
    ("Name(\"%\")", "名字 {0}"),
    ("an anonymous fn holds one expression on the same line", "匿名函数只能在同一行写一个表达式"),
    ("declare a named fn for longer code", "代码较长时请声明一个具名函数"),
    ("unknown decorator @%", "未知的装饰器 @{0}"),
    ("the only decorator is @wrapping", "目前只有 @wrapping 这一个装饰器"),
    ("only literal patterns can be combined with |", "只有字面量模式能用 | 合并"),
    ("write one arm per variant", "每个变体写一个分支"),
    ("this match mixes enum variants and literal patterns", "这个 match 把枚举变体和字面量模式混在一起了"),
    ("a match needs at least one arm", "match 至少要有一个分支"),
    ("a literal arm lists at least one value", "字面量分支至少要列出一个值"),
    ("a match expression needs a _ arm for the values no pattern lists", "match 表达式要有一个 _ 分支，处理其他分支没有列出的值"),

    // ---- 名字与声明 ----
    ("Zamak has no %", "Zamak 没有 {0}"),
    ("a string on a line of its own does nothing here", "单独一行的字符串在这里什么也不做"),
    ("write a comment with # instead", "注释用 # 写"),
    ("nothing would call it, so give it an ordinary name and call it yourself", "没有东西会调用它，所以换个普通的名字，再自己调用"),
    ("to change the items, put them in a let mut variable first and loop over &mut xs", "要改里面的项，先把它们存进 let mut 变量，再遍历 &mut xs"),
    ("write a dot, such as math.sqrt(x)", "用点，例如 math.sqrt(x)"),
    ("write != to compare two values", "比较两个值写 !="),
    ("call it without the !", "调用时去掉 !"),
    ("declare a variable with let % = ...", "声明变量写 let {0} = ..."),
    ("a short function is written fn(x): x + 1, with its parameters in parentheses and a colon", "简短的函数写成 fn(x): x + 1，参数放在括号里，后面是冒号"),
    ("leave out case and write only the value, such as 1: or _:", "去掉 case，只写值，例如 1: 或 _:"),
    ("write &mut self in the parameters, so the method can change it", "参数写成 &mut self，方法才能改它"),
    ("to change the items, write for % in &mut %:", "要改里面的项，写 for {0} in &mut {1}:"),
    ("it is a shared borrow, so declare the parameter as %: &mut % and pass &mut", "它是只读借来的，要改就把参数写成 {0}: &mut {1}，调用时传 &mut"),
    ("the variants of % are %", "{0} 的变体有 {1}"),
    ("the fields of % are %", "{0} 的字段有 {1}"),
    ("% has no fields", "{0} 没有字段"),
    ("% is an enum, so read its values with match", "{0} 是枚举，里面的值用 match 取"),
    ("the last item of this tuple is t[%]", "这个元组的最后一项是 t[{0}]"),
    ("+ adds two numbers or joins two strings", "+ 是两个数相加，或者两个字符串拼接"),
    ("write f\"{n}{s}\" to join a number and a string", "数字和字符串拼接写 f\"{n}{s}\""),
    ("json.dumps takes a Json value", "json.dumps 要的是 Json 值"),
    ("write json.encode(x)? for a list, dict or struct", "列表、字典、结构体写 json.encode(x)?"),
    ("Zamak writes it as %", "Zamak 写成 {0}"),
    ("unknown type %", "不认识的类型 {0}"),
    ("the types are i64, f64, bool, string, bytes, lists such as [i64], dicts such as {string: i64}, and your own structs and enums", "类型有 i64、f64、bool、string、bytes、[i64] 这样的列表、{string: i64} 这样的字典，还有自己声明的结构体和枚举"),
    ("a library function keeps the name of its module, such as %", "标准库的函数要带模块名，例如 {0}"),
    ("write datetime.%(...)", "写 datetime.{0}(...)"),
    ("write let % = ...", "写 let {0} = ..."),
    ("write x += 1 on its own line", "单独一行写 x += 1"),
    ("write x -= 1 on its own line", "单独一行写 x -= 1"),
    ("write == or != to compare two values", "比较两个值写 == 或 !="),
    ("a + in front of a value does nothing", "值前面的 + 没有作用"),
    ("leave it out", "去掉它"),
    ("two strings stand side by side", "两个字符串挨在一起"),
    ("put + between them to join them, or a comma to keep them apart", "要拼起来就在中间写 +，要分开就写逗号"),
    ("put each statement on its own line", "每条语句单独写一行"),
    ("write a if test else b to choose a value", "二选一写成 a if 条件 else b"),
    ("zam runs fn main() on its own, so delete this line", "zam 会自己运行 fn main()，删掉这一行"),
    ("write const % = ... for a constant, or let % = ... inside fn main():", "常量写 const {0} = ...，变量在 fn main(): 里写 let {1} = ..."),
    ("put statements inside a function, such as fn main():", "语句要放在函数里，例如 fn main():"),
    ("parameter % needs a type, such as %: i64", "参数 {0} 要写类型，例如 {1}: i64"),
    ("a function takes a fixed number of parameters", "函数的参数个数是固定的"),
    ("take a dict instead of **, such as options: &{string: string}", "不写 **，收一个字典，例如 options: &{string: string}"),
    ("take a list instead of *, such as values: &[i64]", "不写 *，收一个列表，例如 values: &[i64]"),
    ("an error type goes after ->", "错误类型写在 -> 后面"),
    ("write -> !string", "写 -> !string"),
    ("leave out !% and write %", "去掉 !{0}，写 {1}"),
    ("write %={%}", "写 {0}={{1}}"),
    ("a struct has no base class", "结构体没有父类"),
    ("write struct %: with one field per line, such as x: i64", "写 struct {0}:，每行一个字段，例如 x: i64"),
    ("a variant has no number of its own", "枚举的变体没有编号"),
    ("write % alone, and give each variant a value with match", "只写 {0}，要给每个变体一个值就用 match"),
    ("% has no field %", "{0} 没有字段 {1}"),
    ("write the key in brackets, such as %", "键写在方括号里，例如 {0}"),
    ("only structs have fields", "只有结构体有字段"),
    ("a method reads its fields through self, so write self.%", "方法里的字段要写 self.{0}"),
    ("a new variable starts with let, such as let % = ..., or let mut % = ... if its value changes later", "新变量用 let 开头，例如 let {0} = ...，之后还要改就写 let mut {1} = ..."),
    ("% needs numbers, but the left side is a string", "{0} 两边要是数字，而左边是字符串"),
    ("to put values into a string, write f\"%: %\"", "要把值放进字符串，写 f\"{0}: {1}\""),
    ("to index a list inside a list, write grid[row][column]", "取列表里的列表，写 grid[行][列]"),
    ("None does not fit %", "{0} 不能是 None"),
    ("declare the type as % | None to allow it", "要允许 None，类型写成 {0} | None"),
    ("cannot infer the type of None", "看不出 None 代表什么类型"),
    ("write the type it stands for, such as let x: i64 | None = None", "写出类型，例如 let x: i64 | None = None"),
    ("unsupported format type 'c'", "不支持的格式类型 'c'"),
    ("unsupported format %", "不支持的格式 {0}"),
    ("only an f64 takes decimals in a format, such as {x:.2f}", "只有 f64 能在格式里写小数位数，例如 {x:.2f}"),
    ("write {chr(n)} for a character", "要字符就写 {chr(n)}"),
    ("for a width in a variable, write {str(x).rjust(%)} or {str(x).ljust(%)}", "宽度是变量时写 {str(x).rjust({0})} 或 {str(x).ljust({1})}"),
    ("cut a string with a slice, such as {s[:%]}", "截断字符串用切片，例如 {s[:{0}]}"),
    ("a type parameter is declared after the function name, such as fn first[%](xs: &[%]) -> %:", "类型参数写在函数名后面，例如 fn first[{0}](xs: &[{1}]) -> {2}:"),
    ("to use a value again, write copy(x) where it was moved, or take it as a borrow, such as fn show(xs: &[i64])", "之后还要用这个值，就在移走的地方写 copy(x)，或者让参数借用它，例如 fn show(xs: &[i64])"),
    ("unknown variable %", "未知的变量 {0}"),
    ("unknown function %", "未知的函数 {0}"),
    ("owned field moves are not supported; borrow the field, or copy it with copy(&x.field)", "不能把字段整个移走；借用这个字段，或者用 copy(&x.field) 复制"),
    ("expected an index or a slice inside [ ]", "[ ] 里要写下标或切片"),
    ("thread.spawn takes the name of a function, then its arguments, such as thread.spawn(work, 1)", "thread.spawn 先写函数名，再写它的参数，例如 thread.spawn(work, 1)"),
    ("thread.spawn needs a function that isn't generic; % has type parameters", "thread.spawn 需要不是泛型的函数；{0} 有类型参数"),
    ("% borrows its parameter %; a thread function takes its arguments by value, because the new thread can outlive the values of the thread that starts it", "{0} 借用了参数 {1}；线程函数的参数要按值传，因为新线程可能比启动它的线程里的值活得更久"),
    ("% fails with a struct or enum; a thread function fails with a string, such as -> i64!string", "{0} 的错误是结构体或枚举；线程函数的错误要是字符串，例如 -> i64!string"),
    ("argument count mismatch: % is called as %", "参数个数不对：{0} 的写法是 {1}"),
    ("% takes no keyword arguments", "{0} 不收 名字=值 这样的参数"),
    ("it is called as %", "写法是 {0}"),
    ("type mismatch: % takes a string or a tuple of strings, but this item is %", "类型不匹配：{0} 要一个字符串，或者由字符串组成的元组，可这一项是 {1}"),
    ("type mismatch: % takes a string or a tuple of strings, but this value is %", "类型不匹配：{0} 要一个字符串，或者由字符串组成的元组，可这个值是 {1}"),
    ("write a tuple, such as (\"a\", \"b\")", "写成元组，例如 (\"a\", \"b\")"),
    ("type mismatch: strings are UTF-8, so encode and decode take no other encoding", "类型不匹配：字符串都是 UTF-8，所以 encode 和 decode 不收别的编码"),
    ("write s.encode() and b.decode()", "写成 s.encode() 和 b.decode()"),
    ("argument count mismatch: % takes % arguments", "参数个数不对：{0} 接受 {1} 个参数"),
    ("unknown function %: %", "未知的函数 {0}：{1}"),
    ("unknown struct %", "未知的结构体 {0}"),
    ("unknown struct", "未知的结构体"),
    ("unknown field %", "未知的字段 {0}"),
    ("unknown variant % of %", "{1} 没有变体 {0}"),
    ("unknown method %", "未知的方法 {0}"),
    ("declare it inside % as fn %(&self)", "在 {0} 里声明它：fn {1}(&self)"),
    ("unknown method .% for a string", "字符串没有方法 .{0}"),
    ("string methods are the std/string functions, such as s.len(), s.upper(), s.split(\",\") or s.contains(\"x\")", "字符串的方法就是 std/string 里的函数，例如 s.len()、s.upper()、s.split(\",\")、s.contains(\"x\")"),
    ("unknown constant %", "未知的常量 {0}"),
    ("unknown type name", "未知的类型名"),
    ("unknown tuple type", "未知的元组类型"),
    ("reserved type name %", "{0} 是保留的类型名"),
    ("unknown variable math.%", "未知的变量 math.{0}"),
    ("unknown variable string.%", "未知的变量 string.{0}"),
    ("std/string has the constants %", "std/string 有这几个常量：{0}"),
    ("std/math has the constants pi, e, tau, inf and nan", "std/math 只有 pi、e、tau、inf、nan 这几个常量"),
    ("ambiguous import for %", "{0} 的导入有歧义"),
    ("the functions of % are %", "{0} 的函数有 {1}"),
    ("the closest names are %", "相近的名字有 {0}"),
    ("no variable or module is named %", "没有叫 {0} 的变量或模块"),
    ("missing or ambiguous struct import", "结构体的导入缺失或有歧义"),
    ("ambiguous string import", "string 的导入有歧义"),
    ("% requires use %", "{0} 需要导入 {1}"),
    ("add `use %` at the top of the file", "在文件开头加上 `use {0}`"),
    ("import takes a module name; write use %/... for a module in a folder", "import 后面写一个模块名；文件夹里的模块写 use {0}/..."),
    ("a module keeps its own name; write import % and call its functions as %.f()", "模块不能改名；写 import {0}，用 {1}.f() 调用它的函数"),
    ("from % import isn't supported; functions keep their module's name, such as %.f(), and standard library modules need no import", "不支持 from {0} import；函数总是带着模块名调用，例如 {1}.f()，标准库模块不用导入"),
    ("% is private", "{0} 是私有的"),
    ("% is private to %", "{0} 是 {1} 私有的"),
    ("% has private fields, so only % can build it", "{0} 有私有字段，只有 {1} 能构造它"),
    ("% is read-only outside %", "{0} 在 {1} 之外只读"),
    ("% has private fields, so it can't be written as JSON", "{0} 有私有字段，不能写成 JSON"),
    ("type mismatch: % cannot be converted to or from JSON", "类型不匹配：{0} 不能和 JSON 互相转换"),
    ("use numbers, booleans, strings, lists, maps with string or i64 keys, structs, enums and Option", "请用数字、布尔值、字符串、列表、键是 string 或 i64 的字典、结构体、枚举和 Option"),
    ("store plain values instead, such as strings and numbers", "请改存普通的值，例如字符串和数字"),
    ("convert it to strings, numbers or a struct of your own before passing it to json", "传给 json 之前，先把它转成字符串、数字或你自己的结构体"),
    ("a struct with private fields can only be changed by its own module", "有私有字段的结构体只有它自己的模块能改"),
    ("build a new value instead", "请构造一个新值"),
    ("mark it pub in its module, or use a public item instead", "在它的模块里把它标成 pub，或者改用公开的内容"),
    ("use %(...)", "请用 {0}(...)"),
    ("use % or %(...)", "请用 {0} 或 {1}(...)"),
    ("fields that start with _ belong to the module that defines the struct", "以 _ 开头的字段属于定义这个结构体的模块"),
    ("use its methods instead", "改用它的方法"),
    ("get the value from a function of its module instead of building it", "改用它所在模块的函数得到这个值，不要自己构造"),
    ("mark the function pub in its module, or call a public function instead", "在它的模块里把函数标成 pub，或者改调公开的函数"),
    ("private method %", "{0} 是私有方法"),
    ("declare it with pub fn", "用 pub fn 声明它"),
    ("private constant %", "{0} 是私有常量"),
    ("declare it with pub const", "用 pub const 声明它"),
    ("private struct", "私有结构体"),
    ("duplicate binding %", "{0} 重复绑定"),
    ("duplicate declaration %", "{0} 重复声明"),
    ("duplicate field %", "字段 {0} 重复"),
    ("duplicate function %", "函数 {0} 重复定义"),
    ("duplicate import %", "{0} 重复导入"),
    ("duplicate initializer %", "字段 {0} 赋值了两次"),
    ("duplicate match arm %", "match 分支 {0} 重复"),
    ("duplicate method %", "方法 {0} 重复定义"),
    ("duplicate method %: two versions take %", "方法 {0} 重复定义：有两个版本都接受 {1}"),
    ("each version of an operator method must take a different type", "运算符方法的每个版本要接受不同的类型"),
    ("duplicate parameter %", "参数 {0} 重复"),
    ("duplicate type parameter %", "类型参数 {0} 重复"),
    ("duplicate variant %", "变体 {0} 重复"),
    ("duplicate module %", "模块 {0} 重复"),
    ("% is already declared", "{0} 已经声明过了"),
    ("give the fn parameter another name", "给 fn 的参数换个名字"),
    ("% is already a constant", "{0} 已经是常量了"),
    ("choose another name for the local", "给局部变量换个名字"),
    ("struct names must start with an uppercase letter", "结构体名必须以大写字母开头"),
    ("enum names must start with an uppercase letter", "枚举名必须以大写字母开头"),
    ("enum variant names must start with an uppercase letter", "枚举变体名必须以大写字母开头"),
    ("struct and enum names are uppercase", "结构体和枚举名以大写字母开头"),
    ("function names must start with a lowercase letter: %", "函数名必须以小写字母开头：{0}"),
    ("uppercase names are for structs and enums", "大写开头的名字留给结构体和枚举"),
    ("wrap the C function in a small C function with a lowercase name", "用一个小写名字的小 C 函数把它包一层"),
    ("type parameter names start with an uppercase letter, such as T", "类型参数名以大写字母开头，例如 T"),
    ("constant names are written in UPPER_CASE, such as %", "常量名全部大写，例如 {0}"),
    ("constants can only use literals, earlier constants and operators", "常量只能用字面量、前面声明过的常量和运算符"),
    ("cannot assign to the constant %", "不能给常量 {0} 赋值"),
    ("cannot borrow the constant %", "不能借用常量 {0}"),
    ("only string, list and map constants can be borrowed", "只有字符串、列表和字典常量能借用"),
    ("self can only be the first parameter of a method declared inside a struct or enum", "self 只能是 struct 或 enum 里声明的方法的第一个参数"),
    ("% has no self parameter", "{0} 没有 self 参数"),
    ("call it on the type, such as Point.%(...)", "通过类型调用它，例如 Point.{0}(...)"),
    ("missing main function", "缺少 main 函数"),
    ("entry module requires fn main()", "入口模块需要 fn main()"),
    ("main must have no parameters or return value", "main 不能有参数，也不能有返回值"),
    ("write the return type of this fn, such as -> i64", "写出这个 fn 的返回类型，例如 -> i64"),
    ("a fn declared inside a function cannot have type parameters", "函数里声明的 fn 不能有类型参数"),
    ("declare % at the top level", "把 {0} 声明在模块顶层"),
    ("% cannot call itself: a fn declared inside a function is not recursive yet", "{0} 不能调用自己：函数里声明的 fn 暂时不能递归"),
    ("% uses local variables, so it cannot be declared mut", "{0} 用到了局部变量，所以不能声明成 mut"),
    ("bind another fn with a new name", "用新名字绑定另一个 fn"),

    // ---- 类型 ----
    ("type mismatch", "类型不匹配"),
    ("type mismatch: %", "类型不匹配：{0}"),
    ("type mismatch in constant", "常量的类型不匹配"),
    ("type mismatch: this value is %, but % is expected", "类型不匹配：这个值是 {0}，这里需要 {1}"),
    ("type mismatch: % and % of % have the same type %, but % is % and % is %", "类型不匹配：{2} 的 {0} 和 {1} 是同一种类型 {3}，但 {4} 是 {5}，{6} 是 {7}"),
    ("field type mismatch", "字段类型不匹配"),
    ("array length or element type mismatch", "数组的长度或元素类型不匹配"),
    ("return type mismatch for %", "{0} 的返回类型不匹配"),
    ("borrow type mismatch for %", "{0} 的借用类型不匹配"),
    ("argument count mismatch for %", "{0} 的参数个数不对"),
    ("argument count mismatch for %: it takes % value(s)", "{0} 的参数个数不对：它需要 {1} 个值"),
    ("argument count mismatch for copy: copy takes one borrowed value, such as copy(&x)", "copy 的参数个数不对：copy 只接受一个借用，例如 copy(&x)"),
    ("argument count mismatch: the function takes % parameter(s), but this fn has %", "参数个数不对：函数类型有 {0} 个参数，这个 fn 有 {1} 个"),
    ("type argument count mismatch for %: it takes %", "{0} 的类型实参个数不对：它需要 {1} 个"),
    ("% does not take type arguments", "{0} 不接受类型实参"),
    ("% takes % type argument(s)", "{0} 需要 {1} 个类型实参"),
    ("write it as %[%]", "写成 {0}[{1}]"),
    ("% is not generic", "{0} 不是泛型"),
    ("write it without [...]", "去掉 [...]"),
    ("cannot infer % for %: % must appear in a parameter type, or in the type annotation of the variable that takes the result, such as let x: Box[i64] = %()", "推断不出 {1} 的 {0}：{2} 必须出现在某个参数的类型里，或者写在接收结果的变量的类型标注里，例如 let x: Box[i64] = {3}()"),
    ("cannot infer % for %", "推断不出 {1} 的 {0}"),
    ("annotate the type, such as let x: %[i64] = ...", "标注类型，例如 let x: {0}[i64] = ..."),
    ("cannot infer the type of parameter %", "推断不出参数 {0} 的类型"),
    ("write it, such as fn(%: i64): ...", "把类型写出来，例如 fn({0}: i64): ..."),
    ("generic function % needs a known function type to be used as a value", "泛型函数 {0} 要当作值使用，需要已知的函数类型"),
    ("annotate it, such as let f: fn(i64) -> i64 = %", "标注类型，例如 let f: fn(i64) -> i64 = {0}"),
    ("the generic type % never ends: a field of it needs a larger %, and so on", "泛型类型 {0} 没有尽头：它的字段又用到更大的 {1}，一层套一层"),
    ("use the same type arguments in the field", "字段里请用相同的类型实参"),
    ("too many generic type instances", "泛型类型的实例太多"),
    ("a generic type may expand without end", "某个泛型类型可能在无限展开"),
    ("a type can only be joined with None, as in i64 | None", "类型后面只能接 | None，例如 i64 | None"),
    ("for a value of several types, declare an enum", "一个值可能是几种类型时，声明一个枚举"),
    ("a type that can be None is written i64 | None, not i64?", "可能是 None 的类型写成 i64 | None，不写 i64?"),
    ("a borrow can't be None", "借用不能是 None"),
    ("write string | None instead of &string | None", "写 string | None，不写 &string | None"),
    ("write None last, as in i64 | None", "None 写在后面，例如 i64 | None"),
    ("a function that returns nothing has no ->", "没有返回值的函数不写 ->"),
    ("type arguments are owned types, such as Option[string]", "类型实参必须是有所有权的类型，例如 Option[string]"),
    ("/ always gives f64 (as in Python)", "/ 的结果总是 f64（与 Python 一样）"),
    ("use // for integer division", "整数除法用 //"),
    ("% is f64 but i64 is expected", "{0} 是 f64，这里需要 i64"),
    ("% is i64 but f64 is expected", "{0} 是 i64，这里需要 f64"),
    ("convert with i64(%)", "用 i64({0}) 转换"),
    ("convert with f64(%)", "用 f64({0}) 转换"),
    ("this f64 expression is used as i64", "这个 f64 表达式被当作 i64 使用"),
    ("this i64 expression is used as f64", "这个 i64 表达式被当作 f64 使用"),
    ("convert it with i64(...)", "用 i64(...) 转换"),
    ("convert it with f64(...)", "用 f64(...) 转换"),
    ("expected f64, found the integer %", "这里需要 f64，却是整数 {0}"),
    ("write %.0", "写成 {0}.0"),
    ("expected i64, found an f64 literal", "这里需要 i64，却是 f64 字面量"),
    ("convert with i64(x)", "用 i64(x) 转换"),
    ("% mixes i64 and f64", "{0} 两边一个是 i64、一个是 f64"),
    ("convert one side with f64(n) or i64(x)", "用 f64(n) 或 i64(x) 转换其中一边"),
    ("write the integer % as %.0", "把整数 {0} 写成 {1}.0"),
    ("% requires i64 operands", "{0} 的两边必须是 i64"),
    ("combine conditions with and, or, not", "组合条件用 and、or、not"),
    ("~ requires an i64 operand", "~ 只能用于 i64"),
    ("% compares two values of the same type", "{0} 只能比较同一类型的两个值"),
    ("type mismatch: % compares numbers, strings, tuples and lists", "类型不匹配：{0} 比较的是数字、字符串、元组和列表"),
    ("structs, enums and maps only support == and !=", "结构体、枚举和字典只支持 == 和 !="),
    ("type mismatch: % needs numbers", "类型不匹配：{0} 只能用于数字"),
    ("define fn %(&self, other: ...) in the struct to use %", "在结构体里定义 fn {0}(&self, other: ...) 就能用 {1}"),
    ("define fn %(&self, other: ...) in the struct to use % with it on the right", "在结构体里定义 fn {0}(&self, other: ...) 就能把它放在 {1} 的右边"),
    ("comparison requires i64, f64, bool or string", "比较的两边必须是 i64、f64、bool 或 string"),
    ("expected a string", "这里需要字符串"),
    ("to join other values, write f\"{s}{n}\"", "要拼接其他值，写 f\"{s}{n}\""),
    ("constant % does not have the declared type", "常量 {0} 的值与声明的类型不符"),
    ("write it as 1.0", "写成 1.0 这样"),
    ("container element types differ", "容器的元素类型不一致"),
    ("element type differs", "元素类型不一致"),
    ("an empty list literal needs a type annotation, such as let xs: [i64] = []", "空列表需要标注类型，例如 let xs: [i64] = []"),
    ("an empty map literal needs a type annotation, such as let m: {string: i64} = {}, or let s: {i64} = set() for a set", "空字典需要标注类型，例如 let m: {string: i64} = {}，空集合写 let s: {i64} = set()"),
    ("unexpected map literal", "这里不该是字典字面量"),
    ("type mismatch: % names on the left of =, but % values on the right", "类型不匹配：= 左边有 {0} 个名字，右边却有 {1} 个值"),
    ("expected one = in an assignment", "一条赋值只能有一个 ="),
    ("assign each variable on its own line", "每个变量各写一行"),
    ("expected a variable, field or index before =", "= 左边要是变量、字段或下标"),
    ("expected None after `is`", "`is` 后面只能写 None"),
    ("use == to compare values", "比较两个值用 =="),
    ("type mismatch: this value is %, so it is never None", "类型不匹配：这个值是 {0}，不会是 None"),
    ("only an Option can be None", "只有 Option 才可能是 None"),
    ("type mismatch: % may be None here", "类型不匹配：{0} 在这里可能是 None"),
    ("check it first with if % is not None:, or write %.unwrap_or(default)", "先用 if {0} is not None: 判断，或者写 {1}.unwrap_or(默认值)"),
    ("type mismatch: this value may be None", "类型不匹配：这个值可能是 None"),
    ("store it with let v = ..., then check it with if v is not None:, or add .unwrap_or(default)", "先用 let v = ... 存下来，再用 if v is not None: 判断，或者在后面加 .unwrap_or(默认值)"),
    ("type mismatch: a condition needs a bool, a number, a string or a list, but this value is %, which is always true", "类型不匹配：条件要是 bool、数字、字符串或列表，这个值却是 {0}，永远为真"),
    ("compare something in it, or define __bool__", "比较它里面的东西，或者定义 __bool__"),
    ("type mismatch: % gives one of its two values, so both sides need the same type, but they are % and %", "类型不匹配：{0} 的结果是两个值之一，所以两边要是同一种类型，现在是 {1} 和 {2}"),
    ("for a yes-or-no answer, wrap each side in bool(...)", "只想知道真假，就把两边都包进 bool(...)"),
    ("a tuple cannot be changed", "元组不能改"),
    ("build a new one, such as t = (1, t[1]), or use a list", "造一个新的，例如 t = (1, t[1])，或者用列表"),
    ("a tuple index must be a plain number such as t[0], because each item can have its own type", "元组的下标要直接写数字，例如 t[0]，因为每一项的类型可以不同"),
    ("use a list to pick an item with a variable", "要用变量选一项，请用列表"),
    ("type mismatch: tuple index % is out of range: the tuple has % items", "类型不匹配：元组下标 {0} 越界：这个元组有 {1} 项"),
    ("a tuple cannot be sliced", "元组不能切片"),
    ("a tuple has a fixed length, so % does not work on it", "元组的长度是固定的，不能用 {0}"),
    ("write every item, such as (t[0], t[1], 3), or use a list", "把每一项写出来，例如 (t[0], t[1], 3)，或者用列表"),
    ("+ joins two lists, but one side is %", "+ 把两个列表接在一起，但有一边是 {0}"),
    ("to add one item, write xs + [x] or xs.append(x)", "加一项请写 xs + [x] 或 xs.append(x)"),
    ("+ joins two lists of the same type", "+ 两边的列表要是同一种类型"),
    ("* repeats a list a whole number of times, but the other side is %", "* 把列表重复整数次，但另一边是 {0}"),
    ("* repeats a string a whole number of times, but the other side is %", "* 把字符串重复整数次，但另一边是 {0}"),
    ("* repeats a list a number of times, but both sides are lists", "* 把列表重复几次，但两边都是列表"),
    ("use a loop to multiply them item by item", "要逐项相乘就用循环"),
    ("* would put the same % in the list several times, and in Python changing one would change them all", "* 会把同一个 {0} 放进列表好几次，在 Python 里改一个就全都变了"),
    ("build each one, such as [[0] * 3 for _ in range(2)]", "请每一项各做一个，例如 [[0] * 3 for _ in range(2)]"),
    ("type mismatch: % needs numbers, but one side is %", "类型不匹配：{0} 只能用于数字，但有一边是 {1}"),
    ("only strings and lists can be sliced, but this value is %", "只有字符串和列表能切片，这个值是 {0}"),
    ("take the items you need, such as t[0], or use a list", "取需要的那几项，例如 t[0]，或者用列表"),
    ("expected a tuple of % items, found %", "这里需要 {0} 项的元组，却是 {1}"),
    ("let (a, b) = ... needs a tuple value", "let (a, b) = ... 的右边必须是元组"),
    ("the tuple has % items, but the pattern names %", "元组有 {0} 项，模式却写了 {1} 个名字"),
    ("a tuple type lists at least two types, such as (i64, string)", "元组类型至少要有两项，例如 (i64, string)"),
    ("tuples hold owned values, such as (string, i64)", "元组只能装有所有权的值，例如 (string, i64)"),
    ("tuples hold owned values", "元组只能装有所有权的值"),
    ("copy borrowed values first, such as copy(p)", "先复制借来的值，例如 copy(p)"),
    ("a match expression produces an owned value, not a borrow or fixed array", "match 表达式产生的是有所有权的值，不能是借用或定长数组"),
    ("an if expression produces an owned value, not a borrow or fixed array", "if 表达式产生的是有所有权的值，不能是借用或定长数组"),
    ("match requires an enum value, or literal patterns such as 1, \"a\" or true", "match 需要枚举值，或者 1、\"a\"、true 这样的字面量模式"),
    ("match on % does not cover %", "对 {0} 的 match 没有覆盖 {1}"),
    ("add an arm for each or a _ arm", "给每一个都加上分支，或者加一个 _ 分支"),
    ("unreachable match arm after _", "_ 后面的分支永远不会执行"),
    ("% is a struct, not an enum", "{0} 是结构体，不是枚举"),
    ("% is an enum", "{0} 是枚举"),
    ("construct a variant with %.Variant(...)", "用 {0}.Variant(...) 构造一个变体"),
    ("% has % field(s), but the pattern binds %", "{0} 有 {1} 个字段，模式却绑定了 {2} 个"),
    ("%.% is a %", "{0}.{1} 属于 {2}"),
    ("% is an enum variant", "{0} 是枚举变体"),
    ("pass its values by position, such as %(1.0)", "按位置传值，例如 {0}(1.0)"),
    ("% of % must be an owned type such as i64, string or a list", "{1} 的 {0} 必须是有所有权的类型，例如 i64、string 或列表"),
    ("% cannot be a fixed array", "{0} 不能是定长数组"),
    ("use a list, such as let xs: [i64] = [1, 2]", "改用列表，例如 let xs: [i64] = [1, 2]"),
    ("% cannot be a function parameter that may capture local variables", "{0} 不能是可能捕获局部变量的函数参数"),
    ("give the parameter a function type instead", "改为给参数写一个函数类型"),
    ("&mut T cannot be %", "&mut T 不能是 {0}"),
    ("numbers and booleans are passed by value", "数字和布尔值按值传递"),
    ("copy is for strings, lists, maps, structs and enums", "copy 只用于字符串、列表、字典、结构体和枚举"),
    ("i64, f64 and bool values are already copied by assignment, such as let b = a", "i64、f64 和 bool 赋值时就已经复制了，例如 let b = a"),
    ("copy returns a value of the borrowed type", "copy 返回的是被借用的那种类型的值"),
    ("for x in VALUE needs a list or map", "for x in 值 需要列表或字典"),
    ("to count, write a range such as for i in range(n)", "要计数，写一个区间，例如 for i in range(n)"),
    ("to count, write for i in range(%)", "要计数，写 for i in range({0})"),
    ("each item is a tuple of % values, but the loop has 2 variables", "每一项是 {0} 个值的元组，循环变量却有 2 个"),
    ("a loop over &mut cannot split tuples", "用 &mut 遍历时不能拆开元组"),
    ("write for p in &mut pairs and change p.0", "写成 for p in &mut pairs，再改 p.0"),
    ("a list gives one value at a time, so it cannot fill two loop variables", "列表每次只给一个值，填不满两个循环变量"),
    ("for an index, write for i, x in enumerate(xs)", "要序号就写 for i, x in enumerate(xs)"),
    ("write for i, x in enumerate(xs)", "写成 for i, x in enumerate(xs)"),
    ("enumerate gives an index and a value, but the loop has % variables", "enumerate 每次给序号和值，循环变量却有 {0} 个"),
    ("zip gives % values at a time, but the loop has % variables", "zip 每次给 {0} 个值，循环变量却有 {1} 个"),
    ("zip takes two or more lists, such as zip(names, ages)", "zip 至少要两个列表，例如 zip(names, ages)"),
    (
        "zip and reversed take lists, strings, sets, dicts and ranges, but this value is %",
        "zip 和 reversed 要列表、字符串、集合、字典或 range，但这个值是 {0}",
    ),
    ("for a string, a set or a dict write list(...) around it, such as zip(list(s), xs)", "字符串、集合、字典要先套一层 list(...)，例如 zip(list(s), xs)"),
    ("%(...) gives its values one at a time", "{0}(...) 是一个一个给值的"),
    ("loop over it with for, or write list(%(...)) to store them", "用 for 走它，或写 list({0}(...)) 存成列表"),
    ("% takes a list, such as %(x > 0 for x in xs)", "{0} 要一个列表，例如 {1}(x > 0 for x in xs)"),
    ("% takes one argument", "{0} 只要一个参数"),
    ("dict takes pairs, such as dict(a=1, b=2) or dict(zip(keys, values))", "dict 要成对的值，例如 dict(a=1, b=2) 或 dict(zip(keys, values))"),
    ("dict takes pairs, such as dict((x, f(x)) for x in xs) or {x: f(x) for x in xs}", "dict 要成对的值，例如 dict((x, f(x)) for x in xs) 或 {x: f(x) for x in xs}"),
    ("a comprehension keeps a value for each step, but this expression has none", "推导式每一步要留下一个值，这个表达式却没有值"),
    ("write a for loop instead", "改写成 for 循环"),
    ("for x in &mut ... needs a list or map variable", "for x in &mut ... 后面要写列表或字典变量"),
    ("a comprehension needs a value", "推导式里要有一个值"),
    ("unsupported list element type in a comprehension", "推导式的结果列表装不了这种值"),
    ("unsupported map value type in a comprehension", "推导式的结果字典装不了这种值"),
    ("a range has one loop variable: for i in range(n)", "区间只有一个循环变量：for i in range(n)"),
    ("range takes one to three arguments, such as range(n), range(a, b) or range(a, b, step)", "range 接受一到三个参数，例如 range(n)、range(a, b) 或 range(a, b, step)"),
    ("function values cannot be printed", "函数值不能打印"),
    ("call the function and print its result", "调用函数，打印它的结果"),
    ("only a function value can be called", "只有函数值才能调用"),
    ("% is not a function", "{0} 不是函数"),
    ("% is not a list or map", "{0} 不是列表或字典"),
    ("%[..] is not a list or map, so it cannot be indexed again", "{0}[..] 不是列表或字典，不能再取下标"),
    ("% has no method %", "{0} 没有方法 {1}"),
    ("this value has no method %", "这个值没有方法 {0}"),
    ("methods are only available on lists and maps", "只有列表和字典有方法"),
    ("parameter % of this fn has a different type than the expected function type", "这个 fn 的参数 {0} 与期望的函数类型不一致"),
    ("this fn returns a different type than the expected function type", "这个 fn 的返回类型与期望的函数类型不一致"),
    ("math.prod multiplies i64 items, but the start is an f64", "math.prod 在乘 i64 的各项，start 却是 f64"),
    ("write math.prod(float(x) for x in xs) to multiply them as f64", "想按 f64 相乘就写 math.prod(float(x) for x in xs)"),
    ("this fn has a different function type", "这个 fn 的函数类型不一致"),
    ("% has a different function type", "{0} 的函数类型不一致"),
    ("println has no value, but the function type returns one", "println 没有值，但函数类型需要返回值"),
    ("an anonymous fn is a function value, but another type is expected", "匿名函数是函数值，但这里需要别的类型"),
    ("% can fail, but the expected function type has no !E", "{0} 可能失败，但期望的函数类型没有 !E"),
    ("add the error type, such as fn(&string) -> i64!string", "加上错误类型，例如 fn(&string) -> i64!string"),
    ("array indexing returns i64", "数组下标取出的是 i64"),
    ("index requires an array or list", "只有数组或列表能取下标"),
    ("index requires an array, list or map", "只有数组、列表或字典能取下标"),
    ("take one character of a string with s.slice(i, i + 1)", "取字符串里的一个字符用 s.slice(i, i + 1)"),
    ("index requires i64 array", "这里需要 i64 数组"),
    ("this value is not a list or map, so it cannot be indexed", "这个值不是列表或字典，不能取下标"),
    ("borrow a row with for row in &grid", "用 for row in &grid 借出一行"),
    ("indexing twice, such as grid[i][j], reads i64, f64, bool and string elements", "两层下标（例如 grid[i][j]）只能读 i64、f64、bool 和 string 元素"),
    ("borrow deeper levels with for row in &grid", "更深的层用 for row in &grid 借出来"),
    ("field access requires a struct", "只有结构体能访问字段"),
    ("missing struct field %", "缺少结构体字段 {0}"),
    ("give every field a value", "给每个字段一个值"),
    ("type mismatch: % takes % value(s) (%), but % are given", "类型不匹配：{0} 要 {1} 个值（{2}），这里给了 {3} 个"),
    ("write Option.Some(value) or Option.None to build an Option", "构造 Option 要写 Option.Some(value) 或 Option.None"),
    ("recursive struct layout: %", "结构体 {0} 直接包含了自己"),
    ("recursive struct layout: every % holds another % in %, without end; write %: [%] instead, a list that can be empty", "结构体套不完：每个 {0} 的 {2} 里都还有一个 {1}；改写成 {3}: [{4}]，列表可以是空的"),
    ("array length must be an integer", "数组长度必须是整数"),
    ("array length must be between 1 and 1024", "数组长度必须在 1 到 1024 之间"),
    ("invalid array length", "数组长度不合法"),
    ("only [i64; N] arrays are supported", "只支持 [i64; N] 数组"),
    ("arrays are only supported as local values", "数组只能作为局部变量"),
    ("array values cannot be moved or copied yet", "数组暂时不能移动或复制"),
    ("fixed arrays cannot be used inside an anonymous fn", "匿名函数里不能用定长数组"),
    ("use a list", "改用列表"),
    ("cannot print void or a fixed array", "不能打印空值或定长数组"),
    ("% always ends the line, so it takes no end=", "{0} 总是换行，所以没有 end= 参数"),
    ("to end the line with something else, use print(..., end=\"\"), as in Python", "要换成别的结尾，请用 print(..., end=\"\")，同 Python"),
    ("%'s %= takes a string literal or a variable", "{0} 的 {1}= 只接受字符串字面量或变量"),
    ("write it as a string, such as sep=\", \" or end=\"\", or put it in a variable first", "把它写成字符串，例如 sep=\", \" 或 end=\"\"，或者先存进变量"),
    ("it takes only sep=", "它只接受 sep="),
    ("it takes only sep=, end= and flush=", "它只接受 sep=、end= 和 flush="),
    ("it takes only %", "它只接受 {0}"),
    ("void function cannot return a value", "没有返回类型的函数不能返回值"),
    ("this function declares no return type, so it cannot return a value", "这个函数没有声明返回类型，所以不能返回值"),
    ("write -> % after its parameters", "在参数表后面写 -> {0}"),
    ("missing return: this function returns %, but one path ends without a value", "缺少返回值：这个函数返回 {0}，但有一条路径走到末尾也没有值"),
    ("unreachable statement after return", "return 后面的语句永远不会执行"),
    ("lists support len, push, pop, insert, remove, swap, reverse, clear, extend, append, copy, sort, sorted, sort_by, contains, index, index_of, count, slice, sum, min and max", "列表支持 len、push、pop、insert、remove、swap、reverse、clear、extend、append、copy、sort、sorted、sort_by、contains、index、index_of、count、slice、sum、min、max"),
    ("maps support len, contains, get, pop, popitem, setdefault, update, remove, keys, values, items, copy and clear", "字典支持 len、contains、get、pop、popitem、setdefault、update、remove、keys、values、items、copy、clear"),
    ("a list of functions has no sort, sorted, min, max, contains, index, index_of, count or remove", "函数的列表没有 sort、sorted、min、max、contains、index、index_of、count、remove"),
    ("sum needs i64, f64 or bool elements", "sum 需要 i64、f64 或 bool 元素"),
    ("to join strings, write %", "拼接字符串写 {0}"),
    ("sum adds i64 items to an f64 start", "sum 要把 i64 元素加到 f64 的起始值上"),
    ("write % to add them as f64", "写 {0}，按 f64 相加"),
    (
        "% got an i64 and an f64, and the result would be one or the other",
        "{0} 收到一个 i64 和一个 f64，结果的类型就说不准了",
    ),
    ("make both f64, such as % or %", "把两边都写成 f64，例如 {0} 或 {1}"),
    ("% takes one argument, but got %", "{0} 只要一个参数，却给了 {1} 个"),
    ("% got % arguments", "{0} 收到 {1} 个参数"),
    ("write it as % or %", "写成 {0} 或 {1}"),
    ("write it as %", "写成 {0}"),
    (
        "% takes a list or several values, such as % or %",
        "{0} 要一个列表，或者几个值，例如 {1} 或 {2}",
    ),
    ("type mismatch: % needs elements with an order, but % defines no __lt__", "类型不匹配：{0} 要求元素能比较大小，可 {1} 没有定义 __lt__"),
    ("type mismatch: % needs elements with an order, but % has none", "类型不匹配：{0} 要求元素能比较大小，可 {1} 不能"),
    ("pass a key, such as xs.sort(key=fn(p): p.age) or max(xs, key=fn(p): p.age)", "传一个 key=，例如 xs.sort(key=fn(p): p.age) 或 max(xs, key=fn(p): p.age)"),
    ("% takes one list, then key= by name, such as %", "{0} 先接一个列表，再按名字传 key=，例如 {1}"),
    ("% takes one list, then key= and reverse= by name, such as %", "{0} 先接一个列表，再按名字传 key= 和 reverse=，例如 {1}"),
    ("sort takes key= and reverse= by name, such as %", "sort 按名字接收 key= 和 reverse=，例如 {0}"),
    ("it takes only key=", "它只接受 key="),
    ("it takes only key= and reverse=", "它只接受 key= 和 reverse="),
    ("key= must return a value with an order: i64, f64, bool, string, a tuple or list of these, or a struct that defines __lt__", "key= 要返回能比较大小的值：i64、f64、bool、string、由它们组成的元组或列表，或定义了 __lt__ 的结构体"),
    ("this key returns %", "这个 key 返回的是 {0}"),
    ("key= must return a value with an order", "key= 要返回能比较大小的值"),
    ("this key returns %, and item % is %, which has no order", "这个 key 返回的是 {0}，它的 {1} 这一项是 {2}，没有顺序"),
    ("this key returns %, and item % is %, which has no %", "这个 key 返回的是 {0}，它的 {1} 这一项是 {2}，没有定义 {3}"),
    ("type mismatch: % compares tuples item by item, and item % is %, which has no order", "类型不匹配：{0} 逐项比较元组，{1} 这一项是 {2}，没有顺序"),
    ("type mismatch: % compares lists item by item, and item % is %, which has no order", "类型不匹配：{0} 逐项比较列表，{1} 这一项是 {2}，没有顺序"),
    ("items can be i64, f64, bool, string, tuples, lists, or structs that define %", "每一项要是 i64、f64、bool、string、元组、列表，或定义了 {0} 的结构体"),
    ("type mismatch: % compares tuples item by item, and item % is %, which has no %", "类型不匹配：{0} 逐项比较元组，{1} 这一项是 {2}，没有定义 {3}"),
    ("type mismatch: % compares lists item by item, and item % is %, which has no %", "类型不匹配：{0} 逐项比较列表，{1} 这一项是 {2}，没有定义 {3}"),
    ("add fn %(&self, other: &%) -> bool to it", "给它加上 fn {0}(&self, other: &{1}) -> bool"),
    ("type mismatch: % compares two tuples of the same type", "类型不匹配：{0} 比较的两个元组要是同一种类型"),
    ("type mismatch: % compares two lists of the same type", "类型不匹配：{0} 比较的两个列表要是同一种类型"),
    ("the left is % and the right is %", "左边是 {0}，右边是 {1}"),
    ("sort changes the list in place, so call it on a variable, such as %", "sort 会就地修改列表，所以要在变量上调用，例如 {0}"),
    ("to sort the result of a call, use sorted(...)", "要给调用结果排序，请用 sorted(...)"),
    (
        "% takes a list, a set, a dict or a string, but this value is %",
        "{0} 要列表、集合、字典或字符串，但这个值是 {1}",
    ),
    (
        "% needs % items, but this value gives % items",
        "{0} 需要 {1} 元素，但这个值给出的是 {2} 元素",
    ),
    (
        "a generator (f(x) for x in xs) can only be an argument, such as %",
        "生成器 (f(x) for x in xs) 只能当实参，例如 {0}",
    ),
    ("to store the values, write %", "要把值存下来，写 {0}"),
    (
        "% takes a function and a list, such as %",
        "{0} 要一个函数和一个列表，例如 {1}",
    ),
    (
        "% gives this function % arguments, but it has % parameters",
        "{0} 给这个函数 {1} 个实参，但它有 {2} 个参数",
    ),
    (
        "% needs a function that returns a value, such as %",
        "{0} 要一个有返回值的函数，例如 {1}",
    ),
    (
        "% takes a list, a set, a dict or a string",
        "{0} 要列表、集合、字典或字符串",
    ),
    ("for a set or a map, pass a list of its items, such as sorted(s.sorted(), key=f) or sorted(m.keys(), key=f)", "集合或字典请先换成元素的列表，例如 sorted(s.sorted(), key=f) 或 sorted(m.keys(), key=f)"),
    ("key= takes a fn that gets one item and returns its key, such as key=fn(x): x.age", "key= 要接一个 fn：收一个元素，返回它的键，例如 key=fn(x): x.age"),
    ("return a field that has an order, such as key=fn(p): p.age", "返回一个能比较大小的字段，例如 key=fn(p): p.age"),
    ("a set becomes a sorted list with s.sorted(), and a map gives its keys with m.keys()", "集合用 s.sorted() 变成排好序的列表，字典用 m.keys() 取出键的列表"),
    ("write the key as fn(x): ..., or pass the name of a function that takes one item", "把 key 写成 fn(x): ...，或者传一个只收一个元素的函数名"),
    ("put the list in a variable first, or use sorted(...) to get a new list", "先把列表存进变量，或者用 sorted(...) 得到新列表"),
    ("iterate the keys instead", "改为遍历键"),
    ("list and map values cannot be copied by get", "get 不能复制列表或字典的值"),
    ("check %.contains(k), then borrow &%[k] or call %[k].len()", "先检查 {0}.contains(k)，再借用 &{1}[k] 或调用 {2}[k].len()"),
    ("check %.contains(k), then read %[k].field or borrow &%[k]", "先检查 {0}.contains(k)，再读 {1}[k].field 或借用 &{2}[k]"),
    ("unsupported error type", "不支持的错误类型"),
    ("errors are a string, a struct or an enum, such as -> i64!ParseError", "错误类型只能是字符串、结构体或枚举，例如 -> i64!ParseError"),
    ("unsupported element type %", "不支持的元素类型 {0}"),
    ("unsupported element type: fixed arrays cannot be stored in lists or maps", "不支持的元素类型：定长数组不能放进列表或字典"),
    ("unsupported list element type in for loop", "for 循环不支持这种列表元素类型"),
    ("unsupported list element type", "不支持的列表元素类型"),
    ("expected [i64], [f64], [bool], [string] or a struct such as [Point]", "应该是 [i64]、[f64]、[bool]、[string] 或结构体列表，例如 [Point]"),
    ("unsupported map key type", "不支持的字典键类型"),
    ("a key is a number, a boolean, a string, or a tuple of them, such as (x, y)", "键可以是数字、布尔值、字符串，或它们组成的元组，例如 (x, y)"),
    ("unsupported map value type", "不支持的字典值类型"),
    ("expected i64, f64, bool, string, a struct, a list or a map", "应该是 i64、f64、bool、string、结构体、列表或字典"),
    ("unsupported type", "不支持的类型"),
    ("expected string, i64, f64, bool or a struct", "应该是 string、i64、f64、bool 或结构体"),
    ("print works out every value before it writes the first one, and a later value here changes the list or dict that an earlier one is taken from", "print 要把所有的值都算出来才开始打印，而这里后面的值会改前面那个值所在的列表或字典"),
    ("store the values with let first, one per line", "先用 let 把这几个值存起来，一行一个"),
    ("bind it with let first", "先用 let 绑定它"),
    ("scalar references are not supported", "不支持对数字或布尔值的借用"),
    ("copy the number instead, such as let n = xs[i]", "直接复制数字，例如 let n = xs[i]"),
    ("reference types are borrows", "引用类型就是借用"),
    ("function types return owned values", "函数类型返回有所有权的值"),
    ("enum payloads are owned values", "枚举的载荷必须是有所有权的值"),
    ("a constant does not fit in i64, which ends at 9223372036854775807", "常量超出 i64 的范围，最大是 9223372036854775807"),
    ("start with a float such as 2.0 ** 70, or use smaller numbers", "改从小数算起，例如 2.0 ** 70，或者换小一些的数"),
    ("a constant is shifted by a count outside 0 to 63", "常量移位的位数要在 0 到 63 之间"),
    ("negative exponent in an integer power", "整数次幂的指数不能为负"),
    ("use floats such as 2.0 ** -1.0", "要用小数写，例如 2.0 ** -1.0"),
    ("x ** y: x is negative and y is not a whole number", "x ** y：x 是负数时，y 必须是整数"),
    ("x ** y: x is 0 and y is negative", "x ** y：x 是 0，y 又是负数"),
    ("x ** y: the result does not fit in f64", "x ** y：结果超出 f64 的范围"),
    ("division by zero in a constant", "常量里除以零"),
    ("% cannot fail, so it needs no ? or catch", "{0} 不会失败，不需要 ? 或 catch"),

    // ---- 所有权与借用 ----
    ("use after move: %", "使用已移走的值：{0}"),
    ("use after move: % (the fn % uses it)", "使用已移走的值：{0}（fn {1} 用到了它）"),
    ("loop moves value without reinitialization: %", "循环移走了 {0}，却没有重新赋值"),
    ("loop jump moves value without reinitialization: %", "跳转前移走了 {0}，却没有重新赋值"),
    ("loop jump outside while", "break 或 continue 不在循环里"),
    ("cannot move borrowed value %", "{0} 正被借用，不能移走"),
    ("cannot assign immutable value %", "{0} 不可变，不能赋值"),
    ("% belongs to the caller, so += and an assignment inside a block can't replace it", "{0} 是调用者的，+= 和代码块里的赋值都换不掉它"),
    ("% belongs to what the loop walks, so += and an assignment inside a block can't replace it", "{0} 是循环遍历的东西里的，+= 和代码块里的赋值都换不掉它"),
    ("use another name, such as let mut new_% = copy(%), or take % as &mut to change the caller's value", "换一个名字，例如 let mut new_{0} = copy({1})；要改调用者的值，把 {2} 写成 &mut 参数"),
    ("use another name, such as let mut new_% = copy(%)", "换一个名字，例如 let mut new_{0} = copy({1})"),
    ("cannot mutably borrow immutable value %", "{0} 不可变，不能用 &mut 借用"),
    ("cannot mutably borrow a call result", "不能用 &mut 借用函数调用的结果"),
    ("store it with let mut first", "先用 let mut 存下来"),
    ("a borrowed local cannot be mut", "借来的局部变量不能是 mut"),
    ("write let % = &...", "写成 let {0} = &..."),
    ("a string cannot be changed through a for loop", "不能在 for 循环里修改字符串"),
    ("build a new string instead", "改为构造一个新字符串"),
    ("for k in &mut m cannot change keys", "for k in &mut m 不能修改键"),
    ("write for k, v in &mut m to change the values", "要修改值，写 for k, v in &mut m"),
    ("borrow conflict", "借用冲突"),
    ("borrow conflict: %", "借用冲突：{0}"),
    ("borrow conflict: cannot move % during a borrow", "借用冲突：{0} 正被借用，不能移走"),
    ("borrow conflict: the fn reads % while .% changes it", "借用冲突：fn 读取 {0} 的同时 .{1} 在修改它"),
    ("borrow conflict: % (the fn % changes it)", "借用冲突：{0}（fn {1} 会修改它）"),
    ("borrow conflict: % (the fn % uses it)", "借用冲突：{0}（fn {1} 用到了它）"),
    ("borrow conflict: this loop replaces elements of %, so its loop variable is a copy, and changing part of an element would not show in it", "借用冲突：这个循环会换掉 {0} 的元素，所以循环变量是一份副本，就地改元素的一部分在副本里看不到"),
    ("borrow conflict: a loop is walking %, so %[...] = ... could add a key", "借用冲突：循环正在走 {0}，{1}[...] = ... 可能会加进新的键"),
    ("borrow conflict: % is borrowed by an enclosing for loop or a borrowed local such as let x = &%[i]", "借用冲突：{0} 正被外层 for 循环或借来的局部变量（例如 let x = &{1}[i]）借用"),
    ("borrow escape: enums cannot store references", "借用逃逸：枚举不能存放借用"),
    ("borrow escape: structs cannot store references", "借用逃逸：结构体不能存放借用"),
    ("borrow escape: functions cannot return references", "借用逃逸：函数不能返回借用"),
    ("borrow escape: locals require an owned value", "借用逃逸：局部变量需要有所有权的值"),
    ("borrow escape: % stays where it is, so % needs its own copy", "借用逃逸：{0} 还留在原处，所以 {1} 要有自己的一份"),
    ("write let % = copy(%)", "写成 let {0} = copy({1})"),
    ("borrow escape: % is borrowed, so a mutable local needs its own copy", "借用逃逸：{0} 是借来的，可变的局部变量要有自己的一份"),
    ("write let mut % = copy(%)", "写成 let mut {0} = copy({1})"),
    ("% would hold no value: the call returns nothing; call it on its own line, without let", "{0} 得不到值：这个调用什么也不返回；单独写一行调用，不要用 let"),
    ("the fill character must be exactly one character", "填充字符必须正好是一个字符"),
    ("list.remove(x): x is not in the list", "list.remove(x)：列表里没有 x"),
    ("list.index(x): x is not in the list", "list.index(x)：列表里没有 x"),
    ("s.index(sub): sub is not in the string", "s.index(sub)：字符串里没有 sub"),
    ("s.rindex(sub): sub is not in the string", "s.rindex(sub)：字符串里没有 sub"),
    ("the separator is empty", "分隔符是空的"),
    ("the catch block ends with a value, but the call returns nothing for it to replace; remove the last line", "catch 块以一个值结尾，但这个调用不返回值，没有东西可替换；去掉最后一行"),
    ("type mismatch: the last line of the catch block is the value used when the call fails, so it needs the type of the call's result", "类型不匹配：catch 块的最后一行是调用失败时用的值，它的类型要和调用的结果一样"),
    ("borrow escape: references only belong in call arguments", "借用逃逸：借用只能出现在调用参数里"),
    ("borrow escape: a local cannot be declared with a reference type", "借用逃逸：局部变量不能声明成引用类型"),
    ("borrow without a type, such as let % = &value", "借用时不写类型，例如 let {0} = &value"),
    ("borrow escape: an anonymous fn returns owned values", "借用逃逸：匿名函数返回的必须是有所有权的值"),
    ("copy the value, such as copy(&x)", "复制这个值，例如 copy(&x)"),
    ("borrow escape: this fn uses the local variable %, so it can only be passed directly as an argument or bound with let", "借用逃逸：这个 fn 用到了局部变量 {0}，只能直接当参数传或用 let 绑定"),
    ("borrow escape: % may capture local variables of its caller", "借用逃逸：{0} 可能捕获了调用方的局部变量"),
    ("it can only be called or passed as an argument", "它只能被调用或当参数传"),
    ("borrow escape: % uses local variables of this function, so it can only be called or passed as an argument, not stored or returned", "借用逃逸：{0} 用到了本函数的局部变量，只能调用或当参数传，不能存起来或返回"),
    ("expected explicit borrow of %", "{0} 需要显式借用"),
    ("write &mut % to let the function change it", "写 &mut {0}，让函数可以修改它"),
    ("expected explicit borrow: write copy(&x), copy(&xs[i]) or copy(&p.field)", "需要显式借用：写 copy(&x)、copy(&xs[i]) 或 copy(&p.field)"),
    ("cannot move a list or map out of %[..]", "不能把列表或字典从 {0}[..] 里移出来"),
    ("borrow it with &%[..], call methods such as %[..].len(), or read an element with %[i][j]", "用 &{0}[..] 借用，调用 {1}[..].len() 这样的方法，或用 {2}[i][j] 读元素"),
    ("cannot move a string out of %[..]", "不能把字符串从 {0}[..] 里移出来"),
    ("borrow it with &%[..] or copy it with string.copy(&%[..])", "用 &{0}[..] 借用，或用 string.copy(&{1}[..]) 复制"),
    ("cannot move a struct out of %[..]", "不能把结构体从 {0}[..] 里移出来"),
    ("borrow it with &%[..] or read a field with %[..].field", "用 &{0}[..] 借用，或用 {1}[..].field 读字段"),
    ("cannot move a struct out of %[..]: % takes self by value", "不能把结构体从 {0}[..] 里移出来：{1} 按值接收 self"),
    ("take it out with pop() or copy(&...) first", "先用 pop() 或 copy(&...) 取出来"),
    ("owned field moves are not supported", "不支持移走单个字段"),
    ("borrow it with &%[..].%", "用 &{0}[..].{1} 借用"),
    ("move the whole struct", "移走整个结构体"),

    // ---- 错误处理 ----
    (
        "fallible call % must be handled with ?, and map and filter have no place for it",
        "{0} 可能失败，要用 ? 处理，而 map 和 filter 里没有地方写它",
    ),
    ("write a comprehension, such as %", "改写成推导式，例如 {0}"),
    ("put single values in a list, such as sorted([a, b])", "单个的值先放进列表，例如 sorted([a, b])"),
    ("fallible call % must be handled with ?", "{0} 可能失败，要用 ? 处理"),
    ("fallible call % must be handled with ? or catch", "{0} 可能失败，要用 ? 或 catch 处理"),
    ("fallible call this function value must be handled with ? or catch", "这个函数值可能失败，要用 ? 或 catch 处理"),
    ("fail requires a function that declares an error type", "只有声明了错误类型的函数才能 fail"),
    ("catch requires a fallible call, but % cannot fail", "catch 只用于可能失败的调用，但 {0} 不会失败"),
    ("? requires a fallible call, but % cannot fail", "? 只用于可能失败的调用，但 {0} 不会失败"),
    ("catch requires a function call", "catch 前面必须是函数调用"),
    ("catch block for % must return a value", "{0} 的 catch 块必须返回一个值"),
    ("cannot propagate %", "不能传播 {0}"),
    ("? cannot propagate the error of %: this function can't fail", "? 不能把 {0} 的错误往外传：这个函数不会失败"),
    ("? cannot propagate the error of %: its error type differs from this function's", "? 不能把 {0} 的错误往外传：它的错误类型和这个函数的不一样"),
    ("declare an error type, such as -> !string, or handle the error with catch", "给函数声明错误类型（例如 -> !string），或者用 catch 就地处理"),
    ("handle the error with catch", "用 catch 就地处理"),

    // ---- extern fn ----
    ("extern fn % cannot declare an error type", "extern fn {0} 不能声明错误类型"),
    ("return a status value and check it in Zamak", "返回一个状态值，在 Zamak 里检查它"),
    ("extern fn % cannot have type parameters", "extern fn {0} 不能有类型参数"),
    ("extern fn % has no body", "extern fn {0} 没有函数体"),
    ("its code is the C function %", "它的实现就是 C 函数 {0}"),
    ("unsupported return type for extern fn %", "extern fn {0} 的返回类型不受支持"),
    ("extern functions return nothing, i64, f64, bool, string or Option[Db] for a C handle", "extern 函数只能不返回，或返回 i64、f64、bool、string，C 句柄返回 Option[Db]"),
    ("a C handle is returned as Option[Db], which is None when C returns NULL", "C 句柄要以 Option[Db] 返回，C 返回 NULL 时是 None"),
    ("a struct reaches C only as a C handle declared with extern type, such as &Db or &mut Option[Db]", "结构体只能以 extern type 声明的 C 句柄传给 C，例如 &Db 或 &mut Option[Db]"),
    ("a C handle cannot be copied: two copies would close it twice; pass it as &value to share it", "C 句柄不能复制：两份副本会被关闭两次；要共用就传 &value"),
    ("% is a C handle", "{0} 是 C 句柄"),
    ("get one from an extern fn that returns Option[%]", "要从返回 Option[{0}] 的 extern fn 获得"),
    ("C handle type names start with an uppercase letter, such as extern type Db: \"sqlite3\", not %", "C 句柄类型名以大写字母开头，例如 extern type Db: \"sqlite3\"，而不是 {0}"),
    ("expected the C type in quotes, such as extern type Db: \"sqlite3\" for sqlite3 *", "这里要写带引号的 C 类型，例如 sqlite3 * 写成 extern type Db: \"sqlite3\""),
    ("expected close = function after the C type, such as extern type Db: \"sqlite3\", close = sqlite3_close", "C 类型后面要写 close = 函数，例如 extern type Db: \"sqlite3\", close = sqlite3_close"),
    ("get C handles from an extern fn and share them as &value", "C 句柄从 extern fn 获得，要共用时传 &value"),
    ("unsupported type for parameter % of extern fn %", "extern fn {1} 的参数 {0} 类型不受支持"),
    ("extern functions take i64, f64, bool, &string, &bytes, &mut bytes or a C handle such as &Db", "extern 函数只接受 i64、f64、bool、&string、&bytes、&mut bytes 或 C 句柄（例如 &Db）"),

    // ---- 项目、模块与测试 ----
    ("missing module %", "找不到模块 {0}"),
    ("missing entry module %", "找不到入口模块 {0}"),
    ("cyclic module dependency at %", "模块 {0} 处出现循环依赖"),
    ("invalid module path %", "模块路径 {0} 不合法"),
    ("module % has the same name as the dependency %", "模块 {0} 与依赖 {1} 同名"),
    ("rename one of them", "把其中一个改名"),
    ("entry must be a .zm file", "入口必须是 .zm 文件"),
    ("entry must be inside modules", "入口必须在 modules 目录里"),
    ("entry must be UTF-8", "入口路径必须是 UTF-8"),
    ("module path must be UTF-8", "模块路径必须是 UTF-8"),
    ("% has no .zm files", "{0} 里没有 .zm 文件"),
    ("% is a library: zam.toml has no entry, so there is no program to build or run", "{0} 是一个库：zam.toml 里没有 entry，所以没有可以构建或运行的程序"),
    ("use zam check or zam test, or add entry = \"src/main.zm\" under [project]", "用 zam check 或 zam test，或者在 [project] 下加上 entry = \"src/main.zm\""),
    ("no tests found", "没有找到测试"),
    ("name test functions test_..., such as fn test_add():", "测试函数以 test_ 开头，例如 fn test_add():"),
    ("test function % must take no parameters and return nothing, such as fn %():", "测试函数 {0} 不能有参数，也不能有返回值，例如 fn {1}():"),
    ("% test(s) failed", "{0} 个测试失败"),
    ("cannot start the test program: %", "无法启动测试程序：{0}"),
    ("program failed: %", "程序运行失败：{0}"),
    ("symlink source is not supported: %", "不支持符号链接的源码：{0}"),
    ("% requires % borrowed string argument(s)", "{0} 需要 {1} 个借用的字符串参数"),
    ("%: already exists", "{0}：已经存在"),
    ("project name must be an identifier", "项目名必须是合法的标识符"),
    ("project name must be UTF-8", "项目名必须是 UTF-8"),
    ("cannot start zam: %", "无法启动 zam：{0}"),
    ("worker panicked", "构建线程意外退出"),
    ("output has no parent directory", "输出路径没有上级目录"),
    ("path-independent caching failed", "与路径无关的缓存失败"),
    ("native cache entry was not produced", "没有生成原生缓存条目"),
    ("missing native cache checksum: %", "原生缓存缺少校验和：{0}"),

    // ---- zam.toml、依赖与包索引 ----
    ("%: invalid zam.toml: %", "{0}：zam.toml 写法不对：{1}"),
    ("%: invalid zam.lock: %", "{0}：zam.lock 写法不对：{1}"),
    ("missing [project]", "缺少 [project]"),
    ("missing string project.entry", "缺少字符串 project.entry"),
    ("missing string project.modules", "缺少字符串 project.modules"),
    ("missing string project.name", "缺少字符串 project.name"),
    ("project.name must be an identifier", "project.name 必须是合法的标识符"),
    ("project.% must be a string", "project.{0} 必须是字符串"),
    ("unknown project setting", "未知的项目设置"),
    ("project paths must be nonempty relative paths without '..'", "项目路径必须是非空的相对路径，并且不含 '..'"),
    ("zam.toml accepts only [project], [dependencies], [native] and [app]", "zam.toml 只接受 [project]、[dependencies]、[native] 和 [app]"),
    ("[app] must be a table", "[app] 必须是一张表"),
    ("unknown app setting %", "未知的 app 设置 {0}"),
    ("[app] accepts console and icon", "[app] 只接受 console 和 icon"),
    ("app.console must be true or false", "app.console 必须是 true 或 false"),
    ("app.icon must be a string", "app.icon 必须是字符串"),
    ("icon % must be a Windows .ico file; convert other images with an image editor or a converter", "图标 {0} 必须是 Windows 的 .ico 文件；其他格式的图片请用图片编辑器或转换工具转成 .ico"),
    ("cannot read the icon %", "读不了图标 {0}"),
    ("unknown native setting %", "未知的 native 设置 {0}"),
    ("[native] accepts sources, include, libraries and library_paths", "[native] 只接受 sources、include、libraries 和 library_paths"),
    ("native.% must be a list of strings", "native.{0} 必须是字符串列表"),
    ("native source % must be a C, C++ or Objective-C file: .c, .cpp, .cc, .cxx or .m", "native 源文件 {0} 必须是 C、C++ 或 Objective-C 文件：.c、.cpp、.cc、.cxx 或 .m"),
    ("native source %: zam compiles .c, .cpp, .cc, .cxx and .m files", "native 源文件 {0}：zam 只编译 .c、.cpp、.cc、.cxx 和 .m 文件"),
    ("Objective-C sources compile with clang on macOS, not with MSVC", "Objective-C 源文件要在 macOS 上用 clang 编译，MSVC 编译不了"),
    ("invalid library name %", "库名 {0} 不合法"),
    ("write the bare name, such as \"sqlite3\" for libsqlite3 or sqlite3.lib", "只写库的名字，例如 libsqlite3 或 sqlite3.lib 写成 \"sqlite3\""),
    ("invalid dependency name %", "依赖名 {0} 不合法"),
    ("dependency % accepts only git, rev, path and version", "依赖 {0} 只接受 git、rev、path 和 version"),
    ("dependency % needs exactly one of version, git (with an optional rev) or path", "依赖 {0} 要在 version、git（可加 rev）和 path 中选且只选一种"),
    ("dependencies.% must be a string", "dependencies.{0} 必须是字符串"),
    ("dependency % already exists in zam.toml", "zam.toml 里已经有依赖 {0} 了"),
    ("dependency % is not in zam.toml", "zam.toml 里没有依赖 {0}"),
    ("dependency % is required from two different sources", "依赖 {0} 被要求从两个不同的来源获取"),
    ("use the same version, git and rev, or path everywhere", "各处使用相同的 version、git 与 rev，或相同的 path"),
    ("dependency % points to a package named %", "依赖 {0} 指向的包名叫 {1}"),
    ("use the same name", "两边用同一个名字"),
    ("dependency %: %", "依赖 {0}：{1}"),
    ("a version without version", "某个版本条目缺少 version"),
    ("add the public repository as the origin remote before publishing", "发布前先把公开仓库添加为 origin"),
    ("publish a package from a git repository; run git init and commit it first", "包要发布自 git 仓库：先执行 git init 并提交"),
    ("add version = \"%\" under [project] in zam.toml before publishing", "发布前在 zam.toml 的 [project] 下加上 version = \"{0}\""),
    ("dependency versions did not settle", "依赖版本无法确定下来"),
    ("pin the packages that keep changing with \"=1.2.3\"", "用 \"=1.2.3\" 把一直在变的包固定下来"),
    ("dependency %: directory % not found (a path dependency inside a git package must stay inside that repository)", "依赖 {0}：找不到目录 {1}（git 包里的路径依赖必须在同一个仓库里）"),
    ("dependency %: % has no zam.toml at %", "依赖 {0}：{1} 在 {2} 没有 zam.toml"),
    ("locked entries carry a version or a rev", "锁定的条目要带 version 或 rev"),
    ("zam.lock: invalid commit % for %", "zam.lock：{1} 的提交 {0} 不合法"),
    ("%: package entry without %", "{0}：包条目缺少 {1}"),
    ("the package index lists % %, but its zam.toml at that commit says version %", "包索引里写的是 {0} {1}，但那个提交里的 zam.toml 写的版本是 {2}"),
    ("report it to the package author", "请告诉包的作者"),
    ("package index entry %: %", "包索引条目 {0}：{1}"),
    ("unknown key %", "未知的键 {0}"),
    ("unknown version key %", "未知的版本键 {0}"),
    ("version % is listed twice", "版本 {0} 列了两次"),
    ("version % needs a 40-character commit", "版本 {0} 需要 40 个字符的提交号"),
    ("yanked must be true or false", "yanked 只能是 true 或 false"),
    ("missing repository", "缺少 repository"),
    ("name must be %", "name 必须是 {0}"),
    ("each [[versions]] must be a table", "每个 [[versions]] 都必须是表"),
    ("% (yanked)", "{0}（已撤回）"),
    ("corrupt cache entry %", "缓存条目 {0} 已损坏"),
    ("cannot unpack a list into the arguments of %, because its length is only known at run time", "不能用 * 把列表拆成 {0} 的实参：列表有几项，运行时才知道"),
    ("pass the items one by one, such as %", "把各项一个个传进去，例如 {0}"),
    ("cannot unpack a dict into the arguments of %", "不能用 ** 把字典拆成 {0} 的实参"),
    ("pass each one by name, such as %", "每个实参按名字传，例如 {0}"),
    ("append adds one item", "append 一次加一项"),
    ("write extend(%) to add every item of a list", "要把列表的每一项都加进去，写 extend({0})"),
    ("% takes the list itself", "{0} 直接接收列表"),
    ("write %(%)", "写成 {0}({1})"),
    ("zip(*%) needs a fixed number of rows", "zip(*{0}) 要求行数固定"),
    ("to turn rows into columns, write %", "要把行变成列，写 {0}"),
    ("let cannot take the rest of a list with *%", "let 不能用 *{0} 接住列表剩下的部分"),
    ("write let % = xs[0] and let % = xs[1:]", "写 let {0} = xs[0] 和 let {1} = xs[1:]"),
    ("* unpacks a list only in print(...), [...] and {...}", "* 只能在 print(...)、[...] 和 {...} 里把列表拆开"),
    ("** unpacks a dict, such as {**a, \"k\": 1}", "** 拆开的是字典，例如 {**a, \"k\": 1}"),
    ("a { } literal is a dict or a set, not both", "{ } 字面量要么是字典，要么是集合，不能混着写"),
    ("a dict takes ** and k: v, a set takes * and values", "字典里写 ** 和 k: v，集合里写 * 和值"),
    ("cannot unpack % into %", "无法把 {0} 解压到 {1}"),
    ("the embedded % archive is corrupt", "内置的 {0} 压缩包已损坏"),
    ("native source %: %", "native 源文件 {0}：{1}"),
    ("non-UTF-8 path", "路径不是 UTF-8"),
    ("a path dependency takes no rev", "路径依赖不需要 rev"),
    ("git dependencies need git on PATH: %", "git 依赖需要 PATH 里有 git：{0}"),
    ("git % failed: %", "git {0} 失败：{1}"),
    ("cannot find rev % in %", "在 {1} 里找不到 rev {0}"),
    ("cannot find the line for % under [dependencies]", "在 [dependencies] 下找不到 {0} 那一行"),
    ("remove it from zam.toml by hand", "请手动从 zam.toml 里删掉它"),
    ("package % has no versions to install yet", "包 {0} 还没有可以安装的版本"),
    ("package % is not in the package index %", "包索引 {1} 里没有包 {0}"),
    ("look for it with zam search, or add it from git with zam add % <url>", "用 zam search 搜索，或用 zam add {0} <url> 从 git 添加"),
    ("no version of % satisfies every requirement: %", "{0} 没有能满足所有要求的版本：{1}"),
    ("available versions: %", "可用的版本：{0}"),
    ("cannot read the package index %: %", "无法读取包索引 {0}：{1}"),
    ("invalid version %", "版本号 {0} 不合法"),
    ("write three numbers such as 1.2.0", "写成三个数字，例如 1.2.0"),
    ("invalid version requirement %", "版本要求 {0} 不合法"),
    ("% requires % %", "{0} 要求 {1} {2}"),
    ("zam.toml must be at the root of its git repository to publish it", "zam.toml 必须在 git 仓库的根目录才能发布"),
    ("tag the version first: git tag %", "先给这个版本打标签：git tag {0}"),
    ("push the tag first: git push origin %", "先推送标签：git push origin {0}"),

    // ---- 字符串插值的格式说明 ----
    (
        "only an f64 takes decimals in a format, such as {x:.2f}; drop the precision for other values",
        "只有 f64 能在格式里写小数位，例如 {x:.2f}；其他类型不要写精度",
    ),
    (
        "write the number of decimals after the dot, such as {x:.2f} for two decimals",
        "点后面要写小数位数，例如 {x:.2f} 表示两位小数",
    ),
    // 句子里的 `%` 是字面的百分号格式，但匹配时也当占位符，所以译文里同样用 {n} 接住它。
    (
        "unsupported format type %; use d, x, X, o or b for integers, f, e, g or % for f64, or s for strings",
        "不支持的格式类型 {0}；整数用 d、x、X、o 或 b，f64 用 f、e、g 或 {1}，字符串用 s",
    ),
    (
        "{x:.%} means % significant digits in Python; write {x:.%f} for % decimals or {x:.%g} for % significant digits",
        "{x:.{0}} 在 Python 里表示 {1} 位有效数字；要 {3} 位小数写 {x:.{2}f}，要 {5} 位有效数字写 {x:.{4}g}",
    ),
    (
        "the format type % needs an integer; use f, e, g or % for an f64, or convert it with int(x)",
        "格式类型 {0} 要用在整数上；f64 用 f、e、g 或 {1}，或者先用 int(x) 转成整数",
    ),
    (
        "the format type s needs a string; use f, e, g or % for an f64",
        "格式类型 s 要用在字符串上；f64 用 f、e、g 或 {0}",
    ),
    (
        "the format type % needs an f64; convert the integer with f64(n) first",
        "格式类型 {0} 要用在 f64 上；先用 f64(n) 把整数转成小数",
    ),
    (
        "the format type s needs a string; use d, x, o or b for an integer",
        "格式类型 s 要用在字符串上；整数用 d、x、o 或 b",
    ),
    (
        "use _ to group hexadecimal, octal or binary digits, such as {n:_x}",
        "十六进制、八进制、二进制的数字用 _ 分组，例如 {n:_x}",
    ),
    (
        "# adds a 0x, 0o or 0b prefix, so it needs x, X, o or b, such as {n:#x}",
        "# 会加上 0x、0o 或 0b 前缀，所以要和 x、X、o 或 b 一起用，例如 {n:#x}",
    ),
    (
        "Python shows a bool as 1 or 0 when it has a format; write str(x) around it to align True or False, such as {str(x):>5}",
        "Python 里给布尔值写格式会显示成 1 或 0；要对齐 True 或 False，在外面套上 str(x)，例如 {str(x):>5}",
    ),
    (
        "the format type % needs a number; drop it for this value",
        "格式类型 {0} 要用在数字上；这个值不要写它",
    ),
    (
        "the format type s needs a string; drop it for this value",
        "格式类型 s 要用在字符串上；这个值不要写它",
    ),
    (
        "signs, # and thousands separators need a number; keep only the alignment and width for this value",
        "符号、# 和千位分隔只能用在数字上；这个值只写对齐和宽度",
    ),
    (
        "format precision % is too large; an f64 has at most 17 digits",
        "格式的小数位数 {0} 太大；f64 最多 17 位",
    ),
    ("format precision % is too large", "格式的小数位数 {0} 太大"),
    ("format width % is too large", "格式的宽度 {0} 太大"),
    (
        "format width % is too large; the limit is 1024",
        "格式的宽度 {0} 太大；上限是 1024",
    ),
    (
        "unsupported format %; write a width such as {x:5}, an alignment such as {x:>5}, or decimals such as {x:.2f}",
        "不支持的格式 {0}；宽度写 {x:5}，对齐写 {x:>5}，小数位写 {x:.2f}",
    ),

    (
        "unsupported format fill %; the fill must be an ASCII character",
        "不支持的填充字符 {0}；填充只能是 ASCII 字符",
    ),

    // ---- 命令行 ----
    ("nothing in the docs matches \"%\"", "手册里没有“{0}”"),
    ("topics: %", "主题有：{0}"),
    ("unknown diagnostic code %", "没有错误码 {0}"),
    ("known codes: %", "有这些：{0}"),
    ("%: no such file or folder", "{0}：没有这个文件或文件夹"),
    ("zam docs % prints the reference", "想看手册就写 zam docs {0}"),
    ("usage: zam new <directory> [--template ai]", "用法：zam new <目录> [--template ai]"),
    ("usage: only zam run accepts program arguments after --", "用法：只有 zam run 能在 -- 后面接程序参数"),
    ("usage: --json may be specified once", "用法：--json 只能写一次"),
    ("usage: --icon needs the path of a .ico file", "用法：--icon 后面要写 .ico 文件的路径"),
    ("usage: --noconsole and --icon work with zam build and zam run", "用法：--noconsole 和 --icon 只能和 zam build、zam run 一起用"),
    ("% not found; install the Windows SDK (part of Visual Studio Build Tools) to set an icon", "找不到 {0}；设置图标要装 Windows SDK（Visual Studio Build Tools 的一部分）"),
    ("cannot run %: %", "无法运行 {0}：{1}"),
    ("windres not found; install MinGW binutils (or llvm-mingw) to set an icon", "找不到 windres；设置图标要装 MinGW 的 binutils（或 llvm-mingw）"),
    ("compiling the icon failed:%", "编译图标失败：{0}"),
    ("--json is only supported by check and build", "只有 check 和 build 支持 --json"),
    ("usage: zam <check|build|run|test|fmt|new|add|remove|update|search|publish> [project|file]", "用法：zam <check|build|run|test|fmt|new|add|remove|update|search|publish> [项目|文件]"),
    ("usage: zam <check|build|run|test|fmt|new|add|remove|update|search|publish|doc|docs> [project|file]", "用法：zam <check|build|run|test|fmt|new|add|remove|update|search|publish|doc|docs> [项目|文件]"),
    ("usage: zam <check|build|run|test|fmt|new|add|remove|update|search|publish|doc|docs> [project|file] [--template ai]", "用法：zam <check|build|run|test|fmt|new|add|remove|update|search|publish|doc|docs> [项目|文件] [--template ai]"),

    // ---- C 工具链 ----
    ("install MSVC C++ build tools for native builds", "构建原生程序需要安装 MSVC C++ 生成工具"),
    ("C compiler unavailable: %", "找不到 C 编译器：{0}"),
    ("MSVC % not found", "找不到 MSVC 的 {0}"),
    ("C compiler version query failed", "查询 C 编译器版本失败"),
    ("MSVC discovery failed: %", "查找 MSVC 失败：{0}"),
    ("MSVC setup failed: %", "MSVC 环境准备失败：{0}"),
    ("MSVC setup failed:\n%", "MSVC 环境准备失败：\n{0}"),
    ("MSVC setup produced no INCLUDE", "MSVC 环境准备后没有 INCLUDE 路径"),
    ("MSVC setup unavailable: %", "MSVC 环境不可用：{0}"),
    ("MSVC version query failed: %", "查询 MSVC 版本失败：{0}"),
    ("MSVC version query failed:\n%", "查询 MSVC 版本失败：\n{0}"),
    ("MSVC default version unavailable: %", "无法确定 MSVC 的默认版本：{0}"),
    ("invalid MSVC default version", "MSVC 的默认版本不合法"),
    ("missing ProgramFiles(x86)", "缺少环境变量 ProgramFiles(x86)"),
    ("unsupported MSVC setup path", "MSVC 的环境准备路径不受支持"),
    ("unsupported native cache path", "原生缓存路径不受支持"),

    // ---- main.rs 里补充的 Python 习惯提示 ----
    ("an optional value is written Option.None, or use a default value", "可选值写成 Option.None，或者用一个默认值"),
    ("methods take the value as a normal parameter, such as fn area(p: &Point)", "方法把值当作普通参数接收，例如 fn area(p: &Point)"),
    ("use .push(v) to add to the end", "用 .push(v) 加到末尾"),

    // ---- 建议（help） ----
    (
        "in an f-string, {value} inserts a value, {{ and }} are literal braces, and a format goes after a colon, such as {x:.2f} or {x:>5}",
        "在 f 字符串里，{value} 插入一个值，{{ 和 }} 是花括号本身，冒号后面可以写格式，例如 {x:.2f} 或 {x:>5}",
    ),
    ("check the spelling", "检查拼写"),
    (
        "your own modules are .zm files next to this one, and the standard library has %",
        "你自己的模块是旁边的 .zm 文件，标准库有 {0}",
    ),
    ("standard library modules need no `use`, and their full name starts with std/", "标准库模块不用写 `use`，它们的全名以 std/ 开头"),
    ("a variable with the name of a standard library module hides the module in its whole function, so give the variable another name", "变量和标准库模块同名时，整个函数里这个名字都指变量，给变量换个名字"),
    ("index a list, array or map", "对列表、数组或字典取下标"),
    ("slice a string instead", "字符串请改用切片"),
    ("remove or replace the unsupported character", "删掉或替换这个不支持的字符"),
    ("use a supported escape such as `\\n`, `\\t`, `\\\"`, `\\\\`, `\\0`, or `\\x41`", "使用支持的转义，例如 `\\n`、`\\t`、`\\\"`、`\\\\`、`\\0` 或 `\\x41`"),
    ("loop over the indexes and assign b[i] = value", "按下标循环，写 b[i] = value"),
    ("keep references in call arguments", "借用只放在调用参数里"),
    ("store or return an owned value", "存放或返回有所有权的值"),
    ("match the borrow type to the parameter declaration", "让借用类型与参数声明一致"),
    ("declare the variable with `let mut` to change it", "要改这个变量，就用 `let mut` 声明"),
    ("check the field name against the struct declaration", "对照结构体的声明检查字段名"),
    ("pass `&value` for a shared borrow or `&mut value` for an exclusive borrow", "共享借用传 `&value`，独占借用传 `&mut value`"),
    ("avoid overlapping moves or exclusive borrows in the same call", "同一次调用里不要同时移走和独占借用同一个值"),
    ("return a string on every path or change the function result type", "每条路径都返回字符串，或修改函数的返回类型"),
    ("add an arm for each missing variant or a final `_:` arm, and remove arms after `_`", "给每个缺少的变体加一个分支，或在最后加 `_:` 分支，并删掉 `_` 之后的分支"),
    ("handle the call with `?` or a `catch` block", "用 `?` 或 `catch` 块处理这个调用"),
    ("`?` passes the error to the caller, so the function must declare the same error type; otherwise handle it with `catch`", "`?` 会把错误交给调用者，所以函数要声明同样的错误类型；否则就用 `catch` 就地处理"),
    ("use a string, a struct or an enum as the error type, such as `T!string` or `T!ParseError`", "错误类型用字符串、结构体或枚举，例如 `T!string` 或 `T!ParseError`"),
    ("use an f64 literal no larger than 1.7976931348623157e308", "f64 字面量不能大于 1.7976931348623157e308"),
    ("use a literal that fits in `i64` (max 9223372036854775807)", "使用 `i64` 范围内的字面量（最大 9223372036854775807）"),
    ("check the input range before arithmetic or division", "运算或除法之前先检查输入的范围"),
    ("ensure the index is within the declared array length", "确保下标不超过数组声明的长度"),
    ("fixed arrays are written [T; N] with a length from 1 to 1024 and declared as local values", "定长数组写成 [T; N]，长度 1–1024，并且只能声明为局部值"),
    ("fixed arrays are written [T; N] with a length from 1 to 1024 and declared as local values, and [T] is a growable list", "定长数组写成 [T; N]、长度 1–1024 且只能声明为局部值；需要可增长的列表请用 [T]"),
    ("use [T] for a growable list", "需要可增长的列表请用 [T]"),
    ("a match subject is an enum, i64, f64, bool or string", "match 的目标可以是枚举、i64、f64、bool 或 string"),
    ("give each arm a literal pattern such as `1:`, `\"go\":` or a variant name", "每个分支写一个字面量模式，例如 `1:`、`\"go\":` 或变体名"),
    ("declare tests as fn test_name(): or fn test_name() -> !string: with no parameters", "测试写成 fn test_name(): 或 fn test_name() -> !string:，不带参数"),
    ("match the function type: the same parameter count and types, and no !E", "与函数类型保持一致：参数个数和类型相同，并且没有 !E"),
    ("rename the parameter", "给参数改个名字"),
    ("Zamak does not allow shadowing", "Zamak 不允许遮蔽同名变量"),
    ("keep fn(...): on one line, or declare a named fn and pass its name", "把 fn(...): 写在一行里，或者声明一个具名 fn 再传它的名字"),
    ("write the type arguments in an annotation, such as let x: Option[i64] = Option.None", "在标注里写出类型实参，例如 let x: Option[i64] = Option.None"),
    ("match the expression type to the declared type", "让表达式的类型与声明的类型一致"),
    ("drop the let and call the function as a statement", "去掉 let，把调用单独写成一行"),
    ("check the name, declaration, and module import", "检查名字、声明和模块导入"),
    ("check the matching `use` import", "检查对应的 `use` 导入"),
    ("add it if missing or disambiguate modules with the same alias", "缺了就补上，同一别名指向多个模块时请区分开"),
    ("remove or rename the duplicate declaration", "删掉或改名重复的声明"),
    ("declare the fn at the top level of the module", "把 fn 声明在模块顶层"),
    ("a fn inside a function cannot be generic, fail, call itself or be reassigned yet", "函数里的 fn 暂时不能是泛型、不能失败、不能调用自己、不能重新赋值"),
    ("remove the ? or catch", "去掉 ? 或 catch"),
    ("only calls whose function type has !E can fail", "只有函数类型带 !E 的调用才会失败"),
    ("end every path of the fn body with a value or a return statement", "fn 函数体的每条路径都以一个值或 return 语句结尾"),
    ("declare the binding with `let mut` before assigning it", "赋值前先用 `let mut` 声明"),
    ("extern fn takes i64, f64, bool or &string and returns nothing, i64, f64, bool or string", "extern fn 只接受 i64、f64、bool 或 &string，只能不返回或返回 i64、f64、bool、string"),
    ("convert other data in a small C function listed in [native] sources", "其他数据请在 [native] sources 里写个小 C 函数转换"),
    ("write extern fn name(params) -> T on one line, with no body, type parameters or error type", "extern fn name(params) -> T 写在一行里，不要函数体、类型参数或错误类型"),
    ("use a construct listed as supported in `zam --help` or the tutorial", "改用 `zam --help` 或教程里列出的写法"),
    ("end the line with `:` instead of `{`, indent the block by 4 spaces, and delete the closing `}`", "行尾用 `:` 代替 `{`，代码块缩进 4 个空格，删掉结尾的 `}`"),
    ("run `zam fmt` to replace the tabs with spaces", "运行 `zam fmt` 把制表符换成空格"),
    ("restore the indentation: indent every block 4 spaces under the line that ends with `:`", "恢复缩进：每个代码块比以 `:` 结尾的那一行多缩进 4 个空格"),
    ("indent the lines of a block 4 spaces deeper than the line ending with `:`, and line up lines of the same block", "代码块比以 `:` 结尾的那一行多缩进 4 个空格，同一代码块的各行对齐"),
    ("write `elif condition:` instead of `else if condition:`", "写 `elif condition:`，不是 `else if condition:`"),
    ("logical operators are words: write `a and b`, `a or b`, `not a`", "逻辑运算符用单词：`a and b`、`a or b`、`not a`"),
    ("add the matching closing bracket", "补上配对的右括号"),
    ("compare with `==`, for example `score == 60`", "比较用 `==`，例如 `score == 60`"),
    ("a single `=` only assigns", "单个 `=` 只用来赋值"),
    ("repair the reported token or delimiter, then run `zam check` again", "修好标出的记号或括号，再运行一次 `zam check`"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn captures_follow_the_pattern() {
        assert_eq!(
            capture("unknown variable %", "unknown variable x"),
            Some(vec!["x"])
        );
        assert_eq!(capture("a % b %", "a 1 b 2"), Some(vec!["1", "2"]));
        assert_eq!(
            capture("missing main function", "missing main function"),
            Some(vec![])
        );
        assert_eq!(
            capture("missing main function", "missing main function!"),
            None
        );
        assert_eq!(capture("unknown variable %", "unknown variable "), None);
    }

    #[test]
    fn messages_and_their_parts_translate() {
        assert_eq!(translate("use after move: name"), "使用已移走的值：name");
        // 最具体的句式优先。
        assert_eq!(
            translate("use after move: s (the fn show uses it)"),
            "使用已移走的值：s（fn show 用到了它）"
        );
        // 占位里的句子也翻译。
        assert_eq!(
            translate("expected ':' at the end of the if line, found the end of the file"),
            "if 这一行末尾应该是 ':'，却是文件结尾"
        );
        // 整句没有，就按 “; ” 拆开。
        assert_eq!(
            translate("type mismatch: x is f64 but i64 is expected; convert with i64(x)"),
            "类型不匹配：x 是 f64，这里需要 i64；用 i64(x) 转换"
        );
        // 不认识的部分保留英文。
        assert_eq!(
            translate("something new; use .push(v) to add to the end"),
            "something new；用 .push(v) 加到末尾"
        );
        // 模块前缀保留。
        assert_eq!(
            translate("geo: unknown function area"),
            "geo：未知的函数 area"
        );
        // 类型写法里方括号中的分号不是句子分隔符，不能变成全角分号。
        assert_eq!(
            translate(
                "fixed arrays are written [T; N] with a length from 1 to 1024 and declared as local values, and [T] is a growable list"
            ),
            "定长数组写成 [T; N]、长度 1–1024 且只能声明为局部值；需要可增长的列表请用 [T]"
        );
        assert_eq!(
            translate("only [i64; N] arrays are supported"),
            "只支持 [i64; N] 数组"
        );
    }

    #[test]
    fn table_has_no_duplicate_patterns() {
        let mut seen = std::collections::HashSet::new();
        let duplicates: Vec<_> = TABLE
            .iter()
            .filter(|(en, _)| !seen.insert(*en))
            .map(|(en, _)| *en)
            .collect();
        assert!(duplicates.is_empty(), "{duplicates:?}");
    }

    #[test]
    fn placeholders_line_up() {
        for (en, zh) in TABLE {
            let count = en.matches('%').count();
            for index in 0..count {
                assert!(
                    zh.contains(&format!("{{{index}}}")),
                    "{en} → {zh}: missing {{{index}}}"
                );
            }
            assert!(
                !zh.contains(&format!("{{{count}}}")),
                "{en} → {zh}: extra {{{count}}}"
            );
        }
    }

    /// 只在本地跑的覆盖率体检：把编译器里所有报错句子抽出来，逐句过一遍 `translate`，
    /// 列出还没翻译的。句式表靠手工维护，漏掉一条中文用户就会看到英文句子。
    ///
    /// 抽法：编译器与项目层的报错都是 `format!` 出来的英文句子，参数是名字/类型/数量，
    /// 句式表里用 `%` 占位。这里把 `{名字}`、`{:?}` 之类的插值换成 `x`，再按句子比较；
    /// 表里已有的句式用 `%` 通配匹配，所以只要句子骨架在表里就算覆盖。
    ///
    /// 内部断言用的句子（`unreachable`、`expected T`、`debug_assert` 之类）不算用户可见的
    /// 报错，列在 `INTERNAL` 里跳过；确实只在内部用的句子也在这里说明理由。
    #[test]
    fn every_error_sentence_is_translated() {
        let mut missing = Vec::new();
        for source in [
            include_str!("compiler.rs"),
            include_str!("compiler_spec.rs"),
            include_str!("desugar.rs"),
            include_str!("collections.rs"),
            include_str!("strings.rs"),
            include_str!("math.rs"),
            include_str!("project.rs"),
            include_str!("package.rs"),
            include_str!("registry.rs"),
            include_str!("native.rs"),
            include_str!("main.rs"),
        ] {
            for sentence in error_sentences(source) {
                if INTERNAL.iter().any(|(text, _)| *text == sentence) {
                    continue;
                }
                if !is_translated(&sentence) {
                    missing.push(sentence);
                }
            }
        }
        missing.sort_unstable();
        missing.dedup();
        assert!(
            missing.is_empty(),
            "{} 条报错句子还没有中文（见 zh.rs 的 TABLE）：\n{}",
            missing.len(),
            missing.join("\n")
        );
    }

    /// 一句英文报错的骨架是否已由 TABLE 覆盖（不要求整句对得上，按句子里每段分别看）。
    fn is_translated(sentence: &str) -> bool {
        // 先整句匹配；`[i64; N]` 这类类型名里的分号不是句子分隔符，整句对不上时才拆。
        whole(sentence).is_some()
            || sentence.split("; ").all(|part| {
                whole(part).is_some()
                    // `translate` 还会剥掉 `模块: ` 前缀后翻译后半句。
                    || part.split_once(": ").is_some_and(|(head, tail)| {
                        is_prefix(head) && whole(tail).is_some()
                    })
                    // 只有名字/类型/数字的片段（`x`、`%d`、`i64`）没什么可翻的。
                    || part.split_whitespace().count() <= 1
            })
    }

    /// 从 Rust 源码里抽出用户能看到的报错句子：只取返回错误的位置（`Err(...)`、`ok_or*`、
    /// `map_err`、`fail`）上的字符串字面量。C 运行时字符串、帮助文字、进度输出、测试代码都
    /// 不在范围里。
    fn error_sentences(source: &str) -> Vec<String> {
        const SITES: &[&str] = &["Err(", "ok_or", "map_err", "fail ", "push(format!"];
        let mut found = Vec::new();
        let mut in_tests = false;
        let lines: Vec<&str> = source.lines().collect();
        let mut index = 0;
        while index < lines.len() {
            let line = lines[index];
            let trimmed = line.trim_start();
            // `#[cfg(test)] mod tests` 之后的都是测试代码，里面的字符串不是用户能看到的。
            if trimmed.starts_with("mod tests") || trimmed.contains("mod tests {") {
                in_tests = true;
            }
            index += 1;
            if in_tests || trimmed.starts_with("//") {
                continue;
            }
            // `format!(` 跨行时，把后面独占一行的字面量拼回同一句。
            let mut text = line.to_owned();
            let site = SITES.iter().any(|site| line.contains(site));
            if site {
                let mut next = index;
                while next < lines.len() {
                    let candidate = lines[next].trim();
                    let literal = candidate.strip_suffix(')').unwrap_or(candidate);
                    if let Some(inner) = literal
                        .strip_prefix('"')
                        .and_then(|rest| rest.strip_suffix('"'))
                    {
                        text.push_str(inner);
                        index = next + 1;
                        next += 1;
                        if candidate.ends_with(')') {
                            break;
                        }
                    } else {
                        break;
                    }
                }
            } else {
                continue;
            }
            for literal in string_literals(&text) {
                let skeleton = placeholders(&literal);
                if !looks_like_error_sentence(&skeleton) {
                    continue;
                }
                found.push(skeleton);
            }
        }
        found
    }

    /// 像一句给用户看的英文报错：以字母开头、至少两个词，并且不是 C 代码片段或注释行。
    fn looks_like_error_sentence(skeleton: &str) -> bool {
        let words: Vec<&str> = skeleton.split_whitespace().collect();
        if words.len() < 2 {
            return false;
        }
        if !words[0]
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic())
        {
            return false;
        }
        // C 片段（`x *cx;`、`x cx;`）、声明片段（`byte_len returns i64` 这类没有空格的类型名
        // 其实是真实报错，保留）与行首注释都不算。
        const NOT_A_SENTENCE: &[&str] = &[
            "x *cx;",
            "x cx;",
            "x: x",
            "line x, column x: x: x",
            "or true",
            "match arm",
            "nested x",
            "unterminated x",
            "note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace",
        ];
        !NOT_A_SENTENCE.contains(&skeleton)
    }

    /// 一行里的所有 `"..."` 字面量（`\n` 换成空格，`\"` 还原成引号）。
    fn string_literals(line: &str) -> Vec<String> {
        let mut out = Vec::new();
        let mut rest = line;
        while let Some(start) = rest.find('"') {
            let after = &rest[start + 1..];
            // 找结尾的引号，跳过被转义的 `\"`。
            let mut end = None;
            let mut escaped = false;
            for (index, c) in after.char_indices() {
                if escaped {
                    escaped = false;
                    continue;
                }
                match c {
                    '\\' => escaped = true,
                    '"' => {
                        end = Some(index);
                        break;
                    }
                    _ => {}
                }
            }
            let Some(end) = end else { break };
            out.push(after[..end].replace("\\n", " ").replace("\\\"", "\""));
            rest = &after[end + 1..];
        }
        out
    }

    /// `line {line}, column {column}: foo {a:?}` → `line x, column x: foo x`。
    /// 源码里写的是转义后的 `{{}}`，展开成 `{}` 后保留不动——它是报错里原样显示的花括号
    /// （例如 “empty {} in string literal”），不是插值。
    fn placeholders(text: &str) -> String {
        let mut out = String::new();
        let mut chars = text.chars().peekable();
        while let Some(c) = chars.next() {
            if c == '{' {
                if chars.peek() == Some(&'{') {
                    // 源码里的 `{{` 是转义，显示出来就是一个 `{`；紧跟的 `}}` 同理。
                    chars.next();
                    if chars.peek() == Some(&'}') {
                        chars.next();
                    }
                    out.push('{');
                    continue;
                }
                let mut inner = String::new();
                let mut closed = false;
                while let Some(&next) = chars.peek() {
                    chars.next();
                    if next == '}' {
                        closed = true;
                        break;
                    }
                    inner.push(next);
                }
                // `{名字}`、`{:?}` 是 Rust 插值，换成 `x`；`{}` 是报错里原样显示的花括号
                // （“empty {} in string literal”），保留成 `{}`。
                if closed && !inner.is_empty() {
                    out.push('x');
                } else if closed {
                    out.push_str("{}");
                } else {
                    out.push('{');
                    out.push_str(&inner);
                }
            } else if c == '}' && chars.peek() == Some(&'}') {
                chars.next();
                out.push('}');
            } else {
                out.push(c);
            }
        }
        out
    }

    /// 内部断言或调试用、不会显示给用户的句子。
    static INTERNAL: &[(&str, &str)] = &[
        (
            "type mismatch: update takes a dict; write d.update(x), or d[\"name\"] = value",
            "花括号是字典字面量，不是占位符；译文在 TABLE 里",
        ),
        ("not reached", "match 分支的内部兜底"),
        ("unknown type ", "Parser::ty 用来认出这条报错的开头"),
        ("expected an array or list", "生成器的内部断言"),
        (
            "invalid base",
            "折叠常量时的内部断言（用户看到的是带部分的版本）",
        ),
    ];
}
