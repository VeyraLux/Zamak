mod common;

use common::Case;

fn stdout(output: &std::process::Output) -> String {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).replace("\r\n", "\n")
}

#[test]
fn character_literals_are_code_points() {
    let case = Case::new("text", "chars");
    let output = case.run("use std/string\nfn main():\n    println('a')\n    println('{')\n    println('\\n')\n    println('\\'')\n    println('\\\\')\n    println('中')\n    let text = \"#title\"\n    println(string.byte_at(&text, 0) == '#')\n    let digit = '7' - '0'\n    println(digit)\n");
    assert_eq!(stdout(&output), "97\n123\n10\n39\n92\n20013\ntrue\n7\n");
    for (source, message) in [
        (
            "fn main():\n    println('ab')\n",
            "character literal must contain exactly one character",
        ),
        (
            "fn main():\n    println('')\n",
            "character literal must contain exactly one character",
        ),
        (
            "fn main():\n    println('\\q')\n",
            "unsupported character escape",
        ),
        (
            "fn main():\n    println('a\n",
            "character literal must contain exactly one character",
        ),
    ] {
        let output = case.run(source);
        assert!(!output.status.success(), "accepted {source}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains(message), "{source}: {stderr}");
    }
}

#[test]
fn chr_and_ord_match_python() {
    // 期望值是 Python 3 对同样输入的输出；`ord('a')` 的实参是码点 97，原样返回。
    let case = Case::new("text", "chr-ord");
    let output = case.run("fn main():\n    println(chr(65))\n    println(chr(0x674E))\n    println(chr(0x1F600))\n    println(ord(\"A\"))\n    println(ord(\"李\"))\n    println(ord('a'))\n    let s = \"hi\"\n    println(ord(s[1]))\n    println(chr(ord(\"a\") + 1))\n    let mut text = \"\"\n    for b in [72, 105]:\n        text += chr(b)\n    println(text)\n");
    assert_eq!(stdout(&output), "A\n李\n😀\n65\n26446\n97\n105\nb\nHi\n");
    // 自己定义的 chr 优先于内置的。
    let output = case.run("fn chr(n: i64) -> i64: n * 2\nfn main():\n    println(chr(21))\n");
    assert_eq!(stdout(&output), "42\n");
    let range = "needs a code point from 0 to 0x10FFFF outside 0xD800 to 0xDFFF";
    for (body, message) in [
        ("println(chr(-1))", format!("chr() {range}")),
        ("println(chr(0x110000))", format!("chr() {range}")),
        ("println(chr(0xD800))", format!("chr() {range}")),
        ("println(ord(-1))", format!("ord() {range}")),
        (
            "println(ord(\"\"))",
            "ord() needs a string of exactly one character".to_owned(),
        ),
        (
            "println(ord(\"ab\"))",
            "ord() needs a string of exactly one character".to_owned(),
        ),
    ] {
        let source = format!("fn main():\n    {body}\n");
        let output = case.run(&source);
        assert!(!output.status.success(), "accepted {source}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains(&message), "{source}: {stderr}");
    }
    assert!(!case
        .run("fn main():\n    println(chr(\"a\"))\n")
        .status
        .success());
}

#[test]
fn whitespace_and_underscores_match_python() {
    // 期望值是 Python 3 对同样输入的输出。空白是 Python 认的 29 个码点（含 \x0b、\x1c、
    // U+0085、U+00A0、U+3000），U+200B 不算；int()/float() 先去掉两头的空白，数字之间可以有单个 _。
    let case = Case::new("text", "python-space");
    let output = case.run(
        r#"use std/re

fn show_int(text: &string):
    let value = int(text) catch e:
        println(e)
        return
    println(value)

fn show_float(text: &string):
    let value = float(text) catch e:
        println(e)
        return
    println(value)

fn main() -> !string:
    let ints: [string] = [" 12\n", "\u3000-7\t", "1_000", "+1_2_3", "-9_223_372_036_854_775_808", "9_223_372_036_854_775_808", "_1", "1_", "1__0", " ", "1 2", "\u200b1"]
    for text in &ints:
        show_int(text)
    let floats: [string] = [" 1.5\n", "1_0.2_5", "-1_0e-0_1", "1_.5", "1._5", "1e_1", "\u3000"]
    for text in &floats:
        show_float(text)
    let text = "a\u3000b\x0b\x1cc\x85d "
    println(text.split())
    for word in text.split():
        print(word)
    println("[" + " x\x0b".strip() + "]")
    println("[" + "\xa0x\u200a".lstrip() + "]")
    println("[" + "é\u3000\u2029".rstrip() + "]")
    println("[" + "\u200bx".strip() + "]")
    println("\x0b\x1c\u2028\u3000".isspace())
    println("".isspace())
    println("\u200b".isspace())
    println("a ".isspace())
    println(re.sub(r"(a)", r"\g<1>\g<1>", "a")?)
    println(re.sub(r"(a)", r"\g<1_0>", "a") catch e: e)
"#,
    );
    assert_eq!(
        stdout(&output),
        "12\n-7\n1000\n123\n-9223372036854775808\ninteger out of range: 9_223_372_036_854_775_808\n\
invalid integer: _1\ninvalid integer: 1_\ninvalid integer: 1__0\ninvalid integer:  \n\
invalid integer: 1 2\ninvalid integer: \u{200b}1\n\
1.5\n10.25\n-1.0\ninvalid float: 1_.5\ninvalid float: 1._5\ninvalid float: 1e_1\ninvalid float: \u{3000}\n\
[\"a\", \"b\", \"c\", \"d\"]\na\nb\nc\nd\n[x]\n[x\u{200a}]\n[é]\n[\u{200b}x]\ntrue\nfalse\nfalse\nfalse\n\
aa\nno group named 1_0\n"
    );
}

#[test]
fn string_search_replace_and_case() {
    let case = Case::new("text", "helpers");
    let output = case.run(
        "use std/string\nfn main():\n    let s = \"a-b-a-b\"\n    println(string.find_from(&s, \"a\", 1))\n    println(string.find_from(&s, \"a\", 3))\n    println(string.find_from(&s, \"z\", 0))\n    println(string.find_from(&s, \"\", 7))\n    println(string.starts_with(&s, \"a-\"))\n    println(string.starts_with(&s, \"b\"))\n    println(string.ends_with(&s, \"-b\"))\n    println(string.ends_with(\"\", \"x\"))\n    println(string.contains(&s, \"b-a\"))\n    println(string.contains(&s, \"c\"))\n    println(string.replace(&s, \"-\", \" + \"))\n    println(string.replace(&s, \"a-b\", \"\"))\n    println(string.replace(&s, \"\", \"x\"))\n    println(string.replace(\"中中\", \"中\", \"文\"))\n    println(string.lower(\"Hello, 世界 ABC\"))\n    println(string.upper(\"Hello, 世界 abc\"))\n",
    );
    assert_eq!(
        stdout(&output),
        "4\n4\n-1\n7\ntrue\nfalse\ntrue\nfalse\ntrue\nfalse\na + b + a + b\n-\na-b-a-b\n文文\nhello, 世界 abc\nHELLO, 世界 ABC\n"
    );
    // 与 Python 相同：起点超过末尾时找不到，不报错。
    let output = case.run("use std/string\nfn main():\n    let s = \"ab\"\n    println(string.find_from(&s, \"a\", 3))\n");
    assert_eq!(stdout(&output), "-1\n");
}

/// 按字符处理：chars/codepoints/from_code/bytes/from_bytes/repeat/count/pad_left/pad_right。
#[test]
fn characters_bytes_and_padding() {
    let case = Case::new("text", "characters");
    let source = include_str!("../../examples/values/chars.zm");
    assert_eq!(
        stdout(&case.run(source)),
        "9\n!好你 kamaZ\n20320 97\n好!\nIBM 97 90\n195 169\né\nababab\n2\n|amy   |  30|\n|李雷    |  20|\n|bob   |  30|\n"
    );
    let output = case.run("use std/string\nfn main():\n    println(string.repeat(\"x\", -2) == \"\")\n    println(string.count(\"aaaa\", \"aa\"))\n    println(string.count(\"你好\", \"\"))\n    let empty = string.chars(\"\")\n    println(empty.len())\n    println(string.pad_left(\"long\", 2))\n");
    assert_eq!(stdout(&output), "true\n2\n3\n0\nlong\n");
    for (body, message) in [
        ("println(string.from_code(55296))", "zam: invalid code point"),
        ("println(string.from_code(-1))", "zam: invalid code point"),
        (
            "let bytes: [i64] = [256]\n    let s = string.from_bytes(&bytes) catch e:\n        println(e)\n        return\n    println(s)",
            "",
        ),
    ] {
        let source = format!("use std/string\nfn main():\n    {body}\n");
        let output = case.run(&source);
        if message.is_empty() {
            assert_eq!(stdout(&output), "byte out of range\n");
        } else {
            assert!(!output.status.success(), "accepted {source}");
            assert!(String::from_utf8_lossy(&output.stderr).contains(message));
        }
    }
    let output = case.run("use std/string\nfn main() -> !string:\n    let bytes: [i64] = [228, 189]\n    println(string.from_bytes(&bytes)?)\n");
    assert!(String::from_utf8_lossy(&output.stderr).contains("invalid UTF-8"));
}
