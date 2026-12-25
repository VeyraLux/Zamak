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

fn stderr(output: &std::process::Output) -> String {
    String::from_utf8_lossy(&output.stderr).replace("\r\n", "\n")
}

/// 标准库模块不用写 `use`；同名的参数、变量和自己的模块优先。
#[test]
fn standard_modules_need_no_import() {
    let case = Case::new("std", "automatic");
    let output = case.run(include_str!("../../examples/values/standard_modules.zm"));
    assert_eq!(
        stdout(&output),
        "1.414 2\n[1, true, null]\n2026-02-01\nnotes/today.txt has 15 characters\n"
    );
    // 名字当局部变量、循环变量、匿名函数参数用时，是那个值上的方法。
    let output = case.run(
        r#"fn main():
    let json = "x"
    println(json.upper())
    for time in ["a", "b"]:
        println(time.upper())
    println(sorted(["bb", "a"], key=fn(path): path.len()))
"#,
    );
    assert_eq!(stdout(&output), "X\nA\nB\n['a', 'bb']\n");

    // 自己的 time.zm 盖过标准库的 time；自己的模块仍要写 use。
    std::fs::create_dir_all(case.path("src")).unwrap();
    std::fs::write(
        case.path("zam.toml"),
        "[project]\nname = \"demo\"\nentry = \"src/main.zm\"\nmodules = \"src\"\n",
    )
    .unwrap();
    std::fs::write(
        case.path("src/time.zm"),
        "use words\n\npub fn noon() -> string: words.shout(\"noon\")\n",
    )
    .unwrap();
    std::fs::write(
        case.path("src/words.zm"),
        "pub fn shout(text: &string) -> string: text.upper()\n",
    )
    .unwrap();
    let run = |main: &str| {
        std::fs::write(case.path("src/main.zm"), main).unwrap();
        std::process::Command::new(env!("CARGO_BIN_EXE_zam"))
            .arg("run")
            .arg(case.path(""))
            .env("ZAMAK_CACHE_DIR", case.path("cache"))
            .env("ZAMAK_LANG", "en")
            .output()
            .unwrap()
    };
    let output = run("use time\n\nfn main():\n    println(time.noon())\n");
    assert_eq!(stdout(&output), "NOON\n");
    let output = run("use time\n\nfn main():\n    println(words.shout(time.noon()))\n");
    assert!(
        stderr(&output).contains("words.shout requires use words; add `use words`"),
        "{}",
        stderr(&output)
    );
}

/// 找不到模块时，报错直接说该写什么。
#[test]
fn import_errors_say_what_to_write_instead() {
    let case = Case::new("std", "imports");
    for (source, message) in [
        (
            "import os\n\nfn main(): pass\n",
            "missing module os; use fs for files",
        ),
        (
            "from dataclasses import dataclass\n\nfn main(): pass\n",
            "a struct already has a constructor",
        ),
        (
            "fn main():\n    println(sys.argv())\n",
            "no variable or module is named sys; use env.args()",
        ),
        (
            "from math import sqrt\n\nfn main(): pass\n",
            "such as math.f()",
        ),
        ("import json as j\n\nfn main(): pass\n", "write import json"),
        (
            "use json\n\nfn main(): pass\n",
            "standard library modules need no `use`",
        ),
        (
            "use greeting\n\nfn main(): pass\n",
            "your own modules are .zm files next to this one",
        ),
        (
            "fn main():\n    println(time.now())\n",
            "unknown function time.now; the functions of time are iso_local",
        ),
        (
            "fn main() -> !string:\n    let json = json.loads(\"1\")?\n",
            "give the variable another name",
        ),
    ] {
        let output = case.run(source);
        assert!(!output.status.success(), "{source}");
        assert!(
            stderr(&output).contains(message),
            "{source}{}",
            stderr(&output)
        );
    }
}

#[test]
fn hashlib_and_base64_match_python() {
    let case = Case::new("std", "hashing");
    let output = case.run(include_str!("../../examples/values/hashing.zm"));
    assert_eq!(
        stdout(&output),
        "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824\n\
5d41402abc4b2a76b9719d911017c592\n\
88aab3ede8d3adf94d26ab90d3bafd4a2083070c3bcce9c014ee04a443847c0b\n\
aGVsbG8=\nhello\n-_8=\n"
    );
    // 补位的边界（55、56、64 字节）与空输入，期望值来自 Python 的 hashlib。
    let output = case.run(
        "use std/hashlib\nuse std/base64\n\nfn main() -> !string:\n    println(hashlib.sha256(b\"\").hex())\n    println(hashlib.sha1(\"a\".repeat(55).encode()).hex())\n    println(hashlib.md5(\"a\".repeat(56).encode()).hex())\n    println(hashlib.sha256(\"a\".repeat(64).encode()).hex())\n    base64.b64decode(\"abc\") catch e:\n        println(e)\n    base64.b64decode(\"ab!c\") catch e:\n        println(e)\n",
    );
    assert_eq!(
        stdout(&output),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855\n\
c1c8bbdc22796e28c0e15163d20899b65621d65a\n\
3b0c8ac703f828b04c6c197006d17218\n\
ffe054fe7ae0cb6dc65c3af9b61d5209f439851db43d0ba5997337df154668eb\n\
invalid base64: incorrect padding\ninvalid base64 character at position 2\n"
    );
}

#[test]
fn json_reads_writes_and_reports_positions() {
    let case = Case::new("std", "json");
    let output = case.run(include_str!("../../examples/values/json.zm"));
    assert_eq!(
        stdout(&output),
        "Ada\n37\nZamak\n['name', 'langs', 'age', 'admin']\n\
{\"ok\": true, \"count\": 3, \"tags\": [\"a\", null]}\n\
{\n  \"ok\": true,\n  \"count\": 3,\n  \"tags\": [\n    \"a\",\n    null\n  ]\n}\n\
invalid JSON at position 6: expected a value\n"
    );
    let output = case.run(
        "use std/json\n\nfn main() -> !string:\n    let doc = json.loads(r\"\"\"{\"k\": \"\\u00e9\\ud83d\\ude00\\n\\\"q\\\"\", \"n\": -1.5e2, \"e\": [], \"o\": {}}\"\"\")?\n    println(json.dumps(doc)?)\n    println(doc.get(\"n\")?.as_f64()?)\n    for bad in [\"[1, 2,]\", \"01\", \"tru\", r\"\"\"\"abc\"\"\", \"[1] 2\", \"\"]:\n        json.loads(bad) catch e:\n            println(e)\n",
    );
    assert_eq!(
        stdout(&output),
        "{\"k\": \"é😀\\n\\\"q\\\"\", \"n\": -150.0, \"e\": [], \"o\": {}}\n-150.0\n\
invalid JSON at position 6: expected a value\n\
invalid JSON at position 1: extra data after the value\n\
invalid JSON at position 3: expected true\n\
invalid JSON at position 4: unterminated string\n\
invalid JSON at position 4: extra data after the value\n\
invalid JSON at position 0: expected a value, found the end of the text\n"
    );
}

#[test]
fn regular_expressions_follow_python_and_run_in_linear_time() {
    let case = Case::new("std", "regex");
    let output = case.run(include_str!("../../examples/values/regex.zm"));
    assert_eq!(
        stdout(&output),
        "2026-10-23: disk full\n2026-10-25: fan\n['2026', '2026', '2026']\non 23/10/2026\n\
['a', 'b', 'c']\nemail ada@example.com\n['Zamak', 'reads', 'Python']\n"
    );
    // 期望值来自 Python 的 re。最后一个表达式在回溯引擎里要指数时间。
    let output = case.run(
        "use std/re\n\nfn main() -> !string:\n    println(re.findall(r\"a*\", \"baa\")?)\n    println(re.sub(r\"x*\", \"-\", \"abc\")?)\n    println(re.split(r\"(-)\", \"1-2\")?)\n    println(re.findall(r\"\\bcat\\b\", \"Cat concat cat\", re.IGNORECASE)?)\n    println(re.findall(r\"世.\", \"你好世界\")?)\n    println(re.escape(\"a.b*c\"))\n    println(re.search(r\"(a+)+$\", \"a\".repeat(3000) + \"b\")? == Option.None)\n    for bad in [r\"(a\", r\"a\\1\", r\"(?=a)\", r\"a**\", r\"[z-a]\"]:\n        re.compile(bad) catch e:\n            println(e)\n",
    );
    assert_eq!(
        stdout(&output),
        "['', 'aa', '']\n-a-b-c-\n['1', '-', '2']\n['Cat', 'cat']\n['世界']\na\\.b\\*c\nTrue\n\
invalid regular expression at position 2: missing ) to close a group\n\
invalid regular expression at position 3: backreferences such as \\1 are not supported; Zamak matches in linear time\n\
invalid regular expression at position 3: lookahead, lookbehind and other (?...) groups are not supported\n\
invalid regular expression at position 3: multiple repeat, such as a**\n\
invalid regular expression at position 4: bad character range in a class\n"
    );
}

#[test]
fn processes_run_capture_and_fail_cleanly() {
    let case = Case::new("std", "process");
    // 子进程用 zam 自己：不依赖测试机上装了什么。
    let zam = env!("CARGO_BIN_EXE_zam").replace('\\', "/");
    std::fs::write(
        case.path("upper.zm"),
        "use std/io\n\nfn main() -> !string:\n    println(io.read_all()?.upper())\n",
    )
    .unwrap();
    let upper = case
        .path("upper.zm")
        .display()
        .to_string()
        .replace('\\', "/");
    let version = env!("CARGO_PKG_VERSION");
    let source = format!(
        "use std/process\n\nfn main() -> !string:\n    let version = process.run([r\"{zam}\", \"--version\"])?\n    println(version.code)\n    println(version.stdout.trim() == \"{version}\")\n    let shout = process.check_output([r\"{zam}\", \"run\", r\"{upper}\"], input=\"quiet please\")?\n    println(shout.trim())\n    process.check_output([r\"{zam}\", \"no-such-command\"]) catch e:\n        println(e.starts_with(\"{zam} exited with code\"))\n    process.run([\"zamak-no-such-program\"]) catch e:\n        println(e)\n    process.run([]) catch e:\n        println(e)\n    println(process.call([r\"{zam}\", \"--version\"])?)\n"
    );
    let output = case.run(&source);
    let text = stdout(&output);
    assert!(
        text.starts_with("0\nTrue\nQUIET PLEASE\nTrue\ncannot run zamak-no-such-program: program not found\nprocess: the argument list is empty; put the program first\n"),
        "{text}\n{}",
        stderr(&output)
    );
    assert!(text.ends_with("\n0\n"), "{text}");
}

#[test]
fn process_decodes_windows_ansi_and_preserves_utf8() {
    let case = Case::new("std", "process-encoding");
    let child_src = case.path("utf8_child.zm");
    std::fs::write(
        &child_src,
        concat!(
            "use std/io\n\n",
            "fn main():\n",
            "    println(r\"\"\"{\"ok\": true, \"output_dir\": \"C:\\\\Users\\\\示例用户\\\\Desktop\\\\cut\\\\output\"}\"\"\")\n",
            "    io.eprintln(\"警告：UTF-8 错误输出\")\n",
        ),
    )
    .unwrap();
    let zam = env!("CARGO_BIN_EXE_zam").replace('\\', "/");
    let child_path = child_src.display().to_string().replace('\\', "/");
    let utf8_runner = concat!(
        "use std/json\n",
        "use std/process\n\n",
        "fn main() -> !string:\n",
        "    let res = process.run([r\"{zam}\", \"run\", r\"{child_path}\"])?\n",
        "    println(res.code)\n",
        "    let doc = json.loads(res.stdout.trim())?\n",
        "    println(doc.get(\"output_dir\")?.as_str()?)\n",
        "    println(res.stderr.trim().ends_with(\"警告：UTF-8 错误输出\"))\n",
    )
    .replace("{zam}", &zam)
    .replace("{child_path}", &child_path);
    let output = case.run(&utf8_runner);
    assert_eq!(
        stdout(&output),
        "0\nC:\\Users\\示例用户\\Desktop\\cut\\output\nTrue\n"
    );

    if cfg!(windows) {
        let helper = case.path("ansi_helper");
        std::fs::create_dir_all(helper.join("c")).unwrap();
        std::fs::create_dir_all(helper.join("src")).unwrap();
        std::fs::write(
            helper.join("zam.toml"),
            "[project]\nname = \"ansi_helper\"\nentry = \"src/main.zm\"\nmodules = \"src\"\n\n[native]\nsources = [\"c/emit.c\"]\n",
        )
        .unwrap();
        std::fs::write(
            helper.join("c/emit.c"),
            r#"#include <windows.h>
#include <stdint.h>
#include <stdio.h>

int64_t helper_acp(void) {
    return (int64_t)GetACP();
}

void emit_ansi(void) {
    UINT acp = GetACP();
    const wchar_t *wout = acp == 936
        ? L"{\"ok\": true, \"output_dir\": \"C:\\\\Users\\\\\u793a\u4f8b\u7528\u6237\\\\Desktop\\\\cut\\\\output\"}\n"
        : L"{\"ok\": true, \"label\": \"caf\u00e9\"}\n";
    const wchar_t *werr = acp == 936
        ? L"\u8b66\u544a\uff1a\u4e2d\u6587\u8def\u5f84\n"
        : L"erreur: caf\u00e9\n";
    char out[512];
    char err[256];
    int nout = WideCharToMultiByte(CP_ACP, 0, wout, -1, out, (int)sizeof out, NULL, NULL);
    int nerr = WideCharToMultiByte(CP_ACP, 0, werr, -1, err, (int)sizeof err, NULL, NULL);
    if (nout > 1) fwrite(out, 1, (size_t)(nout - 1), stdout);
    if (nerr > 1) fwrite(err, 1, (size_t)(nerr - 1), stderr);
}
"#,
        )
        .unwrap();
        std::fs::write(
            helper.join("src/main.zm"),
            "extern fn helper_acp() -> i64\nextern fn emit_ansi()\n\nfn main():\n    emit_ansi()\n",
        )
        .unwrap();
        let build = std::process::Command::new(env!("CARGO_BIN_EXE_zam"))
            .arg("build")
            .arg(".")
            .current_dir(&helper)
            .env("ZAMAK_CACHE_DIR", case.path("cache"))
            .env("ZAMAK_LANG", "en")
            .output()
            .unwrap();
        assert!(build.status.success(), "{}", stderr(&build));
        let build_err = stderr(&build);
        let exe_rel = build_err
            .lines()
            .find_map(|line| line.strip_prefix("OUTPUT "))
            .unwrap_or_else(|| panic!("no OUTPUT line in {build_err}"))
            .trim();
        let exe_path = helper
            .join(exe_rel)
            .display()
            .to_string()
            .replace('\\', "/");

        let acp_runner = concat!(
            "use std/json\n",
            "use std/process\n\n",
            "fn main() -> !string:\n",
            "    let res = process.run([r\"{exe_path}\"])?\n",
            "    println(res.code)\n",
            "    let doc = json.loads(res.stdout.trim())?\n",
            "    if doc.keys().contains(\"output_dir\"):\n",
            "        println(\"cp936\")\n",
            "        println(doc.get(\"output_dir\")?.as_str()?)\n",
            "    else:\n",
            "        println(\"other\")\n",
            "        println(doc.get(\"label\")?.as_str()?)\n",
            "    println(res.stderr.trim())\n",
            "    let out = process.check_output([r\"{exe_path}\"])?\n",
            "    println(out.trim() == res.stdout.trim())\n",
        )
        .replace("{exe_path}", &exe_path);
        let output = case.run(&acp_runner);
        let text = stdout(&output);
        if text.contains("cp936\n") {
            assert_eq!(
                text,
                "0\ncp936\nC:\\Users\\示例用户\\Desktop\\cut\\output\n警告：中文路径\nTrue\n"
            );
        } else {
            assert_eq!(text, "0\nother\ncafé\nerreur: café\nTrue\n");
        }
    }
}

#[test]
fn raw_triple_quoted_and_unicode_strings() {
    let case = Case::new("std", "strings");
    let output = case.run(
        "fn main():\n    println(r\"C:\\new\\{x}\")\n    println(f\"\"\"say \"hi\" {1 + 1}\"\"\")\n    println(r\"\"\"{\"a\": \"\\n\"}\"\"\")\n    println(\"\\u00e9\\U0001F600\")\n",
    );
    assert_eq!(
        stdout(&output),
        "C:\\new\\{x}\nsay \"hi\" 2\n{\"a\": \"\\n\"}\né😀\n"
    );
    let output = case.run("fn main():\n    println(b\"\\u00e9\")\n");
    assert!(stderr(&output).contains("bytes literals take \\xNN escapes, not \\u"));
    let output = case.run("fn main():\n    println(\"\"\"open\n");
    assert!(stderr(&output).contains("unterminated triple-quoted string literal"));
}

#[test]
fn bigint_matches_python() {
    // 期望值是 Python 的 int 对同样输入的结果。
    let case = Case::new("std", "bigint");
    let output = case.run(include_str!("../../examples/values/bigint.zm"));
    assert_eq!(
        stdout(&output),
        concat!(
            "-121932631137021795226185032733622923332237463801111263526900\n",
            "-864197532086419753208641975320\n",
            "1111111110111111111011111111100\n",
            "-9\n",
            "123456780012345678001234567800\n",
            "-17636684144620811271604938270\n",
            "0\n",
            "1606938044258990275541962092341162602522202993782792835301376\n",
            "265252859812191058636308480000000\n",
            "15511210043330985984000000 has 26 digits\n",
            "False\n",
            "True\n",
            "-9223372036854775808\n",
            "9223372036854775807\n",
            "9223372036854775808 does not fit in i64\n",
            "not an integer: 12x3\n",
            "True\n",
            "1560\n",
        )
    );
    // 除以 0 与负指数和整数一样让程序停下。
    let output = case
        .run("use std/bigint\nfn main():\n    println(bigint.from_int(1) // bigint.from_int(0))\n");
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("division by zero"),
        "{}",
        stderr(&output)
    );
    let output = case.run("use std/bigint\nfn main():\n    println(bigint.from_int(2).pow(-1))\n");
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("negative exponent"),
        "{}",
        stderr(&output)
    );
}

#[test]
fn datetime_matches_python() {
    // 期望值是 Python 的 datetime 对同样输入的输出。
    let case = Case::new("std", "datetime");
    let output = case.run(include_str!("../../examples/values/dates.zm"));
    assert_eq!(
        stdout(&output),
        "2026-11-01\n6\n305\n2026-12-31\n2025-09-27\n976\nThu Thursday Feb February 29/02/24 060\n1970-01-01\n1969-12-31\n-135080\n2026-11-01T08:05:09.250000+08:00\n1793491509.25\n2026-11-01T00:05:09.250000+00:00\n2026-11-01 08:05:09 08AM +0800 250000 %\n2023-11-14T22:13:20.500000+00:00\n2023-11-15T22:13:20.500000+00:00\n2026-11-01T23:59:00+00:00\nday is out of range for 2023-02: 29\nnot an ISO date (YYYY-MM-DD): 2026/11/01\n29\nFalse\n2 309 250000\n173109.25\n-3 86090 750000\n2026-10-30T09:30:00+08:00\n2026-10-30T08:00:00+08:00\nTrue True\nTrue\n54\n2026-10-30T08:00:00+08:00\n10800.0\n2026-02-28 2026-02-27\n2026-11-30\n2028-02-29\nday is out of range for 2026-02: 31\n2026-11-01T00:00:00+08:00\n2026-11-01T08:05:09.250000+00:00\n"
    );
}

#[test]
fn datetime_replace_rejects_what_does_not_exist() {
    // Python's replace raises ValueError for a date or time that doesn't exist; it
    // never moves to another day. Each case is one call.
    let case = Case::new("std", "datetime-replace");
    let output = case.run(
        r#"use std/datetime

fn main() -> !string:
    let d = datetime.date(2024, 2, 29)?
    let t = datetime.datetime_from_iso("2026-11-01T08:05:09+08:00")?
    d.replace(year=2025) catch e: println(e)
    d.replace(month=13) catch e: println(e)
    d.replace(year=0) catch e: println(e)
    t.replace(hour=24) catch e: println(e)
    t.replace(second=-1) catch e: println(e)
    t.replace(microsecond=1000000) catch e: println(e)
    t.replace(offset=86400) catch e: println(e)
    println(t.replace(offset=-86399)?.isoformat())
    let lmt = t.replace(offset=29143)?
    let compact = lmt.strftime("%z")
    println(f"{lmt.isoformat()} {compact}")
    println(d.replace()?.isoformat())
"#,
    );
    assert_eq!(
        stdout(&output),
        concat!(
            "day is out of range for 2025-02: 29\n",
            "month must be in 1..12, not 13\n",
            "year 0 is out of range (1..9999)\n",
            "time out of range: 24:05:09\n",
            "time out of range: 08:05:-1\n",
            "microsecond must be in 0..999999, not 1000000\n",
            "offset must be strictly between -86400 and 86400 seconds, not 86400\n",
            "2026-11-01T08:05:09-23:59:59\n",
            "2026-11-01T08:05:09+08:05:43 +080543\n",
            "2024-02-29\n",
        ),
        "{}",
        stderr(&output)
    );
}

#[test]
fn datetime_keeps_years_from_1_to_9999() {
    // 同 Python：年份只能是 1 到 9999，ISO 文本的每一段只能是 ASCII 数字，越界的加减停下程序。
    let case = Case::new("std", "datetime-range");
    let output = case.run(
        r#"use std/datetime

fn main():
    for y in [0, -5, 10000, 1, 9999]:
        let d = datetime.date(y, 1, 1) catch e:
            println(e)
            continue
        println(d.isoformat())
    for text in ["+123-01-01", "0000-01-01", " 2024-01-01 ", "2024-01-0x"]:
        let d = datetime.date_from_iso(text) catch e:
            println(e)
            continue
        println(d.isoformat())
    for text in ["2026-11-01T8:05", "2026-11-01T08:05+24:00", "2026-11-01T08:05+08x00", "2026-11-01T08:05:09.1234567+08:00", "2026-11-01T08:05+23:59"]:
        let t = datetime.datetime_from_iso(text) catch e:
            println("bad")
            continue
        println(t.isoformat())
    let t = datetime.datetime(9999, 12, 31, 23) catch e: return
    println(t.date().add_days(-1).isoformat())
"#,
    );
    assert_eq!(
        stdout(&output),
        concat!(
            "year 0 is out of range (1..9999)\n",
            "year -5 is out of range (1..9999)\n",
            "year 10000 is out of range (1..9999)\n",
            "0001-01-01\n",
            "9999-01-01\n",
            "not an ISO date (YYYY-MM-DD): +123-01-01\n",
            "year 0 is out of range (1..9999)\n",
            "2024-01-01\n",
            "not an ISO date (YYYY-MM-DD): 2024-01-0x\n",
            "bad\nbad\nbad\n",
            "2026-11-01T08:05:09.123456+08:00\n",
            "2026-11-01T08:05:00+23:59\n",
            "9999-12-30\n",
        ),
        "{}",
        stderr(&output)
    );
    for body in [
        "let d = datetime.date(9999, 12, 31)?\n    println(d.add_days(1).isoformat())",
        "let d = datetime.date(1, 1, 1)?\n    println((d - datetime.timedelta(days=1)).isoformat())",
        "let t = datetime.datetime_from_iso(\"0001-01-01T00:00+08:00\")?\n    println(t.to_utc().isoformat())",
    ] {
        let source = format!("use std/datetime\n\nfn main() -> !string:\n    {body}\n");
        let output = case.run(&source);
        assert!(!output.status.success(), "accepted {source}");
        assert!(
            stderr(&output).contains("zam: date value out of range: years go from 1 to 9999"),
            "{source}: {}",
            stderr(&output)
        );
    }
}

#[test]
fn sqlite_stores_and_reads_structs_exactly() {
    let case = Case::new("std", "sqlite");
    let output = case.run(include_str!("../../examples/values/sqlite.zm"));
    assert_eq!(
        stdout(&output),
        concat!(
            "2\n",
            "1 milk pinned=False body=2 L\n",
            "2 rent pinned=True body=None\n",
            "updated 1\n",
            "2\n",
            "9007199254740993\n",
            "error: no such table: nope\n",
            "error: wrong number of parameters: the statement takes 1, but 0 were given\n",
            "error: the SQL text has more than one statement; use execute_script for several\n",
            "error: :name: the value has no field name\n",
            "error: in the query result: [0].id: the value is not a number\n",
        ),
        "{}",
        stderr(&output)
    );
    // 列表字段没有对应的列类型：直接报错，不悄悄转成文字。
    let output = case.run("use std/sqlite\n\nstruct T:\n    tags: [string]\n\nfn main() -> !string:\n    let db = sqlite.connect(\":memory:\")?\n    db.execute_script(\"CREATE TABLE t (tags TEXT)\")?\n    db.execute_named(\"INSERT INTO t VALUES (:tags)\", &T(tags: [\"a\"])) catch e:\n        println(e)\n");
    assert_eq!(
        stdout(&output),
        "a list can't go in one column; store json.encode(...) in a string field, or use a second table\n",
        "{}",
        stderr(&output)
    );
}

#[test]
fn cli_reads_options_from_struct_fields() {
    let case = Case::new("std", "cli");
    let output = case.run(include_str!("../../examples/values/cli.zm"));
    assert_eq!(
        stdout(&output),
        concat!(
            "all=True dry=False due=None tag=['a', 'b'] count=3 ratio=None args=['x', 'y']\n",
            "all=False dry=True due=2026-11-01 tag=[] count=7 ratio=0.5 args=['--not-an-option']\n",
            "error: --count needs a whole number, not abc\n",
            "error: --count is required\n",
            "error: --count is given more than once\n",
            "error: unknown option --nope; see --help for the options\n",
            "error: --count needs a value\n",
            "error: --all is a switch and takes no value\n",
            "error: unknown option -x; options are written --name, see --help\n",
            "usage: main [options] [ARGS...]\n\noptions:\n  --all\n  --dry-run\n  --due VALUE\n  --tag VALUE  (can repeat)\n  --count N  (required)\n  --ratio X\n  -h, --help  show this help\n",
        ),
        "{}",
        stderr(&output)
    );
    // 有默认值的字段可以不写；默认打开的开关用 --no- 关掉。
    let output = case.run("use std/cli\n\nstruct Options:\n    name: string\n    port: i64 = 8080\n    color: bool = true\n    dry_run: bool = false\n    tag: [string] = [\"new\"]\n    user: Option[string] = \"me\"\n    args: [i64] = [1, 2]\n\nfn show(argv: [string]):\n    let o: Options = cli.parse(argv) catch e:\n        print(\"error:\", e)\n        return\n    print(o)\n\nfn main():\n    show([\"--name\", \"a\"])\n    show([\"--name=a\", \"--port\", \"1\", \"--no-color\", \"--dry-run\", \"--tag\", \"x\", \"--tag\", \"y\", \"--user\", \"u\", \"7\"])\n    show([\"--port\", \"1\"])\n    show([\"--name\", \"a\", \"--no-dry-run\"])\n    show([\"--help\"])\n");
    assert_eq!(
        stdout(&output),
        concat!(
            "Options(name='a', port=8080, color=True, dry_run=False, tag=['new'], user='me', args=[1, 2])\n",
            "Options(name='a', port=1, color=False, dry_run=True, tag=['x', 'y'], user='u', args=[7])\n",
            "error: --name is required\n",
            "error: unknown option --no-dry-run; see --help for the options\n",
            "usage: main [options] [ARGS...]\n\noptions:\n  --name VALUE  (required)\n  --port N  (default: 8080)\n  --no-color\n  --dry-run\n  --tag VALUE  (default: [\"new\"])\n  --user VALUE  (default: \"me\")\n  -h, --help  show this help\n",
        ),
        "{}",
        stderr(&output)
    );
    // parse_or_exit 读真正的命令行：对的时候照常往下走，错的时候打印到标准错误并以 2 退出。
    let file = case.path("tool.zm");
    std::fs::write(&file, "use std/cli\nuse std/env\n\nstruct Options:\n    name: string\n    loud: bool\n\nfn main():\n    let o: Options = cli.parse_or_exit(env.args())\n    println(if o.loud: o.name.upper() else: o.name)\n").unwrap();
    let run = |args: &[&str]| {
        std::process::Command::new(env!("CARGO_BIN_EXE_zam"))
            .arg("run")
            .arg(&file)
            .arg("--")
            .args(args)
            .env("ZAMAK_CACHE_DIR", case.path("cache"))
            .env("ZAMAK_LANG", "en")
            .output()
            .unwrap()
    };
    let ok = run(&["--name", "ada", "--loud"]);
    assert_eq!(stdout(&ok), "ADA\n");
    let bad = run(&["--loud"]);
    assert_eq!(bad.status.code(), Some(2));
    assert!(
        stderr(&bad).contains("main: error: --name is required"),
        "{}",
        stderr(&bad)
    );
    // 字段类型读不了时说清楚。
    let output = case.run("use std/cli\n\nstruct Bad:\n    when: {string: i64}\n\nfn main():\n    let none: [string] = []\n    let b: Bad = cli.parse(none) catch e:\n        println(e)\n        return\n");
    assert!(stdout(&output).contains("the field when can't be read from the command line"));
}

#[test]
fn json_converts_structs_lists_maps_options_and_enums() {
    let case = Case::new("std", "json-structs");
    let output = case.run(include_str!("../../examples/values/json_structs.zm"));
    assert_eq!(
        stdout(&output),
        concat!(
            "[{\"id\": 1, \"text\": \"write\", \"done\": false, \"tags\": [\"work\"], \"due\": \"2026-11-01\", \"shape\": {\"type\": \"Circle\", \"r\": 1.5}, \"scores\": {\"a\": 1}}, {\"id\": 2, \"text\": \"milk\", \"done\": true, \"tags\": [], \"due\": null, \"shape\": \"Empty\", \"scores\": {}}]\n",
            "True\n",
            "Task(id=3, text='x', done=False, tags=['a', 'b'], due=None, shape=Shape.Rect(2.0, 3.0), scores={})\n",
            "error: [0].tags[1]: the JSON value is not a string\n",
            "error: [0].id: the JSON number 1.5 is not an integer\n",
            "error: [0].shape.h: missing\n",
            "error: the JSON value is not an array\n",
            "[[1, 2], [3]]\n",
            "{\n  \"1\": \"one\",\n  \"2\": \"two\"\n}\n"
        )
    );
    // 整数与浮点数分开：读回来类型不变，超出 i64 的整数报错。
    let output = case.run("use std/json\n\nstruct R:\n    n: i64\n    x: f64\n\nfn main() -> !string:\n    let r: R = json.decode(r\"\"\"{\"n\": 9007199254740993, \"x\": 3}\"\"\")?\n    println(r.n)\n    println(json.encode(r)?)\n    println(json.dumps(json.loads(\"[1, 1.0, 2.5e3]\")?)?)\n    let big = json.loads(\"99999999999999999999\") catch e:\n        println(e)\n        return\n");
    assert_eq!(
        stdout(&output),
        "9007199254740993\n{\"n\": 9007199254740993, \"x\": 3.0}\n[1, 1.0, 2500.0]\ninvalid JSON at position 20: the integer 99999999999999999999 doesn't fit in i64\n",
        "{}",
        stderr(&output)
    );
    // 函数值没法写成 JSON：在编译时报错。
    let output = case.run("use std/json\n\nstruct S:\n    f: fn(i64) -> i64\n\nfn twice(n: i64) -> i64: n * 2\n\nfn main() -> !string:\n    println(json.encode(S(f: twice))?)\n");
    assert!(stderr(&output).contains("cannot be converted to or from JSON"));
}

#[test]
fn json_rejects_nan_and_infinity_with_a_location() {
    // JSON has no NaN or infinity. Writing null would change the value on the
    // way back in, so dumps and encode fail and say where the value is (#12).
    let case = Case::new("std", "json-nan");
    let source = r#"use std/json
use std/math
use std/http

struct P:
    name: string
    due: f64

fn main() -> !string:
    println(json.dumps(json.Json.Float(1.5))?)
    for v in [math.nan, math.inf, -math.inf]:
        json.dumps(json.Json.Float(v)) catch e:
            println(e)
    let ps = [P(name: "a", due: 1.0), P(name: "b", due: math.nan)]
    json.encode(ps) catch e:
        println(e)
    let mut m: {string: [f64]} = {}
    m["xs"] = [1.0, -math.inf]
    json.encode(m, indent=2) catch e:
        println(e)
    let r = http.respond_json(200, &ps)
    println(r.status)
    println(math.isnan(math.nan))
    println(math.isinf(-math.inf))
    println(math.isfinite(1.0))
    println(math.isfinite(math.nan))
"#;
    let output = case.run(source);
    let tail = ", and JSON can't represent NaN or infinity; check it with math.isfinite first";
    assert_eq!(
        stdout(&output),
        format!(
            "1.5\nthe value is nan{tail}\nthe value is inf{tail}\nthe value is -inf{tail}\n\
             [1].due: the value is nan{tail}\nxs[1]: the value is -inf{tail}\n500\n\
             True\nTrue\nTrue\nFalse\n"
        ),
        "{}",
        stderr(&output)
    );
}

#[test]
fn explicit_type_args_work_with_json_sqlite_and_cli() {
    let case = Case::new("std", "explicit-type-args");
    let source = r#"
use std/cli
use std/json
use std/sqlite

struct User:
    name: string
    age: i64

struct Row:
    id: i64
    title: string

struct Opts:
    port: i64
    verbose: bool

fn parse_it[T](text: &string) -> T!string:
    json.decode[T](text)?

fn main() -> !string:
    let u = json.decode[User](r"""{"name": "ada", "age": 30}""")?
    let u2 = parse_it[User](r"""{"name": "lin", "age": 28}""")?
    println(f"{u.name}:{u.age} {u2.name}:{u2.age}")

    let db = sqlite.connect(":memory:")?
    db.execute_script("CREATE TABLE items (id INTEGER, title TEXT); INSERT INTO items VALUES (1, 'first');")?
    let rows = db.query[Row]("SELECT id, title FROM items", [])?
    println(f"{rows.len()} {rows[0].id}:{rows[0].title}")

    let argv = ["--port", "8080", "--verbose"]
    let opts = cli.parse[Opts](&argv)?
    println(f"{opts.port} {opts.verbose}")
"#;
    let output = case.run(source);
    assert_eq!(
        stdout(&output),
        "ada:30 lin:28\n1 1:first\n8080 True\n",
        "{}",
        stderr(&output)
    );
}
