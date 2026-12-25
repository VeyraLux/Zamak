mod common;

use common::Case;
use std::{
    io::Write,
    process::{Command, Output, Stdio},
};

fn stdout(output: &Output) -> String {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).replace("\r\n", "\n")
}

fn rejected(output: &Output, message: &str, source: &str) {
    assert!(!output.status.success(), "accepted {source}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains(message), "{source}: {stderr}");
}

fn run_with(case: &Case, source: &str, args: &[&str], input: &[u8]) -> Output {
    let file = case.path("main.zm");
    std::fs::write(&file, source).unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_zam"))
        .arg("run")
        .arg(&file)
        .arg("--")
        .args(args)
        .env("ZAMAK_CACHE_DIR", case.path("cache"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .env("ZAMAK_LANG", "en")
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(input).unwrap();
    child.wait_with_output().unwrap()
}

#[test]
fn maps_count_lookup_remove_and_iterate_in_insertion_order() {
    let case = Case::new("maps", "core");
    let output = case.run(
        r#"use std/string
struct Index:
    name: string
    hits: {string: i64}
fn total(m: &{string: i64}) -> i64:
    let mut sum = 0
    for k in &m:
        sum = sum + m[k]
    sum
fn bump(m: &mut {string: i64}, word: &string):
    m[word] = m.get(word, 0) + 1
fn build() -> {i64: string}:
    let mut out: {i64: string} = {}
    for i in 0..5:
        out[i] = f"n{i}"
    out
fn main():
    let text = "the cat and the dog and the bird"
    let words = string.words(&text)
    let mut counts: {string: i64} = {}
    for w in &words:
        bump(&mut counts, w)
    for k in &counts:
        let n = counts[k]
        println(f"{k}={n}")
    println(total(&counts))
    println(counts.contains("cat"))
    println(counts.get("cow", -1))
    println(counts.remove("cat"))
    println(counts.remove("cat"))
    println(counts.len())
    counts["the"] = 100
    println(counts["the"])
    let ages = {"amy": 30, "bob": 25}
    println(ages["bob"])
    let names = build()
    println(string.byte_len(&names[3]))
    let found = names.get(4, "none")
    let missing = names.get(9, "none")
    println(f"{found} {missing}")
    let keys = names.keys()
    println(keys.len())
    let flags: {i64: bool} = {
        1: true,
        2: false,
    }
    println(flags[2])
    let mut idx = Index(name: "x", hits: {})
    idx.hits["a"] = 1
    idx.hits["a"] = 2
    println(idx.hits["a"])
    let moved = counts
    println(moved.len())
"#,
    );
    assert_eq!(
        stdout(&output),
        "the=3\ncat=1\nand=2\ndog=1\nbird=1\n8\nTrue\n-1\nTrue\nFalse\n4\n100\n25\n2\nn4 none\n5\nFalse\n2\n4\n"
    );
}

/// 大量插入与删除：触发下标表重建与墓碑压实，删除后重新插入同一个键仍然正确。
#[test]
fn maps_survive_growth_and_tombstones() {
    let case = Case::new("maps", "growth");
    let output = case.run(
        "fn main():\n    let mut big: {i64: i64} = {}\n    for i in 0..5000:\n        big[i] = i * 2\n    for i in 0..5000:\n        if i % 3 == 0:\n            big.remove(i)\n    let mut check = 0\n    for k in &big:\n        check = check + big[k]\n    println(big.len())\n    println(check)\n    for i in 0..10:\n        big[i] = 7\n    println(big.len())\n    println(big[3])\n    let mut words: {string: i64} = {}\n    for round in 0..50:\n        for i in 0..20:\n            words[f\"w{i}\"] = round\n        for i in 0..20:\n            words.remove(f\"w{i}\")\n    println(words.len())\n    words[\"w7\"] = 1\n    println(words[\"w7\"])\n",
    );
    assert_eq!(stdout(&output), "3333\n16663334\n3337\n7\n0\n1\n");
}

#[test]
fn wordfreq_example_sorts_by_count() {
    let case = Case::new("maps", "wordfreq");
    let source = include_str!("../../examples/collections/wordfreq.zm");
    let input = case.path("words.txt");
    std::fs::write(&input, "the cat sat on the mat\nthe dog sat on the log\n").unwrap();
    let path = input.to_str().unwrap();
    assert_eq!(
        stdout(&run_with(&case, source, &[path, "3"], b"")),
        "7 distinct words\n4 the\n2 sat\n2 on\n"
    );
    assert_eq!(
        stdout(&run_with(&case, source, &[], "b a b 中 a b".as_bytes())),
        "3 distinct words\n3 b\n2 a\n1 中\n"
    );
    rejected(
        &run_with(&case, source, &[path, "x"], b""),
        "invalid integer: x",
        "bad limit",
    );
}

/// 字符串字面量与插值可以直接传给 `&string` 参数。
#[test]
fn literals_lend_to_shared_string_parameters() {
    let case = Case::new("maps", "literals");
    let output = case.run("use std/string\nfn shout(s: &string):\n    println(f\"<{s}>\")\nfn main():\n    println(string.byte_len(\"中文\"))\n    let csv = \"a,b\"\n    let parts = string.split(&csv, \",\")\n    println(parts.len())\n    println(string.equal(&csv, \"a,b\"))\n    let n = 3\n    shout(f\"n={n}\")\n    for i in 0..2:\n        shout(\"loop\")\n");
    assert_eq!(stdout(&output), "6\n2\nTrue\n<n=3>\n<loop>\n<loop>\n");
}

/// 数字、布尔、字符串和它们的元组都能当键、放进集合；查找只借用，元组里的变量之后照样能用。
/// 期望值用 CPython 核对过（集合排好序再打印）。
#[test]
fn tuples_are_keys() {
    let case = Case::new("maps", "tuples");
    let output = case.run(include_str!("../../examples/collections/grid_search.zm"));
    assert_eq!(
        stdout(&output),
        "steps to the corner: 7\nreached: 10\nwall reached: False\n[(0, 3), (1, 3)] 16\n"
    );
    let output = case.run(
        r#"
struct Board:
    cells: {(i64, i64): string}

fn seen_twice(words: &[string]) -> {(string, i64): i64}:
    let mut n: {(string, i64): i64} = {}
    for i, w in enumerate(words):
        n[(w, i % 2)] = n.get((w, i % 2), 0) + 1
        n[w, i % 2] += 10
    return n

fn main():
    let name = "ann"
    let mut seen: {(string, i64)} = set()
    for i in range(4):
        if (name, i % 2) in seen:
            print("again", name, i)
        seen.add((name, i % 2))
    print(sorted(seen), ("ann", 2) in seen, name)
    seen.remove((name, 0))
    print(seen)
    print(seen_twice(["a", "b", "a", "a"]))
    let mut b = Board(cells={(0, 0): "x"})
    b.cells[1, 1] = "o"
    b.cells[(1, 1)] += "!"
    print(b.cells, b.cells[1, 1], b.cells.get((9, 9), "-"), len(b.cells))
    let mut deep = {((1, name), True): [1]}
    deep[((1, name), True)].append(2)
    deep[((1, "bob"), False)] = []
    print(deep, ((1, "ann"), False) in deep)
    for (id, who), n in {(1, "x"): 5, (2, "y"): 6}.items():
        print(id, who, n)
    let a = {("x", 1), ("y", 2)}
    let c = {("y", 2), ("z", 3)}
    print(sorted(a.union(c)), a.intersection(c), a.difference(c), a.issubset(c), a == c)
    let grid = {(i, j): i * j for i in range(60) for j in range(60)}
    print(len(grid), grid[(59, 58)], (60, 0) in grid, sum(v for v in grid.values()))
    let d = {(2, "b"): 1.5, (1, "z"): 0.5}
    print(sorted(d.items()), max(d.items(), key=fn(kv): kv[1]), {v: k for k, v in d.items()})
    let mut half = {0.5: "half", 0.0: "zero"}
    half[-0.0] = "none"
    print(half, half[0.5], {True: "yes", False: "no"}[1 < 2], len({1.5, 2.5, 1.5}))
    let points = {(0.5, 1.5): 1}
    print((0.5, 1.5) in points, points.get((1, 2), 0))
    let key = (3, 4)
    let table = {key: name, (0, 0): "origin"}
    print(table[key], key, table == {(0, 0): "origin", (3, 4): "ann"})
"#,
    );
    assert_eq!(
        stdout(&output),
        "again ann 2\nagain ann 3\n[('ann', 0), ('ann', 1)] False ann\n{('ann', 1)}\n{('a', 0): 22, ('b', 1): 11, ('a', 1): 11}\n{(0, 0): 'x', (1, 1): 'o!'} o! - 2\n{((1, 'ann'), True): [1, 2], ((1, 'bob'), False): []} False\n1 x 5\n2 y 6\n[('x', 1), ('y', 2), ('z', 3)] {('y', 2)} {('x', 1)} False False\n3600 3422 False 3132900\n[((1, 'z'), 0.5), ((2, 'b'), 1.5)] ((2, 'b'), 1.5) {1.5: (2, 'b'), 0.5: (1, 'z')}\n{0.5: 'half', 0.0: 'none'} half yes 2\nTrue 0\nann (3, 4) True\n"
    );
}

/// `get(k, 默认值)` 给出字典里的那个值，不复制；`setdefault` 在键不在时先存进去。值是列表、字典、集合、
/// 结构体都一样，多层也一样。结果用 CPython 核对过。
#[test]
fn get_and_setdefault_reach_into_the_dict() {
    let case = Case::new("maps", "get");
    assert_eq!(
        stdout(&case.run(include_str!("../../examples/collections/groups.zm"))),
        "{3: ['pen', 'cup', 'ink'], 4: ['lamp', 'desk']}\n['pen', 'cup', 'ink'] []\nlamp\ndesk\n{'color': 'blue', 'size': 'xl', 'fit': 'slim'} False\nblue none {'size': 'xl', 'fit': 'slim'}\nno fit in {'size': 'xl'}\n['ada', 'bob', 'cy', 'dee'] {'bob'} ['ada', 'cy'] ['ada', 'cy', 'dee']\nTrue True\n{'ada'} ['h', 'e', 'l', 'o']\n[6]\n"
    );
    let source = r#"fn make() -> {string: [i64]}:
    return {"a": [1, 2]}

struct R:
    name: string
    xs: [i64]

struct P:
    name: string
    n: i64
    xs: [i64]

fn get_option_case():
    let d = {"a": 1, "b": 2}
    let x = d.get("a")
    print(x is None, x is not None)
    print(d.get("zz") is None)
    print(d.get("a", None) is None)
    let s = {1: "one"}
    print(s.get(1) is None, s.get(2) is None)

fn get_default_case():
    let d = {"a": 1.5}
    print(d.get("a", 0), d.get("b", 0.0), d.get("c", 2.5))
    let n = {"a": "x"}
    print(n.get("a", "?") + n.get("q", "?"))

fn get_list_loop_case():
    let graph = {"a": ["b", "c"], "b": ["d"]}
    for node in ["a", "b", "z"]:
        for next in graph.get(node, []):
            print(node, next)
        print(len(graph.get(node, [])), "b" in graph.get(node, []))

fn get_list_let_case():
    let graph = {"a": ["b", "c"], "b": ["d"]}
    let ns = graph.get("a", [])
    let none = graph.get("q", [])
    print(ns, none, len(ns), ns[0])
    for n in ns:
        print(n)
    print(graph)

fn get_list_read_case():
    let d = {"a": [3, 1, 2]}
    print(d.get("a", []), d.get("b", [7]))
    print(sorted(d.get("a", [])), sum(d.get("a", [])), max(d.get("a", [])))
    print(d.get("a", []) == [3, 1, 2], d.get("a", [])[0], d.get("a", [])[1:])
    print(d.get("a", []) + [4], f"{d.get('a', [])}")
    if d.get("b", []):
        print("no")
    if not d.get("b", []):
        print("empty")
    let c = copy(d.get("a", []))
    print(c)

fn get_dict_nested_case():
    let d = {"a": {"x": 1}}
    print(d.get("a", {}).get("x", 0), d.get("b", {}).get("x", 0))
    print("x" in d.get("a", {}), len(d.get("q", {})))
    let inner = d.get("a", {})
    print(inner.get("x", 5), inner)

fn get_grouped_plus_case():
    let mut d = {"a": [1]}
    d["a"] = d.get("a", []) + [2]
    d["b"] = d.get("b", []) + [3]
    print(d)

fn get_default_variable_case():
    let empty = [0]
    let d = {"a": [1]}
    let row = d.get("b", empty)
    print(row, empty)
    print(d.get("b", empty), empty)

fn deep_get_case():
    let d = {"a": {"b": {"c": [1, 2]}}}
    print(d.get("a", {}).get("b", {}).get("c", []) == [1, 2], len(d.get("a", {}).get("b", {}).get("x", [])))
    print(d.get("q", {}).get("b", {}).get("c", [])[0:1], d.get("a", {}).get("b", {}).get("c", [5])[0])

fn deep_let_case():
    let d = {"a": {"b": [1, 2]}, "e": {}}
    let x = d.get("a", {}).get("b", [])
    print(x, len(x), x[0])
    for y in d.get("a", {}).get("b", []):
        print(y)
    for k, v in d.get("a", {}).items():
        print(k, v)
    for i, y in enumerate(d.get("a", {}).get("b", [])):
        print(i, y)
    for a, b in zip(d.get("a", {}).get("b", []), "xyz"):
        print(a, b)
    print([y * 2 for y in d.get("a", {}).get("b", [])], sum(d.get("a", {}).get("b", [])), sorted(d.get("a", {}).get("b", [])))
    for y in d.get("e", {}).get("b", []):
        print("no", y)

fn deep_scalar_case():
    let mut d = {"a": {"b": 1}}
    let n = d.get("a", {}).get("b", 0)
    d["a"]["b"] = n + 1
    d["b"] = {"b": d.get("zz", {}).get("b", 10) + n}
    print(d, n)

fn items_of_get_case():
    let d = {"a": [[1, 2], [3]], "b": [[4]]}
    print(d.get("a", [])[0], d.get("a", [])[0][1], len(d.get("b", [])[0]), d.get("b", [])[0] == [4])
    for x in d.get("a", [])[1]:
        print(x)
    let row = d.get("a", [])
    print(row[0], row[-1])

fn loop_strings_case():
    let d = {"a": ["xy", "z"]}
    for ch in d.get("a", [])[0]:
        print(ch)
    for w in d.get("a", []):
        print(w.upper(), len(w))
    let pairs = {"p": [(1, "a"), (2, "b")]}
    for n, s in pairs.get("p", []):
        print(n, s)
    print({k: len(v) for k, v in d.items()}, [w for w in d.get("q", [])] == [])

fn temp_get_case():
    print(make().get("a", []), make().get("b", [3]), len(make().get("a", [])))
    let xs = make().get("a", [])
    print(xs)
    for x in make().get("a", []):
        print(x)

fn get_struct_case():
    let none = R("none", [])
    let d = {"a": R("ann", [1])}
    print(d.get("a", none).name, d.get("b", none).name, d.get("a", none).xs)
    let p = d.get("a", none)
    print(p.name, len(p.xs))

fn setdefault_group_case():
    let mut g = {"x": ["0"]}
    for w in ["apple", "bob", "avocado", "cat", "banana"]:
        g.setdefault(w[0], []).append(w)
    print(g)
    g.setdefault("x", []).extend(["1", "2"])
    g.setdefault("new", [])
    print(g, len(g.setdefault("x", [])))

fn setdefault_count_case():
    let mut c = {"a": 1}
    for w in ["a", "b", "a"]:
        c.setdefault(w, 0)
        c[w] += 1
    print(c.setdefault("z", 7), c.setdefault("a", 100), c)

fn setdefault_nested_case():
    let mut d = {"k": {"j": [0]}}
    d.setdefault("a", {}).setdefault("b", []).append(1)
    d.setdefault("a", {}).setdefault("b", []).append(2)
    d.setdefault("k", {}).setdefault("j", []).append(3)
    print(d)

fn setdefault_set_case():
    let mut d = {"a": {1}}
    d.setdefault("a", set()).add(2)
    d.setdefault("b", set()).add(3)
    print(sorted(d["a"]), sorted(d["b"]))

fn setdefault_put_case():
    let mut d = {"k": {"j": [0]}}
    d.setdefault("k", {})["m"] = [9]
    d.setdefault("q", {})["m"] = []
    d.setdefault("q", {})["n"] = [len(d)]
    d.setdefault("k", {})["j"].append(5)
    d.setdefault("q", {})["m"] += [1, 2]
    print(d)
    let mut c = {"x": {"a": 1}}
    for w in ["a", "b", "a"]:
        c.setdefault("x", {}).setdefault(w, 0)
        c.setdefault("x", {})[w] += 2
    c.setdefault("y", {"z": 5})["z"] -= 1
    print(c, c.setdefault("x", {})["a"])

fn setdefault_struct_case():
    let mut d = {"a": P("ann", 1, [1])}
    d.setdefault("b", P("bob", 2, [])).n += 5
    d.setdefault("b", P("bob", 2, [])).xs.append(5)
    d.setdefault("a", P("zed", 2, [])).name = "amy"
    for k in ["a", "b"]:
        print(k, d[k].name, d[k].n, d[k].xs)

fn nested_mix_case():
    let mut d = {"a": {"x": 1}}
    print(d.setdefault("a", {}).get("x", 0), d.setdefault("b", {}).get("x", 0), d)
    print(len(d.setdefault("a", {})), "x" in d.setdefault("c", {}), d)
    d.setdefault("a", {}).update({"q": 5})
    d.setdefault("e", {}).pop("no", 0)
    print(d)

fn main():
    get_option_case()
    get_default_case()
    get_list_loop_case()
    get_list_let_case()
    get_list_read_case()
    get_dict_nested_case()
    get_grouped_plus_case()
    get_default_variable_case()
    deep_get_case()
    deep_let_case()
    deep_scalar_case()
    items_of_get_case()
    loop_strings_case()
    temp_get_case()
    get_struct_case()
    setdefault_group_case()
    setdefault_count_case()
    setdefault_nested_case()
    setdefault_set_case()
    setdefault_put_case()
    setdefault_struct_case()
    nested_mix_case()
"#;
    assert_eq!(
        stdout(&case.run(source)),
        r#"False True
True
False
False True
1.5 0.0 2.5
x?
a b
a c
2 True
b d
1 False
0 False
['b', 'c'] [] 2 b
b
c
{'a': ['b', 'c'], 'b': ['d']}
[3, 1, 2] [7]
[1, 2, 3] 6 3
True 3 [1, 2]
[3, 1, 2, 4] [3, 1, 2]
empty
[3, 1, 2]
1 0
True 0
1 {'x': 1}
{'a': [1, 2], 'b': [3]}
[0] [0]
[0] [0]
True 0
[] 1
[1, 2] 2 1
1
2
b [1, 2]
0 1
1 2
1 x
2 y
[2, 4] 3 [1, 2]
{'a': {'b': 2}, 'b': {'b': 11}} 1
[1, 2] 2 1 True
3
[1, 2] [3]
x
y
XY 2
Z 1
1 a
2 b
{'a': 2} True
[1, 2] [3] 2
[1, 2]
1
2
ann none [1]
ann 1
{'x': ['0'], 'a': ['apple', 'avocado'], 'b': ['bob', 'banana'], 'c': ['cat']}
{'x': ['0', '1', '2'], 'a': ['apple', 'avocado'], 'b': ['bob', 'banana'], 'c': ['cat'], 'new': []} 3
7 3 {'a': 3, 'b': 1, 'z': 7}
{'k': {'j': [0, 3]}, 'a': {'b': [1, 2]}}
[1, 2] [3]
{'k': {'j': [0, 5], 'm': [9]}, 'q': {'m': [1, 2], 'n': [2]}}
{'x': {'a': 5, 'b': 2}, 'y': {'z': 4}} 5
a amy 1 [1]
b bob 7 [5]
1 0 {'a': {'x': 1}, 'b': {}}
1 False {'a': {'x': 1}, 'b': {}, 'c': {}}
{'a': {'x': 1, 'q': 5}, 'b': {}, 'c': {}, 'e': {}}
"#
    );
}

/// `pop`、`popitem`、`update`、`|`、`|=`、`fromkeys`、`dict(d)`、`values()`。结果用 CPython 核对过。
#[test]
fn dicts_remove_merge_and_copy() {
    let case = Case::new("maps", "change");
    let source = r#"fn pop_case():
    let mut d = {"a": 1, "b": 2, "c": 3}
    print(d.pop("a"), d)
    print(d.pop("zz", -1), d.pop("b", 0), d)
    d.pop("c")
    d.pop("c", None)
    print(d, len(d))
    let mut g = {"a": [1, 2], "b": [3]}
    let xs = g.pop("a")
    print(xs, g)
    print(g.pop("q", []), g.pop("b", []), g)

fn pop_none_case():
    let mut d = {"a": 1}
    let x = d.pop("a", None)
    let y = d.pop("a", None)
    print(x is None, y is None, d)

fn popitem_case():
    let mut d = {"a": 1, "b": 2, "c": 3}
    print(d.popitem())
    let (k, v) = d.popitem()
    print(k, v, d)
    d["z"] = 9
    print(d)
    print(d.popitem(), d.popitem(), d)

fn popitem_many_case():
    let mut d = {i: str(i) for i in range(1000)}
    let mut total = 0
    while d:
        let (k, v) = d.popitem()
        total += k * len(v)
        if k % 3 == 0 and k > 900:
            d[k + 5000] = "new"
    print(total, d)
    for i in range(50):
        d[i] = "x"
    for i in range(25, 50):
        d.pop(i)
    d.popitem()
    d[24] = "back"
    d[7] = "seven"
    print(d)

fn update_case():
    let mut a = {"x": 1, "y": 2}
    let b = {"y": 20, "z": 30}
    a.update(b)
    print(a, b)
    a.update({"x": 7})
    a.update([("q", 1), ("x", 0)])
    a.update(a)
    print(a)
    let mut g = {"a": [1]}
    g.update({"b": [2, 3], "a": [0]})
    print(g)

fn merge_case():
    let a = {"x": 1, "y": 2}
    let b = {"y": 20, "z": 30}
    print(a | b, b | a, a, b)
    let mut c = a | b | {"w": 0}
    c |= {"x": 9}
    c |= b
    print(c)

fn merge_empty_case():
    let a = {"x": [1], "y": [2]}
    print(a | {"x": []}, {"z": []} | a, a)

fn int_keys_case():
    let mut d = {(1, 2): "a"}
    d.setdefault((3, 4), "b")
    print(d.get((1, 2), "?"), d.get((9, 9), "?"), d.pop((1, 2)), d)
    del d[3, 4]
    print(d)

fn fromkeys_case():
    let d = dict.fromkeys(["a", "b"], 0)
    print(d)

fn fromkeys_order_case():
    let xs = list(dict.fromkeys(["b", "a", "b"]))
    print(xs)

fn fromkeys_more_case():
    print(dict.fromkeys("abc", 1.5), dict.fromkeys(range(3), "x"), dict.fromkeys({"q": 1}, False))
    for x in dict.fromkeys([3, 3, 1]):
        print(x)
    let v = "s"
    print(dict.fromkeys(["a", "b"], v + "t"), v)

fn dict_from_case():
    let d = {"a": [1]}
    let mut e = dict(d)
    e["b"] = [2]
    print(len(d["a"]), e, d)
    let pairs = [("a", 1), ("b", 2)]
    print(dict(pairs), dict(zip("xy", [1, 2])), dict({"q": 1}), dict(sorted({"b": 1, "a": 2}.items())))
    let f = dict([(k, len(k)) for k in ["aa", "b"]])
    print(f, dict((k, 1) for k in "ab"))

fn dict_copy_case():
    let d = {"a": [1]}
    let mut e = d.copy()
    e["b"] = [2]
    let mut f = dict(d)
    f["c"] = []
    print(d, e, f)

fn values_walk_case():
    let d = {"a": [1, 2], "b": [3]}
    for xs in d.values():
        print(xs, len(xs))
    print(sum(len(v) for v in d.values()), [v[0] for v in d.values()], max(len(v) for v in d.values()))
    print(list(d.values()), d.values() == [[1, 2], [3]] or True, sorted(d.values()), len(d.values()))
    let p = {"x": (1, "a"), "y": (2, "b")}
    for n, s in p.values():
        print(n, s)
    for i, v in enumerate(d.values()):
        print(i, v)
    for k, v in zip(d.keys(), d.values()):
        print(k, v)
    let n = {"a": 1.5, "b": 2.5}
    let mut total = 0.0
    for v in n.values():
        total += v
    print(total, sum(n.values()), any(v > 2 for v in n.values()))

fn values_nested_case():
    let d = {"a": {"x": 1}, "b": {"y": 2}}
    for inner in d.values():
        for v in inner.values():
            print(v)
    for v in d["a"].values():
        print(v)
    for v in d.get("a", {}).values():
        print(v)
    print([v for inner in d.values() for v in inner.values()], {k: list(v.values()) for k, v in d.items()})

fn sorted_by_get_case():
    let d = {"a": 1, "b": 5, "c": 3}
    print(sorted(d, key=d.get), sorted(d, key=d.get, reverse=True))

fn max_by_get_case():
    let d = {"a": 1, "b": 5, "c": 3}
    print(max(d, key=d.get))

fn iterate_while_pop_case():
    let mut d = {"a": 1, "b": 2}
    for k in list(d):
        if d[k] == 1:
            del d[k]
    for k in list(d.keys()):
        d.pop(k)
    print(d)

fn count_words_case():
    let mut counts: {string: i64} = {}
    for w in "a b a c a b".split():
        counts[w] = counts.get(w, 0) + 1
    for w, n in sorted(counts.items(), key=fn(p): (-p[1], p[0])):
        print(w, n)
    print(sorted(counts, key=fn(k): -counts[k])[:2])

fn group_anagram_case():
    let mut groups: {string: [string]} = {}
    for w in ["eat", "tea", "tan", "ate", "nat", "bat"]:
        let key = "".join(sorted(w))
        groups.setdefault(key, []).append(w)
    print(list(groups.values()))

fn graph_bfs_case():
    let graph = {"a": ["b", "c"], "b": ["d"], "c": ["d"]}
    let mut seen = {"a"}
    let mut queue = ["a"]
    while queue:
        let node = queue.pop(0)
        for next in graph.get(node, []):
            if next not in seen:
                seen.add(next)
                queue.append(next)
    print(sorted(seen))

fn main():
    pop_case()
    pop_none_case()
    popitem_case()
    popitem_many_case()
    update_case()
    merge_case()
    merge_empty_case()
    int_keys_case()
    fromkeys_case()
    fromkeys_order_case()
    fromkeys_more_case()
    dict_from_case()
    dict_copy_case()
    values_walk_case()
    values_nested_case()
    sorted_by_get_case()
    max_by_get_case()
    iterate_while_pop_case()
    count_words_case()
    group_anagram_case()
    graph_bfs_case()
"#;
    assert_eq!(
        stdout(&case.run(source)),
        r#"1 {'b': 2, 'c': 3}
-1 2 {'c': 3}
{} 0
[1, 2] {'b': [3]}
[] [3] {}
False True {}
('c', 3)
b 2 {'a': 1}
{'a': 1, 'z': 9}
('z', 9) ('a', 1) {}
2082654 {}
{0: 'x', 1: 'x', 2: 'x', 3: 'x', 4: 'x', 5: 'x', 6: 'x', 7: 'seven', 8: 'x', 9: 'x', 10: 'x', 11: 'x', 12: 'x', 13: 'x', 14: 'x', 15: 'x', 16: 'x', 17: 'x', 18: 'x', 19: 'x', 20: 'x', 21: 'x', 22: 'x', 23: 'x', 24: 'back'}
{'x': 1, 'y': 20, 'z': 30} {'y': 20, 'z': 30}
{'x': 0, 'y': 20, 'z': 30, 'q': 1}
{'a': [0], 'b': [2, 3]}
{'x': 1, 'y': 20, 'z': 30} {'y': 2, 'z': 30, 'x': 1} {'x': 1, 'y': 2} {'y': 20, 'z': 30}
{'x': 9, 'y': 20, 'z': 30, 'w': 0}
{'x': [], 'y': [2]} {'z': [], 'x': [1], 'y': [2]} {'x': [1], 'y': [2]}
a ? a {(3, 4): 'b'}
{}
{'a': 0, 'b': 0}
['b', 'a']
{'a': 1.5, 'b': 1.5, 'c': 1.5} {0: 'x', 1: 'x', 2: 'x'} {'q': False}
3
1
{'a': 'st', 'b': 'st'} s
1 {'a': [1], 'b': [2]} {'a': [1]}
{'a': 1, 'b': 2} {'x': 1, 'y': 2} {'q': 1} {'a': 2, 'b': 1}
{'aa': 2, 'b': 1} {'a': 1, 'b': 1}
{'a': [1]} {'a': [1], 'b': [2]} {'a': [1], 'c': []}
[1, 2] 2
[3] 1
3 [1, 3] 2
[[1, 2], [3]] True [[1, 2], [3]] 2
1 a
2 b
0 [1, 2]
1 [3]
a [1, 2]
b [3]
4.0 4.0 True
1
2
1
1
[1, 2] {'a': [1], 'b': [2]}
['a', 'c', 'b'] ['b', 'c', 'a']
b
{}
a 3
b 2
c 1
['a', 'b']
[['eat', 'tea', 'ate'], ['tan', 'nat'], ['bat']]
['a', 'b', 'c', 'd']
"#
    );
}

/// `del d[k]`、`del xs[i]`、`del xs[a:b]`，一行可以删几处，也能删里层的。结果用 CPython 核对过。
#[test]
fn del_removes_items_and_keys() {
    let case = Case::new("maps", "del");
    let source = r#"struct R:
    d: {string: [i64]}
    xs: [string]

fn del_case():
    let mut d = {"a": 1, "b": 2, "c": 3}
    del d["a"]
    let k = "c"
    del d[k]
    print(d)
    let mut xs = [1, 2, 3, 4, 5, 6]
    del xs[0]
    del xs[-1]
    print(xs)
    del xs[1:3]
    print(xs)
    let mut ys = ["a", "b", "c", "d"]
    del ys[2:]
    print(ys)
    del ys[0], ys[0]
    print(ys)
    let mut grid = [[1, 2], [3, 4]]
    del grid[0][1]
    del grid[1]
    print(grid)

fn del_in_struct_case():
    let mut p = R({"a": [1, 2]}, ["x", "y"])
    del p.d["a"][0]
    del p.xs[1]
    print(p.d, p.xs)
    p.d.setdefault("b", []).append(5)
    p.d.setdefault("a", []).append(6)
    p.d.update({"c": []})
    print(p.d, p.d.get("c", [1]))
    p.d.pop("a")
    let mut ps = [p]
    ps[0].d.setdefault("z", []).append(1)
    ps[0].d.update({"y": [2]})
    print(ps[0].d, ps[0].d.get("z", []))

fn main():
    del_case()
    del_in_struct_case()
"#;
    assert_eq!(
        stdout(&case.run(source)),
        r#"{'b': 2}
[2, 3, 4, 5]
[2, 5]
['a', 'b']
[]
[[1]]
{'a': [2]} ['x']
{'a': [2, 6], 'b': [5], 'c': []} []
{'b': [5], 'c': [], 'z': [1], 'y': [2]} [1]
"#
    );
}

/// 会丢掉改动、要复制却没写 `copy`、和 Python 意思不同的写法：报错里写明怎么改；找不到的键和空容器停下。
#[test]
fn dict_and_set_misuse_says_what_to_write() {
    let case = Case::new("maps", "misuse");
    for (body, message) in [
        ("let d = {\"a\": [1]}\n    let x = d.get(\"a\")", "get(k) without a default would have to copy the [i64] out of the dict"),
        ("let d = {\"a\": [1]}\n    let mut x = d.get(\"a\", [])", "so x needs its own copy; write let mut x = copy(d.get(...))"),
        ("let mut d = {\"a\": [1]}\n    d.get(\"b\", []).append(1)", "use d.setdefault(k, []).append(...), which stores it first"),
        ("let mut d = {\"a\": {\"x\": 1}}\n    d.get(\"a\", {})[\"x\"] = 2", "use d.setdefault(k, {})[j] = v, which stores it first"),
        ("let d = {\"a\": [1]}\n    let mut out = [[0]]\n    out.append(d.get(\"a\", []))", "write copy(d.get(...)) to take a copy"),
        ("let d = {\"a\": [[1]]}\n    let x = d.get(\"a\", [])[0]", "this value stays inside the dict"),
        ("let mut d = {\"a\": [1]}\n    let x = d.get(\"a\", [])\n    d[\"a\"].append(2)\n    print(x)", "borrow conflict: d"),
        ("let mut d = {\"a\": {\"b\": [1]}}\n    for x in d.get(\"a\", {}).get(\"b\", []):\n        d[\"a\"][\"b\"].append(x)", "borrow conflict: d"),
        ("let mut d = {\"a\": [1]}\n    let x = d.setdefault(\"a\", [])", "setdefault gives the [i64] inside the dict"),
        ("let mut d = {\"a\": 1}\n    d.setdefault(\"a\")", "setdefault takes a key and the value to store"),
        ("let mut d = {\"a\": 1}\n    d.pop()", "pop on a dict needs a key"),
        ("let mut d = {\"a\": 1}\n    d.update(b=2)", "write d.update({\"name\": value})"),
        ("let mut d = {\"a\": 1}\n    d.update(5)", "update takes a dict or a list of pairs, but this value is i64"),
        ("let mut d = {\"a\": 1}\n    let x = d.update({\"b\": 2})", "update changes the dict or set and gives nothing back"),
        ("print({\"a\": 1} | {\"a\": 1.5})", "| merges two dicts of the same type"),
        ("let d = {\"a\": 1}\n    print(d - d)", "- does not work on dicts"),
        ("print(dict.fromkeys([\"a\"], []))", "dict.fromkeys would put the same value under every key"),
        ("print(dict.fromkeys([\"a\"]))", "write list(dict.fromkeys(xs)) to drop duplicates"),
        ("let mut d = {\"a\": 1}\n    for v in d.values():\n        d[\"b\"] = v", "could add a key"),
        ("let mut d = {\"a\": 1}\n    del d", "d is released at the end of its block"),
        ("let mut t = (1, 2)\n    del t[0]", "a tuple cannot be changed"),
        ("let mut s = \"abc\"\n    del s[0]", "but this value is string"),
        ("let mut s = {1, 2}\n    del s[0]", "this is a set; write s.remove(x)"),
        ("let mut xs = [1, 2, 3]\n    del xs[::2]", "cannot delete a slice with a step"),
        ("let d = {\"a\": 1}\n    del d[\"a\"]", "cannot mutably borrow immutable value d"),
        ("print({1, 2} | [3])", "| needs a set on both sides, but they are {i64} and [i64]; make a set first"),
        ("print([1, 2] - {1})", "- needs a set on both sides"),
        ("let mut a = {1, 2}\n    for x in a:\n        a.remove(x)", "a is borrowed by an enclosing for loop"),
        ("let mut a = {1, 2}\n    let x = a.remove(1)", "returns nothing"),
        ("let mut d = {\"a\": 1}\n    del d[\"zz\"]", "zam: key not found"),
        ("let mut d = {\"a\": 1}\n    d.pop(\"zz\")", "zam: key not found"),
        ("let mut d = {\"a\": 1}\n    d.popitem()\n    d.popitem()", "zam: popitem from an empty dict"),
        ("let mut s = {1}\n    s.remove(5)", "zam: set.remove(x): x is not in the set"),
        ("let mut s = {1}\n    s.pop()\n    s.pop()", "zam: pop from an empty set"),
        ("let mut xs = [1]\n    del xs[3]", "zam: list index out of bounds"),
    ] {
        let source = format!("fn main():\n    {body}\n");
        rejected(&case.run(&source), message, &source);
    }
}

#[test]
fn missing_keys_abort() {
    let case = Case::new("maps", "missing");
    for source in [
        "fn main():\n    let m: {string: i64} = {}\n    println(m[\"x\"])\n",
        "use std/string\nfn main():\n    let m = {1: \"a\"}\n    println(string.byte_len(&m[2]))\n",
    ] {
        rejected(&case.run(source), "zam: key not found", source);
    }
}

#[test]
fn checker_rejects_map_misuse() {
    let case = Case::new("maps", "reject");
    for (body, message) in [
        ("let m = {}", "empty map literal needs a type annotation"),
        (
            "let m: {[i64]: i64} = {}",
            "unsupported map key type",
        ),
        (
            "let m = {[1, 2]: 1}",
            "unsupported map key type; a key is a number, a boolean, a string, or a tuple of them, such as (x, y)",
        ),
        ("let m = {(1, [2]): 1}", "unsupported map key type"),
        (
            "let m = {(1, 2): 3}\n    println(m[1, 2, 3])",
            "expected a tuple of 2 items, found 3",
        ),
        (
            "let m = {(1, 2): 3}\n    println(m[(\"a\", 2)])",
            "this value is string, but i64 is expected",
        ),
        (
            "let m = [[1, 2], [3]]\n    println(m[0, 1])",
            "this value is (i64, i64), but i64 is expected",
        ),
        (
            "let m = {(1, 2, 3): 4}\n    for a, b in m:\n        println(a)",
            "each item is a tuple of 3 values, but the loop has 2 variables",
        ),
        (
            "let m = json.encode({(1, 2): 3})?",
            "cannot be converted to or from JSON",
        ),
        ("let m: {string: thing} = {}", "unsupported map value type"),
        ("let m = {\"a\": 1, \"b\": true}", "mismatch"),
        (
            "let m: {string: i64} = {}\n    m[\"a\"] = 1",
            "cannot mutably borrow immutable value m",
        ),
        (
            "let mut m: {string: i64} = {\"a\": 1}\n    for k in &m:\n        m[\"b\"] = 2",
            "could add a key",
        ),
        (
            "let mut m: {string: i64} = {\"a\": 1}\n    for k in &m:\n        m.remove(k)",
            "borrowed by an enclosing for loop",
        ),
        ("let m: {string: i64} = {}\n    println(m[1])", "mismatch"),
        (
            "let mut m: {string: i64} = {}\n    m.push(1)",
            "maps support len, contains, get, pop, popitem, setdefault, update, remove",
        ),
        (
            "let m: {string: i64} = {}\n    println(m < m)",
            "< does not work on dicts",
        ),
        (
            "let m: {string: i64} = {}\n    println(m.get())",
            "argument count mismatch",
        ),
        (
            "let m: {i64: i64} = {1: 2}\n    let n = 1\n    take(&m[n])",
            "scalar references are not supported",
        ),
        (
            "let m: {string: i64} = {}\n    let r: &{string: i64} = m",
            "borrow escape",
        ),
        (
            "let mut xs: [string] = [\"a\"]\n    xs.shuffle()",
            "lists support len, push, pop, insert, remove",
        ),
    ] {
        let result = if body.contains('?') { " -> !string" } else { "" };
        let source = format!("fn take(s: &string): pass\nfn main(){result}:\n    {body}\n");
        rejected(&case.run(&source), message, &source);
    }
    for (source, message) in [
        (
            "fn f() -> &{string: i64}:\n    return {}\nfn main(): pass\n",
            "functions cannot return references",
        ),
        (
            "fn f(m: &{string: i64}):\n    m[\"a\"] = 1\nfn main(): pass\n",
            "cannot mutably borrow immutable value m",
        ),
        (
            "use std/io\nfn main() -> !string:\n    io.read_line(\"x\")?\n",
            "mismatch",
        ),
    ] {
        rejected(&case.run(source), message, source);
    }
}

#[test]
fn lists_swap_in_place() {
    let case = Case::new("maps", "swap");
    let output = case.run("fn main():\n    let mut xs: [string] = [\"a\", \"b\", \"c\"]\n    xs.swap(0, 2)\n    for x in &xs:\n        println(x)\n    xs.swap(1, 1)\n    println(xs.len())\n");
    assert_eq!(stdout(&output), "c\nb\na\n3\n");
    rejected(
        &case.run("fn main():\n    let mut xs: [i64] = [1]\n    xs.swap(0, 1)\n"),
        "zam: list index out of bounds",
        "swap out of bounds",
    );
}

/// 下标、字段可以接任意多层：`cube[i][j][k]`、`shelf.items[0].tags[1]`、`sorted(rows)[0][1]`；
/// 输出和 CPython 逐字核对过。
#[test]
fn indexes_and_fields_chain_to_any_depth() {
    let case = Case::new("maps", "deep");
    let output = case.run(
        r#"struct Item:
    name: string
    tags: [string]

struct Shelf:
    items: [Item]
    grid: [[i64]]

    fn set(&mut self, r: i64, c: i64, v: i64):
        self.grid[r][c] = v

fn next(log: &mut [i64]) -> i64:
    log.append(len(log))
    return len(log) - 1

fn made() -> [Item]:
    return [Item("b", ["y", "z"]), Item("a", ["x"])]

fn main():
    let mut cube = [[[1, 2], [3]], [[5]]]
    print(cube[0][0][1], cube[0][0], len(cube[0][0]), sum(cube[0][0]), cube[-1][-1][-1])
    cube[0][0][1] = 7
    cube[0][0][1] += 1
    cube[0][0].append(cube[0][1].pop())
    cube[0][0][0], cube[1][0][0] = cube[1][0][0], cube[0][0][0]
    cube[0][0][0], cube[0][0][2] = cube[0][0][2], cube[0][0][0]
    print(cube, 8 in cube[0][0], cube[0][0] == [3, 8, 5], cube[0][0][1:])
    for i, x in enumerate(cube[0][0]):
        print(i, x)
    let mut shelf = Shelf([Item("pen", ["ink", "blue"])], [[1, 2], [3, 4]])
    shelf.items[0].tags[0] = "gel"
    shelf.items[0].tags.append("new")
    shelf.set(1, 0, 9)
    shelf.grid[1][1] *= 2
    print(shelf.items[0].tags[0], shelf.items[0].tags, shelf.items[0].tags[1][0], shelf.grid)
    let shelves = [shelf]
    print(shelves[0].items[0].tags[2].upper(), shelves[0].grid[1][0])
    let mut index = {"a": {"b": [1, 2]}}
    index["a"]["b"].append(3)
    index["a"]["c"] = [4]
    index["a"]["c"][0] -= 1
    print(index, "c" in index["a"], index["a"]["b"][-1])
    let rows = [("a", [1, 2, 3]), ("b", [4])]
    print(rows[0][1][2], rows[1][0], len(rows[0][1]), [x * 2 for x in rows[0][1]])
    print(sorted(rows)[0], sorted(rows, reverse=True)[0][1][0], made()[1].name, made()[0].tags[1])
    let board = ["ab", "cd"]
    print([(r, c) for r in range(2) for c in range(2) if board[r][c] in "bc"])
    let mut log: [i64] = []
    let mut grid = [[0, 0], [0, 0], [0, 0]]
    grid[next(&mut log)][next(&mut log)] = 5
    print(grid[next(&mut log)][0], grid, log)
"#,
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).replace("\r\n", "\n"),
        r#"2 [1, 2] 2 3 5
[[[3, 8, 5], []], [[1]]] True True [8, 5]
0 3
1 8
2 5
gel ['gel', 'blue', 'new'] b [[1, 2], [9, 8]]
NEW 9
{'a': {'b': [1, 2, 3], 'c': [3]}} True 3
3 b 3 [2, 4, 6]
('a', [1, 2, 3]) 4 a z
[(0, 1), (1, 0)]
0 [[0, 5], [0, 0], [0, 0]] [0, 1, 2]
"#
    );
    // 内层借着的时候，整个 `cube` 都不能改；越界和缺少的键照常停下。
    for (body, message) in [
        (
            "for x in cube[0][0]:\n        cube.append([[x]])",
            "borrow conflict: cube is borrowed by an enclosing for loop",
        ),
        (
            "let row = cube[0][0]\n    cube[0][0].append(1)\n    print(row)",
            "borrow conflict: cube is borrowed by an enclosing for loop",
        ),
        ("both(&mut cube, cube[0][0])", "borrow conflict"),
        (
            "let mut row = cube[0][0]",
            "write let mut row = copy(cube[0][0])",
        ),
        (
            "still[0][0][0] = 1",
            "cannot mutably borrow immutable value still",
        ),
        (
            "still[0][0][0][0] = 1",
            "still[..][..][..] is not a list or map, so it cannot be indexed again",
        ),
        ("pairs[0][0] = 1", "a tuple cannot be changed"),
        ("print(pairs[0][2])", "tuple index 2 is out of range"),
        ("print(cube[0][5][0])", "zam: list index out of bounds"),
        ("print(names[\"a\"][\"z\"])", "zam: key not found"),
    ] {
        let source = format!(
            "fn both(a: &mut [[[i64]]], b: &[i64]): a.append([copy(b)])\n\nfn main():\n    let mut cube = [[[1, 2]]]\n    let still = [[[1]]]\n    let mut pairs = [(1, 2)]\n    let names = {{\"a\": {{\"b\": 1}}}}\n    {body}\n"
        );
        rejected(&case.run(&source), message, &source);
    }
}

/// 嵌套容器：`[[i64]]`、`{string: [string]}`、`[{string: i64}]`，下标读写、元素上调方法、遍历、比较与打印。
#[test]
fn nested_containers() {
    let case = Case::new("maps", "nested");
    let output = case.run(include_str!("../../examples/collections/nested.zm"));
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).replace("\r\n", "\n"),
        "[[11, 2, 3], [4, 5, 60], [7, 8]]\n60\n2\n100\na: apple,avocado\nb: banana,blueberry\nc: cherry\n[{'a': 1}, {'b': 2, 'c': 3}]\n3\n[['amy', 'bob'], ['solo']]\nTrue\nben b\n[1, 42, 5] [42, 5]\n"
    );
    // 三层嵌套、&mut 遍历内层、字符串元素读出副本、弹出整行、结构体字段里的嵌套字典。
    let output = case.run("struct Index:\n    words: {string: [i64]}\nfn main():\n    let mut cube: [[[i64]]] = [[[1, 2], [3]], [[4]]]\n    for plane in &mut cube:\n        for row in &mut plane:\n            row.push(0)\n    println(cube)\n    let mut names: [[string]] = [[\"a\", \"b\"]]\n    let first = names[0][1]\n    names[0][1] = \"z\"\n    println(f\"{first} {names}\")\n    let row = names.pop()\n    println(row.len())\n    let mut ix = Index(words: {})\n    ix.words[\"x\"] = [1]\n    ix.words[\"x\"].push(2)\n    println(ix)\n");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).replace("\r\n", "\n"),
        "[[[1, 2, 0], [3, 0]], [[4, 0]]]\nb [['a', 'z']]\n2\nIndex(words={'x': [1, 2]})\n"
    );
    for (body, message) in [
        (
            "let g: [[i64]] = [[1]]\n    let mut r = g[0]",
            "write let mut r = copy(g[0])",
        ),
        (
            "let g: [[i64]] = [[1]]\n    let x = g[0][0][0]",
            "g[..][..] is not a list or map, so it cannot be indexed again",
        ),
        (
            "let xs: [i64] = [1]\n    println(xs[0][0])",
            "cannot be indexed again",
        ),
        (
            "let mut g: [{i64: i64}] = []\n    g.sort()",
            "sort needs elements with an order, but {i64: i64} has none",
        ),
        (
            "let g: [[i64]] = [[1]]\n    g[0][0] = 2",
            "cannot mutably borrow immutable value g",
        ),
        (
            "let g: [[f64]] = [[1.0]]\n    let x: i64 = g[0][0]",
            "mismatch",
        ),
    ] {
        let source = format!("fn main():\n    {body}\n");
        let output = case.run(&source);
        assert!(!output.status.success(), "accepted {source}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains(message), "{source}: {stderr}");
    }
}

/// `len(rows[0])`、`x in rows[0]`、`sum(items[i].vals)` 这些 Python 写法只读内层容器，和
/// `rows[0].len()` 一样借用元素；把内层容器交给按值的参数仍然是移动，照旧拒绝。
#[test]
fn builtins_and_in_borrow_inner_containers() {
    let case = Case::new("maps", "inner_borrow");
    let output = case.run(
        r#"struct Item:
    tags: [string]
    vals: [i64]
    label: string

fn main():
    let rows = [["a", "b"], ["c"]]
    let g = [[3, 1, 2], [5]]
    let m = {"k": ["v", "w"]}
    let items = [Item(tags: ["x", "y"], vals: [4, 6], label: "李雷x")]
    let rs = &rows
    println(f"{len(rows[0])} {len(items[0].tags)} {len(items[0].label)} {len(rs[1])}")
    println(len(m["k"]))
    println(f"{sum(g[0])} {sorted(g[0])} {min(g[0])} {max(g[1])} {sum(items[0].vals)}")
    println("a" in rows[0])
    println("z" not in rows[1])
    println(2 in g[0])
    println("w" in m["k"])
    println("y" in items[0].tags)
    println("雷" in items[0].label)
    println("c" in rs[1])
    if rows[1][0] in rows[0]:
        println("found")
    let mut grid = [[1], [2, 3]]
    let n = len(grid[1])
    grid[1].push(n)
    println(grid)
    println(rows)
"#,
    );
    assert_eq!(
        stdout(&output),
        "2 2 3 1\n2\n6 [1, 2, 3] 1 5 10\nTrue\nTrue\nTrue\nTrue\nTrue\nTrue\nTrue\n[[1], [2, 3, 2]]\n[['a', 'b'], ['c']]\n"
    );
    let source = "fn take(xs: [i64]) -> i64:\n    len(xs)\nfn main():\n    let g: [[i64]] = [[1]]\n    println(take(g[0]))\n";
    rejected(
        &case.run(source),
        "cannot move a list or map out of g[..]",
        source,
    );
}
