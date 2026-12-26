# Appendix A: Zamak for Python programmers

Zamak keeps Python's names and rules wherever it can. This appendix lists what stays the same, what's written differently, and what's new.

## The same as in Python

- Indentation defines blocks, and `#` starts a comment. A string on the first line of a function, struct, or file is its documentation.
- `if`, `elif`, `else`, `while`, `for x in xs`, `for i in range(n)`, `break`, `continue`, and `pass`. An `else` after a loop runs if there was no `break`.
- `and`, `or`, `not`, `in`, `not in`, and `a if cond else b`. `0`, `""`, and empty collections are false, and `name or "guest"` gives one of the two values.
- Chained comparisons, `0 <= i < len(xs)`, and `x in range(a, b, step)`.
- The order in which values are worked out: left to right, the right side of `=` before an index on the left, and named arguments as you write them.
- Several assignments at once: `a, b = b, a + b`, `xs[i], xs[j] = xs[j], xs[i]`.
- `/` always gives a float, `//` is floor division, `%` takes the sign of the divisor, and `**` is a power.
- `len`, `str`, `int`, `float`, `abs`, `round`, `divmod`, `pow`, `hex`, `oct`, `bin`, `min`, `max`, `sum`, and `sorted`, including `key=`, `reverse=`, and `default=`: `sorted(people, key=fn(p): p.age, reverse=True)`, `sorted(words, key=len)`, `max(xs, default=0)`.
- `enumerate`, `zip`, `reversed`, `map`, and `filter`, over lists, strings, sets, dicts, and ranges. Store the values with `list(...)`.
- Dict methods and operators: `get`, `setdefault`, `pop`, `popitem`, `update`, `copy`, `dict.fromkeys(keys, 0)`, `a | b`, and `d.setdefault(k, []).append(x)`. Set operators and methods: `|`, `&`, `-`, `^`, `<=`, `union`, `isdisjoint`, and the rest. `del d[k]`, `del xs[i]`, and `del xs[1:3]`.
- Assigning to elements of the list or dict that a loop walks: `for i, x in enumerate(xs): xs[i] = x * 2`.
- `t[0]` and `t[-1]` read an item of a tuple. The index has to be a plain number, because each item can have its own type.
- Tuples and lists compare item by item, so `(1, "b") < (1, "c")`, `sorted(pairs)`, and `key=fn(p): (-p.age, p.name)` work as in Python. So does `(r, c) in seen`.
- `print(*xs)`, `[*xs, y]`, `{*xs, y}`, and `{**a, "k": v}`. `f(*xs)` is an error for other functions, because they take a fixed number of arguments.
- `xs + ys`, `[0] * n`, `"-" * 20`, and `xs += ys`. `[[0] * 3] * 2` is an error, because in Python every row would be the same list.
- Negative indexes and slices: `xs[-1]`, `xs[1:3]`, `s[:5]`, `s[::-1]`.
- `f"..."` strings, and string methods with the same arguments: `s.split(",", 1)`, `s.strip("/")`, `s.partition("=")`, `s.startswith(("a", "b"))`, `s.find("x", 2, 9)`, `s.splitlines()`. Case methods such as `upper` change only ASCII letters.
- `True` and `False` are the boolean values; `true` and `false` work too.
- Values print as they do in Python: `True`, `['a', 'b']`, `{'n': 1}`, `(1,)`, and `Point(x=1, y=2)` for a struct, as for a dataclass.

## Where the result still differs

We run 587 kinds of expressions in Zamak and in CPython 3.13 and compare what they print. These compile and print something else:

- **Text outside ASCII.** `upper`, `lower`, `title`, and the other case methods change only ASCII letters, so `"é".upper()` is `"é"`. `isdigit`, `isalpha`, `islower`, and similar tests are exact only for ASCII text: `"²".isdigit()` is `False`.
- **Ranges print as lists.** `print(range(3))` prints `[0, 1, 2]`.
- **A list has one type of item**, so a whole number in a list of decimals is a decimal: `print([1.0, 2])` prints `[1.0, 2.0]`. The `sum` of an empty `[f64]` is `0.0`. A `sum` over both kinds of numbers can differ in the last digit: `sum([0.1, 7, 0.8, 7])` is `14.9`, and Python gives `14.899999999999999`.

Integers have 64 bits. A result that doesn't fit stops the program.

## Written differently

| Python | Zamak | Why |
| --- | --- | --- |
| `def area(w, h):` | `fn area(w: f64, h: f64) -> f64:` | Types let the compiler check every call. |
| `x = 1` | `let x = 1` or `let mut x = 1` | `mut` marks what can change. |
| `class Shape(Protocol):`, abstract base classes | `interface Shape:` listing the methods | Any type with the methods satisfies it; no inheritance. |
| `class Point:` with `__init__`, `@dataclass` | `struct Point:` with fields, then `Point(1, 2)` or `Point(x=1, y=2)` | Fields are declared once; no constructor to write. |
| `tags: list[str] = field(default_factory=list)` | `tags: [string] = []` | Each struct gets a new list. |
| `self._cents`, private by convention | `_cents: i64`, private to the module | Other modules can't touch it or build the struct, so its methods keep it valid. |
| `def norm(self):` | `fn norm(&self) -> f64:` | `&self`, `&mut self`, or `self` says how the method uses the value. |
| `None`, `x is None`, `int \| None` | The same: `i64 \| None`, or `Option[i64]` | After `if x is not None:`, use `x` as the value. Using it without a test is an error. |
| `def f(x: Optional[int] = None)`, then `f(x=5)` | `fn f(x: i64 \| None = None)`, then `f(x=5)` | Same: a plain value becomes `Option.Some(5)`. |
| `raise ValueError("bad")` | `fail "bad"`, in a function declared `-> T!string` | Failures are part of the type. |
| `try: ... except ValueError as e:` | `call() catch e:` | Handle the error right where it happens. |
| `int(s) if s.isdigit() else 0` | `int(s) catch e: 0` | Use a default value when a call fails. |
| Exceptions propagate on their own | `call()?` | Passing an error on is visible in the code. |
| `print(a, b, sep=", ", end="", flush=True)` | `print(a, b, sep=", ", end="", flush=True)` | Same. `println` is `print` without `end=`: it always ends the line. |
| `name = input("Name: ")` | `let name = input("Name: ")` | At the end of the input, the program stops, as an uncaught `EOFError` does. |
| `[1, 2, 3]` | `let mut xs = [1, 2, 3]` | `mut` lets you change the list. Only an empty list needs a type: `let xs: [i64] = []`. |
| `{"a": 1}` | `{"a": 1}`; empty: `let m: {string: i64} = {}` | Keys are strings, numbers, booleans, or tuples of them; `d[r, c]` works too. |
| `xs[1:3] = ys` | `xs = xs[:1] + ys + xs[3:]` | A slice can be read but not assigned. |
| `lambda x: x * 2` | `fn(x): x * 2` | |
| `import math` | Not needed | `math.sqrt(x)` works without an import. `import math` is accepted and changes nothing. |
| `import requests`, `socket`, `http.server` | `http`, `net` | `http.get(url)`, `http.post(url, body)`, and `http.serve` for servers, with HTTPS. |
| `import datetime` | `datetime` | `datetime.today()`, `date_from_iso(s)`, `end - start`, `datetime.timedelta(hours=1)`, `t.strftime(fmt)`. |
| `def __add__(self, other):` | `fn __add__(&self, other: &Vec2) -> Vec2:` | Operators call the same methods as in Python, and `__str__` decides how a value prints. |
| `2 ** 100` | `bigint.from_int(2).pow(100)` | `i64` has a fixed size; `std/bigint` grows as Python's `int` does. |
| `import tkinter` | `ui` | `ui.window`, `ui.button`, `app.on_click(button, f)`, `app.run(window, state)`; native controls. |
| `import threading`, `queue`, `concurrent.futures` | `thread` | `thread.spawn(f, x)`, then `t.join()?`; `thread.Queue[T]`. |
| `import re`, `json`, `csv`, `zlib`, `gzip`, `subprocess`, `hashlib`, `base64` | `re`, `json`, `csv`, `zlib`, `process`, `hashlib`, `base64` | Same function names; `re` has no backreferences or lookaround. |
| `r"\d+"`, `"""..."""`, `r"""..."""` | The same | Multi-line triple-quoted strings (`"""..."""`, `r"""..."""`, `b"""..."""`) keep newlines as written. |
| `d.get(k)` | `d.get(k)` is an `Option`; for a list, `d.get(k, [])` | `d.get(k, [])` gives the list inside the dict without copying it. |
| `d.get(k, []).append(x)` | `d.setdefault(k, []).append(x)` | In Python the change is lost when the key is missing. |
| `{1, 2}`, `set()` | `{1, 2}`; an empty set: `let s: {i64} = {}` | A set holds the same types that a map takes as keys. |
| `def f(x, n=1)`, `f(x, n=2)` | `fn f(x: i64, n: i64 = 1)`, `f(x, n=2)` | A default value is a constant, such as `1`, `[]`, or `{}`. |
| `b"\x00"`, `s.encode()`, `b.decode()` | The same, and the type is `bytes` | Indexing gives an integer from 0 to 255. |

## New in Zamak

- **Ownership.** Assigning a list, map, or struct moves it, and the old name can't be used anymore. Strings, numbers, and tuples of them stay usable. Read-only parameters borrow automatically. See [Moves and copies](ownership.md) and [Borrowing](borrowing.md).
- **Checked integers.** Integers are 64 bits, and overflow stops the program instead of growing into a big integer.
- **Enums and match.** `enum` with data, checked for exhaustive `match`. See [Enums, Option, and match](enums.md).
- **Native executables.** `zam build` produces one small file that runs without an interpreter.

## Not available yet

Zamak doesn't have classes with inheritance, decorators other than `@wrapping`, generators, `async`. For threads, use `std/thread` (see the standard library chapter). Default values must be constants, such as `5`, `"text"`, `[]`, or `{}`, and `*args` and `**kwargs` aren't supported.

## A program side by side

```python
def word_lengths(text):
    lengths = {}
    for word in text.split():
        lengths[word] = len(word)
    return lengths

for word, n in word_lengths("zamak reads like python").items():
    print(f"{word}: {n}")
```

```zamak
fn word_lengths(text: &string) -> {string: i64}:
    let mut lengths: {string: i64} = {}
    for word in text.split():
        lengths[word] = len(word)
    lengths

fn main():
    for word, n in word_lengths("zamak reads like python").items():
        println(f"{word}: {n}")
```

```text
zamak: 5
reads: 5
like: 4
python: 6
```
