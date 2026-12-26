# Zamak

Zamak has Python's syntax and static types, and compiles to a native executable. The one rule to remember: code that looks like Python either does exactly what Python does, or `zam check` rejects it and says what to write. So write Python with types, check it, and apply the suggestions.

## A program

```zamak
struct Item:
    name: string
    price: i64
    tags: [string] = []

    fn label(&self) -> string: f"{self.name} ({self.price})"

fn parse_item(line: &string) -> Item!string:
    let parts = line.split(",")
    if len(parts) < 2: fail f"bad line: {line}"
    Item(parts[0], int(parts[1])?, tags=parts[2:])

fn cheapest(items: &[Item]) -> Item | None:
    if not items: return None
    min(items, key=fn(i): i.price)

fn main() -> !string:
    let mut items: [Item] = []
    for line in ["pen,3,blue", "ink,12,blue", "cap,x", "box"]:
        let item = parse_item(line) catch e:
            print("skipped:", e)
            continue
        items.append(item)

    let mut by_tag: {string: [string]} = {}
    for item in items:
        for tag in item.tags:
            by_tag.setdefault(tag, []).append(item.name)
    print(by_tag)

    let best = cheapest(items)
    if best is not None:
        print("cheapest:", best.label())
    let total = sum(i.price for i in items)
    print(f"{len(items)} items, {total / len(items):.2f} on average")
```

```text
skipped: invalid integer: x
skipped: bad line: box
{'blue': ['pen', 'ink']}
cheapest: pen (3)
2 items, 7.50 on average
```

## Python to Zamak

| Python | Zamak |
| --- | --- |
| `int`, `float`, `str`, `bool`, `bytes` | `i64`, `f64`, `string`, `bool`, `bytes` |
| `list[int]`, `dict[str, int]`, `set[int]` | `[i64]`, `{string: i64}`, `{i64}` |
| `tuple[int, str]`, `int \| None` | `(i64, string)`, `i64 \| None` |
| `x = 1` | `let x = 1`, or `let mut x = 1` if it changes later |
| `xs: list[int] = []` | `let mut xs: [i64] = []` |
| `LIMIT = 10` at the top level | `const LIMIT = 10` |
| `def f(x: int, n: int = 2) -> str:` | `fn f(x: i64, n: i64 = 2) -> string:` |
| `def f(xs: list[int])` that reads `xs` | `fn f(xs: &[i64])`, called as `f(xs)` |
| the same, but it changes `xs` | `fn f(xs: &mut [i64])`, called as `f(&mut xs)` |
| `@dataclass class P:` | `struct P:`, built with `P(1, 2)` or `P(x=1, y=2)` |
| `def m(self):` | `fn m(&self):`, or `fn m(&mut self):` if it changes a field |
| `class A(Protocol):` | `interface A:` |
| `raise ValueError("bad")` | `fail "bad"`, in a function declared `-> T!string` or `-> !string` |
| `f()` that may raise | `f()?` passes the error on; `f() catch e: 0` replaces it |
| `try:` and `except ValueError as e:` | `f() catch e:` with an indented block |
| `lambda x: x * 2` | `fn(x): x * 2` |
| `import json` | nothing: standard modules need no import |
| `with open(p) as f: s = f.read()` | `let s = fs.read(p)?` |
| `sys.argv[1:]`, `sys.exit(1)` | `env.args()`, `env.exit(1)` |
| `if __name__ == "__main__":` | `fn main():`, or `fn main() -> !string:` if it can fail |

Everything else is as in Python: `if`, `elif`, `else`, `while`, `for x in xs`, `range`, `enumerate`, `zip`, comprehensions, slices, f-strings, `print`, `len`, `sorted(xs, key=..., reverse=True)`, string, list, dict, and set methods, operators, truth values, and the text that `print` shows.

## Rules that Python doesn't have

- **Errors are in the type.** A call that can fail needs `?` or `catch`, or it doesn't compile: `int(text)?`, `fs.read(p)?`, `json.loads(text)?`.
- **Lists, dicts, sets, and structs that hold them have one owner.** `let b = a`, `ys.append(a)`, and `S(a)` move `a`, and using `a` afterwards is an error. Write `copy(a)` to keep it. Numbers, strings, and tuples of them stay usable.
- **Parameters borrow.** Write `&` in the parameter type for anything that isn't a number or bool: `&string`, `&[T]`, `&{K: V}`, `&Point`. The call needs no `&`, except `&mut x` for `&mut`.
- **`i64` has 64 bits.** Overflow, division by zero, and an index out of range stop the program. For larger integers, use `bigint`.
- **The last expression is the result.** `return` is for leaving early.
- **A name is declared once** in a function. To change it, declare it with `let mut` and assign.
- **Empty literals need a type**: `let mut m: {string: i64} = {}`.
- After `if x is None: return`, `x` is the value inside. Before such a test, using it is an error.

Not in Zamak: inheritance, exceptions, `with`, generators, decorators, `async`, `*args`, assignment to slices, and variables outside functions.

## Commands

`zam check FILE` checks types without compiling. `zam run FILE` builds and runs. `zam test FILE` runs the functions named `test_...`. `zam fmt FILE` formats. A folder with `zam.toml` works in place of a file.

## Look up the rest

`zam docs WORDS`, or the MCP tool `docs`, prints one topic below, the signature of a name (`json.loads`, `ui.Window`), the meaning of an error code (`ZM301`), or the best match for a question (`read a file`). Look a module up before you first use it: the names follow Python, but which calls fail and what they return can differ.

- Language: `syntax`, `variables`, `numbers`, `strings`, `formatting`, `bytes`, `lists`, `sorting`, `dicts`, `sets`, `tuples`, `loops`, `comprehensions`, `conditions`, `functions`, `closures`, `generics`, `none`, `errors`, `structs`, `operators`, `enums`, `interfaces`, `ownership`, `modules`, `testing`, `c`, `builtins`, `commands`
- Files and programs: `files` (`fs`, `path`), `io` (standard input), `env` (arguments, exit), `cli` (options into a struct), `process`, `thread`
- Data: `json`, `csv`, `re`, `sqlite`, `datetime`, `time`, `random`, `math`, `bigint`, `hashing` (`hashlib`, `base64`), `zlib`, `image`
- Network and windows: `http` (client and server), `net`, `ui` (windows and controls), `canvas` (drawing, charts, games)
