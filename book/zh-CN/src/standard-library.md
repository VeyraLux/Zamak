# 标准库速览

标准库覆盖了命令行程序的日常需要：输入输出、文件、参数、数学、时间和随机数。用 `name.function(...)` 调用模块里的函数，不用先导入模块。

## 内置函数

下面这些不带模块名：

| 函数 | 作用 |
| --- | --- |
| `print(x)` | 就是 Python 的 `print`：把值用空格隔开（或者用 `sep=", "` 指定）打印出来再换行。`end=""` 换掉末尾的换行，`flush=True` 马上把文字写出去。 |
| `println(x)` | 和 `print` 一样，只是总是换行，所以没有 `end=`。 |
| `input()`、`input(prompt)` | 先显示 `prompt`（不换行），再读一行输入，去掉行尾的换行。 |
| `len(x)` | 字符串的字符数，或列表、字典的元素数。 |
| `str(x)` | 把值转成文字，与 `"{x}"` 相同。 |
| `int(x)`、`float(x)` | 转换数字，或解析文字（可能失败）。 |
| `abs(x)` | 绝对值。 |
| `min(a, b, ...)`、`max(a, b, ...)` | 两个或更多同类型的值里最小、最大的。和 `f64` 放在一起的整数字面量按小数算，`0` 就是 `0.0`。 |
| `round(x)`、`round(x, 2)` | 取整，或保留几位小数。正好在中间时取偶数那一边。 |
| `divmod(a, b)` | `(a // b, a % b)`。 |
| `pow(a, b)`、`pow(a, b, m)` | `a ** b`，以及不产生大数的 `a ** b % m`。 |
| `hex(n)`、`oct(n)`、`bin(n)`、`int(text, 16)` | 转成 `0xff` 这样的文字，再转回来（可能失败）。 |
| `ord(ch)`、`chr(n)` | 单个字符的码点；码点对应的字符。 |
| `min(xs)`、`max(xs)`、`sum(xs)`、`sum(xs, start)`、`sorted(xs)` | 统计或排序一个列表、集合、字符串里的字符或字典的键。`bool` 列表的和是 `True` 的个数。 |
| `min(xs, default=0)`、`max(xs, default=None)` | `xs` 是空的时候的结果。不写 `default=` 时空列表会让程序停下；写 `None` 时结果是 `Option`。 |
| `map(f, xs)`、`filter(f, xs)` | 对每一项给出 `f(x)`，或只给出 `f(x)` 为真的项，一次给一个：用 for 走，传给别的函数，或用 `list(...)` 存下来。 |
| `sorted(xs, key=f, reverse=True)`、`min(xs, key=f)`、`max(xs, key=f)` | 按 `f` 返回的键排序或挑选，与 Python 相同。`xs.sort(key=f, reverse=True)` 就地排序。键是元组时（如 `key=fn(p): (-p.age, p.name)`）依次按每一项排序。`f` 可以是内置函数或字符串方法：`key=len`、`key=str.lower`、`key=counts.get`。 |
| `copy(&x)` | 深复制。 |

## 读取输入

`input` 和 Python 一样：显示提示，等用户输入一行，返回去掉换行的这一行：

```zamak,check
fn main() -> !string:
    let name = input("Your name: ")
    let age = int(input("Your age: "))?
    println(f"Hi {name}, next year you'll be {age + 1}.")
```

如果 `input` 还没读到一行输入就结束了，程序会报错停下，就像 Python 里没人接住的 `EOFError`。要一直读到输入结束，用 `std/io` 里的 `io.read_line`。

`io.read_line` 每次读一行，输入结束时返回 `False`。下面的程序给读到的每一行编号：

```zamak,check
fn main() -> !string:
    let mut line = ""
    let mut n = 0
    while io.read_line(&mut line)?:
        n += 1
        println(f"{n}: {line}")
```

```sh
printf "alpha\nbeta\n" | zam run number.zm
```

```text
1: alpha
2: beta
```

- `io.read_all()` 把标准输入全部读成一个字符串。
- `io.print(text)` 打印但不换行，`io.eprintln(text)` 向标准错误打印一行。
- `io.flush()` 把标准输出缓冲着的文字写出去。在终端里输出是一行一行写的，不换行的文字可能停在缓冲区里；`print(text, end="", flush=True)` 一次做完这两件事。

## 参数与环境变量：std/env

```zamak,check
fn main() -> !string:
    let args = env.args()
    if len(args) == 0:
        usage()
        env.exit(2)
    let name = env.arg(0)?
    let home = env.var("HOME") catch e: "unknown"
    println(f"hello, {name}; home is {home}")

fn usage():
    println("usage: greet NAME")
```

- `env.args()` 返回参数列表，不含程序名。`env.arg(i)` 返回一个参数，参数不存在时失败。
- `env.var(name)` 读取环境变量，没有设置时失败。
- `env.exit(code)` 以 0 到 255 之间的状态码结束程序。
- `env.program()` 是程序的文件名，不带目录和 `.exe`。读命令行选项见 [std/cli](#命令行参数stdcli)。

## 文件与路径：std/fs 和 std/path

```zamak
fn main() -> !string:
    fs.mkdir("notes")?
    let file = path.join("notes", "todo.txt")
    fs.write(file, "buy milk\n")?
    fs.append(file, "write tests\n")?
    println(fs.read(file)?.lines())
    println(fs.exists(file))
    println(fs.list("notes")?)
    println(f"{path.name(file)} {path.stem(file)} {path.suffix(file)}")
    fs.remove(file)?
    fs.remove("notes")?
    println(fs.exists("notes"))
```

```text
['buy milk', 'write tests']
True
['todo.txt']
todo.txt todo .txt
False
```
| 函数 | 作用 |
| --- | --- |
| `fs.read(p)`、`fs.write(p, text)`、`fs.append(p, text)` | 读写整个文件。 |
| `fs.read_bytes(p)`、`fs.write_bytes(p, data)`、`fs.append_bytes(p, data)` | 按字节读写文件，见下文的 `bytes`。 |
| `fs.exists(p)`、`fs.is_file(p)`、`fs.is_dir(p)`、`fs.size(p)` | 查看路径的情况。 |
| `fs.list(dir)` | 目录里的名字，已排序。 |
| `fs.mkdir(p)` | 创建目录及其上级目录。 |
| `fs.remove(p)`、`fs.rename(a, b)` | 删除文件或空目录；重命名。 |
| `fs.open_folder(p)` | 在系统文件管理器中打开已存在的目录。 |
| `path.join`、`path.parent`、`path.name`、`path.stem`、`path.suffix` | 以文字方式拼接和拆分路径。 |

所有访问文件系统的函数都可能失败，所以它们会返回错误，用 `?` 或 `catch` 处理。`fs.open_folder(p)` 不会创建缺失的目录，路径不存在、无效或不是目录时直接报错。

## 数学与格式化：std/math 和 std/fmt

`std/math` 的函数和 Python 的 `math` 模块名字、参数、结果都相同：

| 函数 | 作用 |
| --- | --- |
| `floor(x)`、`ceil(x)`、`trunc(x)` | 取整成 `i64`：向下、向上、向零。 |
| `sqrt`、`cbrt`、`pow(x, y)`、`exp`、`exp2`、`expm1` | 开方与乘幂。 |
| `log(x)`、`log(x, base)`、`log2`、`log10`、`log1p` | 对数。 |
| `sin`、`cos`、`tan`、`asin`、`acos`、`atan`、`atan2(y, x)`、`sinh`、`cosh`、`tanh`、`asinh`、`acosh`、`atanh`、`degrees`、`radians` | 三角函数，角度用弧度。 |
| `hypot(x, y, ...)`、`dist(p, q)` | 向量的长度；两点的距离，点写成元组或列表。 |
| `fsum(xs)`、`prod(xs)`、`prod(xs, start=1)` | 只舍入一次的求和；连乘。 |
| `gcd(a, b, ...)`、`lcm(a, b, ...)`、`factorial(n)`、`comb(n, k)`、`perm(n, k)`、`isqrt(n)` | 整数函数，返回 `i64`。 |
| `isclose(a, b)`、`isnan(x)`、`isinf(x)`、`isfinite(x)` | 判断。`isclose` 还收 `rel_tol=` 和 `abs_tol=`。 |
| `fabs`、`fmod`、`remainder`、`copysign`、`ldexp`、`nextafter`、`ulp`、`erf`、`erfc` | 其余的 f64 函数。 |

常量有 `math.pi`、`math.e`、`math.tau`、`math.inf` 和 `math.nan`。NaN 打印成 `nan`，无穷大打印成 `inf`。`math.round(x)`、`math.abs(x)`、`math.min(a, b)`、`math.max(a, b)` 是 Zamak 自己的，返回 `f64`。

算不出结果时，程序会停下并说明原因，Python 在这些地方抛 `ValueError` 或 `OverflowError`。例如 `math.sqrt(-1)` 停下时显示 `math.sqrt(x)：x 是负数`。

`std/fmt` 提供 `fmt.fixed(x, digits)`：

```zamak

fn main():
    let r = 2.5
    println(fmt.fixed(math.pi * r * r, 2))
    print(math.floor(-2.5), math.ceil(-2.5), math.hypot(3, 4))
    print(math.gcd(1920, 1080), math.comb(49, 6), math.isclose(0.1 + 0.2, 0.3))
```

```text
19.63
-3 -2 5.0
120 13983816 True
```

`examples/values/math_functions.zm` 里有更多用法。

## 时间与随机数：std/time 和 std/random

```zamak

fn main():
    let start = time.monotonic()
    random.seed(7)
    let first = random.randint(1, 6)
    random.seed(7)
    let again = random.randint(1, 6)
    println(first == again)
    println(first >= 1 and first <= 6)
    println(time.iso_utc(0))
    println(time.monotonic() >= start)
```

```text
True
True
1970-01-01T00:00:00Z
True
```
- `time.time()` 是自 1970 年以来的秒数，`time.monotonic()` 用来测量时长，`time.sleep(seconds)` 暂停。`time.iso_utc(t)` 和 `time.iso_local(t)` 格式化时间。
- `random.randint(a, b)` 包含两端，`random.randrange(a, b)` 不包含 `b`。`random.random()` 返回 [0, 1) 之间的 `f64`，`random.uniform(a, b)` 返回 [a, b) 之间的值。`random.seed(n)` 让随机序列可以重现，写测试时很有用。

## 大整数：std/bigint

`i64` 放不下时程序会停下。需要更多位数时（像 Python 的 `int` 那样），用 `BigInt`：

```zamak

fn main() -> !string:
    let n = bigint.parse("123456789012345678901234567890")?
    println(n * n)
    println(bigint.from_int(2).pow(100))
    println(n // bigint.from_int(-11))
    println(n % bigint.from_int(-11))
```

```text
15241578753238836750495351562536198787501905199875019052100
1267650600228229401496703205376
-11223344455667788991021324354
-4
```
- `bigint.parse(text)` 读一个十进制整数，有其他字符就报错；`bigint.from_int(n)` 把 `i64` 转过来。
- `+`、`-`、`*`、`//`、`%`、`-x` 和比较运算都能用，结果都是精确的。`//` 向下取整，`%` 和除数同号，同 Python。除以零时程序停下。
- `pow(n)`、`abs()`、`to_int()`（放不进 `i64` 时报错）。`println`、`str()`、`f"{n}"` 显示十进制数字。
- 运算符只在左边的值上找方法，所以要写 `n * bigint.from_int(3)`，不能写 `n * 3`。

## 日期与时间：std/datetime

`std/datetime` 的用法参考 Python 的 `datetime`：

```zamak

fn main() -> !string:
    let due = datetime.date_from_iso("2026-11-01")?
    println(due.add_days(30).isoformat())
    println(due.weekday())
    println(due.strftime("%A, %d %B %Y"))
    let start = datetime.date(2026, 1, 1)?
    println(due.days_since(start))
    let t = datetime.datetime_from_iso("2026-11-01T08:30:00+08:00")?
    println(t.to_utc().isoformat())
```

```text
2026-12-01
6
Sunday, 01 November 2026
304
2026-11-01T00:30:00+00:00
```
两个时间相减得到 `TimeDelta`，和 Python 的 `timedelta` 一样：

```zamak

fn main() -> !string:
    let start = datetime.datetime_from_iso("2026-11-01T08:00:00+08:00")?
    let end = datetime.datetime_from_iso("2026-11-01T09:30:15.500+08:00")?
    let took = end - start
    println(took.total_seconds())
    println(took)
    println((end + datetime.timedelta(days=1)).isoformat())
    println(start < end)
```

```text
5415.5
1:30:15.500000
2026-11-02T09:30:15.500000+08:00
True
```
- `Date` 有 `year`、`month`、`day`。`datetime.today()` 是今天的日期，`datetime.date(y, m, d)` 会检查数值是否合法。年份是 1 到 9999，同 Python；加减超出这个范围时程序停下，报 `date value out of range`。
- `DateTime` 还有 `hour`、`minute`、`second`、`microsecond` 和 `offset`（比 UTC 快多少秒）。`datetime.now()` 用本地时区，`datetime.utcnow()` 用 UTC，`datetime.from_timestamp(t)` 把 `time.time()` 的值转成时间。
- `end - start` 得到 `TimeDelta`，有 `days`、`seconds`、`microseconds` 三个字段（都是整数）和 `total_seconds()`。用 `datetime.timedelta(days=1, hours=2)` 创建。时间加上或减去 `TimeDelta` 还是时间，`3 * delta` 也可以写。日期减去 `TimeDelta` 只减它的整天部分，同 Python。`<`、`>`、`==` 比较的是实际时刻，时区不同也没关系。`TimeDelta` 显示成 Python 的样子，例如 `2 days, 1:30:15.500000`。
- `add_days(n)`、`days_since(other)`、`add_seconds(s)`、`seconds_since(other)` 也能做加减。`weekday()` 星期一是 0。
- `isoformat()`、`strftime(format)`、`date_from_iso(text)`、`datetime_from_iso(text)` 在时间和文字之间转换。文字里只能有 ASCII 数字，时、分、秒各两位，同 Python 的 `fromisoformat`；`+123-01-01`、`T8:30` 会报错。文字前后的空白不算。
- 日期和时间只含数字，赋值时像数字一样复制。和 Python 一样，它们不能修改：可以读 `d.year`，但 `d.year = 2027` 会报错，要别的日期就构造一个新值，例如 `d.add_days(1)` 或 `d.replace(year=2027)?`。`replace` 可以换 `year`、`month`、`day` 中的任意几项，`DateTime` 还能换 `hour`、`minute`、`second`、`microsecond` 和 `offset`；钟面上的时间照改，不换算时区，同 Python。结果不存在时报错：1 月 31 日 `replace(month=2)` 报 `day is out of range for 2026-02: 31`，不会挪到别的日子。`println(d)` 显示 `2026-11-01`，`DateTime` 显示 `2026-11-01 08:30:00+08:00`，同 Python 的 `str()`。和 Python 一样，`json.encode` 不能直接写日期；请存 `d.isoformat()`，读回来时用 `datetime.date_from_iso`。

## 字符串：std/string

每个字符串函数都可以当方法用，所以很少需要导入 `std/string`。常用的见[字符串](strings.md)一章，完整列表包括：

- 测量与比较：`len`、`byte_len`、`starts_with`、`ends_with`、`contains`、`count`、`find`、`find_from`、`index`。
- 变换：`trim`、`lower`、`upper`、`replace`、`repeat`、`pad_left`、`pad_right`、`slice`。
- 切分与连接：`split`、`words`、`lines`、`join`、`chars`。
- 转换：`parse_i64`、`parse_f64`、`codepoints`、`from_code`、`encode`、`bytes`、`from_bytes`。

## 字节：std/bytes

`bytes` 的方法 `decode` 和 `hex` 不用导入；创建字节串的函数在 `std/bytes` 里：

```zamak

fn main() -> !string:
    let key = bytes.from_hex("de ad be ef")?
    println(key)
    println(key.hex())
    println(bytes.zeros(4))
```

```text
b'\xde\xad\xbe\xef'
deadbeef
b'\x00\x00\x00\x00'
```
| 函数 | 作用 |
| --- | --- |
| `b.decode()` | 按 UTF-8 解码成字符串，不合法时返回错误。 |
| `b.hex()` | 十六进制文本，每个字节两位小写数字。 |
| `bytes.from_hex(text)` | 解析十六进制文本，两位一组，组之间可以有空白。 |
| `bytes.zeros(n)` | n 个零字节。 |
| `fs.read_bytes(p)`、`fs.write_bytes(p, data)`、`fs.append_bytes(p, data)` | 按字节读写文件。 |

## 运行其他程序：std/process

`std/process` 的形状照 Python 的 `subprocess`。参数列表的第一项是程序（在 `PATH` 里找），其余原样传给它，不经过 shell：

```zamak,ignore

fn main() -> !string:
    let result = process.run(["git", "status", "--short"])?
    println(result.code)
    println(result.stdout)
    let version = process.check_output(["git", "--version"])?
    println(version.trim())
    process.call(["git", "log", "-1"])?
```

| 函数 | 作用 |
| --- | --- |
| `process.run(args, input="", capture=true, show_console=false)` | 运行并等待，返回 `Completed`：`code`、`stdout`、`stderr`。 |
| `process.check_output(args, input="")` | 返回标准输出；退出码不是 0 时返回错误，错误里带标准错误的内容。 |
| `process.call(args)` | 输入输出都用当前终端，返回退出码。 |

程序找不到时返回错误。在 Windows 上：

- `.bat` 和 `.cmd` 脚本要经过 `cmd /c` 运行（同 Python）。
- 捕获到的 `stdout` 和 `stderr` 会原样保留合法 UTF-8，否则按系统 ANSI 代码页（如中文 Windows 的 GBK / CP936）转成 UTF-8。
- `capture=true` 时，或在 `--noconsole` 程序里调用 `process.run` 时，默认不弹出子进程控制台窗口（`CREATE_NO_WINDOW`）。调试时传 `capture=false, show_console=true` 可允许显示控制台。

## JSON：std/json

`json.loads` 把文字解析成 `Json`，`json.dumps` 把 `Json` 写成文字。取值的方法都可能失败，可以用 `?` 一路接下去：

```zamak
fn main() -> !string:
    let user = json.loads(r"""{"name": "Ada", "langs": ["Zamak", "C"]}""")?
    println(user.get("name")?.as_str()?)
    println(user.get("langs")?.item(0)?.as_str()?)
    println(json.dumps(user)?)
```

```text
Ada
Zamak
{"name": "Ada", "langs": ["Zamak", "C"]}
```
- `Json` 是枚举：`Null`、`Bool`、`Int`、`Float`、`Str`、`Array`、`Object`，可以直接构造，例如 `json.Json.Int(1)`。
- 取值：`get(key)`、`item(index)`、`as_str()`、`as_f64()`、`as_i64()`、`as_bool()`、`is_null()`、`len()`、`keys()`。
- 数字和 Python 一样分两种：没有小数点和指数的是 `Int`（`i64`），其余是 `Float`（`f64`）。写出时原样保留，`1` 还是 `1`，`1.0` 还是 `1.0`。超出 `i64` 的整数报错，不会变成四舍五入的浮点数。`as_f64()` 也接受 `Int`；`as_i64()` 只接受 `Int`，`1.5` 和 `1.0` 都报错。
- `json.dumps(value, indent=2)` 分行缩进。
- JSON 里没有 NaN 和无穷大，所以 `json.dumps` 和 `json.encode` 遇到它们会返回错误，并指出值在哪里，如 `[1].due: the value is nan, ...`。它们不会写成 `null`，因为读回来值就变了。写之前可以用 `math.isfinite(x)` 检查。

### 结构体与 JSON 互相转换

`json.encode(value)` 把任何结构体、列表、字典等值写成 JSON 文字，`json.decode(text)` 读回来。要读成什么类型，写在标注里：

```zamak

struct Task:
    id: i64
    text: string
    tags: [string]
    due: Option[string]

fn main() -> !string:
    let tasks = [Task(id: 1, text: "write", tags: ["work"], due: Option.None)]
    let text = json.encode(tasks)?
    println(text)
    let back: [Task] = json.decode(text)?
    println(back[0].text)
    let bad: [Task] = json.decode(r"""[{"id": 2, "text": "x", "tags": [7]}]""") catch e:
        println(e)
        return
```

```text
[{"id": 1, "text": "write", "tags": ["work"], "due": null}]
write
[0].tags[0]: the JSON value is not a string
```
- 结构体是对象，键就是字段名；列表是数组，键为 `string` 或 `i64` 的字典是对象，`Option` 是 `null` 或值。缺少某个键时，用字段的默认值；`Option` 字段没有默认值时是 `None`。
- 没有数据的枚举变体是字符串（如 `"Empty"`），带数据的是带 `"type"` 键的对象（如 `{"type": "Circle", "r": 1.5}`）。
- 文字和类型对不上时，错误里带着位置：`[0].tags[0]`、`.shape.h: missing`。
- `json.to_json(value)` 与 `json.from_json(j)` 在值和 `Json` 之间转换（不经过文字）。
- JSON 文本用单引号或三引号写最方便：`'{"id": 1}'`。

## 数据库：std/sqlite

`std/sqlite` 就是 SQLite，已经编进了 `zam`，不用另装。`sqlite.connect(path)` 打开数据库文件，没有就新建；`":memory:"` 打开一个只在内存里的数据库。连接离开作用域时自动关闭。

```zamak

struct Note:
    id: i64
    title: string
    pinned: bool
    body: Option[string]

struct Draft:
    title: string
    pinned: bool

fn main() -> !string:
    let db = sqlite.connect(":memory:")?
    db.execute_script("CREATE TABLE notes (id INTEGER PRIMARY KEY, title TEXT NOT NULL, pinned BOOLEAN NOT NULL DEFAULT 0, body TEXT)")?
    db.execute("INSERT INTO notes (title, body) VALUES (?, ?)", [sqlite.text("milk"), sqlite.text("2 L")])?
    db.execute_named("INSERT INTO notes (title, pinned) VALUES (:title, :pinned)", &Draft(title: "rent", pinned: true))?
    let notes: [Note] = db.query("SELECT * FROM notes ORDER BY id", [])?
    for note in notes:
        println(f"{note.id} {note.title} {note.pinned} {note.body}")
```

```text
1 milk False 2 L
2 rent True None
```
| 方法 | 作用 |
| --- | --- |
| `db.execute(sql, params)` | 执行一条带 `?` 参数的语句，返回改动的行数。 |
| `db.execute_named(sql, &value)` | 执行一条语句，每个 `:name` 参数取结构体或字典里同名字段的值。 |
| `db.execute_script(sql)` | 执行几条用分号隔开的语句，不带参数。 |
| `let rows: [T] = db.query(sql, params)?` | 把每一行读成 `T`，列名对应字段名。 |
| `db.query_rows(sql, params)` | 每一行是按列顺序排的 `sqlite.Value` 列表。 |
| `db.query_json(sql, params)` | 结果是 `Json` 数组，每一行是一个对象。 |
| `db.last_id()`、`db.changes()` | 最近一条 `INSERT` 的行号，以及最近一条语句改动的行数。 |

参数用 `sqlite.integer(n)`、`sqlite.real(x)`、`sqlite.text(s)`、`sqlite.null()` 写，名字和 SQLite 的列类型一样。

存进去什么，读出来就是什么；放不进去的直接报错，绝不悄悄改值：

- 整数保留 `i64` 的每一位。
- `bool` 存成 `0` 或 `1`；声明成 `BOOLEAN` 的列读回 `True` 或 `False`。
- `NULL` 读成 `Option.None`；字段不是 `Option` 时报错。
- 列表或结构体字段放不进一列。把 `json.encode(...)` 存进字符串字段，或者另建一张表。
- `execute` 和各个查询方法只执行一条语句；要执行几条，用 `execute_script`。
- 另一个连接正在写时，语句最多等 5 秒，之后才报告数据库被锁住。

## 命令行参数：std/cli

`std/cli` 把命令行选项读进一个结构体。每个字段就是一个选项，字段的类型决定怎么读，不用再另外声明：

```zamak

struct Options:
    all: bool
    due: Option[string]
    tag: [string]
    count: i64
    args: [string]

fn main() -> !string:
    let given: [string] = ["--all", "--tag", "work", "--tag=home", "--count", "3", "report.txt"]
    let o: Options = cli.parse(given)?
    println(f"{o.all} {o.due} {o.tag} {o.count} {o.args}")
    let wrong: [string] = ["--count", "three"]
    let bad: Options = cli.parse(wrong) catch e:
        println(e)
        return
```

```text
True None ['work', 'home'] 3 ['report.txt']
--count needs a whole number, not three
```
| 字段类型 | 命令行上的写法 |
| --- | --- |
| `bool` | `--all` 是开关：写了就是 `True`。 |
| `i64`、`f64`、`string` | `--count 3` 或 `--count=3`。必须写，类型不对时报错。 |
| `Option[...]` | 可以不写，没写时是 `None`。 |
| `port: i64 = 8080` | 可以不写，没写时用默认值。`tag: [string] = ["new"]` 这样的列表，命令行上写了就换掉默认值。`color: bool = True` 用 `--no-color` 关掉。 |
| `[...]` | 可以写几次：`--tag a --tag b`。 |
| `args: [...]` | 收集位置参数。没有这个字段时，出现位置参数就报错。`--` 之后的都算位置参数。 |

- 字段名里的下划线在命令行上写成横线：`dry_run` 对应 `--dry-run`。
- 不认识的选项、缺了值、同一个选项写两次，都会报错并指出是哪个选项。
- `-h` 和 `--help` 打印所有选项后退出。
- 在程序里读真正的命令行参数，写 `let o: Options = cli.parse_or_exit(env.args())`。出错时它打印错误和提示，以状态 2 退出，与 Python 的 `argparse` 一样。
- 有子命令时，先自己读第一个参数，再解析剩下的：`cli.parse(args[1:])`。`examples/apps/todo` 就是这样做的。
- `env.program()` 是程序的文件名，不带目录和 `.exe`。

## 正则表达式：std/re

`std/re` 的函数与 Python 的 `re` 同名同参数，位置按字符计算。表达式里反斜杠多，用原始字符串 `r"..."` 写：

```zamak

fn main() -> !string:
    let text = "order 12, order 345"
    println(re.findall(r"\d+", text)?)
    println(re.sub(r"order (\d+)", r"#\1", text)?)
    match re.search(r"(?P<id>\d{3})", text)?:
        Some(m): println(m.named("id")?)
        None: println("none")
```

```text
['12', '345']
#12, #345
345
```
- 函数：`search`、`match`、`fullmatch`、`findall`、`finditer`、`sub`、`split`、`escape`、`compile`；标志 `re.IGNORECASE`、`re.MULTILINE`、`re.DOTALL`，也可以在表达式开头写 `(?i)`。
- 匹配结果 `Match`：`group(i)`、`named(name)`、`groups()`、`start(i)`、`end(i)`。
- 匹配时间与文字长度成线性关系，写坏的表达式也不会让程序卡死。代价是不支持反向引用 `\1` 和环视 `(?=...)`，写了会报错。

## 网络：std/net 和 std/http

`std/http` 发 HTTP 请求，形状参考 Python 的 `requests`：

```zamak,ignore

fn main() -> !string:
    let r = http.get("https://example.com/")?
    println(r.status)
    println(r.headers["content-type"])
    println(r.text()?)
    let reply = http.post("http://localhost:8000/notes", "buy milk")?
    println(reply.ok())
```

| 函数 | 作用 |
| --- | --- |
| `http.get(url, params={}, headers={}, timeout=30.0)` | GET 请求，返回 `Response`。`params` 编码后接在 URL 的查询串里，同 `requests`。 |
| `http.post(url, body, content_type="text/plain; charset=utf-8")`、`http.post_json(url, value)` | POST 文字，或把任何值写成 JSON 发出去。两者也接受 `params` 和 `headers`。 |
| `http.request(method, url, body, headers)` | 任意方法，自己给请求头与 `bytes` 请求体。 |
| `http.urljoin(base, link)` | 按网页地址补全链接，与 Python 的 `urllib.parse.urljoin` 相同。 |
| `Response` | `status`、`reason`、`url`（跟随重定向后的最终 URL）、`headers`（键是小写）、`body`，以及 `text()`、`json()`、`ok()`。 |

服务端：`http.serve(host, port, handler)`（或用 `http.serve_with(host, port, state, handler)`、`http.serve_one_with` 给每个请求传入复制的状态）一直处理请求，每个请求交给 `handler`，它返回的 `Response` 发回给客户端。几个线程同时处理请求，一个慢请求不会挡住别的请求：

```zamak,ignore
fn hello(req: &http.Request) -> http.Response:
    http.respond(200, f"hello from {req.path}")

fn main() -> !string:
    http.serve("127.0.0.1", 8000, hello)?
```

请求会跟随重定向（301、302、303、307、308，最多 10 次），与 `requests` 相同；传 `follow=false` 可以拿到重定向本身。

`http.respond(status, text)` 与 `http.respond_json(status, value)` 构造响应，`value` 可以是 `Json`，也可以是结构体、列表等任何能写成 JSON 的值。`Request` 有 `method`、`path`、`query`、`headers`、`body`，还有 `text()`、`json()`、解码好的查询参数 `args()`，以及取其中一个的 `arg(name, default="")`。

- `handler` 同时在几个线程里运行，所以它不能捕获局部变量，传一个有名字的函数。用 `workers=n` 指定线程数；默认是处理器个数的两倍，至少 8 个。
- `http.quote(text)`、`http.unquote(text)`、`http.parse_query(query)` 对应 Python 的 `urllib.parse.quote`、`unquote`、`parse_qs`。
- [`examples/apps/notes`](https://github.com/VeyraLux/Zamak/tree/main/examples/apps/notes) 是一个完整的 REST 服务，笔记存在 SQLite 里。

`std/net` 是更底层的 TCP：`net.connect(host, port)` 得到连接，`net.listen(host, port)` 得到监听器，连接有 `send`、`recv`、`recv_all`、`set_timeout`。连接与监听器离开作用域时自动关闭。

### HTTPS 与 TLS

`https://` 开头的地址自动走 TLS，并校验服务器证书：证书要由受信任的根证书签发，名字要和主机名一致，否则请求失败，错误信息会说明原因。根证书来自系统（Windows 的证书库，Linux 和 macOS 的常见证书文件）；设置环境变量 `SSL_CERT_FILE` 可以改用你自己的 PEM 文件。

服务端给 `serve` 传上证书和私钥（都是 PEM 文件）就是 HTTPS：

```zamak,ignore
http.serve("0.0.0.0", 8443, hello, cert_file="cert.pem", key_file="key.pem")?
```

在 `std/net` 里，`conn.start_tls(host)` 在已有的连接上开启 TLS（客户端），`listener.accept_tls(cert_file, key_file)` 接受一条 TLS 连接。之后照常用 `send` 和 `recv`。

TLS 由 [Mbed TLS](https://github.com/Mbed-TLS/mbedtls)（Apache-2.0）实现，`zam` 自带它的源码。程序第一次用到 `std/net` 或 `std/http` 时，`zam` 把它编译进缓存，要多花一些时间（通常十几秒）；之后直接复用。分发这样的程序时，请附上 Mbed TLS 的许可证。

## 线程与队列：std/thread

`thread.spawn(work, 参数...)` 在新线程里运行 `work`，写法同 Python 的 `executor.submit(work, *args)`。参数按值移交给新线程，之后原来的线程不能再用它们；`join()` 等线程结束并取回返回值：

```zamak,ignore
fn squares(start: i64, stop: i64) -> i64:
    let mut total = 0
    for i in range(start, stop):
        total += i * i
    total

fn main() -> !string:
    let mut tasks: [thread.Task[i64]] = []
    for k in range(4):
        tasks.push(thread.spawn(squares, k * 1000, (k + 1) * 1000))
    let mut total = 0
    for task in &tasks:
        total += task.join()?
    println(total)
```

`work` 有返回值时 `spawn` 返回 `Task[R]`，没有时返回 `Thread`。`work` 失败时，`join()` 以同样的错误失败。没有 `join` 的线程在句柄离开作用域时等它结束。

线程之间不共享可以修改的数据，所以不会有数据竞争。要传递数据就用队列 `Queue[T]`，它的形状参考 Python 的 `queue.Queue`：

| 写法 | 作用 |
| --- | --- |
| `let q: thread.Queue[string] = thread.queue()` | 新建队列，元素类型写在标注里。 |
| `q.put(item)?` | 放进一个元素，所有权一起移交。队列已关闭时失败。 |
| `q.get()` | 取出最早的元素；队列空时等待。关闭并取空之后返回 `Option.None`。 |
| `q.close()` | 关闭队列：不能再放，等待中的 `get` 立即醒来。 |
| `q.clone()` | 同一个队列的另一个句柄，可以交给别的线程。 |

```zamak,ignore
fn produce(q: thread.Queue[string], count: i64) -> !string:
    for i in range(count):
        q.put(f"item {i}")?
    q.close()

fn main() -> !string:
    let q: thread.Queue[string] = thread.queue()
    let worker = thread.spawn(produce, q.clone(), 3)
    while true:
        match q.get():
            Some(item): println(item)
            None: break
    worker.join()?
```

几点规则：

- 线程函数要直接写函数名，参数不能是借用（`&T`），因为新线程可能比原来线程里的值活得更久。
- 线程函数的错误要是字符串（`-> i64!string`）。
- `thread.cpu_count()` 给出逻辑处理器个数。`random` 的状态每个线程一份，`random.seed` 只影响调用它的线程。
- 多个线程的 `println` 按整行输出，不会互相插进去。

## 哈希与 base64：std/hashlib 和 std/base64

```zamak
fn main() -> !string:
    let data = "hello".encode()
    println(hashlib.sha256(data).hex())
    println(base64.b64encode(data))
    println(base64.b64decode("aGVsbG8=")?.decode()?)
```

```text
2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824
aGVsbG8=
hello
```
`std/hashlib` 有 `sha256`、`sha1`、`md5` 和 `hmac_sha256(key, data)`，结果是 `bytes`。`std/base64` 有 `b64encode`、`b64decode` 和 URL 安全的 `urlsafe_b64encode`、`urlsafe_b64decode`。

## 压缩：std/zlib

```zamak

fn main() -> !string:
    println(zlib.crc32(b"123456789"))
    let packed = zlib.gzip_compress(b"hello zamak")?
    let back = zlib.gzip_decompress(&packed)?.decode()?
    println(back == "hello zamak")
```

```text
3421780262
True
```
`std/zlib` 完全用纯 Zamak 实现，提供 `crc32`、`adler32`、`compress(data, level=6)`、`decompress`、`deflate(data, level=6)`、`inflate`、`gzip_compress` 与 `gzip_decompress`。压缩结果使用完整 Huffman 码表，系统 zlib 与 Pillow 可以直接解压。

## CSV 与图像：std/csv 和 std/image

```zamak

fn main() -> !string:
    let rows = csv.parse("item,qty\npen,3\nbook,1\n")?
    println(f"{len(rows)} {rows[1][0]}")
    let img = image.new(4, 2, r=10, g=20, b=30)?
    let png = image.encode_png(&img)?
    let dec = image.decode_png(&png)?
    let px = dec.get_pixel(0, 0)?
    println(f"{dec.width}x{dec.height} {px.0},{px.1},{px.2}")
```

```text
3 pen
4x2 10,20,30
```

- `std/csv`：按 RFC 4180 提供 `parse`、`parse_dicts`、`format`、`format_dicts`、`read`、`read_dicts` 与 `write`，支持可选 `delimiter`。
- `std/image`：纯 Zamak 实现 RGBA8 像素的 `Image` 与 PNG、基线 JPEG 编解码（`new`、`from_rgba`、`load`、`save`、`decode`、`encode_png`、`decode_png`、`encode_jpeg`、`decode_jpeg`），以及 `crop`、`resize`、`flip_horizontal`、`flip_vertical`、`fill`、`get_pixel`、`set_pixel`。在 `std/ui` 画布里可用 `Painter.draw_image` 和 `Painter.draw_image_fit` 直接绘制。

## 小结

- `len`、`int`、`sorted` 这样的内置函数不用导入。
- `std/io`、`std/env`、`std/fs`、`std/path` 处理输入、参数和文件；`std/bytes` 处理原始字节。
- `std/math`、`std/fmt`、`std/time`、`std/random` 处理数字、格式、时钟和随机数。
- `std/process`、`std/json`、`std/csv`、`std/zlib`、`std/image`、`std/re`、`std/hashlib`、`std/base64` 运行程序、读写结构化数据、压缩、编解码图像、匹配文字并计算哈希。
- `std/sqlite` 把数据存进 SQLite 数据库，查询结果直接读成结构体。
- `std/thread` 启动线程（`thread.spawn`），线程之间用 `Queue` 传递数据。
- 可能失败的函数返回错误，用 `?` 或 `catch` 处理。
