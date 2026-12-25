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

fn rejects(case: &Case, cases: &[(&str, &str)]) {
    for (source, message) in cases {
        let output = case.run(source);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(!output.status.success(), "accepted {source}");
        assert!(stderr.contains(message), "{source}: {stderr}");
    }
}

#[test]
fn defaults_and_keyword_arguments_fill_parameters_by_name() {
    let case = Case::new("arguments", "example");
    let output = case.run(include_str!("../../examples/values/arguments.zm"));
    assert_eq!(
        stdout(&output),
        "a:80 timeout=5.0 retries=3\nb:8080 timeout=5.0 retries=3\nc:80 timeout=1.5 retries=3\n\
d:80 timeout=2.0 retries=0\nhello, Ada\nhello, Ada!\nPoint(x=1, y=7)\nPoint(x=4, y=2)\n"
    );
}

#[test]
fn defaults_cross_modules_and_evaluate_in_the_callee() {
    // 默认值 PORT 是 net 模块的私有常量：在被调函数的模块里解析，调用方看不见它也没关系。
    let case = Case::new("arguments", "modules");
    let project = case.path("app");
    std::fs::create_dir_all(project.join("src")).unwrap();
    std::fs::write(
        project.join("zam.toml"),
        "[project]\nname = \"app\"\nentry = \"src/main.zm\"\nmodules = \"src\"\n",
    )
    .unwrap();
    std::fs::write(
        project.join("src/net.zm"),
        "const PORT = 443\n\npub fn url(host: &string, port: i64 = PORT, secure: bool = true) -> string:\n    let scheme = if secure: \"https\" else: \"http\"\n    f\"{scheme}://{host}:{port}\"\n",
    )
    .unwrap();
    std::fs::write(
        project.join("src/main.zm"),
        "use net\n\nfn main():\n    println(net.url(\"a\"))\n    println(net.url(\"b\", secure=false, port=80))\n",
    )
    .unwrap();
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_zam"))
        .arg("run")
        .arg(&project)
        .env("ZAMAK_CACHE_DIR", case.path("cache"))
        .env("ZAMAK_LANG", "en")
        .output()
        .unwrap();
    assert_eq!(stdout(&output), "https://a:443\nhttp://b:80\n");
}

#[test]
fn wrong_keyword_calls_are_rejected() {
    let case = Case::new("arguments", "errors");
    let f = "fn f(a: i64, b: i64 = 2) -> i64: a + b\n\n";
    rejects(
        &case,
        &[
            (
                &format!("{f}fn main(): println(f(1, c=3))\n"),
                "f got an unexpected keyword argument c; its parameters are a, b",
            ),
            (
                &format!("{f}fn main(): println(f(1, a=3))\n"),
                "f got multiple values for argument a",
            ),
            (
                &format!("{f}fn main(): println(f(b=1, 2))\n"),
                "positional argument follows keyword argument",
            ),
            (
                &format!("{f}fn main(): println(f(b=3))\n"),
                "missing argument a in the call to f",
            ),
            (
                "fn main():\n    let g = fn(x: i64) -> i64: x\n    println(g(x=1))\n",
                "keyword argument x=... only goes in a call to a function or method",
            ),
            (
                "use std/math\nfn main(): println(math.sqrt(x=4.0))\n",
                "sqrt takes positional arguments only",
            ),
            (
                "fn h(a: i64 = 1, b: i64) -> i64: a\nfn main(): pass\n",
                "parameter b needs a default value",
            ),
            (
                "fn h(a: i64 = len(\"x\")) -> i64: a\nfn main(): pass\n",
                "a default value is a constant",
            ),
            (
                "fn h(a: i64 = \"x\") -> i64: a\nfn main(): pass\n",
                "the default value of a is not i64",
            ),
            (
                "fn h(a: &[i64] = [\"x\"]): pass\nfn main(): pass\n",
                "the default value of a is not &[i64]",
            ),
        ],
    );
}

#[test]
fn list_and_map_defaults_are_fresh_each_call() {
    // `= []`、`= {}`、`= [1, 2]`：每次调用都是新的一份（不像 Python 的可变默认值那样被共用）。
    let case = Case::new("arguments", "collection-defaults");
    let output = case.run("fn show(name: &string, tags: &[string] = [], extra: &{string: i64} = {}, base: [i64] = [1, 2]):\n    let mut mine = base\n    mine.append(len(tags))\n    println(f\"{name} {tags} {len(extra)} {mine}\")\n\nfn main():\n    show(\"a\")\n    let t: [string] = [\"x\"]\n    let e: {string: i64} = {\"k\": 1}\n    show(\"b\", t, extra=e)\n    show(\"c\")\n");
    assert_eq!(
        stdout(&output),
        "a [] 0 [1, 2, 0]\nb ['x'] 1 [1, 2, 1]\nc [] 0 [1, 2, 0]\n"
    );
}

/// 集合的运算符和方法，参数可以是列表、字符串；`d.keys()` 也能直接当集合用。结果用 CPython 核对过。
#[test]
fn sets_have_python_operators_and_methods() {
    let case = Case::new("arguments", "set-ops");
    let source = r#"struct G:
    seen: {i64}
    fn mark(&mut self, xs: &[i64]):
        self.seen |= set(xs)
        self.seen.update(xs)
        self.seen -= {1}

fn evens(n: i64) -> {i64}:
    return {i for i in range(n) if i % 2 == 0}

fn set_operators_case():
    let a = {1, 2, 3}
    let b = {3, 4}
    print(sorted(a | b), sorted(a & b), sorted(a - b), sorted(a ^ b), sorted(b - a))
    print(a <= b, a >= b, {1} < a, a < a, a <= a, a > {1, 2}, a >= {1, 2, 3}, {1, 2} <= a)
    print(len(a | b | {9}), sorted((a | b) & {1, 4, 9}))

fn set_in_place_case():
    let mut s = {1, 2, 3}
    s |= {4}
    s |= {1, 5}
    s &= {1, 2, 4, 9}
    print(sorted(s))
    s -= {4}
    s ^= {2, 7}
    print(sorted(s))

fn set_methods_case():
    let mut a = {1, 2, 3}
    print(sorted(a.symmetric_difference({3, 4})), a.issuperset({1}), a.isdisjoint({7}), a.isdisjoint({1}))
    print(sorted(a.union([5, 6])), sorted(a.union([5], {7})), a.issubset([1, 2, 3, 4]), sorted(a.intersection([1, 9])))
    a.update([10, 11], {12})
    print(sorted(a))
    a.discard(10)
    a.discard(99)
    a.remove(11)
    print(sorted(a), 12 in a)
    a.intersection_update({1, 2, 12})
    a.difference_update([1])
    a.symmetric_difference_update({2, 50})
    print(sorted(a))

fn set_strings_case():
    let mut seen = {"q"}
    for w in ["a", "b", "a"]:
        if w in seen:
            print("again", w)
        seen.add(w)
    let vowels = set("aeiou")
    print(sorted(set("hello") & vowels), sorted(seen | vowels), len(set("hello") - vowels))
    print(sorted(seen.union("xyz")))

fn set_pop_case():
    let mut s = {5}
    print(s.pop(), len(s))
    let mut t = {i for i in range(100)}
    let mut n = 0
    while t:
        n += t.pop()
    print(n, len(t))

fn set_copy_case():
    let a = {1, 2}
    let mut b = a.copy()
    b.add(3)
    print(sorted(a), sorted(b))

fn keys_as_sets_case():
    let d = {"a": 1, "b": 2}
    let e = {"b": 3, "c": 4}
    print(sorted(d.keys() & e.keys()), sorted(d.keys() - e.keys()), sorted(d.keys() | e.keys()))
    print(d.keys() <= e.keys(), sorted(set(d) - set(e)))

fn set_of_tuples_case():
    let mut s = {(0, 0)}
    s |= {(1, 2), (0, 0)}
    s.discard((5, 5))
    s.remove((0, 0))
    print(s, s <= {(1, 2)}, s.isdisjoint({(1, 2)}))

fn set_in_struct_case():
    let mut g = G({1, 2})
    g.mark([3, 4])
    print(sorted(g.seen))

fn set_calls_case():
    print(sorted(evens(10) - evens(5)), evens(4) <= evens(9), sorted(evens(6) | {1}))

fn empty_sets_case():
    let mut s = {1, 2}
    print(s.union(set()) == s, s.issuperset(set()), s.isdisjoint(set()), set() | s, set() <= s, s > set())
    s |= set()
    s.update(set())
    s -= set()
    print(s, len(s.intersection(set())))
    s &= set()
    print(len(s), not s)

fn set_comprehension_ops_case():
    let a = {x for x in range(10) if x % 2 == 0}
    let b = {x for x in range(10) if x % 3 == 0}
    print(sorted(a & b), sorted(a - b), sorted(a ^ b), len(a | b))
    if a & b:
        print("overlap")
    if not (a & {99}):
        print("none")
    for x in sorted(a | b):
        print(x, x in a and x in b)

fn main():
    set_operators_case()
    set_in_place_case()
    set_methods_case()
    set_strings_case()
    set_pop_case()
    set_copy_case()
    keys_as_sets_case()
    set_of_tuples_case()
    set_in_struct_case()
    set_calls_case()
    empty_sets_case()
    set_comprehension_ops_case()
"#;
    assert_eq!(
        stdout(&case.run(source)),
        r#"[1, 2, 3, 4] [3] [1, 2] [1, 2, 4] [4]
False False True False True True True True
5 [1, 4]
[1, 2, 4]
[1, 7]
[1, 2, 4] True True False
[1, 2, 3, 5, 6] [1, 2, 3, 5, 7] True [1]
[1, 2, 3, 10, 11, 12]
[1, 2, 3, 12] True
[12, 50]
again a
['e', 'o'] ['a', 'b', 'e', 'i', 'o', 'q', 'u'] 2
['a', 'b', 'q', 'x', 'y', 'z']
5 0
4950 0
[1, 2] [1, 2, 3]
['b'] ['a'] ['a', 'b', 'c']
False ['a']
{(1, 2)} True False
[2, 3, 4]
[6, 8] True [0, 1, 2, 4]
True True True {1, 2} True True
{1, 2} 0
0 True
[0, 6] [2, 4, 8] [2, 3, 4, 8, 9] 7
overlap
none
0 True
2 False
3 False
4 False
6 True
8 False
9 False
"#
    );
}

#[test]
fn sets_add_test_and_combine() {
    let case = Case::new("arguments", "sets");
    let output = case.run(include_str!("../../examples/collections/sets.zm"));
    assert_eq!(
        stdout(&output),
        "5\nTrue\nTrue\n[3, 5, 7, 11]\n[1, 3, 5, 7, 9, 11]\n[3, 5, 7]\n[11]\nTrue\n\
{'ada', 'grace'}\nset()\nTrue\n3\n"
    );
    let output = case.run(
        "fn total(s: &{i64}) -> i64:\n    let mut t = 0\n    for x in s:\n        t += x\n    t\n\nfn main():\n    let mut s = {1, 2, 3}\n    let c = copy(&s)\n    s.clear()\n    println(total(c))\n    println(s)\n    println(c == {3, 2, 1})\n",
    );
    assert_eq!(stdout(&output), "6\nset()\nTrue\n");
    rejects(
        &case,
        &[
            (
                "fn main():\n    let s = {1, 2}\n    println(s[1])\n",
                "a set has no index",
            ),
            (
                "fn main():\n    let mut s = {1, 2}\n    s[4] = 1\n",
                "a set has no index",
            ),
            (
                "fn main():\n    let s = {1, 2}\n    for k, v in &s:\n        println(k)\n",
                "a set has no values",
            ),
            (
                "fn main():\n    let s = {1, 2}\n    println(s.keys())\n",
                "sets support len, add",
            ),
            (
                "fn main():\n    let s = {[1], [2]}\n",
                "a set holds numbers, booleans, strings, and tuples of them",
            ),
        ],
    );
}

/// 参数和循环变量重新赋值：同 Python，调用者手里的、列表里的都不变。期望值用 CPython 核对过。
#[test]
fn parameters_and_loop_variables_take_new_values() {
    let case = Case::new("arguments", "rebinding");
    assert_eq!(
        stdout(&case.run(include_str!("../../examples/values/rebinding.zm"))),
        "hello-zamak hello ['  Hello Zamak ']\n12\n[95, 88] [70, 95, 88]\na > b > d\na > c\n[]\n10 x = 1\n30 y=2\n[' x = 1 ', '', 'y=2']\n"
    );
    let output = case.run(
        r#"struct Point:
    x: i64

fn alias(a: i64, b: i64, s: &string, t: &string) -> string:
    a = b
    a += 1
    s = t
    s += "!"
    return f"{a} {b} {s} {t}"

fn either(n: i64 | None, flag: bool) -> string:
    if flag:
        n = 5
    if n is None:
        return "none"
    return str(n + 1)

fn captured(n: i64) -> i64:
    fn twice() -> i64:
        return n * 2
    let before = twice()
    n = n + 100
    return before + twice()

fn moved(p: Point, xs: [i64], again: bool) -> string:
    let first = xs
    xs = [9]
    xs.append(len(first))
    p = Point(p.x + 1)
    p.x += 10
    while again:
        xs = xs + [0]
        again = len(xs) < 4
    return f"{p.x} {xs} {first}"

fn parse(text: &string, total: i64) -> i64!string:
    text = text.strip()
    total += int(text)?
    return total

fn main():
    let word = "w"
    print(alias(1, 2, word, "t"), word)
    print(either(None, False), either(None, True), either(1, False))
    print(captured(1))
    let p = Point(1)
    print(moved(p, [1, 2], True), p.x)
    print(parse(" 5 ", 1) catch e: 0, parse("x", 1) catch e: 0)
    let xs = [3, 1, 2]
    for i in range(len(xs)):
        i = i * 2
        print(str(xs[i]) if i < len(xs) else "-", end=" ")
    for x in xs:
        while x > 1:
            x -= 1
        print(x, end=" ")
    let mut ys = [1, 2]
    for i, y in enumerate(&mut ys):
        i += 1
        y = y * 10 + i
    print(xs, ys)
"#,
    );
    assert_eq!(
        stdout(&output),
        "3 2 t! t w\nnone 6 2\n204\n12 [9, 2, 0, 0] [1, 2] 1\n6 0\n3 2 - 1 1 1 [3, 1, 2] [11, 22]\n"
    );
    rejects(
        &case,
        &[
            // 在 Python 里，这几处会改到调用者的列表，或者要看走了哪条路。
            (
                "fn f(xs: &[i64]):\n    xs += [1]\n\nfn main(): f([1])\n",
                "xs belongs to the caller, so += and an assignment inside a block can't replace it",
            ),
            (
                "fn f(xs: &[i64]):\n    if len(xs) > 1:\n        xs = [1]\n\nfn main(): f([1])\n",
                "use another name, such as let mut new_xs = copy(xs)",
            ),
            (
                "fn main():\n    for row in [[1], [2]]:\n        row += [3]\n",
                "row belongs to what the loop walks",
            ),
            (
                "fn f(n: i64):\n    n = \"x\"\n\nfn main(): f(1)\n",
                "type mismatch: this value is string, but i64 is expected",
            ),
            (
                "fn f(n: i64):\n    let n = 2\n\nfn main(): f(1)\n",
                "duplicate binding n",
            ),
        ],
    );
}
