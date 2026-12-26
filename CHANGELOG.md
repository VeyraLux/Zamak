# Changelog

All notable changes to Zamak. This project follows [Semantic Versioning](https://semver.org/spec/v2.0.0.html),
and this file is the source for the text of each GitHub release.

<!-- 中文版在下半部分。Chinese version: scroll down or search for "## 0.1.1（中文）". -->

## 0.3.0

Released 2026-12-26.

With few exceptions, code that looks like Python now gives Python's result, or `zam check` rejects it
and says what to write. Comprehensions, `print`, `x is None`, `a, b = b, a`, `xs[::2]`, default values
of fields, and most of Python's string, dict, set, and `math` functions work, and values print as
Python prints them.

```zamak
struct Player:
    name: string
    team: string | None = None
    scores: [i64] = []

fn best(players: &[Player]) -> Player | None:
    max(players, key=fn(p): sum(p.scores), default=None)

fn main():
    let players = [Player("Ada", "red", [3, 9]), Player("Bo", scores=[7]), Player("Cy", "red", [1, 2, 8])]
    let mut teams: {string: [string]} = {}
    for p in players:
        teams.setdefault(p.team or "no team", []).append(p.name)
    print(teams)

    let first = best(players)
    if first is not None:
        print(f"{first.name:<6}{sum(first.scores):>4}", first.team, first.scores[::-1])
    print({p.name: len(p.scores) for p in players if 0 < len(p.scores) <= 2})
```

```text
{'red': ['Ada', 'Cy'], 'no team': ['Bo']}
Ada     12 red [9, 3]
{'Ada': 2, 'Bo': 1}
```

We ran 587 kinds of expressions in Zamak and in CPython 3.13, with many inputs each. Zamak rejects
51 of them when it compiles, and 18 compile and print something else: 14 are methods such as `upper`
and `isdigit` on text outside ASCII, and
[Appendix A](https://zamak.veyralux.org/appendix-python.html#where-the-result-still-differs) lists
the others.

AI agents can look up the language with `zam docs` and over MCP, instead of reading the whole
reference first.

**0.2.3 has two bugs that give wrong results**, so upgrade if you use it. After `xs.pop(i)`, reading
`xs[i]` past the new end could return an old value instead of stopping. After
`let mut total: f64 = 0`, `total += 0.5` lost the decimals.

### Upgrading from 0.2

Run `zam check` on your project first. Most changes that affect old code are errors that say what to
write:

- Only `f"..."` strings interpolate. Put an `f` in front of the strings that use `{name}`.
- `for k, v in d` over a dict becomes `for k, v in d.items()`, and `for i, x in xs` over a list
  becomes `for i, x in enumerate(xs)`.
- `json.dumps` and `json.encode` can fail, so add `?` or `catch`.
- `{x:.2}` on an `f64` becomes `{x:.2f}`.

These change what a program does without an error:

- **Printed text**: `True` instead of `true`, `['it']` instead of `["it"]`, `Point(x=1, y=2)` instead
  of `Point(x: 1, y: 2)`, `None` instead of `Option.None`, `1e-05` instead of `0.00001`, and text
  aligned to the left in `{name:6}`. Check the places where another program reads the output. In JSON,
  only very large and very small numbers look different.
- **The order of calls in one statement**, such as `xs[f()] = g()`, is Python's.
- `s.split("")`, `math.sqrt(-1)`, and other calls that raise an error in Python stop the program.

The first build after upgrading compiles everything again.

### Breaking changes

- **A struct method with a double-underscore name that nothing calls is an error**, such as `__iter__`, `__hash__`, or `__repr__`. It used to compile and have no effect. Name it `__str__` if it decides how the value prints, or give it an ordinary name and call it yourself.
- **Values are worked out in Python's order.** `xs[f()] = g()` calls `g` first and then `f`, `area(height=f(), width=g())` calls them as written, `print(xs, xs.pop())` works out both values before it writes, and `x in [a, f()]` always calls `f`. They used to run in another order, so a program whose calls depend on each other could give a different result from Python: `xs[len(xs) - 1] = xs.pop()` stopped with `list index out of bounds`. About 1,300 random programs now print the same as under CPython 3.13. See `examples/values/order.zm`.
- **A power that has no `f64` result stops the program**, as in Python, instead of giving `inf` or `nan`: `0.0 ** -1.0`, `1e200 ** 2`, and `(-8.0) ** 0.5`, which is a complex number in Python.
- **An `Option` prints as the value inside or `None`**, as in Python: `print(d.get("a"))` shows `1` or `None`, and a list shows `[1, None]`. They used to print as `Option.Some(1)` and `Option.None`. The outer layer of a nested `Option` still shows, as in `Option.Some(None)`.
- **`math.floor`, `math.ceil`, and `math.trunc` return an `i64`**, as in Python, so `xs[math.floor(x)]` works and `print(math.floor(2.5))` prints `2`. A value outside the `i64` range stops the program. Where you need an `f64`, write `float(math.floor(x))`.
- **`std/math` stops where Python raises an error.** `math.sqrt(-1)`, `math.log(0)`, `math.asin(2)`, `math.exp(1000)`, and similar calls used to return `nan` or `inf`. The message says which argument is wrong.
- **`s.split("")` stops the program, and `s.replace("", x)` puts `x` before every character and at the end**, as in Python. `split` used to return the whole string as one item, and `replace` used to return it unchanged. For the characters of a string, write `list(s)`.
- **`s.remove(x)` and `s.discard(x)` of a set return nothing, and `s.remove(x)` stops the program when `x` isn't in the set**, as in Python. Both used to return whether `x` was there. Test it with `x in s` first, or use `s.discard(x)`. `m.remove(k)` of a dict still returns a `bool`.
- **Adding or removing keys of `d` inside `for v in d.values()` is an error**, as it is in Python. The loop used to walk a copy of the values. To keep doing that, write `for v in list(d.values())`.
- **`for k, v in d` over a dict is an error; write `for k, v in d.items()`.** Python loops over the keys and takes each key apart, so the short form means something else there. `for k, v in &mut d`, which changes the values in place, stays.
- **`for i, x in xs` over a list is an error; write `for i, x in enumerate(xs)`.** In Python, two loop variables take each item apart, so `for a, b in [(1, 2), (3, 4)]` gives `1 2` and `3 4`. Zamak gave the index and the tuple instead, without a warning. Two names now split a tuple, as in Python, and over a list of anything else the compiler asks for `enumerate`. The same goes for strings (#40).
- **Values print exactly as in Python.** `println`, `str`, and interpolation show `True` and `False`, strings inside a list, map, tuple, or struct as Python's `repr` writes them (`['it', "it's"]`, `'\x1b'`), a one-item tuple as `(1,)`, bytes as `b'\x00a'`, and a struct as `Point(x=1, y=2)`, like a dataclass. They used to show `true`, `["it"]`, and `Point(x: 1, y: 2)`. JSON output is unchanged. A format on a `bool`, such as `f"{ok:>6}"`, is an error: Python prints `1` or `0` there, so write `{str(ok):>6}`.
- **String literals follow Python's rules.** Only `f"..."` interpolates; in a plain string `{` and `}` are ordinary characters, so `"{"` and `"{}"` need no doubling and JSON text can be written as it is. `'text'` is a string, the same as `"text"`; the code point that `'a'` used to be is now `ord("a")`, which the compiler computes for literals and accepts as a `match` pattern. When a plain string holds `{name}` and `name` is declared, the compiler reports `this string has no f prefix` for every such string at once, so old code doesn't silently change its output. New: `rf"..."`, `'''...'''`, the escapes `\a \b \f \v \'`, and a backslash at the end of a line in a triple-quoted string. This also fixes a pattern such as `"{{"` in a `match`, which never matched.
- **`json.dumps` and `json.encode` fail on NaN and infinity instead of writing `null`.** JSON has no way to write these values, and `null` reads back as something else, so both functions now return `string!string`. Add `?` (or `catch`) where you call them. The error says where the value is, such as `[1].due: the value is nan, ...`. `http.respond_json` keeps its signature and answers 500 with that message (#12).
- **NaN prints as `nan`, as in Python.** It used to print as `NaN`, while infinity already printed as `inf`.
- **Floats print exactly as Python's `str` prints them.** The exponent has a sign and at least two digits (`1e+16`, `2.5e-07`, `1.5e+300`), and numbers below `0.0001` switch to scientific notation (`1e-05`, not `0.00001`). This affects `println`, `str`, interpolation, the text of lists and maps, and JSON output, which stays valid JSON (#41).
- **`{x:.2}` on an `f64` is an error; write `{x:.2f}`.** Zamak read `.2` as two decimals, but in Python it means two significant digits (`f"{1234.5:.2}"` is `1.2e+03`). Rather than give a different answer for the same spelling, the compiler now asks you to write `.2f` for decimals or `.2g` for significant digits (#37).
- **Strings and other non-numbers are left-aligned when a format has no alignment**, as in Python: `f"[{name:6}]"` is `[Ada   ]`. They used to be right-aligned. Numbers stay right-aligned. An explicit `0` fill such as `{n:0>6}` now puts the zeros before the sign, as Python does (`000-42`); `{n:06}` still gives `-00042` (#37).
- **Whitespace is Python's whitespace, and `int()` and `float()` accept what Python accepts.** `strip`, `lstrip`, `rstrip`, `split()`, `words`, and `isspace` used to know only space, tab, `\n`, and `\r` (`split()` also knew `\v` and `\f`). They now use Python's 29 whitespace characters, including `\x0b`, `\x1c` to `\x1f`, `\x85`, the no-break space `\xa0`, and the full-width space `　` common in Chinese text, so `"a　b".split()` is `["a", "b"]`. The zero-width space `​` isn't whitespace, as in Python. `int()`, `float()`, `string.parse_i64`, and `string.parse_f64` now ignore whitespace around the number and take single underscores between digits: `int(" 12\n")` is 12 and `int("1_000")` is 1000. `"_1"`, `"1_"`, and `"1__0"` still fail (#54).
- **A field whose name starts with `_` is private to the module that defines the struct.** Other modules can't read, write, or borrow it, can't build the struct with a literal, and can't assign the struct's other fields; the error is `ZM205` and lists the module's functions that return the type. Python treats a leading `_` as a hint; Zamak enforces it. Before, `ui.Label(id: 12345).set_text("x")` forged a C pointer from safe code, and `datetime.Date(year: 2026, month: 13, day: 40)` or `d.month = 13` built a date that doesn't exist. The standard library now uses the rule: the `ui` widgets keep their C handles in `_id`, `_data`, and `_columns` (use `handle()`), and `ui.Painter`, `ui.Mouse`, and `ui.Key` in `_p` and `_e`, `bigint.BigInt` keeps `_negative` and `_digits`, `re.Match` keeps `_spans`, `_texts`, and `_names` (use `group`, `start`, and `end`), and `datetime.Date`, `DateTime`, and `TimeDelta` are immutable, as in Python: read `d.year`, but build a new value instead of assigning it. `json.encode`, `json.decode`, and `cli.parse` still read and fill private fields of your own project's structs, so a MongoDB `_id` works, but refuse a struct with private fields from the standard library or a package: `json.encode(d)` for a date is now an error, as `json.dumps(date)` is in Python, so store `d.isoformat()`. Errors for private methods, constants, and structs now have the code `ZM205` too (#57).
- **`println(d)` shows a date as Python's `str()` does**: `2026-11-01` for a `Date` and `2026-11-01 08:30:00+08:00` for a `DateTime`. They used to print as `Date(year: 2026, month: 11, day: 1)` (#57).
- **The MCP server's tools changed.** `explain` is gone: `docs` answers for error codes too. The argument of `docs` is `query` and no longer `topic`, and an argument that a tool doesn't have is an error instead of being ignored. `docs` without a query returns a core page of about 6 KB, where it used to return the whole reference of 42 KB.
- **`zam new --template ai` writes short instructions** in `AGENTS.md` and `SKILL.md`, under 2 KB each instead of a copy of the whole reference. They point to `zam docs`. In a project that you already have, you can replace the two files with the ones from a new project.
- **On Windows, C code that calls an undeclared function is an error**, as it already is with GCC 14 and Clang 16. MSVC used to warn (C4013) and link anyway. This also applies to your own C files in `[native] sources`: include the header that declares the function.

### New

- **`zam docs` looks up the language and the standard library**: `zam docs` prints a core page, `zam docs sqlite` a topic, `zam docs json.loads` a signature, `zam docs "read a file"` answers a question, `zam docs ZM301` explains an error code, and `zam docs lambda` says how Zamak writes something from Python. It's built into `zam` and works offline. The MCP `docs` tool gives the same answers, so an AI agent loads what it needs instead of the whole reference.
- **The MCP tools `check`, `run`, `test`, and `format` take `code`**, so an agent can try a few lines without creating a file. `run` stops a program after 60 seconds. Long output and long lists of errors are cut, and the answer says how much was left out. Each topic is also a resource, such as `zamak://docs/sqlite`.
- **The Zed extension highlights the new syntax**: comprehensions, `*xs` and `**d`, slices with a step,
  `d[r, c]`, `a, b = b, a`, `del`, `import`, `is None`, `i64 | None`, `else` after a loop, default values
  of struct fields, and docstrings. `None` is a constant now, and `F"..."` reads like `f"..."`.
- **Docstrings.** A string alone on the first line of a function, struct, enum, interface, or file is documentation, as in Python. `zam doc` puts it on the API page next to `#` comments.
- **Errors show the Zamak spelling for code written the way of another language.** `x: Dict[str, List[int]]` answers `Zamak writes it as {string: [i64]}`, `lambda x: x + 1` answers `write fn(x): x + 1`, and `xs.map(f)`, `open(path)`, `"%d" % n`, `x := 5`, `raise`, `class`, `println!`, and about 250 other names each say what to write. An unknown field or enum variant lists the ones that exist, and changing a borrowed parameter shows the declaration that allows it. In `zam check --json`, `suggestion` now holds the fix for these errors too.
- **`len(x)` and `v in x` call a struct's `__len__` and `__contains__`**, as in Python. They used to look only for methods named `len` and `contains`, which still work.
- **Arguments can use the value that the call changes**, as in `stack.push(stack.pop() + stack.pop())` and `grow(&mut xs, len(xs))`. The compiler works out the arguments first; it used to report a borrow conflict. A function that changes an outer variable can be called more than once in a statement, as in `bump() + bump()`.
- `x in range(n)`, `x in range(a, b, step)`, and `not in` test a number without building a list.
- The index of a compound assignment can call functions, as in `grid[next_row()][0] += 1`. It's worked out once.
- `float("inf")` and `float("nan")` work, as in Python.
- **Parameters and loop variables can be assigned**, as in Python: `s = s.strip()`, `if n is None: n = 10`, `n -= 1`, `a, b = b, a`, `for line in lines: line = line.strip()`. The caller's value and the list stay as they were. A borrowed list, dict, or struct can get a new value in a statement directly in the function body, such as `xs = sorted(xs)`; `xs += [1]`, which would change the caller's list in Python, is still an error. See `examples/values/rebinding.zm`.
- **Struct fields take default values**, as in a Python dataclass: `port: i64 = 8080`, `tags: [string] = []`, `level: Level = Level.Info`. A list or map is new for each struct. `json.decode` uses the default for a missing key, and `std/cli` makes the option optional, with `--no-color` for a switch that defaults to `True`. Defaults for parameters and fields can also be tuples, sets, and enum values, such as `size: (i64, i64) = (0, 0)`, and constants can use `**`. See `examples/structs/defaults.zm`.
- **A type can be written `i64 | None`**, as in Python: `email: string | None`, `fn find(...) -> User | None`, `[i64 | None]`. It's the same type as `Option[i64]`. Parentheses group a type, as in `(fn(i64) -> i64) | None`.
- **After `if x is not None:`, `x` is the value inside**, as in Python, and so is a field such as `user.email`. The compiler follows `if`, `elif`, `while`, `and`, `or`, `not`, `a if c else b`, `assert`, and an early `return`, `break`, or `continue`, and asks for a new test once the variable may be `None` again. A loop that only assigns other values, such as `n -= 1`, keeps it. `if x:`, `d.get(k) or "none"`, and `d.get(k) == 5` work on an `Option` too. Using one without a test says `x may be None here` and shows both ways to fix it. See `examples/values/narrowing.zm`.
- **Strings and tuples stay usable after you store or pass them**, as in Python: `names.append(name)`, `User(name)`, `let other = name`, and a call that takes a `string` all leave `name` alone, inside a loop too. This includes enums and `Option` values made of strings and numbers. The value moves at its last use and is copied only where you use it again. Lists, dicts, and structs still move, because Python would share them. A `&string` parameter or a loop variable can also fill an `Option[string]`. See `examples/values/reuse.zm`.
- **`std/math` has the functions of Python's `math`:** `gcd`, `lcm`, `factorial`, `comb`, `perm`, `isqrt`, `prod`, `fsum`, `hypot`, `dist`, `isclose`, `log(x, base)`, `log2`, `log1p`, `exp2`, `expm1`, `cbrt`, the inverse and hyperbolic functions, `degrees`, `radians`, `fabs`, `fmod`, `remainder`, `copysign`, `ldexp`, `nextafter`, `ulp`, `erf`, and `erfc`. See `examples/values/math_functions.zm`.
- **String methods take the arguments they take in Python:** `s.split(",", 1)`, `s.split(None, 1)`, `s.strip("/")`, `s.replace(a, b, 1)`, `s.find(sub, start, end)`, and `s.startswith(("http://", "https://"))`. New methods: `partition`, `rpartition`, `rsplit`, `splitlines`, `rindex`, `expandtabs`, `swapcase`, `casefold`, `isascii`, `isdecimal`, `isnumeric`, `istitle`, `isidentifier`, and `isprintable`. `string.digits` and the other constants of Python's `string` module work. A call with the wrong arguments shows how the method is called. See `examples/values/text_parsing.zm`.
- **Python's dict methods:** `d.get(k)`, `d.setdefault(k, []).append(x)`, `d.pop(k)`, `d.pop(k, default)`, `d.popitem()`, `d.update(other)`, `a | b`, `a |= b`, `dict(d)`, and `dict.fromkeys(keys, 0)`. `d.get(k, [])` and `d.get(a, {}).get(b, 0)` work for lists, sets, dicts, and structs inside a dict, and don't copy them. `d.values()` works for every value type, and `for v in d.values()` doesn't build a list. See `examples/collections/groups.zm`.
- **Set operators and methods:** `|`, `&`, `-`, `^`, `<`, `<=`, `>`, `>=`, `|=`, `&=`, `-=`, `^=`, `pop`, `update`, `symmetric_difference`, `issuperset`, `isdisjoint`, and the `_update` methods. Methods take lists, strings, and several arguments: `a.union(xs, "abc")`. `d.keys() & e.keys()` works too.
- **`del d[k]`, `del xs[i]`, and `del xs[1:3]`**, with several targets on one line and at any depth: `del grid[0][1]`.
- **A loop body can assign to elements of the list or dict it walks:** `for i, x in enumerate(xs): xs[i] = x * 2`, `for k in d: d[k] += 1`, `grid[r][c] = "."` inside two nested `enumerate` loops, and `xs[i], xs[j] = xs[j], xs[i]`. As in Python, the loop variable keeps the old value. A method can also change other fields while it walks one: `for p in self.prices: self.total += p`. Adding or removing elements or keys is still an error.
- **Strings, sets, dicts, and ranges work wherever Python takes something to loop over:** `sorted("cab")`, `max(d)`, `zip(a, b)` over two strings, `reversed(s)`, `", ".join(d)`, and `xs.extend("ab")`. These used to take only lists. `min` and `max` take `default=` for an empty list, and `default=None` gives an `Option`.
- **`map` and `filter`**, as in Python: `sum(map(len, words))`, `list(map(str.strip, parts))`, `filter(None, xs)`. They work out one value at a time. A built-in function or a string method can be passed as a value, so `key=len`, `key=str.lower`, and `key=counts.get` work. See `examples/values/iterables.zm`.
- **`round`, `divmod`, `pow`, `hex`, `oct`, `bin`, and `int(text, base)`**, as in Python: `round(2.5)` is `2`, `round(2.675, 2)` is `2.67`, `let q, r = divmod(n, 60)`, and `pow(a, b, m)` works for any modulus, with a negative exponent too. `min` and `max` take more than two values and any type with an order, such as `max("pear", "fig")`; with a NaN they keep the first value, as Python does. `sum(xs, start)` adds to a start value, and `sum(x > 1 for x in xs)` counts. See `examples/values/numbers.zm`.
- **Indexes and fields chain to any depth**, for reading and writing: `cube[i][j][k] += 1`, `boxes[0].items[1].tags[2]`, `d["a"]["b"].append(x)`, `len(cube[0][0])`, and `for x in cube[0][0]:`. Two levels used to be the limit, and `xs[i].tags[j]` didn't parse.
- **A call result can be taken apart in place:** `sorted(pairs)[0]`, `load().items[1].name`, and `for x in load().items:`. When the item or field was a struct, a tuple, a list, or a map, you had to give the result a name first.
- **Tuples, floats, and booleans can be map keys and set items:** `grid[(r, c)]`, `grid[r, c]`, `(name, day) in seen`, `{(x, y) for ...}`, and `for (r, c), v in grid.items()`, as in Python. Keys used to be `i64` or `string` only. A list or a struct is still an error that asks for a tuple.
- **Looking something up no longer takes a variable away.** `(name, 1) in seen`, `m[(name, 1)] = 2`, and `{name: 1}` leave `name` usable; a string inside a tuple or a map literal used to be moved.
- **`*` and `**` unpack** in `print(*xs, sep=", ")`, `[*a, *b, x]`, `{*xs, y}`, and `{**defaults, "size": 3}`, as in Python. Other functions take a fixed number of arguments, so `f(*xs)`, `zip(*rows)`, and `a, *rest = xs` are errors that show what to write.
- **`else` after a loop** runs when the loop ends without `break`, as in Python: `for d in range(2, n): ... else: print(n, "is prime")`.
- **Lists compare with `<`, and `in`, `index`, `count`, `remove`, `sort`, `sorted`, `min`, and `max` work on lists of tuples, lists, and structs:** `(r, c) not in seen`, `[1, 2] < [1, 3]`, `sorted([[2], [1, 5]])`. Searching compares with `==` and sorting with `<`, so structs that define `__lt__` sort without a key.
- **`+` joins lists, and `*` repeats lists and strings:** `xs + ys`, `[0] * n`, `"-" * 20`, `qsort(left) + [pivot] + qsort(right)`. `xs += ys` makes `xs` longer in place, and it and `xs.extend(ys)` leave `ys` usable when the elements are numbers, strings, or tuples of them; `extend` used to move `ys` every time. `[[0] * w] * h` is an error that asks for `[[0] * w for _ in range(h)]`, because in Python every row would be the same list.
- **Slices take a step:** `xs[::2]`, `s[::-1]`, `xs[8:2:-2]`, with Python's rules for negative steps and out-of-range bounds. Slices also work on an element, such as `grid[0][1:]`, and on literals: `"abc"[::-1]`, `["no", "yes"][n]`. A step of 0 stops the program.
- **`let row = grid[0]` borrows the row.** An immutable `let` of an element, a field of a borrowed struct, or a borrowed parameter used to be an error that asked for `&`. `let mut row = grid[0]` is still an error, and it now shows the `copy(grid[0])` to write.
- **`None`, `x is None`, and `x is not None`**, as in Python, for `Option` values. `return None` and `let mut best: Option[i64] = None` work.
- **`a, b = b, a` assigns several variables at once.** The right side is worked out first, and the left side can be variables, fields, and elements, such as `xs[i], xs[j] = xs[j], xs[i]` for elements of any type. `q, r = f()` takes a tuple apart, and `**=` joins the other compound operators.
- **Comparisons chain:** `0 <= i < len(xs)`. The middle value is worked out once, and the rest is skipped after the first comparison that's false.
- **Any value can be a condition, as in Python.** `while queue:`, `if not name:`, and `[w for w in words if w]` treat `0`, `0.0`, `""`, and empty lists, maps, and sets as false; a struct uses `__bool__` or `__len__`. `name or "guest"` and `xs and ys` give one of the two values, and `bool(x)` gives a `bool`. A tuple or a struct without those methods is an error in a condition, because it would always be true.
- **`t[0]` and `t[-1]` read an item of a tuple**, and so do `rows[i][0]` and `key=fn(p): p[1]`. The index is a plain number, because each item can have its own type. `x in (1, 2)` and `for x in (1, 2):` work too.
- **A struct is built by position, as a Python dataclass is.** `Point(1, 2)` gives the values to the fields in the order they're declared, and `Point(1, y=2)` names the rest. An error for the wrong number of values lists the fields.
- **Comprehensions.** `[f(x) for x in xs if x > 0]`, `{k: v for ...}`, and `{x for ...}`, with any number of `for` and `if` parts, build a list, map, or set as in Python. `?` works inside and leaves the function at the first error. As the only argument of a call, a comprehension needs no brackets: `sum(x * x for x in xs)`, `", ".join(str(x) for x in xs)`. They compile to plain loops, with no closure and no intermediate objects (#38).
- **`enumerate`, `zip`, `reversed`, `range` with a step, `any`, and `all`**, as in Python. `for i, (name, age) in enumerate(zip(names, ages), start=1)` works, and so do three or more loop variables and nested ones. `list(...)`, `set(...)`, and `dict(...)` store what a loop would give, such as `dict(zip(keys, values))` (#40).
- **Standard library modules need no `use`.** Write `json.loads(text)?` or `math.pi` directly. A variable, a parameter, or a module of your own with the same name takes precedence, and `use std/json` still works. Python's `import json, math` is accepted too.
- **Import errors say what to write instead.** `import os` answers with `fs.list(dir)?`, `path.join(a, b)`, and `env.var("HOME")?`; about 60 Python modules have such an answer. A function that a standard module doesn't have gets the names it does have: `unknown function time.now; the functions of time are iso_local, iso_utc, local_offset, monotonic, sleep, time`.
- **Python's format specifiers in f-strings**: `f"{x:.2f}"`, `{x:,.2f}`, `{x:.1%}`, `{x:.3e}`, `{x:.4g}`, `{n:,}`, `{n:_}`, `{n:#x}`, `{n:08b}`, `{n:+d}`, `{n: d}`, and fill, alignment, and width as before. The output matches CPython's `format` for each type letter (`d x X o b f F e E g G %`), including `nan`, `inf`, `-0.0`, and the smallest `i64`. A type letter that doesn't fit the value, such as `{n:.1f}` for an `i64` or `{s:+}` for a string, is an error that says what to write. See `examples/values/number_format.zm` (#37).
- **`math.nan`, `math.tau`, `math.isnan`, `math.isinf`, and `math.isfinite`**, with Python's names. The older `math.is_nan` still works.
- **Reflected operator methods.** When the left operand has no method that takes the right one, the right operand's `__radd__`, `__rsub__`, `__rmul__`, `__rtruediv__`, `__rfloordiv__`, or `__rmod__` runs, as in Python, so `2.0 * v` works. Comparisons ask the mirrored question: `0.5 < v` calls `v.__gt__(0.5)` (#17).
- **One operator method per operand type.** A struct can define `fn __mul__(&self, k: f64)` and `fn __mul__(&self, other: &Vec2)`, and `v * 2.0` and `v * w` each call the one that matches. Two versions that take the same type are an error (#17).
- **`std/datetime`: `t - delta`, `d - delta`, and `3 * delta`.** A date minus a `TimeDelta` subtracts its whole days, as in Python (#17).
- **Errors inside a generic function show the types it was used with**, such as `f[P]: ...` or `json.encode[Store]: ...`, instead of an internal name such as `f[Record(7767…)]`. Errors inside a method no longer start with `main:P.area:`, and the message for `?` on a call that can't fail now has its Chinese.
- **`s.split()` with no separator splits on whitespace**, as in Python: `"  a\tb  c\n".split()` is `["a", "b", "c"]` and `"".split()` is `[]`. It's the same as `s.words()`. `s.split(",")` still keeps empty fields (#48).
- **`ord(ch)` and `chr(n)` built-ins**, as in Python: `ord("李")` is `26446` and `chr(26446)` is `"李"`. `ord` of a string that isn't exactly one character, or `chr` of a number outside 0 to 0x10FFFF or inside the surrogates 0xD800 to 0xDFFF, stops the program with a message. A function of your own named `chr` or `ord` still takes precedence (#49).
- **Python's `xs.index(x)`, `xs.count(x)`, `xs.copy()`, and `s.index(sub)`.** `index` gives the position of the first match and stops the program when there's none, as in Python; `index_of` still returns -1. `copy()` works on lists, dicts, sets, and elements such as `rows[0].copy()`, and returns an independent copy. A struct's own `copy` method still runs. The hint for an unknown list method now lists `append`, `copy`, `index`, and `count` too (#53).
- **A plain value works where `Option[T]` is expected**, as Python's `Optional[int]` takes `5`. `f(due="today")` for a parameter `due: Option[string] = Option.None`, `Task(title="a", due="today")`, `let x: Option[i64] = 5`, `return i` in a function that returns `Option[i64]`, assignment, and list and dict elements all wrap the value in `Option.Some`. A missing value is still `Option.None`. `x == 5` compares with the value inside. See `examples/values/optional.zm` (#62).
- **`std/datetime`: `d.replace(...)` and `t.replace(...)`**, as in Python, now that dates can't be assigned. `d.replace(day=1)?` takes any of `year`, `month`, and `day`; a `DateTime` also takes `hour`, `minute`, `second`, `microsecond`, and `offset`, and keeps the clock time without converting the time zone. A result that doesn't exist is an error, such as `day is out of range for 2026-02: 31` for `replace(month=2)` on January 31 (#60).
- **`println(a, b)` and `print(a, b)` take several values**, as Python's `print` does: they're separated by spaces, so `println("total:", 3)` prints `total: 3`, and `sep=", "` changes the separator. `println()` prints an empty line. It used to fail with `println requires one string argument` (#63).
- **`sorted`, `min`, `max`, and `xs.sort` take `key=`, and `sorted` and `sort` take `reverse=`**, as in Python: `sorted(people, key=fn(p): p.age, reverse=True)`, `people.sort(key=fn(p): p.name)`, and `max(people, key=fn(p): p.age)` work on any list, structs included. The key runs once per element and returns an `i64`, `f64`, `bool`, `string`, a tuple of these, or a struct that defines `__lt__`. Sorting stays stable with `reverse=True`, NaN keys go last, and `min` and `max` return a copy of the first element with the best key. A misspelled keyword (`kye=`), a key without an order, or `sort` on a call result is an error that says what to write. See `examples/collections/sorting.zm` (#39).
- **`print` is Python's `print`, with `end=` and `flush=`.** `print(i, end=" ")` ends with a space instead of a newline, and `print("loading", end="", flush=True)` writes the text out right away, as in Python; `flush=` takes any `bool`. `io.flush()` does the same on its own. `println` is the same as `print`, but always ends the line, so `println(x, end="")` is an error that points to `print` (#3).
- **Tuples compare with `<`, `<=`, `>`, and `>=` item by item, as in Python.** The first item that differs decides, so `(1, "b") < (1, "c")` is `True`, and a key can return a tuple to sort by several things: `people.sort(key=fn(p): (-p.age, p.name))` sorts by age, oldest first, then by name. A list of tuples takes `sorted(xs)`, `xs.sort()`, `min(xs)`, and `max(xs)` without a key. Items can be numbers, `bool`, `string`, other tuples, or structs that define the operator, such as `__lt__`. An item without an order is an error that names it, such as `item .1 is [i64], which has no order`. Type errors also write tuple types as you do, `(i64, string)`, instead of `(Int, Owned)` (#66).

### Fixes

- **A string constant can be indexed, sliced, and looped over**: with `const DIGITS = "0123456789"`, `DIGITS[3]`, `DIGITS[2:5]`, `DIGITS.upper()`, and `for ch in DIGITS` compile. They used to be reported as errors.
- **A struct that contains itself is reported where it's declared, with the fix**: `every Node holds another Node in next, without end; write next: [Node] instead, a list that can be empty`. The error used to have no position and no suggestion.
- **Constants follow the same number rules as the rest of a program.** `const RATE: f64 = 1` and `const ROOT = 2 ** 0.5` work. `2 ** -1`, `2 ** 63`, and `7 // 0` in a constant say what's wrong and what to write instead.
- **Numbers match Python to the last digit in more places.** `1.0 // 0.1` is `9.0`, not `10.0`, because `//` and `%` on `f64` use Python's algorithm. `/` between integers beyond 2^53 rounds once instead of three times. Comparing an integer with an `f64` uses the exact values, so `9007199254740993 == 9007199254740992.0` is false. `sum` of floats compensates for rounding, as in Python 3.12 and later: `sum([0.1] * 10)` is `1.0`. `min` and `max` of a list with NaN pick the same item as Python.
- **An `f64` variable that starts as a whole number keeps its decimals.** After `let mut total: f64 = 0`, `total += 0.5` left `total` at `0.0`, because the generated C declared the variable as an integer. The same went for assigning a whole number later.
- A list, dict, or tuple that starts with `None` can be an argument: `f([None, 1])` stopped the compiler with an internal error.
- `json.decode` and `json.encode` work with a generic struct that has an `Option[T]` or another generic type as a field. They used to report that `Option[string]` can't be converted.
- A generic struct whose field needs a larger version of itself, such as `more: [Node[[T]]]` in `struct Node[T]`, is reported. The compiler used to hang.
- `match` and `if` used as a value failed in the C compiler when the first arm was a borrowed string and another was a new one, such as `Named(n): n` followed by `Empty: "none"`.
- Some powers of two printed one digit more than needed, such as `7.1202363472230444e-307` for `7.120236347223045e-307`. Every `f64` now prints as in Python.
- On ARM, `a * b + c` could round once instead of twice, so the last digit differed from other platforms. Every platform now gives the same result.
- Long call chains compile in time. Each call in `line.strip().split(",")[0].strip().split(";")[0]...` used to multiply the time to check the expression: four of these pairs took more than 20 seconds. Eight now take 0.2 seconds.
- A comprehension can use a string from outside it in every round: `[name for _ in range(3)]`, `{k: name for k in keys}`. It used to fail with "loop moves value".
- After `xs.pop(i)` inside `for i in range(n)`, where `n = len(xs)`, reading `xs[i]` past the new end returned an old value instead of stopping. It now stops with `list index out of bounds`.
- **`let m = &n` of a number, a boolean, or another value that's read by copy compiles.** The generated C didn't.
- `==` on lists, tuples, and maps now uses the `__eq__` that a struct inside them defines. It used to compare the fields and ignore the method (#67).
- **A standard library call inside a formatted placeholder compiles.** `f"{math.sqrt(2.0):.3f}"` failed in the C compiler unless the program called `math.sqrt` somewhere else too, because the generated C left the function out.
- **`xs == []`, `[] == xs`, and `xs != []` compile.** The checker accepted them, but the generated C had an array of length zero and didn't compile. An empty `[]` or `{}` now takes its type from the other side of the comparison.
- **`zam check` no longer slows down with the number of types in a program.** Finding a struct by its internal id hashed the name of every struct, for almost every expression. On the development machine, checking `examples/apps/ledger` with a release build went from 36.0 s to 0.73 s, `examples/apps/todo` from 8.5 s to 0.34 s, and `examples/apps/notes` from 8.3 s to 0.27 s. `zam build`, `zam run`, and the editor gain the same, because they check first.
- **Errors inside a generic copy with two or more type arguments are translated into Chinese.** `total[i64, string]: type mismatch` stayed in English, because the space after the comma made the name look like part of the sentence. It now reads `total[i64, string]：类型不匹配` (#65).
- **`true < false` and the other comparisons work on `bool` values**, with `false < true` as in Python. They used to report a type mismatch, while `xs.sort()` already sorted booleans that way. `true + 1` is still an error (#39).
- **Methods with double-underscore names, such as `__lt__` and `__str__`, work from other modules without `pub`**, as in Python, where they belong to the operators and built-ins that call them. `sorted(apps, key=fn(a): a.version)` compares the keys inside the standard library, which used to report `private method Version.__lt__` (#39).
- **A mistake inside a lambda passed to a generic function is reported as itself.** `apply(&p, fn(q): q.nme)` used to report `cannot infer R for apply`; it now reports `unknown field nme`. When two arguments give the same type parameter different types, as in `apply(&s, &p, fn(q): q.name)`, the error says so: `x and y of apply have the same type T, but x is string and y is P` (#39).
- **`std/zlib` dynamic Huffman tables are complete and interoperable.** `huff_lengths` now rebalances clipped code lengths until the Kraft sum equals `2^max_bits` (not only `<=`), so `compress` / `deflate` / `gzip_compress` streams inflate with system zlib and Pillow. `build_huff` rejects incomplete prefix codes unless the maximum length is 1, matching zlib's `inflate_table`. Dynamic blocks with no matches emit a dummy distance code, and a single code-length symbol gets a second length-1 dummy so the code-length alphabet stays complete (#35).
- **`copy()` works on borrows of plain structs, enums, and tuples.** `copy(&items[0].flag)`, `copy(&pts[i])`, `copy(&m["k"])`, and `copy(p)` for a parameter `p: &Pt` used to pass the check and then fail in the C compiler, because the generated code assigned a pointer to a value. They now copy the value. A generic `fn first[T](xs: &[T]) -> T: copy(&xs[0])` also works when `T` is `i64`, `f64`, or `bool` (#33).
- **`len(rows[0])`, `x in rows[0]`, and `sum(items[i].vals)` work.** `len`, `sum`, `sorted`, one-argument `min` and `max`, and `in` / `not in` used to report `cannot move a list or map out of rows[..]` when given an inner list or map, so you had to write `rows[0].len()`. They now read the inner container in place, as the method form does. Passing `rows[0]` to a parameter that takes the list by value is still an error, because it moves the row (#52).
- **Seven runtime errors now have their Chinese text**: `list.remove(x): x is not in the list`, `called unwrap on Option.None`, `byte must be in range(0, 256)`, `negative count`, the fill-character error of `ljust`, `rjust`, and `center`, and the errors about copying an interface value or a C handle. With `ZAMAK_LANG=zh` they used to print in English. A test now checks that every runtime error has a translation (#55).
- **`std/ui` windows on Windows have sharp text at display scaling above 100%.** Programs didn't declare DPI awareness, so at 125% or 150% Windows drew the window at 96 DPI and stretched it, which blurred text and controls. The embedded manifest now declares system DPI awareness, which is what libui-ng's drawing and layout expect (#56).
- **A character of a string, `s[i]`, works as an argument and as a method receiver.** Passing `s[i]` to a `&string` parameter, as in `show(s[i])` or `int(s[i])`, stopped the compiler with an internal error, and `s[i].upper()` reported `s is not a list or map` (#52).
- **`std/datetime` keeps years from 1 to 9999, as in Python.** `datetime.date(0, 1, 1)` used to give `0000-01-01`, and `date_from_iso("+123-01-01")` read the year as 123. Now `date` and `datetime` fail with `year 0 is out of range (1..9999)`, ISO text takes ASCII digits only, with two digits for each of the hour, minute, and second and a time zone below 24 hours, and arithmetic that goes past the range stops the program with `date value out of range`, like Python's `OverflowError` (#50).
- **No `std/ui` callback runs after `ui.quit()`.** On Linux, a timer callback that took longer than its interval could run once more after it called `ui.quit()`, because GTK quits only when the event loop is idle and a due timer comes first. Windows didn't do this. Now `ui.quit()` and closing the window stop all callbacks right away on every platform (#58).
- **Type errors write generic types as you do.** A mismatch with a generic type said `Option[Int]` or `Option[Owned]`, the compiler's internal names, and now says `Option[i64]` and `Option[string]`; editor hovers changed the same way. Returning or assigning a struct of the wrong type said only `struct type mismatch`, and now says `type mismatch: this value is Point, but Line is expected` (#61).
- **`std/datetime` writes the seconds of a UTC offset.** An offset such as Shanghai's local mean time before 1901, `+08:05:43`, printed as `+08:05` in `isoformat()` and `+0805` in `strftime("%z")`, which dropped the seconds. They now print as `+08:05:43` and `+080543`, as in Python (#60).
- **Errors inside a generic function from another file point at your call.** When `json.decode`, `json.encode`, or a generic function in another module of your project failed for the type you gave it, the error showed your file with a line number from the other file (`main.zm:138:5` in an 8-line file), or line `1:1`. It now points at the statement in your code that called the function, and starts with the call's type, as in `json.decode[ui.Label]: ui.Label has private fields, so only std/ui can build it`. The message `type mismatch: fn(i64) -> i64 cannot be converted to or from JSON` also has its Chinese text now (#59).

## 0.2.3

Released 2026-12-03.

This release adds pure-Zamak `std/zlib`, `std/image`, and `std/csv` standard library modules, native canvas image drawing across Windows, macOS, and Linux, expanded `std/widgets` controls and easing helpers, multi-line triple-quoted strings, explicit call-site type arguments, `Option[T]` convenience methods, stateful `std/http` server handlers with `Response.url`, moved-value drop elision in C code generation, and reliability fixes for bare Git mirrors and concurrent build caches. Nothing breaks: programs that built with 0.2.2 build the same way.

- **Pure-Zamak `std/zlib`, `std/image`, and `std/csv`.** `std/zlib` implements CRC-32, Adler-32, DEFLATE (`deflate`/`inflate`), zlib (`compress`/`decompress`), and gzip (`gzip_compress`/`gzip_decompress`). `std/image` provides an RGBA8 `Image` with PNG and baseline JPEG codecs (`new`, `from_rgba`, `load`, `save`, `decode`, `encode_png`/`decode_png`, `encode_jpeg`/`decode_jpeg`), plus `crop`, `resize` (bilinear), `flip_horizontal`, `flip_vertical`, `fill`, `get_pixel`, and `set_pixel`. `std/csv` parses and formats RFC 4180 CSV (`parse`, `parse_dicts`, `format`, `format_dicts`, `read`, `read_dicts`, `write`) with custom delimiters.
- **Native canvas bitmaps and expanded `std/widgets`.** `Painter.draw_image` and `Painter.draw_image_fit` paint RGBA8 `bytes` buffers natively through Direct2D on Windows, CoreGraphics on macOS, and Cairo on Linux. `std/widgets` adds `draw_text_field`, `draw_tabs`/`tab_at`, `draw_dropdown`/`dropdown_item_at`, `draw_tooltip`, `draw_table`/`table_row_at`, `draw_image_box`, and easing/interpolation helpers (`clamp01`, `lerp`, `ease_in`, `ease_out`, `ease_in_out`, `ease_out_cubic`, `ease_in_out_cubic`). See `examples/values/image_csv.zm` and `examples/ui/image_preview.zm`.
- **Multi-line triple-quoted strings, `Option[T]` methods, and explicit type arguments.** `"""..."""`, `r"""..."""`, and `b"""..."""` can span multiple lines while keeping newlines and interior indentation intact (`zam fmt` preserves interior and closing lines verbatim). `Option[T]` adds `is_some()`, `is_none()`, `unwrap()`, and `unwrap_or(fallback)`. Calls also accept explicit type arguments in brackets before arguments (`f[T](x)`, `obj.m[U](x)`, and `thread.spawn[T](work, args...)`), such as `json.decode[User](text)?`.
- **`std/http` improvements.** `http.Response` records `url` with the final URL after redirects. `http.serve_with` and `http.serve_one_with` let request handlers borrow per-worker copied state and fail with `?`/`fail` (mapped to HTTP 500 responses).
- **Performance, editor support, and reliability.** C code generation now tracks moved-out owned locals and elides redundant cleanup drops at scope exits (on `binarytrees` in the Windows GCC comparison suite, inner compute time dropped 7.2% from 291.1 ms to 270.1 ms and outer runtime from 306.7 ms to 294.2 ms, with binary size down 575 B). `package::git_bare` passes `--git-dir` so bare repository mirrors work under `safe.bareRepository = explicit`, and `native_cached` claims `.sha256` atomically and reuses intact entries written concurrently by another process. The Zed tree-sitter grammar tightens single-line vs indented block rules and adds 0.2.3 syntax alongside VS Code TextMate syntax updates.

## 0.2.2

Released 2026-11-29.

This release adds Zed editor support, hides console windows and sets custom icons on Windows
desktop apps, adds `fs.open_folder` to open existing directories safely, and fixes Windows
`std/process` output decoding and child console windows. Nothing breaks: programs that built
with 0.2.1 build the same way.

- **Zed extension.** `editors/zed` adds Zamak to the Zed editor: a tree-sitter grammar highlights
  `.zm` files and drives the outline and folding, brackets and quotes close as you type, a line that
  ends with `:` indents the next one, and `elif` and `else` line up with their `if`. It starts
  `zam lsp` from your shell's `PATH` for diagnostics, completion, hover, go to definition, and
  formatting. Install it with **zed: install dev extension**. CI parses every `.zm` file in the
  repository with the grammar, so a syntax change that the grammar doesn't follow fails the build.
- **No console window and your own icon.** A desktop program no longer needs the black terminal that
  Windows opens next to it. Write `[app]` with `console = false` and `icon = "assets/app.ico"` in
  `zam.toml`, or run `zam build --noconsole --icon assets/app.ico`. The icon must be a `.ico` file
  (anything else is an error), and a program without a console no longer stops when it prints. Both
  settings apply on Windows only; other systems print a `NOTE` and build as before.
- **`fs.open_folder` and Windows `std/process` fixes.** `fs.open_folder(path)` opens an existing
  folder in the system file manager and returns an error if the path is missing, invalid, or not a
  directory, without ever creating directories. On Windows, `std/process` now decodes captured
  `stdout` and `stderr` from the system ANSI code page (such as CP936/GBK) to UTF-8 while keeping
  valid UTF-8 unchanged, and hides child console windows by default when `capture=true` or inside
  a `--noconsole` program (pass `capture=false, show_console=true` when debugging).

## 0.2.1

Released 2026-10-30.

This release answers the first round of feedback from people using Zamak. The VS Code extension now
finds `zam` however you installed it, `input()` reads a line as `println` writes one, structs can
define operators, times subtract into a `TimeDelta`, and `std/bigint` adds integers of any size.
Nothing breaks: programs that built with 0.2.0 build the same way.

- The VS Code extension finds `zam` when you installed it with npm. Before, it looked only for a
  program named `zam` on `PATH`, and on Windows npm installs a `zam.cmd` wrapper that VS Code
  can't start, so there was no completion. It now starts the compiler inside npm's package, also
  looks in npm's global packages, the install scripts' folders, and Cargo's, and starts the
  language server by itself when **Install with npm** finishes.
- `input()` and `input(prompt)` read a line of input with no import, as in Python, so reading is
  as easy as printing. The prompt appears without a newline, and the line comes back without its
  line ending. If the input ends first, the program stops with an error, as an uncaught
  `EOFError` does; use `io.read_line` to read until the input ends.
- Using `?` in a function that can't fail now says so and suggests the fix, such as declaring
  `-> !string`, and names the function the way you wrote it (`int`, `fs.read`) instead of its
  internal name (`std/string:parse_i64`). The message was also missing its Chinese translation.
- Structs can define operators with Python's method names: `a + b` calls `a.__add__(b)`, and
  `__sub__`, `__mul__`, `__truediv__`, `__floordiv__`, `__mod__`, `__lt__`, `__le__`, `__gt__`,
  `__ge__`, `__eq__` (with `!=` as its opposite), and `__neg__` work the same way. Using an
  operator a struct doesn't define names the method to add.
- `end - start` on two `DateTime` values gives a `TimeDelta`, as Python's `timedelta` does, with
  `days`, `seconds`, `microseconds`, and `total_seconds()`. It counts whole microseconds, so nothing
  is rounded. `datetime.timedelta(days=1, hours=2)` makes one, `t + delta` and `t + -delta` move a
  time, and `<`, `==`, and the other comparisons compare the actual moments, even across time zones.
  `Date` values subtract and compare the same way.
- `fn __str__(&self) -> string` decides what `println(x)`, `str(x)`, and `f"{x}"` show for a struct,
  as in Python. A `TimeDelta` now prints as Python's does, such as `2 days, 1:30:15.500000`.
- `std/bigint`: integers of any size, as Python's `int`. `bigint.parse(text)` and `bigint.from_int(n)`
  make one, and `+`, `-`, `*`, `//`, `%`, `-x`, comparisons, `pow`, `abs`, and `to_int` work on it.
  Results are exact, `//` rounds down as in Python, and `println` shows the digits.
- Fixed: checking a long expression took twice as long for each extra term, so `a + b + ...` with
  22 terms took 20 seconds and 40 terms never finished. It's now linear: 300 terms check in a
  fraction of a second. Very deep expressions no longer overflow the stack either.
- Type errors name the types you wrote: `this value is i64, but P is expected` instead of
  `string type mismatch`, and `P` instead of `main:P`.

## 0.2.0

Released 2026-10-24.

0.1 could compute things and print them. 0.2 is about the programs it couldn't write yet: one that
calls a web API, keeps data in a database, reads command-line options, or opens a window. Most of
what's new came from writing four real programs in Zamak and fixing whatever got in the way. They're
in `examples/apps/`: a multithreaded link checker, a to-do list, a notes REST service on SQLite, and
a desktop ledger.

A small program that uses three of the new modules:

```zamak
use std/cli
use std/env
use std/http
use std/json

struct Options:
    repo: string

struct Repo:
    full_name: string
    stargazers_count: i64

fn main() -> !string:
    let o: Options = cli.parse_or_exit(env.args())
    let r = http.get(f"https://api.github.com/repos/{o.repo}", headers={"User-Agent": "zamak"})?
    let repo: Repo = json.decode(r.text()?)?
    println(f"{repo.full_name} has {repo.stargazers_count} stars")
```

### Upgrading from 0.1

Three changes can break existing code.

- `xs.remove(i)` used to remove the element at index `i`. List methods now mean what they mean in
  Python: `remove(x)` removes the first element equal to `x`, and `pop(i)` removes and returns the
  element at `i`. On a `[i64]`, `xs.remove(0)` still compiles but now looks for the value 0, so
  search your code for `.remove(` and change the index calls to `pop`. If the value isn't in the
  list, the program stops with an error, as Python raises `ValueError`.

  ```zamak
  let mut names = ["Ada", "Grace", "Ada"]
  let first = names.pop(0)   # was names.remove(0)
  names.remove("Ada")        # removes the first "Ada" that's left
  ```

- `Json.Number(f64)` is now two variants, `Json.Int(i64)` and `Json.Float(f64)`. `1` and `1.0` keep
  their types through `loads` and `dumps`, and an integer too large for `i64` is an error instead
  of a rounded float. A `match` arm on `Json.Number(n)` becomes two arms.

- A list literal of integers without an annotation is now a list, as in Python. `let xs = [3, 9, 4]`
  used to make a fixed-size array, which couldn't grow, couldn't be passed to a `&[i64]` parameter,
  and didn't work with `sum` or `sorted`. Now `xs.append(5)`, `sum(xs)`, and `largest(xs)` all work.
  Like any list, it moves on assignment, so `let b = xs` leaves `xs` unusable. If you need a
  fixed-size array, write its length in the type: `let grid: [i64; 9] = ...`.

The build cache format changed too, so the first build after upgrading compiles everything again.

### Language

- Default and keyword arguments, as in Python: `fn connect(host: &string, port: i64 = 80)`, then
  `connect("a", timeout=1.5)`. A default can be a constant, `Option.None`, or a list or map of
  constants such as `tags: &[string] = []`. Each call gets a fresh default, so calls never share
  one mutable list. Methods take keyword arguments too, and `Point(x=1, y=2)` builds a struct.
- Sets. `{1, 2, 3}` has the type `{i64}` and supports `add`, `remove`, `in`, `union`,
  `intersection`, `difference`, `issubset`, and `sorted(s)`.
- Interfaces. `interface Shape:` lists methods, and any type that has them satisfies it. You don't
  write an `impl`. Use one as a type to keep different types in one list (`[Shape]`), or as a bound
  (`fn total[T: Shape]`), which compiles once per type.
- `bytes` for raw data. `b"GIF\x89"`, `s.encode()`, and `b.decode()` work as in Python, indexing gives
  an integer from 0 to 255, and storing anything outside that range stops the program.
- More string literals: raw strings `r"\d+"`, triple-quoted strings `"""say "hi" now"""`, and the
  escapes `\xNN`, `\0`, `\uXXXX`, and `\UXXXXXXXX`. Interpolation takes any expression, including
  string literals and slices: `f"{d["key"]} {s[:5]}"`.
- Module constants can be lists and maps. `const NAMES = ["Food", "Home"]` works with `for`,
  indexing, methods, and `&` arguments.
- `?` and `catch` work after method calls and chains, as in `line.parse_i64()?` and
  `buf[:n].decode() catch e: "?"`. A multi-line `catch` block can end with a value, `[]` and `{}`
  work as fallbacks, and `catch` blocks can nest.
- A struct, enum, or tuple that holds only numbers, booleans, and other plain values is copied on
  assignment, like a number, so `let b = a` leaves `a` usable.
- Fewer annotations. A list literal of strings, floats, structs, or lists knows its type
  (`let names = ["Ada", "Grace"]`). A type parameter that appears only in the return type is read
  from the annotation, for functions and methods alike: `let q: thread.Queue[i64] = thread.queue()`.
- `match` on the result of a call gives each arm its own copy, so you can change or move it:
  `match jobs.get(): Some(job): done.append(job)`. `match` on a variable still borrows.
- More everyday code compiles: indexing, slicing, and field access on a call result
  (`line.split(",")[0]`, `user().name`), methods on struct literals and on parenthesized values
  (`(a + b).upper()`), `let arg = args[i]` for a string element, and moving a field out of a
  struct you own.
- `kept fn(...)` marks a parameter whose function is stored for later. It only accepts functions
  that don't capture local variables.

### Standard library

New modules, named after their Python counterparts:

| Module | What it does |
| --- | --- |
| `std/http` | Requests in the style of `requests`: `http.get`, `http.post`, `http.post_json`, with `params`, `headers`, `timeout`, and redirects. `http.serve` handles requests on several threads (`workers=n`). `quote`, `unquote`, `parse_query`, and `urljoin` match `urllib.parse`. |
| `std/net` | TCP connections and listeners that close when they go out of scope, plus `start_tls` and `accept_tls`. |
| `std/json` | `loads` and `dumps`, and `json.encode` / `json.decode` for any struct, list, map, `Option`, or enum. A decode error names the path, such as `[0].tags[1]`. |
| `std/sqlite` | SQLite 3.54.1, built into `zam`. `db.query` reads rows straight into structs, and integers keep every digit. |
| `std/cli` | Declare a struct and `cli.parse(args)` fills it from the command line. Field types decide how options are read; `--help` comes for free. |
| `std/thread` | `thread.spawn(work, args...)` and `join()`, in the style of `executor.submit`. `thread.Queue[T]` carries values between threads. Threads share nothing that can change. |
| `std/datetime` | `Date` and `DateTime`, `today()`, `now()`, ISO parsing, `strftime`, and time zone offsets. |
| `std/process` | Run a program and read its output: `run`, `call`, `check_output`. |
| `std/re` | Regular expressions on a linear-time engine, so no pattern can hang your program. No backreferences or lookaround. |
| `std/hashlib`, `std/base64`, `std/bytes` | SHA-256, SHA-1, MD5, and HMAC-SHA256; Base64; `from_hex`, `hex`, and `zeros`. |

HTTPS works out of the box. `zam` carries Mbed TLS 3.6 and checks certificates against the
system's root store (or `SSL_CERT_FILE`). `http.serve` takes `cert_file` and `key_file` to serve
HTTPS.

Smaller additions: string methods `rfind`, `removeprefix`, `removesuffix`, `capitalize`, `title`,
`center`, `zfill`, `isupper`, `islower`, `find(sub, start)`, and a fill character for `ljust`,
`rjust`, and `center`; `append` on lists; `read_bytes`, `write_bytes`, and `append_bytes` in
`std/fs`; `env.program()` for the program's name; `json.shape(sample)` for libraries that read data
by type. Part of the standard library is now written in Zamak itself and compiled with your program.

### Desktop apps

`std/ui` builds windows with each system's own controls: Win32 on Windows, AppKit on macOS, and
GTK 3 on Linux. It has labels, buttons, entries, text areas, check boxes, drop-down lists, option
buttons, sliders, spin boxes, progress bars, tables, tabs, forms, grids, and file and message
dialogs. The program's state is a struct you pass to `app.run`, and handlers receive it as `&mut`.

When the built-in controls aren't enough, `ui.canvas()` lets you draw your own. The `Painter` draws
paths, rounded rectangles, circles, gradients, and text, and `app.on_mouse` and `app.on_key` bring in
mouse and keyboard input.
`std/widgets` is a set of controls drawn this way (switches, sliders, progress rings, line and bar
charts, cards, and badges) in light and dark themes. They're plain Zamak, so you can copy one and
change it. See `examples/ui/widgets.zm`.

### Calling C

- `extern type Db: "sqlite3", close = sqlite3_close` declares a C pointer that Zamak closes exactly
  once. C functions return it as `Option[Db]`, where NULL is `None`.
- `[native] headers` compiles calls against the library's own header, so `int` and `size_t`
  parameters work without a wrapper.
- `[native]` also compiles C++ and, on macOS, Objective-C, and `frameworks = ["Foundation"]` links
  macOS frameworks. Native sources compile in parallel.

### Builds and tools

- Rebuilds are faster. `zam` remembers which C compiler it found, so a build where nothing changed
  takes about 4 ms on Windows, down from about 100 ms.
- Builds leave one CPU core free and run the C compiler at below-normal priority, so a cold build no
  longer makes the desktop stutter.
- Prebuilt compilers for two more platforms: macOS on Intel and Linux on arm64, from npm and the
  install script.
- `THIRD-PARTY-NOTICES.md` lists the licenses of the bundled Mbed TLS, libui-ng, and SQLite, and
  ships in every package. If you distribute a program that uses HTTPS, TLS, or `std/ui`, include the
  matching notice with it.
- The Zamak Book has a new appendix, "How Zamak works". It follows a program from source to
  executable and shows the C it turns into, how memory is freed, and how the build cache decides
  what to rebuild.

### Fixes

- On Windows, builds running at the same time could report `corrupt cache entry`. Under load, MSVC's
  multithreaded code generation sometimes produced different instructions for the same C file, so
  `zam` now compiles each file on one code generation thread.
- On Linux, a window's only child (such as a canvas) filled just its natural width instead of the
  window. Changing a table's rows from code also triggered `on_change`. Both now behave as they do
  on Windows and macOS.
- `datetime.now()` and other local-time functions could return the wrong offset when several threads
  called them at once.
- A `CC` wrapper script that adds flags, such as `exec gcc -fsanitize=thread "$@"`, shared cached
  objects with plain `gcc`. An empty `CC` now means the default compiler, as in `make`.
- `obj.method(x)?` crashed the compiler when the method's type parameter had the same name as
  another type's, such as `T`.
- `catch` inside an argument that's passed by reference, as in
  `int(env.var("PORT") catch e: "8080")`, was rejected.
- Clearer errors: assigning a list to a string variable reports a type mismatch instead of a borrow
  error, and `let x = f()` where `f` returns nothing says so.

## 0.1.1

Released 2026-10-19.

A packaging fix, published the same day as 0.1.0. Nothing in the language changed, so programs
and caches from 0.1.0 carry over unchanged.

- **`zam upgrade` now prints the correct package name.** The 0.1.0 binaries told you to run
  `npm install -g zamak`, which is not the published package. It now prints
  `npm install -g @veyralux/zamak`.
- **The VS Code extension is told the real package name too**, so its one-click install and its
  "install with npm" hint point at a package that exists.
- **The benchmark gained two size profiles.** `bench/compare` used to force `CC=gcc`, so its
  reported binary size was the gcc number; on Windows the shipped compiler uses MSVC, which links
  the C runtime statically and produces a much larger file. `run.py` can now measure both
  (`zamak-msvc`) and a maximally stripped Rust build (`rust-min`) for comparison.
- **The README's size claims are stated per platform** instead of quoting a single number.

## 0.1.0

Released 2026-10-19.

The first release: a statically typed language with Python-shaped syntax that compiles to a
standalone native executable, together with the `zam` toolchain, a VS Code extension, and an
MCP server for AI coding agents.

### Language

- **Indentation-based blocks**, like Python. A line ending in `:` opens a block; `pass` writes an
  empty one. Combine conditions with `and`, `or`, and `not` following Python's precedence.
- **Static types** with inference: `i64`, `f64`, `bool`, `string` (UTF-8), structs, enums,
  fixed arrays `[i64; N]`, lists `[T]`, maps `{K: V}`, tuples, and `fn(...) -> T`.
- **Ownership and borrow checking without a garbage collector.** Values move on assignment,
  `&` and `&mut` borrow for one call, and closures may not outlive the variables they use.
- **Errors are values.** A function returns `T!E`; `fail` returns an error, `?` propagates it, and
  `catch e:` handles it in place.
- **Generics** for functions (`fn largest[T](items: &[T]) -> T`) and for structs and enums
  (`struct Stack[T]`). Each call site gets a version specialized to its types. Built-in `Option[T]`.
- **Structs and enums with methods**, `match` with payload bindings and literal arms, and struct
  literals that name every field.
- **Closures and function values**: `fn(i64) -> bool`, anonymous `fn(x): x * 2`, functions declared
  inside a function, and lists or maps of functions.
- **UTF-8 strings** with interpolation: `"{name}"`, `"{a + b}"`, `"{xs[0]}"`, `"{{"` for a literal
  brace, and Python string methods on literals such as `"a,b".split(",")`.
- **Format specifiers in interpolation** (new in this release): `f"{ratio:.3}"`, `f"{n:>5}"`,
  `f"{name:*^7}"`, `f"{count:03}"`, and `f"{x:08.2}"`, following
  `[[fill]align][width][.precision]`. A precision is only accepted for `f64`, so an `i64` is an
  error instead of a silent rounding.
- **Recursive functions inside a function** (new in this release): a `fn` declared in a function
  body may call itself. Mutual recursion, where the two functions call each other, is still not
  supported; declare those at the top level.
- **Methods on a generic type may declare their own type parameters** (new in this release), such as
  `fn map[U](&self, f: fn(T) -> U) -> U`. `U` is inferred from the arguments at each call.
- **Tests and assertions**: `assert cond, "message"` and `test_...` functions that `zam test` runs
  one process each.
- **Modules and packages**: every file is a module, `pub` exports it, `zam.toml` declares
  dependencies, and `zam.lock` pins Git dependencies to a commit for reproducible offline builds.
- **C libraries**: declare `extern fn sqrt(x: f64) -> f64` and list C sources, includes, and
  libraries in a `[native]` section of `zam.toml`.
- **Standard library**: `std/string`, `std/io`, `std/fmt`, `std/fs`, `std/path`,
  `std/env`, `std/math`, `std/time`, and `std/random`, plus Python's `len`, `str`, `int`, `float`,
  `abs`, `min`, `max`, `sum`, and `sorted` with no import.

### The `zam` command

- `check`, `build`, `run`, `test`, and `fmt` for the edit loop; `new` to create a project;
  `add`, `remove`, `update`, `search`, and `publish` for packages; `doc`, `lsp`, `mcp`, `upgrade`,
  and `demo`.
- **Every module is cached by content**, so building the same code twice compiles it once, and
  changing one module rebuilds only that module and its dependents. `zam check` on a 5,000-line
  project takes under 0.1 s.
- **`zam doc` is new in this release.** It turns `pub` declarations and the `#` comments above them
  into a single self-contained HTML API page (no JavaScript, light and dark), listing fields,
  enum variants, and methods under their type. `zam doc . site` picks the output folder.
- **Bilingual messages.** `--help` lists every subcommand with a description in both languages, and
  the choice follows `ZAMAK_LANG`. Diagnostics, suggestions, and the runtime panics of compiled
  programs (index out of bounds, division by zero, missing key, and so on) are all translated.
- **Steadier diagnostic codes.** Errors no longer carry a redundant `main:` prefix in single-file
  mode, real counterexamples never fall through to the catch-all ZM999, and the codes and their
  fixes are documented in the Book's appendix and served to AI agents over MCP.

### Editor support

- Syntax highlighting, comment toggling, bracket pairing, and automatic indentation after `:`.
- Diagnostics as you type, including unsaved changes, completion, hover, go to definition, and
  Format Document, all from `zam lsp`.
- **Signature help** while typing a call, showing the parameter list and highlighting the argument
  you are on, for local functions, imported functions, struct methods, and the standard library.
- **Rename** and **Find All References** for names in the current file. Text with the same name
  inside comments and strings is left alone.
- **Completion after `x.`** uses the type the checker inferred rather than guessing from the name,
  falling back to the old behavior while the file does not yet check.
- **One-click install.** When `zam` is not on `PATH`, the extension offers **Install with npm** and
  a command to look for the compiler again. The status bar shows the `zam` version in use.

### AI coding agents

- `zam mcp` speaks the Model Context Protocol on stdio and offers **eight tools**: `check`, `build`,
  `run`, `test`, `format`, `explain`, `docs`, and `hover` (new in this release), which returns the
  type or signature at a file, line, and column.
- **MCP resources** (new in this release): `zamak://reference` serves a one-page language reference
  and `zamak://diagnostics` the table of error codes, so an agent can read the language without
  shelling out.
- `.agents/skills/zamak/SKILL.md` and `zam new --template ai` cover the same ground for agents that
  read the repository.
- Measured on the offline benchmark in `bench/ai` and on live models: all 24 Zamak programs across
  three models were solved, 19 of them on the first try. The most common first-try failure is a
  missing `use std/string`, which the diagnostic names directly.

### Performance

Zamak compiles through C11 into a standalone native executable, so there is no runtime to ship and
no garbage collector to pause. On the comparison suite it runs in the same range as C on the
compute-bound programs while checking integer overflow and array bounds by default, and it produces
small executables with a small memory footprint. Builds stay fast because every module is cached by
content. The charts, the current numbers, and the method are in [README.md](README.md),
[docs/PERFORMANCE.md](docs/PERFORMANCE.md), and [bench/compare](bench/compare/README.md).

### Notes

- Threads, networking, a REPL, and a debugger are not implemented yet. `zam check` reports an
  unsupported construct rather than compiling it into incorrect code.
- This release removes an unused 1.7 MB legacy logo from `ico/`.

## 0.1.0-rc.1

The first public preview. It shipped the language as described above, the package index, the C
interop layer, and the `zam lsp` server. Everything under "new in this release" above landed after
this preview.

---

## 0.3.0（中文）

2026-12-26 发布。

除了少数例外，像 Python 的代码现在要么得到和 Python 一样的结果，要么被 `zam check` 拒绝并告诉你怎么写。推导式、`print`、
`x is None`、`a, b = b, a`、`xs[::2]`、字段默认值，以及 Python 的大部分字符串、字典、集合和 `math`
函数都能用了，值打印出来也和 Python 一样。

```zamak
struct Player:
    name: string
    team: string | None = None
    scores: [i64] = []

fn best(players: &[Player]) -> Player | None:
    max(players, key=fn(p): sum(p.scores), default=None)

fn main():
    let players = [Player("Ada", "red", [3, 9]), Player("Bo", scores=[7]), Player("Cy", "red", [1, 2, 8])]
    let mut teams: {string: [string]} = {}
    for p in players:
        teams.setdefault(p.team or "no team", []).append(p.name)
    print(teams)

    let first = best(players)
    if first is not None:
        print(f"{first.name:<6}{sum(first.scores):>4}", first.team, first.scores[::-1])
    print({p.name: len(p.scores) for p in players if 0 < len(p.scores) <= 2})
```

```text
{'red': ['Ada', 'Cy'], 'no team': ['Bo']}
Ada     12 red [9, 3]
{'Ada': 2, 'Bo': 1}
```

我们让 587 种表达式分别在 Zamak 和 CPython 3.13 里运行，每种用许多输入。其中 51 种编译时就被拒绝，18 种能编译
但有结果不同：14 种是 `upper`、`isdigit` 这类方法遇到 ASCII 以外的文字，其余的列在
[附录 A](https://zamak.veyralux.org/zh-CN/appendix-python.html)。

AI 助手可以用 `zam docs` 或通过 MCP 查语言的写法，不用先读完整本参考。

**0.2.3 有两个会给出错误结果的缺陷**，在用它的话请升级。`xs.pop(i)` 之后读 `xs[i]`，越过新的末尾时可能
得到旧值而不是停下；写了 `let mut total: f64 = 0` 之后，`total += 0.5` 会丢掉小数。

### 从 0.2 升级

先对项目运行 `zam check`。影响旧代码的改动大多会报错，并说明怎么写：

- 只有 `f"..."` 才插值。用了 `{name}` 的字符串前面要加 `f`。
- 对字典写的 `for k, v in d` 改成 `for k, v in d.items()`，对列表写的 `for i, x in xs` 改成
  `for i, x in enumerate(xs)`。
- `json.dumps` 和 `json.encode` 会失败，要加 `?` 或 `catch`。
- `f64` 上的 `{x:.2}` 改成 `{x:.2f}`。

下面这些不报错，但会改变程序的行为：

- **打印的文字**：`true` 变成 `True`，`["it"]` 变成 `['it']`，`Point(x: 1, y: 2)` 变成
  `Point(x=1, y=2)`，`Option.None` 变成 `None`，`0.00001` 变成 `1e-05`，`{name:6}` 里的文字改为靠左。
  有别的程序读这些输出时请检查一下。JSON 里只有特别大和特别小的数写法有变化。
- **一条语句里几次调用的先后**同 Python，例如 `xs[f()] = g()`。
- `s.split("")`、`math.sqrt(-1)` 这类在 Python 里会报错的调用，会让程序停下。

升级后第一次构建会把所有东西重新编译一遍。

### 不兼容

- **结构体里没有东西会调用的双下划线方法会报错**，例如 `__iter__`、`__hash__`、`__repr__`。以前能编译，但不起作用。决定显示内容的方法叫 `__str__`；其他的换个普通名字，自己调用。
- **求值的先后同 Python。** `xs[f()] = g()` 先调用 `g` 再调用 `f`；`area(height=f(), width=g())` 按书写的顺序调用；`print(xs, xs.pop())` 求完两个值才打印；`x in [a, f()]` 一定会调用 `f`。以前的先后不一样，几个调用互相影响时，结果就可能和 Python 不同：`xs[len(xs) - 1] = xs.pop()` 会停在 `列表下标越界`。约 1300 段随机程序的输出现在和 CPython 3.13 一致。见 `examples/values/order.zm`。
- **乘方的结果不是 `f64` 时程序停下**，同 Python，不再给出 `inf` 或 `nan`：`0.0 ** -1.0`、`1e200 ** 2`，以及 `(-8.0) ** 0.5`（在 Python 里是复数）。
- **`Option` 打印成里面的值或者 `None`**，同 Python：`print(d.get("a"))` 显示 `1` 或 `None`，列表显示 `[1, None]`。以前显示 `Option.Some(1)` 和 `Option.None`。嵌套的 `Option` 仍然显示外面那层，例如 `Option.Some(None)`。
- **`math.floor`、`math.ceil`、`math.trunc` 返回 `i64`**，同 Python：`xs[math.floor(x)]` 可以直接写，`print(math.floor(2.5))` 打印 `2`。超出 `i64` 范围时程序停下。需要 `f64` 时写 `float(math.floor(x))`。
- **Python 会报错的地方，`std/math` 会让程序停下。** `math.sqrt(-1)`、`math.log(0)`、`math.asin(2)`、`math.exp(1000)` 这类调用以前给出 `nan` 或 `inf`，现在会说明哪个参数不对。
- **`s.split("")` 会让程序停下，`s.replace("", x)` 在每个字符前和末尾各放一个 `x`**，同 Python。以前 `split` 把整个字符串当成一项，`replace` 原样返回。要取出每个字符，写 `list(s)`。
- **集合的 `s.remove(x)` 和 `s.discard(x)` 不再有返回值，`x` 不在集合里时 `s.remove(x)` 会让程序停下**，同 Python。以前两个都返回 `x` 原来在不在。要知道在不在，先写 `x in s`；不在乎在不在，就用 `s.discard(x)`。字典的 `m.remove(k)` 仍然返回 `bool`。
- **在 `for v in d.values()` 里给 `d` 增删键会报错**，同 Python。以前这个循环走的是值的一份副本，想要原来的行为就写 `for v in list(d.values())`。
- **对字典写 `for k, v in d` 会报错，请写 `for k, v in d.items()`。** Python 遍历的是键，两个名字会去拆每个键，和 Zamak 以前的意思不同。就地修改值的 `for k, v in &mut d` 保留。
- **对列表写 `for i, x in xs` 会报错，请写 `for i, x in enumerate(xs)`。** 在 Python 里，两个循环变量是把每一项拆开，所以 `for a, b in [(1, 2), (3, 4)]` 得到 `1 2` 和 `3 4`；Zamak 以前给的是下标和整个元组，而且没有任何提示。现在两个名字拆开元组，同 Python；列表里是别的东西时，编译器会让你写 `enumerate`。字符串也一样（#40）。
- **值打印出来与 Python 一字不差。** `println`、`str` 和插值显示 `True`、`False`；列表、字典、元组、结构体里的字符串写成 Python `repr` 的样子（`['it', "it's"]`、`'\x1b'`）；一项的元组是 `(1,)`；bytes 是 `b'\x00a'`；结构体是 `Point(x=1, y=2)`，与 dataclass 相同。以前显示 `true`、`["it"]`、`Point(x: 1, y: 2)`。JSON 输出不变。给 `bool` 写格式（如 `f"{ok:>6}"`）会报错：Python 在这里打印 `1` 或 `0`，所以写成 `{str(ok):>6}`。
- **字符串字面量的规则与 Python 相同。** 只有 `f"..."` 才插值；普通字符串里的 `{` 和 `}` 就是普通字符，`"{"`、`"{}"` 不用再写双份，JSON 文本可以直接写。`'text'` 是字符串，与 `"text"` 相同；以前 `'a'` 表示的码点现在写 `ord("a")`，参数是字面量时由编译器算好，也能当 `match` 的模式。普通字符串里出现 `{name}`、而 `name` 是声明过的名字时，编译器报 `这个字符串前面没有 f`，并且一次列出所有这样的字符串，旧代码不会悄悄改变输出。新增 `rf"..."`、`'''...'''`、转义 `\a \b \f \v \'`，以及三引号字符串里行尾的反斜杠续行。`match` 里写 `"{{"` 永远匹配不上的问题也一并修好。
- **`json.dumps` 和 `json.encode` 遇到 NaN 和无穷大时报错，不再写成 `null`。** JSON 没有这两种值的写法，写成 `null` 读回来就变了，所以两个函数现在返回 `string!string`，调用处要加 `?`（或 `catch`）。错误会指出值在哪里，如 `[1].due: the value is nan, ...`。`http.respond_json` 签名不变，编码失败时返回 500，正文是这条错误 (#12)。
- **NaN 和 Python 一样打印成 `nan`。** 以前打印成 `NaN`，而无穷大一直是 `inf`。
- **浮点数的打印与 Python 的 `str` 完全一致。** 指数带符号、至少两位（`1e+16`、`2.5e-07`、`1.5e+300`）；小于 `0.0001` 的数改写成科学计数（`1e-05`，不再是 `0.00001`）。影响 `println`、`str`、插值、列表和字典的显示，以及 JSON 输出（仍是合法的 JSON）(#41)。
- **`f64` 上的 `{x:.2}` 改为报错，请写 `{x:.2f}`。** Zamak 以前把 `.2` 当成两位小数，但 Python 里它是两位有效数字（`f"{1234.5:.2}"` 是 `1.2e+03`）。同样的写法不该给出不同的结果，所以编译器现在请你写清：小数位写 `.2f`，有效数字写 `.2g` (#37)。
- **格式没写对齐时，字符串等非数字靠左**，同 Python：`f"[{name:6}]"` 是 `[Ada   ]`，以前是靠右。数字仍然靠右。显式写 `0` 填充（如 `{n:0>6}`）时，零放在符号前面，同 Python（`000-42`）；`{n:06}` 仍是 `-00042` (#37)。
- **空白按 Python 的定义，`int()` 和 `float()` 接受 Python 接受的写法。** 以前 `strip`、`lstrip`、`rstrip`、`split()`、`words` 和 `isspace` 只认空格、制表符、`\n` 和 `\r`（`split()` 另外认 `\v` 和 `\f`）。现在它们用 Python 的 29 个空白字符，包括 `\x0b`、`\x1c` 到 `\x1f`、`\x85`、不换行空格 `\xa0` 和中文里常见的全角空格 `　`，所以 `"a　b".split()` 是 `["a", "b"]`。零宽空格 `​` 不算空白，同 Python。`int()`、`float()`、`string.parse_i64` 和 `string.parse_f64` 现在忽略数字两头的空白，数字之间可以有单个下划线：`int(" 12\n")` 是 12，`int("1_000")` 是 1000。`"_1"`、`"1_"`、`"1__0"` 仍然报错 (#54)。
- **名字以 `_` 开头的字段只属于定义这个结构体的模块。** 别的模块不能读、写、借用它，不能用字面量构造这个结构体，也不能给它的其他字段赋值；报错代码是 `ZM205`，并列出那个模块里返回这个类型的函数。Python 里开头的 `_` 只是约定，Zamak 会强制执行。以前 `ui.Label(id: 12345).set_text("x")` 能在安全代码里伪造 C 指针，`datetime.Date(year: 2026, month: 13, day: 40)` 或 `d.month = 13` 能造出不存在的日期。标准库现在用上了这条规则：`ui` 控件的 C 句柄放在 `_id`、`_data`、`_columns`（请用 `handle()`），`ui.Painter`、`ui.Mouse`、`ui.Key` 的放在 `_p`、`_e`；`bigint.BigInt` 的字段是 `_negative`、`_digits`；`re.Match` 的字段是 `_spans`、`_texts`、`_names`（请用 `group`、`start`、`end`）；`datetime.Date`、`DateTime`、`TimeDelta` 和 Python 一样不可变：可以读 `d.year`，要别的值就构造一个新的。`json.encode`、`json.decode` 和 `cli.parse` 仍能读写你自己项目里结构体的私有字段（MongoDB 的 `_id` 照常能用），但不处理标准库或依赖包里有私有字段的结构体：`json.encode(d)` 写日期现在会报错，同 Python 的 `json.dumps(date)`，请存 `d.isoformat()`。私有方法、常量、结构体的报错也归入 `ZM205` (#57)。
- **`println(d)` 按 Python 的 `str()` 显示日期**：`Date` 显示 `2026-11-01`，`DateTime` 显示 `2026-11-01 08:30:00+08:00`。以前显示成 `Date(year: 2026, month: 11, day: 1)` (#57)。
- **MCP 服务器的工具有变化。** 去掉了 `explain`：错误码也由 `docs` 回答。`docs` 的参数叫 `query`，不再叫 `topic`；工具没有的参数会报错，不再被忽略。`docs` 不带 `query` 时返回约 6 KB 的核心页，以前返回整本 42 KB 的参考。
- **`zam new --template ai` 写的说明变短了**：`AGENTS.md` 和 `SKILL.md` 都不到 2 KB，指向 `zam docs`，不再各抄一份整本参考。已有的项目可以用新项目里的这两个文件替换。
- **在 Windows 上，C 代码调用没声明过的函数会报错**，与 GCC 14、Clang 16 一致。MSVC 以前只给警告（C4013），照样链接。这也包括 `[native] sources` 里你自己的 C 文件：请包含声明这个函数的头文件。

### 新增

- **`zam docs` 查语言和标准库的写法**：`zam docs` 打印核心页，`zam docs sqlite` 是一个主题，`zam docs json.loads` 给出签名，`zam docs "read a file"` 回答一个问题，`zam docs ZM301` 解释错误码，`zam docs lambda` 说明 Python 的写法在 Zamak 里怎么写。手册编在 `zam` 里，不用联网，内容是英文的。MCP 的 `docs` 工具给出同样的回答，AI 助手用到什么才读什么，不用先装下整本参考。
- **MCP 工具 `check`、`run`、`test`、`format` 接受 `code`**，AI 助手不建文件就能试几行代码。`run` 会在 60 秒后停掉程序。太长的输出和太多的错误会截短，并说明省略了多少。每个主题也是一份资源，例如 `zamak://docs/sqlite`。
- **Zed 扩展能高亮这些新写法**：推导式、`*xs` 和 `**d`、带步长的切片、`d[r, c]`、`a, b = b, a`、`del`、
  `import`、`is None`、`i64 | None`、循环后面的 `else`、结构体字段的默认值，以及说明文字。`None` 按常量着色，
  `F"..."` 和 `f"..."` 一样。
- **说明文字（docstring）。** 函数、结构体、枚举、接口或文件的第一行单独写一个字符串，就是说明，同 Python。`zam doc` 把它和 `#` 注释一样写进 API 页面。
- **按别的语言的习惯写代码时，报错给出 Zamak 的写法。** `x: Dict[str, List[int]]` 会得到“Zamak 写成 {string: [i64]}”，`lambda x: x + 1` 会得到“写 fn(x): x + 1”，`xs.map(f)`、`open(path)`、`"%d" % n`、`x := 5`、`raise`、`class`、`println!` 等约 250 个名字也各有对应的改法。字段或枚举变体写错时列出有哪些，修改借来的参数时给出允许修改的声明。`zam check --json` 的 `suggestion` 现在也包含这些改法。
- **`len(x)`、`v in x` 会调用结构体的 `__len__`、`__contains__`**，同 Python。以前只认叫 `len`、`contains` 的方法，这两个名字仍然能用。
- **实参可以用到这次调用要改的值**，例如 `stack.push(stack.pop() + stack.pop())`、`grow(&mut xs, len(xs))`。编译器先把实参求好；以前会报借用冲突。会改外面变量的函数也能在一条语句里调用几次，例如 `bump() + bump()`。
- `x in range(n)`、`x in range(a, b, step)` 和 `not in` 判断一个数在不在范围里，不建列表。
- 复合赋值的下标可以调用函数，例如 `grid[next_row()][0] += 1`，只求一次。
- `float("inf")`、`float("nan")` 能用了，同 Python。
- **参数和循环变量可以重新赋值**，同 Python：`s = s.strip()`、`if n is None: n = 10`、`n -= 1`、`a, b = b, a`、`for line in lines: line = line.strip()`。调用者手里的值和列表都不变。借来的列表、字典、结构体可以在函数体这一层的语句里换成新的值，例如 `xs = sorted(xs)`；`xs += [1]` 在 Python 里会改到调用者的列表，所以还是报错。见 `examples/values/rebinding.zm`。
- **结构体字段可以有默认值**，同 Python 的 dataclass：`port: i64 = 8080`、`tags: [string] = []`、`level: Level = Level.Info`。列表和字典每次都是新的一份。`json.decode` 遇到缺少的键用默认值；`std/cli` 里这样的选项可以不写，默认是 `True` 的开关用 `--no-color` 关掉。参数和字段的默认值还可以是元组、集合和枚举的变体，例如 `size: (i64, i64) = (0, 0)`；常量里可以用 `**`。见 `examples/structs/defaults.zm`。
- **类型可以写 `i64 | None`**，同 Python：`email: string | None`、`fn find(...) -> User | None`、`[i64 | None]`。它和 `Option[i64]` 是同一个类型。类型可以加括号分组，例如 `(fn(i64) -> i64) | None`。
- **`if x is not None:` 之后，`x` 就是里面的值**，同 Python；`user.email` 这样的字段也一样。`if`、`elif`、`while`、`and`、`or`、`not`、`a if c else b`、`assert` 和提前的 `return`、`break`、`continue` 编译器都看得懂；变量可能又是 `None` 之后，会要求重新判断。循环里只赋不是 `None` 的值（例如 `n -= 1`）时不用。`if x:`、`d.get(k) or "none"`、`d.get(k) == 5` 也能用在 `Option` 上。没判断就用时，报错会说 `x 在这里可能是 None`，并给出两种改法。见 `examples/values/narrowing.zm`。
- **字符串和元组存起来或传走之后还能接着用**，同 Python：`names.append(name)`、`User(name)`、`let other = name`、调用收 `string` 的函数，之后 `name` 都能用，在循环里也一样。由字符串和数字组成的枚举、`Option` 也包括在内。最后一次使用时才移走，只有后面还要用的地方复制一份。列表、字典和结构体仍然是移动，因为 Python 里它们是共用的。`&string` 参数和循环变量也能放进 `Option[string]`。见 `examples/values/reuse.zm`。
- **`std/math` 有了 Python `math` 模块的函数：** `gcd`、`lcm`、`factorial`、`comb`、`perm`、`isqrt`、`prod`、`fsum`、`hypot`、`dist`、`isclose`、`log(x, base)`、`log2`、`log1p`、`exp2`、`expm1`、`cbrt`、反三角函数与双曲函数、`degrees`、`radians`、`fabs`、`fmod`、`remainder`、`copysign`、`ldexp`、`nextafter`、`ulp`、`erf`、`erfc`。见 `examples/values/math_functions.zm`。
- **字符串方法收的参数同 Python：** `s.split(",", 1)`、`s.split(None, 1)`、`s.strip("/")`、`s.replace(a, b, 1)`、`s.find(sub, start, end)`、`s.startswith(("http://", "https://"))`。新方法：`partition`、`rpartition`、`rsplit`、`splitlines`、`rindex`、`expandtabs`、`swapcase`、`casefold`、`isascii`、`isdecimal`、`isnumeric`、`istitle`、`isidentifier`、`isprintable`。`string.digits` 等 Python `string` 模块的常量也能用。参数写错时，报错会列出这个方法的写法。见 `examples/values/text_parsing.zm`。
- **Python 的字典方法：** `d.get(k)`、`d.setdefault(k, []).append(x)`、`d.pop(k)`、`d.pop(k, 默认值)`、`d.popitem()`、`d.update(other)`、`a | b`、`a |= b`、`dict(d)`、`dict.fromkeys(keys, 0)`。字典里的值是列表、集合、字典、结构体时，也能写 `d.get(k, [])`、`d.get(a, {}).get(b, 0)`，不会复制。`d.values()` 不再限制值的类型，`for v in d.values()` 不会建列表。见 `examples/collections/groups.zm`。
- **集合的运算符和方法：** `|`、`&`、`-`、`^`、`<`、`<=`、`>`、`>=`、`|=`、`&=`、`-=`、`^=`、`pop`、`update`、`symmetric_difference`、`issuperset`、`isdisjoint` 和几个 `_update` 方法。方法的参数可以是列表、字符串，也可以写几个：`a.union(xs, "abc")`。`d.keys() & e.keys()` 也行。
- **`del d[k]`、`del xs[i]`、`del xs[1:3]`**，一行可以删几处，也能删里层的：`del grid[0][1]`。
- **循环体里可以给正在走的列表或字典的元素赋值：** `for i, x in enumerate(xs): xs[i] = x * 2`、`for k in d: d[k] += 1`、两层 `enumerate` 里的 `grid[r][c] = "."`、`xs[i], xs[j] = xs[j], xs[i]`。同 Python，循环变量仍是原来的值。方法走一个字段时也能改别的字段：`for p in self.prices: self.total += p`。增删元素和加新键仍会报错。
- **字符串、集合、字典和 range 可以用在 Python 收可遍历值的所有地方**：`sorted("cab")`、`max(d)`、两个字符串的 `zip(a, b)`、`reversed(s)`、`", ".join(d)`、`xs.extend("ab")`。以前这些只收列表。`min` 和 `max` 可以写 `default=`，空列表时用它；`default=None` 时结果是 `Option`。
- **`map` 和 `filter`**，同 Python：`sum(map(len, words))`、`list(map(str.strip, parts))`、`filter(None, xs)`，一次算一个值。内置函数和字符串方法可以当值传，所以 `key=len`、`key=str.lower`、`key=counts.get` 都能用。见 `examples/values/iterables.zm`。
- **`round`、`divmod`、`pow`、`hex`、`oct`、`bin` 和 `int(text, base)`**，同 Python：`round(2.5)` 是 `2`，`round(2.675, 2)` 是 `2.67`，`let q, r = divmod(n, 60)`，`pow(a, b, m)` 的模数可以是任意 `i64`，指数也可以是负数。`min` 和 `max` 可以给两个以上的值，也能比任何有大小的类型，例如 `max("pear", "fig")`；其中有 NaN 时留下前面的，同 Python。`sum(xs, start)` 从起始值加起，`sum(x > 1 for x in xs)` 用来计数。示例见 `examples/values/numbers.zm`。
- **下标和字段可以接任意多层**，读写都行：`cube[i][j][k] += 1`、`boxes[0].items[1].tags[2]`、`d["a"]["b"].append(x)`、`len(cube[0][0])`、`for x in cube[0][0]:`。以前最多两层，`xs[i].tags[j]` 连语法都不认。
- **调用结果可以直接往下取**：`sorted(pairs)[0]`、`load().items[1].name`、`for x in load().items:`。以前取出来的是结构体、元组、列表或字典时，要先给结果起个名字。
- **元组、小数和布尔值能当字典的键，也能放进集合：**`grid[(r, c)]`、`grid[r, c]`、`(name, day) in seen`、`{(x, y) for ...}`、`for (r, c), v in grid.items()`，同 Python。以前键只能是 `i64` 或 `string`。列表和结构体仍然报错，并提示改用元组。
- **查找不再把变量拿走。** `(name, 1) in seen`、`m[(name, 1)] = 2`、`{name: 1}` 之后 `name` 照样能用；以前写进元组或字典字面量的字符串会被移走。
- **`*` 和 `**` 可以拆开容器：** `print(*xs, sep=", ")`、`[*a, *b, x]`、`{*xs, y}`、`{**defaults, "size": 3}`，同 Python。其他函数的参数个数是固定的，所以 `f(*xs)`、`zip(*rows)`、`a, *rest = xs` 会报错，并给出该怎么写。
- **循环后面可以写 `else`**，循环没有被 `break` 打断时执行，同 Python：`for d in range(2, n): ... else: print(n, "is prime")`。
- **列表可以用 `<` 比较，`in`、`index`、`count`、`remove`、`sort`、`sorted`、`min`、`max` 可以用在元组、列表和结构体的列表上：** `(r, c) not in seen`、`[1, 2] < [1, 3]`、`sorted([[2], [1, 5]])`。查找用 `==` 比较，排序用 `<` 比较，所以定义了 `__lt__` 的结构体不用 key 就能排序。
- **`+` 拼接列表，`*` 重复列表和字符串：** `xs + ys`、`[0] * n`、`"-" * 20`、`qsort(left) + [pivot] + qsort(right)`。`xs += ys` 原地加长 `xs`；元素是数字、字符串或由它们组成的元组时，它和 `xs.extend(ys)` 之后 `ys` 照样能用，以前 `extend` 一律把 `ys` 移走。`[[0] * w] * h` 会报错，让你写 `[[0] * w for _ in range(h)]`，因为在 Python 里每一行都是同一个列表。
- **切片可以写步长：** `xs[::2]`、`s[::-1]`、`xs[8:2:-2]`，负步长和越界的规则同 Python。元素也能切，例如 `grid[0][1:]`；字面量后面可以直接写下标：`"abc"[::-1]`、`["no", "yes"][n]`。步长为 0 时程序停下。
- **`let row = grid[0]` 借用这一行。** 用不可变的 `let` 接元素、借来的结构体的字段、借用参数，以前会报错让你加 `&`。`let mut row = grid[0]` 仍然报错，并且会写出该用的 `copy(grid[0])`。
- **`None`、`x is None`、`x is not None`**，同 Python，用于 `Option`。`return None`、`let mut best: Option[i64] = None` 都可以写。
- **`a, b = b, a` 一次给几个变量赋值。** 右边先全部算好；左边可以是变量、字段和元素，例如 `xs[i], xs[j] = xs[j], xs[i]`，元素是什么类型都行。`q, r = f()` 拆开元组。复合赋值加上了 `**=`。
- **比较可以连着写：** `0 <= i < len(xs)`。中间的值只算一次，前面的比较为假就不再往后算。
- **任何值都能当条件，同 Python。** `while queue:`、`if not name:`、`[w for w in words if w]` 把 `0`、`0.0`、`""` 和空的列表、字典、集合当成假；结构体看 `__bool__` 或 `__len__`。`name or "guest"`、`xs and ys` 得到两个值之一，`bool(x)` 得到 `bool`。元组和没有这两个方法的结构体当条件会报错，因为它们永远为真。
- **`t[0]`、`t[-1]` 取元组的一项**，`rows[i][0]`、`key=fn(p): p[1]` 也一样。下标要直接写数字，因为每一项的类型可以不同。`x in (1, 2)`、`for x in (1, 2):` 也能写了。
- **结构体可以按位置构造，同 Python 的 dataclass。** `Point(1, 2)` 按声明的顺序把值给各个字段，`Point(1, y=2)` 可以给后面的写出名字。值的个数不对时，报错会列出字段名。
- **推导式。** `[f(x) for x in xs if x > 0]`、`{k: v for ...}`、`{x for ...}` 同 Python 一样做出列表、字典、集合，`for` 和 `if` 可以有好几个。里面可以写 `?`，遇到第一个错误就离开所在的函数。推导式当唯一的实参时不用写方括号：`sum(x * x for x in xs)`、`", ".join(str(x) for x in xs)`。它们编译成普通循环，没有闭包，也没有中间对象（#38）。
- **`enumerate`、`zip`、`reversed`、带步长的 `range`、`any` 和 `all`**，同 Python。可以写 `for i, (name, age) in enumerate(zip(names, ages), start=1)`，循环变量可以有三个以上，也可以嵌套。`list(...)`、`set(...)`、`dict(...)` 把循环会给出的值存起来，例如 `dict(zip(keys, values))`（#40）。
- **标准库模块不用写 `use`。** 直接写 `json.loads(text)?`、`math.pi`。同名的变量、参数和你自己的模块优先，`use std/json` 照常能用。Python 的 `import json, math` 也可以写。
- **导入报错会说该写什么。** `import os` 的报错给出 `fs.list(dir)?`、`path.join(a, b)`、`env.var("HOME")?`，约 60 个 Python 模块都有这样的答案。标准模块里没有的函数，报错会列出它有的：`未知的函数 time.now；time 的函数有 iso_local, iso_utc, local_offset, monotonic, sleep, time`。
- **f-string 支持 Python 的格式说明**：`f"{x:.2f}"`、`{x:,.2f}`、`{x:.1%}`、`{x:.3e}`、`{x:.4g}`、`{n:,}`、`{n:_}`、`{n:#x}`、`{n:08b}`、`{n:+d}`、`{n: d}`，以及原有的填充、对齐、宽度。每个类型字母（`d x X o b f F e E g G %`）的输出都与 CPython 的 `format` 一致，包括 `nan`、`inf`、`-0.0` 和 `i64` 的最小值。类型字母和值不搭时（如给 `i64` 写 `{n:.1f}`、给字符串写 `{s:+}`）会报错并说明怎么写。示例见 `examples/values/number_format.zm` (#37)。
- **`math.nan`、`math.tau`、`math.isnan`、`math.isinf`、`math.isfinite`**，名字同 Python。早先的 `math.is_nan` 仍可用。
- **反射运算符方法。** 左边的值没有能接受右边的方法时，调用右边的 `__radd__`、`__rsub__`、`__rmul__`、`__rtruediv__`、`__rfloordiv__` 或 `__rmod__`，同 Python，所以 `2.0 * v` 能用了。比较运算反过来问：`0.5 < v` 调用 `v.__gt__(0.5)` (#17)。
- **运算符方法可以按操作数类型重载。** 结构体可以同时定义 `fn __mul__(&self, k: f64)` 和 `fn __mul__(&self, other: &Vec2)`，`v * 2.0` 和 `v * w` 各自调用对应的那个。两个版本接受同一种类型会报错 (#17)。
- **`std/datetime`：`t - delta`、`d - delta`、`3 * delta`。** 日期减去 `TimeDelta` 只减它的整天部分，同 Python (#17)。
- **泛型函数里的报错写出用到的类型**，如 `f[P]: ...`、`json.encode[Store]: ...`，不再露出 `f[Record(7767…)]` 这样的内部名。方法里的报错不再以 `main:P.area:` 开头；对不会失败的调用用 `?` 时的报错也有了中文。
- **不带分隔符的 `s.split()` 按空白切分**，同 Python：`"  a\tb  c\n".split()` 是 `["a", "b", "c"]`，`"".split()` 是 `[]`，与 `s.words()` 相同。`s.split(",")` 仍然保留空字段 (#48)。
- **内置函数 `ord(ch)` 和 `chr(n)`**，同 Python：`ord("李")` 是 `26446`，`chr(26446)` 是 `"李"`。`ord` 的参数不是正好一个字符，或 `chr` 的参数不在 0 到 0x10FFFF 之间、落在代理区 0xD800 到 0xDFFF 之内时，程序停下并说明原因。自己定义的 `chr`、`ord` 仍然优先 (#49)。
- **Python 的 `xs.index(x)`、`xs.count(x)`、`xs.copy()` 和 `s.index(sub)`。** `index` 给出第一个匹配的位置，找不到时程序停下，同 Python；`index_of` 仍然返回 -1。`copy()` 可以用在列表、字典、集合和 `rows[0].copy()` 这样的元素上，得到独立的一份。结构体自己定义的 `copy` 方法照常调用。列表方法写错时的提示也列出了 `append`、`copy`、`index`、`count` (#53)。
- **要 `Option[T]` 的地方可以直接给普通的值**，同 Python 的 `Optional[int]` 收 `5`。参数 `due: Option[string] = Option.None` 可以写 `f(due="today")`；`Task(title="a", due="today")`、`let x: Option[i64] = 5`、返回 `Option[i64]` 的函数里写 `return i`、赋值，以及列表和字典的元素，都会把值包成 `Option.Some`。没有值时照旧写 `Option.None`。`x == 5` 直接和里面的值比较。示例见 `examples/values/optional.zm` (#62)。
- **`std/datetime`：`d.replace(...)` 和 `t.replace(...)`**，同 Python。日期的字段不能赋值以后，用它换掉其中几项：`d.replace(day=1)?` 可以换 `year`、`month`、`day` 中的任意几项；`DateTime` 还能换 `hour`、`minute`、`second`、`microsecond` 和 `offset`，钟面上的时间照改，不换算时区。结果不存在时报错，例如 1 月 31 日 `replace(month=2)` 报 `day is out of range for 2026-02: 31` (#60)。
- **`println(a, b)` 和 `print(a, b)` 可以传好几个值**，同 Python 的 `print`：中间用空格隔开，`println("total:", 3)` 打印 `total: 3`；`sep=", "` 换掉分隔符；`println()` 打印空行。以前报 `println requires one string argument` (#63)。
- **`sorted`、`min`、`max` 和 `xs.sort` 支持 `key=`，`sorted` 和 `sort` 支持 `reverse=`**，同 Python：`sorted(people, key=fn(p): p.age, reverse=True)`、`people.sort(key=fn(p): p.name)`、`max(people, key=fn(p): p.age)` 可以用在任何列表上，包括结构体列表。key 对每个元素只调用一次，返回 `i64`、`f64`、`bool`、`string`、由它们组成的元组，或定义了 `__lt__` 的结构体。`reverse=True` 时排序仍然稳定，NaN 键排最后，`min` 和 `max` 返回键最好的第一个元素的副本。关键字写错（`kye=`）、key 返回没有顺序的值、在调用结果上 `sort`，都会报错并说明怎么写。示例见 `examples/collections/sorting.zm` (#39)。
- **`print` 就是 Python 的 `print`，支持 `end=` 和 `flush=`。** `print(i, end=" ")` 用空格结尾而不换行，`print("loading", end="", flush=True)` 马上把文字写出去，同 Python；`flush=` 接受任意 `bool`。`io.flush()` 单独做刷新。`println` 和 `print` 一样，只是总是换行，所以 `println(x, end="")` 会报错并提示改用 `print` (#3)。
- **元组可以用 `<`、`<=`、`>`、`>=` 逐项比较，同 Python。** 第一处不同的项决定结果，所以 `(1, "b") < (1, "c")` 是 `True`；key 也可以返回元组，按几样东西排序：`people.sort(key=fn(p): (-p.age, p.name))` 先按年龄从大到小、再按名字排。元组列表不用 key 也能 `sorted(xs)`、`xs.sort()`、`min(xs)`、`max(xs)`。每一项可以是数字、`bool`、`string`、元组，或定义了相应运算符方法（如 `__lt__`）的结构体；没有顺序的项会报错并指出是哪一项，例如 `.1 这一项是 [i64]，没有顺序`。类型报错里的元组也按源码写法显示成 `(i64, string)`，不再是 `(Int, Owned)` (#66)。

### 修复

- **字符串常量可以取下标、切片和遍历**：有了 `const DIGITS = "0123456789"`，`DIGITS[3]`、`DIGITS[2:5]`、`DIGITS.upper()`、`for ch in DIGITS` 都能编译。以前会报错。
- **结构体包含自己时，报错指向声明的位置并给出改法**：`每个 Node 的 next 里又有一个 Node，没有尽头`，建议写 `next: [Node]`。以前的报错没有位置，也没有建议。
- **常量里的数字规则和程序其他地方一致。** `const RATE: f64 = 1`、`const ROOT = 2 ** 0.5` 能用了；常量里写 `2 ** -1`、`2 ** 63`、`7 // 0` 时，报错会说清哪里不对、该怎么写。
- **更多地方的数字和 Python 一位不差。** `1.0 // 0.1` 是 `9.0`，不再是 `10.0`：小数的 `//`、`%` 用了 Python 的算法。超过 2^53 的整数用 `/` 相除时只舍入一次，以前是三次。整数和 `f64` 比大小用精确的值，`9007199254740993 == 9007199254740992.0` 是假。小数的 `sum` 会补回舍入丢掉的部分，同 Python 3.12 及以后：`sum([0.1] * 10)` 是 `1.0`。列表里有 NaN 时，`min`、`max` 选中的元素和 Python 相同。
- **用整数起头的 `f64` 变量不再丢掉小数部分。** `let mut total: f64 = 0` 之后写 `total += 0.5`，`total` 一直是 `0.0`，因为生成的 C 把它声明成了整数。之后再给它赋整数也一样。
- 以 `None` 开头的列表、字典、元组可以直接当实参：`f([None, 1])` 以前会让编译器内部出错。
- 泛型结构体的字段是 `Option[T]` 或别的泛型类型时，`json.decode` 和 `json.encode` 也能用了。以前会说 `Option[string]` 不能转换。
- 泛型结构体的字段用到更大的自己时会报错，例如 `struct Node[T]` 里的 `more: [Node[[T]]]`。以前编译器会一直卡住。
- `match` 和 `if` 当值用时，第一个分支是借来的字符串、别的分支是新字符串（例如 `Named(n): n` 后面接 `Empty: "none"`），生成的 C 编译不过。现在可以了。
- 有些 2 的整数次幂会多打印一位，例如把 `7.120236347223045e-307` 打印成 `7.1202363472230444e-307`。现在每个 `f64` 都和 Python 打印得一样。
- 在 ARM 上，`a * b + c` 可能只舍入一次而不是两次，末位和其他平台不同。现在各平台结果相同。
- 很长的连续调用不再拖慢编译。`line.strip().split(",")[0].strip().split(";")[0]...` 每多一段，检查的时间以前会翻几倍：这样的四组要 20 多秒，现在八组 0.2 秒。
- 推导式的每一轮都能用外面的字符串：`[name for _ in range(3)]`、`{k: name for k in keys}`。以前会报“循环移走了 name”。
- 先写 `n = len(xs)`，再在 `for i in range(n)` 里用 `xs.pop(i)` 取走元素后，读 `xs[i]` 越过新的末尾时会得到旧值，没有停下。现在会停下并报 `list index out of bounds`。
- **`let m = &n` 里的 n 是数字、布尔这类按值读的值时能编译了。** 以前生成的 C 编译不过。
- 列表、元组、字典的 `==` 会用里面的结构体自己定义的 `__eq__`。以前一律逐个字段比较，不理会这个方法（#67）。
- **带格式的插值里可以调用标准库函数。** `f"{math.sqrt(2.0):.3f}"` 以前会在 C 编译器那里报错，除非程序在别处也调用了 `math.sqrt`：生成的 C 里漏了这个函数。
- **`xs == []`、`[] == xs`、`xs != []` 能编译了。** 检查能通过，但生成的 C 里有长度为 0 的数组，编译不过。现在空的 `[]`、`{}` 按比较的另一边定类型。
- **`zam check` 不再随程序里类型的数量变慢。** 按内部编号找结构体时，会把所有结构体的名字都哈希一遍，而且几乎每个表达式都要找一次。在开发用的电脑上，用正式版检查 `examples/apps/ledger` 从 36.0 秒降到 0.73 秒，`examples/apps/todo` 从 8.5 秒降到 0.34 秒，`examples/apps/notes` 从 8.3 秒降到 0.27 秒。`zam build`、`zam run` 和编辑器都要先检查，所以一起变快。
- **有两个以上类型实参的泛型副本里的报错也翻成中文。** `total[i64, string]: type mismatch` 以前保持英文，因为逗号后面的空格让副本名看起来像句子的一部分；现在是 `total[i64, string]：类型不匹配` (#65)。
- **`bool` 值可以用 `true < false` 等比较运算**，`false < true`，同 Python。以前报类型不匹配，而 `xs.sort()` 早就这样给布尔值排序。`true + 1` 仍然报错 (#39)。
- **名字两头带双下划线的方法（如 `__lt__`、`__str__`）不写 `pub` 也能在别的模块里用**，同 Python：它们属于调用它们的运算符和内置函数。`sorted(apps, key=fn(a): a.version)` 在标准库里比较键，以前会报 `private method Version.__lt__` (#39)。
- **传给泛型函数的匿名函数里写错了，报的就是那个错。** `apply(&p, fn(q): q.nme)` 以前报 `cannot infer R for apply`，现在报 `unknown field nme`。两个实参把同一个类型参数推成不同类型时（`apply(&s, &p, fn(q): q.name)`），报的就是这个冲突：`x and y of apply have the same type T, but x is string and y is P` (#39)。
- **`std/zlib` 动态 Huffman 码表完整且可与系统 zlib 互通。** `huff_lengths` 在码长裁剪后会把 Kraft 和补到恰好等于 `2^max_bits`（不再只保证 `<=`），因此 `compress` / `deflate` / `gzip_compress` 的输出能被系统 zlib 与 Pillow 解压。`build_huff` 在最大码长不是 1 时拒绝不完整前缀码，与 zlib 的 `inflate_table` 一致。无匹配的动态块会写入哑距离码；码长字母表若只有一个符号会再补一个码长为 1 的哑符号，避免不完整表 (#35)。
- **`copy()` 可以复制按值结构体、枚举和元组的借用。** `copy(&items[0].flag)`、`copy(&pts[i])`、`copy(&m["k"])`，以及对参数 `p: &Pt` 写 `copy(p)`，以前能通过检查，却在 C 编译阶段报错，因为生成的代码把指针赋给了值。现在会复制值本身。泛型函数 `fn first[T](xs: &[T]) -> T: copy(&xs[0])` 在 `T` 是 `i64`、`f64` 或 `bool` 时也能用了 (#33)。
- **`len(rows[0])`、`x in rows[0]`、`sum(items[i].vals)` 能用了。** 以前把内层的列表或字典交给 `len`、`sum`、`sorted`、只给一个参数的 `min` 和 `max`，或者用在 `in` / `not in` 右边，会报 `cannot move a list or map out of rows[..]`，只能写成 `rows[0].len()`。现在和方法写法一样，直接读内层容器。把 `rows[0]` 传给按值接收列表的参数仍然报错，因为这会把这一行移走 (#52)。
- **7 条运行时报错有了中文**：`list.remove(x): x is not in the list`、`called unwrap on Option.None`、`byte must be in range(0, 256)`、`negative count`、`ljust`、`rjust`、`center` 的填充字符报错，以及复制接口的值和 C 句柄时的报错。以前设了 `ZAMAK_LANG=zh` 也显示英文。现在有测试检查每一条运行时报错都有译文 (#55)。
- **Windows 上 `std/ui` 的窗口在缩放比例大于 100% 时文字清晰了。** 以前程序没有声明 DPI 感知，在 125% 或 150% 缩放下，Windows 先按 96 DPI 画好窗口再拉伸，文字和控件都发糊。现在嵌入的清单声明了系统 DPI 感知，这正是 libui-ng 的绘制和排版所假定的方式 (#56)。
- **字符串里的单个字符 `s[i]` 能当参数、能调方法了。** 把 `s[i]` 传给 `&string` 参数，比如 `show(s[i])` 或 `int(s[i])`，以前会让编译器内部出错退出；`s[i].upper()` 会报 `s 不是列表或字典` (#52)。
- **`std/datetime` 的年份限定在 1 到 9999，同 Python。** 以前 `datetime.date(0, 1, 1)` 得到 `0000-01-01`，`date_from_iso("+123-01-01")` 把年份读成 123。现在 `date` 和 `datetime` 报错 `year 0 is out of range (1..9999)`；ISO 文字只接受 ASCII 数字，时、分、秒各两位，时区不到 24 小时；加减超出范围时程序停下，报 `date value out of range`，同 Python 的 `OverflowError` (#50)。
- **`ui.quit()` 之后不再运行任何 `std/ui` 回调。** Linux 上，定时器回调比间隔还慢时，调用 `ui.quit()` 之后还会再跑一次：GTK 要等事件循环空闲才退出，而到点的定时器排在前面。Windows 上没有这个问题。现在三个平台上 `ui.quit()` 和关窗口都会立刻停掉所有回调 (#58)。
- **类型报错里的泛型类型按源码写法显示。** 以前和泛型类型对不上时，报错写的是编译器内部的名字 `Option[Int]`、`Option[Owned]`，现在写 `Option[i64]`、`Option[string]`，编辑器悬停提示也一样。返回或赋值的结构体类型不对时，以前只说 `struct type mismatch`，现在说 `类型不匹配：这个值是 Point，这里需要 Line` (#61)。
- **`std/datetime` 写出 UTC 偏移里的秒。** 像上海 1901 年以前的地方时 `+08:05:43` 这样的偏移，以前 `isoformat()` 写成 `+08:05`、`strftime("%z")` 写成 `+0805`，把秒丢掉了。现在写成 `+08:05:43` 和 `+080543`，同 Python (#60)。
- **另一个文件里的泛型函数出错时，报错指向你的调用。** `json.decode`、`json.encode` 或项目里另一个模块的泛型函数对你给的类型不适用时，以前报错写的是你的文件、行号却是那个文件里的（8 行的 `main.zm` 报 `main.zm:138:5`），或者是 `1:1`。现在指向你代码里调用它的那条语句，开头写出调用的类型，例如 `json.decode[ui.Label]: ui.Label 有私有字段，只有 std/ui 能构造它`。`type mismatch: fn(i64) -> i64 cannot be converted to or from JSON` 这句也有了中文 (#59)。

## 0.2.3（中文）

2026-12-03 发布。

这一版新增纯 Zamak 实现的 `std/zlib`、`std/image` 与 `std/csv` 标准库模块，在 Windows、macOS、Linux 上原生支持画布贴图并扩充了 `std/widgets` 组件与缓动函数，支持跨行三引号字符串、调用处显式类型实参、`Option[T]` 便利方法、`std/http` 的 `Response.url` 与带状态可失败服务端 handler，并在 C 代码生成中加入移走后抵消释放优化，同时修复裸镜像与并发构建缓存问题。没有不兼容的改动：0.2.2 能编译的程序照样能编译。

- **纯 Zamak 的 `std/zlib`、`std/image` 与 `std/csv`。** `std/zlib` 实现 CRC-32、Adler-32、DEFLATE（`deflate`/`inflate`）、zlib（`compress`/`decompress`）和 gzip（`gzip_compress`/`gzip_decompress`）。`std/image` 提供 RGBA8 像素 `Image`、PNG 与基线 JPEG 编解码（`new`、`from_rgba`、`load`、`save`、`decode`、`encode_png`/`decode_png`、`encode_jpeg`/`decode_jpeg`），以及裁剪 `crop`、双线性缩放 `resize`、`flip_horizontal`、`flip_vertical`、`fill`、`get_pixel` 与 `set_pixel`。`std/csv` 按 RFC 4180 提供 `parse`、`parse_dicts`、`format`、`format_dicts`、`read`、`read_dicts` 与 `write`，支持自定义分隔符。
- **原生画布贴图与扩充 `std/widgets`。** `Painter.draw_image` 和 `Painter.draw_image_fit` 通过 Windows Direct2D、macOS CoreGraphics 与 Linux Cairo 原生绘制 RGBA8 `bytes` 位图。`std/widgets` 新增 `draw_text_field`、`draw_tabs`/`tab_at`、`draw_dropdown`/`dropdown_item_at`、`draw_tooltip`、`draw_table`/`table_row_at`、`draw_image_box` 与缓动辅助函数（`clamp01`、`lerp`、`ease_in`、`ease_out`、`ease_in_out`、`ease_out_cubic`、`ease_in_out_cubic`）。见示例 `examples/values/image_csv.zm` 和 `examples/ui/image_preview.zm`。
- **跨行三引号、`Option[T]` 方法与显式类型实参。** `"""..."""`、`r"""..."""`、`b"""..."""` 支持跨行，直接保留换行和内部缩进（`zam fmt` 原样保留内部与闭合行）。`Option[T]` 新增 `is_some()`、`is_none()`、`unwrap()` 和 `unwrap_or(fallback)`。函数或方法调用支持在圆括号前显式传类型实参（`f[T](x)`、`obj.m[U](x)` 与 `thread.spawn[T](work, args...)`），例如 `json.decode[User](text)?`。
- **`std/http` 增强。** `http.Response` 记录重定向后的最终地址 `url`；`http.serve_with` 与 `http.serve_one_with` 支持为每个工作线程传入状态副本，且允许 handler 通过 `?`/`fail` 返回错误并自动映射为 HTTP 500 响应。
- **性能、编辑器支持与可靠性。** C 代码生成器跟踪已移走的局部变量所有权，并在作用域退出时略过冗余的释放（Windows GCC 对比套件中的 `binarytrees` 内循环耗时从 291.1 ms 降至 270.1 ms，降幅 7.2%；外部运行时间从 306.7 ms 降至 294.2 ms；可执行文件体积减少 575 字节）。`package::git_bare` 通过 `--git-dir` 调用 Git，兼容全局 `safe.bareRepository = explicit`；`native_cached` 原子写入 `.sha256` 并等待并发进程完成写盘后复用缓存。Zed tree-sitter 语法收紧了同行与缩进块规则并同步 0.2.3 语法，VS Code TextMate 语法一并更新。

## 0.2.2（中文）

2026-11-29 发布。

这一版新增了 Zed 编辑器扩展，支持在 Windows 桌面程序中隐藏控制台窗口并设置自定义图标，
新增 `fs.open_folder` 安全打开已存在目录，并修复了 Windows 下 `std/process` 的输出编码与
子进程黑窗问题。没有不兼容的改动：0.2.1 能编译的程序照样能编译。

- **Zed 扩展。** `editors/zed` 让 Zed 编辑器支持 Zamak：tree-sitter 语法负责 `.zm` 文件的高亮、大纲和折叠，
  输入括号和引号时自动补上另一半，以 `:` 结尾的行之后自动缩进，`elif` 和 `else` 自动回到对应 `if` 的位置。
  扩展从 shell 的 `PATH` 上找到 `zam` 并启动 `zam lsp`，提供报错、补全、悬停、跳到定义和格式化。用
  **zed: install dev extension** 安装。CI 会用这份语法解析仓库里的每个 `.zm` 文件，语法改了而 Zed 语法没跟上时构建失败。
- **没有控制台窗口，用自己的图标。** 桌面程序不用再带着 Windows 打开的那个黑色终端了。在 `zam.toml` 里写
  `[app]`，设 `console = false` 和 `icon = "assets/app.ico"`，或者运行 `zam build --noconsole --icon assets/app.ico`。
  图标必须是 `.ico` 文件（别的格式直接报错）；没有控制台的程序打印时也不会再停下。两项都只在 Windows 上生效，
  别的系统输出一行 `NOTE`，照常构建。
- **`fs.open_folder` 与 Windows `std/process` 修复。** 新增 `fs.open_folder(path)` 在系统文件管理器中打开
  已存在的目录；路径不存在、无效或不是目录时报错，绝不新建目录。在 Windows 上，`std/process` 捕获到非 UTF-8
  的系统 ANSI 输出（如 GBK / CP936）时会自动转成 UTF-8 并原样保留合法 UTF-8；当 `capture=true` 或处于
  `--noconsole` 窗口程序时默认隐藏子进程控制台窗口（调试时可传 `capture=false, show_console=true`）。

## 0.2.1（中文）

2026-10-30 发布。

这一版处理了第一批用户反馈：VS Code 插件不管你怎么安装的 `zam` 都能找到，`input()` 读一行和 `println` 写一行一样方便，
结构体可以定义运算符，两个时间相减得到 `TimeDelta`，新增任意大小整数 `std/bigint`。没有不兼容的改动：0.2.0 能编译的程序照样能编译。

- VS Code 扩展能找到用 npm 装的 `zam` 了。以前它只在 `PATH` 里找名为 `zam` 的程序，而 npm 在 Windows
  上装的是 VS Code 启动不了的 `zam.cmd` 包装，所以没有补全。现在它直接启动 npm 包里的编译器，还会去 npm
  的全局包、安装脚本和 Cargo 用的文件夹里找；点了“用 npm 安装”之后，装好会自动启动语言服务器。
- 新增内置的 `input()` 和 `input(prompt)`，和 Python 一样不用导入就能读一行输入，读和写一样方便。提示不换行，
  读到的这一行去掉了行尾的换行。输入先结束时程序报错停下，就像没人接住的 `EOFError`；要一直读到输入结束，
  用 `io.read_line`。
- 在不会失败的函数里用 `?` 时，报错会说清原因并给出改法（例如声明 `-> !string`），函数名也按你写的样子显示
  （`int`、`fs.read`），不再显示内部名字（`std/string:parse_i64`）。这条报错以前还缺中文翻译。
- 结构体可以用 Python 的方法名定义运算符：`a + b` 调用 `a.__add__(b)`，`__sub__`、`__mul__`、`__truediv__`、
  `__floordiv__`、`__mod__`、`__lt__`、`__le__`、`__gt__`、`__ge__`、`__eq__`（`!=` 是它的反面）和 `__neg__` 同理。
  对没定义的运算符，报错会说出要加哪个方法。
- 两个 `DateTime` 相减（`end - start`）得到 `TimeDelta`，和 Python 的 `timedelta` 一样，有 `days`、`seconds`、
  `microseconds` 和 `total_seconds()`。按整数微秒计算，不会四舍五入。`datetime.timedelta(days=1, hours=2)` 创建时长，
  `t + delta`、`t + -delta` 移动时间，`<`、`==` 等比较的是实际时刻，时区不同也没关系。`Date` 也能这样相减和比较。
- 结构体定义 `fn __str__(&self) -> string` 后，`println(x)`、`str(x)`、`f"{x}"` 显示它返回的文字，同 Python。
  `TimeDelta` 因此显示成 Python 的样子，例如 `2 days, 1:30:15.500000`。
- 新增 `std/bigint`：任意大小的整数，同 Python 的 `int`。用 `bigint.parse(text)`、`bigint.from_int(n)` 创建，
  支持 `+`、`-`、`*`、`//`、`%`、`-x`、比较、`pow`、`abs`、`to_int`。结果都是精确的，`//` 同 Python 向下取整，
  `println` 显示十进制数字。
- 修复：表达式每多一项，检查时间就翻一倍，`a + b + ...` 22 项要 20 秒，40 项一直卡住。现在是线性的：
  300 项不到一秒就检查完。嵌套很深的表达式也不会再栈溢出。
- 类型报错写出你写的类型：显示“这个值是 i64，这里需要 P”，不再是“字符串类型不匹配”；类型名显示 `P`，不再是 `main:P`。

## 0.2.0（中文）

2026-10-24 发布。

0.1 能算东西、能打印。0.2 补的是以前写不出来的程序：调网络接口、把数据存进数据库、读命令行选项、开一个窗口。
这一版的新东西大多来自用 Zamak 写四个真实程序时碰到的问题，程序都在 `examples/apps/` 里：多线程的链接检查器、
命令行待办清单、基于 SQLite 的笔记 REST 服务，以及一个桌面记账本。

下面这个小程序用到了三个新模块：

```zamak
use std/cli
use std/env
use std/http
use std/json

struct Options:
    repo: string

struct Repo:
    full_name: string
    stargazers_count: i64

fn main() -> !string:
    let o: Options = cli.parse_or_exit(env.args())
    let r = http.get(f"https://api.github.com/repos/{o.repo}", headers={"User-Agent": "zamak"})?
    let repo: Repo = json.decode(r.text()?)?
    println(f"{repo.full_name} has {repo.stargazers_count} stars")
```

### 从 0.1 升级

有三处改动可能让旧代码出问题。

- 以前 `xs.remove(i)` 按下标删除。现在列表方法与 Python 同义：`remove(x)` 删掉第一个等于 `x` 的元素，
  `pop(i)` 删掉并返回下标 `i` 处的元素。在 `[i64]` 上，`xs.remove(0)` 仍然能编译，但意思变成了“删掉值 0”，
  所以请搜一下代码里的 `.remove(`，把按下标删除的地方改成 `pop`。要删的值不在列表里时，程序会报错停下，
  和 Python 抛出 `ValueError` 一样。

  ```zamak
  let mut names = ["Ada", "Grace", "Ada"]
  let first = names.pop(0)   # 以前写 names.remove(0)
  names.remove("Ada")        # 删掉剩下的第一个 "Ada"
  ```

- `Json.Number(f64)` 拆成了 `Json.Int(i64)` 和 `Json.Float(f64)` 两个变体。`1` 和 `1.0` 经过 `loads`、`dumps`
  之后类型不变；超出 `i64` 范围的整数会报错，不会悄悄变成一个近似的小数。原来匹配 `Json.Number(n)` 的分支要拆成两个。

- 不写标注的整数列表字面量现在就是列表，和 Python 一样。以前 `let xs = [3, 9, 4]` 得到的是定长数组：不能增长，
  不能传给 `&[i64]` 参数，也不能用 `sum`、`sorted`。现在 `xs.append(5)`、`sum(xs)`、`largest(xs)` 都能用。
  和所有列表一样，赋值时会移动，`let b = xs` 之后 `xs` 就不能再用了。需要定长数组时，把长度写进类型：
  `let grid: [i64; 9] = ...`。

构建缓存的格式也变了，升级后第一次构建会全部重新编译。

### 语言

- 默认参数和关键字实参，写法同 Python：`fn connect(host: &string, port: i64 = 80)`，调用时写
  `connect("a", timeout=1.5)`。默认值可以是常量、`Option.None`，或由常量组成的列表和字典，例如
  `tags: &[string] = []`。每次调用拿到的都是新的默认值，不会出现几次调用共用同一个列表的问题。
  方法也能用关键字实参，结构体可以写 `Point(x=1, y=2)`。
- 集合。`{1, 2, 3}` 的类型是 `{i64}`，支持 `add`、`remove`、`in`、`union`、`intersection`、`difference`、
  `issubset` 和 `sorted(s)`。
- 接口。`interface Shape:` 列出一组方法，哪个类型有这些方法，就算实现了这个接口，不用写 `impl`。
  接口可以当类型用，把不同类型的值放进同一个列表（`[Shape]`）；也可以当约束用（`fn total[T: Shape]`），
  这时每种类型各编译一份。
- `bytes` 类型，用来存原始数据。`b"GIF\x89"`、`s.encode()`、`b.decode()` 与 Python 相同，下标读出 0 到 255 的整数，
  存入这个范围以外的数会让程序停下。
- 更多字符串写法：原始字符串 `r"\d+"`、三引号字符串 `"""say "hi" now"""`，以及转义 `\xNN`、`\0`、`\uXXXX`、
  `\UXXXXXXXX`。插值里可以写任何表达式，包括字符串字面量和切片：`f"{d["key"]} {s[:5]}"`。
- 模块常量可以是列表和字典。`const NAMES = ["Food", "Home"]` 能用在 `for`、下标、方法调用和 `&` 参数里。
- 方法调用和方法链后面也能接 `?` 和 `catch`，例如 `line.parse_i64()?`、`buf[:n].decode() catch e: "?"`。
  多行的 `catch` 块可以用一个值结尾，`[]` 和 `{}` 可以当兜底值，`catch` 块也可以嵌套。
- 只含数字、布尔值等简单值的结构体、枚举和元组，赋值时像数字一样复制，`let b = a` 之后 `a` 照样能用。
- 少写类型标注。字符串、小数、结构体或列表组成的列表字面量能自己推出类型（`let names = ["Ada", "Grace"]`）。
  只出现在返回类型里的类型参数，会从变量的标注里读出来，函数和方法都一样：`let q: thread.Queue[i64] = thread.queue()`。
- 对函数调用的结果做 `match` 时，每个分支拿到的是自己的一份，可以修改或移走：
  `match jobs.get(): Some(job): done.append(job)`。对变量做 `match` 仍然是借用。
- 更多常见写法能编译了：对调用结果取下标、切片、读字段（`line.split(",")[0]`、`user().name`），
  在结构体字面量和括号表达式上调方法（`(a + b).upper()`），用 `let arg = args[i]` 取出字符串元素，
  以及从自己拥有的结构体里移走一个字段。
- `kept fn(...)` 标记一个会被存起来以后再调用的函数参数，它只接受不捕获局部变量的函数。

### 标准库

新模块，名字与 Python 里对应的模块一致：

| 模块 | 用途 |
| --- | --- |
| `std/http` | 用法照着 `requests`：`http.get`、`http.post`、`http.post_json`，支持 `params`、`headers`、`timeout` 和重定向。`http.serve` 用多个线程处理请求（`workers=n`）。`quote`、`unquote`、`parse_query`、`urljoin` 与 `urllib.parse` 相同。 |
| `std/net` | TCP 连接和监听，离开作用域时自动关闭；还有 `start_tls` 和 `accept_tls`。 |
| `std/json` | `loads` 和 `dumps`；`json.encode` / `json.decode` 能转换任意结构体、列表、字典、`Option` 和枚举。解析出错时会指出位置，例如 `[0].tags[1]`。 |
| `std/sqlite` | 内置 SQLite 3.54.1。`db.query` 直接把行读成结构体，整数一位不丢。 |
| `std/cli` | 声明一个结构体，`cli.parse(args)` 就把命令行填进去。字段的类型决定选项怎么读，`--help` 自动就有。 |
| `std/thread` | `thread.spawn(work, args...)` 和 `join()`，用法照着 `executor.submit`。线程之间用 `thread.Queue[T]` 传值，不共享任何可变的东西。 |
| `std/datetime` | `Date` 和 `DateTime`、`today()`、`now()`、ISO 格式解析、`strftime`，以及时区偏移。 |
| `std/process` | 运行别的程序并读取输出：`run`、`call`、`check_output`。 |
| `std/re` | 正则表达式，用的是线性时间的引擎，什么样的表达式都不会让程序卡死。不支持反向引用和环视。 |
| `std/hashlib`、`std/base64`、`std/bytes` | SHA-256、SHA-1、MD5、HMAC-SHA256；Base64；`from_hex`、`hex`、`zeros`。 |

HTTPS 装好就能用。`zam` 自带 Mbed TLS 3.6，按系统的根证书（或 `SSL_CERT_FILE`）校验证书。
`http.serve` 传入 `cert_file` 和 `key_file` 就能提供 HTTPS 服务。

其他小的补充：字符串方法 `rfind`、`removeprefix`、`removesuffix`、`capitalize`、`title`、`center`、`zfill`、
`isupper`、`islower`、`find(sub, start)`，`ljust`、`rjust`、`center` 可以指定填充字符；列表有了 `append`；
`std/fs` 新增 `read_bytes`、`write_bytes`、`append_bytes`；`env.program()` 返回程序名；
`json.shape(sample)` 给按类型读数据的库用。标准库有一部分改用 Zamak 自己写，和你的程序一起编译。

### 桌面程序

`std/ui` 用各系统自己的控件做窗口：Windows 上是 Win32，macOS 上是 AppKit，Linux 上是 GTK 3。
有标签、按钮、输入框、多行文本框、复选框、下拉列表、单选按钮、滑块、数字框、进度条、表格、标签页、表单、网格，
以及文件和消息对话框。程序的状态是一个结构体，交给 `app.run`，事件处理函数以 `&mut` 拿到它。

自带的控件不够用时，可以用 `ui.canvas()` 自己画。`Painter` 能画路径、圆角矩形、圆、渐变和文字，
`app.on_mouse` 和 `app.on_key` 接收鼠标和键盘输入。`std/widgets` 是一套这样画出来的控件（开关、滑块、环形进度、
折线图和柱状图、卡片、徽标），有浅色和深色两套主题。它们就是普通的 Zamak 代码，可以复制一份改成你想要的样子。
参见 `examples/ui/widgets.zm`。

### 调用 C

- `extern type Db: "sqlite3", close = sqlite3_close` 声明一个 C 指针类型，Zamak 保证正好关闭一次。
  C 函数以 `Option[Db]` 返回它，NULL 就是 `None`。
- `[native] headers` 按 C 库自己的头文件生成调用，`int`、`size_t` 参数不用再写 C 包装。
- `[native]` 还能编译 C++，在 macOS 上还能编译 Objective-C；`frameworks = ["Foundation"]` 链接 macOS 框架。
  原生源码并行编译。

### 构建与工具

- 重新构建更快了。`zam` 会记住找到的 C 编译器，在 Windows 上，什么都没改的构建从大约 100 毫秒降到大约 4 毫秒。
- 构建时留出一个 CPU 核，并以较低优先级运行 C 编译器，冷构建不会再让电脑卡顿。
- 新增两个平台的预编译版：Intel 芯片的 macOS 和 arm64 的 Linux，npm 和安装脚本都能装。
- 新增 `THIRD-PARTY-NOTICES.md`，列出内置的 Mbed TLS、libui-ng、SQLite 的许可证，每个安装包都带着它。
  如果你分发的程序用到了 HTTPS、TLS 或 `std/ui`，请把对应的声明一起附上。
- Zamak 语言手册新增附录“Zamak 是怎么工作的”：跟着一个程序从源码走到可执行文件，看它变成什么样的 C、
  内存在哪里释放，以及构建缓存怎么决定要重新编译什么。

### 修复

- Windows 上同时运行几个构建时，可能报 `corrupt cache entry`。原因是 MSVC 的多线程代码生成在机器繁忙时，
  同一个 C 文件偶尔会编出不同的指令。现在 `zam` 让每个文件只用一个代码生成线程。
- Linux 上，窗口里唯一的子控件（例如画布）只占自身的宽度，没有铺满窗口；用代码修改表格的行也会触发 `on_change`。
  现在两处都和 Windows、macOS 一致。
- 多个线程同时调用 `datetime.now()` 等本地时间函数时，时区偏移可能出错。
- 加了参数的 `CC` 包装脚本（例如 `exec gcc -fsanitize=thread "$@"`）会和普通的 `gcc` 共用缓存的目标文件。
  现在 `CC` 为空表示使用默认编译器，和 `make` 一样。
- 方法的类型参数和其他类型的类型参数同名（例如都叫 `T`）时，`obj.method(x)?` 会让编译器崩溃。
- 按引用传递的参数里写 `catch`，例如 `int(env.var("PORT") catch e: "8080")`，以前会被拒绝。
- 报错更清楚：把列表赋给字符串变量时，报的是类型不同，而不是借用错误；`f` 什么都不返回时写 `let x = f()`，
  会直接说明这一点。

## 0.1.1（中文）

发布日期：2026-10-19。

一个打包层面的修复，与 0.1.0 同一天发布。语言本身没有任何变化，0.1.0 的程序和缓存都能照常沿用。

- **`zam upgrade` 现在打印正确的包名。** 0.1.0 的二进制会提示你运行 `npm install -g zamak`，
  而那不是实际发布的包。现在输出 `npm install -g @veyralux/zamak`。
- **VS Code 扩展里的包名也一并改正**，一键安装和「用 npm 安装」的提示现在指向真实存在的包。
- **基准新增两种体积口径。** `bench/compare` 以前强制 `CC=gcc`，报出来的是 gcc 口径的体积；
  而 Windows 上发布版用的是 MSVC，静态链接 C 运行库，产物大得多。`run.py` 现在两种都能测
  （`zamak-msvc`），也能测压到极限的 Rust（`rust-min`）作对照。
- **README 的体积说法改成按平台分别说明**，不再只给一个数字。

## 0.1.0（中文）

发布日期：2026-10-19。

第一个正式版本：一门语法接近 Python 的静态类型语言，编译成独立的原生可执行文件；同时包含
`zam` 工具链、VS Code 扩展，以及给 AI 编程助手用的 MCP 服务器。

### 语言

- **靠缩进的代码块**，与 Python 相同。以 `:` 结尾的行开启一个块，空块写 `pass`；条件用
  `and`、`or`、`not` 组合，优先级与 Python 一致。
- **静态类型**加类型推断：`i64`、`f64`、`bool`、`string`（UTF-8）、结构体、枚举、固定数组
  `[i64; N]`、列表 `[T]`、字典 `{K: V}`、元组，以及 `fn(...) -> T`。
- **所有权与借用检查，不需要垃圾回收。** 赋值即移动；`&` 与 `&mut` 只在一次调用内借用；
  闭包不会比它用到的变量活得更久。
- **错误是值。** 函数返回 `T!E`；`fail` 返回错误，`?` 往上传递，`catch e:` 就地处理。
- **泛型**：函数写 `fn largest[T](items: &[T]) -> T`，结构体与枚举写 `struct Stack[T]`；
  每个调用点生成一份按类型特化的版本。内置 `Option[T]`。
- **结构体与枚举带方法**，`match` 支持带载荷的分支与字面量分支，结构体字面量要求写全字段名。
- **闭包与函数值**：类型 `fn(i64) -> bool`，匿名函数 `fn(x): x * 2`，也能在函数体里声明 `fn`；
  列表与字典可以存放函数。
- **UTF-8 字符串**与插值：`"{name}"`、`"{a + b}"`、`"{xs[0]}"`，字面大括号写 `"{{"`；
  字面量上可以直接用 Python 的字符串方法，例如 `"a,b".split(",")`。
- **插值里的格式说明符**（本版新增）：`f"{ratio:.3}"`、`f"{n:>5}"`、`f"{name:*^7}"`、
  `f"{count:03}"`、`f"{x:08.2}"`，写法是 `[[填充]对齐][宽度][.小数位]`。小数位只对 `f64`
  有意义，给 `i64` 写精度会直接报错，而不是悄悄四舍五入。
- **函数里定义的 fn 支持递归**（本版新增）：函数体里声明的 `fn` 可以调用自己。互相调用
  （前向引用）仍然不支持，这类函数写在顶层。
- **泛型类型的方法可以带自己的类型参数**（本版新增），例如 `fn map[U](&self, f: fn(T) -> U) -> U`；
  `U` 在每次调用处按实参推断。
- **测试与断言**：`assert cond, "message"`；`test_...` 函数由 `zam test` 每个各起一个进程运行。
- **模块与包**：每个文件是一个模块，`pub` 对外导出；`zam.toml` 声明依赖，`zam.lock` 把 Git
  依赖锁定到具体提交，构建可复现、可离线。
- **调用 C 库**：写 `extern fn sqrt(x: f64) -> f64`，在 `zam.toml` 的 `[native]` 里列出 C 源码、
  include 目录与库。
- **标准库**：`std/string`、`std/io`、`std/fmt`、`std/fs`、`std/path`、`std/env`、
  `std/math`、`std/time`、`std/random`；Python 的 `len`、`str`、`int`、`float`、`abs`、`min`、
  `max`、`sum`、`sorted` 无需导入。

### `zam` 命令

- 编辑循环用 `check`、`build`、`run`、`test`、`fmt`；`new` 创建项目；`add`、`remove`、`update`、
  `search`、`publish` 管理包；此外还有 `doc`、`lsp`、`mcp`、`upgrade`、`demo`。
- **每个模块按内容缓存**：同样的代码构建两次只编译一遍；改动一个模块只重建它和依赖它的模块。
  5000 行的项目 `zam check` 不到 0.1 秒。
- **`zam doc` 是本版新增。** 它把 `pub` 声明和它们上方的 `#` 注释变成一张自包含的 HTML API
  页面（不需要 JavaScript，跟随系统深浅色），字段、枚举变体与方法列在各自类型下面。
  `zam doc . site` 可以指定输出目录。
- **中英双语提示。** `--help` 用两种语言列出每个子命令的说明，语言跟随 `ZAMAK_LANG`；报错、
  修改建议，以及编译后程序在运行时的 panic（下标越界、除以零、键不存在等）都有中文。
- **错误码更稳定。** 单文件模式下报错不再带多余的 `main:` 前缀；真实的错误例子不会再落到兜底的
  ZM999；错误码与对应的改法写在 Book 的附录里，也通过 MCP 提供给 AI 助手。

### 编辑器支持

- 语法高亮、注释切换、括号配对，以及在以 `:` 结尾的行之后自动缩进。
- 由 `zam lsp` 提供边打边检查的诊断（包含未保存的改动）、补全、悬停、跳转定义与格式化文档。
- **参数提示**：输入调用时显示参数列表并高亮当前这个实参，覆盖本文件函数、跨模块函数、结构体方法
  与标准库。
- **重命名**与**查找引用**：作用于当前文件里的名字；注释和字符串里同名的文字不会被动到。
- **`x.` 之后的补全**改问检查器要真实类型，而不是按名字猜；文件还没通过检查时退回原来的行为。
- **一键安装**：`zam` 不在 `PATH` 上时，扩展提供「用 npm 安装」和「重新查找编译器」；状态栏显示
  正在使用的 `zam` 版本。

### AI 编程助手

- `zam mcp` 在 stdio 上讲 Model Context Protocol，提供**八个工具**：`check`、`build`、`run`、
  `test`、`format`、`explain`、`docs`，以及本版新增的 `hover`（按文件、行、列返回那里的类型或签名）。
- **MCP 资源**（本版新增）：`zamak://reference` 提供一页纸的语言参考，`zamak://diagnostics` 提供
  错误码表，助手不用起子进程就能读到语言说明。
- `.agents/skills/zamak/SKILL.md` 与 `zam new --template ai` 为直接读仓库的助手准备了同样的内容。
- 离线基准（`bench/ai`）与真实模型的实测结果：三个模型一共 24 个 Zamak 程序全部解出，其中 19 个
  一次通过。最常见的首次失败是漏写 `use std/string`，而报错会直接指出要加的那一行。

### 性能

Zamak 经 C11 编译成独立的原生可执行文件：不需要随程序分发运行时，也没有垃圾回收带来的停顿。
在对比套件里，计算密集的程序与 C 处于同一区间，而整数溢出与数组下标默认有检查；产出的可执行
文件小，内存占用也小。每个模块按内容缓存，所以构建一直很快。测速图、当前数字与测量方法见
[README.zh-CN.md](README.zh-CN.md)、[docs/PERFORMANCE.md](docs/PERFORMANCE.md) 与
[bench/compare](bench/compare/README.md)。

### 说明

- 线程、网络、REPL 与调试器尚未实现。遇到不支持的写法时，`zam check` 会报错，而不是把它编译成
  行为不正确的代码。
- 本版删掉了 `ico/` 里一个没人引用、1.7 MB 的旧版图标。

## 0.1.0-rc.1（中文）

第一个公开预览版：上面描述的语言本身、包索引、C 互操作层，以及 `zam lsp` 服务器。上面标注
「本版新增」的内容都是在这个预览版之后加入的。
