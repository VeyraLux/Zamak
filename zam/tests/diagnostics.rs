mod common;

use common::Case;
use std::{fs, process::Command};

#[test]
fn syntax_diagnostics_include_source_and_line() {
    let path = std::env::temp_dir().join(format!("zam-diagnostics-{}.zm", std::process::id()));
    for (source, line, column, message) in [
        (
            "# comment\nfn main():\n    println(`)\n",
            3,
            13,
            "unexpected character",
        ),
        (
            "fn main():\n    println(\"bad\\q\")\n",
            2,
            13,
            "unknown escape \\q in a string; write \\\\ for a backslash",
        ),
        (
            "fn main():\n    println(\"open",
            2,
            13,
            "this string has no closing quote on its line",
        ),
        (
            "fn main():\n    println(\"你好\")\n    println(1\n",
            3,
            12,
            "'(' was never closed",
        ),
        (
            "fn main():\n",
            2,
            1,
            "expected an indented block after the fn line",
        ),
        (
            "fn main(): println(\"你好\") `",
            1,
            26,
            "unexpected character",
        ),
        (
            "fn main():\r\n\tprintln(`)\r\n",
            2,
            1,
            "indentation contains a tab; run `zam fmt`",
        ),
        (
            "fn main():\n    let x = 1\n      println(x)\n",
            3,
            7,
            "unexpected indent",
        ),
        (
            "fn main():\n    if true:\n        println(1)\n  println(2)\n",
            4,
            3,
            "unindent does not match any outer indentation level",
        ),
        (
            "fn main():\nlet x = 1\nif x > 0:\nprintln(x)\n",
            2,
            1,
            "the indentation may have been lost when the code was copied",
        ),
        (
            "fn main() {\n    println(1)\n}\n",
            1,
            11,
            "blocks are indented, not wrapped in braces",
        ),
    ] {
        fs::write(&path, source).unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_zam"))
            .arg("check")
            .arg(&path)
            .env("ZAMAK_LANG", "en")
            .output()
            .unwrap();
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(!output.status.success());
        // 人类可读格式：`error[ZMxxx]: 信息`，下一行 `--> 文件:行:列`，有源码行时带下划线。
        assert!(error.starts_with("error[ZM1"), "{error}");
        assert!(
            error.contains(&format!(
                "--> {}:{line}:{column}
",
                path.display()
            )),
            "{error}"
        );
        assert!(error.contains(message), "{error}");
        if source.lines().nth(line - 1).is_some() {
            assert!(error.contains(" | ") && error.contains('^'), "{error}");
        }
    }
    fs::remove_file(path).unwrap();
}

#[test]
fn semantic_diagnostics_include_line_and_column() {
    let path = std::env::temp_dir().join(format!("zam-semantic-{}.zm", std::process::id()));
    for (source, line, column, message) in [
        (
            "fn main():\n    let a = [1]\n    let b = a\n    println(a)\n",
            4,
            5,
            "use after move",
        ),
        (
            "fn main():\n    let a = [1]\n    if true:\n        let b = a\n        println(a)\n",
            5,
            9,
            "use after move",
        ),
        (
            "fn f() -> string: pass\nfn main(): pass\n",
            1,
            1,
            "missing return: this function returns string, but one path ends without a value",
        ),
        // 泛型函数的匿名函数实参写错了：报函数体里的错，而不是“推断不出 R”。
        (
            "struct P:\n    name: string\nfn apply[T, R](x: &T, f: fn(&T) -> R) -> R:\n    return f(x)\nfn main():\n    let p = P(name=\"a\")\n    let n = apply(&p, fn(q): q.nme)\n",
            7,
            5,
            "unknown field nme",
        ),
        // 两个实参把 T 推成了不同类型：报这个冲突，而不是匿名函数按错的 T 检查出来的错。
        (
            "struct P:\n    name: string\nfn apply[T, R](x: &T, y: &T, f: fn(&T) -> R) -> R:\n    return f(y)\nfn main():\n    let p = P(name=\"a\")\n    let s = \"x\"\n    let r = apply(&s, &p, fn(q): q.name)\n",
            8,
            5,
            "type mismatch: x and y of apply have the same type T, but x is string and y is P",
        ),
    ] {
        fs::write(&path, source).unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_zam"))
            .arg("check")
            .arg(&path)
            .env("ZAMAK_LANG", "en")
            .output()
            .unwrap();
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(!output.status.success(), "accepted {source}");
        assert!(
            error.contains(&format!(
                "{}:{line}:{column}
",
                path.display()
            )),
            "{source}: {error}"
        );
        let text = source.lines().nth(line - 1).unwrap();
        assert!(
            error.contains(&format!(
                "{line} | {text}
"
            )),
            "{source}: {error}"
        );
        assert!(error.contains(message), "{source}: {error}");
    }
    fs::remove_file(path).unwrap();
}

/// 类型检查逐个函数进行：每个出错的函数各报一条，人类可读输出与 JSON 都按位置排序。
#[test]
fn every_failing_function_reports_its_first_error() {
    let path = std::env::temp_dir().join(format!("zam-multi-{}.zm", std::process::id()));
    fs::write(
        &path,
        "fn later():\n    let x: i64 = \"a\"\nfn main():\n    let a = [1]\n    let b = a\n    println(a)\n    println(a)\nfn fine(): pass\n",
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_zam"))
        .arg("check")
        .arg(&path)
        .env("ZAMAK_LANG", "en")
        .output()
        .unwrap();
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success());
    let first = error
        .find(
            ":2:5
",
        )
        .expect(&error);
    let second = error
        .find(
            ":6:5
",
        )
        .expect(&error);
    assert!(first < second, "{error}");
    assert!(
        !error.contains(":7:5"),
        "only the first error per function: {error}"
    );
    assert!(
        error.contains(
            "    println(a)
  |     ^^^^^^^^^^
"
        ),
        "{error}"
    );
    assert!(error.trim_end().ends_with("zam: 2 errors"), "{error}");
    let output = Command::new(env!("CARGO_BIN_EXE_zam"))
        .args(["check", "--json"])
        .arg(&path)
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(stdout.lines().count(), 1, "{stdout}");
    let codes: Vec<_> = stdout
        .match_indices("\"code\":\"")
        .map(|(at, _)| &stdout[at + 8..at + 13])
        .collect();
    assert_eq!(codes, ["ZM200", "ZM301"], "{stdout}");
    assert!(stdout.find("\"line\":2,").unwrap() < stdout.find("\"line\":6,").unwrap());
    fs::remove_file(path).unwrap();
}

#[test]
fn json_diagnostics_are_one_line_and_structured() {
    let path = std::env::temp_dir().join(format!("zam-json-{}.zm", std::process::id()));
    let escaped = path.display().to_string().replace('\\', "\\\\");
    fs::write(&path, "fn main():\n    println(`)\n").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_zam"))
        .args(["check", "--json"])
        .arg(&path)
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    assert!(!output.status.success());
    assert_eq!(stdout.lines().count(), 1, "{stdout}");
    for field in [
        "\"command\":\"check\"",
        "\"ok\":false",
        &format!("\"file\":\"{escaped}\""),
        "\"line\":2",
        "\"column\":13",
        "\"function\":null",
        "\"code\":\"ZM100\"",
        "\"category\":\"syntax\"",
        "\"message\":\"unexpected character '`'\"",
        "\"suggestion\":\"remove or replace the unsupported character\"",
    ] {
        assert!(stdout.contains(field), "{field} missing from {stdout}");
    }
    // 人类可读的那一行仍然在 stderr，stdout 保持是合法 JSON。
    assert!(String::from_utf8_lossy(&output.stderr).contains(&path.display().to_string()));

    fs::write(&path, "fn main():\n    println(1)\n").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_zam"))
        .args(["check", "--json"])
        .arg(&path)
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        "{\"command\":\"check\",\"ok\":true,\"diagnostics\":[]}"
    );

    // 不支持 --json 的命令必须报错，而不是静默忽略。
    let output = Command::new(env!("CARGO_BIN_EXE_zam"))
        .args(["run", "--json"])
        .arg(&path)
        .env("ZAMAK_LANG", "en")
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("--json is only supported"));

    let output = Command::new(env!("CARGO_BIN_EXE_zam"))
        .args(["check", "--json", "--json"])
        .arg(&path)
        .env("ZAMAK_LANG", "en")
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("may be specified once"));
    fs::remove_file(path).unwrap();
}

/// 每段都是真实源码：必须被 `check` 拒绝，并归到表里那一个诊断码。
/// 只断言单元测试里造出来的字符串不够——`classify` 匹配的是前端真实文案。
/// 这张表同时是码表契约的底稿：`documented_codes_are_all_covered_by_real_sources`
/// 要求它与 `docs/AI_WORKFLOW.md` 列出的码逐个对应。
const REAL_SOURCE_CODES: &[(&str, &str, &str)] = &[
    (
        "fn main():\n    let x: i64 = \"s\"\n",
        "ZM200",
        "type",
    ),
    ("fn main():\n    println(nope)\n", "ZM201", "name"),
    ("fn main():\n    nope()\n", "ZM201", "name"),
    // 模块名写错：给位置（指向 use 那一行）并列出标准库模块，不落到 ZM999。
    ("use std/str\n\nfn main(): pass\n", "ZM203", "name"),
    ("use nope\n\nfn main(): pass\n", "ZM203", "name"),
    (
        "struct Point:\n    x: i64\n    y: i64\nfn main():\n    let p = Point(\n        x: 1,\n        y: 2,\n    )\n    println(p.z)\n",
        "ZM202",
        "name",
    ),
    (
        "fn main():\n    let a = [1]\n    let b = a\n    println(a)\n",
        "ZM301",
        "ownership",
    ),
    (
        "fn main():\n    let x = 1\n    x = 2\n",
        "ZM302",
        "ownership",
    ),
    (
        "fn main():\n    let a: [string; 3] = [\"a\", \"b\", \"c\"]\n",
        "ZM200",
        "type",
    ),
    (
        "fn main():\n    let s = \"x\"\n    for ch in s:\n        match ch:\n            f\"{s}\": println(1)\n            _: println(2)\n",
        "ZM511",
        "control_flow",
    ),
    (
        "fn f(a: &[i64], b: [i64]) -> i64:\n    return 1\nfn main():\n    let s = [1]\n    f(&s, s)\n",
        "ZM421",
        "ownership",
    ),
    (
        "fn main():\n    let s = \"x\"\n    let r: &string = &s\n",
        "ZM422",
        "ownership",
    ),
    (
        "fn f(a: &mut string) -> i64:\n    return 1\nfn main():\n    let mut s = \"x\"\n    f(&s)\n",
        "ZM423",
        "ownership",
    ),
    (
        "fn f(a: &mut string) -> i64:\n    return 1\nfn main():\n    let s = \"x\"\n    f(&mut s)\n",
        "ZM424",
        "ownership",
    ),
    (
        "fn f(a: &mut string) -> i64:\n    return 1\nfn main():\n    let s = \"x\"\n    f(s)\n",
        "ZM425",
        "ownership",
    ),
    (
        "fn f() -> string: pass\nfn main(): pass\n",
        "ZM510",
        "control_flow",
    ),
    (
        "enum Light:\n    Red\n    Green\nfn main():\n    let l = Light.Red\n    match l:\n        Red: println(1)\n",
        "ZM511",
        "control_flow",
    ),
    (
        "enum Light:\n    Red\nfn main():\n    let l = Light.Blue\n",
        "ZM201",
        "name",
    ),
    (
        "fn main():\n    let m: {string: thing} = {}\n",
        "ZM900",
        "unsupported",
    ),
    (
        "fn main():\n    println(\"a\\qb\")\n",
        "ZM101",
        "syntax",
    ),
    (
        "fn main():\n    let x = 9223372036854775808\n    println(x)\n",
        "ZM600",
        "arithmetic",
    ),
    (
        "fn main():\n    let a: [i64; 3] = [1, 2, 3]\n    println(a[5])\n",
        "ZM406",
        "bounds",
    ),
    (
        "fn load(p: &string) -> i64!string:\n    return 1\nfn main():\n    let v = load(\"a\")\n    println(v)\n",
        "ZM500",
        "error_handling",
    ),
    (
        "fn f() -> i64!i64:\n    return 1\nfn main():\n    println(1)\n",
        "ZM509",
        "error_handling",
    ),
    (
        "fn main():\n    println(\"hi\");\n",
        "ZM110",
        "syntax",
    ),
    (
        "fn foo() -> i64:\n    return 1\n\nfn foo() -> i64:\n    return 2\n\nfn main():\n    println(foo())\n",
        "ZM204",
        "name",
    ),
    ("fn main():\n    println(`)\n", "ZM100", "syntax"),
    (
        "fn main():\n    let point = shapes.Point(x: 1)\n",
        "ZM203",
        "name",
    ),
    (
        "fn main():\n    let s = \"hi\"\n    println(words.shout(&s))\n",
        "ZM203",
        "name",
    ),
];

#[test]
fn json_codes_classify_real_sources() {
    let path = std::env::temp_dir().join(format!("zam-classify-{}.zm", std::process::id()));
    for &(source, code, category) in REAL_SOURCE_CODES {
        fs::write(&path, source).unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_zam"))
            .args(["check", "--json"])
            .arg(&path)
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
        assert!(!output.status.success(), "accepted {source}");
        assert_eq!(stdout.lines().count(), 1, "{source}: {stdout}");
        for field in [
            format!("\"code\":\"{code}\""),
            format!("\"category\":\"{category}\""),
            "\"suggestion\":\"".to_string(),
        ] {
            assert!(
                stdout.contains(&field),
                "{source}: {field} missing from {stdout}"
            );
        }
        assert!(
            !stdout.contains("\"suggestion\":null"),
            "{source}: missing suggestion in {stdout}"
        );
    }
    fs::remove_file(path).unwrap();
}

/// `docs/AI_WORKFLOW.md` 的码表是给 AI 工具看的对外契约：列出的每个码都要有真实源码
/// 断言，反过来也不许断言了却没写进文档的码。任一侧单独更新，AI 循环就会照过期契约走。
#[test]
fn documented_codes_are_all_covered_by_real_sources() {
    // ZM999 是兜底分类：码表里保留它，说明「没归类的工具错误」这一档确实存在，
    // 但不要求（也不该有）能复现的源码——真出现了就说明该补一条分类。
    let mut documented: Vec<&str> = include_str!("../../docs/AI_WORKFLOW.md")
        .lines()
        .filter_map(|line| line.strip_prefix("- `"))
        .filter_map(|rest| rest.split('`').next())
        .filter(|code| *code != "ZM999")
        .collect();
    // 同一个码可以有多段源码（ZM201 就分了变量与函数两种），所以比的是去重后的集合。
    let mut asserted: Vec<&str> = REAL_SOURCE_CODES.iter().map(|(_, code, _)| *code).collect();
    documented.sort_unstable();
    documented.dedup();
    asserted.sort_unstable();
    asserted.dedup();
    let only_documented: Vec<&str> = documented
        .iter()
        .copied()
        .filter(|code| !asserted.contains(code))
        .collect();
    let only_asserted: Vec<&str> = asserted
        .iter()
        .copied()
        .filter(|code| !documented.contains(code))
        .collect();
    assert!(
        only_documented.is_empty() && only_asserted.is_empty(),
        "文档码表与真实源码断言不一致：只有文档 {only_documented:?}，只有断言 {only_asserted:?}"
    );
}

/// 反例里不该再出现 ZM999：它意味着某条报错没有归类，AI 拿不到稳定的码可判断。
/// 这里把 `REAL_SOURCE_CODES` 的全部反例再跑一遍，任何一条落到 ZM999 就失败。
#[test]
fn real_counterexamples_never_fall_back_to_zm999() {
    let path = std::env::temp_dir().join(format!("zam-no-zm999-{}.zm", std::process::id()));
    let mut unclassified = Vec::new();
    for (source, expected, _) in REAL_SOURCE_CODES {
        fs::write(&path, source).unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_zam"))
            .args(["check", "--json"])
            .arg(&path)
            .env("ZAMAK_LANG", "en")
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
        if stdout.contains("\"code\":\"ZM999\"") {
            unclassified.push(format!("{expected}: {source:?} -> {stdout}"));
        }
    }
    let _ = fs::remove_file(&path);
    assert!(
        unclassified.is_empty(),
        "这些反例落到了 ZM999（应归到对应的码）：\n{}",
        unclassified.join("\n")
    );
}

#[test]
fn build_json_keeps_progress_off_stdout() {
    let root = std::env::temp_dir().join(format!("zam-json-build-{}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    let path = root.join("main.zm");
    fs::write(&path, "fn main():\n    println(1)\n").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_zam"))
        .args(["build", "--json"])
        .arg(&path)
        .env("ZAMAK_CACHE_DIR", root.join("cache"))
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    assert_eq!(
        stdout.trim(),
        "{\"command\":\"build\",\"ok\":true,\"diagnostics\":[]}"
    );
    // CACHE/OBJECT/LINK/OUTPUT 进度挪到了 stderr，stdout 才可能是合法 JSON。
    assert!(String::from_utf8_lossy(&output.stderr).contains("CACHE MISS"));
    assert!(String::from_utf8_lossy(&output.stderr).contains("OUTPUT "));
    fs::remove_dir_all(root).unwrap();
}

/// 模块解析期的错误（例如没有这个模块）过去只有 message，`file`/`line`/`column`
/// 全为 null，AI 修复循环只能靠正则抠模块名。位置取自 `Block` 里已有的指令位置，粒度与
/// 类型检查器一致（指向语句起始）；项目模式下 `file` 也从项目目录收紧到出错的那个模块。
#[test]
fn module_resolution_errors_include_location() {
    let source = "fn main():\n    let s = \"hi\"\n    println(words.shout(&s))\n";
    let root = std::env::temp_dir().join(format!("zam-module-location-{}", std::process::id()));
    fs::create_dir_all(root.join("src")).unwrap();
    let file = root.join("main.zm");
    let module = root.join("src").join("main.zm");
    fs::write(&file, source).unwrap();
    fs::write(&module, source).unwrap();
    fs::write(
        root.join("zam.toml"),
        "[project]\nname = \"probe\"\nentry = \"src/main.zm\"\nmodules = \"src\"\n",
    )
    .unwrap();

    for (input, reported) in [(&file, &file), (&root, &module)] {
        let output = Command::new(env!("CARGO_BIN_EXE_zam"))
            .args(["check", "--json"])
            .arg(input)
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
        assert!(!output.status.success(), "{stdout}");
        assert_eq!(stdout.lines().count(), 1, "{stdout}");
        let escaped = reported.display().to_string().replace('\\', "\\\\");
        for field in [
            format!("\"file\":\"{escaped}\""),
            "\"line\":3".to_string(),
            "\"column\":5".to_string(),
            "\"code\":\"ZM203\"".to_string(),
            "\"category\":\"name\"".to_string(),
        ] {
            assert!(stdout.contains(&field), "{field} missing from {stdout}");
        }
    }
    fs::remove_dir_all(root).unwrap();
}

/// 直接检查单个 `.zm` 文件时只有一个模块，报错里 `<模块>:` 前缀指的还是这个文件本身，读起来是噪音。
/// 单文件去掉它，项目里保留（项目有多个模块，前缀才说明出错的是哪一个）。
#[test]
fn single_file_diagnostics_omit_the_module_prefix() {
    let root = std::env::temp_dir().join(format!("zam-single-prefix-{}", std::process::id()));
    fs::create_dir_all(root.join("src")).unwrap();
    let file = root.join("main.zm");
    fs::write(&file, "fn main():\n    nope()\n").unwrap();

    for (lang, expected) in [("en", "unknown function nope"), ("zh", "未知的函数 nope")] {
        let output = Command::new(env!("CARGO_BIN_EXE_zam"))
            .args(["check", "--json"])
            .arg(&file)
            .env("ZAMAK_LANG", lang)
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
        assert!(!output.status.success(), "{stdout}");
        // --json 始终是英文原文，中文只在终端渲染时经 zh::text() 翻译。
        assert!(stdout.contains("unknown function nope"), "{stdout}");
        assert!(!stdout.contains("main: unknown function nope"), "{stdout}");
        let rendered = Command::new(env!("CARGO_BIN_EXE_zam"))
            .arg("check")
            .arg(&file)
            .env("ZAMAK_LANG", lang)
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&rendered.stderr).into_owned();
        assert!(text.contains(expected), "{text}");
        assert!(!text.contains("main："), "{text}");
        assert!(!text.contains("main: "), "{text}");
    }

    // 项目里保留模块名：它指出出错的是哪个模块。
    fs::write(
        root.join("zam.toml"),
        "[project]\nname = \"probe\"\nentry = \"src/main.zm\"\nmodules = \"src\"\n",
    )
    .unwrap();
    fs::write(root.join("src").join("main.zm"), "fn main():\n    nope()\n").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_zam"))
        .args(["check", "--json"])
        .arg(&root)
        .env("ZAMAK_LANG", "en")
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    assert!(stdout.contains("main: unknown function nope"), "{stdout}");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn ambiguous_imports_are_classified_as_name_diagnostics() {
    let root = std::env::temp_dir().join(format!("zam-ambiguous-import-{}", std::process::id()));
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(
        root.join("zam.toml"),
        "[project]\nname = \"probe\"\nentry = \"src/main.zm\"\nmodules = \"src\"\n",
    )
    .unwrap();
    fs::write(
        root.join("src").join("main.zm"),
        "use one/foo\nuse two/foo\n\nfn main():\n    println(foo.hello())\n",
    )
    .unwrap();
    fs::create_dir_all(root.join("src").join("one")).unwrap();
    fs::create_dir_all(root.join("src").join("two")).unwrap();
    fs::write(
        root.join("src").join("one").join("foo.zm"),
        "pub fn hello() -> i64:\n    return 1\n",
    )
    .unwrap();
    fs::write(
        root.join("src").join("two").join("foo.zm"),
        "pub fn hello() -> i64:\n    return 2\n",
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_zam"))
        .args(["check", "--json"])
        .arg(&root)
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(!output.status.success(), "{stdout}");
    assert!(stdout.contains("\"code\":\"ZM203\""), "{stdout}");
    assert!(stdout.contains("\"category\":\"name\""), "{stdout}");
    assert!(
        stdout.contains("check the matching `use` import"),
        "{stdout}"
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn catch_resolution_errors_keep_inner_location() {
    let root = std::env::temp_dir().join(format!("zam-catch-location-{}", std::process::id()));
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(
        root.join("zam.toml"),
        "[project]\nname = \"probe\"\nentry = \"src/main.zm\"\nmodules = \"src\"\n",
    )
    .unwrap();
    let file = root.join("main.zm");
    let module = root.join("src").join("main.zm");
    for (handler, line, column) in [
        ("println(missing.call())\n        return\n", 5, 9),
        (
            "let inner = load() catch nested:\n            println(missing.call())\n            return\n        return\n",
            6,
            13,
        ),
    ] {
        let source = format!(
            "fn load() -> i64!string:\n    fail \"nope\"\nfn main():\n    let value = load() catch e:\n        {handler}\n    println(value)\n"
        );
        fs::write(&file, &source).unwrap();
        fs::write(&module, &source).unwrap();
        for (input, reported, prefix) in [(&file, &file, ""), (&root, &module, "main: ")] {
            let output = Command::new(env!("CARGO_BIN_EXE_zam"))
                .args(["check", "--json"])
                .arg(input)
                .output()
                .unwrap();
            let stdout = String::from_utf8_lossy(&output.stdout);
            assert!(!output.status.success(), "{stdout}");
            assert_eq!(stdout.lines().count(), 1, "{stdout}");
            let escaped = reported.display().to_string().replace('\\', "\\\\");
            for field in [
                format!("\"file\":\"{escaped}\""),
                format!("\"line\":{line},"),
                format!("\"column\":{column},"),
                "\"code\":\"ZM203\"".to_string(),
                format!(
                    "\"message\":\"{prefix}no variable or module is named missing\""
                ),
            ] {
                assert!(stdout.contains(&field), "{field} missing from {stdout}");
            }
        }
    }
    fs::remove_dir_all(root).unwrap();
}

/// 类型检查期的错误由 `compiler::check` 产生，message 里带的是链接后的 `模块:函数`、不含
/// 文件路径；项目模式下 `main.rs` 因此曾把 `file` 退化成项目目录。这里断言它补回了真正
/// 出错模块的路径，与解析期错误保持一致。
#[test]
fn project_check_errors_report_module_path() {
    let root = std::env::temp_dir().join(format!("zam-check-location-{}", std::process::id()));
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(
        root.join("zam.toml"),
        "[project]\nname = \"probe\"\nentry = \"src/main.zm\"\nmodules = \"src\"\n",
    )
    .unwrap();
    fs::write(
        root.join("src").join("main.zm"),
        "use greeting\n\nfn main():\n    println(greeting.hello())\n",
    )
    .unwrap();
    let module = root.join("src").join("greeting.zm");
    fs::write(&module, "pub fn hello() -> string:\n    return 1\n").unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_zam"))
        .args(["check", "--json"])
        .arg(&root)
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    assert!(!output.status.success(), "{stdout}");
    assert_eq!(stdout.lines().count(), 1, "{stdout}");
    let escaped = module.display().to_string().replace('\\', "\\\\");
    for field in [
        format!("\"file\":\"{escaped}\""),
        "\"line\":2".to_string(),
        "\"column\":5".to_string(),
        "\"function\":\"greeting:hello\"".to_string(),
        "\"code\":\"ZM200\"".to_string(),
        "\"category\":\"type\"".to_string(),
    ] {
        assert!(stdout.contains(&field), "{field} missing from {stdout}");
    }
    fs::remove_dir_all(root).unwrap();
}

/// 泛型函数的副本（`json.decode[ui.Label]`）出错时，用户改不了标准库的代码：报错指向用户要
/// 这个副本的那条语句，并写出是哪个副本。以前文件是用户的、行号却是库里的（`main.zm:138`），
/// 或者是合成函数体的 `1:1`。
#[test]
fn errors_inside_generic_copies_point_at_the_users_call() {
    let check = |input: &std::path::Path| {
        let output = Command::new(env!("CARGO_BIN_EXE_zam"))
            .args(["check", "--json"])
            .arg(input)
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
        assert!(!output.status.success(), "{stdout}");
        assert!(!stdout.contains("Record("), "{stdout}");
        stdout
    };
    let expect = |stdout: &str, file: &std::path::Path, line: usize, code: &str, message: &str| {
        let escaped = file.display().to_string().replace('\\', "\\\\");
        for field in [
            format!("\"file\":\"{escaped}\""),
            format!("\"line\":{line},"),
            "\"column\":5,".to_string(),
            format!("\"code\":\"{code}\""),
            format!("\"message\":\"{message}"),
        ] {
            assert!(stdout.contains(&field), "{field} missing from {stdout}");
        }
    };
    let root = std::env::temp_dir().join(format!("zam-copy-location-{}", std::process::id()));
    fs::create_dir_all(root.join("src")).unwrap();

    // 每段程序的第 10 行是出错的语句；库里对应的行在 100 行以后。
    let file = root.join("main.zm");
    let head = "use std/json\nuse std/ui\nuse std/datetime\n\nstruct Job:\n    name: string\n    run: fn(i64) -> i64\n\n";
    let date = "fn main():\n    let d = datetime.date(2026, 1, 2) catch e:\n        println(e)\n        return\n";
    let job = "fn main():\n    let j: Job = json.decode(\"{}\") catch e:\n        println(e)\n        return\n    println(j.name)\n";
    for (body, code, message) in [
        // 改写 `let` 时生成的副本出错。
        (
            "fn main():\n    let l: ui.Label = json.decode(\"{}\") catch e:\n        println(e)\n        return\n    println(l.handle())\n".to_string(),
            "ZM205",
            "json.decode[ui.Label]: ui.Label has private fields, so only std/ui can build it",
        ),
        (
            job.to_string(),
            "ZM200",
            "json.decode[Job]: type mismatch: fn(i64) -> i64 cannot be converted to or from JSON",
        ),
        // 检查副本自己的函数体时出错。
        (
            format!("fn show(d: datetime.Date) -> !string:\n    println(json.encode(d)?)\n\n{date}    show(d) catch e:\n        println(e)\n"),
            "ZM205",
            "json.encode[datetime.Date]: datetime.Date has private fields",
        ),
        // 用户的泛型函数里调用库的泛型函数：两层副本都写出来。
        (
            format!("fn save[T](value: &T) -> !string:\n    println(json.encode(value)?)\n\n{date}    save(&d) catch e:\n        println(e)\n"),
            "ZM205",
            "save[datetime.Date]: json.encode[datetime.Date]: datetime.Date has private fields",
        ),
    ] {
        fs::write(&file, format!("{head}{body}")).unwrap();
        expect(&check(&file), &file, 10, code, message);
    }
    // 终端里的中文：副本名后面的句子照常翻译，箭头指向用户那一行。
    fs::write(&file, format!("{head}{job}")).unwrap();
    let chinese = Command::new(env!("CARGO_BIN_EXE_zam"))
        .arg("check")
        .arg(&file)
        .env("ZAMAK_LANG", "zh")
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&chinese.stderr);
    for text in [
        "json.decode[Job]：类型不匹配：fn(i64) -> i64 不能和 JSON 互相转换；请用数字、布尔值",
        "main.zm:10:5",
    ] {
        assert!(stderr.contains(text), "{text} missing from {stderr}");
    }

    // 项目里另一个文件的泛型函数：检查副本时出错报在那个文件里；改写时出错报在调用处。
    // util.zm 里 `load` 出错的行（第 10 行）要和 main.zm 里调用它的行（第 8 行）错开，
    // 否则文件拼错了也测不出来。
    fs::write(
        root.join("zam.toml"),
        "[project]\nname = \"probe\"\nentry = \"src/main.zm\"\nmodules = \"src\"\n",
    )
    .unwrap();
    let util = root.join("src").join("util.zm");
    fs::write(
        &util,
        "use std/json\n\npub fn save[T](value: &T) -> !string:\n    let text = json.encode(value)?\n    println(text)\n\n\n\npub fn load[T](text: &string) -> T!string:\n    let value: T = json.decode(text)?\n    return value\n",
    )
    .unwrap();
    let main = root.join("src").join("main.zm");
    fs::write(
        &main,
        "use std/datetime\nuse util\n\nfn main():\n    let d = datetime.date(2026, 1, 2) catch e:\n        println(e)\n        return\n    util.save(&d) catch e:\n        println(e)\n",
    )
    .unwrap();
    expect(
        &check(&root),
        &util,
        4,
        "ZM205",
        "save[datetime.Date]: json.encode[datetime.Date]: datetime.Date has private fields",
    );
    fs::write(
        &main,
        "use util\n\nstruct Job:\n    name: string\n    run: fn(i64) -> i64\n\nfn main():\n    let j: Job = util.load(\"{}\") catch e:\n        println(e)\n        return\n    println(j.name)\n",
    )
    .unwrap();
    expect(
        &check(&root),
        &main,
        8,
        "ZM200",
        "load[Job]: type mismatch: fn(i64) -> i64 cannot be converted to or from JSON",
    );
    fs::remove_dir_all(root).unwrap();
}

/// 别的语言的写法、报错里的建议、照着建议改好的写法。改好的要能通过检查：建议不能把人带进另一条报错。
const FOREIGN: &[(&str, &str, &str)] = &[
    // 关键字与顶层
    ("def add(a, b): return a + b\nfn main(): pass", "write fn, with a type for each parameter", "fn add(a: i64, b: i64) -> i64: a + b\nfn main(): pass"),
    ("class Point:\n    x: i64\nfn main(): pass", "write struct Point:", "struct Point:\n    x: i64\nfn main(): pass"),
    ("let f = lambda x: x + 1", "write fn(x): x + 1", "let xs = [3, 1]\nprint(sorted(xs, key=fn(x): x + 1))"),
    ("let f = (x) => x + 1", "written fn(x): x + 1", "print(sorted([3, 1], key=fn(x): x + 1))"),
    ("try:\n    print(1)\nexcept:\n    print(2)", "put catch after the call", "let n = int(\"5\") catch e: 0"),
    ("raise ValueError(\"x\")", "write fail \"message\"", "fn load() -> i64!string: fail \"message\"\nfn main(): pass"),
    ("with open(\"f\") as f:\n    print(f.read())", "gives the text of a file", "print(fs.read(\"f\") catch e: \"\")"),
    ("NAME = \"x\"\nfn main(): print(NAME)", "write const NAME = ...", "const NAME = \"x\"\nfn main(): print(NAME)"),
    ("fn main(): pass\nif __name__ == \"__main__\":\n    main()", "delete this line", "fn main(): pass"),
    ("var x = 5", "write let x = 5", "let x = 5"),
    ("x = 5", "a new variable starts with let", "let x = 5"),
    ("x := 5", "write let x = ...", "let x = 5"),
    ("int x = 5", "declare a variable with let x = ...", "let x = 5"),
    ("let mut n = 0\nn++", "write x += 1 on its own line", "let mut n = 0\nn += 1"),
    ("print(1); print(2)", "put each statement on its own line", "print(1)\nprint(2)"),
    ("let n = true ? 1 : 2", "write a if test else b", "let n = 1 if true else 2"),
    ("print(1 === 1)", "write == or !=", "print(1 == 1)"),
    ("match 1:\n    case 1: print(1)\n    case _: print(2)", "leave out case", "match 1:\n    1: print(1)\n    _: print(2)"),
    ("print(1)\n\"\"\"A note.\"\"\"\nprint(2)", "write a comment with #", "print(1)\n# A note.\nprint(2)"),
    // 声明
    ("fn show(x): print(x)\nfn main(): show(1)", "parameter x needs a type", "fn show(x: i64): print(x)\nfn main(): show(1)"),
    ("fn total(*xs): pass\nfn main(): pass", "such as values: &[i64]", "fn total(values: &[i64]): pass\nfn main(): pass"),
    ("fn main()!string: pass", "write -> !string", "fn main() -> !string: pass"),
    ("struct P:\n    n: i64\n    @staticmethod\n    fn make() -> P: P(1)\nfn main(): print(P.make())", "leave this line out", "struct P:\n    n: i64\n    fn make() -> P: P(1)\nfn main(): print(P.make())"),
    ("struct P:\n    n: i64\n    fn __init__(self, n: i64): self.n = n\nfn main(): print(P(1))", "Point(1, 2) fills the fields in order", "struct P:\n    n: i64\nfn main(): print(P(1))"),
    ("struct P:\n    n: i64\n    fn __repr__(&self) -> string: \"p\"\nfn main(): print(P(1))", "name it __str__", "struct P:\n    n: i64\n    fn __str__(&self) -> string: \"p\"\nfn main(): print(P(1))"),
    ("struct Q(P):\n    n: i64\nfn main(): pass", "a struct has no base class", "struct Q:\n    n: i64\nfn main(): pass"),
    ("enum Color:\n    Red = 1\nfn main(): pass", "write Red alone", "enum Color:\n    Red\nfn main(): pass"),
    // 类型
    ("let xs: list[int] = []", "Zamak writes it as [i64]", "let xs: [i64] = []"),
    ("let d: Dict[str, List[float]] = {}", "Zamak writes it as {string: [f64]}", "let d: {string: [f64]} = {}"),
    ("let n: Optional[int] = None", "Zamak writes it as i64 | None", "let n: i64 | None = None"),
    ("let xs: Vec<i64> = []", "Zamak writes it as [i64]", "let xs: [i64] = []"),
    ("fn run(f: Callable[[int], str]): pass\nfn main(): pass", "Zamak writes it as fn(i64) -> string", "fn run(f: fn(i64) -> string): pass\nfn main(): pass"),
    ("let line = None", "such as let x: i64 | None = None", "let x: i64 | None = None"),
    ("let xs = [1, None]", "declare the type as i64 | None", "let xs: [i64 | None] = [1, None]"),
    // 函数、方法与字段
    ("print(sqrt(2.0))", "such as math.sqrt(...)", "print(math.sqrt(2.0))"),
    ("let c = Counter([\"a\"])", "count with a dict", "let mut counts: {string: i64} = {}\ncounts[\"a\"] = counts.get(\"a\", 0) + 1"),
    ("let text = open(\"f\")", "gives the text of a file", "let text = fs.read(\"f\") catch e: \"\""),
    ("console.log(1)", "write print(x)", "print(1)"),
    ("let s = \"{}\".format(3)", "write the values inside an f-string", "let s = f\"{3}\""),
    ("let s = \"%d\" % 3", "to put values into a string, write f", "let s = f\"{3}\""),
    ("let s = \"n: \" + 3", "write f\"{s}{n}\"", "let s = f\"n: {3}\""),
    ("print(f\"{1!r}\")", "leave out !r and write {1}", "print(f\"{1}\")"),
    ("let xs = [1]\nprint(xs.length)", "write len(x)", "let xs = [1]\nprint(len(xs))"),
    ("let xs = [1]\nprint(xs.map(fn(x): x + 1))", "write [f(x) for x in xs]", "let xs = [1]\nprint([x + 1 for x in xs])"),
    ("let d = {\"a\": 1}\nprint(d.a)", "write the key in brackets, such as d[\"a\"]", "let d = {\"a\": 1}\nprint(d[\"a\"])"),
    ("let g = [[1, 2]]\nprint(g[0, 1])", "write grid[row][column]", "let g = [[1, 2]]\nprint(g[0][1])"),
    ("fn main() -> !string: print(json.dumps([1])?)", "write json.encode(x)?", "fn main() -> !string: print(json.encode([1])?)"),
    ("struct P:\n    n: i64\n    fn show(&self): print(n)\nfn main(): P(1).show()", "write self.n", "struct P:\n    n: i64\n    fn show(&self): print(self.n)\nfn main(): P(1).show()"),
    ("struct P:\n    n: i64\n    fn up(self): self.n = 2\nfn main(): pass", "write &mut self in the parameters", "struct P:\n    n: i64\n    fn up(&mut self): self.n = 2\nfn main(): pass"),
    ("fn add(xs: &[i64]): xs.append(1)\nfn main(): pass", "declare the parameter as xs: &mut [i64]", "fn add(xs: &mut [i64]): xs.append(1)\nfn main(): pass"),
];

/// 从 Python、Rust、JavaScript 带来的写法：报错给出 Zamak 的写法，中文报错也有翻译。
#[test]
fn foreign_spellings_name_a_fix_that_works() {
    let path = std::env::temp_dir().join(format!("zam-foreign-{}.zm", std::process::id()));
    let check = |source: &str, language: &str| {
        let source = match source.contains("fn main()") {
            true => format!("{source}\n"),
            false => format!("fn main():\n    {}\n", source.replace('\n', "\n    ")),
        };
        fs::write(&path, source).unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_zam"))
            .arg("check")
            .arg(&path)
            .env("ZAMAK_LANG", language)
            .output()
            .unwrap();
        let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
        (output.status.success(), stderr)
    };
    for (wrong, hint, right) in FOREIGN {
        let (accepted, stderr) = check(wrong, "en");
        assert!(!accepted, "accepted {wrong}");
        assert!(stderr.contains(hint), "{wrong}\n{stderr}");
        assert!(!stderr.contains("ZM999"), "{wrong}\n{stderr}");
        let (_, translated) = check(wrong, "zh");
        assert!(!translated.contains(hint), "{wrong}\n{translated}");
        let (accepted, stderr) = check(right, "en");
        assert!(accepted, "{right}\n{stderr}");
    }
    let _ = fs::remove_file(path);
}

/// Python 会替你调用、Zamak 用不上的方法名：说出来，不能悄悄没有作用。
#[test]
fn methods_that_nothing_calls_are_rejected() {
    let case = Case::new("diagnostics", "methods");
    for name in [
        "__iter__",
        "__getitem__",
        "__hash__",
        "__enter__",
        "__call__",
    ] {
        let output = case.run(&format!(
            "struct P:\n    n: i64\n    fn {name}(&self) -> i64: self.n\nfn main(): print(P(1))\n"
        ));
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains(&format!("Zamak has no `{name}`")),
            "{stderr}"
        );
    }
}

#[test]
fn explicit_type_arg_error_is_translated_to_chinese() {
    let path = std::env::temp_dir().join(format!("zam-tyargs-zh-{}.zm", std::process::id()));
    fs::write(
        &path,
        "fn foo(x: i64) -> i64: x\nfn main():\n    println(foo[i64](1))\n",
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_zam"))
        .arg("check")
        .arg(&path)
        .env("ZAMAK_LANG", "zh")
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success());
    assert!(stderr.contains("不接受类型实参"), "{stderr}");
    let _ = fs::remove_file(path);
}

/// 有两个类型实参的副本名里有空格（`total[i64, string]`），它仍是前缀，后半句照常翻译 (#65)。
#[test]
fn errors_inside_copies_with_several_type_arguments_are_translated() {
    let path = std::env::temp_dir().join(format!("zam-two-args-zh-{}.zm", std::process::id()));
    fs::write(
        &path,
        "fn total[A, B](a: A, b: B) -> i64:\n    return a + b\n\nfn main():\n    println(total(1, \"x\"))\n",
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_zam"))
        .arg("check")
        .arg(&path)
        .env("ZAMAK_LANG", "zh")
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success());
    assert!(
        stderr.contains("total[i64, string]：类型不匹配"),
        "{stderr}"
    );
    let _ = fs::remove_file(path);
}
