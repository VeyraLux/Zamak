# Lists, maps, sets, and tuples

Zamak has three ways to hold several values: lists keep values in order, maps look values up by key, and tuples group a fixed number of values that can have different types.

## Lists

A list `[T]` holds any number of values of type `T`, in order. An empty list needs a type annotation:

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

A list literal gets its type from its first item, as in Python: `let nums = [3, 9, 4]` is a `[i64]`, and `let names = ["Ada", "Grace"]` is a `[string]`. Only an empty list needs an annotation, such as `let xs: [i64] = []`. For a fixed-size array that can't grow, write the length in the type: `let grid: [i64; 9] = [0, 0, 0, 0, 0, 0, 0, 0, 0]`.

Indexes start at 0, and a negative index counts from the end. An index outside the list stops the program with an error instead of reading random memory:

```zamak,panics
fn main():
    let xs: [i64] = [1, 2, 3]
    println(xs[3])
```

```text
zam: list index out of bounds
```

### Change a list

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

| Method | What it does |
| --- | --- |
| `xs.push(v)` | Adds `v` at the end. |
| `xs.insert(i, v)` | Inserts `v` at position `i`. |
| `xs.pop()`, `xs.pop(i)` | Removes and returns the last element, or the element at `i`. |
| `xs.remove(x)` | Removes the first element equal to `x`. It's an error if there's none. |
| `xs.extend(ys)`, `xs += ys` | Adds all of `ys` at the end. |
| `xs.reverse()`, `xs.clear()`, `xs.swap(i, j)` | Reverse, empty, and swap in place. |
| `xs.copy()` | Returns a copy. Changing the copy leaves `xs` as it was. |

### Join and repeat

`+` joins two lists into a new one, and `*` repeats a list, as in Python:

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

- The new list has its own elements. Changing one leaves the original lists as they were.
- `all += more` makes `all` longer in place, and so does `all.extend(more)`. When the elements are numbers, strings, or tuples of them, you can keep using `more`. Elements that can change, such as structs and lists, move out of `more`; to keep it, write `all += copy(more)`.
- `[[0] * 3] * 2` is an error. In Python it puts the same row in the list twice, so changing one row changes both.

`*` in front of a list puts its items, one by one, into another list or into `print`:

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

Other functions take a fixed number of arguments, so `f(*scores)` is an error. Pass the list itself, or pass the items one by one.

### Search, sort, and summarize

These work as in Python:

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

- `xs.index(x)` is the position of the first element equal to `x`. When there's none, the program stops, as in Python. `xs.index_of(x)` returns -1 instead.
- `xs.count(x)` counts the elements equal to `x`.
- `sorted(xs)` returns a sorted copy, and `xs.sort()` sorts in place. Both are stable.
- The elements can be tuples, lists, and structs too: `(r, c) in seen`, `[1, 2] in rows`, and `sorted(rows)`. Searching compares with `==` and sorting with `<`, so a struct's own `__eq__` and `__lt__` count.
- A slice `xs[a:b]` copies part of the list, as in Python. A third number is the step: `xs[::2]` takes every other element, and `xs[::-1]` is a reversed copy.

To sort by something other than the value itself, pass `key=`, as in Python. `reverse=True` puts the largest key first, and `min` and `max` take `key=` too:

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

- The key function runs once for each element. It returns an `i64`, `f64`, `bool`, `string`, a tuple or list of these, or a struct that defines `__lt__`.
- Sorting stays stable with `reverse=True`: elements with equal keys keep their order.
- `min` and `max` return a copy of the first element with the smallest or largest key.
- A struct has no order until it defines `__lt__`, so `cities.sort()` without a key is an error here.

To sort by several things, return a tuple from the key. Tuples compare item by item, so the second item only matters when the first ones are equal:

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
    # Most people first; towns of the same size by name.
    towns.sort(key=fn(t): (-t.people, t.name))
    for t in towns:
        println(t.name)
```

```text
Lyon
Brest
Nice
```

When no key fits, give `sort_by` a function that returns `True` when `a` goes first: `towns.sort_by(fn(a, b): a.name.lower() < b.name.lower())`.

### Build a list from another one

A comprehension builds a list, map, or set in one line. It reads as in Python: the value first, then `for`, then an optional `if`. It can have several `for` and `if` parts:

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

The new list holds copies, so changing it doesn't change the old one. A `?` in a comprehension leaves the function at the first error.

A comprehension can also be the only argument of a call, without the brackets. `any` and `all` stop as soon as the answer is known. `list`, `set`, and `dict` store what a loop would give:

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

### Change elements in a loop

`for x in &mut xs` lets the loop change each element. Assigning to `x` writes the element:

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

### Lists of lists

Elements can be lists or maps too. `grid[i][j]` reads and writes an inner element:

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

As in Python, `len(grid[0])`, `sum(grid[1])`, and `7 in grid[1]` read an inner list where it is. `let row = grid[0]` gives the row a name without copying it, and `grid` can't change while `row` is in use. For a row of your own that you can change, write `let mut row = copy(grid[0])`.

Indexes and fields can follow each other as far as the data goes:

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

## Maps

A map `{K: V}` stores values by key. A key is a string, a number, a boolean, or a tuple of them, and maps remember the order in which keys were inserted:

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

- `m[k] = v` inserts or replaces.
- `m[k]` reads, and stops the program if the key is missing. `m.get(k, default)` gives `default` instead. `m.get(k)` gives `None` for a missing key, so its type is `Option`.
- `k in m` and `m.contains(k)` test for a key.
- `del m[k]` removes a key. `m.pop(k)` removes it and returns its value; `m.pop(k, default)` gives `default` when the key is missing. `m.popitem()` takes the last pair. `m.remove(k)` returns whether it removed a key.
- `m.keys()`, `m.values()`, and `m.items()` return lists in insertion order. `for v in m.values()` and `for k, v in m.items()` walk the map itself and don't build a list.
- `a | b` and `{**a, **b, "k": 1}` make a new map from others. Where a key repeats, the last value counts. `a |= b` and `a.update(b)` change `a`.

Loop over keys with `for k in m`, or over keys and values with `for k, v in m.items()`. To change the values in place, write `for k, v in &mut m`.

### Count things

Counting is the most common use of a map. Zamak compiles this idiom into a single lookup:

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

### Group values

A map's values can be lists. `m.setdefault(k, [])` gives the list under `k`, and stores an empty one first if the key is missing:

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

`m.get(k, [])` gives the list inside the map without copying it, so you can read it and loop over it. It doesn't store the default, so adding to its result is an error that shows the `setdefault` to write. For a list of your own, write `let mut row = copy(m.get(k, []))`.

### Use tuples as keys

A tuple makes a key out of several values, such as a row and a column. `board[1, 2]` is short for `board[(1, 2)]`, as in Python:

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

With one loop variable you get each key, and with two you get the parts of each key. A list or a struct can't be a key, because it can change; use a tuple of its values, such as `(p.x, p.y)`.

## Sets

A set holds values without duplicates, and checking whether a value is in it is fast. It holds the same types that a map takes as keys. Write a literal as `{1, 2, 3}` and the type as `{i64}`, `{string}`, or `{(i64, i64)}`:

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

- `s.add(x)` adds a value, and `s.update(xs)` adds several. `s.discard(x)` removes a value if it's there. `s.remove(x)` also removes it, and stops the program if it isn't there. `s.pop()` takes one value out.
- `x in s`, `len(s)`, and `for x in s` work as they do for map keys. A set has no indexes and no order; use `sorted(s)` when you need one.
- `a | b`, `a & b`, `a - b`, and `a ^ b` return new sets: the values in either, in both, only in `a`, and in exactly one. `|=`, `&=`, `-=`, and `^=` change `a`. `a <= b` tests for a subset.
- The methods `union`, `intersection`, `difference`, `symmetric_difference`, `issubset`, `issuperset`, and `isdisjoint` do the same, and also take lists and strings: `seen.union(["fig"])`.
- `d.keys() & e.keys()` compares the keys of two maps.
- An empty set needs a type annotation: `let s: {i64} = {}`.

## Tuples

A tuple groups a fixed number of values. Write its type as `(i64, string)` and read items with an index, as in Python:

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

The index has to be a plain number, because each item can have its own type. `pair.0` is another way to write `pair[0]`. A tuple can't be changed or sliced; use a list for that.

Tuples of the same type compare with `==`, `<`, `<=`, `>`, and `>=` item by item, as in Python: the first item that differs decides, and a list of tuples sorts without a key. Lists compare the same way, and when one is the start of the other, the shorter one comes first:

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

- Each item has to have an order: an `i64`, `f64`, `bool`, `string`, another tuple or list, or a struct that defines the operator, such as `__lt__` for `<`. Otherwise it's an error that names the item, such as `item .1 is {i64: i64}, which has no order`.
- A NaN item isn't equal to itself, so the comparison stops there: `(nan, 1) < (nan, 2)` is `False`. Python gives the same answer for two different NaN values.

Use a tuple for a short-lived group, such as several return values. When the group has a meaning of its own, give it a name with a struct.

## Summary

- A set `{1, 2, 3}` holds values without duplicates; its type is `{i64}`.
- `[T]` is a growable list. Indexes start at 0, negative indexes count from the end, and out-of-range indexes stop the program.
- `{K: V}` is a map that keeps insertion order. Its keys are strings, numbers, booleans, or tuples of them.
- `(A, B)` is a tuple; unpack it with `let (a, b) = ...`. Tuples compare item by item, so `key=fn(p): (p.age, p.name)` sorts by age, then name.
- `for x in &mut xs` changes elements in place.
