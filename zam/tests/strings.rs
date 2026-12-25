mod common;

use std::{fs, process::Command};

#[test]
fn borrowed_byte_length() {
    let path = std::env::temp_dir().join(format!("zam-strings-{}.zm", std::process::id()));
    let invoke = |command| {
        Command::new(env!("CARGO_BIN_EXE_zam"))
            .arg(command)
            .arg(&path)
            .env("ZAMAK_LANG", "en")
            .output()
            .unwrap()
    };
    fs::write(&path, "use std/string\nfn size(s: &string) -> i64: string.byte_len(s)\nfn chars(s: &string) -> i64: string.char_len(s)\nfn main():\n    let s = \"你好\"\n    println(string.byte_len(&s))\n    println(size(&s))\n    println(string.char_len(&s))\n    println(chars(&s))\n    println(s)\n    let empty = \"\"\n    println(string.byte_len(&empty))\n    println(string.char_len(&empty))\n    let ascii = \"abc\"\n    println(string.char_len(&ascii))\n    string.byte_len(&s)\n    string.char_len(&s)\n").unwrap();
    let output = invoke("run");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stdout).ends_with("6\n6\n2\n2\n你好\n0\n0\n3\n"));
    for source in [
        "use std/string\nfn main(): string.byte_len()",
        "use std/string\nfn main():\n    let n = 1\n    string.byte_len(&n)",
        "use std/string\nfn main():\n    let mut s = \"x\"\n    string.byte_len(&mut s)",
        "use std/string\nfn main():\n    let s = \"x\"\n    let moved = s\n    string.byte_len(&s)",
        "use std/string\nfn main():\n    let s = \"x\"\n    let b: bool = string.byte_len(&s)",
    ] {
        fs::write(&path, source).unwrap();
        assert!(!invoke("check").status.success(), "accepted {source}");
    }
    for source in [
        "use std/string\nfn main(): string.char_len()",
        "use std/string\nfn main():\n    let n = 1\n    string.char_len(&n)",
        "use std/string\nfn main():\n    let mut s = \"x\"\n    string.char_len(&mut s)",
        "use std/string\nfn main():\n    let s = \"x\"\n    let moved = s\n    string.char_len(&s)",
        "use std/string\nfn main():\n    let s = \"x\"\n    let b: bool = string.char_len(&s)",
    ] {
        fs::write(&path, source).unwrap();
        assert!(!invoke("check").status.success(), "accepted {source}");
    }
    fs::write(&path, "use std/string\nfn same(a: &string, b: &string) -> bool: string.equal(a, b)\nfn main():\n    let a = \"你好\"\n    let b = \"你好\"\n    let c = \"您好\"\n    let empty = \"\"\n    println(same(&a, &b))\n    println(string.equal(&a, &c))\n    println(string.equal(&a, &empty))\n    println(string.equal(&empty, &empty))\n    println(string.equal(&a, &a))\n    println(a)\n    string.equal(&a, &b)\n").unwrap();
    let output = invoke("run");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        String::from_utf8_lossy(&output.stdout).ends_with("True\nFalse\nFalse\nTrue\nTrue\n你好\n")
    );
    for source in [
        "use std/string\nfn main():\n    let s = \"x\"\n    string.equal(&s)",
        "use std/string\nfn main():\n    let mut s = \"x\"\n    string.equal(&s, &mut s)",
        "use std/string\nfn probe(s: &mut string, flag: bool): pass\nfn main():\n    let mut s = \"x\"\n    probe(&mut s, string.equal(&s, &s))",
        "use std/string\nfn main():\n    let s = \"x\"\n    let n: i64 = string.equal(&s, &s)",
    ] {
        fs::write(&path, source).unwrap();
        assert!(!invoke("check").status.success(), "accepted {source}");
    }
    let declarations = "use std/string\nstruct Leaf:\n    name: string\nstruct Root:\n    leaf: Leaf\nfn change(s: &mut string): s = \"updated\"\nfn consume(r: Root) -> i64: return 1\nfn hold(s: &string, n: i64): pass\nfn pair(a: &mut string, b: &string): pass\n";
    fs::write(&path, format!("{declarations}fn main():\n    let mut r = Root(leaf: Leaf(name: \"你好\"))\n    println(string.byte_len(&r.leaf.name))\n    println(string.equal(&r.leaf.name, &r.leaf.name))\n    change(&mut r.leaf.name)\n    println(&r.leaf.name)\n    let moved = r\n    println(moved.leaf.name)" )).unwrap();
    let output = invoke("run");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stdout).ends_with("6\nTrue\nupdated\nupdated\n"));
    for body in [
        "hold(&r.leaf.name, consume(r))",
        "pair(&mut r.leaf.name, &r.leaf.name)",
        "let moved = r\n    string.byte_len(&r.leaf.name)",
        "let ref: &string = &r.leaf.name",
        "string.byte_len(&r.leaf.missing)",
        "string.byte_len(&r.leaf)",
    ] {
        fs::write(&path, format!("{declarations}fn main():\n    let mut r = Root(leaf: Leaf(name: \"x\"))\n    {body}" )).unwrap();
        assert!(!invoke("check").status.success(), "accepted {body}");
    }
    fs::write(&path, format!("{declarations}fn main():\n    let r = Root(leaf: Leaf(name: \"x\"))\n    change(&mut r.leaf.name)" )).unwrap();
    assert!(!invoke("check").status.success());
    fs::write(
        &path,
        "fn show(s: &string): println(f\"value={s}\")\nfn edit(s: &mut string): println(f\"value={s}\")\nfn main():\n    let mut name = \"before\"\n    show(&name)\n    edit(&mut name)\n    name = \"after\"\n    println(name)\n",
    )
    .unwrap();
    let output = invoke("run");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        String::from_utf8_lossy(&output.stdout).ends_with("value=before\nvalue=before\nafter\n")
    );

    fs::remove_file(path).unwrap();
}

#[test]
fn string_methods_work_on_elements_and_their_fields() {
    // `parts[0].strip()`、`users[0].name.upper()`、`m["k"].strip()`：元素借给 std/string 函数。
    let case = common::Case::new("strings", "element-methods");
    let output = case.run(
        "struct U:\n    name: string\n\nfn main() -> !string:\n    let parts = \"3, 4\".split(\",\")\n    println(int(parts[1].strip())? + 1)\n    let us: [U] = [U(name: \"ada\")]\n    println(us[0].name.upper())\n    let m = {\"k\": \" v \"}\n    println(m[\"k\"].strip())\n    println(len(parts[0]))\n",
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).replace("\r\n", "\n"),
        "5\nADA\nv\n1\n"
    );
}

#[test]
fn a_character_of_a_string_works_as_an_argument_and_a_receiver() {
    // `s[i]` 是第 i 个字符：借给参数、交给 int/len/in、在上面调方法都要能用，不能当成列表元素。
    let out = run_source(
        "char-receiver",
        r#"struct P:
    name: string

fn show(c: &string):
    println(c)

fn first_upper(s: &string) -> string:
    s[0].upper()

fn main():
    let s = "hi7"
    show(s[1])
    let n = int(s[2]) catch e: -1
    println(n)
    println(len(s[1]))
    println(s[1].upper())
    println(s[-1].isdigit())
    println("i" in s[1])
    println("x" not in s[0])
    let p = P(name: "zed")
    println(len(p.name[1]))
    println(first_upper(p.name))
"#,
    );
    assert_eq!(out, "i\n7\n1\nI\nTrue\nTrue\nTrue\n1\nZ\n");
}

fn run_source(name: &str, source: &str) -> String {
    let case = common::Case::new("strings", name);
    let output = case.run(source);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).replace("\r\n", "\n")
}

#[test]
fn python_string_methods_match_python() {
    // 期望值是 Python 3 对同样输入的输出。
    let out = run_source(
        "python-methods",
        r#"fn main():
    let s = "https://example.com/a/b.html"
    println(s.find("/", 8))
    println(s.rfind("/"))
    println(s.rfind("zz"))
    println(s.removeprefix("https://"))
    println(s.removesuffix(".html"))
    println(s.removesuffix(".txt"))
    println("hELLO wORLD".capitalize())
    println("hello big-world 2x".title())
    println(f"[{"ab".center(6)}] [{"a".center(4)}] [{"abc".center(2)}]")
    println("42".zfill(5))
    println("-42".zfill(5))
    println("ABC1".isupper())
    println("abc".islower())
    println("123".isupper())
"#,
    );
    assert_eq!(
        out,
        "19\n21\n-1\nexample.com/a/b.html\nhttps://example.com/a/b\nhttps://example.com/a/b.html\nHello world\nHello Big-World 2X\n[  ab  ] [ a  ] [abc]\n00042\n-0042\nTrue\nTrue\nFalse\n"
    );
}

#[test]
fn string_methods_take_the_arguments_python_takes() {
    // 期望值是 Python 3 对同样程序的输出。
    let out = run_source(
        "text-parsing",
        include_str!("../../examples/values/text_parsing.zm"),
    );
    assert_eq!(
        out,
        "host: [example.org]\npath: [/a=b/]\ndebug: []\nTrue True\n['https://example.org/docs', 'index.html'] example.org\n19 24 1\n['move', 'box 3  to shelf'] ['move', 'box', '3  to shelf']\na+b-c done\nname    age hELLO True\n"
    );
    let out = run_source(
        "method-arguments",
        r#"fn main():
    print("a,b,c,d".split(",", 1), "a,b".split(",", 0), "a,b,c".split(",", -1), "a--b--c".split("--", maxsplit=1))
    print("  a b  c  ".split(None, 1), " x ".split(maxsplit=0), " a b ".split(None), "a,b".split(sep=","))
    print("a,b,c".rsplit(",", 1), "aaa".rsplit("aa"), " a b  c ".rsplit(None, 1), "  a b".rsplit(maxsplit=5), " a ".rsplit())
    print("a\nb\r\nc\rd\u2028e\n".splitlines(), "a\r\nb".splitlines(True), "".splitlines(), "\n\n".splitlines(keepends=True))
    print("k=v=w".partition("="), "k=v=w".rpartition("="), "kv".partition("="), "kv".rpartition("="))
    print("éxé".strip("é"), "xyhiyx".lstrip("xy"), "xyhiyx".rstrip("xy"), "hi".strip(""), " hi ".strip(None))
    print("aaaa".replace("a", "b", 2), "aaa".replace("a", "", count=1), "éa".replace("", "."), "abc".replace("", "-", 2), "a".replace("a", "b", 0))
    let s = "éaéa"
    print(s.find("a", 2), s.find("a", 2, 3), s.find("a", -1), s.find("", 4), s.find("", 5), s.find("a", None, 1))
    print(s.rfind("é", 0, 2), s.rfind("a", 2), s.index("a", 2), s.rindex("é"), s.count("a", 2), s.count("", 1), s.count("", 5))
    print(s.startswith("é", 2), s.startswith("éa", 2, 3), s.endswith("é", 0, 3), s.startswith("", 4), s.startswith("", 5))
    let ends = ("x", "a")
    print(s.endswith(ends), s.startswith(ends, 1), s.startswith(("b", s[0])), ends)
    print("a\tb\n\tcd\t|".expandtabs(4), "é\tb".expandtabs(), "a\tb".expandtabs(tabsize=0))
    print("Hello World".istitle(), "HELLO".istitle(), "é".isascii(), "".isascii(), "a_1".isidentifier(), "1a".isidentifier())
    print("a b".isprintable(), "a\n".isprintable(), "12".isdecimal(), "1.5".isnumeric(), "aB1".swapcase(), "ABC".casefold())
    let rows = [["a=1", "b=2"]]
    let pair = ("x y z", 1)
    print(rows[0][1].partition("="), pair[0].split(" ", 1), pair[0].rpartition(" ")[-1], rows[0][0][0].startswith(("a", "b")))
    print("é".encode("utf-8"), string.digits, "x" in string.ascii_letters, string.punctuation, len(string.whitespace))
"#,
    );
    assert_eq!(
        out,
        "['a', 'b,c,d'] ['a,b'] ['a', 'b', 'c'] ['a', 'b--c']\n['a', 'b  c  '] ['x '] ['a', 'b'] ['a', 'b']\n['a,b', 'c'] ['a', ''] [' a b', 'c'] ['a', 'b'] ['a']\n['a', 'b', 'c', 'd', 'e'] ['a\\r\\n', 'b'] [] ['\\n', '\\n']\n('k', '=', 'v=w') ('k=v', '=', 'w') ('kv', '', '') ('', '', 'kv')\nx hiyx xyhi hi hi\nbbaa aa .é.a. -a-bc a\n3 -1 3 4 -1 -1\n0 3 3 2 1 4 0\nTrue False True True False\nTrue True True ('x', 'a')\na   b\n    cd  | é       b ab\nTrue False False True True False\nTrue False True False Ab1 abc\n('b', '=', '2') ['x', 'y z'] z True\nb'\\xc3\\xa9' 0123456789 True !\"#$%&'()*+,-./:;<=>?@[\\]^_`{|}~ 6\n"
    );
}

#[test]
fn string_method_misuse_says_what_to_write() {
    for (i, (call, message)) in [
        (
            "\"a b\".split(\" \", 1, 2)",
            "split is called as s.split(), s.split(sep), s.split(sep, maxsplit)",
        ),
        ("\"a b\".upper(1)", "upper is called as s.upper()"),
        (
            "\"a b\".replace(\"a\")",
            "replace is called as s.replace(old, new), ",
        ),
        (
            "\"a b\".strip(chars=\"a\")",
            "strip takes no keyword arguments; it is called as s.strip(), s.strip(chars)",
        ),
        (
            "\"a b\".split(max=1)",
            "split got an unexpected keyword argument max; it takes only sep=, maxsplit=",
        ),
        (
            "\"a b\".split(\" \", sep=\" \")",
            "split got multiple values for argument sep",
        ),
        (
            "\"a b\".split(1, 2)",
            "this value is i64, but string is expected",
        ),
        (
            "\"a b\".startswith([\"a\", \"b\"])",
            "startswith takes a string or a tuple of strings, but this value is [string]",
        ),
        (
            "\"a b\".endswith((\"a\", 1))",
            "endswith takes a string or a tuple of strings, but this item is i64",
        ),
        (
            "\"a b\".encode(\"latin-1\")",
            "strings are UTF-8, so encode and decode take no other encoding",
        ),
        (
            "string.letters",
            "unknown variable string.letters; std/string has the constants ascii_lowercase, ",
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let stderr = rejected(
            &format!("misuse-{i}"),
            &format!("fn main():\n    print({call})\n"),
        );
        assert!(stderr.contains(message), "{call}\n{stderr}");
    }
    for (i, (call, message)) in [
        ("\"abc\".split(\"\")", "the separator is empty"),
        ("\"abc\".rsplit(\"\", 1)", "the separator is empty"),
        ("\"abc\".partition(\"\")", "the separator is empty"),
        (
            "\"abc\".index(\"a\", 1)",
            "s.index(sub): sub is not in the string",
        ),
        (
            "\"abc\".rindex(\"z\")",
            "s.rindex(sub): sub is not in the string",
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let case = common::Case::new("strings", &format!("stops-{i}"));
        let output = case.run(&format!("fn main():\n    print({call})\n"));
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(!output.status.success(), "{call}");
        assert!(stderr.contains(message), "{call}\n{stderr}");
    }
}

#[test]
fn split_without_a_separator_splits_on_whitespace() {
    // 期望值是 Python 3 的输出：不带参数的 split() 按连续空白切分、丢掉空项，带分隔符时保留空项。
    let out = run_source(
        "split-whitespace",
        r#"fn main():
    println("  a\tb  c\n".split())
    println("".split())
    println("   ".split())
    println("a,,b".split(","))
    let rows = ["x  y", " z "]
    println(rows[0].split())
    let mut n = 0
    for w in rows[1].split():
        n += len(w)
    let line = "one two  three"
    for w in line.split():
        n += len(w)
    println(n)
"#,
    );
    assert_eq!(
        out,
        "['a', 'b', 'c']\n[]\n[]\n['a', '', 'b']\n['x', 'y']\n12\n"
    );
}

#[test]
fn string_literals_follow_python() {
    // 期望值是 Python 3.13 对同样字面量的输出。
    let out = run_source(
        "literals",
        r####"fn kind(s: string) -> string:
    match s:
        "{": "open"
        '}': "close"
        "{{": "double"
        _: "other"

fn main():
    let name = "Ada"
    let d = {'a': 3}
    println('it\'s "ok"', "it's")
    println("{", "{}", "{{}}", "{other}", '{"a": 1}')
    println(f"{{{name}}}", f'{name}!', f"{d['a']}{d["a"]}")
    println(kind("{"), kind("}"), kind("{{"))
    println(r"\d{3}", rf"\d{name}", r"{name}")
    println("""tri "quoted" {x}""", '''single 'quoted' ''')
    println("""one \
line""")
    println("\a\b\f\v\x41\u4e2d" == chr(7) + chr(8) + chr(12) + chr(11) + "A中")
"####,
    );
    assert_eq!(
        out,
        "it's \"ok\" it's\n{ {} {{}} {other} {\"a\": 1}\n{Ada} Ada! 33\nopen close double\n\\d{3} \\dAda {name}\ntri \"quoted\" {x} single 'quoted' \none line\nTrue\n"
    );
}

/// `zam check` 的标准错误；程序必须通不过。
fn rejected(name: &str, source: &str) -> String {
    let case = common::Case::new("strings", name);
    let path = case.path("bad.zm");
    fs::write(&path, source).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_zam"))
        .arg("check")
        .arg(&path)
        .env("ZAMAK_LANG", "en")
        .output()
        .unwrap();
    assert!(!output.status.success(), "accepted {source}");
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn a_string_that_misses_its_f_prefix_is_reported() {
    // 旧代码里不带 f 的插值不能悄悄变成普通文字：每一处都要报，位置指到字符串开头。
    let stderr = rejected(
        "missing-f",
        "const LIMIT = 3\nfn main():\n    let name = \"Ada\"\n    println(\"hello, {name}\")\n    for i in range(2):\n        println(\"{i + 1} of {LIMIT}\")\n",
    );
    for expected in [
        "this string has no f prefix, so {name} is plain text",
        ":4:13",
        "this string has no f prefix, so {i + 1} is plain text",
        ":6:17",
        "put f right before the opening quote",
    ] {
        assert!(stderr.contains(expected), "{expected}: {stderr}");
    }
    // 花括号里不是作用域内的名字、或者写了 r，就是普通文字。
    let out = run_source(
        "plain-braces",
        "fn main():\n    let name = \"Ada\"\n    println(\"{nobody} {} {1}\", r\"{name}\", name)\n",
    );
    assert_eq!(out, "{nobody} {} {1} {name} Ada\n");
}

#[test]
fn broken_string_literals_say_how_to_fix_them() {
    for (index, (body, message)) in [
        ("println(\"a\\qb\")", "unknown escape \\q in a string"),
        ("println(\"\\012\")", "octal escapes such as \\012"),
        ("println(f\"{\")", "string has a { that is never closed"),
        ("println(f\"a}\")", "string has a } without a {"),
        ("println(f\"{}\")", "string has an empty {}"),
        ("println('open)", "no closing quote on its line"),
    ]
    .into_iter()
    .enumerate()
    {
        let stderr = rejected(
            &format!("broken-{index}"),
            &format!("fn main():\n    {body}\n"),
        );
        assert!(stderr.contains(message), "{body}: {stderr}");
        assert!(stderr.starts_with("error[ZM1"), "{body}: {stderr}");
    }
}

#[test]
fn interpolation_takes_strings_slices_and_formats() {
    let out = run_source(
        "interpolation",
        r#"fn main():
    let mut d: {string: i64} = {}
    d["key"] = 7
    let s = "hello world"
    let n = 5
    let xs: [i64] = [1, 2, 3, 4]
    println(f"{d["key"]} {s.split(" ")} {{x}} {s.replace("o", "0")}")
    println(f"[{s[:n]}] [{s[6:]}] {xs[1:3]} {n:>4} {3.14159:.2f}")
"#,
    );
    assert_eq!(
        out,
        "7 ['hello', 'world'] {x} hell0 w0rld\n[hello] [world] [2, 3]    5 3.14\n"
    );
}

#[test]
fn string_elements_and_fields_are_read_as_copies() {
    // `let arg = args[i]`、`let why = c.error` 得到副本，原来的列表与结构体不变。
    let out = run_source(
        "copies",
        r#"struct C:
    url: string
    error: string
    n: i64

fn main():
    let args: [string] = ["a", "--b"]
    let mut i = 0
    while i < len(args):
        let arg = args[i]
        println(arg)
        i += 1
    println(args)
    let c = C(url: "u", error: "", n: 3)
    let why = if c.error != "": c.error else: f"status {c.n}"
    let u = c.url
    println(f"{why} {u} {c.url}")
    let cs = [C(url: "x", error: "e", n: 1)]
    let e = cs[0].error
    println(f"{e} {cs[0].error}")
"#,
    );
    assert_eq!(out, "a\n--b\n['a', '--b']\nstatus 3 u u\ne e\n");
}

#[test]
fn multiline_triple_quoted_strings_and_formatting() {
    let out = run_source(
        "multiline-triple",
        r####"fn main():
    let plain = f"""line 1
  line 2

say "hi" {1 + 2}"""
    let raw = r"""{
  "a": "\n",
  "b": "ok"
}"""
    let raw_bytes = b"""AB
CD\x21"""
    let chained = """
  hello
""".trim()
    println(plain)
    println("---")
    println(raw)
    println("---")
    println(raw_bytes.decode() catch e: "")
    println(f"[{chained}]")
"####,
    );
    assert_eq!(
        out,
        "line 1\n  line 2\n\nsay \"hi\" 3\n---\n{\n  \"a\": \"\\n\",\n  \"b\": \"ok\"\n}\n---\nAB\nCD!\n[hello]\n"
    );

    // 格式化不能改坏跨行三引号字符串里的缩进、空行和制表符。
    let case = common::Case::new("strings", "multiline-fmt");
    let file = case.path("fmt.zm");
    let unformatted = "fn main():\n\tlet s = \"\"\"first\n  second\n\n\tthird\n\n    fourth\"\"\"\n\tprintln(s)\n";
    fs::write(&file, unformatted).unwrap();
    let fmt_out = Command::new(env!("CARGO_BIN_EXE_zam"))
        .arg("fmt")
        .arg(&file)
        .env("ZAMAK_LANG", "en")
        .output()
        .unwrap();
    assert!(
        fmt_out.status.success(),
        "{}",
        String::from_utf8_lossy(&fmt_out.stderr)
    );
    let formatted = fs::read_to_string(&file).unwrap().replace("\r\n", "\n");
    assert_eq!(
        formatted,
        "fn main():\n    let s = \"\"\"first\n  second\n\n\tthird\n\n    fourth\"\"\"\n    println(s)\n"
    );

    // 未闭合的跨行三引号报错（中英文）。
    for (lang, expected) in [
        ("en", "unterminated triple-quoted string literal"),
        ("zh", "三引号字符串没有结束引号"),
    ] {
        let bad = case.path(&format!("bad-{lang}.zm"));
        fs::write(&bad, "fn main():\n    let s = \"\"\"open\nstill open\n").unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_zam"))
            .arg("check")
            .arg(&bad)
            .env("ZAMAK_LANG", lang)
            .output()
            .unwrap();
        assert!(!output.status.success());
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains(expected), "{stderr}");
    }
}
