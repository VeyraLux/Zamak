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

/// 变体构造、语句与表达式两种 match、`_` 分支、借用载荷、枚举列表、匹配临时值与列表元素。
#[test]
fn enums_example_runs() {
    let case = Case::new("enums", "example");
    let output = case.run(include_str!("../../examples/control/enums.zm"));
    assert_eq!(
        stdout(&output),
        "circle 1.0 -> 3.00\nrect 2.0x3.5 -> 7.00\nlabel hi -> 0.00\nempty -> 0.00\n12\ncircle 2.0\nmade empty\n1.0\n2\nhi\n"
    );
}

/// 示例：把算式切成枚举记号再求值，错误经 `fail` 与 `catch` 处理。
#[test]
fn calculator_example_runs() {
    let case = Case::new("enums", "calc");
    let output = case.run_with_input(
        include_str!("../../examples/control/calc.zm"),
        b"1 + 2 * 3\r\n10 / 3 - 4\n\n2 * 3 * 4 - 5\n7 / 0\n8 +\n3 x 4\n",
    );
    assert_eq!(
        stdout(&output),
        "1 + 2 * 3 = 7\n10 / 3 - 4 = -1\n2 * 3 * 4 - 5 = 19\n7 / 0 -> error: division by zero\n8 + -> error: missing number after operator\n3 x 4 -> error: unexpected character at 2\n"
    );
}

/// 枚举放进结构体字段与字典；分支里的 break/continue/return 和所有权合并都按普通代码块处理。
#[test]
fn enums_in_fields_maps_and_control_flow() {
    let case = Case::new("enums", "fields");
    let output = case.run(
        r#"enum Status:
    Open
    Done(by: string)
struct Task:
    title: string
    status: Status
fn label(s: &Status) -> string:
    match s:
        Open: "open"
        Done(by): f"done by {by}"
fn main():
    let mut tasks: [Task] = []
    tasks.push(Task(title: "a", status: Status.Open))
    tasks.push(Task(title: "b", status: Status.Done("ann")))
    tasks.push(Task(title: "c", status: Status.Open))
    tasks[2].status = Status.Done("bob")
    let mut done = 0
    for i in 0..tasks.len():
        match tasks[i].status:
            Open:
                continue
            Done(_):
                done += 1
    println(done)
    for t in &tasks:
        println(f"{t.title}: {label(&t.status)}")
    let mut owners: {string: Status} = {}
    owners["x"] = Status.Done("cid")
    println(label(&owners["x"]))
    let name = "kept"
    let moved = match owners["x"]:
        Done(by): by == "cid"
        Open: false
    println(moved)
    println(name)
    let mut n = 0
    while true:
        match Status.Open:
            Open:
                n += 1
                if n == 3:
                    break
            _:
                return
    println(n)
"#,
    );
    assert_eq!(
        stdout(&output),
        "2\na: open\nb: done by ann\nc: done by bob\ndone by cid\nTrue\nkept\n3\n"
    );
}

/// 分支要覆盖所有变体；变体名与载荷个数要对；载荷是只读借用；匹配期间不能改被匹配的值。
#[test]
fn checker_rejects_enum_misuse() {
    let case = Case::new("enums", "reject");
    for (body, message) in [
        ("match s:\n        Circle(r): println(r)", "match on Shape does not cover Rect, Label, Empty"),
        ("match s:\n        _: println(1)\n        Empty: println(2)", "unreachable match arm after _"),
        ("match s:\n        Empty: println(1)\n        Empty: println(2)\n        _: println(3)", "duplicate match arm Empty"),
        ("match s:\n        Square(x): println(1)\n        _: println(2)", "unknown variant Square of Shape"),
        ("match s:\n        Rect(w): println(w)\n        _: println(2)", "Shape.Rect has 2 field(s), but the pattern binds 1"),
        ("match s:\n        Rect(w, w): println(w)\n        _: println(2)", "duplicate binding w"),
        ("let r = 1\n    match s:\n        Circle(r): println(r)\n        _: println(2)", "duplicate binding r"),
        ("let t = Shape.Triangle(1.0)", "unknown variant Triangle of Shape"),
        ("let t = Shape.Circle()", "argument count mismatch for Shape.Circle"),
        ("let t = Shape(r: 1.0)", "Shape is an enum"),
        ("let t = Point.Origin", "Point is a struct, not an enum"),
        ("match 5:\n        _: println(1)", "match requires an enum value"),
        ("match s:\n        _:\n            s = Shape.Empty", "borrowed by an enclosing for loop"),
        ("println(s.r)", "unknown field r"),
        ("println(s < s)", "only support == and !="),
        ("let o = Option.Some([1])\n    let a = o\n    match o:\n        _: println(1)", "use after move: o"),
        ("let x = match s:\n        Circle(r):\n            let y = r\n            y\n        _: 0.0", "a match expression arm holds a single value"),
        ("match s:\n        Circle(r) => println(r)\n        _ => println(0)", "arms are written Circle(r): value, not =>"),
        ("match s: _: println(1)", "expected the match arms on the following lines"),
    ] {
        let source = format!(
            "enum Shape:\n    Circle(r: f64)\n    Rect(w: f64, h: f64)\n    Label(text: string)\n    Empty\nstruct Point:\n    x: i64\nfn main():\n    let mut s = Shape.Circle(1.0)\n    {body}\n"
        );
        let output = case.run(&source);
        assert!(!output.status.success(), "accepted {source}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains(message), "{source}\n{stderr}");
    }
    for (source, message) in [
        (
            "enum Empty: pass\nfn main(): pass\n",
            "expected at least one variant in enum Empty",
        ),
        (
            "enum Bad:\n    lower\nfn main(): pass\n",
            "enum variant names must start with an uppercase letter",
        ),
        (
            "enum Bad:\n    A\n    A\nfn main(): pass\n",
            "duplicate variant Bad.A",
        ),
        (
            "enum Bad:\n    A(x: &string)\nfn main(): pass\n",
            "enums cannot store references",
        ),
        (
            "enum List:\n    Cons(tail: List)\n    Nil\nfn main(): pass\n",
            "main.zm:2:10\n",
        ),
        (
            "enum List:\n    Cons(tail: List)\n    Nil\nfn main(): pass\n",
            "every List holds another List in Cons.tail, without end; write tail: [List] instead",
        ),
        (
            "struct Node:\n    value: i64\n    next: Node | None\nfn main(): pass\n",
            "every Node holds another Node in next, without end; write next: [Node] instead",
        ),
        (
            "struct A:\n    b: B\nstruct B:\n    a: A | None = None\nfn main(): pass\n",
            "every A holds another A in b, without end; write b: [B] instead",
        ),
    ] {
        let output = case.run(source);
        assert!(!output.status.success(), "accepted {source}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains(message), "{source}\n{stderr}");
    }
}

#[test]
fn an_arm_can_give_a_borrowed_string_and_another_a_new_one() {
    let case = Case::new("enums", "mixed-arms");
    let output = case.run(
        r#"enum S:
    Named(name: string)
    Empty

fn label(s: &S) -> string:
    return match s:
        Named(n): n
        Empty: "none"

fn pick(a: &string, first: bool) -> string:
    return a if first else a + "!"

fn main():
    println(label(S.Named("x")), label(S.Empty), pick("a", True), pick("a", False))
"#,
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim_end(),
        "x none a a!"
    );
}

/// 以 `None` 开头的列表、字典、元组自己看不出类型，直接当实参时按参数的类型来。
#[test]
fn a_literal_that_starts_with_none_can_be_an_argument() {
    let case = Case::new("enums", "none-first");
    let output = case.run(
        r#"fn show(xs: &[i64 | None], d: &{string: i64 | None}, t: (string, i64 | None)):
    print(xs, d, t)

fn pick(x: i64 | None) -> i64:
    return x or 7

fn main():
    let k = 2
    show([None, 25], {"a": None, "b": 1}, ("t", None))
    show([None if k == 2 else 3], {"a": 1}, ("t", 4))
    print(pick(None if k == 2 else 3), pick(3 if k == 2 else None))
"#,
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).replace("\r\n", "\n"),
        "[None, 25] {'a': None, 'b': 1} ('t', None)\n[None] {'a': 1} ('t', 4)\n7 3\n"
    );
}
