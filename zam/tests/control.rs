mod common;

use common::Case;
use std::{fs, process::Command};

#[test]
fn for_ranges_run_once_per_counter_and_reject_misuse() {
    let case = Case::new("control", "for");
    let result = case.run(include_str!("../../examples/control/loops.zm"));
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&result.stdout).replace("\r\n", "\n"),
        "45\n2310\n6\n-2\n-1\n0\n12\n13\nrow 1\n21\n23\nrow 2\n31\n32\nrow 3\n9223372036854775805\n9223372036854775806\n"
    );
    // Start before end, each evaluated once; owned values in the body are freed per trip,
    // including on continue, and a returning body leaves the loop early.
    let result = case.run("fn lo() -> i64:\n    println(\"lo\")\n    return 0\nfn hi() -> i64:\n    println(\"hi\")\n    return 3\nfn first(limit: i64) -> i64:\n    for i in 0..limit:\n        if i * i > 5:\n            return i\n    return -1\nfn main():\n    for i in lo()..hi():\n        let line = f\"trip {i}\"\n        if i == 1:\n            continue\n        println(line)\n    println(first(10))\n    println(first(2))\n");
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&result.stdout).replace("\r\n", "\n"),
        "lo\nhi\ntrip 0\ntrip 2\n3\n-1\n"
    );
    for (source, error) in [
        (
            "fn main():\n    for i in 0..3:\n        i = 1",
            "cannot assign immutable value i",
        ),
        (
            "fn main():\n    let i = 0\n    for i in 0..3: pass",
            "duplicate binding i",
        ),
        (
            "fn main():\n    for i in 0..3: pass\n    println(i)",
            "unknown variable i",
        ),
        ("fn main():\n    for i in 0..\"x\": pass", "type mismatch"),
        ("fn main():\n    for i 0..3: pass", "expected `in`"),
        (
            "fn main():\n    for i in 3: pass",
            "needs a list or map; to count, write a range",
        ),
        (
            "fn main():\n    let s = \"x\"\n    for i in 0..3:\n        let t = s",
            "loop moves",
        ),
        (
            "fn main():\n    let s = \"x\"\n    for i in 0..3:\n        let t = s\n        break",
            "loop jump moves",
        ),
    ] {
        let result = case.run(source);
        assert!(!result.status.success(), "accepted {source}");
        assert!(
            String::from_utf8_lossy(&result.stderr).contains(error),
            "{source}: {}",
            String::from_utf8_lossy(&result.stderr)
        );
    }
}

/// 循环的 `else`：没有 break 才执行，break 只算本层循环的；示例的输出和 CPython 逐字核对过。
#[test]
fn else_runs_when_a_loop_ends_without_break() {
    let case = Case::new("control", "loop-else");
    for (source, expected) in [
        (
            include_str!("../../examples/control/loop_else.zm"),
            "2 is prime\n3 is prime\n4 = 2 * 2\n5 is prime\n6 = 2 * 3\n7 is prime\n8 = 2 * 4\n9 = 3 * 3\nnobody is waiting\n7 13\n",
        ),
        (
            r#"
fn kind(n: i64) -> string:
    for d in range(2, n):
        if n % d == 0:
            break
    else:
        return "prime"
    return "composite"

fn main():
    print(kind(7), kind(8))
    # else 里的 break 和 continue 归外层循环；内层的 break 不影响外层的 else。
    for a in range(4):
        for b in range(3):
            if a * b == 4:
                break
        else:
            print("no break for", a)
            continue
        print("break at", a)
        break
    else:
        print("never printed")
    for a in range(2):
        for b in [1, 2]:
            match b:
                1: break
                _: print("never printed")
        print("a", a)
    else:
        print("outer else")
    # 临时的来源、写在一行里的块、属于 if 的 else。
    for part in "a,b,c".split(","):
        if part == "z": break
    else: print("no z")
    if True:
        for x in range(2):
            print(x)
    else:
        print("never printed")
    # catch 块里的 break 也算。
    for text in ["1", "x", "3"]:
        let n = int(text) catch e: break
        print(n)
    else:
        print("never printed")
"#,
            "prime composite\nno break for 0\nno break for 1\nbreak at 2\na 0\na 1\nouter else\nno z\n0\n1\n1\n",
        ),
    ] {
        let output = case.run(source);
        assert_eq!(
            String::from_utf8_lossy(&output.stdout).replace("\r\n", "\n"),
            expected,
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    for (source, error) in [
        (
            "fn main():\n    print(1)\n    else:\n        print(2)",
            "unexpected else: it must follow an if, for or while block at the same indentation",
        ),
        (
            "fn main():\n    for i in range(3):\n        print(i)\n    elif True:\n        print(2)",
            "unexpected elif: it must follow an if block at the same indentation",
        ),
        (
            "fn f() -> i64:\n    for i in range(3):\n        if i == 1:\n            break\n    else:\n        return 1\nfn main():\n    print(f())",
            "missing return: this function returns i64, but one path ends without a value",
        ),
    ] {
        let result = case.run(source);
        assert!(!result.status.success(), "accepted {source}");
        assert!(
            String::from_utf8_lossy(&result.stderr).contains(error),
            "{source}: {}",
            String::from_utf8_lossy(&result.stderr)
        );
    }
}

#[test]
fn control_flow_and_path_ownership() {
    let root = std::env::temp_dir().join(format!("zam-control-{}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    let file = root.join("main.zm");
    let invoke = |command: &str| {
        Command::new(env!("CARGO_BIN_EXE_zam"))
            .arg(command)
            .arg(&file)
            .env("ZAMAK_CACHE_DIR", root.join("cache"))
            // 断言运行时报错原文；中文机器上 stderr 默认是译文。
            .env("ZAMAK_LANG", "en")
            .output()
            .unwrap()
    };
    fs::write(&file, include_str!("../../examples/control/main.zm")).unwrap();
    let result = invoke("run");
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(String::from_utf8_lossy(&result.stdout)
        .ends_with("3628800\n6\nbranch\nfirst\nnext\nnext\nnext\n"));
    for (source, error) in [
        ("fn main():\n    let a = \"x\"\n    if true: let b = a\n    println(a)", "use after move"),
        ("fn main():\n    let a = \"x\"\n    while true: let b = a", "loop moves"),
        ("fn main():\n    if true: let x = 1\n    println(x)", "unknown variable"),
        ("fn main():\n    if main: pass", "a condition needs a bool, a number, a string or a list"),
        ("fn eat(s: string) -> bool: return true\nfn main():\n    let a = \"x\"\n    let flag = false and eat(a)\n    println(a)", "use after move"),
        ("fn main(): println(1 and true)", "and gives one of its two values, so both sides need the same type"),
        ("fn main():\n    if true: pass println(1)", "newline"),
        ("fn f() -> i64:\n    if true: return 1\nfn main(): pass", "missing"),
        ("fn main():\n    if true: return\n    else: return\n    println(1)", "unreachable"),
        ("fn eat(s: string) -> bool: return true\nfn main():\n    let a = \"x\"\n    while eat(a): pass", "use after move"),
    ] {
        fs::write(&file, source).unwrap(); let result = invoke("check");
        assert!(!result.status.success(), "accepted {source}");
        assert!(String::from_utf8_lossy(&result.stderr).contains(error), "{}", String::from_utf8_lossy(&result.stderr));
    }
    fs::write(&file, "fn f(flag: bool):\n    let a = \"live\"\n    if flag:\n        let b = a\n        return\n    println(a)\nfn main():\n    f(false)\n    f(true)\n    if true: let x = 1\n    else: let x = 2\n    let x = 3\n    println(x)").unwrap();
    let result = invoke("run");
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(String::from_utf8_lossy(&result.stdout).ends_with("live\n3\n"));
    fs::write(&file, "fn probe() -> bool:\n    println(99)\n    return true\nfn main():\n    println(false and (1 / 0 == 0))\n    println(true or (1 / 0 == 0))\n    println(true and probe())\n    println(false or probe())\n    println(true or false and false)\n").unwrap();
    let result = invoke("run");
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(String::from_utf8_lossy(&result.stdout)
        .ends_with("False\nTrue\n99\nTrue\n99\nTrue\nTrue\n"));
    fs::write(&file, "fn classify(n: i64) -> string:\n    if n < 0: return \"negative\"\n    elif n == 0: return \"zero\"\n    elif n == 1: return \"one\"\n    else: return \"many\"\nfn show(n: i64):\n    let s = \"live\"\n    if n < 0:\n        let moved = s\n        return\n    elif n == 0:\n        let moved = s\n        return\n    println(s)\nfn main():\n    println(classify(-1))\n    println(classify(0))\n    println(classify(1))\n    println(classify(2))\n    show(-1)\n    show(0)\n    show(2)\n").unwrap();
    let result = invoke("run");
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(String::from_utf8_lossy(&result.stdout).ends_with("negative\nzero\none\nmany\nlive\n"));
    for (source, error) in [
        (
            "fn main():\n    let s = \"x\"\n    if false: pass\n    elif true: let moved = s\n    println(s)",
            "use after move",
        ),
        (
            "fn f() -> i64:\n    if true: return 1\n    elif false: return 2\nfn main(): pass",
            "missing",
        ),
        ("fn main():\n    if true: pass\n    elif (1, 2): pass", "always true"),
        (
            "fn main():\n    if true: pass\n    else if false: pass",
            "expected `elif` instead of `else if`",
        ),
    ] {
        fs::write(&file, source).unwrap();
        let result = invoke("check");
        assert!(!result.status.success(), "accepted {source}");
        assert!(
            String::from_utf8_lossy(&result.stderr).contains(error),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
    }
    fs::write(&file, "fn main():\n    let mut n = 0\n    while n < 5:\n        n = n + 1\n        if n == 2: continue\n        if n == 4: break\n        println(n)\n").unwrap();
    let result = invoke("run");
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(String::from_utf8_lossy(&result.stdout).ends_with("1\n3\n"));
    fs::write(&file, "fn main():\n    let mut i = 0\n    let mut outer = \"outer\"\n    while i < 3:\n        let inner = \"inner\"\n        i = i + 1\n        if i == 1: continue\n        println(inner)\n        if i == 2: break\n    println(outer)\n").unwrap();
    let result = invoke("run");
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(String::from_utf8_lossy(&result.stdout).ends_with("inner\nouter\n"));
    fs::write(&file, include_str!("../../examples/control/jumps.zm")).unwrap();
    let result = invoke("run");
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(String::from_utf8_lossy(&result.stdout).ends_with("2\n3\n1\n2\n2\n2\n3\n3\n"));
    for source in [
        "fn main(): break",
        "fn main(): continue",
        "fn main():\n    let x = \"x\"\n    while true:\n        let y = x break\n        println(y)",
        "fn main():\n    while true:\n        continue println(1)",
    ] {
        fs::write(&file, source).unwrap();
        assert!(!invoke("check").status.success(), "accepted {source}");
    }
    fs::remove_dir_all(root).unwrap();
}

/// 新手常把比较写成 `if score = 60`：报错直接指出要用 `==`，位置指向那个 `=`。
#[test]
fn single_equals_in_condition_suggests_double_equals() {
    let root = std::env::temp_dir().join(format!("zam-control-equals-{}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    let file = root.join("main.zm");
    for (source, keyword, column) in [
        (
            "fn main():\n    let score = 60\n    if score = 60:\n        println(1)\n",
            "if",
            14,
        ),
        (
            "fn main():\n    let mut n = 0\n    while n = 3:\n        n += 1\n",
            "while",
            13,
        ),
        (
            "fn main():\n    let x = 1\n    let s = if x = 1: 2 else: 3\n",
            "if",
            18,
        ),
    ] {
        fs::write(&file, source).unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_zam"))
            .args(["check", "--json"])
            .arg(&file)
            .output()
            .unwrap();
        let json = String::from_utf8_lossy(&output.stdout);
        assert!(!output.status.success(), "accepted {source}");
        assert!(
            json.contains(&format!(
                "expected `==` to compare in the {keyword} condition"
            )) && json.contains(&format!("\"line\":3,\"column\":{column}"))
                && json.contains("compare with `==`"),
            "{json}"
        );
    }
    fs::remove_dir_all(root).unwrap();
}

/// 字面量 match 展开成 if 链：`|` 列多个值，调用结果只求值一次，表达式形式要有 `_`（布尔列全也行）；
/// 调用结果上可以接着调用列表与字典的方法。
#[test]
fn literal_match_and_chained_methods() {
    let case = Case::new("control", "literal-match");
    let output = case.run(include_str!("../../examples/control/literal_match.zm"));
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).replace("\r\n", "\n"),
        "-1 is minus one\n0 is zero\n1 is small\n2 is small\n3 is small\n4 is many\nred\nyellow\nunknown fruit kiwi\nvowel\nother\nyes\nstopping\n['y', 'z']\n2\n"
    );
    let output = case.run("fn next(n: i64) -> i64:\n    println(\"called\")\n    n + 1\nfn main():\n    match next(1):\n        1: println(\"one\")\n        2: println(\"two\")\n        _: println(\"other\")\n    let s = match next(5):\n        6: 1.5\n        _: 0.0\n    println(s)\n");
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).replace("\r\n", "\n"),
        "called\ntwo\ncalled\n1.5\n"
    );
    for (body, message) in [
        (
            "match n:\n        1: pass\n        Foo: pass",
            "mixes enum variants and literal patterns",
        ),
        (
            "match n:\n        _: pass\n        1: pass",
            "unreachable match arm after _",
        ),
        ("match n:\n        1 | 1: pass", "duplicate match arm"),
        ("let x = match n:\n        1: 2", "needs a _ arm"),
        ("match n:\n        \"a\": pass", "type mismatch"),
        ("match n:\n        f\"{n}\": pass", "without interpolation"),
        ("let x = f().foo()", "unknown function .foo: lists support"),
        (
            "let x = g().len()",
            "methods are only available on lists and maps",
        ),
        ("println(f().push(1))", "cannot print void"),
    ] {
        let source = format!(
            "fn f() -> [i64]: [1]\nfn g() -> i64: 1\nfn main():\n    let n = 1\n    {body}\n"
        );
        let output = case.run(&source);
        assert!(!output.status.success(), "accepted {source}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains(message), "{source}: {stderr}");
    }
}
