# 附录 A：写给 Python 程序员

Zamak 尽可能沿用 Python 的名字和规则。这篇附录列出哪些与 Python 相同、哪些写法不同、哪些是新东西。

## 与 Python 相同

- 缩进界定代码块，`#` 开始注释。函数、结构体或文件第一行的字符串是说明文字。
- `if`、`elif`、`else`、`while`、`for x in xs`、`for i in range(n)`、`break`、`continue` 和 `pass`。循环后面的 `else` 在没有 `break` 时执行。
- `and`、`or`、`not`、`in`、`not in` 和 `a if cond else b`。`0`、`""` 和空容器为假，`name or "guest"` 得到两个值之一。
- 连续比较 `0 <= i < len(xs)`，以及 `x in range(a, b, step)`。
- 求值的先后：从左到右，先求 `=` 右边再求左边的下标，写了名字的参数按书写的顺序。
- 一次给几个变量赋值：`a, b = b, a + b`、`xs[i], xs[j] = xs[j], xs[i]`。
- `/` 总是得到浮点数，`//` 是整除，`%` 的符号与除数相同，`**` 是乘方。
- `len`、`str`、`int`、`float`、`abs`、`round`、`divmod`、`pow`、`hex`、`oct`、`bin`、`min`、`max`、`sum` 和 `sorted`，包括 `key=`、`reverse=` 和 `default=`：`sorted(people, key=fn(p): p.age, reverse=True)`、`sorted(words, key=len)`、`max(xs, default=0)`。
- `enumerate`、`zip`、`reversed`、`map` 和 `filter`，可以走列表、字符串、集合、字典和 range。要存下来就写 `list(...)`。
- 字典的方法和运算符：`get`、`setdefault`、`pop`、`popitem`、`update`、`copy`、`dict.fromkeys(keys, 0)`、`a | b`、`d.setdefault(k, []).append(x)`。集合的运算符和方法：`|`、`&`、`-`、`^`、`<=`、`union`、`isdisjoint` 等。`del d[k]`、`del xs[i]`、`del xs[1:3]`。
- 循环体里给正在走的列表或字典的元素赋值：`for i, x in enumerate(xs): xs[i] = x * 2`。
- `t[0]`、`t[-1]` 取元组的一项。下标要直接写数字，因为每一项的类型可以不同。
- 元组和列表逐项比较，所以 `(1, "b") < (1, "c")`、`sorted(pairs)`、`key=fn(p): (-p.age, p.name)` 都和 Python 一样，`(r, c) in seen` 也是。
- `print(*xs)`、`[*xs, y]`、`{*xs, y}`、`{**a, "k": v}`。其他函数的参数个数是固定的，`f(*xs)` 会报错。
- `xs + ys`、`[0] * n`、`"-" * 20`、`xs += ys`。`[[0] * 3] * 2` 会报错，因为在 Python 里每一行都是同一个列表。
- 负数下标和切片：`xs[-1]`、`xs[1:3]`、`s[:5]`、`s[::-1]`。
- `f"..."` 字符串，以及参数也相同的字符串方法：`s.split(",", 1)`、`s.strip("/")`、`s.partition("=")`、`s.startswith(("a", "b"))`、`s.find("x", 2, 9)`、`s.splitlines()`。`upper` 这类改大小写的方法只改 ASCII 字母。
- 布尔值是 `True` 和 `False`，也可以写 `true` 和 `false`。
- 值打印出来的样子与 Python 相同：`True`、`['a', 'b']`、`{'n': 1}`、`(1,)`；结构体像 dataclass 一样显示成 `Point(x=1, y=2)`。

## 结果仍然不同的地方

我们让 587 种表达式分别在 Zamak 和 CPython 3.13 里运行，再对照打印的结果。下面这些能编译，但结果不同：

- **ASCII 以外的文字**：`upper`、`lower`、`title` 等改大小写的方法只改 ASCII 字母，所以 `"é".upper()` 还是 `"é"`。`isdigit`、`isalpha`、`islower` 等判断只对 ASCII 文字准确：`"²".isdigit()` 是 `False`。
- **range 打印成列表**：`print(range(3))` 打印 `[0, 1, 2]`。
- **列表里的元素是同一种类型**，所以小数列表里的整数也是小数：`print([1.0, 2])` 打印 `[1.0, 2.0]`。空的 `[f64]` 求 `sum` 得 `0.0`。整数和小数混在一起求 `sum`，末位可能不同：`sum([0.1, 7, 0.8, 7])` 是 `14.9`，Python 是 `14.899999999999999`。

整数是 64 位的，放不下的结果会让程序停下。

## 写法不同

| Python | Zamak | 原因 |
| --- | --- | --- |
| `def area(w, h):` | `fn area(w: f64, h: f64) -> f64:` | 有了类型，编译器能检查每一次调用。 |
| `x = 1` | `let x = 1` 或 `let mut x = 1` | `mut` 标出会改变的值。 |
| `class Shape(Protocol):`、抽象基类 | `interface Shape:` 列出方法 | 有这些方法的类型自动满足，不用继承。 |
| `class Point:` 加 `__init__`、`@dataclass` | `struct Point:` 列出字段，然后 `Point(1, 2)` 或 `Point(x=1, y=2)` | 字段只声明一次，不用写构造函数。 |
| `tags: list[str] = field(default_factory=list)` | `tags: [string] = []` | 每个结构体都有新的一份列表。 |
| `self._cents`，按约定是私有的 | `_cents: i64`，只属于它的模块 | 别的模块碰不到它，也不能构造这个结构体，所以它的方法能保证值合法。 |
| `def norm(self):` | `fn norm(&self) -> f64:` | `&self`、`&mut self` 或 `self` 说明方法怎样使用这个值。 |
| `def __add__(self, other):` | `fn __add__(&self, other: &Vec2) -> Vec2:` | 运算符调用的方法和 Python 相同，`__str__` 决定值显示成什么样。 |
| `2 ** 100` | `bigint.from_int(2).pow(100)` | `i64` 大小固定；`std/bigint` 和 Python 的 `int` 一样没有上限。 |
| `None`、`x is None`、`int \| None` | 相同：`i64 \| None`，也可以写 `Option[i64]` | `if x is not None:` 之后，`x` 直接当值用。没判断就用会报错。 |
| `def f(x: Optional[int] = None)`，调用 `f(x=5)` | `fn f(x: i64 \| None = None)`，调用 `f(x=5)` | 相同：普通的值会变成 `Option.Some(5)`。 |
| `raise ValueError("bad")` | `fail "bad"`，函数声明为 `-> T!string` | 失败是类型的一部分。 |
| `try: ... except ValueError as e:` | `call() catch e:` | 在出错的地方就地处理。 |
| `int(s) if s.isdigit() else 0` | `int(s) catch e: 0` | 调用失败时改用默认值。 |
| 异常自动向上传播 | `call()?` | 把错误传下去这件事在代码里看得见。 |
| `print(a, b, sep=", ", end="", flush=True)` | `print(a, b, sep=", ", end="", flush=True)` | 相同。`println` 就是没有 `end=` 的 `print`，总是换行。 |
| `name = input("Name: ")` | `let name = input("Name: ")` | 读到输入末尾时程序停下，就像没人接住的 `EOFError`。 |
| `[1, 2, 3]` | `let mut xs = [1, 2, 3]` | 要修改列表就加 `mut`。只有空列表需要写类型：`let xs: [i64] = []`。 |
| `{"a": 1}` | `{"a": 1}`；空字典：`let m: {string: i64} = {}` | 键是字符串、数字、布尔值，或它们组成的元组；`d[r, c]` 也能用。 |
| `xs[1:3] = ys` | `xs = xs[:1] + ys + xs[3:]` | 切片只能读，不能赋值。 |
| `lambda x: x * 2` | `fn(x): x * 2` | |
| `import math` | 不用写 | `math.sqrt(x)` 直接能用；写了 `import math` 也可以，不影响结果。 |
| `import requests`、`socket`、`http.server` | `http`、`net` | `http.get(url)`、`http.post(url, body)`，服务端 `http.serve`；支持 HTTPS。 |
| `import datetime` | `datetime` | `datetime.today()`、`date_from_iso(s)`、`end - start`、`datetime.timedelta(hours=1)`、`t.strftime(fmt)`。 |
| `import tkinter` | `ui` | `ui.window`、`ui.button`、`app.on_click(button, f)`、`app.run(window, state)`；用系统原生控件。 |
| `import threading`、`queue`、`concurrent.futures` | `thread` | `thread.spawn(f, x)` 后 `t.join()?`；`thread.Queue[T]`。 |
| `import re`、`json`、`csv`、`zlib`、`gzip`、`subprocess`、`hashlib`、`base64` | `re`、`json`、`csv`、`zlib`、`process`、`hashlib`、`base64` | 函数名同 Python；`re` 不支持反向引用与环视。 |
| `r"\d+"`、`"""..."""`、`r"""..."""` | 相同 | 三引号字符串（`"""..."""`、`r"""..."""`、`b"""..."""`）支持跨行并原样保留换行。 |
| `d.get(k)` | `d.get(k)` 是 `Option`；值是列表时写 `d.get(k, [])` | `d.get(k, [])` 给出字典里的那个列表，不复制。 |
| `d.get(k, []).append(x)` | `d.setdefault(k, []).append(x)` | 在 Python 里，键不存在时这个改动会丢掉。 |
| `{1, 2}`、`set()` | `{1, 2}`；空集合：`let s: {i64} = {}` | 字典能用什么当键，集合里就能放什么。 |
| `def f(x, n=1)`、`f(x, n=2)` | `fn f(x: i64, n: i64 = 1)`、`f(x, n=2)` | 默认值只能是常量，如 `1`、`[]`、`{}`。 |
| `b"\x00"`、`s.encode()`、`b.decode()` | 写法相同，类型叫 `bytes` | 下标读出 0–255 的整数。 |

## Zamak 新增的内容

- **所有权**：列表、字典和结构体赋值时会移动，旧名字不能再用；字符串、数字和由它们组成的元组还能接着用。只读参数自动借用。见[移动与复制](ownership.md)和[借用](borrowing.md)。
- **带检查的整数**：整数是 64 位的，溢出会让程序停下，而不是变成大整数。
- **枚举与 match**：带数据的 `enum`，`match` 会检查是否覆盖了所有情况。见[枚举、Option 与 match](enums.md)。
- **本机可执行文件**：`zam build` 生成一个小文件，不需要解释器就能运行。

## 暂时没有的功能

Zamak 还没有带继承的类、`@wrapping` 以外的装饰器、生成器、`async`。线程用 `std/thread`（见标准库一章）。参数默认值只能是常量（如 `5`、`"text"`、`[]`、`{}`），不支持 `*args` 和 `**kwargs`。

## 同一个程序的两种写法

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
