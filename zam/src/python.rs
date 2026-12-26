//! Python 里有、Zamak 写法不同的名字。报错用它直接给出改法，中文翻译写在同一行，
//! 所以加一条就两种语言都有。
//!
//! 句子接在“找不到 …”后面，写成能照抄的 Zamak 代码；不要含 `; `（`zh.rs` 按它拆句）和 `%`。

use crate::compiler::Token;

type Entry = (&'static [&'static str], &'static str, &'static str);

/// Zamak 没有的 Python 模块：该用什么。
const MODULES: &[Entry] = &[
    (
        &["console", "System", "Console"],
        "write print(x)",
        "写 print(x)",
    ),
    (
        &["Math", "Json", "JSON", "Random"],
        "module names are lowercase, such as math.sqrt(x) and json.loads(text)?",
        "模块名是小写的，例如 math.sqrt(x)、json.loads(text)?",
    ),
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

/// 别的语言用来开头的词。整句是 `Zamak has no `{词}`; {建议}`。
const WORDS: &[Entry] = &[
    (
        &["def", "func", "function", "fun"],
        "write fn, with a type for each parameter, such as fn add(a: i64, b: i64) -> i64:",
        "写 fn，每个参数带类型，例如 fn add(a: i64, b: i64) -> i64:",
    ),
    (
        &["class"],
        "write struct Point: with one field per line, such as x: i64, and its functions below the fields",
        "写 struct Point:，每行一个字段，例如 x: i64，函数写在字段下面",
    ),
    (
        &["lambda"],
        "write fn(x): x + 1, with parentheses around the parameters",
        "写 fn(x): x + 1，参数外面有括号",
    ),
    (
        &["try", "except", "finally"],
        "put catch after the call that can fail, such as let n = int(text) catch e: 0, or ? to pass the error to the caller",
        "在可能失败的调用后面写 catch，例如 let n = int(text) catch e: 0，或者写 ? 把错误交给调用者",
    ),
    (
        &["raise", "throw"],
        "write fail \"message\" in a function that declares an error type, such as fn load() -> i64!string:",
        "写 fail \"原因\"，函数要声明错误类型，例如 fn load() -> i64!string:",
    ),
    (
        &["with"],
        "fs.read(path)? gives the text of a file and fs.write(path, text)? replaces it, so there is nothing to close",
        "fs.read(path)? 读出文件的文字，fs.write(path, text)? 写文件，不用关闭",
    ),
    (
        &["global"],
        "the top level holds only constants, so pass the value to the function and return the new one",
        "顶层只有常量，把值传给函数，再返回新的值",
    ),
    (
        &["nonlocal"],
        "a fn inside a function can change the variables around it, so delete this line",
        "函数里的 fn 可以直接改外面的变量，删掉这一行",
    ),
    (
        &["yield"],
        "append each value to a list and return it, or take a function parameter and call it with each value",
        "把每个值加进列表再返回，或者收一个函数参数，每个值调用它一次",
    ),
    (
        &["async", "await"],
        "thread.spawn(work, x) runs a function on another thread, and .join()? waits for its result",
        "thread.spawn(work, x) 在另一个线程里运行函数，.join()? 等它的结果",
    ),
    (
        &["var"],
        "write let x = 5, or let mut x = 5 for a value that changes",
        "写 let x = 5，之后要改就写 let mut x = 5",
    ),
    (
        &["switch"],
        "write match x: with one value per line below it, such as 1: or _:",
        "写 match x:，下面每行一个值，例如 1: 或 _:",
    ),
    (&["loop"], "write while true:", "写 while true:"),
    (
        &["do"],
        "write while true: and leave the loop with if done: break at its end",
        "写 while true:，在最后用 if done: break 离开循环",
    ),
    (&["unless"], "write if not", "写 if not"),
    (
        &["__repr__"],
        "name it __str__, which print, str(x) and f-strings all use",
        "改名叫 __str__，print、str(x) 和 f 字符串都用它",
    ),
    (
        &["__iter__", "__next__", "__getitem__"],
        "give the method an ordinary name, such as fn items(&self) -> [i64]: to loop over what it returns",
        "给方法起个普通的名字，例如 fn items(&self) -> [i64]:，再遍历它返回的列表",
    ),
    (
        &["impl"],
        "write the functions inside the struct, below its fields",
        "函数写在结构体里，放在字段下面",
    ),
    (
        &["trait", "protocol"],
        "write interface Shape: with the method signatures below it",
        "写 interface Shape:，下面列出方法的签名",
    ),
    (
        &["type", "typedef"],
        "write the type itself where you use it, such as [i64] or {string: i64}",
        "在用到的地方直接写类型，例如 [i64]、{string: i64}",
    ),
    (
        &["@staticmethod", "@classmethod"],
        "leave this line out, because a function without self is called on the struct, such as Point.origin()",
        "去掉这一行，没有 self 的函数就用结构体的名字调用，例如 Point.origin()",
    ),
    (
        &["@property"],
        "leave this line out and call the method with parentheses, such as p.area()",
        "去掉这一行，调用时带括号，例如 p.area()",
    ),
    (
        &["@dataclass", "@dataclasses.dataclass"],
        "leave this line out, because every struct has a constructor, == and printing",
        "去掉这一行，结构体自带构造、== 和打印",
    ),
    (
        &["__init__"],
        "leave it out, because Point(1, 2) fills the fields in order, and write a function such as fn origin() -> Point: for another way to build one",
        "去掉它，Point(1, 2) 按顺序填字段，要用别的办法构造就写函数，例如 fn origin() -> Point:",
    ),
];

/// 没有这个名字的函数或类型（`tuple(xs)`、`Counter(words)`）：接在 `unknown function ...` 后面。
const FUNCTIONS: &[Entry] = &[
    (
        &["print", "println"],
        "print gives no value, so write it on its own line",
        "print 没有值，要单独写一行",
    ),
    (
        &["printf", "puts", "echo", "console.log"],
        "write print(x)",
        "写 print(x)",
    ),
    (
        &["tuple"],
        "a tuple has a fixed number of items, such as (1, 2), so keep the list as it is",
        "元组的项数是固定的，例如 (1, 2)，列表就留着用",
    ),
    (&["frozenset"], "write set(xs)", "写 set(xs)"),
    (
        &["open"],
        "fs.read(path)? gives the text of a file, fs.write(path, text)? replaces it and fs.append(path, text)? adds to it",
        "fs.read(path)? 读出文件的文字，fs.write(path, text)? 写文件，fs.append(path, text)? 在末尾追加",
    ),
    (
        &["isinstance", "issubclass", "type", "callable"],
        "every value has one type, known before the program runs, so there is nothing to test, and an enum with match covers a value of several kinds",
        "每个值只有一种类型，运行前就知道，不用判断，一个值可能是几种东西时用 enum 和 match",
    ),
    (
        &["reduce"],
        "write a loop, such as for x in xs: total += x",
        "写循环，例如 for x in xs: total += x",
    ),
    (&["exit", "quit"], "write env.exit(1)", "写 env.exit(1)"),
    (
        &["Counter"],
        "count with a dict, such as counts[word] = counts.get(word, 0) + 1",
        "用字典计数，例如 counts[word] = counts.get(word, 0) + 1",
    ),
    (
        &["defaultdict"],
        "use a dict, with groups.setdefault(key, []).append(x) for lists and counts.get(key, 0) + 1 for numbers",
        "用普通字典，值是列表就写 groups.setdefault(key, []).append(x)，值是数字就写 counts.get(key, 0) + 1",
    ),
    (
        &["deque"],
        "use a list, with append(x) and pop(0)",
        "用列表，配合 append(x) 和 pop(0)",
    ),
    (
        &["OrderedDict"],
        "a dict keeps the order in which you add its keys, so write {}",
        "字典本来就按加入的顺序保存键，写 {}",
    ),
    (
        &["namedtuple"],
        "declare a struct, such as struct Point: with one field per line",
        "声明结构体，例如 struct Point:，每行一个字段",
    ),
    (
        &["iter", "next"],
        "walk the values with for, or take one by its index, such as xs[0]",
        "用 for 走一遍，或者按下标取一个，例如 xs[0]",
    ),
    (
        &["getattr", "setattr", "hasattr", "vars", "dir"],
        "a struct has fixed fields, so write p.name, and use a dict for names that are known only when the program runs",
        "结构体的字段是固定的，写 p.name，运行时才知道的名字用字典",
    ),
    (
        &["eval", "exec", "compile"],
        "a compiled program cannot run source code",
        "编译好的程序不能再执行源码",
    ),
    (
        &["super"],
        "a struct has no base class, so call the function by its own name",
        "结构体没有父类，直接用函数自己的名字调用",
    ),
    (
        &["partial"],
        "write a function that fills in the value, such as fn(x): add(5, x)",
        "写一个把值填好的函数，例如 fn(x): add(5, x)",
    ),
    (
        &["itemgetter", "attrgetter"],
        "write the key as a function, such as key=fn(p): p[1]",
        "把 key 写成函数，例如 key=fn(p): p[1]",
    ),
    (
        &["Path"],
        "a path is a string, so write path.join(a, b) and fs.read(file)?",
        "路径就是字符串，写 path.join(a, b)、fs.read(file)?",
    ),
    (
        &["format"],
        "write an f-string, such as f\"{x:.2f}\"",
        "写 f 字符串，例如 f\"{x:.2f}\"",
    ),
    (
        &["repr"],
        "str(x) gives the text, and lists, dicts and structs already show their strings in quotes",
        "str(x) 给出文字，列表、字典、结构体里的字符串本来就带引号",
    ),
    (
        &["random.choice"],
        "write xs[random.randrange(0, len(xs))]",
        "写 xs[random.randrange(0, len(xs))]",
    ),
    (
        &["time.perf_counter", "time.time_ns", "time.process_time"],
        "write time.monotonic()",
        "写 time.monotonic()",
    ),
    (
        &["json.load", "json.dump"],
        "read the file first, such as json.loads(fs.read(file)?)?, or write fs.write(file, json.encode(value)?)?",
        "先读文件，例如 json.loads(fs.read(file)?)?，写文件用 fs.write(file, json.encode(value)?)?",
    ),
];

/// 没有这个名字的变量：接在 `unknown variable ...` 后面。
const NAMES: &[Entry] = &[
    (
        &["null", "nil", "NULL", "nullptr", "undefined"],
        "write None",
        "写 None",
    ),
    (&["this"], "write self", "写 self"),
    (
        &["__name__"],
        "zam runs fn main() on its own, so delete this test",
        "zam 会自己运行 fn main()，删掉这个判断",
    ),
];

/// 类型名写成了别的语言的，又没写明里面装什么，换不出具体的写法。
const TYPES: &[Entry] = &[
    (
        &["list", "List", "Array", "Vec", "Sequence", "Iterable"],
        "a list type names the type of its items, such as [i64]",
        "列表的类型写出每项的类型，例如 [i64]",
    ),
    (
        &["dict", "Dict", "Map", "HashMap", "Mapping"],
        "a dict type names the types of its keys and values, such as {string: i64}",
        "字典的类型写出键和值的类型，例如 {string: i64}",
    ),
    (
        &["set", "Set", "HashSet", "frozenset"],
        "a set type names the type of its items, such as {i64}",
        "集合的类型写出每项的类型，例如 {i64}",
    ),
    (
        &["tuple", "Tuple"],
        "a tuple type names the type of each item, such as (i64, string)",
        "元组的类型写出每一项的类型，例如 (i64, string)",
    ),
    (
        &["Callable", "callable", "function"],
        "a function type names its parameters and its result, such as fn(i64) -> i64",
        "函数的类型写出参数和结果，例如 fn(i64) -> i64",
    ),
    (
        &["Any", "any", "object", "auto", "var", "Union"],
        "every value has one type, so name it, or declare an enum for a value of several kinds",
        "每个值只有一种类型，写出它，一个值可能是几种东西时声明 enum",
    ),
    (
        &["u8", "u16", "u32", "u64", "u128", "usize", "uint", "byte"],
        "whole numbers are i64, from -9223372036854775808 to 9223372036854775807",
        "整数都是 i64，从 -9223372036854775808 到 9223372036854775807",
    ),
];

/// 能一对一换掉的类型名。
const SAME: &[(&[&str], &str)] = &[
    (
        &["int", "i8", "i16", "i32", "isize", "long", "Int", "Integer"],
        "i64",
    ),
    (&["float", "f32", "double", "Float", "Double"], "f64"),
    (&["str", "String", "char", "Str"], "string"),
    (&["boolean", "Bool", "Boolean"], "bool"),
    (&["bytearray"], "bytes"),
];

/// 没有的方法：（值的种类, 方法名, 英文, 中文）。`%` 是接收者。
type Method = (
    &'static str,
    &'static [&'static str],
    &'static str,
    &'static str,
);
const METHODS: &[Method] = &[
    ("list", &["length", "size"], "write len(%)", "写 len({0})"),
    (
        "list",
        &["add", "push_back", "put"],
        "write %.append(x)",
        "写 {0}.append(x)",
    ),
    (
        "list",
        &["addAll", "concat", "push_all"],
        "write %.extend(ys)",
        "写 {0}.extend(ys)",
    ),
    (
        "list",
        &["map"],
        "write [f(x) for x in %]",
        "写 [f(x) for x in {0}]",
    ),
    (
        "list",
        &["filter"],
        "write [x for x in % if x > 0], with your own test",
        "写 [x for x in {0} if x > 0]，条件换成你的",
    ),
    (
        "list",
        &["join"],
        "write \", \".join(%)",
        "写 \", \".join({0})",
    ),
    (
        "list",
        &["first", "head", "front"],
        "write %[0]",
        "写 {0}[0]",
    ),
    ("list", &["last", "back"], "write %[-1]", "写 {0}[-1]"),
    (
        "list",
        &[
            "forEach",
            "for_each",
            "each",
            "iter",
            "into_iter",
            "iter_mut",
        ],
        "write for x in %:",
        "写 for x in {0}:",
    ),
    ("list", &["includes", "has"], "write x in %", "写 x in {0}"),
    (
        "list",
        &["find", "indexOf"],
        "write %.index(x)",
        "写 {0}.index(x)",
    ),
    (
        "list",
        &["is_empty", "isEmpty", "empty"],
        "write not %",
        "写 not {0}",
    ),
    (
        "list",
        &["shift", "popleft"],
        "write %.pop(0)",
        "写 {0}.pop(0)",
    ),
    (
        "list",
        &["unshift", "appendleft", "push_front"],
        "write %.insert(0, x)",
        "写 {0}.insert(0, x)",
    ),
    ("list", &["reversed"], "write %[::-1]", "写 {0}[::-1]"),
    ("dict", &["length", "size"], "write len(%)", "写 len({0})"),
    (
        "dict",
        &[
            "has",
            "has_key",
            "contains_key",
            "containsKey",
            "includes",
            "exists",
        ],
        "write key in %",
        "写 key in {0}",
    ),
    (
        "dict",
        &["insert", "put", "set", "add"],
        "write %[key] = value",
        "写 {0}[key] = value",
    ),
    (
        "dict",
        &["entries", "iteritems", "iter"],
        "write %.items()",
        "写 {0}.items()",
    ),
    (
        "dict",
        &["getOrDefault", "get_or", "get_or_default"],
        "write %.get(key, default)",
        "写 {0}.get(key, 默认值)",
    ),
    (
        "dict",
        &["delete", "erase"],
        "write del %[key]",
        "写 del {0}[key]",
    ),
    (
        "dict",
        &["is_empty", "isEmpty", "empty"],
        "write not %",
        "写 not {0}",
    ),
    (
        "dict",
        &["sort", "sorted"],
        "write sorted(%.items())",
        "写 sorted({0}.items())",
    ),
    (
        "dict",
        &["most_common"],
        "write sorted(%.items(), key=fn(p): p[1], reverse=true)[:n]",
        "写 sorted({0}.items(), key=fn(p): p[1], reverse=true)[:n]",
    ),
    ("set", &["length", "size"], "write len(%)", "写 len({0})"),
    (
        "set",
        &["append", "push", "insert", "put"],
        "write %.add(x)",
        "写 {0}.add(x)",
    ),
    ("set", &["has", "includes"], "write x in %", "写 x in {0}"),
    (
        "set",
        &["delete", "erase"],
        "write %.discard(x)",
        "写 {0}.discard(x)",
    ),
    (
        "set",
        &["is_empty", "isEmpty", "empty"],
        "write not %",
        "写 not {0}",
    ),
    ("string", &["length", "size"], "write len(%)", "写 len({0})"),
    (
        "string",
        &["format", "format_map"],
        "write the values inside an f-string, such as f\"{name}: {count}\"",
        "把值写进 f 字符串，例如 f\"{name}: {count}\"",
    ),
    (
        "string",
        &["translate", "maketrans"],
        "write %.replace(a, b) for each character",
        "每个要换的字符写一次 {0}.replace(a, b)",
    ),
    (
        "string",
        &["substring", "substr"],
        "write %[a:b]",
        "写 {0}[a:b]",
    ),
    (
        "string",
        &["toUpperCase", "to_upper", "to_uppercase", "uppercase"],
        "write %.upper()",
        "写 {0}.upper()",
    ),
    (
        "string",
        &["toLowerCase", "to_lower", "to_lowercase", "lowercase"],
        "write %.lower()",
        "写 {0}.lower()",
    ),
    (
        "string",
        &["charAt", "char_at", "at"],
        "write %[i]",
        "写 {0}[i]",
    ),
    (
        "string",
        &["includes", "has"],
        "write text in %",
        "写 text in {0}",
    ),
    (
        "string",
        &["indexOf", "index_of"],
        "write %.find(text)",
        "写 {0}.find(text)",
    ),
    (
        "string",
        &["push", "push_str", "append", "concat"],
        "write % += text",
        "写 {0} += text",
    ),
    (
        "string",
        &["parse", "to_int", "toInt"],
        "write int(%)?",
        "写 int({0})?",
    ),
    (
        "string",
        &["to_float", "toFloat"],
        "write float(%)?",
        "写 float({0})?",
    ),
    ("string", &["reverse"], "write %[::-1]", "写 {0}[::-1]"),
    (
        "string",
        &["is_empty", "isEmpty", "empty"],
        "write not %",
        "写 not {0}",
    ),
    (
        "string",
        &["to_string", "toString", "as_str", "to_owned", "clone"],
        "it is a string already, so leave this call out",
        "它本来就是字符串，去掉这个调用",
    ),
    (
        "bytes",
        &[
            "find",
            "split",
            "startswith",
            "endswith",
            "strip",
            "replace",
            "upper",
            "lower",
        ],
        "turn the bytes into a string first with %.decode()?",
        "先用 {0}.decode()? 换成字符串",
    ),
    (
        "number",
        &["to_string", "toString"],
        "write str(%)",
        "写 str({0})",
    ),
    ("number", &["abs"], "write abs(%)", "写 abs({0})"),
    ("number", &["round"], "write round(%)", "写 round({0})"),
    (
        "number",
        &["sqrt", "floor", "ceil"],
        "write the function with the number inside, such as math.sqrt(%)",
        "把数字写进函数的括号里，例如 math.sqrt({0})",
    ),
    (
        "number",
        &["toFixed"],
        "write an f-string, such as f\"{%:.2f}\"",
        "写 f 字符串，例如 f\"{{0}:.2f}\"",
    ),
];

/// `class Point:`、`lambda x: x`：Zamak 没有这个词，该怎么写。
pub fn word(name: &str) -> Option<&'static str> {
    find(WORDS, name)
}
/// 整句：`Zamak has no lambda; write fn(x): ...`。
pub fn no_word(name: &str) -> Option<String> {
    word(name).map(|hint| format!("Zamak has no `{name}`; {hint}"))
}
/// 没有这个函数时该怎么写。标准库里有同名的，就补上模块名。
pub fn function(name: &str) -> Option<String> {
    const HOMES: &[&str] = &[
        "math", "random", "time", "string", "json", "fs", "path", "env", "re", "csv", "datetime",
        "process", "thread", "http", "hashlib", "base64", "io",
    ];
    if let Some(hint) = find(FUNCTIONS, name) {
        return Some(hint.to_owned());
    }
    // `from datetime import datetime` 之后的写法。
    if let Some(rest) = name.strip_prefix("datetime.datetime.") {
        return crate::project::std_function("datetime", rest)
            .then(|| format!("write datetime.{rest}(...)"));
    }
    let home = HOMES
        .iter()
        .find(|home| !name.contains('.') && crate::project::std_function(home, name))?;
    Some(format!(
        "a library function keeps the name of its module, such as {home}.{name}(...)"
    ))
}
/// 没有这个变量时该怎么写。`sys.argv` 里的 `sys` 按模块查。
pub fn name(name: &str) -> Option<&'static str> {
    find(NAMES, name).or_else(|| module(name))
}
/// 这种值（`list`、`dict`、`set`、`string`、`bytes`、`number`）没有这个方法时该怎么写。
pub fn method(kind: &str, receiver: &str, name: &str) -> Option<String> {
    METHODS
        .iter()
        .find(|(of, names, ..)| *of == kind && names.contains(&name))
        .map(|(_, _, en, _)| en.replace('%', receiver))
}
/// 类型名是不是别的语言的。
pub fn foreign_type(name: &str) -> bool {
    find(TYPES, name).is_some()
        || SAME.iter().any(|(names, _)| names.contains(&name))
        || matches!(name, "Optional")
}
/// 只看类型名能给的建议。
pub fn type_name(name: &str) -> Option<String> {
    let same = SAME.iter().find(|(names, _)| names.contains(&name));
    same.map(|(_, zamak)| written(zamak))
        .or_else(|| find(TYPES, name).map(str::to_owned))
}
fn written(zamak: &str) -> String {
    format!("Zamak writes it as {zamak}")
}

/// 从 `at` 开始的一个类型，把 `list[int]`、`Dict[str, float]`、`Optional[Vec<i32>]` 换成
/// Zamak 的写法。换不出来（`list` 没写明装什么）时是 None，`at` 停在哪里不算数。
pub fn zamak_type(tokens: &[Token], at: &mut usize) -> Option<String> {
    let first = one_type(tokens, at)?;
    let mut optional = false;
    // `int | None`、`None | int`。
    let mut found = (first != "None").then_some(first);
    while eat(tokens, at, '|') {
        match one_type(tokens, at)?.as_str() {
            "None" => optional = true,
            other if found.is_none() => {
                (found, optional) = (Some(other.to_owned()), true);
            }
            _ => return None,
        }
    }
    let found = found?;
    Some(match optional && !found.ends_with("| None") {
        true => format!("{found} | None"),
        false => found,
    })
}
fn eat(tokens: &[Token], at: &mut usize, symbol: char) -> bool {
    let found = tokens.get(*at) == Some(&Token::Symbol(symbol));
    *at += usize::from(found);
    found
}
/// 逗号隔开的几个类型，直到 `close`。
fn several(tokens: &[Token], at: &mut usize, close: char) -> Option<Vec<String>> {
    let mut found = Vec::new();
    while !eat(tokens, at, close) {
        if !found.is_empty() && !eat(tokens, at, ',') {
            return None;
        }
        // `Callable[[int], int]` 的参数表。
        let list = tokens.get(*at) == Some(&Token::Symbol('['));
        found.push(match list {
            true => {
                *at += 1;
                format!("[{}]", several(tokens, at, ']')?.join(", "))
            }
            false => zamak_type(tokens, at)?,
        });
    }
    Some(found)
}
fn one_type(tokens: &[Token], at: &mut usize) -> Option<String> {
    if eat(tokens, at, '[') {
        let item = zamak_type(tokens, at)?;
        return eat(tokens, at, ']').then(|| format!("[{item}]"));
    }
    if eat(tokens, at, '(') {
        return Some(format!("({})", several(tokens, at, ')')?.join(", ")));
    }
    if eat(tokens, at, '{') {
        let key = zamak_type(tokens, at)?;
        if eat(tokens, at, '}') {
            return Some(format!("{{{key}}}"));
        }
        let value = eat(tokens, at, ':').then(|| zamak_type(tokens, at))??;
        return eat(tokens, at, '}').then(|| format!("{{{key}: {value}}}"));
    }
    let Some(Token::Word(name)) = tokens.get(*at) else {
        return None;
    };
    *at += 1;
    if name == "fn" {
        if !eat(tokens, at, '(') {
            return None;
        }
        let params = several(tokens, at, ')')?.join(", ");
        if !eat(tokens, at, '-') {
            return Some(format!("fn({params})"));
        }
        let result = eat(tokens, at, '>').then(|| zamak_type(tokens, at))??;
        return Some(format!("fn({params}) -> {result}"));
    }
    let close = match tokens.get(*at) {
        Some(Token::Symbol('[')) => ']',
        Some(Token::Symbol('<')) => '>',
        _ => {
            let same = SAME.iter().find(|(names, _)| names.contains(&&name[..]));
            let known = matches!(
                name.as_str(),
                "i64" | "f64" | "bool" | "string" | "bytes" | "None"
            ) || name.starts_with(char::is_uppercase) && find(TYPES, name).is_none();
            return match same {
                Some((_, zamak)) => Some((*zamak).to_owned()),
                None => known.then(|| name.clone()),
            };
        }
    };
    *at += 1;
    let args = several(tokens, at, close)?;
    Some(match (name.as_str(), args.as_slice()) {
        ("list" | "List" | "Array" | "Vec" | "Sequence" | "Iterable", [item]) => {
            format!("[{item}]")
        }
        ("dict" | "Dict" | "Map" | "HashMap" | "Mapping", [key, value]) => {
            format!("{{{key}: {value}}}")
        }
        ("defaultdict" | "OrderedDict", [key, value]) => format!("{{{key}: {value}}}"),
        ("Counter", [key]) => format!("{{{key}: i64}}"),
        ("deque", [item]) => format!("[{item}]"),
        ("set" | "Set" | "HashSet" | "frozenset", [item]) => format!("{{{item}}}"),
        ("tuple" | "Tuple", [_, _, ..]) => format!("({})", args.join(", ")),
        ("Optional" | "Option", [item]) => format!("{item} | None"),
        ("Union", [item, none]) if none == "None" => format!("{item} | None"),
        ("Union", [none, item]) if none == "None" => format!("{item} | None"),
        ("Callable", [params, result]) if params.starts_with('[') => {
            let params = &params[1..params.len() - 1];
            match result.as_str() {
                "None" => format!("fn({params})"),
                result => format!("fn({params}) -> {result}"),
            }
        }
        _ if foreign_type(name) => return None,
        _ => format!("{name}[{}]", args.join(", ")),
    })
}
/// `unknown type list[int]; Zamak writes it as [i64]`。`source` 是类型在源码里的样子。
pub fn unknown_type(source: &str, name: &str, zamak: Option<&str>) -> String {
    let hint = match zamak {
        Some(zamak) => Some(written(zamak)),
        None => type_name(name),
    };
    let hint = hint.unwrap_or_else(|| {
        "the types are i64, f64, bool, string, bytes, lists such as [i64], dicts such as {string: i64}, and your own structs and enums".into()
    });
    format!("unknown type {source}; {hint}")
}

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
    let methods = METHODS.iter().map(|(_, _, en, zh)| (*en, *zh));
    let tables = [MODULES, WORDS, FUNCTIONS, NAMES, TYPES];
    let entries = tables.into_iter().flatten().map(|(_, en, zh)| (*en, *zh));
    entries.chain(methods)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 建议里提到的标准库函数要真的存在，这些句子会被照抄。
    #[test]
    fn hints_name_real_functions_and_missing_modules() {
        for (names, ..) in MODULES {
            for name in *names {
                assert!(!crate::project::std_module(name), "{name} is a module");
            }
        }
        for (en, zh) in translations() {
            for text in [en, zh] {
                assert!(!text.contains("; "), "{text}");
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
