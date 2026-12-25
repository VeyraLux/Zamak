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
            "let mut m: {string: i64} = {\"a\": 1}\n    for k in &m:\n        m[k] = 2",
            "borrowed by an enclosing for loop",
        ),
        (
            "let mut m: {string: i64} = {\"a\": 1}\n    for k in &m:\n        m.remove(k)",
            "borrowed by an enclosing for loop",
        ),
        ("let m: {string: i64} = {}\n    println(m[1])", "mismatch"),
        (
            "let mut m: {string: i64} = {}\n    m.push(1)",
            "maps support len, contains, get, remove, keys, values, items and clear",
        ),
        (
            "let m: {string: i64} = {}\n    println(m < m)",
            "only support == and !=",
        ),
        (
            "let m: {string: i64} = {}\n    println(m.get(\"a\"))",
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
            "let m: {string: [i64]} = {}\n    let v = m.get(\"a\", [])",
            "list and map values cannot be copied by get",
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
