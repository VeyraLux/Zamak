//! Python 里有、Zamak 写法不同的名字。报错用它直接给出改法，中文翻译写在同一行，
//! 所以加一条就两种语言都有。
//!
//! 句子接在“找不到 …”后面，写成能照抄的 Zamak 代码；不要含 `; `（`zh.rs` 按它拆句）和 `%`。

type Entry = (&'static [&'static str], &'static str, &'static str);

/// Zamak 没有的 Python 模块：该用什么。
const MODULES: &[Entry] = &[
    (
        &["os"],
        "use fs for files, path for paths and env for the environment, such as fs.list(dir)?, path.join(a, b) and env.var(\"HOME\")?",
        "文件用 fs，路径用 path，环境变量用 env，例如 fs.list(dir)?、path.join(a, b)、env.var(\"HOME\")?",
    ),
    (
        &["sys"],
        "use env.args() for the arguments, env.exit(1) to stop, io.read_all() for the input and io.eprintln(text) for the error output",
        "命令行参数用 env.args()，退出用 env.exit(1)，读标准输入用 io.read_all()，写错误输出用 io.eprintln(text)",
    ),
    (
        &["pathlib", "shutil", "glob", "tempfile"],
        "use fs and path, such as fs.read(file)?, fs.list(dir)?, path.join(a, b) and path.suffix(file)",
        "用 fs 和 path，例如 fs.read(file)?、fs.list(dir)?、path.join(a, b)、path.suffix(file)",
    ),
    (
        &["subprocess"],
        "use process, such as process.run([\"git\", \"status\"])?",
        "用 process，例如 process.run([\"git\", \"status\"])?",
    ),
    (
        &["argparse", "getopt", "optparse", "click"],
        "use cli: declare a struct with one field per option and call cli.parse_or_exit(env.args())",
        "用 cli：声明一个结构体，每个选项一个字段，再调用 cli.parse_or_exit(env.args())",
    ),
    (
        &["urllib", "requests", "httpx", "aiohttp", "flask"],
        "use http, such as http.get(url)?",
        "用 http，例如 http.get(url)?",
    ),
    (
        &["socket", "ssl", "socketserver"],
        "use net, such as net.connect(host, 443)? and conn.start_tls(host)?",
        "用 net，例如 net.connect(host, 443)? 和 conn.start_tls(host)?",
    ),
    (
        &["sqlite3"],
        "use sqlite, such as sqlite.connect(\"app.db\")?",
        "用 sqlite，例如 sqlite.connect(\"app.db\")?",
    ),
    (
        &["threading", "queue", "multiprocessing", "concurrent", "asyncio"],
        "use thread: thread.spawn(work, x) runs a function on a new thread and .join()? waits for its result",
        "用 thread：thread.spawn(work, x) 在新线程里运行函数，.join()? 等它的结果",
    ),
    (
        &["tkinter", "PyQt5", "PyQt6", "PySide6", "wx"],
        "use ui, such as ui.window(\"Title\", 400, 300)",
        "用 ui，例如 ui.window(\"Title\", 400, 300)",
    ),
    (
        &["PIL"],
        "use image, such as image.load(\"photo.png\")?",
        "用 image，例如 image.load(\"photo.png\")?",
    ),
    (
        &["gzip"],
        "use zlib.gzip_compress and zlib.gzip_decompress",
        "用 zlib.gzip_compress 和 zlib.gzip_decompress",
    ),
    (
        &["decimal", "fractions"],
        "keep money as an i64 number of cents, and use bigint for whole numbers of any size",
        "金额用 i64 存“分”，任意大的整数用 bigint",
    ),
    (
        &["pickle", "marshal", "shelve"],
        "use json.encode(value)? and json.decode(text)?, which take structs",
        "用 json.encode(value)? 和 json.decode(text)?，它们直接收结构体",
    ),
    (
        &["calendar"],
        "use datetime, such as datetime.days_in_month(2026, 2)",
        "用 datetime，例如 datetime.days_in_month(2026, 2)",
    ),
    (
        &["hmac", "secrets"],
        "use hashlib.hmac_sha256(key, data) for signatures",
        "签名用 hashlib.hmac_sha256(key, data)",
    ),
    (
        &["typing", "types", "__future__", "typing_extensions"],
        "types are built in: [i64] is a list, {string: i64} a map, Option[i64] an optional value and fn(i64) -> i64 a function",
        "类型是内置的：[i64] 是列表，{string: i64} 是字典，Option[i64] 是可以为空的值，fn(i64) -> i64 是函数",
    ),
    (
        &["dataclasses", "attrs", "pydantic"],
        "a struct already has a constructor, ==, printing and JSON: write struct Point: with one field per line",
        "结构体自带构造、==、打印和 JSON：写 struct Point:，每行一个字段",
    ),
    (
        &["enum"],
        "enums are built in: write enum Color: with one variant per line",
        "枚举是内置的：写 enum Color:，每行一个变体",
    ),
    (
        &["abc"],
        "interfaces are built in: write interface Shape: with the method signatures",
        "接口是内置的：写 interface Shape:，里面列出方法的签名",
    ),
    (
        &["collections"],
        "lists, maps and sets are built in, and m.get(key, 0) gives a default, as in counts[word] = counts.get(word, 0) + 1",
        "列表、字典、集合是内置的，m.get(key, 0) 带默认值，例如 counts[word] = counts.get(word, 0) + 1",
    ),
    (
        &["itertools", "functools", "operator", "heapq", "bisect"],
        "write a loop, or use sorted, min and max with key=",
        "写循环，或者用带 key= 的 sorted、min、max",
    ),
    (
        &["copy"],
        "copy is built in, such as copy(xs) or xs.copy()",
        "copy 是内置的，例如 copy(xs) 或 xs.copy()",
    ),
    (
        &["unittest", "pytest"],
        "write fn test_name(): with assert in it, and run zam test",
        "写 fn test_name():，里面用 assert，再运行 zam test",
    ),
    (
        &["logging"],
        "use io.eprintln(text), which writes to the error output",
        "用 io.eprintln(text)，它写到错误输出",
    ),
    (
        &["numpy", "pandas", "scipy"],
        "use lists such as [f64] and [[f64]], and csv for tables",
        "用 [f64]、[[f64]] 这样的列表，表格文件用 csv",
    ),
    (
        &["ctypes", "cffi"],
        "declare the C function with extern fn, such as extern fn cbrt(x: f64) -> f64",
        "用 extern fn 声明 C 函数，例如 extern fn cbrt(x: f64) -> f64",
    ),
];

/// Zamak 没有的 Python 模块该换成什么；不认识时是 None。`os.path` 按 `os` 查。
pub fn module(name: &str) -> Option<&'static str> {
    let root = name.split('.').next().unwrap_or(name);
    find(MODULES, root)
}

fn find(table: &[Entry], name: &str) -> Option<&'static str> {
    table
        .iter()
        .find(|(names, ..)| names.contains(&name))
        .map(|(_, en, _)| *en)
}

/// （英文, 中文），给 `zh.rs` 用。
pub fn translations() -> impl Iterator<Item = (&'static str, &'static str)> {
    MODULES.iter().map(|(_, en, zh)| (*en, *zh))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 建议里提到的标准库函数要真的存在，这些句子会被照抄。
    #[test]
    fn hints_name_real_functions_and_missing_modules() {
        for (names, en, zh) in MODULES {
            for name in *names {
                assert!(!crate::project::std_module(name), "{name} is a module");
            }
            for text in [en, zh] {
                assert!(!text.contains("; ") && !text.contains('%'), "{text}");
                let words = text.split(|c: char| !(c.is_ascii_alphanumeric() || "_.".contains(c)));
                for (module, function) in words.filter_map(|word| word.split_once('.')) {
                    if crate::project::std_module(module) {
                        assert!(
                            crate::project::std_function(module, function),
                            "{module}.{function} in: {text}"
                        );
                    }
                }
            }
        }
    }
}
