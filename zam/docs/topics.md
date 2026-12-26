# Zamak topics

`zam docs TOPIC` and the MCP `docs` tool print one section of this file. The comment under a heading lists the other words that find the section, and the standard modules whose signatures follow it.

## syntax

<!-- keys: comment, comments, indentation, indent, block, semicolon, colon, brace, braces, pass, newline, line continuation, docstring, docstrings, tabs, 注释, 缩进, 语法 -->
Blocks, comments, and line breaks work as in Python.

- A line that ends with `:` opens a block, indented 4 spaces. One statement can follow the `:` on the same line. An empty block is `pass`.
- Comments start with `#`. There are no block comments, and `//` is floor division.
- One statement per line, without semicolons. Inside `()`, `[]`, and `{}`, line breaks and indentation don't matter.
- A string on the first line of a function, struct, enum, or file is a docstring.
- `True`, `False`, and `None` are Python's; `true` and `false` work too.

```zamak
struct Config:
    """Settings for one run."""
    names: [string]  # in order

fn main():
    let config = Config([
        "a",
        "b",
    ])
    if len(config.names) == 2: print("two")
    else: pass
```

```text
two
```

## variables

<!-- keys: let, mut, let mut, const, constant, assign, assignment, declare, global, nonlocal, scope, shadowing, swap, annotation, types, type names, del, 变量, 常量, 赋值 -->
Declare names with `let`, `let mut`, and `const`.

- `let x = 1` never changes. `let mut x = 1` can be assigned again. Both take a type: `let mut x: f64 = 1`.
- A name is declared once per function, also across `if` and loop blocks. Assign to a `let mut` name instead of declaring it again.
- Parameters and loop variables can be assigned without `mut`: `s = s.strip()`. The caller's value doesn't change.
- Several at once: `a, b = b, a + b`, `xs[i], xs[j] = xs[j], xs[i]`, `let q, r = divmod(17, 5)`. `a = b = 0` is an error.
- The top level holds only `const NAME = value`, `fn`, `struct`, `enum`, `interface`, `extern`, and `use`. A `const` is a number, string, bool, or an expression of earlier constants. For state that changes, use a struct and pass `&mut state`.
- Types: `i64`, `f64`, `bool`, `string`, `bytes`, `[T]`, `{K: V}`, `{K}`, `(A, B)`, `T | None`, `fn(A) -> R`, and your structs, enums, and interfaces.

```zamak
const LIMIT = 3
const NAME = "zamak"

fn main():
    let mut a = 0
    let mut b = 1
    for _ in range(LIMIT):
        a, b = b, a + b
    let first, last = (NAME[0], NAME[-1])
    print(a, b, first, last)
```

```text
2 3 z k
```

## numbers

<!-- keys: int, float, i64, f64, integer, number, arithmetic, operators, divide, division, floor division, modulo, remainder, power, bitwise, shift, xor, hex, binary, octal, round, overflow, wrapping, nan, inf, infinity, convert, cast, decimal, u8, i32, unsigned, string to int, parse int, int to string, number to string, 数字, 整数, 小数, 溢出, 除法 -->
Integers are `i64` and floats are `f64`. Operators and printing match Python.

- `/` always gives an `f64`; `//` rounds down; `%` takes the sign of the divisor; `**` is a power. Bitwise: `& | ^ ~ << >>`, with shift counts from 0 to 63.
- Integer overflow, division by zero, and a power without a result stop the program. `f64` `+ - * /` can give `inf`.
- An `i64` is accepted where an `f64` is expected, and mixing them gives an `f64`: `x * 2`, `n < 2.5`. The other way needs a conversion: `int(x)` truncates.
- `int(text)?` and `float(text)?` parse text and can fail. `str(n)` makes text. `int("ff", 16)?` reads other bases, and `hex(n)`, `bin(n)`, `oct(n)` write them.
- `round(x)` gives an `i64`, and `round(x, 2)` an `f64`; halves go to the even neighbor. For text with fixed decimals, use `f"{x:.2f}"`.
- Literals: `1_000`, `0xFF`, `0b101`, `1.5`, `2e-3`. A float needs a digit on both sides of the point.
- For money, use `i64` cents. For integers beyond 64 bits, see `bigint`. For `sqrt` and the rest, see `math`.
- `@wrapping` on the line before a top-level `fn` makes integer `+ - *` wrap around in that function, for hashes and random generators.

```zamak
@wrapping
fn mix(h: i64) -> i64: h * 6364136223846793005 + 1442695040888963407

fn main() -> !string:
    print(7 / 2, -7 // 2, -7 % 2, 2 ** 10, 6 & 3, 1 << 4)
    print(int(3.9), float(2), round(2.5), round(3.14159, 2))
    print(int("0x1f", 16)?, hex(255), int(" 42 ")? + 1)
    print(mix(mix(1)) != 0)
```

```text
3.5 -4 1 1024 2 16
3 2.0 2 3.14
31 0xff 43
True
```

## strings

<!-- keys: str, string, text, substring, char, character, split, join, strip, trim, replace, find, upper, lower, startswith, endswith, contains, slice, index, reverse string, unicode, ord, chr, isdigit, partition, pad, zfill, stringbuilder, concat, 字符串, 分割, 拼接 -->
A `string` has Python's methods, indexes, and slices, and positions count characters.

- Cut and join: `split(sep)`, `split()`, `split(sep, 1)`, `rsplit`, `splitlines`, `partition`, `rpartition`, `sep.join(items)`, `strip`, `lstrip`, `rstrip` (all three also take characters), `replace(a, b)`.
- Search: `x in s`, `find`, `rfind`, `index`, `rindex`, `count`, `startswith`, `endswith` (a string or a tuple).
- Test: `isdigit`, `isalpha`, `isalnum`, `isspace`, `isidentifier`, `isupper`, `islower`.
- Change: `upper`, `lower`, `title`, `capitalize`, `swapcase` (ASCII letters only), `ljust`, `rjust`, `center`, `zfill`, `expandtabs`.
- `s[0]`, `s[-1]`, `s[1:4]`, `s[::-1]` give strings. `for ch in s` gives one-character strings. `ord(ch)` and `chr(n)` convert code points.
- `+` joins strings, `"-" * 20` repeats, and `s += "x"` appends to a `let mut` string in place, so building text in a loop is fast. A number needs an f-string or `str(n)`.
- Literals: `"a"`, `'a'`, `"""many lines"""`, raw `r"\d+"`, `f"{x}"`. Escapes: `\n`, `\t`, `\r`, `\0`, `\\`, `\"`, `\x41`, `\u4e2d`, `\U0001F600`.
- `len(s)` counts characters, and `s.byte_len()` UTF-8 bytes. `s.encode()` gives `bytes`. `string.digits`, `string.ascii_letters`, `string.ascii_lowercase`, and `string.punctuation` are constants.
- Assigning, passing, or storing a string leaves the original usable.

```zamak
fn main():
    let line = "  name = Ada Lovelace  "
    let key, _, value = line.strip().partition("=")
    print(key.strip(), "|", value.strip().upper())
    let words = value.split()
    print(words, "-".join(words), words[0][:2], "Love" in value)
    let mut out = ""
    for ch in "abc":
        out += chr(ord(ch) + 1)
    print(out, out[::-1], len("你好"), "7".zfill(3), "a,b,,c".split(","))
```

```text
name | ADA LOVELACE
['Ada', 'Lovelace'] Ada-Lovelace Ad True
bcd dcb 2 007 ['a', 'b', '', 'c']
```

## formatting

<!-- keys: print, println, f-string, fstring, format, string interpolation, sep, end, flush, width, precision, align, padding, thousands separator, percent, repr, printf, 格式化, 打印, 输出 -->
`print` and f-strings show values as Python does, with Python's format specifiers.

- `print(a, b, sep=", ", end="", flush=True)` works as in Python. `println` is the same without `end=`. Standard error: `io.eprintln(text)`.
- Lists, dicts, sets, tuples, and structs print as in Python: `[1, 2]`, `{'a': 1}`, `Point(x=1, y=2)`. A struct with `fn __str__(&self) -> string` prints what that returns.
- `f"{x}"` takes any expression. Only strings with the `f` prefix interpolate. `{{` is a literal brace.
- Specifiers: `{x:.2f}`, `{n:,}`, `{x:.1%}`, `{n:05}`, `{n:#x}`, `{n:08b}`, `{s:<10}`, `{s:>10}`, `{s:^10}`, `{s:*^10}`, and a width from a variable, `{s:>{w}}`. `f`, `e`, `g`, and `%` need an `f64`: write `{float(n):.2f}` for an `i64`.

```zamak
fn main():
    let name = "Ada"
    let ratio = 2 / 3
    print(f"[{name:<5}] [{name:>5}] [{name:^5}] [{7:03}]")
    print(f"{ratio:.3f} {ratio:.1%} {1234567:,} {1234.5:,.2f} {255:#x}")
    print("a", 1, [True, False], sep=", ", end="!\n")
```

```text
[Ada  ] [  Ada] [ Ada ] [007]
0.667 66.7% 1,234,567 1,234.50 0xff
a, 1, [True, False]!
```

## bytes

<!-- modules: bytes; keys: byte, bytearray, binary, encode, decode, utf-8, struct.pack, buffer, 字节, 二进制 -->
`bytes` holds raw bytes and can be changed in place, like Python's `bytearray`.

- Make one: `b"GIF\x89"`, `text.encode()`, `bytes.zeros(n)`, `bytes.from_hex("de ad")?`, `fs.read_bytes(p)?`.
- `data[i]` is an `i64` from 0 to 255. `data[i] = v`, `data.append(v)`, `data.extend(more)`, slices, `len`, `in`, and `for b in data` work as on lists.
- `data.decode()?` gives a string and fails on invalid UTF-8. `data.hex()` gives hexadecimal text.
- Parameters are `&bytes` or `&mut bytes`.

```zamak
fn main() -> !string:
    let mut data = "hi".encode()
    data.append(33)
    data[0] = ord("H")
    print(data, len(data), data[1], data.hex(), data.decode()?)
```

```text
b'Hi!' 3 105 486921 Hi!
```

## lists

<!-- keys: list, array, vector, append, push, pop, insert, remove, extend, slice, index, reverse, 2d list, matrix, grid, nested list, unpack, spread, star, deque, stack, concat, repeat, len, 列表, 数组, 二维 -->
A list `[T]` has Python's methods, indexes, and slices. It has one owner.

- `let mut xs: [i64] = []` needs its type; `let xs = [1, 2]` doesn't.
- Change: `append`, `extend(ys)` or `+=`, `insert(i, v)`, `pop()`, `pop(i)`, `remove(x)`, `clear`, `reverse`, `del xs[i]`, `xs.swap(i, j)`.
- Ask: `len(xs)`, `x in xs`, `index(x)`, `xs.index_of(x)` (-1 when absent), `count(x)`, `min(xs)`, `max(xs)`, `sum(xs)`.
- `xs[-1]`, `xs[1:3]`, `xs[::-1]` as in Python; a slice is a new list and can't be assigned to. An index out of range stops the program.
- `xs + ys` and `[0] * n` make new lists. A grid is `[[0] * w for _ in range(h)]`, then `grid[r][c] += 1`.
- `[*xs, y]` and `print(*xs)` unpack. For `a, *rest = xs`, write `xs[0]` and `xs[1:]`.
- `let row = grid[i]` and `let p = people[i]` borrow the element until the end of the block. To own it, write `copy(grid[i])`; to take it out, `people.pop(i)`.
- `ys = xs`, `ys.append(xs)`, and `S(xs)` move `xs`. Write `copy(xs)` to keep using it.
- A list that takes both ends, like `deque`: `append` and `pop(0)`; `pop(0)` moves every item, so for a long queue keep a `head` index instead.

```zamak
struct Task:
    name: string
    done: bool = False

fn main():
    let mut tasks = [Task("a"), Task("b"), Task("c")]
    tasks[1].done = True
    let last = tasks.pop()
    tasks.insert(0, last)
    print([t.name for t in tasks if not t.done])
    let mut grid = [[0] * 3 for _ in range(2)]
    grid[1][2] += 5
    print(grid, [sum(row) for row in grid], [0, *grid[1]][1:])
```

```text
['c', 'a']
[[0, 0, 0], [0, 0, 5]] [0, 5] [0, 0, 5]
```

## sorting

<!-- keys: sort, sorted, order by, key, reverse, min, max, largest, smallest, top n, heapq, compare, cmp_to_key, heap, priority queue, bisect, 排序, 最大, 最小 -->
`sorted`, `sort`, `min`, and `max` take `key=` as in Python, and sorting is stable.

- `sorted(xs)` gives a new list; `xs.sort()` sorts in place. Both take `key=` and `reverse=True`.
- `key` is a `fn` or a name: `key=fn(p): p.age`, `key=len`, `key=str.lower`, `key=counts.get`.
- For several criteria, return a tuple: `key=fn(p): (-p.age, p.name)`.
- `min(xs)` and `max(xs)` stop the program when `xs` is empty. `max(xs, default=0)` and `max(xs, default=None)` don't.
- Structs need a `key`, or `fn __lt__(&self, other: &T) -> bool`. For a comparison function, use `xs.sort_by(fn(a, b): a.x < b.x)`.

```zamak
struct Person:
    name: string
    age: i64

fn main():
    let mut people = [Person("Bo", 30), Person("Al", 25), Person("Cy", 30)]
    people.sort(key=fn(p): (-p.age, p.name))
    print([p.name for p in people])
    print(max(people, key=fn(p): len(p.name)).name, max([3, 9, 4]))
    let counts = {"x": 2, "y": 5}
    print(sorted(counts, key=counts.get, reverse=True), sorted(counts.items(), key=fn(kv): kv[1])[:1])
```

```text
['Bo', 'Cy', 'Al']
Bo 9
['y', 'x'] [('x', 2)]
```

## dicts

<!-- keys: dict, map, hashmap, dictionary, key, keys, values, items, get, setdefault, defaultdict, counter, count words, group by, ordereddict, lookup table, pop key, delete key, 字典, 映射, 计数, 分组 -->
A dict `{K: V}` keeps insertion order and has Python's methods.

- `let mut m: {string: i64} = {}` needs its type; `{"a": 1}` doesn't. Keys are numbers, bools, strings, or tuples of them.
- `m[k]` stops the program when `k` is missing. `m.get(k, 0)` gives the default, and `m.get(k)` a `V | None`.
- `m[k] = v`, `m[k] += 1`, `k in m`, `len(m)`, `del m[k]`, `m.pop(k)`, `m.pop(k, 0)`, `m.popitem()`, `m.setdefault(k, v)`, `m.update(other)`, `a | b`, `m.copy()`, `m.clear()`, `dict.fromkeys(keys, 0)`.
- `for k in m`, `for k, v in m.items()`, `m.keys()`, `m.values()`. Don't add or remove keys while looping over `m`; loop over `list(m)`.
- Count: `counts[w] = counts.get(w, 0) + 1`. Group: `groups.setdefault(k, []).append(x)`.
- `m.get(k, [])` borrows a list inside the map, for reading. To change it, use `m[k].append(x)` or `setdefault`.
- Tuple keys: `grid[(r, c)]`, `(r, c) in grid`, `for (r, c), v in grid.items()`.

```zamak
fn main():
    let mut counts: {string: i64} = {}
    let mut groups: {i64: [string]} = {}
    for word in "the cat and the dog".split():
        counts[word] = counts.get(word, 0) + 1
        groups.setdefault(len(word), []).append(word)
    print(counts, groups)
    for word, n in counts.items():
        if n > 1: print(word, n)
    if "cat" in counts: del counts["cat"]
    print(list(counts), counts.get("cat"), sum(counts.values()))
```

```text
{'the': 2, 'cat': 1, 'and': 1, 'dog': 1} {3: ['the', 'cat', 'and', 'the', 'dog']}
the 2
['the', 'and', 'dog'] None 4
```

## sets

<!-- keys: set, hashset, unique, distinct, dedupe, duplicates, remove duplicates, union, intersection, difference, membership, seen, frozenset, 集合, 去重 -->
A set `{T}` has Python's methods and operators.

- `let mut s: {i64} = {}` is an empty set, and `set(xs)` makes one from a list. Items are what a dict key can be.
- `add`, `discard`, `remove`, `update`, `pop`, `clear`, `x in s`, `len(s)`, `a | b`, `a & b`, `a - b`, `a ^ b`, `a <= b`. The methods `union`, `intersection`, `difference`, `symmetric_difference`, `issubset`, `issuperset`, and `isdisjoint` also take lists.
- A set has no order: use `sorted(s)` for output that must be stable.

```zamak
fn main():
    let mut seen: {(i64, i64)} = {}
    for p in [(0, 1), (2, 3), (0, 1)]:
        if p in seen: print("again", p)
        seen.add(p)
    let a = set([1, 2, 3])
    let b = {2, 3, 4}
    print(len(seen), sorted(a & b), sorted(a - b), {x % 2 for x in a} == {0, 1})
```

```text
again (0, 1)
2 [2, 3] [1] True
```

## tuples

<!-- keys: tuple, unpack, destructure, multiple return values, return two values, pair, namedtuple, 元组, 多个返回值 -->
A tuple groups values of different types: `(i64, string)`.

- `t[0]` and `t[-1]` read an item, and the index must be a plain number. A tuple can't be changed or sliced.
- Unpack with `let a, b = t`, `for a, b in pairs`, and `for i, (a, b) in enumerate(pairs)`. `_` skips an item.
- Tuples compare item by item, work as dict keys and set items, and print as in Python.
- For more than two or three items, declare a struct.

```zamak
fn bounds(xs: &[i64]) -> (i64, i64): (min(xs), max(xs))

fn main():
    let low, high = bounds([3, 1, 2])
    let pairs = [("b", 2), ("a", 2), ("c", 1)]
    print(low, high, sorted(pairs)[0], (1, "x") < (1, "y"))
    for i, (name, n) in enumerate(pairs, 1):
        print(i, name * n)
```

```text
1 3 ('a', 2) True
1 bb
2 aa
3 c
```

## loops

<!-- keys: for, while, range, enumerate, zip, reversed, break, continue, for else, iterate, iteration, loop, modify while iterating, generator, yield, iterator, 循环, 遍历 -->
`for` and `while` work as in Python, with `break`, `continue`, and `else`.

- `for i in range(a, b, step)`, `for x in xs`, `for i, x in enumerate(xs, 1)`, `for a, b in zip(xs, ys)`, `for x in reversed(xs)`, `for ch in text`, `for k, v in m.items()`, `for line in text.splitlines()`.
- `x` is a read-only borrow of the element. To change elements, write `xs[i] = ...` or loop over `&mut xs`, where assigning `x` writes the element.
- Adding or removing elements while looping over the same list or dict is an error (ZM421). Loop over a copy, `for x in list(xs)`, or build a new list.
- There are no generators: append to a list and return it, or take a `fn` parameter and call it with each value.

```zamak
struct Ball:
    y: i64

fn main():
    let mut balls = [Ball(1), Ball(5)]
    for b in &mut balls:
        b.y *= 2
    print([b.y for b in balls])
    for n in range(10, 0, -4):
        if n == 6: continue
        print(n, end=" ")
    else:
        print("done")
    let mut n = 27
    let mut steps = 0
    while n != 1:
        n = n // 2 if n % 2 == 0 else 3 * n + 1
        steps += 1
    print(steps)
```

```text
[2, 10]
10 2 done
111
```

## comprehensions

<!-- keys: comprehension, list comprehension, dict comprehension, generator expression, map, filter, any, all, reduce, itertools, functools, permutations, combinations, flatten, transform, 推导式 -->
Comprehensions and generator arguments work as in Python.

- `[f(x) for x in xs if x > 0]`, `{k: v for k, v in pairs}`, `{x for x in xs}`, with several `for` and `if` parts.
- `sum(...)`, `any(...)`, `all(...)`, `min(...)`, `max(...)`, `sorted(...)`, and `sep.join(...)` take a generator: `sum(x * x for x in xs)`.
- `map(f, xs)` and `filter(f, xs)` give one value at a time. Write `list(map(f, xs))` to store them.
- When the call can fail, `?` works inside: `[int(s)? for s in parts]`.
- There is no `itertools` or `reduce`: write the loop.

```zamak
fn main() -> !string:
    let nums = [int(s)? for s in "4 -1 7".split()]
    print(nums, sum(n * n for n in nums), any(n < 0 for n in nums), all(n > 0 for n in nums))
    let rows = [[1, 2], [3]]
    print([x for row in rows for x in row], {n: n % 2 == 0 for n in nums}, list(map(str, nums)))
    print(", ".join(f"{n:02}" for n in nums if n > 0))
```

```text
[4, -1, 7] 66 True False
[1, 2, 3] {4: True, -1: False, 7: False} ['4', '-1', '7']
04, 07
```

## conditions

<!-- keys: if, elif, else, else if, ternary, conditional expression, truthy, falsy, and, or, not, boolean, bool, is, in, chained comparison, switch, case, walrus, 条件, 判断 -->
`if`, `elif`, `else`, truth values, and comparisons work as in Python.

- `0`, `0.0`, `""`, `None`, and empty lists, dicts, and sets are false. A struct uses `__bool__` or `__len__`, and without them it's an error in a condition.
- `and`, `or`, and `not` are words; `&&`, `||`, and `!` are errors. `name or "guest"` gives one of the two values, which need the same type.
- `0 <= i < n` chains. `x in xs`, `x not in xs`, and `x in (1, 2)` test membership. `is` is only for `None`.
- To choose a value: `let v = a if c else b`.
- To branch on many values, use `match`. A statement can leave out `_`; a value needs it.

```zamak
fn kind(n: i64) -> string:
    match n:
        0: "zero"
        1 | 2 | 3: "small"
        _: "big" if n > 0 else "negative"

fn main():
    let name = ""
    let xs = [1]
    if not name and xs: print(name or "guest")
    print(kind(0), kind(2), kind(-5), 0 <= 5 < 10, 3 not in xs)
```

```text
guest
zero small negative True True
```

## functions

<!-- keys: fn, def, function, parameter, argument, default argument, keyword argument, kwargs, args, varargs, return, void, main, entry point, recursion, docstring, overload, decorator, 函数, 参数, 默认值, 返回值 -->
`fn name(param: Type = default) -> Result:` declares a function.

- Parameters need types. Without `-> R`, the function returns nothing.
- The last expression is the result, so `return` is only for leaving early. One line works: `fn double(n: i64) -> i64: n * 2`.
- Write `&T` for a parameter that only reads a string, list, dict, or struct; `&mut T` for one that changes it, called with `&mut x`; plain `T` for one that keeps it. See `ownership`.
- Defaults are constants, including `[]`, `{}`, and `None`; an empty list is new for each call. Call with names as in Python: `connect("a", timeout=1.5)`.
- There are no `*args`, `**kwargs`, or decorators. Take a list, or use defaults.
- `main` takes no parameters and returns nothing, or `!string` if it can fail: the message goes to standard error, and the exit status is 1.

```zamak
fn greet(name: &string, greeting: &string = "Hello", times: i64 = 1) -> string:
    """Build a greeting."""
    if times <= 0: return ""
    " ".join([f"{greeting}, {name}!"] * times)

fn add_all(into: &mut [i64], more: &[i64] = []):
    for n in more: into.append(n)

fn main():
    print(greet("Ada"), greet("Bo", times=2), greet("Cy", "Hi"))
    let mut xs = [1]
    add_all(&mut xs, [2, 3])
    print(xs)
```

```text
Hello, Ada! Hello, Bo! Hello, Bo! Hi, Cy!
[1, 2, 3]
```

## closures

<!-- keys: lambda, closure, callback, function pointer, higher order, anonymous function, callable, function type, pass a function, nested function, partial, 闭包, 回调, 匿名函数 -->
`fn(x): x * 2` is Python's `lambda x: x * 2`, and `fn(i64) -> i64` is its type.

- The body of an anonymous `fn` is one expression. Parameter types can be left out where the type is known; otherwise write `fn(x: i64) -> i64: x * 2`.
- For a longer body, declare a named `fn` inside the function.
- A `fn` inside a function can read its variables and change the `let mut` ones. Such a closure can be called and passed as an argument, but not returned or stored in a struct or list. A `fn` that uses no outer variables can.
- To keep state with a function, use a struct with a method, or an interface.
- A function type can fail: `fn(&string) -> i64!string`.

```zamak
struct Command:
    name: string
    run: fn(i64) -> i64

fn apply(xs: &[i64], f: fn(i64) -> i64) -> [i64]: [f(x) for x in xs]

fn double(n: i64) -> i64: n * 2

fn main():
    let step = 10
    let mut calls = 0
    fn add(n: i64) -> i64:
        calls += 1
        n + step
    print(apply([1, 2], add), calls, apply([1, 2], fn(n): n * n))
    let commands = [Command("double", double), Command("negate", fn(n): -n)]
    for c in commands: print(c.name, c.run(21))
```

```text
[11, 12] 2 [1, 4]
double 42
negate -21
```

## generics

<!-- keys: generic, type parameter, typevar, template, bound, T, 泛型 -->
Type parameters go in brackets: `fn first[T](xs: &[T]) -> T`, `struct Stack[T]:`.

- Calls infer the types from the arguments. When only the result has the type, annotate the variable or write it: `json.decode[User](text)?`.
- `[T: Shape]` requires the methods of the interface `Shape`. Without a bound, the body is checked for each type you use it with.

```zamak
struct Stack[T]:
    items: [T] = []

    fn push(&mut self, item: T): self.items.append(item)

    fn peek(&self) -> T | None:
        if not self.items: return None
        copy(self.items[-1])

fn largest[T](xs: &[T]) -> T:
    let mut best = copy(xs[0])
    for x in xs:
        if x > best: best = copy(x)
    best

fn main():
    let mut s: Stack[string] = Stack()
    print(s.peek())
    s.push("a")
    s.push("b")
    print(s.peek(), largest([3, 9, 4]), largest(["x", "y"]))
```

```text
None
b 9 y
```

## none

<!-- keys: None, option, optional, null, nil, nullable, is None, is not None, some, unwrap, missing value, maybe, 空值, 可选 -->
`T | None` is an optional value, written `Option[T]` in signatures.

- Return a value or `None`; both fit `-> i64 | None`.
- Test before use, as a type checker for Python asks: after `if x is None: return`, or inside `if x is not None:`, `x` is the value. Without the test, using it is an error.
- `x or fallback` gives the value or the fallback; it also replaces `0` and `""`, as in Python. `x.unwrap_or(fallback)` replaces only `None`. `is_some()`, `is_none()`, and `unwrap()`, which stops the program on `None`, exist too.
- `match x:` has the arms `Some(v): ...` and `None: ...`.
- For a failure with a reason, use an error instead: see `errors`.

```zamak
struct User:
    name: string
    email: string | None = None

fn find(users: &[User], name: &string) -> User | None:
    for u in users:
        if u.name == name: return copy(u)
    None

fn main():
    let users = [User("ada", "ada@example.com"), User("bo")]
    for name in ["ada", "bo", "cy"]:
        let user = find(users, name)
        if user is None:
            print(name, "not found")
            continue
        print(user.name, user.email or "no email")
```

```text
ada ada@example.com
bo no email
cy not found
```

## errors

<!-- keys: error, exception, exceptions, try, except, finally, raise, throw, catch, fail, result, valueerror, error handling, question mark, propagate, custom error, error type, panic, crash, assert, exit status, 错误, 异常, 报错 -->
A function that can fail says so in its type, and each call handles the error with `?` or `catch`.

- Declare `-> T!string`, or `-> !string` without a result. Fail with `fail "message"` or `fail f"bad line {n}"`.
- `f()?` passes the error to the caller, which must have the same error type.
- `f() catch e: value` uses `value` instead. A block handles the error: `let v = f() catch e:` needs a block that ends with `return`, `fail`, `break`, or `continue`; `f() catch e:` alone just continues after it.
- The error can be an enum or struct: `-> i64!ParseError`, `fail ParseError.Empty`, then `match e:` in the `catch` block. `?` needs the same error type, so convert others: `f() catch e: fail f"config: {e}"`.
- Add context where you know it: `let n = int(s) catch e: fail f"line {i}: {e}"`.
- There is no `finally`: files, connections, and handles close themselves.
- Mistakes in the program, such as an index out of range, overflow, or a failed `assert`, stop it with status 1 and can't be caught.

```zamak
enum LoadError:
    Empty
    Bad(line: i64, text: string)

fn load(text: &string) -> [i64]!LoadError:
    if not text: fail LoadError.Empty
    let mut out: [i64] = []
    for i, line in enumerate(text.splitlines(), 1):
        let n = int(line) catch e: fail LoadError.Bad(i, line)
        out.append(n)
    out

fn half(n: i64) -> i64!string:
    if n % 2 != 0: fail f"{n} is odd"
    n // 2

fn main() -> !string:
    for text in ["1\n2", "", "1\nx"]:
        let nums = load(text) catch e:
            match e:
                Empty: print("nothing to load")
                Bad(line, bad): print(f"line {line}: {bad}")
            continue
        print(nums)
    print(half(8)?, half(3) catch e: 0)
    half(5) catch e: print("error:", e)
```

```text
[1, 2]
nothing to load
line 2: x
4 0
error: 5 is odd
```

## structs

<!-- keys: struct, class, dataclass, object, method, self, __init__, constructor, staticmethod, classmethod, property, field, attribute, private, public, pub, default field, mutable, inheritance, extends, 结构体, 类, 方法, 对象 -->
A `struct` is a dataclass: typed fields, then methods.

- Build it with `Point(1, 2)`, `Point(1, y=2)`, or `Point(x=1, y=2)`. Fields take defaults: `tags: [string] = []` is a new list each time.
- Methods take `&self` to read, `&mut self` to change fields, or `self` to consume. Changing a value needs `let mut p`.
- A function without `self` is called on the type: `Point.origin()`. Use it in place of `__init__` when building needs work, and return `Point!string` when it can fail.
- `==`, printing, and `copy(p)` work without any code. For `+`, `<`, `len(x)`, and your own text, see `operators`.
- A struct of only numbers and bools is copied on assignment. Any other struct moves: see `ownership`.
- A field named `_x` is private to its module. `pub` makes a struct, function, or method visible to other modules.
- There is no inheritance. Put one struct in another, or use an `interface` for shared behavior.

```zamak
struct Account:
    owner: string
    cents: i64 = 0
    log: [string] = []

    fn open(owner: &string, cents: i64) -> Account!string:
        if cents < 0: fail "negative balance"
        Account(owner, cents)

    fn total(&self) -> string: f"{self.owner}: {self.cents / 100:.2f}"

    fn deposit(&mut self, cents: i64):
        self.cents += cents
        self.log.append(f"+{cents}")

fn main() -> !string:
    let mut a = Account.open("ada", 100)?
    a.deposit(250)
    print(a.total(), a.log)
    let b = copy(a)
    print(b == a, Account("bo"))
```

```text
ada: 3.50 ['+250']
True Account(owner='bo', cents=0, log=[])
```

## operators

<!-- keys: operator overloading, dunder, magic method, __add__, __eq__, __lt__, __str__, __repr__, __len__, __contains__, __bool__, __mul__, __neg__, __radd__, equality, custom print, 运算符, 重载 -->
A struct or enum takes operators through Python's method names.

- `__add__`, `__sub__`, `__mul__`, `__truediv__`, `__floordiv__`, `__mod__`, `__neg__`, and the reflected `__radd__`, `__rsub__`, `__rmul__`, `__rtruediv__`, `__rfloordiv__`, `__rmod__`.
- `__eq__` (also decides `!=`), `__lt__`, `__le__`, `__gt__`, `__ge__`. Without `__eq__`, `==` compares the fields. `sort()` and `min` use `__lt__`.
- `__str__` decides what `print`, `str(x)`, and `f"{x}"` show. `__len__`, `__contains__`, and `__bool__` serve `len(x)`, `v in x`, and conditions.
- Define one several times for different operand types: `__mul__(&self, k: f64)` and `__mul__(&self, other: &Vec2)`.
- `__iter__`, `__getitem__`, `__repr__`, and `__init__` aren't supported: use ordinary methods.

```zamak
struct Vec2:
    x: f64
    y: f64

    fn __add__(&self, other: &Vec2) -> Vec2: Vec2(self.x + other.x, self.y + other.y)
    fn __mul__(&self, k: f64) -> Vec2: Vec2(self.x * k, self.y * k)
    fn __rmul__(&self, k: f64) -> Vec2: self * k
    fn __str__(&self) -> string: f"<{self.x}, {self.y}>"

fn main():
    let a = Vec2(1, 2)
    print(a + a * 2, 0.5 * a, a == Vec2(1, 2))
```

```text
<3.0, 6.0> <0.5, 1.0> True
```

## enums

<!-- keys: enum, match, pattern matching, sum type, tagged union, variant, union, ast, state machine, case, 枚举, 匹配 -->
An `enum` is one of several variants, each with its own data. `match` takes it apart.

- Variants start with an uppercase letter: `Circle(r: f64)`, `Empty`. Build with `Shape.Circle(2.0)`, `Shape.Empty`.
- `match` binds the data by position, and `_` skips one. The arms cover every variant, or end with `_:`. Patterns don't nest: write a second `match` inside the arm.
- As a value, each arm is one expression: `let a = match s: ...`. As a statement or the last thing in a function, an arm can be a block.
- `match name:` borrows the data; `match f():` gives owned data that you can move.
- Methods go below the variants. Inside them, write `match self:`.
- For a tree, hold the enum's own type in a list: `Add(terms: [Expr])`. A type can't contain itself directly.

```zamak
enum Expr:
    Num(value: f64)
    Add(terms: [Expr])
    Neg(term: [Expr])

    fn eval(&self) -> f64:
        match self:
            Num(v): v
            Add(terms): sum(t.eval() for t in terms)
            Neg(term): -term[0].eval()

enum Light:
    Red
    Green

fn main():
    let e = Expr.Add([Expr.Num(2), Expr.Neg([Expr.Num(5)])])
    print(e.eval())
    let light = Light.Red
    if light == Light.Red: print("stop", light)
```

```text
-3.0
stop Light.Red
```

## interfaces

<!-- keys: interface, protocol, abstract, abc, trait, polymorphism, duck typing, dynamic dispatch, virtual, base class, subclass, 接口, 多态 -->
An `interface` lists methods, as Python's `Protocol` does. Every type that has them fits.

- Nothing to declare on the struct: matching methods are enough.
- `[Shape]`, `&[Shape]`, struct fields, and results can hold values of different types.
- `fn total[T: Shape](items: &[T])` takes one type at a time and is faster.
- Methods take `&self` or `&mut self` and have no body. An interface value can't be copied; borrow it.
- To tell concrete types apart, use an `enum` and `match`.

```zamak
interface Shape:
    fn area(&self) -> f64
    fn name(&self) -> string

struct Square:
    side: f64

    fn area(&self) -> f64: self.side ** 2
    fn name(&self) -> string: "square"

struct Circle:
    r: f64

    fn area(&self) -> f64: math.pi * self.r ** 2
    fn name(&self) -> string: "circle"

fn main():
    let shapes: [Shape] = [Square(2), Circle(1)]
    for s in shapes: print(f"{s.name()} {s.area():.2f}")
    print(max(s.area() for s in shapes))
```

```text
square 4.00
circle 3.14
4.0
```

## ownership

<!-- keys: borrow, borrowing, move, moved, use after move, copy, clone, deepcopy, reference, pointer, lifetime, &mut, aliasing, memory, garbage collector, free, graph, tree, linked list, cycle, parent pointer, shared, rc, arc, weakref, ZM301, 所有权, 借用, 移动, 复制 -->
Each list, dict, set, and struct has one owner. Nothing is garbage collected.

- Copied freely: numbers, bools, strings, tuples and enums of them, and structs of only numbers and bools.
- Moved: lists, dicts, sets, and structs that hold them or strings. `let b = a`, `xs.append(a)`, `S(a)`, `return a`, and passing `a` to a plain `T` parameter move `a`. Using it afterwards is error ZM301: write `copy(a)` at the move, or take `&T` in the function.
- Parameters: `&T` reads and `&mut T` changes, without taking the value. Call `f(x)` for `&T` and `f(&mut x)` for `&mut T`; the owner must be `let mut`.
- `let row = grid[i]` and `let p = &user.address` borrow for reading until the block ends. Meanwhile the owner can't be resized, replaced, or moved.
- A borrow can't be stored in a struct or returned. Return a copy, or an index.
- Where Python shares one object, such as a graph or a tree with parent links, keep the items in a list and refer to them by index.

```zamak
struct Node:
    name: string
    children: [i64] = []

fn add(nodes: &mut [Node], name: &string, parent: i64) -> i64:
    nodes.append(Node(name))
    let id = len(nodes) - 1
    if parent >= 0: nodes[parent].children.append(id)
    id

fn show(nodes: &[Node], id: i64, depth: i64 = 0):
    print("  " * depth + nodes[id].name)
    for child in nodes[id].children: show(nodes, child, depth + 1)

fn main():
    let mut nodes: [Node] = []
    let root = add(&mut nodes, "root", -1)
    let a = add(&mut nodes, "a", root)
    add(&mut nodes, "b", a)
    show(nodes, root)
    let saved = copy(nodes)
    nodes.clear()
    print(len(saved), len(nodes))
```

```text
root
  a
    b
3 0
```

## modules

<!-- keys: import, use, from, module, package, project, zam.toml, dependencies, dependency, pip, requirements, library, multiple files, pub, visibility, folder layout, new project, install, 模块, 包, 项目, 依赖 -->
Each `.zm` file is a module. Standard modules need no import.

- `zam new NAME` makes a project: `zam.toml`, `src/main.zm`. Run commands on the folder: `zam run NAME`.
- `use geometry` imports `src/geometry.zm`, and `use net/tcp` imports `src/net/tcp.zm`, used as `tcp.connect(...)`. There is no `from x import y`: write `geometry.area(...)`.
- Only items marked `pub` are visible: `pub fn`, `pub struct`, `pub enum`, `pub const`, and `pub fn` for methods.
- A variable named like a standard module, such as `path`, hides it. When you need both in a file, rename the variable.
- Packages: `zam search WORD`, `zam add NAME`, `zam add NAME ../folder`, `zam add NAME GIT-URL v1.0`, `zam remove NAME`, `zam update`. There is no PyPI: check `zam docs` for a standard module first.

`src/geometry.zm`:

```zamak,project=shapes,file=src/geometry.zm
pub const UNIT = 2

pub struct Rect:
    w: i64
    h: i64

    pub fn area(&self) -> i64: self.w * self.h

pub fn square(side: i64) -> Rect: Rect(side, side)
```

`src/main.zm`:

```zamak,project=shapes,file=src/main.zm
use geometry

fn main():
    let r = geometry.square(3)
    print(r.area() * geometry.UNIT, geometry.Rect(4, 2).area())
```

```text
18 8
```

## testing

<!-- keys: test, tests, unit test, unittest, pytest, assert, assertion, zam test, check errors, 测试, 断言 -->
`zam test FILE` runs every function named `test_...`, each in its own process.

- A test takes no parameters. It returns nothing, or `!string` so that it can use `?`.
- `assert cond` or `assert cond, "message"`. A failed `==` shows both sides.
- `zam test FILE WORD` runs only the tests whose names contain `WORD`.
- To test a failure, record it in a `catch`.

```zamak,test
fn parse_percent(text: &string) -> i64!string:
    let n = int(text)?
    if n > 100: fail f"out of range: {n}"
    n

fn test_accepts() -> !string:
    assert parse_percent("42")? == 42

fn test_rejects():
    let mut message = ""
    parse_percent("150") catch e:
        message = e
    assert message == "out of range: 150"
```

```text
test test_accepts ... ok
test test_rejects ... ok

test result: ok. 2 passed; 0 failed
```

## c

<!-- keys: extern, ffi, ctypes, cffi, native, c library, link, header, handle, extern fn, extern type, shared library, dll, C 库, 调用 C -->
`extern fn` declares a C function, and the call goes straight to it.

- Parameters: `i64`, `f64`, `bool`, `&string` (`const char *`), `&bytes` and `&mut bytes` (a pointer; pass the length separately), or a handle. Results: these, `string` (copied), or `Option[Handle]`.
- `extern type Db: "sqlite3", close = sqlite3_close` declares a handle that Zamak closes once. A function that returns one is `-> Option[Db]`; pass it as `&Db`. An output parameter `T **` is `&mut Option[Db]`.
- `zam.toml` builds and links C code:

```toml
[native]
sources = ["c/util.c"]
include = ["c"]
headers = ["util.h"]
libraries = ["m"]
library_paths = ["/opt/lib"]
```

- With `headers`, calls use the library's own prototypes, so `int` and `size_t` convert.
- The C standard library needs no setup.

```zamak
extern fn hypot(x: f64, y: f64) -> f64

fn main(): print(hypot(3, 4))
```

```text
5.0
```

## builtins

<!-- keys: built-in, builtin functions, len, str, int, float, abs, divmod, pow, input, ord, chr, isinstance, type, eval, id, 内置函数 -->
These need no module name. They match Python's functions of the same name.

- Text and numbers: `print`, `input(prompt)`, `len`, `str`, `int`, `float`, `bool`, `abs`, `round`, `divmod`, `pow`, `hex`, `oct`, `bin`, `ord`, `chr`. `int(text)?` and `float(text)?` can fail.
- Collections: `list`, `set`, `dict`, `range`, `enumerate`, `zip`, `reversed`, `map`, `filter`, `sorted`, `min`, `max`, `sum`, `any`, `all`.
- Zamak's own: `println(x)`, and `copy(x)` for a deep copy.
- Not there: `open` (see `files`), `isinstance` and `type` (types are known at compile time; for several kinds of value, see `enums`), `eval`, `getattr`, `iter`, `next`.

```zamak
fn main() -> !string:
    print(len("abc"), str(1.5) + "!", int("7")? + 1, divmod(17, 5), pow(2, 10, 1000))
    print(list(range(3)), list(zip([1, 2], ["a", "b"])), sum([0.5, 1.5]), min(3, 1, 2))
```

```text
3 1.5! 8 (3, 2) 24
[0, 1, 2] [(1, 'a'), (2, 'b')] 2.0 1
```

## commands

<!-- keys: zam, cli commands, compile, build, run, check, fmt, format code, executable, distribute, release build, exe, icon, console window, json diagnostics, cross compile, 命令, 编译, 打包 -->
One command, `zam`, checks, builds, runs, tests, and formats a file or a project folder.

- `zam check PATH` finds type and ownership errors without a C compiler. `zam check --json PATH` prints one line of JSON: `diagnostics` with `file`, `line`, `column`, `code`, `message`, and `suggestion`.
- `zam run PATH -- ARGS` builds and runs. `zam build PATH` leaves a standalone executable in `build/`. It's already optimized; there is no release flag.
- `zam test PATH [WORD]`, `zam fmt PATH`, `zam new NAME [--template ai]`.
- `zam docs TOPIC` prints this reference: a topic, a function such as `json.loads`, an error code such as `ZM301`, or a few words.
- `zam doc` writes an HTML page from a project's `pub` declarations.
- On Windows, `zam build --noconsole --icon app.ico` builds a program without a console window. In `zam.toml`: `[app]` with `console = false` and `icon = "app.ico"`.

## files

<!-- modules: fs, path; keys: file, open, read file, write file, append file, read lines, pathlib, os.path, os, shutil, glob, listdir, mkdir, makedirs, exists, delete file, rename, folder, directory, path, walk, 文件, 读文件, 写文件, 目录, 路径 -->
`fs` reads and writes whole files, and `path` works on path text.

- `fs.read(p)?` gives the text (UTF-8), and `fs.read(p)?.splitlines()` the lines. For other data, use `fs.read_bytes(p)?`.
- `fs.write` replaces the file, and `fs.append` adds to it. Nothing needs closing.
- `fs.list(dir)?` gives sorted names, not paths: use `path.join(dir, name)`. `fs.mkdir` makes parent folders too. `fs.remove` takes a file or an empty folder.
- `path.name("a/b.txt")` is `b.txt`, `path.stem` is `b`, `path.suffix` is `.txt`, and `path.parent` is `a`.
- For CSV and JSON files, see `csv` and `json`.

```zamak
fn total_size(dir: &string) -> i64!string:
    let mut total = 0
    for name in fs.list(dir)?:
        let p = path.join(dir, name)
        total += total_size(p)? if fs.is_dir(p) else fs.size(p)?
    total

fn main() -> !string:
    fs.mkdir("out/sub")?
    let file = path.join("out", "a.txt")
    fs.write(file, "one\ntwo\n")?
    fs.append(file, "three\n")?
    for i, line in enumerate(fs.read(file)?.splitlines(), 1): print(i, line)
    print(fs.list("out")?, fs.exists("nope"), path.stem(file), total_size("out")?)
    let missing = fs.read("nope.txt") catch e: ""
    print(len(missing))
    fs.remove(file)?
    fs.remove("out/sub")?
    fs.remove("out")?
```

```text
1 one
2 two
3 three
['a.txt', 'sub'] False a 14
0
```

## io

<!-- modules: io; keys: stdin, stdout, stderr, input, read input, read line, sys.stdin, standard input, standard error, eprint, console, 标准输入, 输入, 标准错误 -->
`io` reads standard input and writes to standard error.

- `io.read_all()?` gives all input as one string: `io.read_all()?.splitlines()`.
- `io.read_line(&mut line)?` reads the next line without its ending, and returns `False` at the end.
- `input(prompt)` reads one line, as in Python, and stops the program at the end of the input.
- `io.eprintln(text)` prints to standard error.

```zamak,check
fn main() -> !string:
    let mut line = ""
    let mut total = 0
    while io.read_line(&mut line)?:
        total += int(line) catch e:
            io.eprintln(f"skipped: {line}")
            continue
    print(total)
```

## env

<!-- modules: env; keys: argv, sys.argv, args, arguments, environment variable, getenv, os.environ, exit, sys.exit, exit code, exit status, 环境变量, 退出, 命令行参数 -->
`env` gives the program's arguments, environment variables, and exit status.

- `env.args()` leaves out the program name, so it's Python's `sys.argv[1:]`. For options such as `--count 3`, use `cli`.
- `env.var(name)` fails when the variable isn't set: `env.var("HOME") catch e: "."`.
- `env.exit(code)` ends the program at once. An error returned from `main` ends it with status 1.

```zamak,check
fn main() -> !string:
    let args = env.args()
    if len(args) != 1:
        io.eprintln("usage: count FILE")
        env.exit(2)
    print(len(fs.read(args[0])?.splitlines()))
```

## cli

<!-- modules: cli; keys: argparse, command line options, flags, click, getopt, parse arguments, subcommand, usage, --help, option parser, 命令行选项, 参数解析 -->
`cli` reads command-line options into a struct: each field is an option.

- `bool` is a switch (`--all`), and one that defaults to `True` is turned off with `--no-all`.
- `i64`, `f64`, and `string` are required, unless they have a default. `T | None` is optional. As in any struct, fields with a default come last.
- A list can be repeated: `--tag a --tag b`. The field `args: [string]` takes the words without `--`.
- `dry_run` is `--dry-run`. `--count 3` and `--count=3` both work. There are no short options except `-h`.
- `cli.parse_or_exit(env.args())` prints the error and exits with status 2. `cli.parse(args)?` returns it.
- Subcommands: look at `args[0]`, then `cli.parse(args[1:])?`.

```zamak
struct Options:
    dry_run: bool
    out: string | None
    args: [string]
    count: i64 = 1
    tag: [string] = []

fn main() -> !string:
    # In a program: let o: Options = cli.parse_or_exit(env.args())
    let given = ["--count", "3", "--tag=a", "--dry-run", "in.txt"]
    let o: Options = cli.parse(given)?
    print(o.count, o.dry_run, o.out, o.tag, o.args)
    let bad: Options = cli.parse(["--count", "x"]) catch e:
        print(e)
        return
```

```text
3 True None ['a'] ['in.txt']
--count needs a whole number, not x
```

## json

<!-- modules: json; keys: json.loads, json.dumps, json.load, json.dump, parse json, serialize, deserialize, pydantic, encode, decode, to_dict, 序列化 -->
`json` converts between text and your structs, or a dynamic `Json` value.

- Known shape: `json.encode(value, indent=2)?` and `let x: T = json.decode(text)?`, for structs, lists, dicts, `T | None`, and enums. A missing key takes the field's default, or `None`. Errors name the place: `[0].tags[1]: ...`.
- Unknown shape: `json.loads(text)?` gives a `Json`. Read it with `doc.get("a")?.item(0)?.as_str()?`, also `as_i64`, `as_f64`, `as_bool`, `as_list`, `is_null`, `keys`, `len`. `json.dumps(doc)?` writes it.
- Build a `Json`: `json.Json.Int(1)`, `json.Json.Str("a")`, `json.Json.Array([...])`, `json.Json.Object({...})`, or `json.to_json(value)`.
- `1` is an `Int` and `1.0` a `Float`. NaN and infinity are errors.
- A file: `json.decode(fs.read(p)?)?` and `fs.write(p, json.encode(x)?)?`.

```zamak
struct Task:
    id: i64
    text: string
    tags: [string] = []
    due: string | None = None

fn main() -> !string:
    let tasks: [Task] = json.decode('[{"id": 1, "text": "write", "tags": ["a"]}, {"id": 2, "text": "ship"}]')?
    print(tasks[0].tags, tasks[1].due, json.encode(tasks[1])?)
    let doc = json.loads('{"user": {"name": "Ada", "langs": ["C"]}}')?
    print(doc.get("user")?.get("name")?.as_str()?, doc.get("user")?.get("langs")?.item(0)?.as_str()?)
    let bad: Task = json.decode('{"id": "x", "text": "y"}') catch e:
        print(e)
        return
```

```text
['a'] None {"id": 2, "text": "ship", "tags": [], "due": null}
Ada C
id: the JSON value is not a number
```

## csv

<!-- modules: csv; keys: csv.reader, csv.writer, dictreader, dictwriter, tsv, spreadsheet, pandas, table file, 表格 -->
`csv` reads and writes rows of strings.

- `csv.parse_dicts(text)?` and `csv.read_dicts(path)?` use the first row as keys, as Python's `DictReader` does. `csv.parse` and `csv.read` give `[[string]]` with the header.
- Values are strings: `int(row["qty"])?`. `delimiter="\t"` reads TSV.

```zamak
fn main() -> !string:
    let rows = csv.parse_dicts('item,qty\n"pen, red",3\nbook,1\n')?
    let total = sum(int(row["qty"])? for row in rows)
    print(rows[0]["item"], total)
    print(csv.format([["a", "b"], ["1", "x,y"]])?.splitlines())
```

```text
pen, red 4
['a,b', '1,"x,y"']
```

## re

<!-- modules: re; keys: regex, regexp, regular expression, re.search, re.match, re.findall, re.sub, pattern, 正则 -->
`re` has Python's functions, and every call can fail on a bad pattern, so add `?`.

- `re.search`, `re.match`, and `re.fullmatch` give a `Match | None`; `re.findall` strings; `re.finditer` a list of matches; `re.sub`, `re.split`, and `re.escape` text.
- A match has `group(1)`, `named("id")?`, `groups()`, `start()`, and `end()`.
- `re.compile(pattern)?` gives a `Pattern` with the same methods; keep it outside a loop. Flags: `re.IGNORECASE`, `re.MULTILINE`, `re.DOTALL`.
- Backreferences and lookaround aren't supported.

```zamak
fn main() -> !string:
    let text = "order 12, order 345"
    let m = re.search(r"order (?P<id>\d+)", text)?
    if m is not None: print(m.group(0), m.named("id")?, m.start())
    print(re.findall(r"\d+", text)?, re.sub(r"order (\d+)", r"#\1", text)?)
    let word = re.compile(r"[a-z]+", re.IGNORECASE)?
    print([w.group() for w in word.finditer("Ab 1 cd")?])
```

```text
order 12 12 0
['12', '345'] #12, #345
['Ab', 'cd']
```

## http

<!-- modules: http; keys: requests, urllib, fetch, download, web, web server, server, flask, fastapi, rest, api, get, post, headers, query string, url, urlencode, html, https, cookies, 网络请求, 下载, 服务器, 网页 -->
`http` is a client like `requests` and a small threaded server.

- `http.get(url, params={"q": "x"}, headers={...}, timeout=30.0)?`, `http.post(url, text)?`, `http.post_json(url, value)?`. For other methods: `http.request("PUT", url, body_bytes, headers)?`.
- A response has `status`, `headers` (lowercase keys), `body`, `url`, `ok()`, `text()?`, and `json()?`. A 404 isn't an error: check `r.ok()`. For structs: `json.decode[T](r.text()?)?`.
- Server: `http.serve(host, port, handler)?` calls `fn handler(req: &http.Request) -> http.Response` on several threads. The handler is a named function without captures.
- To give handlers a state, such as a database path, use `http.serve_with(host, port, state, handler)?` with `fn handler(state: &S, req: &http.Request) -> http.Response!string`. Each worker thread gets its own copy of `state`; an error becomes status 500.
- A request has `method`, `path`, `query`, `headers`, `body`, `text()?`, `json()?`, `args()?`, and `arg("q", default="")?`.
- HTTPS checks certificates against the system's roots, or the file in `SSL_CERT_FILE`. For an HTTPS server, pass `cert_file=` and `key_file=`.

```zamak,check
struct Note:
    text: string

fn handle(req: &http.Request) -> http.Response:
    if req.path == "/notes" and req.method == "POST":
        let body = req.text() catch e: ""
        let note: Note = json.decode(body) catch e:
            return http.respond_json(400, {"error": e})
        return http.respond_json(201, note)
    http.respond(404, "not found")

fn fetch(url: &string) -> string!string:
    let r = http.get(url, params={"page": "2"}, timeout=10.0)?
    if not r.ok(): fail f"{url}: {r.status}"
    r.text()?

fn main() -> !string:
    print(len(fetch("https://example.com/")?))
    http.serve("127.0.0.1", 8000, handle)?
```

## net

<!-- modules: net; keys: socket, tcp, tls, ssl, listen, accept, connect, 套接字 -->
`net` is TCP with optional TLS. For HTTP, use `http`.

- `net.connect(host, port)?` gives a `Conn`, and `net.listen(host, port)?` a `Listener`; port 0 picks a free one, `listener.port()`.
- `conn.send(bytes)?`, `conn.recv()?` (empty when the other side closed), `conn.recv_all()?`, `conn.set_timeout(seconds)`. Connections close at the end of their scope.
- TLS: `conn.start_tls(host)?` as a client, `listener.accept_tls(cert_file, key_file)?` as a server.

```zamak,check
fn main() -> !string:
    let listener = net.listen("127.0.0.1", 9000)?
    while True:
        let conn = listener.accept()?
        let data = conn.recv()?
        conn.send(f"echo {len(data)}\n".encode())?
```

## thread

<!-- modules: thread; keys: threading, threads, concurrency, parallel, multiprocessing, asyncio, async, await, executor, queue, mutex, lock, channel, worker pool, goroutine, 线程, 并发, 并行, 队列 -->
`thread.spawn(f, args...)` runs `f` on another thread, and `join()?` gives its result.

- `f` is a named function without `&` parameters; the arguments move to it. It returns nothing, `T`, or `T!string`.
- Threads share no variables, so there are no locks. They pass values through a `Queue[T]`: `put(x)?`, `get()` (waits; `None` once closed and empty), `close()`, and `clone()` for another thread's handle.
- `thread.cpu_count()` gives the number of processors.

```zamak
fn count_primes(start: i64, stop: i64) -> i64:
    sum(1 for n in range(start, stop) if n > 1 and all(n % d != 0 for d in range(2, math.isqrt(n) + 1)))

fn work(jobs: thread.Queue[string], results: thread.Queue[i64]) -> !string:
    while True:
        let job = jobs.get()
        if job is None: break
        results.put(len(job))?

fn main() -> !string:
    let mut tasks: [thread.Task[i64]] = []
    for k in range(4): tasks.append(thread.spawn(count_primes, k * 100, (k + 1) * 100))
    let mut total = 0
    for t in tasks: total += t.join()?
    print(total)

    let jobs: thread.Queue[string] = thread.queue()
    let results: thread.Queue[i64] = thread.queue()
    let worker = thread.spawn(work, jobs.clone(), results.clone())
    for word in ["a", "bcd"]: jobs.put(word)?
    jobs.close()
    worker.join()?
    print(results.get(), results.get())
```

```text
78
1 3
```

## process

<!-- modules: process; keys: subprocess, run command, run a command, shell, os.system, popen, exec, external program, 子进程, 运行命令 -->
`process` runs other programs, as Python's `subprocess` does without a shell.

- `process.run(["git", "status"])?` gives `code`, `stdout`, and `stderr`. It fails only when the program can't start, so check `code`.
- `process.check_output(args)?` gives the output and fails when the exit code isn't 0. `process.call(args)?` uses the terminal and gives the exit code.
- On Windows, run `.bat` and built-in commands through `["cmd", "/c", ...]`.

```zamak,check
fn main() -> !string:
    let r = process.run(["git", "status", "--short"])?
    if r.code != 0: fail r.stderr.strip()
    for line in r.stdout.splitlines(): print(line)
    print(process.check_output(["git", "--version"])?.strip())
```

## sqlite

<!-- modules: sqlite; keys: sqlite3, database, db, sql, select, insert, orm, sqlalchemy, query, transaction, 数据库 -->
`sqlite` is SQLite, built in. Rows are read into structs.

- `sqlite.connect("app.db")?` opens or creates a file, and `":memory:"` a database in memory. It closes at the end of its scope.
- `db.execute(sql, params)?` runs one statement with `?` placeholders. Parameters: `sqlite.text(s)`, `sqlite.integer(n)`, `sqlite.real(x)`, `sqlite.null()`.
- `db.execute_named(sql, &value)?` fills `:name` from the fields of a struct.
- `let rows: [T] = db.query(sql, params)?` matches columns to fields by name. NULL needs a `T | None` field, and a `BOOLEAN` column reads as `bool`.
- `db.execute_script(sql)?` runs several statements. For a transaction, execute `BEGIN` and `COMMIT`.

```zamak
struct Note:
    id: i64
    title: string
    body: string | None

fn main() -> !string:
    let db = sqlite.connect(":memory:")?
    db.execute_script("CREATE TABLE notes (id INTEGER PRIMARY KEY, title TEXT NOT NULL, body TEXT)")?
    for title in ["milk", "rent"]:
        db.execute("INSERT INTO notes (title) VALUES (?)", [sqlite.text(title)])?
    let changed = db.execute("UPDATE notes SET body = ? WHERE id = ?", [sqlite.text("2 L"), sqlite.integer(1)])?
    let notes: [Note] = db.query("SELECT * FROM notes ORDER BY id", [])?
    print(changed, db.last_id())
    for n in notes: print(n.id, n.title, n.body)
```

```text
1 2
1 milk 2 L
2 rent None
```

## datetime

<!-- modules: datetime; keys: date, today, now, timedelta, strftime, strptime, isoformat, fromisoformat, time zone, timezone, utc, weekday, calendar, 日期, 时间, 时间差, 时区 -->
`datetime` has Python's dates and times. Values can't be changed; build new ones.

- `datetime.date(2026, 11, 1)?`, `datetime.datetime(2026, 11, 1, 8, 30)?`, `datetime.today()`, `datetime.now()`, `datetime.utcnow()`.
- From text: `datetime.date_from_iso("2026-11-01")?`, `datetime.datetime_from_iso(text)?`. To text: `isoformat()`, `strftime("%Y-%m-%d")`, or printing it. There is no `strptime`.
- `d - other` and `d + datetime.timedelta(days=1)` work as in Python, and so do `<` and `==`. `d.add_days(1)`, `d.days_since(other)`, `d.replace(day=1)?`, `d.weekday()` (Monday is 0).
- `json` can't write a date: store `d.isoformat()`.

```zamak
fn main() -> !string:
    let due = datetime.date_from_iso("2026-11-01")?
    let start = datetime.date(2026, 10, 3)?
    print((due - start).days, due.weekday(), due.strftime("%d %b %Y"), due.add_days(30), start < due)
    let t = datetime.datetime_from_iso("2026-11-01T08:30:00+08:00")?
    print(t.to_utc(), t + datetime.timedelta(hours=2, minutes=5))
```

```text
29 6 01 Nov 2026 2026-12-01 True
2026-11-01 00:30:00+00:00 2026-11-01 10:35:00+08:00
```

## time

<!-- modules: time; keys: sleep, timestamp, perf_counter, monotonic, measure time, benchmark, timer, elapsed, 计时, 暂停 -->
`time` measures durations and gives the current time in seconds.

- `time.monotonic()` for durations, `time.time()` for the seconds since 1970, `time.sleep(0.5)` to pause.
- For calendar dates, use `datetime`.

```zamak
fn main():
    let start = time.monotonic()
    time.sleep(0.01)
    print(time.monotonic() - start >= 0.01, time.iso_utc(0))
```

```text
True 1970-01-01T00:00:00Z
```

## random

<!-- modules: random; keys: randint, random number, shuffle, choice, sample, dice, uuid, secrets, seed, 随机 -->
`random` gives random numbers. `random.seed(n)` makes them repeatable.

- `random.randint(1, 6)` includes both ends, `random.randrange(0, n)` leaves out `n`, and `random.random()` is from 0 up to 1.
- There is no `choice` or `shuffle`: use `xs[random.randrange(0, len(xs))]` and the loop below.

```zamak
fn main():
    random.seed(7)
    let mut cards = [1, 2, 3, 4, 5]
    for i in range(len(cards) - 1, 0, -1):
        let j = random.randint(0, i)
        cards[i], cards[j] = cards[j], cards[i]
    print(sorted(cards), 0 <= random.random() < 1)
```

```text
[1, 2, 3, 4, 5] True
```

## math

<!-- modules: math, fmt; keys: sqrt, floor, ceil, sin, cos, log, exp, pi, gcd, factorial, isclose, statistics, mean, numpy, 数学, 平方根 -->
`math` is Python's `math`, with the same names, arguments, and results.

- `math.floor`, `math.ceil`, and `math.trunc` give an `i64`, so they work as indexes. `abs`, `round`, `min`, `max`, and `pow` need no module.
- Constants: `math.pi`, `math.e`, `math.tau`, `math.inf`, `math.nan`.
- A call without a result, such as `math.sqrt(-1)`, stops the program. Test the argument first.
- Not there: `modf`, `frexp`, `gamma`, `lgamma`. There is no `numpy` or `statistics`: a mean is `sum(xs) / len(xs)`.

```zamak
fn main():
    print(math.sqrt(2), math.floor(-2.5), math.hypot(3, 4), math.gcd(12, 18))
    print(math.isclose(0.1 + 0.2, 0.3), math.comb(5, 2), f"{math.sin(math.pi / 6):.3f}")
```

```text
1.4142135623730951 -3 5.0 6
True 10 0.500
```

## bigint

<!-- modules: bigint; keys: big integer, large integer, arbitrary precision, big number, big numbers, 2**100, 大整数 -->
`bigint.BigInt` holds an integer of any size, for values beyond `i64`.

- `bigint.from_int(n)` and `bigint.parse(text)?` make one. `+ - * // %`, comparisons, `n.pow(100)`, `n.abs()`, and `n.to_int()?` work, and printing shows all digits.
- The left operand must be a `BigInt`: `n * bigint.from_int(3)`.

```zamak
fn main():
    let mut f = bigint.from_int(1)
    for i in range(1, 26): f = f * bigint.from_int(i)
    print(f, bigint.from_int(2).pow(100) > f)
```

```text
15511210043330985984000000 True
```

## hashing

<!-- modules: hashlib, base64; keys: hash, sha256, md5, sha1, hmac, checksum, digest, base64, encrypt, crypto, 哈希, 摘要, 校验 -->
`hashlib` and `base64` work on `bytes`, so call `text.encode()` first.

- A digest is `bytes`: `.hex()` makes text of it.
- There is no `hash(x)`. Dicts and sets hash their keys themselves.

```zamak
fn main() -> !string:
    let data = "hello".encode()
    print(hashlib.sha256(data).hex()[:16], hashlib.md5(data).hex())
    print(base64.b64encode(data), base64.b64decode("aGk=")?.decode()?)
```

```text
2cf24dba5fb0a30e 5d41402abc4b2a76b9719d911017c592
aGVsbG8= hi
```

## zlib

<!-- modules: zlib; keys: gzip, compress, decompress, deflate, crc32, zip file, zipfile, tar, 压缩, 解压 -->
`zlib` compresses and decompresses `bytes`, including gzip.

- `compress` and `decompress` use the zlib format, `gzip_compress` and `gzip_decompress` gzip files, and `deflate` and `inflate` the raw data. There is no zip or tar module.

```zamak
fn main() -> !string:
    let packed = zlib.gzip_compress(("zamak " * 100).encode())?
    print(len(packed) < 100, len(zlib.gzip_decompress(packed)?), zlib.crc32(b"123456789"))
```

```text
True 600 3421780262
```

## image

<!-- modules: image; keys: png, jpeg, jpg, pillow, pil, picture, pixel, resize, crop, thumbnail, 图片, 图像 -->
`image` reads, changes, and writes PNG and JPEG images.

- `image.load(path)?` and `img.save(path)?` choose the format by the name. `image.new(w, h, r=255, g=255, b=255)?` makes a blank one.
- An `Image` has `width`, `height`, and `pixels` (`bytes`, four per pixel: red, green, blue, alpha). For many pixels, change `img.pixels[(y * img.width + x) * 4]` directly.

```zamak
fn main() -> !string:
    let mut img = image.new(4, 2, r=10, g=20, b=30)?
    img.set_pixel(1, 0, 255, 0, 0)?
    let small = image.decode_png(image.encode_png(img)?)?.crop(1, 0, 2, 2)?
    print(small.width, small.height, small.get_pixel(0, 0)?, len(small.pixels))
```

```text
2 2 (255, 0, 0, 255) 16
```

## ui

<!-- modules: ui; keys: gui, window, tkinter, qt, button, label, entry, checkbox, table, dialog, menu, desktop app, form, layout, widget, file picker, file dialog, dialogs, 窗口, 界面, 按钮 -->
`ui` builds native windows. State lives in one struct, and named functions change it.

- Controls: `ui.label(t)`, `ui.button(t)`, `ui.entry()`, `ui.password()`, `ui.text_area()`, `ui.checkbox(t)`, `ui.choice(items)`, `ui.radio(items)`, `ui.slider(lo, hi)`, `ui.spinbox(lo, hi)`, `ui.progress()`, `ui.table(columns)`, `ui.separator()`.
- Layout: `ui.column()` and `ui.row()` with `add(c, stretchy=True)`, `ui.form()` with `add("Name", c)`, `ui.grid()` with `add(c, column, row)`, `ui.tabs()`, `ui.group(t)`. Then `window.set_child(layout)`.
- Read and change: `entry.text()`, `label.set_text(t)`, `box.checked()`, `slider.value()`, `choice.selected()`, `table.set_rows(rows)?`, `ui.set_enabled(c, False)`.
- Controls are handles: store them in the state struct and copy them freely.
- Events: `app.on_click(button, f)`, `app.on_change(control, f)`, `app.every(ms, f)`, `app.on_close(f)`, each with `fn f(state: &mut State)`. `ui.quit()` closes the program.
- Dialogs: `window.message(title, text)`, `window.error(title, text)`, `window.open_file()`, `window.save_file()`, `window.open_folder()`; the last three give a `string | None`.
- For the signatures of one type, look up its name, such as `ui.Window`. For your own drawing, see `canvas`.
- `zam build --noconsole` leaves out the console window on Windows.

```zamak,check
struct State:
    count: i64
    label: ui.Label
    name: ui.Entry

fn clicked(s: &mut State):
    s.count += 1
    s.label.set_text(f"{s.name.text()} clicked {s.count} times")

fn main():
    let window = ui.window("Counter", 320, 160)
    let label = ui.label("not clicked yet")
    let name = ui.entry("Ada")
    let button = ui.button("Click me")
    let column = ui.column()
    column.add(label)
    column.add(name)
    column.add(button)
    window.set_child(column)
    let app: ui.App[State] = ui.app()
    app.on_click(button, clicked)
    app.run(window, State(0, label, name))
```

## canvas

<!-- modules: widgets; keys: draw, drawing, painter, chart, animation, game, game loop, pygame, matplotlib, plot, mouse, keyboard, graphics, theme, dark mode, 画布, 绘图, 动画, 游戏, 图表 -->
A `ui.canvas()` shows what a function draws, and reports the mouse and keyboard.

- `app.on_draw(c, draw)` with `fn draw(s: &mut State, p: &ui.Painter)`. It runs again after `c.redraw()`. For an animation, change the state in `app.every(16, tick)` and redraw.
- `app.on_mouse(c, f)` with `m: &ui.Mouse`: `m.x()`, `m.y()`, `m.down()` (1 is the left button; 0 is none), `m.up()`, `m.dragging()`. `app.on_key(c, f)` with `k: &ui.Key`: `k.name()`, `k.released()`.
- Shapes: `p.fill_rect(r, color)`, `p.fill_round_rect(r, radius, color)`, `p.fill_circle(x, y, radius, color)`, `p.line(x1, y1, x2, y2, color, width=2.0)`, `p.text(x, y, t, color, size=13.0)`, `p.text_in(r, t, color)`, `p.draw_image_fit(r, w, h, rgba)`. Paths: `p.begin()`, `move_to`, `line_to`, `close`, then `fill(color)` or `stroke(color, width)`.
- `ui.rgb(0x3366FF)`, `ui.rgba(0x000000, 0.5)`, `ui.rect(x, y, w, h)` with `r.contains(x, y)` and `r.inset(8)`.
- `widgets` draws finished controls and charts with a theme, `widgets.light()` or `widgets.dark()`: `draw_card`, `draw_button`, `draw_switch`, `draw_slider`, `draw_progress`, `draw_line_chart`, `draw_bar_chart`, `draw_table`, `draw_tabs`, `draw_text_field`. They keep no state; yours goes in the struct.
- For every method, look up `ui.Painter`, or a function such as `widgets.draw_line_chart`.

```zamak,check
struct Game:
    canvas: ui.Canvas
    x: f64 = 40
    speed: f64 = 3

fn draw(g: &mut Game, p: &ui.Painter):
    p.fill_rect(p.bounds(), ui.rgb(0x101820))
    p.fill_circle(g.x, p.height() / 2, 20, ui.rgb(0xFEE715))
    p.text(12, 12, f"x = {g.x:.0f}", ui.rgb(0xFFFFFF))

fn tick(g: &mut Game):
    g.x += g.speed
    if g.x > 380 or g.x < 20: g.speed = -g.speed
    g.canvas.redraw()

fn key(g: &mut Game, k: &ui.Key):
    if k.name() == "Escape": ui.quit()

fn main():
    let window = ui.window("Ball", 400, 240)
    let canvas = ui.canvas()
    window.set_child(canvas)
    let app: ui.App[Game] = ui.app()
    app.on_draw(canvas, draw)
    app.on_key(canvas, key)
    app.every(16, tick)
    app.run(window, Game(canvas))
```
