mod common;

use common::Case;
use std::{fs, process::Command};

#[test]
fn ownership_borrows_and_native_execution() {
    let root = std::env::temp_dir().join(format!("zam-own-{}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    let file = root.join("main.zm");
    let invoke = |command: &str| {
        Command::new(env!("CARGO_BIN_EXE_zam"))
            .arg(command)
            .arg(&file)
            .env("ZAMAK_CACHE_DIR", root.join("cache"))
            .env("ZAMAK_LANG", "en")
            .output()
            .unwrap()
    };
    fs::write(
        &file,
        r#"
fn view(s: &string): println(s)
fn change(s: &mut string): s = "changed"
fn consume(s: string): println(s)
fn make() -> string: return "returned"
fn forward(s: &mut string):
    view(&s)
    change(s)
fn main():
    let mut a = "世界"
    view(&a)
    forward(&mut a)
    println(a)
    let b = a
    consume(b)
    a = make()
    println(a)
    let empty = ""
    view(&empty)
    println("embedded\ttext")
    return
"#,
    )
    .unwrap();
    let result = invoke("run");
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let stdout = String::from_utf8_lossy(&result.stdout);
    assert!(stdout.ends_with("世界\nchanged\nchanged\nreturned\n\nembedded\ttext\n"));
    // 构建进度（含 OUTPUT）走 stderr，stdout 只剩程序输出。
    let progress = String::from_utf8_lossy(&result.stderr);
    let artifact = progress
        .lines()
        .find_map(|line| line.strip_prefix("OUTPUT "))
        .unwrap();
    let direct = Command::new(artifact).output().unwrap();
    assert!(direct.status.success());
    assert_eq!(
        String::from_utf8_lossy(&direct.stdout),
        "世界\n世界\nchanged\nchanged\nreturned\n\nembedded\ttext\n"
    );
    for (source, error) in [
        ("fn main():\n    let a = \"x\"\n    let b = a\n    println(a)", "use after move"),
        ("fn eat(x: string): pass\nfn main():\n    let a = \"x\"\n    eat(a)\n    eat(a)", "use after move"),
        ("fn bad() -> &string: return &x\nfn main(): pass", "borrow escape"),
        ("fn main():\n    let a = \"x\"\n    let r: &string = &a", "borrow escape"),
        ("fn f(x: &mut string, y: &string): pass\nfn main():\n    let mut a = \"x\"\n    f(&mut a, &a)", "borrow conflict"),
        ("fn f(x: &string, y: string): pass\nfn main():\n    let a = \"x\"\n    f(&a, a)", "borrow conflict"),
        ("fn f(x: string, y: &string): pass\nfn main():\n    let a = \"x\"\n    f(a, &a)", "use after move"),
        ("fn f(x: &mut string): pass\nfn main():\n    let a = \"x\"\n    f(&mut a)", "immutable"),
        ("fn f(x: &string): x = \"x\"\nfn main(): pass", "immutable"),
        ("fn f(x: &mut string): pass\nfn main():\n    let mut a = \"x\"\n    f(a)", "write &mut a"),
        ("fn main(x: string): pass", "main must have"),
        ("fn f(): pass\nfn main(): return f()", "void function cannot return"),
        ("fn f(n: i64): return n\nfn main(): pass", "declares no return type, so it cannot return a value; write -> i64 after its parameters"),
        ("fn f(s: &string): return s\nfn main(): pass", "write -> string after its parameters"),
        ("fn f() -> string: pass\nfn main(): pass", "missing return: this function returns string"),
        ("fn f(x: string): pass\nfn main(): f()", "argument count"),
        ("fn main():\n    let a = \"x\"\n    a = \"y\"", "immutable"),
        ("fn main():\n    return\n    println(\"x\")", "unreachable"),
        ("fn nested(x: &mut string) -> string: return \"v\"\nfn f(x: &string, y: string): pass\nfn main():\n    let mut a = \"x\"\n    f(&a, nested(&mut a))", "borrow conflict"),
    ] {
        fs::write(&file, source).unwrap();
        let result = invoke("check");
        assert!(!result.status.success(), "accepted {source}");
        assert!(String::from_utf8_lossy(&result.stderr).contains(error), "{}", String::from_utf8_lossy(&result.stderr));
    }
    fs::write(
        &file,
        "fn f(a: &string, b: &string): pass\nfn main():\n    let a = \"x\"\n    f(&a, &a)\n    f(&a, &a)",
    )
    .unwrap();
    assert!(invoke("check").status.success());
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn plain_structs_enums_and_tuples_are_copied() {
    // 只含数字、布尔值与这类值的类型赋值时复制，原来的变量照样能用；含字符串的照旧移动。
    let root = std::env::temp_dir().join(format!("zam-plain-{}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    let path = root.join("main.zm");
    fs::write(
        &path,
        r#"struct P:
    x: i64
    y: f64

enum Dir:
    Up
    Step(n: i64)

struct Holder:
    p: P
    d: Dir

fn show(p: P):
    println(p)

fn main():
    let a = P(x: 1, y: 2.5)
    let b = a
    show(a)
    println(b)
    let h = Holder(p: a, d: Dir.Step(3))
    let c = h.p
    let d = h.d
    println(c)
    println(d)
    println(h)
    let ps = [a, b]
    println(ps)
    let t = (1, true)
    let (n, ok) = t
    println(t.0 + n)
    println(ok)
"#,
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_zam"))
        .arg("run")
        .arg(&path)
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
        "P(x=1, y=2.5)\nP(x=1, y=2.5)\nP(x=1, y=2.5)\nDir.Step(3)\nHolder(p=P(x=1, y=2.5), d=Dir.Step(3))\n[P(x=1, y=2.5), P(x=1, y=2.5)]\n2\nTrue\n"
    );
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn matching_a_call_result_owns_the_payload() {
    // match 调用结果：绑定拥有载荷，可以修改、移走；match 局部变量：绑定是借用，不能修改。
    let root = std::env::temp_dir().join(format!("zam-match-owned-{}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    let path = root.join("main.zm");
    let run = |source: &str| {
        fs::write(&path, source).unwrap();
        Command::new(env!("CARGO_BIN_EXE_zam"))
            .arg("run")
            .arg(&path)
            .env("ZAMAK_CACHE_DIR", root.join("cache"))
            .env("ZAMAK_LANG", "en")
            .output()
            .unwrap()
    };
    let output = run(include_str!("../../examples/values/match_owned.zm"));
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).replace("\r\n", "\n"),
        "['a', 'b']\n2\n[Job(id=4, tags=['x'])]\n['a']\nOption.Some(Job(id=5, tags=['a']))\n",
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let output = run("struct Job:\n    tags: [string]\n\nfn main():\n    let local = Option.Some(Job(tags: []))\n    match local:\n        Some(job): job.tags.append(\"x\")\n        None: pass\n");
    assert!(!output.status.success(), "changed a borrowed binding");
    let _ = fs::remove_dir_all(root);
}

#[test]
fn moving_a_field_uses_up_the_struct() {
    // 从局部结构体里移出列表、字典或结构体字段会用掉整个结构体；之后再用它是编译错误。
    let root = std::env::temp_dir().join(format!("zam-field-move-{}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    let path = root.join("main.zm");
    let run = |source: &str| {
        fs::write(&path, source).unwrap();
        Command::new(env!("CARGO_BIN_EXE_zam"))
            .arg("run")
            .arg(&path)
            .env("ZAMAK_CACHE_DIR", root.join("cache"))
            .env("ZAMAK_LANG", "en")
            .output()
            .unwrap()
    };
    let output = run("struct Store:\n    name: string\n    tasks: [string]\n\nfn take(s: Store) -> [string]:\n    s.tasks\n\nfn main():\n    let s = Store(name: \"a\", tasks: [\"x\", \"y\"])\n    let tasks = s.tasks\n    println(tasks)\n    println(take(Store(name: \"b\", tasks: [\"z\"])))\n");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).replace("\r\n", "\n"),
        "['x', 'y']\n['z']\n"
    );
    let output = run("struct S:\n    xs: [i64]\n\nfn main():\n    let s = S(xs: [1])\n    let a = s.xs\n    println(s.xs)\n");
    assert!(String::from_utf8_lossy(&output.stderr).contains("use after move: s"));
    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn moved_values_elide_redundant_drops() {
    let root = std::env::temp_dir().join(format!("zam-elide-drop-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    let path = root.join("main.zm");
    let dump = root.join("dump");
    fs::write(
        &path,
        r#"
struct Boxed:
    items: [string]

fn passthrough(s: string) -> string:
    let first = s
    let second = first
    second

fn pair_node(a: string, b: string) -> Boxed:
    Boxed(items: [a, b])

fn make_pair() -> (string, string):
    ("left", "right")

fn may_fail(should_fail: bool) -> i64!string:
    if should_fail:
        fail "boom"
    1

fn consume_pair(a: string, _b: i64) -> string:
    a

fn maybe_move(flag: bool, s: string) -> string:
    if flag:
        let taken = s
        return taken
    "fallback"

fn call_before_fail(should_fail: bool) -> string!string:
    let s = "keep"
    consume_pair(s, may_fail(should_fail)?)

fn main():
    println(passthrough("abc"))
    println(pair_node("p", "q"))
    let (l, r) = make_pair()
    println(f"{l}:{r}")
    println(maybe_move(true, "m1"))
    println(maybe_move(false, "m2"))
    let mut acc = "start"
    for i in range(3):
        let prev = acc
        acc = f"{prev}-{i}"
    println(acc)
    let r1 = call_before_fail(true) catch err: err
    let r2 = call_before_fail(false) catch err: err
    println(f"{r1}:{r2}")
"#,
    )
    .unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_zam"))
        .arg("run")
        .arg(&path)
        .env("ZAMAK_CACHE_DIR", root.join("cache"))
        .env("ZAMAK_DUMP_C", &dump)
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
        "abc\nBoxed(items=['p', 'q'])\nleft:right\nm1\nfallback\nstart-0-1-2\nboom:keep\n"
    );
    let c = fs::read_to_string(dump.join("main.c")).unwrap();
    let fn_body = |name: &str| -> String {
        let hex: String = format!("main:{name}")
            .as_bytes()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let needle = format!(" f{hex}(");
        let lines: Vec<&str> = c.lines().collect();
        let idx = lines
            .iter()
            .position(|line| !line.ends_with(';') && line.contains(&needle))
            .unwrap_or_else(|| panic!("missing definition for {needle} in generated C"));
        let mut depth: i32 = 1;
        let mut body = String::new();
        for line in &lines[idx + 1..] {
            for ch in line.chars() {
                if ch == '{' {
                    depth += 1;
                } else if ch == '}' {
                    depth -= 1;
                }
            }
            if depth == 0 {
                break;
            }
            body.push_str(line);
            body.push('\n');
        }
        body
    };
    let pass_body = fn_body("passthrough");
    assert!(
        !pass_body.contains("drop("),
        "expected no drop() in passthrough:\n{pass_body}"
    );
    let pair_body = fn_body("pair_node");
    assert!(
        !pair_body.contains("drop"),
        "expected no drop calls in pair_node:\n{pair_body}"
    );
    // `maybe_move`: false 分支未移走 `s`，块尾仍应保留 drop(&p1)。
    let maybe_body = fn_body("maybe_move");
    assert!(
        maybe_body.contains("drop(&p1)"),
        "expected drop(&p1) when false branch does not move p1:\n{maybe_body}"
    );
    let _ = fs::remove_dir_all(&root);
}

/// `let row = grid[1]`、`let ys = xs`（借来的参数）、`let rows = self.rows`：搬不出来的值，不可变的
/// 局部变量借用它，和 Python 看不出区别；要改就得有自己的一份，报错里写出 copy。
#[test]
fn an_immutable_let_borrows_what_it_cannot_move() {
    let case = Case::new("ownership", "let-borrows");
    let output = case.run("struct Table:\n    rows: [[i64]]\n    fn first(&self) -> i64:\n        let rows = self.rows\n        let row = rows[0]\n        row[0]\nstruct Item:\n    name: string\n    tags: [string]\nfn count(xs: &[i64], name: &string) -> i64:\n    let ys = xs\n    let who = name\n    print(who, ys)\n    len(ys)\nfn main():\n    let mut grid = [[1, 2], [3, 4]]\n    if True:\n        let row = grid[1]\n        print(row, row[0], len(row))\n    grid.append([5])\n    print(Table(grid).first(), count([7, 8], \"n\"))\n    let items = [Item(\"a\", [\"x\"])]\n    let item = items[0]\n    print(item.name, item.tags[0])\n    let pairs = [(\"k\", [1])]\n    let pair = pairs[0]\n    print(pair[0], pair[1])\n");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).replace("\r\n", "\n"),
        "[3, 4] 3 2\nn [7, 8]\n1 2\na x\nk [1]\n"
    );
    for (body, message) in [
        (
            "let row = grid[1]\n    grid.append([5])\n    print(row)",
            "borrow conflict",
        ),
        ("let mut row = grid[1]", "write let mut row = copy(grid[1])"),
        ("let row: [i64] = grid[1]", "write let row = copy(grid[1])"),
    ] {
        let source = format!("fn main():\n    let mut grid = [[1], [2]]\n    {body}\n");
        let output = case.run(&source);
        assert!(!output.status.success(), "accepted {source}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains(message), "{source}: {stderr}");
    }
}
