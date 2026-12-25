use std::{fs, process::Command};

#[test]
fn string_interpolation_reads_without_moving() {
    let path = std::env::temp_dir().join(format!("zam-format-{}.zm", std::process::id()));
    let invoke = |command| {
        Command::new(env!("CARGO_BIN_EXE_zam"))
            .arg(command)
            .arg(&path)
            .env("ZAMAK_LANG", "en")
            .output()
            .unwrap()
    };
    fs::write(&path, include_str!("../../examples/values/format.zm")).unwrap();
    let output = invoke("run");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    // 前六行是插值读取语义，后面几行是格式说明（`{x:.3f}`、宽度与对齐）。
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).replace("\r\n", "\n"),
        "你好，Zamak！x=7 True 原点\n字面大括号 {x} 与 {}\nZamak\nZamak\nZamak\n比值 0.667\n[007] [   Zamak] [  42  ]\n"
    );
    for source in [
        "fn main(): println(f\"{}\")",
        "fn main(): println(f\"{1 +}\")",
        "fn main():\n    let n = 1\n    println(f\"{n.y}\")",
        "fn main(): println(f\"a={name}\")",
        "fn main(): println(f\"{name\")",
        "fn main(): println(f\"a}b\")",
        "fn main(): println(f\"{a{b}}\")",
        "use std/fmt\nfn main():\n    let s = \"x\"\n    let t = s\n    fmt.println(f\"{s}\")",
        "fn main():\n    let a: [i64; 2] = [1, 2]\n    println(f\"{a}\")",
        "fn main():\n    let s = \"x\"\n    let n: i64 = f\"v={s}\"",
        "fn main():\n    let done = 1 > 0\n    println(f\"{done:>6}\")",
    ] {
        fs::write(&path, source).unwrap();
        assert!(!invoke("check").status.success(), "accepted {source}");
    }
    fs::remove_file(path).unwrap();
}

/// `f"{x:.2f}"`：冒号后面是格式说明——宽度、对齐（`<`、`>`、`^`）、小数位。
#[test]
fn format_specifiers_shape_interpolated_values() {
    let root = std::env::temp_dir().join(format!("zam-format-spec-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let file = root.join("main.zm");
    let run = |source: &str| {
        fs::write(&file, source).unwrap();
        Command::new(env!("CARGO_BIN_EXE_zam"))
            .arg("run")
            .arg(&file)
            .env("ZAMAK_CACHE_DIR", root.join("cache"))
            .env("ZAMAK_LANG", "en")
            .output()
            .unwrap()
    };

    let output = run("\
fn main():
    let x = 3.14159
    println(f\"{x:.2f}\")
    println(f\"{x:.0f}\")
    println(f\"{x:.3f}\")
    println(f\"{42:>5}|\")
    println(f\"{42:<5}|\")
    println(f\"{42:^7}|\")
    println(f\"{7:03}\")
    println(f\"{1.5:08.2f}\")
    println(f\"{x:.2f} and {42:>4}\")
    println(f\"{x}\")
    println(f\"{5:*^5}|\")
");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).replace("\r\n", "\n"),
        "3.14\n3\n3.142\n   42|\n42   |\n  42   |\n007\n00001.50\n3.14 and   42\n3.14159\n**5**|\n"
    );

    // 对齐也能用在字符串上；说明只影响这一段，别的段照常。
    let output = run("\
fn main():
    let name = \"bob\"
    let score = 7.5
    println(f\"{name:>6}|{score:.1f}\")
    println(f\"{name}!\")
");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).replace("\r\n", "\n"),
        "   bob|7.5\nbob!\n"
    );

    // 说明写错时是语法错误（ZM110）并给出改法，不会落到 ZM999。
    for (source, message) in [
        (
            "fn main():\n    let n = 42\n    println(f\"{n:.2}\")\n",
            "only an f64 takes decimals",
        ),
        (
            "fn main():\n    let n = 42\n    println(f\"{n:q}\")\n",
            "unsupported format type 'q'",
        ),
        (
            "fn main():\n    let x = 2.5\n    println(f\"{x:.2}\")\n",
            "{x:.2} means 2 significant digits in Python",
        ),
        (
            "fn main():\n    let n = 42\n    println(f\"{n:.1f}\")\n",
            "only an f64 takes decimals",
        ),
        (
            "fn main():\n    let n = 255\n    println(f\"{n:,x}\")\n",
            "use _ to group",
        ),
        (
            "fn main():\n    let s = \"ab\"\n    println(f\"{s:+}\")\n",
            "need a number",
        ),
        (
            "fn main():\n    let x = 1.0\n    println(f\"{x:.}\")\n",
            "decimals after the dot",
        ),
        (
            "fn main():\n    let n = 4\n    println(f\"{n:名>5}\")\n",
            "fill must be an ASCII character",
        ),
    ] {
        fs::write(&file, source).unwrap();
        let checked = Command::new(env!("CARGO_BIN_EXE_zam"))
            .arg("check")
            .arg(&file)
            .arg("--json")
            .env("ZAMAK_CACHE_DIR", root.join("cache"))
            .env("ZAMAK_LANG", "en")
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&checked.stdout);
        assert!(text.contains("ZM110"), "{source}: {text}");
        assert!(!text.contains("ZM999"), "{source}: {text}");
        assert!(text.contains(message), "{source}: {text}");
        assert!(text.contains("suggestion"), "{source}: {text}");
    }

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn format_widths_count_characters_and_zero_pad_after_the_sign() {
    let root = std::env::temp_dir().join(format!("zam-format-width-{}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    let file = root.join("main.zm");
    fs::write(
        &file,
        "fn main():\n    let e = \"é\"\n    let z = \"名字\"\n    let n = -42\n    let neg = -3.5\n    println(f\"[{e:>3}][{z:>4}][{z:*^6}]\")\n    println(f\"{n:05}|{neg:08.2f}|{n:>5}\")\n",
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_zam"))
        .arg("run")
        .arg(&file)
        .env("ZAMAK_CACHE_DIR", root.join("cache"))
        .env("ZAMAK_LANG", "en")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).replace("\r\n", "\n"),
        "[  é][  名字][**名字**]\n-0042|-0003.50|  -42\n"
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_formatted_value_can_call_the_standard_library() {
    // 带格式的插值里的调用以前不算“用到”，生成的 C 里没有这个函数的实现。
    let root = std::env::temp_dir().join(format!("zam-format-call-{}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    let file = root.join("main.zm");
    let source = "use std/math\nuse std/string\n\nfn main():\n    println(f\"{math.sqrt(2.0):.3f} [{string.upper(\"ab\"):>4}]\")\n";
    fs::write(&file, source).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_zam"))
        .arg("run")
        .arg(&file)
        .env("ZAMAK_CACHE_DIR", root.join("cache"))
        .output()
        .unwrap();
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).replace("\r\n", "\n"),
        "1.414 [  AB]\n",
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    fs::remove_dir_all(root).unwrap();
}

/// 数字的格式说明逐项对照 Python：期望值是同样的值和说明在 CPython 3 里 `format(v, spec)` 的结果。
/// 覆盖类型字母（d x X o b f F e E g G %）、符号、`#`、补零（`06` 与 `0>6` 不同）、千位分隔、
/// nan/inf、-0.0、i64 最小值，以及没写对齐时数字靠右、文本靠左。
#[test]
fn number_formats_match_python() {
    let root = std::env::temp_dir().join(format!("zam-format-python-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let file = root.join("main.zm");
    let run = |source: &str| {
        fs::write(&file, source).unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_zam"))
            .arg("run")
            .arg(&file)
            .env("ZAMAK_CACHE_DIR", root.join("cache"))
            .env("ZAMAK_LANG", "en")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8_lossy(&output.stdout).replace("\r\n", "\n")
    };
    assert_eq!(
        run(r#"use std/math

fn main():
    print(f"[{(5):<05}]")
    print(f"[{(-42):0>6}]")
    print(f"[{(-42):06}]")
    print(f"[{(1234):012,}]")
    print(f"[{(255):#010x}]")
    print(f"[{(-255):#x}]")
    print(f"[{(0.5):%}]")
    print(f"[{(1234567.0):,}]")
    print(f"[{(1.5):+}]")
    print(f"[{(3.14159):.2f}]")
    print(f"[{(1234.5):.2e}]")
    print(f"[{(1234.5):.3g}]")
    print(f"[{(-0.0):.1f}]")
    print(f"[{(math.inf):010.2f}]")
    print(f"[{(math.nan):+f}]")
    print(f"[{(0.000012345):g}]")
    print(f"[{(1.0):#g}]")
    print(f"[{(12345678):_b}]")
    print(f"[{(1.0):^+9.2f}]")
    print(f"[{(-1.5): 08.2f}]")
    print(f"[{(5):x<4}]")
    print(f"[{(255):_X}]")
    print(f"[{(0.123):.1%}]")
    print(f"[{(1234567.891):,.2f}]")
    print(f"[{(-9223372036854775807 - 1):,}]")
    print(f"[{(-9223372036854775807 - 1):#b}]")
    print(f"[{(42):+d}]")
    print(f"[{(42): d}]")
    print(f"[{(1e300):.2f}]")
    print(f"[{(2.5):.0f}]")
    print(f"[{(1234.5):E}]")
    print(f"[{(-math.inf):F}]")
    print(f"[{(7):o}]")
    print(f"[{(7):#o}]")
    print(f"[{(1000000):_}]")
    print(f"[{(3):5}]")
    print(f"[{(2.5):8}]")
    print(f"[{(1.0):#.0f}]")
    print(f"[{(0.1):G}]")
    print(f"[{(1e-10):%}]")
    let s = "ab"
    print(f"[{s:5}] [{s:>5}] [{s:*^6}] [{s:s}]")
"#),
        r#"[50000]
[000-42]
[-00042]
[0,000,001,234]
[0x000000ff]
[-0xff]
[50.000000%]
[1,234,567.0]
[+1.5]
[3.14]
[1.23e+03]
[1.23e+03]
[-0.0]
[0000000inf]
[+nan]
[1.2345e-05]
[1.00000]
[1011_1100_0110_0001_0100_1110]
[  +1.00  ]
[-0001.50]
[5xxx]
[FF]
[12.3%]
[1,234,567.89]
[-9,223,372,036,854,775,808]
[-0b1000000000000000000000000000000000000000000000000000000000000000]
[+42]
[ 42]
[1000000000000000052504760255204420248704468581108159154915854115511802457988908195786371375080447864043704443832883878176942523235360430575644792184786706982848387200926575803737830233794788090059368953234970799945081119038967640880074652742780142494579258788820056842838115669472196386865459400540160.00]
[2]
[1.234500E+03]
[-INF]
[7]
[0o7]
[1_000_000]
[    3]
[     2.5]
[1.]
[0.1]
[0.000000%]
[ab   ] [   ab] [**ab**] [ab]
"#
    );
    assert_eq!(
        run(include_str!("../../examples/values/number_format.zm")),
        r#"item       units       sales   share
tea        1,240    4,340.00    9.0%
cake          86    1,053.50    2.2%
coffee    15,300   42,840.00   88.8%
total              48,233.50
-4.25% 6.020e+23 1.23e+03
0xff 0o377 11111111 BEEF
[-00042] [000-42] [   7   ]
"#
    );
    fs::remove_dir_all(root).unwrap();
}
