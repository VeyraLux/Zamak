mod common;

use std::fs;
use std::process::Command;

fn stdout(output: &std::process::Output) -> String {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).replace("\r\n", "\n")
}

#[test]
fn struct_declarations_and_rejections() {
    let path = std::env::temp_dir().join(format!("zam-structs-{}.zm", std::process::id()));
    for (source, accepted) in [
        (
            "pub struct Person:\n    name: string\n    age: i64\n    active: bool\nfn main(): pass",
            true,
        ),
        ("struct Empty: pass\nfn main(): pass", true),
        (
            "struct Person:\n    name: string\n    name: bool\nfn main(): pass",
            false,
        ),
        ("struct Person:\n    name: &string\nfn main(): pass", false),
        (
            "struct Person:\n    name: &mut string\nfn main(): pass",
            false,
        ),
        (
            "struct Person: pass\nstruct Person: pass\nfn main(): pass",
            false,
        ),
        (
            "struct Person: pass\nfn Person(): pass\nfn main(): pass",
            false,
        ),
        (
            "fn Person(): pass\nstruct Person: pass\nfn main(): pass",
            false,
        ),
        ("struct string: pass\nfn main(): pass", false),
        ("struct Person:\n    child: Person\nfn main(): pass", false),
        ("struct Person: pass\nfn main(): let p = Person()", true),
        (
            "struct Person:\n    x: i64\nfn main(): let p = Person(1)",
            true,
        ),
        (
            "struct Person:\n    x: i64\nfn main(): let p = Person(x: 1 y: 2)",
            false,
        ),
        ("fn Helper(): pass\nfn main(): pass", false),
    ] {
        fs::write(&path, source).unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_zam"))
            .arg("check")
            .arg(&path)
            .env("ZAMAK_LANG", "en")
            .output()
            .unwrap();
        assert_eq!(
            output.status.success(),
            accepted,
            "{source}\n{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    let declaration = "struct Person:\n    name: string\n    age: i64\n";
    for body in [
        "let p = Person(name: \"a\")",
        "let p = Person(\n        name: \"a\",\n        age: true,\n    )",
        "let p = Person(\n        name: \"a\",\n        age: 1,\n        age: 2,\n    )",
        "let p = Person(\n        name: \"a\",\n        age: 1,\n    )\n    let q = p\n    println(p.age)",
    ] {
        fs::write(&path, format!("{declaration}fn main():\n    {body}")).unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_zam"))
            .arg("check")
            .arg(&path)
            .env("ZAMAK_LANG", "en")
            .output()
            .unwrap();
        assert!(!output.status.success(), "accepted {body}");
    }
    fs::write(&path, format!("{declaration}fn main():\n    let mut p = Person(\n        name: \"first\",\n        age: 41,\n    )\n    let q = p\n    println(q.age + 1)\n    p = Person(\n        name: \"second\",\n        age: 7,\n    )\n    println(p.age)" )).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_zam"))
        .arg("run")
        .arg(&path)
        .env("ZAMAK_LANG", "en")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stdout).ends_with("42\n7\n"));
    for body in [
        "let p = Person(\n        name: \"a\",\n        age: 1,\n    )\n    p.age = 2",
        "let mut p = Person(\n        name: \"a\",\n        age: 1,\n    )\n    p.age = true",
        "let mut p = Person(\n        name: \"a\",\n        age: 1,\n    )\n    p.missing = 2",
        "let mut p = Person(\n        name: \"a\",\n        age: 1,\n    )\n    let q = p\n    p.name = \"b\"",
    ] {
        fs::write(&path, format!("{declaration}fn main():\n    {body}")).unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_zam"))
            .arg("check")
            .arg(&path)
            .env("ZAMAK_LANG", "en")
            .output()
            .unwrap();
        assert!(!output.status.success(), "accepted {body}");
    }
    fs::write(&path, format!("{declaration}fn replacement() -> string: return \"updated\"\nfn main():\n    let mut p = Person(\n        name: \"first\",\n        age: 0,\n    )\n    println(p.name)\n    println(p.name)\n    while p.age < 3:\n        p.name = replacement()\n        p.age = p.age + 1\n    let s = \"moved\"\n    p.name = s\n    println(p.name)\n    println(p.age)\n    let q = p\n    println(q.name)" )).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_zam"))
        .arg("run")
        .arg(&path)
        .env("ZAMAK_LANG", "en")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stdout).ends_with("first\nfirst\nmoved\n3\nmoved\n"));
    for source in [
        "fn take(p: Missing): pass\nfn main(): pass",
        "struct Person: pass\nfn take() -> &Person: pass\nfn main(): pass",
        "struct Person: pass\nfn make() -> Person: return 1\nfn main(): pass",
        "struct Person:\n    name: string\nfn take(p: Person): pass\nfn main():\n    let p = Person(name: \"a\")\n    take(p)\n    take(p)",
        "struct Person: pass\nstruct Other: pass\nfn take(p: Person): pass\nfn main(): take(Other())",
        "struct Person: pass\nfn main(): let p: Missing = Person()",
    ] {
        fs::write(&path, source).unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_zam")).arg("check").arg(&path).output().unwrap();
        assert!(!output.status.success(), "accepted {source}");
    }
    fs::write(&path, "struct Person:\n    name: string\nfn make() -> Person: Person(name: \"returned\")\nfn relay(p: Person) -> Person: return p\nfn consume(p: Person): println(p.name)\nfn main():\n    let p: Person = relay(make())\n    consume(p)\n    relay(make())\n").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_zam"))
        .arg("run")
        .arg(&path)
        .env("ZAMAK_LANG", "en")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stdout).ends_with("returned\n"));
    for source in [
        "struct A:\n    b: B\nstruct B:\n    a: A\nfn main(): pass",
        "struct A:\n    b: Missing\nfn main(): pass",
        "struct B:\n    s: string\nstruct A:\n    b: B\nfn main():\n    let a = A(b: B(s: \"x\"))\n    let b = a.b\n    println(a.b.s)",
        "struct B:\n    s: string\nstruct A:\n    b: B\nfn main():\n    let a = A(b: B(s: \"x\"))\n    println(a.b < a.b)",
        "struct B:\n    s: string\nstruct A:\n    b: B\nfn main():\n    let a = A(b: B(s: \"x\"))\n    println(a == 1)",
        "struct B:\n    s: string\nstruct A:\n    b: B\nfn main():\n    let mut a = A(b: B(s: \"x\"))\n    a.b = a.b",
    ] {
        fs::write(&path, source).unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_zam"))
            .arg("check")
            .arg(&path)
            .env("ZAMAK_LANG", "en")
            .output()
            .unwrap();
        assert!(!output.status.success(), "accepted {source}");
    }
    fs::write(&path, "struct Leaf:\n    name: string\nstruct Branch:\n    leaf: Leaf\nstruct Root:\n    branch: Branch\nfn leaf() -> Leaf: Leaf(name: \"nested\")\nfn root() -> Root: Root(branch: Branch(leaf: leaf()))\nfn consume(r: Root): println(8)\nfn main():\n    let mut r = root()\n    r.branch = Branch(leaf: leaf())\n    r.branch.leaf = leaf()\n    r.branch.leaf.name = \"deep\"\n    println(r.branch.leaf.name)\n    let q = r\n    consume(q)\n    r = root()\n    root()\n").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_zam"))
        .arg("run")
        .arg(&path)
        .env("ZAMAK_LANG", "en")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stdout).ends_with("deep\n8\n"));
    let nested = "struct Leaf:\n    name: string\n    age: i64\nstruct Root:\n    leaf: Leaf\n";
    for body in [
        "let r = Root(leaf: Leaf(\n            name: \"a\",\n            age: 1,\n        ))\n    r.leaf.age = 2",
        "let mut r = Root(leaf: Leaf(\n            name: \"a\",\n            age: 1,\n        ))\n    r.leaf.age = true",
        "let r = Root(leaf: Leaf(\n            name: \"a\",\n            age: 1,\n        ))\n    println(r.leaf.age.bad)",
        "let r = Root(leaf: Leaf(\n            name: \"a\",\n            age: 1,\n        ))\n    let q = r\n    println(r.leaf.name)",
        "let r = Root(leaf: Leaf(\n            name: \"a\",\n            age: 1,\n        ))\n    println(r.leaf.missing)",
    ] {
        fs::write(&path, format!("{nested}fn main():\n    {body}")).unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_zam"))
            .arg("check")
            .arg(&path)
            .env("ZAMAK_LANG", "en")
            .output()
            .unwrap();
        assert!(!output.status.success(), "accepted {body}");
    }
    fs::write(&path, format!("{nested}fn main():\n    let mut r = Root(leaf: Leaf(\n            name: \"first\",\n            age: 1,\n        ))\n    println(r.leaf.name)\n    r.leaf.name = \"second\"\n    r.leaf.age = r.leaf.age + 1\n    println(r.leaf.age)\n    println(r.leaf.name)\n    let q = r\n    println(q.leaf.name)" )).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_zam"))
        .arg("run")
        .arg(&path)
        .env("ZAMAK_LANG", "en")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stdout).ends_with("first\n2\nsecond\nsecond\n"));
    let legacy = path.with_extension("zam");
    fs::copy(&path, &legacy).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_zam"))
        .arg("check")
        .arg(&legacy)
        .env("ZAMAK_LANG", "en")
        .output()
        .unwrap();
    assert!(
        !output.status.success(),
        "legacy source extension must be rejected"
    );
    fs::remove_file(legacy).unwrap();
    fs::remove_file(path).unwrap();
}

/// 名字以 `_` 开头的字段只属于定义结构体的模块（#57）。别的模块不能读写它，也不能用字面量
/// 构造这个结构体；它的公开字段只读，同 Python 不可变的 date。否则 `ui.Label(_id: 12345)`
/// 能从安全代码伪造 C 指针，`d.month = 13` 能造出非法日期。
#[test]
fn private_fields_belong_to_their_module() {
    let root = std::env::temp_dir().join(format!("zam-structs-private-{}", std::process::id()));
    fs::create_dir_all(root.join("src")).unwrap();
    let zam = |command: &str, target: &std::path::Path| {
        Command::new(env!("CARGO_BIN_EXE_zam"))
            .arg(command)
            .arg(target)
            .env("ZAMAK_CACHE_DIR", root.join("cache"))
            .env("ZAMAK_LANG", "en")
            .output()
            .unwrap()
    };
    let file = root.join("main.zm");
    let date = "use std/datetime\nfn main() -> !string:\n    let mut d = datetime.date(2026, 1, 31)?\n    let mut ds = [d]\n";
    let makers = "use datetime.date(...), datetime.date_from_days(...), datetime.date_from_iso(...) or datetime.today(...)";
    for (source, message) in [
        (format!("{date}    println(d._days)\n"), "datetime.Date._days is private to std/datetime".to_owned()),
        (format!("{date}    println(f\"{{d._days}}\")\n"), "datetime.Date._days is private to std/datetime".to_owned()),
        (format!("{date}    println(datetime.today()._days)\n"), "datetime.Date._days is private to std/datetime".to_owned()),
        (format!("{date}    println(ds[0]._days)\n"), "datetime.Date._days is private to std/datetime".to_owned()),
        (format!("{date}    d.month = 13\n"), format!("datetime.Date.month is read-only outside std/datetime; {makers}")),
        (format!("{date}    d.day += 1\n"), "datetime.Date.day is read-only outside std/datetime".to_owned()),
        (format!("{date}    ds[0].day = 40\n"), "datetime.Date.day is read-only outside std/datetime".to_owned()),
        (
            "use std/datetime\nstruct Event:\n    when: datetime.Date\nfn main() -> !string:\n    let mut e = Event(when: datetime.date(2026, 1, 31)?)\n    e.when.day = 40\n".to_owned(),
            "datetime.Date.day is read-only outside std/datetime".to_owned(),
        ),
        (
            "use std/datetime\nfn main():\n    let d = datetime.Date(year: 2026, month: 13, day: 40)\n".to_owned(),
            format!("datetime.Date has private fields, so only std/datetime can build it; {makers}"),
        ),
        (
            "use std/datetime\nfn main():\n    let t = datetime.TimeDelta(days: 1, seconds: 0, microseconds: 0, _total: 0)\n".to_owned(),
            "datetime.TimeDelta has private fields, so only std/datetime can build it; use datetime.timedelta(...)".to_owned(),
        ),
        (
            "use std/ui\nfn main():\n    let label = ui.Label(_id: 12345)\n    label.set_text(\"x\")\n".to_owned(),
            "ui.Label has private fields, so only std/ui can build it; use ui.label(...)".to_owned(),
        ),
        (
            "use std/bigint\nfn main():\n    let n = bigint.from_int(5)\n    println(n._digits.len())\n".to_owned(),
            "bigint.BigInt._digits is private to std/bigint".to_owned(),
        ),
        (
            "use std/bigint\nfn main():\n    let mut n = bigint.from_int(5)\n    n._negative = true\n".to_owned(),
            "bigint.BigInt._negative is private to std/bigint".to_owned(),
        ),
        (
            "use std/re\nfn main():\n    let m = re.Match(_spans: [], _texts: [], _names: {})\n".to_owned(),
            "re.Match has private fields, so only std/re can build it\n".to_owned(),
        ),
        (
            "use std/bigint\nfn show(xs: &[i64]):\n    println(len(xs))\nfn main():\n    let n = bigint.from_int(5)\n    show(&n._digits)\n".to_owned(),
            "bigint.BigInt._digits is private to std/bigint".to_owned(),
        ),
        // 编译期派生（json、cli）同字面量：不能替别的库构造或读出有私有字段的结构体，
        // 同 Python 的 json.dumps(date) 报 TypeError。
        (
            "use std/json\nuse std/ui\nfn main() -> !string:\n    let label: ui.Label = json.decode(\"{\\\"_id\\\": 12345}\")?\n    println(label.handle())\n".to_owned(),
            "ui.Label has private fields, so only std/ui can build it".to_owned(),
        ),
        (
            "use std/cli\nuse std/datetime\nfn main() -> !string:\n    let given = [\"--year\", \"2026\", \"--month\", \"13\", \"--day\", \"40\"]\n    let d: datetime.Date = cli.parse(given)?\n    println(d)\n".to_owned(),
            "datetime.Date has private fields, so only std/datetime can build it".to_owned(),
        ),
        (
            "use std/json\nuse std/datetime\nfn main() -> !string:\n    let d = datetime.date(2026, 1, 31)?\n    println(json.encode(d)?)\n".to_owned(),
            "datetime.Date has private fields, so it can't be written as JSON".to_owned(),
        ),
    ] {
        fs::write(&file, &source).unwrap();
        let output = zam("check", &file);
        let stderr = String::from_utf8_lossy(&output.stderr).replace("\r\n", "\n");
        assert!(!output.status.success(), "accepted {source}");
        assert!(stderr.contains(&message), "{source}\n{stderr}");
        assert!(stderr.contains("[ZM205]"), "{stderr}");
    }

    // 读公开字段、比较、复制、打印、调方法、整个换掉都照常；打印同 Python 的 str()。
    fs::write(&file, "use std/datetime\nfn main() -> !string:\n    let d = datetime.date(2026, 1, 31)?\n    let mut f = d.add_days(1)\n    println(f\"{d.year} {d.month} {d.day} {d == d} {d < f}\")\n    println(f\"{d} {f} {d.days_since(&datetime.date(1970, 1, 1)?)}\")\n    f = datetime.date(2027, 2, 1)?\n    println(f)\n    let t = datetime.datetime_from_iso(\"2026-01-01T08:30:00.25+08:00\")?\n    println(t)\n    println(t.to_utc().isoformat())\n    let delta = datetime.timedelta(days=1, seconds=5)\n    println(f\"{delta} {delta.days} {delta.total_microseconds()}\")\n").unwrap();
    let output = zam("run", &file);
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "2026 1 31 True True\n2026-01-31 2026-02-01 20484\n2027-02-01\n2026-01-01 08:30:00.250000+08:00\n2026-01-01T00:30:00.250000+00:00\n1 day, 0:00:05 1 86405000000\n",
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    // 项目自己的结构体照常经 JSON 读写私有字段，例如 MongoDB 文档的 `_id`。
    fs::write(&file, "use std/json\nstruct Doc:\n    _id: string\n    name: string\nfn main() -> !string:\n    let d: Doc = json.decode(\"{\\\"_id\\\": \\\"a1\\\", \\\"name\\\": \\\"x\\\"}\")?\n    println(d._id)\n    println(json.encode(d)?)\n").unwrap();
    let output = zam("run", &file);
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "a1\n{\"_id\": \"a1\", \"name\": \"x\"}\n",
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    // 用户自己的模块同样适用：模块里随便用，模块外只能经过它的函数。
    fs::write(
        root.join("zam.toml"),
        "[project]\nname = \"bags\"\nentry = \"src/main.zm\"\nmodules = \"src\"\n",
    )
    .unwrap();
    fs::write(
        root.join("src/bag.zm"),
        "pub struct Bag:\n    items: [i64]\n    _count: i64\n\n    pub fn add(&mut self, x: i64):\n        self.items.append(x)\n        self._count += 1\n\n    pub fn count(&self) -> i64: self._count\n\npub fn new() -> Bag: Bag(items: [], _count: 0)\n",
    )
    .unwrap();
    let main =
        "use bag\nfn grow(xs: &mut [i64]): xs.append(1)\nfn main():\n    let mut b = bag.new()\n";
    for (body, message) in [
        (
            "b.items.append(1)",
            "Bag.items is read-only outside bag; use bag.new(...)",
        ),
        ("grow(&mut b.items)", "Bag.items is read-only outside bag"),
        ("b.items[0] = 1", "Bag.items is read-only outside bag"),
        (
            "let mut bags = [bag.new()]\n    bags[0].items.append(1)",
            "Bag.items is read-only outside bag",
        ),
        (
            "let mut bags = [bag.new()]\n    for each in &mut bags:\n        each.items.append(1)",
            "Bag.items is read-only outside bag",
        ),
        ("println(b._count)", "Bag._count is private to bag"),
        (
            "b = bag.Bag(items: [], _count: 9)",
            "Bag has private fields, so only bag can build it; use bag.new(...)",
        ),
    ] {
        fs::write(root.join("src/main.zm"), format!("{main}    {body}\n")).unwrap();
        let output = zam("check", &root);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains(message), "{body}\n{stderr}");
    }
    fs::write(
        root.join("src/main.zm"),
        format!("{main}    b.add(3)\n    b.add(4)\n    println(b.items)\n    println(b.count())\n    println(len(b.items))\n"),
    )
    .unwrap();
    let output = zam("run", &root);
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "[3, 4]\n2\n2\n",
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    fs::remove_dir_all(root).unwrap();
}

/// 字段的默认值，同 Python 的 dataclass：列表和字典每次都是新的一份。期望值用 CPython 3.13 核对过。
#[test]
fn fields_take_default_values() {
    let case = common::Case::new("structs", "defaults");
    let output = case.run(include_str!("../../examples/structs/defaults.zm"));
    assert_eq!(
        stdout(&output),
        "Server(host='alpha', port=8080, tags=['new'], level=Level.Info, note=None)\nServer(host='beta', port=9000, tags=[], level=Level.Debug, note=None)\ngamma 8080 ['old'] None\nOptions(name='world', times=2, color=False)\n"
    );
    let output = case.run(
        r#"const LIMIT: i64 = 10

enum Shape:
    Dot
    Named(name: string, sides: i64)

struct Plain:
    a: i64 = 1
    b: string = "z"
    size: (i64, string) = (0, "x")
    limits: {string: i64} = {"a": LIMIT, "b": LIMIT * 2}
    seen: {i64} = {1}
    angle: f64 = math.pi

struct Stack[T]:
    items: [T] = []
    top: T | None = None

struct More:
    empty: {string} = set()
    ratio: f64 = 2
    power: i64 = 2 ** 10
    count: i64 | None = 3
    shape: Shape = Shape.Named("box", 4)
    shapes: [Shape] = [Shape.Dot]

fn area(size: (i64, i64) = (2, 3), shape: Shape = Shape.Dot) -> i64:
    return size[0] * size[1]

fn main():
    let mut p = Plain()
    let q = Plain(2, b="y")
    p.limits["c"] = 3
    print(p, q)
    print(Plain(b="w") == Plain(1, "w"))
    let s: Stack[i64] = Stack()
    print(s, Stack(["q"]), More())
    print(area(), area((1, 1)))
"#,
    );
    assert_eq!(
        stdout(&output),
        "Plain(a=1, b='z', size=(0, 'x'), limits={'a': 10, 'b': 20, 'c': 3}, seen={1}, angle=3.141592653589793) Plain(a=2, b='y', size=(0, 'x'), limits={'a': 10, 'b': 20}, seen={1}, angle=3.141592653589793)\nTrue\nStack(items=[], top=None) Stack(items=['q'], top=None) More(empty=set(), ratio=2.0, power=1024, count=3, shape=Shape.Named('box', 4), shapes=[Shape.Dot])\n6 1\n"
    );
    // JSON 里的 null 不算没有：类型对不上照样报错。
    let output = case.run("struct P:\n    a: i64 = 1\n    b: string | None = \"x\"\nfn main() -> !string:\n    let p: P = json.decode(\"{}\")?\n    let q: P = json.decode(\"{\\\"b\\\": null, \\\"a\\\": 2}\")?\n    print(p, q)\n    let r: P = json.decode(\"{\\\"a\\\": null}\") catch e:\n        print(e)\n        return\n");
    assert_eq!(
        stdout(&output),
        "P(a=1, b='x') P(a=2, b=None)\na: the JSON value is not a number\n"
    );
    for (fields, message) in [
        (
            "a: i64 = 1\n    b: i64",
            "field b needs a default value because an earlier field has one",
        ),
        ("a: i64 = \"x\"", "the default value of a is not i64"),
        ("a: i64 | None = \"x\"", "the default value of a is not"),
        (
            "a: (i64, i64) = (1, \"x\")",
            "the default value of a is not (i64, i64)",
        ),
        (
            "a: {string} = {1}",
            "the default value of a is not {string}",
        ),
        ("a: C = C.Blue", "unknown variant Blue of C"),
        ("a: C = D.Red", "the default value of a is not C"),
        ("a: i64 = f()", "a default value is a constant"),
        ("a: [P] = [P()]", "a default value is a constant"),
    ] {
        // 默认值在声明处就检查，没有用到也报。
        let output = case.run(&format!(
            "enum C:\n    Red\nenum D:\n    Red\nfn f() -> i64: 1\nstruct P:\n    {fields}\nfn main(): pass\n"
        ));
        assert!(!output.status.success(), "accepted {fields}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains(message), "{fields}: {stderr}");
    }
    let output = case.run("struct P:\n    a: i64\n    b: i64 = 2\nfn main(): print(P(b=1))\n");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("missing struct field a"), "{stderr}");
}

/// 泛型结构体的字段又用到别的泛型类型（`Option[T]`、`Page[T]`）时，也能读写 JSON。
#[test]
fn generic_structs_with_generic_fields_convert_to_json() {
    let case = common::Case::new("structs", "generic-json");
    let output = case.run(
        r#"use std/json

struct Page[T]:
    items: [T]
    next: Option[T]

struct Book[T]:
    pages: {string: Page[T]}

fn main() -> !string:
    let page: Page[string] = json.decode('{"items": ["x"], "next": "y"}')?
    print(page, json.encode(&page)?)
    let book: Book[i64] = json.decode('{"pages": {"a": {"items": [1, 2]}}}')?
    print(book, json.encode(&book)?)
"#,
    );
    assert_eq!(
        stdout(&output),
        "Page(items=['x'], next='y') {\"items\": [\"x\"], \"next\": \"y\"}\nBook(pages={'a': Page(items=[1, 2], next=None)}) {\"pages\": {\"a\": {\"items\": [1, 2], \"next\": null}}}\n"
    );
    // 字段每一层都用到更大的类型：报错，不能一直展开下去。
    let output = case.run("struct N[T]:\n    value: T\n    more: [N[Option[T]]]\n\nfn main():\n    let n: N[i64] = N(1, [])\n    print(n.value)\n");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("the generic type N never ends: a field of it needs a larger N"),
        "{stderr}"
    );
}
