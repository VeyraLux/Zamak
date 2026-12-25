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

/// 把 `source` 写成文件并 `zam run`，`input` 进标准输入，`args` 跟在 `--` 之后。
fn run_with(case: &Case, name: &str, source: &str, args: &[&str], input: &[u8]) -> Output {
    let file = case.path(name);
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
fn lists_grow_borrow_iterate_and_move() {
    let case = Case::new("lists", "core");
    let output = case.run("use std/string\nstruct Bag:\n    name: string\n    items: [string]\nfn total(xs: &[i64]) -> i64:\n    let mut sum = 0\n    for x in &xs:\n        sum = sum + x\n    sum\nfn double(xs: &mut [i64]):\n    for i in 0..xs.len():\n        xs[i] = xs[i] * 2\n    xs.push(100)\nfn make(n: i64) -> [i64]:\n    let mut out: [i64] = []\n    for i in 0..n:\n        out.push(i * i)\n    out\nfn shout(text: &string):\n    println(f\"<{text}>\")\nfn main():\n    let mut nums = make(5)\n    println(nums.len())\n    println(total(&nums))\n    double(&mut nums)\n    println(total(&nums))\n    println(nums[5])\n    println(nums.pop())\n    let mut words: [string] = [\"alpha\", \"beta\"]\n    let w = \"gamma\"\n    words.push(w)\n    for word in &words:\n        shout(word)\n    words[0] = \"ALPHA\"\n    shout(&words[0])\n    println(string.char_len(&words[2]))\n    let last = words.pop()\n    println(last)\n    println(words.len())\n    let mut bag = Bag(name: \"box\", items: [])\n    bag.items.push(\"pen\")\n    bag.items.push(\"cup\")\n    for item in &bag.items:\n        println(item)\n    let flags: [bool] = [true, false]\n    println(flags[1])\n    let moved = nums\n    println(moved.len())\n    words = [\"reset\"]\n    println(words.len())\n");
    assert_eq!(
        stdout(&output),
        "5\n30\n160\n100\n100\n<alpha>\n<beta>\n<gamma>\n<ALPHA>\n5\ngamma\n2\npen\ncup\nFalse\n5\n1\n"
    );
}

#[test]
fn string_helpers_return_lists() {
    let case = Case::new("lists", "helpers");
    let output = run_with(
        &case,
        "main.zm",
        "use std/env\nuse std/string\nfn main():\n    let text = \"  the quick\\tbrown  fox\\n\"\n    let words = string.words(&text)\n    let comma = \", \"\n    println(string.join(&words, &comma))\n    let csv = \"a,b,,c\"\n    let sep = \",\"\n    let parts = string.split(&csv, &sep)\n    for part in &parts:\n        println(f\"[{part}]\")\n    let body = \"one\\r\\ntwo\\n\\nthree\\n\"\n    let lines = string.lines(&body)\n    for line in &lines:\n        println(f\"<{line}>\")\n    let empty = \"\"\n    let a = string.lines(&empty)\n    let b = string.words(&empty)\n    let c = string.split(&empty, &sep)\n    let d = string.split(&csv, &empty)\n    println(a.len())\n    println(b.len())\n    println(c.len())\n    println(d.len())\n    let none: [string] = []\n    println(f\"[{string.join}]\")\n".replace("let none: [string] = []\n    println(f\"[{string.join}]\")\n", "let none: [string] = []\n    let joined = string.join(&none, &comma)\n    println(f\"[{joined}]\")\n    let args = env.args()\n    for arg in &args:\n        println(f\"({arg})\")\n    let copied = string.copy(&args[0])\n    println(copied)\n").as_str(),
        &["x", "y z", "中文"],
        b"",
    );
    assert_eq!(
        stdout(&output),
        "the, quick, brown, fox\n[a]\n[b]\n[]\n[c]\n<one>\n<two>\n<>\n<three>\n0\n0\n1\n1\n[]\n(x)\n(y z)\n(中文)\nx\n"
    );
}

#[test]
fn examples_sort_and_reverse() {
    let case = Case::new("lists", "examples");
    let stats = include_str!("../../examples/collections/stats.zm");
    assert_eq!(
        stdout(&run_with(
            &case,
            "stats.zm",
            stats,
            &[],
            b"5\r\n3\n 9 \n\n1\n7\n"
        )),
        "count=5 min=1 max=9 median=5 total=25\n"
    );
    rejected(
        &run_with(&case, "stats.zm", stats, &[], b""),
        "no numbers on standard input",
        "empty stats input",
    );
    let tac = include_str!("../../examples/collections/tac.zm");
    let input = case.path("tac.txt");
    std::fs::write(
        &input,
        "hello zamak world\nshort\r\nthe extraordinary end\n",
    )
    .unwrap();
    assert_eq!(
        stdout(&run_with(
            &case,
            "tac.zm",
            tac,
            &[input.to_str().unwrap()],
            b""
        )),
        "3: the extraordinary end\n1: short\n3: hello zamak world\nlongest word: extraordinary\n"
    );
    assert_eq!(
        stdout(&run_with(&case, "tac.zm", tac, &[], b"a b\nc")),
        "1: c\n2: a b\nlongest word: c\n"
    );
}

#[test]
fn runtime_bounds_abort() {
    let case = Case::new("lists", "bounds");
    for (source, message) in [
        (
            "fn main():\n    let xs: [i64] = [1]\n    println(xs[1])\n",
            "zam: list index out of bounds",
        ),
        (
            "fn main():\n    let mut xs: [i64] = []\n    println(xs.pop())\n",
            "zam: pop from empty list",
        ),
        (
            "use std/string\nfn main():\n    let xs: [string] = [\"a\"]\n    println(string.byte_len(&xs[-2]))\n",
            "zam: list index out of bounds",
        ),
        (
            "fn main():\n    let mut xs: [string] = [\"a\"]\n    xs[3] = \"b\"\n",
            "zam: list index out of bounds",
        ),
    ] {
        rejected(&case.run(source), message, source);
    }
}

#[test]
fn checker_rejects_list_misuse() {
    let case = Case::new("lists", "reject");
    for (body, message) in [
        ("let xs = []", "empty list literal needs a type annotation"),
        ("let mut xs: [i64] = []\n    xs.push(\"a\")", "mismatch"),
        (
            "let xs: [i64] = []\n    xs.push(1)",
            "cannot mutably borrow immutable value xs",
        ),
        (
            "let mut xs: [i64] = [1]\n    for x in &xs:\n        xs.push(x)",
            "borrowed by an enclosing for loop",
        ),
        (
            "let mut xs: [i64] = [1]\n    for x in &xs:\n        let ys = xs",
            "borrowed by an enclosing for loop",
        ),
        (
            "let mut xs: [i64] = [1]\n    for x in &xs:\n        xs = []",
            "borrowed by an enclosing for loop",
        ),
        (
            "let mut xs = [\"a\"]\n    let x = &xs[0]\n    xs[0] = \"b\"\n    print(x)",
            "borrowed by an enclosing for loop",
        ),
        (
            "let xs: [i64] = [1]\n    for x in &mut xs: pass",
            "cannot mutably borrow immutable value xs",
        ),
        (
            "let xs: [i64] = [1]\n    for x in xs.len(): pass",
            "needs a list or map; to count, write a range",
        ),
        (
            "let xs: [i64] = [1]\n    xs.shuffle()",
            "unknown function xs.shuffle",
        ),
        ("let n = 1\n    println(n.len())", "has no method len"),
        (
            "let xs: [i64; 2] = [1, 2]\n    println(xs)",
            "cannot print void or a fixed array",
        ),
        (
            "let xs: [i64] = [1]\n    let ys = xs\n    println(xs.len())",
            "use after move: xs",
        ),
        ("let xs: [thing] = []", "unsupported list element type"),
        (
            "let xs: [i64] = [1]\n    take(&xs[0])",
            "scalar references are not supported",
        ),
        (
            "let xs: [string] = [\"a\"]\n    let r: &string = &xs[0]",
            "borrow escape",
        ),
        (
            "let mut xs: [i64] = [1]\n    fill(&mut xs, xs.len())",
            "borrow conflict",
        ),
        (
            "let s = \"a\"\n    fill(&s, 1)",
            "borrow type mismatch for s",
        ),
        (
            "let xs: [string] = [\"a\"]\n    let x = 1\n    x.push(1)",
            "has no method push",
        ),
    ] {
        let source = format!(
            "fn take(n: &string): pass\nfn fill(xs: &mut [i64], n: i64): pass\nfn main():\n    {body}\n"
        );
        rejected(&case.run(&source), message, &source);
    }
    for (source, message) in [
        (
            "fn f() -> &[i64]:\n    return []\nfn main(): pass\n",
            "functions cannot return references",
        ),
        (
            "struct S:\n    xs: &[i64]\nfn main(): pass\n",
            "structs cannot store references",
        ),
        (
            "fn f(xs: &[i64]):\n    xs.push(1)\nfn main(): pass\n",
            "cannot mutably borrow immutable value xs",
        ),
        (
            "fn f(xs: &[i64]):\n    xs = []\nfn main(): pass\n",
            "cannot assign immutable value xs",
        ),
        (
            "fn main():\n    missing.call()\n",
            "no variable or module is named missing",
        ),
    ] {
        rejected(&case.run(source), message, source);
    }
}

/// 只有函数尾部的调用才是隐式返回值；循环体、非尾部分支末尾的调用只求值。
#[test]
fn trailing_calls_return_only_from_the_tail() {
    let case = Case::new("lists", "tail");
    let output = case.run("fn tick(n: i64):\n    println(n)\nfn value(n: i64) -> i64:\n    println(f\"value {n}\")\n    n * 10\nfn count() -> i64:\n    let mut i = 0\n    while i < 3:\n        i = i + 1\n        value(i)\n    for j in 0..2:\n        tick(j)\n    if i > 100:\n        value(0)\n    return i\nfn pick(flag: bool) -> i64:\n    if flag:\n        value(1)\n    else:\n        value(2)\nstruct Point:\n    x: i64\n    y: i64\nfn main():\n    println(count())\n    println(pick(true))\n    println(pick(false))\n    let p = Point(x: 1, y: 2)\n    println(p.x + p.y)\n");
    assert_eq!(
        stdout(&output),
        "value 1\nvalue 2\nvalue 3\n0\n1\n3\nvalue 1\n10\nvalue 2\n20\n3\n"
    );
}

/// 列表的 sort/contains/index_of/insert/remove/reverse/slice/extend/clear 与字典的 values/clear。
#[test]
fn list_and_map_methods() {
    let case = Case::new("lists", "methods");
    let source = include_str!("../../examples/collections/listops.zm");
    assert_eq!(
        stdout(&case.run(source)),
        "sorted: 1 2 3 5 8 9\nTrue\n5\n-1\n5\nremoved 2\nedited: 0 1 3 5 8 9 10\nreversed: 10 9 8 5 3 1 0\nmiddle: 9 8 5\n9\n0\nbackup: 1 2 3 5 8 9\nBob;amy;bob;mia;\nTrue\n1\nfirst Bob\n-1.0 0.5 2.5\nages: 30 25\n0\n"
    );
    // 排序稳定：-0.0 与 0.0 保持原顺序；NaN 排在最后；字符串元素移出与清空都不泄漏。
    let output = case.run(
        "use std/math\nfn main():\n    let mut xs: [f64] = [0.0, -0.0, math.inf - math.inf, -2.0, 0.0]\n    xs.sort()\n    println(f\"{xs[0]} {xs[1]} {xs[2]} {xs[3]} {xs[4]}\")\n    let mut words: [string] = [\"b\", \"a\"]\n    words.insert(1, \"c\")\n    let w = words.pop(0)\n    println(w)\n    let tail = words.slice(1, 2)\n    words.extend(tail)\n    println(f\"{words[0]}{words[1]}{words[2]}\")\n    words.clear()\n    println(words.len())\n",
    );
    assert_eq!(stdout(&output), "-2.0 0.0 -0.0 0.0 nan\nb\ncaa\n0\n");
    // `append` 是 Python 的写法，与 `push` 相同；结构体字段上的列表也一样。
    let output = case.run(
        "struct Bag:\n    items: [string]\nfn main():\n    let mut xs: [i64] = []\n    xs.append(1)\n    xs.append(2)\n    let mut bag = Bag(items: [])\n    bag.items.append(\"pen\")\n    println(xs)\n    println(bag.items)\n",
    );
    assert_eq!(stdout(&output), "[1, 2]\n['pen']\n");
    // 同 Python：remove(x) 按值删第一个，pop(i) 按下标取走；结构体自己的 pop(i) 不受影响。
    let output = case.run(
        "struct Stack:\n    n: i64\n\n    fn pop(&mut self, k: i64) -> i64:\n        self.n -= k\n        self.n\n\nfn main():\n    let mut xs: [i64] = [3, 1, 3, 2]\n    xs.remove(3)\n    println(xs)\n    println(xs.pop(-1))\n    println(xs.pop(0))\n    println(xs)\n    let mut words: [string] = [\"a\", \"b\", \"a\"]\n    words.remove(\"a\")\n    println(words)\n    let mut s = Stack(n: 10)\n    println(s.pop(3))\n",
    );
    assert_eq!(stdout(&output), "[1, 3, 2]\n2\n1\n[3]\n['b', 'a']\n7\n");
    for (body, message) in [
        (
            "let mut xs: [i64] = [1, 2]\n    xs.remove(5)",
            "zam: list.remove(x): x is not in the list",
        ),
        (
            "let mut xs: [i64] = [1]\n    println(xs.pop(1))",
            "zam: list index out of bounds",
        ),
        // 负下标从末尾数，越过开头才越界。
        (
            "let xs: [i64] = [1]\n    println(xs[-2])",
            "zam: list index out of bounds",
        ),
    ] {
        let source = format!("fn main():\n    {body}\n");
        rejected(&case.run(&source), message, &source);
    }
    for (body, message) in [
        (
            "let mut ps: [P] = []\n    ps.sort()",
            "sort needs elements with an order, but P defines no __lt__; pass a key",
        ),
        (
            "let m: {string: P} = {}\n    let v = m.values()",
            "struct values cannot be copied",
        ),
        (
            "let mut xs: [i64] = [1]\n    xs.shuffle()",
            "lists support len, push, pop, insert",
        ),
        (
            "let mut xs: [i64] = [1]\n    for x in &xs:\n        xs.insert(0, x)",
            "borrowed by an enclosing for loop",
        ),
        (
            "let mut xs: [string] = []\n    let s = \"a\"\n    xs.insert(0, s)\n    println(s)",
            "use after move: s",
        ),
        ("let xs: [i64] = [1]\n    xs.reverse()", "immutable"),
    ] {
        let source = format!("struct P:\n    x: i64\nfn main():\n    {body}\n");
        rejected(&case.run(&source), message, &source);
    }
}

#[test]
fn python_index_count_and_copy() {
    // 期望值是 Python 3 对同样输入的输出。`index` 找不到时停下程序（`index_of` 返回 -1）；
    // 容器的 `copy()` 得到独立的一份；结构体自己的 copy 方法照常调用。
    let case = Case::new("lists", "python-index");
    let output = case.run(
        r#"struct Doc:
    n: i64

    fn copy(&self) -> i64:
        self.n * 2

struct Bag:
    tags: [string]

fn copied(xs: &[i64]) -> [i64]:
    xs.copy()

fn main():
    let xs: [i64] = [3, 1, 3, 2]
    println(xs.index(3))
    println(xs.index(2))
    println(xs.count(3))
    println(xs.count(9))
    let empty: [string] = []
    println(empty.count("a"))
    let words = ["a", "b", "a"]
    println(words.index("b"))
    println(words.count("a"))
    let data = "a,a".encode()
    println(data.count(97))
    println(data.index(44))
    println(data.index_of(300))
    let mut ys = xs.copy()
    ys.append(7)
    println(xs)
    println(ys)
    println(copied(xs))
    let m = {"a": 1}
    let mut m2 = m.copy()
    m2["b"] = 2
    println(len(m))
    println(len(m2))
    let s = {1, 2}
    let mut s2 = s.copy()
    s2.add(3)
    println(len(s))
    println(len(s2))
    let grid = [[1, 2], [3]]
    let mut row = grid[0].copy()
    row.append(9)
    println(grid)
    println(row)
    let bag = Bag(tags: ["x"])
    let mut tags = bag.tags.copy()
    tags.append("y")
    println(bag.tags)
    println(tags)
    let d = Doc(n: 21)
    println(d.copy())
    let fruit = "banana"
    println(fruit.index("na"))
    let hello = "你好世界"
    println(hello.index("世"))
"#,
    );
    assert_eq!(
        stdout(&output),
        "0\n3\n2\n0\n0\n1\n2\n2\n1\n-1\n[3, 1, 3, 2]\n[3, 1, 3, 2, 7]\n[3, 1, 3, 2]\n1\n2\n2\n3\n[[1, 2], [3]]\n[1, 2, 9]\n['x']\n['x', 'y']\n42\n2\n2\n"
    );
    for (body, message) in [
        (
            "let xs: [i64] = [1, 2]\n    println(xs.index(5))",
            "zam: list.index(x): x is not in the list",
        ),
        (
            "let xs: [string] = []\n    println(xs.index(\"a\"))",
            "zam: list.index(x): x is not in the list",
        ),
        (
            "let s = \"abc\"\n    println(s.index(\"z\"))",
            "zam: s.index(sub): sub is not in the string",
        ),
        (
            "let fs = [fn(x: i64): x]\n    println(fs.count(fs[0]))",
            "a list of functions has no sort, sorted, min, max, contains, index",
        ),
    ] {
        let source = format!("struct P:\n    x: i64\nfn main():\n    {body}\n");
        rejected(&case.run(&source), message, &source);
    }
}

/// 带下标遍历、字典键值成对遍历、`&mut` 原地修改元素（标量是可赋值的别名，字符串与结构体是 `&mut` 借用）。
#[test]
fn indexed_pair_and_mutable_loops() {
    let case = Case::new("lists", "loops");
    assert_eq!(
        stdout(&case.run(include_str!("../../examples/collections/loops.zm"))),
        "0: zero\n1: one\n2: two\ntea costs 3.5\ncake costs 4.0\n{'tea': 7.0, 'cake': 8.0}\n[10, 20, 30]\n['0-amy', '1-bob']\n[Item(name='pen', qty=2), Item(name='cup', qty=6)]\n"
    );
    // 删除过的字典项被跳过；break/continue 与 &mut 一起用；整数键的字典。
    let output = case.run("fn main():\n    let mut m = {1: 10, 2: 20, 3: 30}\n    m.remove(2)\n    for k, v in &mut m:\n        if k == 3: continue\n        v += 1\n    for k, v in m.items(): println(f\"{k}={v}\")\n    let mut xs: [i64] = [5, 6, 7]\n    for i, x in enumerate(&mut xs):\n        if i == 2: break\n        x = -x\n    println(xs)\n");
    assert_eq!(stdout(&output), "1=11\n3=30\n[-5, -6, 7]\n");
    for (body, message) in [
        (
            "let mut m = {\"a\": 1}\n    for k in &mut m: pass",
            "write for k, v in &mut m",
        ),
        (
            "for i, x in 0..3: pass",
            "a range has one loop variable: for i in range(n)",
        ),
        (
            "let xs: [i64] = [1]\n    for x in &xs:\n        x = 2",
            "cannot assign immutable value x",
        ),
        (
            "let mut xs: [i64] = [1]\n    for x in &mut xs:\n        xs.push(x)",
            "borrowed by an enclosing for loop",
        ),
        (
            "let m = {\"a\": 1}\n    for x, x in m.items(): pass",
            "duplicate binding x",
        ),
        (
            "let m = {\"a\": 1}\n    for k, v in m: pass",
            "a dict gives its keys, one at a time, so it cannot fill two loop variables; for the values too, write for k, v in d.items()",
        ),
        (
            "let m = {\"a\": 1}\n    for k, v in m.items():\n        v = 2",
            "cannot assign immutable value v",
        ),
        (
            "let xs: [string] = [\"a\"]\n    for i, s in enumerate(xs):\n        i = 1",
            "cannot assign immutable value i",
        ),
    ] {
        let source = format!("fn main():\n    {body}\n");
        rejected(&case.run(&source), message, &source);
    }
}

#[test]
fn reused_list_buffers_keep_contents_separate() {
    // 小列表的缓冲区释放后会被下一次同级分配复用：内容不能串，长短混用、增长与嵌套都要对。
    let case = Case::new("lists", "buffer-reuse");
    let output = case.run(
        "struct Node:\n    children: [Node]\n\nfn make(depth: i64) -> Node:\n    if depth == 0: return Node(children: [])\n    Node(children: [make(depth - 1), make(depth - 1)])\n\nfn count(node: &Node) -> i64:\n    let mut total = 1\n    for child in node.children:\n        total += count(child)\n    total\n\nfn main():\n    let mut total = 0\n    for round in range(200):\n        let mut words: [string] = [\"a\", \"b\"]\n        for i in range(round % 9):\n            words.push(f\"w{i}\")\n        let mut xs: [i64] = [round, round + 1, round + 2]\n        xs.push(round * 2)\n        total += count(make(round % 6)) + len(words) + xs[3] - xs[0]\n        if round == 199:\n            println(words)\n            println(xs)\n    println(total)\n",
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let mut total = 0_i64;
    for round in 0..200_i64 {
        total += (1 << (round % 6 + 1)) - 1 + 2 + round % 9 + round;
    }
    assert_eq!(
        stdout(&output),
        format!("['a', 'b', 'w0']\n[199, 200, 201, 398]\n{total}\n")
    );
}

#[test]
fn membership_in_a_literal_list_compares_each_item() {
    // `x in [1, 2, 3]` 不必先标注成列表：字面量就地展开成逐个比较。
    let case = Case::new("lists", "literal-membership");
    let output = case.run(
        "struct P:\n    name: string\n\nfn main():\n    let n = 3\n    let word = \"pear\"\n    let p = P(name: \"kiwi\")\n    println(n in [1, 2, 3])\n    println(n not in [1, 2])\n    println(word in [\"apple\", \"pear\"])\n    println(p.name in [\"apple\", \"pear\"])\n    println(2.5 in [1.5, 2.5])\n",
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(stdout(&output), "True\nTrue\nTrue\nFalse\nTrue\n");
}

#[test]
fn empty_literals_compare_as_the_other_side() {
    // `[]`、`{}` 自己看不出类型，比较时按另一边的类型；以前生成的 C 编译不过。
    let case = Case::new("lists", "empty-equality");
    let output = case.run(
        r#"struct P:
    x: i64

fn blank(names: &[string]) -> bool: names == []

fn main():
    let xs = [1, 2]
    let mut names = ["a"]
    let ps = [P(x: 1)]
    let grid = [[1], [2]]
    let ages = {"a": 1}
    println([xs == [], [] == xs, xs != [], ps == [], [] != grid])
    println([ages == {}, {} == ages, {} != ages])
    println(blank(names))
    names.clear()
    println([blank(names), names == [], [] != names, xs[2:] == []])
"#,
    );
    assert_eq!(
        stdout(&output),
        "[False, False, True, False, True]\n[False, False, True]\nFalse\n[True, True, False, True]\n",
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn struct_and_nested_lists_slice_with_deep_copies() {
    // 结构体与嵌套列表也能切片：元素逐个深复制，原列表不受影响。
    let case = Case::new("lists", "struct-slice");
    let output = case.run(
        "struct P:\n    name: string\n    tags: [string]\n\nfn main():\n    let xs: [P] = [P(name: \"a\", tags: [\"x\"]), P(name: \"b\", tags: []), P(name: \"c\", tags: [\"y\", \"z\"])]\n    let mut ys = xs[1:]\n    ys[0].tags.push(\"new\")\n    println(ys)\n    println(xs[:1])\n    println(xs[-1:])\n    println(xs.slice(5, 9))\n    let grid: [[i64]] = [[1], [2, 3]]\n    println(grid[1:])\n",
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        stdout(&output),
        "[P(name='b', tags=['new']), P(name='c', tags=['y', 'z'])]\n[P(name='a', tags=['x'])]\n[P(name='c', tags=['y', 'z'])]\n[]\n[[2, 3]]\n"
    );
}

/// 推导式与 enumerate、zip、reversed、range 的步长：示例的输出和 CPython 跑同样的代码一致。
#[test]
fn comprehensions_and_loop_helpers_match_python() {
    let case = Case::new("lists", "comprehensions");
    assert_eq!(
        stdout(&case.run(include_str!("../../examples/collections/comprehensions.zm"))),
        concat!(
            "['TEA', 'COFFEE', 'MILK', 'TEA']\n['coffee', 'milk']\n",
            "{'tea': 3, 'coffee': 6, 'milk': 4}\n3\n[(1, 0), (2, 0), (2, 1)]\n",
            "[[1, 4], [2, 5], [3, 6]]\n1 tea\n2 coffee\n3 milk\n4 tea\n",
            "tea 1\ncoffee 2\nmilk 3\n0 tea 6\n1 coffee 5\n2 milk 4\n10\n6\n2\n",
            "4.0\nTrue False\ntest\npen 1.5\ncup 4.0\n[1, 20]\n[]\n"
        )
    );
    // 删过项的字典里 enumerate 的序号不跳号；走一个元素（`graph["a"]`）只在循环期间借用它；
    // any 找到以后两层循环都停；结构体放进新列表的是副本。
    let output = case.run(
        r#"struct P:
    name: string
    n: i64

fn seen(x: i64) -> bool:
    print("look", x)
    return x == 2

fn main():
    let mut d = {"a": 1, "b": 2, "c": 3}
    d.remove("a")
    for i, k in enumerate(d):
        print(i, k)
    for i, (k, v) in enumerate(d.items()):
        print(i, k, v)
    let mut graph = {"a": ["b", "c"]}
    for node in graph["a"]:
        print(node)
    graph["a"].append("d")
    print(graph)
    print(any(seen(x) for row in [[1, 2], [3]] for x in row))
    let ps = [P(name="x", n=1), P(name="y", n=2)]
    let mut big = [p for p in ps if p.n > 1]
    big[0].n = 9
    print(ps, big)
    for (a, b), c in zip([(1, "p"), (2, "q")], [True, False]):
        print(a, b, c)
    print(list(range(5, 0, -2)), list(reversed("ab".chars())), list("hé"), dict(a=1, b=2))
    print(len(range(2, 9223372036854775807, 9223372036854775807)))
"#,
    );
    assert_eq!(
        stdout(&output),
        concat!(
            "0 b\n1 c\n0 b 2\n1 c 3\nb\nc\n{'a': ['b', 'c', 'd']}\nlook 1\nlook 2\nTrue\n",
            "[P(name='x', n=1), P(name='y', n=2)] [P(name='y', n=9)]\n1 p True\n2 q False\n",
            "[5, 3, 1] ['b', 'a'] ['h', 'é'] {'a': 1, 'b': 2}\n1\n"
        )
    );
}

/// 循环变量和推导式写错时的报错都说出改法；以前的 `for i, x in xs` 与 Python 意思不同，现在拒绝。
#[test]
fn loop_and_comprehension_mistakes_say_what_to_write() {
    let case = Case::new("lists", "loop-mistakes");
    for (body, message) in [
        (
            "for i, x in [1, 2]: pass",
            "a list gives one value at a time, so it cannot fill two loop variables; for an index, write for i, x in enumerate(xs)",
        ),
        (
            "for a, b in [(1, 2, 3)]: pass",
            "each item is a tuple of 3 values, but the loop has 2 variables",
        ),
        (
            "for a, b, c in zip([1], [2]): pass",
            "zip gives 2 values at a time, but the loop has 3 variables",
        ),
        (
            "for a, b, c in enumerate([1]): pass",
            "enumerate gives an index and a value, but the loop has 3 variables",
        ),
        (
            "let z = zip([1], [2])",
            "write list(zip(...)) to store them",
        ),
        (
            "let mut xs = [1, 2]\n    for a, b in zip(xs, [3, 4]): xs.append(a)",
            "borrow conflict: xs",
        ),
        (
            "let mut xs = [1]\n    let ys = [xs.append(x) for x in [2]]",
            "a comprehension keeps a value for each step, but this expression has none",
        ),
        ("print(dict([1, 2]))", "cannot fill two loop variables"),
        ("print(dict(range(3)))", "dict takes pairs, such as dict(a=1, b=2)"),
        ("print([x for x in range(3)], x)", "unknown variable x"),
        ("for i in range(0, 3, 0): pass", "range() arg 3 must not be zero"),
    ] {
        let source = format!("fn main():\n    {body}\n");
        rejected(&case.run(&source), message, &source);
    }
}

/// 能遍历的值（字符串、集合、字典、range、生成器）放在 Python 收它们的地方：结果用 CPython 核对过。
/// map 和 filter 每走一步才算一个值，打印的先后也一样。
#[test]
fn python_iterables() {
    let case = Case::new("lists", "iterables");
    assert_eq!(
        stdout(&case.run(include_str!("../../examples/values/iterables.zm"))),
        "['bag', 'cup', 'pen'] 12 7\nTrue\npen, cup, bag\n3\nstressed\n['Fig', 'pear', 'apple'] ['apple', 'Fig', 'pear']\npen\n0 0\n4 3 5 ['a', 'b']\n[4, 10, 18]\n25 ['x']\n['z', 'a', 'b', 'p', 'F', 'a']\n"
    );
    let source = r#"struct P:
    xs: [i64]
    name: string

fn dot(a: &[i64], b: &[i64]) -> i64:
    return sum(x * y for x, y in zip(a, b))

fn show(n: i64) -> i64:
    print("f", n)
    return n

fn main():
    let p = P([1, 2], "ab")
    let ps = [P([5, 6], "cd")]
    for x, c in zip(p.xs, p.name): print(x, c)
    for x, c in zip(ps[0].xs, ps[0].name): print(x, c)
    print(dot(p.xs, [3, 4, 5]), list(reversed(ps[0].xs)), p, ps)
    let mut xs = [1, 2, 3]
    for a, b in zip(xs, xs[1:]): print(a, b)
    xs.append(4)
    let s = "你好世界"
    for i, (a, b) in enumerate(zip(s, reversed(s))): print(i, a, b)
    let d = {"x": 3, "y": 1}
    print(dict(zip(d.values(), d)), list(enumerate(reversed(d))), sorted(d, reverse=True), min(d, key=d.get))
    print(sorted({"ccc", "a", "bb"}, key=len), max({2, 9}, key=fn(n): -n), sum({1, 2}, 10), d)
    let words = ["bca", "a"]
    print([sorted(w) for w in words], sorted(words, key=fn(w): sorted(w)), sorted((x * 2 for x in xs), reverse=True))
    let e: [i64] = []
    print(min(e, default=-1), max([1, 2], key=fn(x): -x, default=9), min(e, key=abs, default=9), max(e, default=None) is None)
    for x in map(show, [1, 2]): print("body", x)
    for x in filter(fn(n): show(n) > 1, [1, 2, 3]):
        if x == 2:
            continue
        print("kept", x)
    let pairs = [("a", 1), ("b", 2)]
    for n, k in map(fn(q): (q[1], q[0]), pairs): print(n, k)
    for name, n in filter(fn(q): q[1] > 1, pairs): print(name, n)
    print(list(zip(map(len, words), filter(None, [0, 5, 6]))), list(map(fn(row): sum(map(abs, row)), [[-1, 2], [3]])))
    print(*map(str, xs), "-".join(map(str, range(3))), set(map(abs, [-1])), any(map(str.isdigit, words)), list(map(ord, "ab")))
    let mut ys = ["a"]
    ys.extend("bc")
    ys.extend(d)
    xs += range(7, 9)
    print(ys, xs)
"#;
    assert_eq!(
        stdout(&case.run(source)),
        "1 a\n2 b\n5 c\n6 d\n11 [6, 5] P(xs=[1, 2], name='ab') [P(xs=[5, 6], name='cd')]\n1 2\n2 3\n0 你 界\n1 好 世\n2 世 好\n3 界 你\n{3: 'x', 1: 'y'} [(0, 'y'), (1, 'x')] ['y', 'x'] y\n['a', 'bb', 'ccc'] 2 13 {'x': 3, 'y': 1}\n[['a', 'b', 'c'], ['a']] ['a', 'bca'] [8, 6, 4, 2]\n-1 1 9 True\nf 1\nbody 1\nf 2\nbody 2\nf 1\nf 2\nf 3\nkept 3\n1 a\n2 b\nb 2\n[(3, 5), (1, 6)] [3, 3]\n1 2 3 4 0-1-2 {1} False [97, 98]\n['a', 'b', 'c', 'x', 'y'] [1, 2, 3, 4, 7, 8]\n"
    );
    for (body, message) in [
        (
            "for a, b in zip([1], 5): pass",
            "zip and reversed take lists, strings, sets, dicts and ranges, but this value is i64",
        ),
        (
            "print(sorted(5))",
            "sorted takes a list, a set, a dict or a string, but this value is i64",
        ),
        (
            "print(sorted(5, reverse=True))",
            "sorted takes a list, a set, a dict or a string",
        ),
        (
            "print(\",\".join({1: 2}))",
            "join needs string items, but this value gives i64 items",
        ),
        (
            "let mut xs = [1]\n    xs.extend(\"ab\")",
            "extend needs i64 items, but this value gives string items",
        ),
        (
            "print(max([1.5], default=\"x\"))",
            "type mismatch: this value is string, but f64 is expected",
        ),
        (
            "let g = (x for x in [1, 2])",
            "to store the values, write [f(x) for x in xs]",
        ),
        (
            "let ys = map(abs, [1])",
            "write list(map(...)) to store them",
        ),
        (
            "print(list(map(abs)))",
            "map takes a function and a list, such as map(f, xs)",
        ),
        (
            "print(list(map(fn(x, y): x, [1])))",
            "map gives this function 1 arguments, but it has 2 parameters",
        ),
        (
            "print(list(map(int, [\"1\"])))",
            "write a comprehension, such as [int(x)? for x in xs]",
        ),
    ] {
        let source = format!("fn main():\n    {body}\n");
        rejected(&case.run(&source), message, &source);
    }
}

/// 循环体给正在走的列表或字典换元素：循环变量一直是换之前的值，其余的改动看得见，同 Python（结果用
/// CPython 核对过）。会动到存储的改法（增删、加键、换掉被借着的东西）仍然拒绝。
#[test]
fn loops_change_elements_in_place() {
    let case = Case::new("lists", "in-place");
    assert_eq!(
        stdout(&case.run(include_str!("../../examples/values/in_place.zm"))),
        "['pen', 'cup', 'bag']\n{'pen': 3.0, 'cup': 8.0}\n#.#\n.#.\n{'pen': 0, 'cup': 0, 'bag': 1} 2 ['sold pen', 'sold bag']\n"
    );
    let source = r#"struct P:
    tags: [string]
    n: i64

fn main():
    let mut xs = [1, 2, 3]
    for i, x in enumerate(xs):
        xs[i] += x
        print(x, xs[i], end="; ")
    for x in reversed(xs):
        xs[0] += x
    for a, b in zip(xs, xs[1:]):
        xs[1] = a + b
    print(xs)
    let mut ws = ["b", "a", "c"]
    for i, w in enumerate(ws):
        ws[i] += "!"
        ws[i], ws[0] = ws[0], ws[i]
        print(w, end="; ")
    for i, x in enumerate(ws):
        for j, y in enumerate(ws):
            if x < y:
                ws[j] = x + y
    print(ws)
    let mut ps = [P(["a"], 1), P(["b"], 2)]
    for i, p in enumerate(ps):
        ps[i].n += 5
        ps[i].tags[0] = "q"
        ps[i].tags.append("w")
        print(p.tags, p.n, end="; ")
    for i, p in enumerate(ps):
        ps[i] = P(p.tags[:1], p.n * 2)
        print(p.tags, p.n, ps[i].n)
    let mut rows = [[3, 1], [2, 1]]
    for r, row in enumerate(rows):
        rows[r] = sorted(row)
        print(row, end="; ")
    for r, row in enumerate(rows):
        for c, v in enumerate(row):
            rows[r][c] = v * 10
        print(row)
    let mut pairs = [("a", 1), ("b", 2)]
    for i, (name, n) in enumerate(pairs):
        pairs[i] = (name + name, n * 2)
        print(name, n, end="; ")
    print(pairs)
    let mut d = {"a": "x", "b": "y"}
    for k, v in d.items():
        d[k] = v.upper()
        print(k, v, end="; ")
    for k in d:
        d[k] = d[k] + "!"
    print(d)
    let mut cells = {(0, 1): 1, (2, 3): 5}
    for r, c in cells:
        cells[r, c] += r + c
    let mut groups = {"a": [1], "b": [2]}
    for k in groups:
        groups[k].append(9)
        groups[k][0] = 5
    for k in list(groups):
        groups[k + k] = []
    print(cells, groups)
    let row = rows[0]
    rows[0][1] = 7
    print(row)
"#;
    assert_eq!(
        stdout(&case.run(source)),
        "1 2; 2 4; 3 6; [24, 34, 6]\nb; a; c; ['a!b!c!', 'a!b!', 'a!']\n['q', 'w'] 6; ['q', 'w'] 7; ['q', 'w'] 6 12\n['q', 'w'] 7 14\n[3, 1]; [2, 1]; [10, 30]\n[10, 20]\na 1; b 2; [('aa', 2), ('bb', 4)]\na x; b y; {'a': 'X!', 'b': 'Y!'}\n{(0, 1): 2, (2, 3): 10} {'a': [5, 9], 'b': [5, 9], 'aa': [], 'bb': []}\n[10, 7]\n"
    );
    const HEAD: &str = "struct P:\n    tags: [string]\n    n: i64\n\nfn grow(xs: &mut [string], ys: &[string]):\n    for y in ys:\n        xs.append(y)\n\nfn main():\n    let mut ps = [P([\"a\"], 1)]\n    let mut rows = [[1, 2], [3, 4]]\n    let mut d = {\"a\": \"b\"}\n";
    for (body, message) in [
        (
            "for i, row in enumerate(rows): rows[i].append(1)",
            "rows is borrowed by an enclosing for loop",
        ),
        (
            "for x in rows[0]: rows[0] = [x]",
            "rows is borrowed by an enclosing for loop",
        ),
        (
            "for p in ps:\n        for t in p.tags: ps[0].tags.append(t)",
            "ps is borrowed by an enclosing for loop",
        ),
        (
            "for p in ps: grow(&mut ps[0].tags, p.tags)",
            "borrow conflict: p.tags",
        ),
        (
            "for x in &mut rows: rows[0][0] = 5",
            "rows is borrowed by an enclosing for loop",
        ),
        (
            "for i, p in enumerate(ps):\n        ps[i] = P([], 0)\n        ps[i].n = 5",
            "this loop replaces elements of ps, so its loop variable is a copy",
        ),
        (
            "for k, v in d.items(): d[v] = k",
            "a loop is walking d, so d[...] = ... could add a key",
        ),
        (
            "for k in d: d.clear()",
            "d is borrowed by an enclosing for loop",
        ),
    ] {
        let source = format!("{HEAD}    {body}\n");
        rejected(&case.run(&source), message, &source);
    }
}

/// 循环里取走了元素，`range(n)` 的 n 就不再是列表的长度：越界照样要停下，不能读到旧内存。
#[test]
fn removing_items_keeps_bounds_checks() {
    let case = Case::new("lists", "bounds-after-pop");
    for change in ["xs.pop(0)", "xs.pop()", "xs.remove(1)", "xs.clear()"] {
        let source = format!(
            "fn main():\n    let mut xs = [1, 2, 3, 4]\n    let n = len(xs)\n    for i in range(n):\n        if i == 0: {change}\n        print(xs[i])\n"
        );
        let output = case.run(&source);
        assert!(!output.status.success(), "{change}: {}", stdout(&output));
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("list index out of bounds"),
            "{change}"
        );
    }
}

/// 推导式每一轮都能用循环外面的字符串，用完它还在，同 Python（结果用 CPython 核对过）。列表这类
/// 能改的值在 Python 里会是同一个对象，复制了就不一样，所以仍然报错。
#[test]
fn comprehensions_reuse_outer_strings() {
    let case = Case::new("lists", "outer-string");
    let source = r#"fn tag(s: string, n: i64) -> [string]:
    return [s for _ in range(n)]

fn main():
    let s = "x"
    let t = (1, "y")
    print([s for _ in range(2)], {k: s for k in ["a", "b"]}, {s for _ in range(2)})
    print([(s, i) for i in range(2)], [[s, "b"] for _ in range(2)], {i: (s, t) for i in range(2)})
    print([t for _ in range(2)], [s + str(i) for i in range(2)], tag("q", 3), tag("q", 0))
    print(s, t)
"#;
    assert_eq!(
        stdout(&case.run(source)),
        "['x', 'x'] {'a': 'x', 'b': 'x'} {'x'}\n[('x', 0), ('x', 1)] [['x', 'b'], ['x', 'b']] {0: ('x', (1, 'y')), 1: ('x', (1, 'y'))}\n[(1, 'y'), (1, 'y')] ['x0', 'x1'] ['q', 'q', 'q'] []\nx (1, 'y')\n"
    );
    let source = "fn main():\n    let row = [1]\n    print([row for _ in range(2)])\n";
    rejected(&case.run(source), "loop moves value", source);
}

#[test]
fn list_literals_infer_their_element_type() {
    // 不写标注时按第一项推断：字符串、浮点数、结构体、布尔值、内层列表都得到可增长的列表。
    let case = Case::new("lists", "literals");
    let output = case.run(
        r#"struct P:
    x: i64

fn main():
    let names = ["a", "b"]
    for i, n in enumerate(names):
        println(f"{i} {n}")
    let mut fs = [1.5, 2.5]
    fs.push(3.0)
    println(fs)
    let ps = [P(x: 1), P(x: 2)]
    println(ps)
    let mut grid = [[1, 2], [3]]
    grid[1].push(4)
    println(grid)
    println([true, false])
"#,
    );
    assert_eq!(
        stdout(&output),
        "0 a\n1 b\n[1.5, 2.5, 3.0]\n[P(x=1), P(x=2)]\n[[1, 2], [3, 4]]\n[True, False]\n"
    );
}

#[test]
fn integer_list_literals_are_lists() {
    // 不写标注的 `[3, 9, 4]` 和 Python 一样是列表：能增长、能传给 `&[i64]` 和 `&[T]`、能用 sum/sorted。
    // 要定长数组得写 `[i64; N]`。
    let case = Case::new("lists", "integer_literals");
    let output = case.run(
        r#"fn total(items: &[i64]) -> i64:
    sum(items)

fn largest[T](items: &[T]) -> T:
    let mut best = items[0]
    for x in items:
        if x > best:
            best = x
    best

fn grow(items: &mut [i64]):
    items.append(len(items))

fn main():
    let mut xs = [3, 9, 4]
    xs.append(5)
    grow(&mut xs)
    println(xs)
    println(total(xs))
    println(largest(xs))
    println(largest([7, 2]))
    println(sorted(xs))
    let fixed: [i64; 2] = [1, 2]
    println(fixed[1])
"#,
    );
    assert_eq!(
        stdout(&output),
        "[3, 9, 4, 5, 4]\n25\n9\n7\n[3, 4, 4, 5, 9]\n2\n"
    );

    let source = "fn main():\n    let xs = [1, 2]\n    let ys = xs\n    println(xs)";
    rejected(&case.run(source), "use after move: xs", source);
}

/// 同 Python：sorted、min、max 与 xs.sort 收 key= 和 reverse=。key 对每个元素只算一次；排序稳定，
/// reverse 时相等的键也保持原顺序；NaN 排最后；min/max 遇到相等取第一个。
#[test]
fn sort_min_max_take_key_and_reverse() {
    let case = Case::new("lists", "keyed");
    assert_eq!(
        stdout(&case.run(include_str!("../../examples/collections/sorting.zm"))),
        "shortest first: ship, test, plan, write\nlongest first: write, test, plan, ship\nbiggest: write\nopen first: write, ship, test, plan\nby name, z to a: write, test, ship, plan\nlongest, then by name: write, plan, test, ship\n['fig', 'pear', 'kiwi', 'banana']\n['pear', 'kiwi', 'fig', 'banana']\nfig banana\n[-1, 2, 3, -5]\n[(2, 'ann'), (2, 'bo'), (3, 'al')] (3, 'al')\nTrue\n"
    );
    // 结构体的键可以自己定义 __lt__（不用 pub）；接收者是 &mut 参数、字段或元素；局部 fn 当 key 时
    // 只调用 5 次。
    let output = case.run(
        r#"use std/math

struct Version:
    major: i64
    minor: i64

    fn __lt__(&self, other: &Version) -> bool:
        return self.major < other.major or (self.major == other.major and self.minor < other.minor)

struct App:
    name: string
    version: Version

struct Shelf:
    apps: [App]

fn by_name(apps: &mut [App]):
    apps.sort(key=fn(a): a.name, reverse=True)

fn show(apps: &[App]) -> string:
    let mut out: [string] = []
    for a in &apps:
        out.append(a.name)
    return " ".join(out)

fn main():
    let mut apps = [App(name="b", version=Version(major=2, minor=0)), App(name="a", version=Version(major=1, minor=5)), App(name="c", version=Version(major=1, minor=5))]
    print(show(&sorted(apps, key=fn(a): a.version)))
    print(show(&sorted(apps, key=fn(a): a.version, reverse=True)))
    print(max(apps, key=fn(a): a.version).name, min(apps, key=fn(a): a.version).name)
    by_name(&mut apps)
    print(show(&apps))
    let mut shelf = Shelf(apps=apps)
    shelf.apps.sort(key=fn(a): a.name)
    print(show(&shelf.apps))
    let floats = [1.0, math.nan, -0.0, 0.0, -1.0]
    print(sorted(floats, key=fn(x): x))
    print(sorted(floats, reverse=True))
    print(max(floats, key=fn(x): x), min(floats, key=fn(x): x))
    let limit = 2
    let nums = [5, 1, 4, 2, 3]
    print(sorted(nums, key=fn(n): abs(n - limit)))
    let grid = [[3, 1, 2], [9]]
    print(sorted(grid[0], reverse=True))
    print(true < false, false <= true, true > false)
    let mut calls = 0
    fn keyed(n: i64) -> i64:
        calls += 1
        return -n
    print(sorted(nums, key=keyed), calls)
"#,
    );
    assert_eq!(
        stdout(&output),
        "a c b\nb a c\nb a\nc b a\na b c\n[-1.0, -0.0, 0.0, 1.0, nan]\n[nan, 1.0, -0.0, 0.0, -1.0]\nnan -1.0\n[2, 1, 3, 4, 5]\n[3, 2, 1]\nFalse True True\n[5, 4, 3, 2, 1] 5\n"
    );
    let head = "struct Pos:\n    x: i64\nstruct P:\n    name: string\n    pos: Pos\nfn make() -> [i64]:\n    return [2, 1]\nfn main():\n    let xs = [3, 1, 2]\n    let mut ps = [P(name=\"a\", pos=Pos(x=1))]\n";
    for (body, message) in [
        (
            "println(sorted(xs, kye=fn(x): x))",
            "sorted got an unexpected keyword argument kye; it takes only key= and reverse=",
        ),
        (
            "println(max(xs, key=fn(x): x, reverse=True))",
            "max got an unexpected keyword argument reverse; it takes only key=",
        ),
        (
            "println(max(1, 2, key=fn(x): x))",
            "max takes one list, then key= and default= by name",
        ),
        (
            "println(sorted(key=fn(x): x))",
            "sorted takes one list, then key= and reverse= by name",
        ),
        (
            "let mut ys = [1]\n    ys.sort(fn(x): x, reverse=True)",
            "sort takes key= and reverse= by name",
        ),
        (
            "println(sorted(xs, key=fn(x): x, key=fn(x): -x))",
            "sorted got multiple values for argument key",
        ),
        // 报在用户写的那一行，说 key= 要返回什么，而不是 std/_sort 里的 `<`。
        (
            "let qs = sorted(ps, key=fn(p): p.pos)",
            "main.zm:11:5",
        ),
        (
            "let qs = sorted(ps, key=fn(p): p.pos)",
            "sorted: key= must return a value with an order: i64, f64, bool, string, a tuple or list of these, or a struct that defines __lt__; this key returns Pos",
        ),
        // key 里写错了：报 key 里的错，而不是“推断不出类型参数”。
        ("let qs = sorted(ps, key=fn(p): p.nme)", "unknown field nme"),
        (
            "ps.sort()",
            "sort needs elements with an order, but P defines no __lt__; pass a key, such as xs.sort(key=fn(p): p.age)",
        ),
        (
            "make().sort(key=fn(x): x)",
            "sort changes the list in place, so call it on a variable",
        ),
        ("println(true + 1)", "type mismatch"),
        ("println(true < 1)", "type mismatch"),
        (
            "let e: [i64] = []\n    println(min(e, key=fn(x): x))",
            "zam: min() of an empty list",
        ),
    ] {
        let source = format!("{head}    {body}\n");
        rejected(&case.run(&source), message, &source);
    }
    let source = format!("{head}    let qs = sorted(ps, key=fn(p): p.pos)\n");
    case.run(&source);
    let chinese = Command::new(env!("CARGO_BIN_EXE_zam"))
        .arg("check")
        .arg(case.path("main.zm"))
        .env("ZAMAK_LANG", "zh")
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&chinese.stderr);
    assert!(
        stderr.contains("key= 要返回能比较大小的值：i64、f64、bool、string、由它们组成的元组或列表，或定义了 __lt__ 的结构体；这个 key 返回的是 Pos"),
        "{stderr}"
    );
}

#[test]
fn tuples_compare_item_by_item() {
    let case = Case::new("lists", "tuple-order");
    // 同 Python：第一处不同的项决定结果；NaN 与自己不相等，比较停在那一项（同 Python 里两个
    // 不同的 NaN 对象）；结构体项用它的 __lt__，只有 __lt__ 时 > 对调两边；元组可以当 key=；
    // 元组列表可以直接排序、取 min 和 max。
    let output = case.run(
        r#"use std/math

struct Version:
    major: i64
    minor: i64

    fn __lt__(&self, other: &Version) -> bool:
        return self.major < other.major or (self.major == other.major and self.minor < other.minor)

struct Person:
    name: string
    age: i64

fn later(p: &(i64, string), q: &(i64, string)) -> bool:
    return p > q

fn main():
    let a = (1, "b")
    let b = (1, "c")
    print(a < b, a <= b, a > b, a >= b, a < a, a <= a)
    print((2, "a") > (1, "z"), (true, 1) > (false, 9))
    let n = math.nan
    print((n, 1) < (n, 2), (n, 1) >= (n, 2), (1.0, n) <= (1.0, n), (-0.0, 1) < (0.0, 2))
    print(((1, 2), "x") < ((1, 3), "a"), ((1, 2), "x") < ((1, 2), "a"))
    let v1 = (Version(major=1, minor=2), "x")
    let v2 = (Version(major=1, minor=10), "a")
    print(v1 < v2, v1 > v2, v2 > v1)
    print(later(&a, &b), later(b, a))
    let people = [Person(name="Bo", age=30), Person(name="Al", age=30), Person(name="Cy", age=25)]
    let mut rows: [string] = []
    for p in sorted(people, key=fn(p): (-p.age, p.name)):
        rows.append(p.name)
    print(" ".join(rows))
    let mut back: [string] = []
    for p in sorted(people, key=fn(p): (p.age, p.name), reverse=True):
        back.append(p.name)
    print(" ".join(back))
    print(max(people, key=fn(p): (p.age, p.name)).name, min(people, key=fn(p): (p.age, p.name)).name)
    let pairs = [(2, "b"), (1, "z"), (2, "a")]
    print(sorted(pairs), max(pairs), min(pairs))
    print(sorted(pairs, reverse=True))
    let mut nested = [((1, 2), "b"), ((0, 9), "z"), ((1, 2), "a")]
    nested.sort()
    print(nested)
    let vs = [(Version(major=1, minor=10), 1), (Version(major=1, minor=2), 2)]
    let top = max(vs)
    print(top.1)
    let grid = [[(2, "x"), (1, "y")]]
    print(sorted(grid[0]))
"#,
    );
    assert_eq!(
        stdout(&output),
        "True True False False False True\nTrue True\nFalse False False True\nTrue False\nTrue False True\nFalse True\nAl Bo Cy\nBo Al Cy\nBo Cy\n[(1, 'z'), (2, 'a'), (2, 'b')] (2, 'b') (1, 'z')\n[(2, 'b'), (2, 'a'), (1, 'z')]\n[((0, 9), 'z'), ((1, 2), 'a'), ((1, 2), 'b')]\n1\n[(1, 'y'), (2, 'x')]\n"
    );
    let head = "struct P:\n    name: string\n    tags: [string]\nfn main():\n    let p = P(name=\"a\", tags=[])\n    let ps = [P(name=\"a\", tags=[])]\n";
    for (body, message) in [
        (
            "print((1, {2: 3}) < (1, {3: 3}))",
            "type mismatch: < compares tuples item by item, and item .1 is {i64: i64}, which has no order; items can be i64, f64, bool, string, tuples, lists, or structs that define __lt__",
        ),
        (
            "print((1, p) >= (1, p))",
            "type mismatch: >= compares tuples item by item, and item .1 is P, which has no __ge__; add fn __ge__(&self, other: &P) -> bool to it",
        ),
        (
            "print((1, \"a\") < (1, 2))",
            "type mismatch: < compares two tuples of the same type; the left is (i64, string) and the right is (i64, i64)",
        ),
        (
            "print(((1, [{2: 3}]), 1) < ((1, [{3: 3}]), 1))",
            "item .0.1[0] is {i64: i64}, which has no order",
        ),
        (
            "let qs = sorted(ps, key=fn(q): (q.name, {1: 2}))",
            "sorted: key= must return a value with an order; this key returns (string, {i64: i64}), and item .1 is {i64: i64}, which has no order",
        ),
        (
            "let m = max(ps, key=fn(q): (1, P(name=q.name, tags=[])))",
            "max: key= must return a value with an order; this key returns (i64, P), and item .1 is P, which has no __lt__",
        ),
        (
            "let x: i64 = (1, 2) < (1, 3)",
            "type mismatch: this value is bool, but i64 is expected",
        ),
        (
            "let mut ts = [(1, {2: 3})]\n    ts.sort()",
            "type mismatch: sort compares tuples item by item, and item .1 is {i64: i64}, which has no order",
        ),
        (
            "let ts = [(1, p)]\n    print(max(ts))",
            "type mismatch: max compares tuples item by item, and item .1 is P, which has no __lt__",
        ),
        (
            "let ts = [(1, {2: 3})]\n    print(sorted(ts, reverse=True))",
            "type mismatch: sorted compares tuples item by item, and item .1 is {i64: i64}, which has no order",
        ),
        (
            "let e: [(i64, string)] = []\n    print(max(e))",
            "zam: max() of an empty list",
        ),
    ] {
        let source = format!("{head}    {body}\n");
        rejected(&case.run(&source), message, &source);
    }
    let source = format!("{head}    print((1, p) < (1, p))\n");
    case.run(&source);
    let chinese = Command::new(env!("CARGO_BIN_EXE_zam"))
        .arg("check")
        .arg(case.path("main.zm"))
        .env("ZAMAK_LANG", "zh")
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&chinese.stderr);
    assert!(
        stderr.contains("类型不匹配：< 逐项比较元组，.1 这一项是 P，没有定义 __lt__；给它加上 fn __lt__(&self, other: &P) -> bool"),
        "{stderr}"
    );
}

/// `xs[a:b:step]`、`s[::-1]`、`grid[i][a:b]` 和字面量后面的下标，输出和 CPython 逐字核对过。只有最后
/// 一行不同：切片里的列表是各自一份，在 Python 里和原来的共用。步长为 0 时停下程序。
#[test]
fn slices_take_a_step() {
    let case = Case::new("lists", "stride");
    let output = case.run(include_str!("../../examples/collections/slices.zm"));
    assert_eq!(
        stdout(&output),
        "['Mon', 'Tue', 'Wed', 'Thu', 'Fri'] ['Sat', 'Sun']\n['Mon', 'Wed', 'Fri', 'Sun']\nSun ['Sat', 'Thu', 'Tue']\n[5, 6] [[3, 2, 1], [6, 5, 4]]\ndesserts él yes\nTrue False\n"
    );
    let output = case.run(
        r#"
struct P:
    x: i64

fn main():
    let xs = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9]
    print(xs[1::3], xs[8:2:-2], xs[:3:-1], xs[-3::-3], xs[100::-1], xs[5:100:3], xs[2:2:1], xs[1:4:])
    print(xs[::9223372036854775807], xs[2:-9223372036854775807:-1], xs[-100:2])
    let s = "日本語テキスト"
    print(s[::2], s[::-2], s[-1:0:-3], s[1::3], ""[::-1] + "|", "abc"[1], "abc"[-1])
    let ps = [P(1), P(2), P(3)]
    print(ps[::-2], [(1, "a"), (2, "b")][::-1], [1.5, 2.5][::-1], b"abc"[::-1])
    let fs = [fn(x: i64) -> i64: x + 1, fn(x: i64) -> i64: x * 2]
    let flipped = fs[::-1]
    print(flipped[0](5), len(fs[1:]))
    let mut rows = [[1], [2], [3]]
    let part = rows[::2]
    rows[0].append(9)
    print(part, rows)
"#,
    );
    assert_eq!(
        stdout(&output),
        "[1, 4, 7] [8, 6, 4] [9, 8, 7, 6, 5, 4] [7, 4, 1] [9, 8, 7, 6, 5, 4, 3, 2, 1, 0] [5, 8] [] [1, 2, 3]\n[0] [2, 1, 0] [0, 1]\n日語キト トキ語日 トテ 本キ | b c\n[P(x=3), P(x=1)] [(2, 'b'), (1, 'a')] [2.5, 1.5] b'cba'\n10 1\n[[1], [3]] [[1, 9], [2], [3]]\n"
    );
    for (body, message) in [
        ("print([1, 2][::0])", "zam: slice step cannot be zero"),
        ("print(\"ab\"[::0])", "zam: slice step cannot be zero"),
        (
            "let n = 5\n    print(n[::2])",
            "only strings and lists can be sliced, but this value is i64",
        ),
        (
            "print({\"a\": 1}[0:1])",
            "only strings and lists can be sliced, but this value is {string: i64}",
        ),
        ("print((1, 2)[::2])", "a tuple cannot be sliced"),
        ("print([1][])", "expected an index or a slice inside [ ]"),
    ] {
        let source = format!("fn main():\n    {body}\n");
        rejected(&case.run(&source), message, &source);
    }
}

/// `xs + ys`、`xs * n`、`"-" * n` 和 `+=`，输出和 CPython 逐字核对过。只有 `zeros` 不同：标注成 `[f64]`，
/// 所以是 `[0.0, 0.0]`。
#[test]
fn lists_join_and_repeat() {
    let case = Case::new("lists", "join");
    let output = case.run(include_str!("../../examples/collections/joining.zm"));
    assert_eq!(
        stdout(&output),
        "[1, 2, 2, 3, 6, 8, 9]\n[1, 1, 2, 2, 3, 3]\n['Ada', 'Bob', 'Cy', 'Di'] ['Bob', 'Cy']\nReport\n======\n  *\n ***\n*****\n"
    );
    let output = case.run(
        r#"
struct Bag:
    items: [string]
    n: i64

struct V:
    x: i64
    fn __rmul__(&self, k: i64) -> V: V(self.x * k)

fn note(n: i64) -> [i64]:
    print("note", n)
    [n]

fn grow(xs: &mut [i64], ys: &[i64]):
    xs += ys
    xs.extend(ys)

fn main():
    let a = [1, 2]
    let b = [3]
    print(a + b + a, [0] + a, a + [], [] + a, len(a + b), (a + b)[0], a + [3] == [1, 2, 3])
    print([[1]] + [[2], [3]], [(1, "x")] * 2, 2 * a, a * 0, [1] * -1, [True] * 2, b"ab" + b"c" * 2)
    let n = 2
    let zeros: [f64] = [0] * n
    let mut slots: [Option[i64]] = [None] * n
    slots[1] = 5
    print(zeros, slots[0] is None, slots[1] is None, slots == [None] * 2)
    print(note(1) + note(2))
    print(3 * V(2), 2 * "ab", "x" * -1 + "|", f"{'-' * 3}>")
    let mut bag = Bag(["p"], 2)
    let other = Bag(["q"], 1)
    bag.items += other.items * bag.n
    bag.items += bag.items
    print(bag, other)
    let mut rows = [[1], [2]]
    rows[0] += rows[1]
    rows[1] += rows[1]
    rows[0].extend(rows[1])
    rows += [[9]]
    print(rows)
    let mut xs = [1]
    grow(&mut xs, [2, 3])
    xs += xs[:2]
    xs *= 2
    print(xs, sum(x for x in xs + a))
"#,
    );
    assert_eq!(
        stdout(&output),
        "[1, 2, 3, 1, 2] [0, 1, 2] [1, 2] [1, 2] 3 1 True\n[[1], [2], [3]] [(1, 'x'), (1, 'x')] [1, 2, 1, 2] [] [] [True, True] b'abcc'\n[0.0, 0.0] True False False\nnote 1\nnote 2\n[1, 2]\nV(x=6) abab | --->\nBag(items=['p', 'q', 'q', 'p', 'q', 'q'], n=2) Bag(items=['q'], n=1)\n[[1, 2, 2, 2], [2, 2], [9]]\n[1, 2, 3, 2, 3, 1, 2, 1, 2, 3, 2, 3, 1, 2] 31\n"
    );
    for (body, message) in [
        (
            "print([1] + 2)",
            "to add one item, write xs + [x] or xs.append(x)",
        ),
        ("print(2 + [1])", "+ joins two lists, but one side is i64"),
        (
            "let a = [1]\n    let b = [\"x\"]\n    print(a + b)",
            "the left is [i64] and the right is [string]",
        ),
        (
            "print([0] * 1.5)",
            "* repeats a list a whole number of times, but the other side is f64",
        ),
        (
            "print(\"a\" * 1.5)",
            "* repeats a string a whole number of times, but the other side is f64",
        ),
        ("print([1] - [1])", "- needs numbers, but one side is [i64]"),
        (
            "print((1, 2) + (3,))",
            "a tuple has a fixed length, so + does not work on it",
        ),
        // 在 Python 里每一行是同一个列表，改一行就全变：不能悄悄变成各自一份。
        (
            "let grid = [[0] * 3] * 2\n    print(grid)",
            "build each one, such as [[0] * 3 for _ in range(2)]",
        ),
        // 元素改得了时 `+=` 把右边移走，不悄悄复制。
        (
            "let mut a = [[1]]\n    let b = [[2]]\n    a += b\n    print(b)",
            "use after move: b",
        ),
        (
            "let a = [1]\n    a += [2]\n    print(a)",
            "cannot mutably borrow immutable value a",
        ),
    ] {
        let source = format!("fn main():\n    {body}\n");
        rejected(&case.run(&source), message, &source);
    }
}

/// 左边还借着的时候，右边的调用不能移走或加长它：否则拼接时读的是已经释放的内存。
#[test]
fn joining_keeps_the_left_side_borrowed() {
    let case = Case::new("lists", "join-borrow");
    for (body, message) in [
        (
            "let xs = [1]\n    print(xs + eat(xs))",
            "cannot move xs during a borrow",
        ),
        (
            "let mut g = [[1]]\n    print(g[0] + grow(&mut g))",
            "borrow conflict: g",
        ),
    ] {
        let source = format!("fn eat(xs: [i64]) -> [i64]: xs\n\nfn grow(g: &mut [[i64]]) -> [i64]:\n    g.append([0])\n    [1]\n\nfn main():\n    {body}\n");
        rejected(&case.run(&source), message, &source);
    }
}

/// 列表的 `<`、列表的列表排序，以及在元组、列表、结构体里 `in`、index、count、remove；输出和 CPython
/// 逐字核对过。
#[test]
fn list_items_of_any_type_sort_and_search() {
    let case = Case::new("lists", "items");
    let output = case.run(include_str!("../../examples/collections/searching.zm"));
    assert_eq!(
        stdout(&output),
        "6\nTrue 1 True True\n[[1, 2], [2, 9], [3, 1]] [3, 1]\nTrue 2 H\n['H', 'S', 'D']\n"
    );
    let output = case.run(
        r#"
struct Card:
    rank: i64
    suit: string
    fn __eq__(&self, other: &Card) -> bool: self.rank == other.rank

fn before(a: &[i64], b: &[i64]) -> bool: a < b

fn main():
    let a = [1, 2]
    print(a < [1, 3], a > [1], a <= a[:], a >= [1, 3], [] < a, a < [], a < [1, 2, 0])
    print(before([1], [2]), before(a, a), ["b"] > ["a", "z"], b"abc" < b"abd", [1.5] < [2.5])
    print((1, [2, 3]) < (1, [2, 4]), [[1, 2], [0]] < [[1, 2], [0, 1]], [(1, "a")] < [(1, "b")])
    let mut xs = [[3, 1], [1, 2], [1], [1][:0], [2, 9]]
    print(sorted(xs), min(xs), max(xs), sorted(xs, reverse=True))
    xs.sort()
    print(xs, sorted(["ab", "c", "dd"], key=fn(s): [len(s), 0]))
    let mut seen = [(0, 0), (1, 2), (0, 0)]
    let p = (1, 2)
    print((1, 2) in seen, p in seen, (3, 3) not in seen, seen.index(p), seen.count((0, 0)), seen.index_of((9, 9)))
    seen.remove((0, 0))
    print(seen, p)
    let boards = {"a": [[1], [2]]}
    print([2] in boards["a"], [3] in boards["a"])
    # 自己的 __eq__ 在容器里面也算数。
    let x = Card(5, "h")
    let y = Card(5, "s")
    print([copy(x)] == [copy(y)], (1, copy(x)) == (1, copy(y)), {"k": copy(x)} == {"k": copy(y)}, y in [copy(x)])
"#,
    );
    assert_eq!(
        stdout(&output),
        "True True True False True False True\nTrue False True True True\nTrue True True\n[[], [1], [1, 2], [2, 9], [3, 1]] [] [3, 1] [[3, 1], [2, 9], [1, 2], [1], []]\n[[], [1], [1, 2], [2, 9], [3, 1]] ['c', 'ab', 'dd']\nTrue True True 1 2 -1\n[(1, 2), (0, 0)] (1, 2)\nTrue False\nTrue True True True\n"
    );
    for (body, message) in [
        (
            "print([1] < [\"a\"])",
            "type mismatch: < compares two lists of the same type; the left is [i64] and the right is [string]",
        ),
        (
            "print([P(1)] < [P(2)])",
            "type mismatch: < compares lists item by item, and item [0] is P, which has no __lt__; add fn __lt__(&self, other: &P) -> bool to it",
        ),
        (
            "print({1: 2} < {1: 3})",
            "type mismatch: < compares numbers, strings, tuples and lists; structs, enums and maps only support == and !=",
        ),
        (
            "print(max([{1: 2}]))",
            "type mismatch: max needs elements with an order, but {i64: i64} has none; pass a key",
        ),
        (
            "let mut xs = [[1]]\n    xs.remove([2])",
            "zam: list.remove(x): x is not in the list",
        ),
        (
            "print([(1, 2)].index((2, 1)))",
            "zam: list.index(x): x is not in the list",
        ),
    ] {
        let source = format!("struct P:\n    x: i64\n\nfn main():\n    {body}\n");
        rejected(&case.run(&source), message, &source);
    }
}

/// 切片赋值会改长度，Zamak 不做；报错给出两种改法，不能落到“= 左边要是变量”。
#[test]
fn slices_and_strings_are_not_assigned() {
    let case = Case::new("lists", "slice-assign");
    for (body, message) in [
        ("xs[1:3] = [4]", "cannot assign to a slice; assign the items one by one, such as xs[i] = v, or build a new list, such as xs = xs[:1] + ys + xs[3:]"),
        ("xs[::2] = [4, 5]", "cannot assign to a slice"),
        ("rows[0][1:] = [4]", "cannot assign to a slice"),
        ("xs[1:] += [4]", "cannot assign to a slice"),
        ("s[0] = \"x\"", "a string cannot be changed in place; build a new one, such as s = s[:i] + \"x\" + s[i + 1:]"),
    ] {
        let source = format!(
            "fn main():\n    let mut xs = [1, 2, 3]\n    let mut rows = [[1, 2]]\n    let mut s = \"abc\"\n    {body}\n"
        );
        rejected(&case.run(&source), message, &source);
    }
    let output = case.run(
        "fn main():\n    let mut xs = [1, 2, 3, 4]\n    let ys = [7, 8, 9]\n    xs = xs[:1] + ys + xs[3:]\n    let mut s = \"abc\"\n    s = s[:1] + \"x\" + s[2:]\n    print(xs, s)\n",
    );
    assert_eq!(stdout(&output), "[1, 7, 8, 9, 4] axc\n");
}

/// `print(*xs)`、`[*a, x]`、`{*xs}`、`{**a}`；输出和 CPython 逐字核对过。
#[test]
fn a_star_unpacks_into_print_and_literals() {
    let case = Case::new("lists", "unpack");
    let output = case.run(include_str!("../../examples/collections/unpacking.zm"));
    assert_eq!(
        stdout(&output),
        "90 72 85\nscores: | 90 | 72 | 85\n10, 7, 4, 1\n#.#\n.#.\n[0, 90, 72, 85, 60, 100]\n['d', 'e', 'h', 'l', 'o', 'r', 'w']\n{'color': 'red', 'size': 'L', 'gift': 'yes'}\n{'color': 'red', 'size': 'M'}\n"
    );
    let output = case.run(
        r#"
fn main():
    let xs = [3, 1]
    let none: [i64] = []
    let sep = "/"
    print(*xs, end="!\n")
    print(1.5, True, *["a", "b"], *xs, sep=sep)
    print(*none)
    print("x", *none, "y")
    print(*"abc", *{"k": 1}, *[[1], [2]], *[("a", 1)])
    print(*enumerate(["p", "q"]), *zip([1], ["x"]), *reversed(xs))
    println(*xs, sep=", ")
    let words = ["x"]
    let w = "z"
    print([*words, w], [*xs][1:], [*range(2), 7], [*[[1]], [3]], words)
    let rows = {1: [1, 2]}
    let more = {**rows, 3: [4], 1: [9]}
    print(more, rows, len({**rows, **more}), {**{"y": 3, "z": 4}, "y": 0})
"#,
    );
    assert_eq!(
        stdout(&output),
        "3 1!\n1.5/True/a/b/3/1\n\nx y\na b c k [1] [2] ('a', 1)\n(0, 'p') (1, 'q') (1, 'x') 1 3\n3, 1\n['x', 'z'] [1] [0, 1, 7] [[1], [3]] ['x']\n{1: [9], 3: [4]} {1: [1, 2]} 2 {'y': 0, 'z': 4}\n"
    );
    for (body, message) in [
        (
            "print(f(*xs))",
            "cannot unpack a list into the arguments of f, because its length is only known at run time; pass the items one by one, such as f(xs[0], xs[1])",
        ),
        (
            "print(f(**{\"a\": 1}))",
            "cannot unpack a dict into the arguments of f; pass each one by name",
        ),
        ("print(max(*xs))", "max takes the list itself; write max(xs)"),
        (
            "ys.append(*xs)",
            "append adds one item; write extend(xs) to add every item of a list",
        ),
        (
            "for c in zip(*rows):\n        print(c)",
            "write [[row[i] for row in rows] for i in range(len(rows[0]))]",
        ),
        (
            "let a, *rest = xs",
            "let cannot take the rest of a list with *rest; write let a = xs[0] and let rest = xs[1:]",
        ),
        (
            "let t = (*xs, 3)",
            "* unpacks a list only in print(...), [...] and {...}",
        ),
        (
            "print({**{\"x\": 1}, 3})",
            "a { } literal is a dict or a set, not both",
        ),
        (
            "print([*xs, \"a\"])",
            "type mismatch: this value is string, but i64 is expected",
        ),
    ] {
        let source = format!(
            "fn f(a: i64, b: i64) -> i64: a + b\n\nfn main():\n    let xs = [1, 2]\n    let mut ys = [1]\n    let rows = [[1], [2]]\n    {body}\n"
        );
        rejected(&case.run(&source), message, &source);
    }
}
