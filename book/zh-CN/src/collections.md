# 列表、字典、集合与元组

Zamak 有三种存放多个值的方式：列表按顺序保存值，字典按键查找值，元组把固定数量、类型可以不同的值组合在一起。

## 列表

列表 `[T]` 按顺序存放任意多个 `T` 类型的值。空列表需要类型标注：

```zamak
fn main():
    let mut scores: [i64] = []
    scores.push(72)
    scores.push(95)
    scores.push(88)
    println(scores)
    println(len(scores))
    println(scores[0])
    println(scores[-1])
```

```text
[72, 95, 88]
3
72
88
```

列表字面量按第一项决定类型，和 Python 一样：`let nums = [3, 9, 4]` 是 `[i64]`，`let names = ["Ada", "Grace"]` 是 `[string]`。只有空列表需要写标注，例如 `let xs: [i64] = []`。需要不能增长的定长数组时，把长度写进类型：`let grid: [i64; 9] = [0, 0, 0, 0, 0, 0, 0, 0, 0]`。

下标从 0 开始，负数下标从末尾数起。越过列表范围的下标会让程序带着错误停下，而不是读到随机的内存：

```zamak,panics
fn main():
    let xs: [i64] = [1, 2, 3]
    println(xs[3])
```

```text
zam: 列表下标越界
```

### 修改列表

```zamak
fn main():
    let mut xs: [i64] = [5, 3, 8]
    xs[0] = 6
    xs.insert(1, 4)
    println(xs)
    let last = xs.pop()
    let first = xs.pop(0)
    println(f"{first} {last} {xs}")
    xs.extend([1, 2])
    xs.reverse()
    println(xs)
    xs.clear()
    println(len(xs))
```

```text
[6, 4, 3, 8]
6 8 [4, 3]
[2, 1, 3, 4]
0
```

| 方法 | 作用 |
| --- | --- |
| `xs.push(v)` | 在末尾添加 `v`。 |
| `xs.insert(i, v)` | 在位置 `i` 插入 `v`。 |
| `xs.pop()`、`xs.pop(i)` | 移除并返回最后一个元素，或位置 `i` 的元素。 |
| `xs.remove(x)` | 删掉第一个等于 `x` 的元素；没有时是运行时错误。 |
| `xs.extend(ys)`、`xs += ys` | 把 `ys` 的元素全部加到末尾。 |
| `xs.reverse()`、`xs.clear()`、`xs.swap(i, j)` | 就地反转、清空、交换。 |
| `xs.copy()` | 返回一份副本。改副本不影响 `xs`。 |

### 拼接与重复

`+` 把两个列表接成一个新列表，`*` 把列表重复几次，同 Python：

```zamak
fn main():
    let first = [1, 2]
    let second = [3]
    println(first + second + [4])
    println([0] * 5)
    let mut all = ["a"]
    let more = ["b", "c"]
    all += more
    println(all, more)
    let grid = [[0] * 3 for _ in range(2)]
    println(grid)
```

```text
[1, 2, 3, 4]
[0, 0, 0, 0, 0]
['a', 'b', 'c'] ['b', 'c']
[[0, 0, 0], [0, 0, 0]]
```

- 新列表的元素是自己的一份，改它不影响原来的列表。
- `all += more` 原地加长 `all`，`all.extend(more)` 也一样。元素是数字、字符串或由它们组成的元组时，`more` 照样能用；元素改得了时（结构体、列表），它们会从 `more` 里移走，要留着就写 `all += copy(more)`。
- `[[0] * 3] * 2` 会报错：在 Python 里它把同一行放进列表两次，改一行两行都变。

在列表前面写 `*`，它的各项就一个个放进另一个列表，或者一个个传给 `print`：

```zamak
fn main():
    let scores = [90, 72, 85]
    print(*scores)
    print("scores:", *scores, sep=" | ")
    print([0, *scores, 100])
```

```text
90 72 85
scores: | 90 | 72 | 85
[0, 90, 72, 85, 100]
```

其他函数的参数个数是固定的，所以 `f(*scores)` 会报错。把列表本身传进去，或者把各项一个个传。

### 查找、排序与统计

下面这些和 Python 一样：

```zamak
fn main():
    let xs: [i64] = [4, 1, 3, 1]
    println(3 in xs)
    println(xs.index(1))
    println(xs.count(1))
    println(sorted(xs))
    println(f"min {min(xs)}, max {max(xs)}, sum {sum(xs)}")
    println(xs[1:3])
    let mut names: [string] = ["Linus", "Ada", "Grace"]
    names.sort()
    println(names)
```

```text
True
1
2
[1, 1, 3, 4]
min 1, max 4, sum 9
[1, 3]
['Ada', 'Grace', 'Linus']
```

- `xs.index(x)` 是第一个等于 `x` 的元素的位置。没有时程序停下，与 Python 相同。`xs.index_of(x)` 则返回 -1。
- `xs.count(x)` 数出等于 `x` 的元素个数。
- `sorted(xs)` 返回排好序的副本，`xs.sort()` 就地排序，两者都是稳定排序。
- 元素也可以是元组、列表和结构体：`(r, c) in seen`、`[1, 2] in rows`、`sorted(rows)`。查找用 `==` 比较，排序用 `<` 比较，所以结构体自己定义的 `__eq__` 和 `__lt__` 都算数。
- 切片 `xs[a:b]` 复制列表的一部分，与 Python 相同。第三个数是步长：`xs[::2]` 隔一个取一个，`xs[::-1]` 是倒过来的副本。

要按值本身以外的东西排序，就像 Python 一样传 `key=`。`reverse=True` 让键最大的排在前面，`min` 和 `max` 也接受 `key=`：

```zamak
struct City:
    name: string
    people: i64

fn main():
    let mut cities: [City] = [
        City(name: "Lyon", people: 520000),
        City(name: "Paris", people: 2100000),
        City(name: "Nice", people: 340000),
    ]
    cities.sort(key=fn(c): c.people, reverse=True)
    for c in cities:
        println(c.name)
    let smallest = min(cities, key=fn(c): c.people)
    println(f"smallest: {smallest.name}")
    let words = ["pear", "fig", "banana"]
    println(sorted(words, key=fn(w): len(w)))
```

```text
Paris
Lyon
Nice
smallest: Nice
['fig', 'pear', 'banana']
```

- key 函数对每个元素只调用一次，返回 `i64`、`f64`、`bool`、`string`、由它们组成的元组或列表，或定义了 `__lt__` 的结构体。
- `reverse=True` 时排序仍然稳定：键相等的元素保持原来的先后。
- `min` 和 `max` 返回键最小或最大的第一个元素的副本。
- 结构体定义了 `__lt__` 才有顺序，所以这里不带 key 的 `cities.sort()` 会报错。

要按几样东西排序，就让 key 返回元组。元组逐项比较，前面的项相等时才看后面的项：

```zamak
struct City:
    name: string
    people: i64

fn main():
    let mut towns: [City] = [
        City(name: "Nice", people: 340000),
        City(name: "Lyon", people: 520000),
        City(name: "Brest", people: 340000),
    ]
    # 人口多的在前；人口一样时按名字排。
    towns.sort(key=fn(t): (-t.people, t.name))
    for t in towns:
        println(t.name)
```

```text
Lyon
Brest
Nice
```

找不到合适的键时，给 `sort_by` 一个函数，`a` 应该排在前面时返回 `True`：`towns.sort_by(fn(a, b): a.name.lower() < b.name.lower())`。

### 用一个列表做出另一个

推导式用一行写出新的列表、字典或集合。写法同 Python：先写值，再写 `for`，后面可以有 `if`；`for` 和 `if` 都可以有好几个：

```zamak
fn main():
    let words = ["tea", "coffee", "milk"]
    print([len(word) for word in words])
    print([word.upper() for word in words if len(word) > 3])
    print({word: len(word) for word in words})
    print({len(word) % 2 for word in words})
    print([(x, y) for x in range(3) for y in range(x)])
```

```text
[3, 6, 4]
['COFFEE', 'MILK']
{'tea': 3, 'coffee': 6, 'milk': 4}
{1, 0}
[(1, 0), (2, 0), (2, 1)]
```

新列表里是副本，改它不会动到原来的列表。推导式里写 `?`，遇到第一个错误就离开所在的函数。

推导式当一次调用的唯一实参时，可以省掉方括号。`any` 和 `all` 一旦知道答案就停下。`list`、`set`、`dict` 把循环会给出的值存起来：

```zamak
fn main():
    let prices = [2.5, 4.0]
    let counts = [2, 1]
    print(sum(price * count for price, count in zip(prices, counts)))
    print(any(price > 3 for price in prices))
    print(all(count > 1 for count in counts))
    print(list(enumerate("ab")))
    print(dict(zip(["pen", "cup"], prices)))
```

```text
9.0
True
False
[(0, 'a'), (1, 'b')]
{'pen': 2.5, 'cup': 4.0}
```

### 在循环里修改元素

`for x in &mut xs` 让循环可以修改每个元素。给 `x` 赋值就是写回元素：

```zamak
fn main():
    let mut prices: [f64] = [10, 20, 30]
    for p in &mut prices:
        p = p * 0.9
    println(prices)
```

```text
[9.0, 18.0, 27.0]
```

### 列表的列表

元素也可以是列表或字典。`grid[i][j]` 读写内层的元素：

```zamak
fn main():
    let mut grid: [[i64]] = [[0, 0, 0], [0, 0, 0]]
    grid[1][2] = 7
    grid[0].push(1)
    println(len(grid[0]))
    println(7 in grid[1])
    for row in grid:
        println(row)
```

```text
4
True
[0, 0, 0, 1]
[0, 0, 7]
```

和 Python 一样，`len(grid[0])`、`sum(grid[1])`、`7 in grid[1]` 直接读内层的列表。`let row = grid[0]` 给这一行起个名字，不复制；用着 `row` 的时候 `grid` 不能改。想要一份自己能改的，写 `let mut row = copy(grid[0])`。

下标和字段可以一直接下去，数据有几层就写几层：

```zamak
struct Shelf:
    name: string
    books: [string]

fn main():
    let mut shelves = [Shelf("maths", ["Elements", "Conics"])]
    shelves[0].books[1] = "Optics"
    shelves[0].books.append("Data")
    print(shelves[0].books[1], shelves[0].books[1][0])

    let mut cube = [[[1, 2], [3]], [[4]]]
    cube[0][0][1] += 40
    print(cube[0][0], len(cube[0]))
```

```text
Optics O
[1, 42] 2
```

## 字典

字典 `{K: V}` 按键保存值。键可以是字符串、数字、布尔值，或者它们组成的元组，字典会记住键插入的顺序：

```zamak
fn main():
    let mut ages = {"Ada": 36, "Grace": 85}
    ages["Linus"] = 21
    ages["Ada"] = 37
    println(ages)
    println(ages["Grace"])
    println(ages.get("Guido", 0))
    println("Ada" in ages)
    println(ages.remove("Grace"))
    println(ages.keys())
    println(len(ages))
```

```text
{'Ada': 37, 'Grace': 85, 'Linus': 21}
85
0
True
True
['Ada', 'Linus']
2
```

- `m[k] = v` 插入或替换。
- `m[k]` 读取，键不存在时程序会停下。`m.get(k, default)` 在键不存在时给出 `default`。`m.get(k)` 在键不存在时给出 `None`，所以它的类型是 `Option`。
- `k in m` 和 `m.contains(k)` 判断键是否存在。
- `del m[k]` 删掉一个键。`m.pop(k)` 删掉它并返回它的值；`m.pop(k, default)` 在键不存在时给出 `default`。`m.popitem()` 取走最后一对。`m.remove(k)` 返回是否删掉了一个键。
- `m.keys()`、`m.values()`、`m.items()` 按插入顺序返回列表。`for v in m.values()` 和 `for k, v in m.items()` 直接走字典本身，不会建列表。
- `a | b` 和 `{**a, **b, "k": 1}` 用别的字典拼出一个新字典，键重复时后面的值算数。`a |= b` 和 `a.update(b)` 直接改 `a`。

用 `for k in m` 遍历键，用 `for k, v in m.items()` 同时遍历键和值。要就地修改值，写 `for k, v in &mut m`。

### 计数

计数是字典最常见的用途。Zamak 会把这个惯用写法编译成一次查找：

```zamak
fn main():
    let mut counts: {string: i64} = {}
    for ch in "mississippi":
        counts[ch] = counts.get(ch, 0) + 1
    println(counts)
```

```text
{'m': 1, 'i': 4, 's': 4, 'p': 2}
```

### 分组

字典的值可以是列表。`m.setdefault(k, [])` 给出 `k` 下面的列表，键不存在时先存一个空的进去：

```zamak
fn main():
    let mut by_letter: {string: [string]} = {}
    for w in ["apple", "avocado", "banana", "cherry"]:
        by_letter.setdefault(w[0], []).append(w)
    print(by_letter)
    print(by_letter.get("a", []), len(by_letter.get("z", [])))
    for w in by_letter.get("b", []):
        print(w)
```

```text
{'a': ['apple', 'avocado'], 'b': ['banana'], 'c': ['cherry']}
['apple', 'avocado'] 0
banana
```

`m.get(k, [])` 给出的是字典里的那个列表，不复制，可以读、可以遍历。它不会把默认值存进去，所以往它的结果里加东西会报错，报错里写着该用的 `setdefault`。想要自己的一份，写 `let mut row = copy(m.get(k, []))`。

### 用元组当键

元组把几个值合成一个键，比如行号和列号。`board[1, 2]` 就是 `board[(1, 2)]`，同 Python：

```zamak
fn main():
    let mut board: {(i64, i64): string} = {}
    board[(0, 0)] = "x"
    board[1, 2] = "o"
    println(board)
    println((1, 2) in board, (2, 1) in board)

    for r, c in board:
        println(r, c)

    for (r, c), mark in board.items():
        println(mark, "at row", r)
```

```text
{(0, 0): 'x', (1, 2): 'o'}
True False
0 0
1 2
x at row 0
o at row 1
```

循环写一个变量，每次得到一个键；写两个变量，得到键里的两个值。列表和结构体能改，所以不能当键，改用它们的值组成的元组，例如 `(p.x, p.y)`。

## 集合

集合保存不重复的值，判断“在不在里面”很快。字典能用什么当键，集合里就能放什么。字面量写 `{1, 2, 3}`，类型写 `{i64}`、`{string}` 或 `{(i64, i64)}`：

```zamak
fn main():
    let mut seen = {"apple", "kiwi"}
    seen.add("apple")
    seen.add("plum")
    println(len(seen))
    println("kiwi" in seen)
    println(sorted(seen))
    let fruit = {"kiwi", "mango"}
    println(sorted(seen & fruit), sorted(seen | fruit))
    let empty: {i64} = {}
    println(empty)
```

```text
3
True
['apple', 'kiwi', 'plum']
['kiwi'] ['apple', 'kiwi', 'mango', 'plum']
set()
```

- `s.add(x)` 加入一个值，`s.update(xs)` 加入几个。`s.discard(x)` 删掉一个值，不在里面就什么也不做；`s.remove(x)` 也是删掉，但不在里面时程序会停下。`s.pop()` 取走一个值。
- `x in s`、`len(s)`、`for x in s` 与字典的键一样用。集合没有下标，也没有顺序，要有序就用 `sorted(s)`。
- `a | b`、`a & b`、`a - b`、`a ^ b` 得到新集合：至少在一个里的、两个都有的、只在 `a` 里的、恰好在一个里的。`|=`、`&=`、`-=`、`^=` 直接改 `a`。`a <= b` 判断子集。
- 方法 `union`、`intersection`、`difference`、`symmetric_difference`、`issubset`、`issuperset`、`isdisjoint` 做同样的事，参数还可以是列表和字符串：`seen.union(["fig"])`。
- `d.keys() & e.keys()` 比较两个字典的键。
- 空集合要写类型标注：`let s: {i64} = {}`。

## 元组

元组把固定数量的值组合在一起。类型写作 `(i64, string)`，用下标读取各项，同 Python：

```zamak
fn min_max(xs: &[i64]) -> (i64, i64):
    (min(xs), max(xs))

fn main():
    let pair = (3, "three")
    println(pair[0])
    println(pair[-1])
    let (low, high) = min_max([4, 9, 1])
    println(f"{low}..{high}")
    let mut scores: [(string, i64)] = []
    scores.push(("Ada", 90))
    println(scores)
```

```text
3
three
1..9
[('Ada', 90)]
```

下标要直接写数字，因为每一项的类型可以不同。`pair.0` 是 `pair[0]` 的另一种写法。元组不能修改，也不能切片，需要这些时用列表。

同一种类型的元组可以用 `==`、`<`、`<=`、`>`、`>=` 逐项比较，规则同 Python：第一处不同的项决定结果。元组列表不用 key 也能排序。列表的比较规则相同，一个是另一个的开头时，短的在前：

```zamak
fn main():
    println((1, "b") < (1, "c"), [1, 2] < [1, 2, 0])
    let scores = [(2, "bo"), (3, "al"), (2, "ann")]
    println(sorted(scores))
    println(max(scores))
```

```text
True True
[(2, 'ann'), (2, 'bo'), (3, 'al')]
(3, 'al')
```

- 每一项都要有顺序：`i64`、`f64`、`bool`、`string`、另一个元组或列表，或定义了相应运算符方法的结构体（`<` 对应 `__lt__`）。否则会报错并指出是哪一项，例如 `.1 这一项是 {i64: i64}，没有顺序`。
- NaN 与自己不相等，所以比较停在这一项：`(nan, 1) < (nan, 2)` 是 `False`。Python 里两个不同的 NaN 也是这个结果。

元组适合临时组合几个值，例如多个返回值。这组值有自己的含义时，用结构体给它起个名字。

## 小结

- 集合 `{1, 2, 3}` 保存不重复的值，类型写 `{i64}`。
- `[T]` 是可增长的列表。下标从 0 开始，负数从末尾数，越界会让程序停下。
- `{K: V}` 是字典，保持插入顺序。键是字符串、数字、布尔值，或者它们组成的元组。
- `(A, B)` 是元组，用 `let (a, b) = ...` 拆开。元组逐项比较，所以 `key=fn(p): (p.age, p.name)` 先按年龄、再按名字排序。
- `for x in &mut xs` 就地修改元素。
