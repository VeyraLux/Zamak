# 语法总览

一页看清 Zamak 现在支持什么。每一行都链到详细章节；想看完整的行为说明和边界情况，点过去。

## 代码结构

块用缩进界定，不用花括号。块头（`fn`、`struct`、`if`、`while`、`for`、`match`、`catch`）以 `:` 结尾，下一行多缩进 4 个空格。空块写 `pass`。

```zamak,ignore
fn greet(name: string) -> string:
    if name == "":
        return "hello"
    return f"hello, {name}"
```

块头后可以跟一条同行语句（`if n < 1: return n`）。函数、结构体、枚举、接口或文件的第一行单独写一个字符串，就是说明文字，运行时不起作用。缩进里有 Tab 会报错，`zam fmt` 能修。花括号只用于字典、集合和 f 字符串。

详见[变量与类型](variables.md)、[控制流](control-flow.md)。

## 类型

| 类型 | 写法 | 说明 |
| --- | --- | --- |
| 整数 | `i64` | 溢出、除零在发布版也报错 |
| 浮点 | `f64` | IEEE 754，除以零终止程序 |
| 布尔 | `bool` | `and`、`or`、`not`，短路求值 |
| 字符串 | `string` | UTF-8，下标按字符算 |
| 字节 | `bytes` | `b"..."`，下标得 0–255 的整数 |
| 列表 | `[T]` | 可增长 |
| 字典 | `{K: V}` | 插入顺序，键是 `i64`、`f64`、`bool`、`string` 或它们的元组 |
| 集合 | `{K}` | `{1, 2}`，值的类型和字典的键一样 |
| 元组 | `(i64, string)` | 多返回值 |
| 结构体 | `struct Point:` | 字段逐行声明 |
| 枚举 | `enum Shape:` | 变体可带载荷 |
| 函数 | `fn(i64) -> bool` | 可作值传递 |
| 错误 | `T!E`、`!E` | 见下 |

详见[数字与运算符](operators.md)、[列表、字典、集合与元组](collections.md)。

## 函数

```zamak,ignore
fn add(a: i64, b: i64) -> i64:
    return a + b

fn largest[T](items: &[T]) -> T:      # 泛型，每种类型各生成一份
    ...

fn parse(s: &string) -> i64!string:   # 可能失败
    ...
```

参数可以是值、借用 `&T`、可变借用 `&mut T`，可以有默认值 `port: i64 = 80`，调用时可以按名字传 `connect(host, timeout=1.5)`。给参数或循环变量赋值，这个名字就是同一类型的新值，调用者的值和列表都不变；`&mut` 的则会改到它们。省略返回类型表示没有返回值。函数体最后一条表达式可以作为返回值。

详见[函数](functions.md)。

## 变量与所有权

```zamak,ignore
let n = 1              # 不可变
let mut count = 0       # 可变
count += 1

let a = [1, 2, 3]
let b = a               # a 被移走，之后不能用
let c = copy(a)         # 深复制
```

结构体、列表、字典移动；数字、布尔、字符串和由它们组成的元组还能接着用。

详见[移动与复制](ownership.md)。

## 借用

借用只在当前函数内有效，不越过函数返回。

```zamak,ignore
fn total(xs: &[i64]) -> i64:     # 只读借用
    ...

fn push_all(xs: &mut [i64]):      # 可变借用
    ...
```

借用不能存进结构体，不能返回，不能跨线程。这是不用写生命周期标注的原因。

详见[借用](borrowing.md)。

## 结构体与方法

```zamak,ignore
struct Point:
    x: f64
    y: f64

    fn norm(&self) -> f64:
        return math.sqrt(self.x * self.x + self.y * self.y)

fn main():
    let p = Point(x: 3, y: 4)
    println(p.norm())        # 5.0
```

字段可以有默认值，默认值是常量：`port: i64 = 8080`。

方法写在结构体的缩进块里，第一个参数是 `&self`、`&mut self` 或 `self`。没有 `self` 的是关联函数，用类型名调用：`Point.new(1, 2)`。

名字以 `_` 开头的字段只属于定义这个结构体的模块。在那个模块之外，不能用字面量构造这个结构体，它的字段也都只读。见[私有字段](modules.md#私有字段)。

详见[结构体与方法](structs.md)。

## 接口

```zamak,ignore
interface Shape:
    fn area(&self) -> f64

fn total[T: Shape](items: &[T]) -> f64:   # 约束：每种类型各生成一份
    ...

let shapes: [Shape] = [Circle(r=1.0), Square(side=2.0)]   # 接口值：按类型分派
```

有接口里全部方法的类型自动满足它。详见[结构体与方法](structs.md)。

## 枚举与 match

```zamak
enum Shape:
    Circle(r: f64)
    Empty

fn area(s: &Shape) -> f64:
    return match s:
        Circle(r): math.pi * r * r
        Empty: 0.0

fn main():
    let c = Shape.Circle(2.0)
    let e = Shape.Empty
    println(area(&c))
    println(area(&e))
```

`match` 要覆盖所有变体，或者以 `_` 结尾。内置 `Option[T]`，也写成 `T | None`，变体是 `Option.Some(v)` 和 `Option.None`；后者可以直接写 `None`，用 `x is None` 判断。判断之后，肯定不是 `None` 的变量或字段就是 `T` 类型，直到它可能又变了。要 `Option[T]` 的地方给 `T` 的值，就是 `Option.Some(值)`，`==` 和 `!=` 的一边也一样；借来的列表、字典和结构体不会自动包。

详见[枚举、Option 与 match](enums.md)。

## 字符串

```zamak,ignore
let name = "world"
println(f"hello, {name}")          # 插值
println(f"x = {count + 1}")        # 花括号里可写表达式

let parts = "a,b,c".split(",")
println(parts.len())               # 3
println(name.upper())              # WORLD
```

字符串方法不用导入，直接调。支持 `strip`、`startswith`、`endswith` 这些 Python 名字。

详见[字符串](strings.md)。

## 列表与字典

```zamak,ignore
let mut xs: [i64] = [3, 1, 2]
xs.push(4)
xs.sort()
println(xs[0])          # 1
println(xs[-1])         # 4，负数从末尾数
println(xs[1:3])        # [2, 3]
println(xs[::-1])       # [4, 3, 2, 1]

let mut counts: {string: i64} = {}
counts["a"] = 1
println(counts.get("b", 0))   # 0
del counts["a"]
```

空列表、空字典要写类型标注。`for x in &xs` 只借用不移走。

集合写 `{1, 2, 3}`，类型 `{i64}`。

推导式和循环的几个帮手同 Python：

```zamak,ignore
let squares = [x * x for x in range(10) if x % 2 == 0]
let lengths = {word: len(word) for word in words}
let total = sum(item.price for item in items)

for i, x in enumerate(xs):          # 也可以写 enumerate(xs, 1)
for a, b in zip(xs, ys):
for k, v in counts.items():
for i in range(10, 0, -2):
for x in reversed(xs):
for n in map(len, words):
for x in filter(fn(x): x > 0, xs):
```

详见[列表、字典、集合与元组](collections.md)。

## 错误处理

```zamak,ignore
fn read(path: &string) -> string!string:
    return fs.read(path)?

fn main() -> !string:
    let text = read("a.txt")?
    println(text)
    return null
```

`T!E` 表示成功返回 `T`、失败返回 `E`。`fail expr` 立刻产生错误，`call?` 向下传递错误，`call catch e:` 就地处理。`main` 可以带错误类型，未捕获的错误写到 stderr 并以退出码 1 结束。

详见[处理错误](errors.md)。

## 函数值与闭包

```zamak,ignore
fn apply(f: fn(i64) -> i64, n: i64) -> i64:
    return f(n)

let double = fn(x: i64) -> i64: x * 2
println(apply(double, 5))     # 10
```

匿名函数可以读外层局部变量。捕获变量的闭包不能存进结构体、不能返回、不能活得比变量久，所以不需要垃圾回收。

详见[函数](functions.md)。

## 泛型

```zamak,ignore
fn largest[T](items: &[T]) -> T:
    ...

struct Pair[A, B]:
    first: A
    second: B

let p = Pair(i64, string)(first: 1, second: "one")
```

泛型目前按类型各生成一份代码（单态化）。调用处按实参推断类型参数，也可以在方括号里显式写出类型实参，例如 `f[i64](x)`。

详见[函数](functions.md)。

## 调用 C

```zamak,ignore
extern fn sqrt(x: f64) -> f64

fn main():
    println(sqrt(16.0))
```

`extern fn` 声明后用同名 C 函数。C 标准库开箱即用，其他库在 `zam.toml` 的 `[native]` 里配置源码、头文件和要链接的库。`extern type Db: "sqlite3", close = sqlite3_close` 声明 C 句柄，离开作用域时自动释放。

详见[调用 C 代码](c-libraries.md)。

## 标准库

| 模块 | 提供 |
| --- | --- |
| `std/string` | 分割、拼接、查找、裁剪、大小写 |
| `std/bytes` | 十六进制、全零字节串 |
| `std/io` | 不换行输出、读一行、读全部 |
| `std/fs` | 读写文本或字节、追加、列目录、创建、删除、改名 |
| `std/path` | join、父目录、文件名、扩展名 |
| `std/env` | 命令行参数、环境变量、退出 |
| `std/math` | sqrt、pow、三角、取整、常量 |
| `std/time` | 当前时间、单调时钟、休眠、ISO 格式 |
| `std/datetime` | 日期与时间：计算、解析与 `strftime` |
| `std/random` | 整数、浮点、设置种子 |
| `std/fmt` | 保留小数位 |
| `std/process` | 运行其他程序，取得输出与退出码 |
| `std/json` | 解析与生成 JSON |
| `std/csv` | 解析与生成 RFC 4180 CSV 行和字典 |
| `std/zlib` | DEFLATE、zlib、gzip 压缩与 CRC-32 / Adler-32 |
| `std/image` | RGBA8 像素操作，PNG 与基线 JPEG 编解码 |
| `std/net`、`std/http` | TCP 连接与监听；HTTP 客户端与服务端 |
| `std/re` | 正则表达式 |
| `std/thread` | 线程（`spawn`、`join`）与线程之间的队列 |
| `std/ui` | 原生控件的窗口程序，见[窗口程序](gui.md) |
| `std/hashlib`、`std/base64` | SHA-256、SHA-1、MD5、HMAC，base64 |

不用导入的 Python 内置：`len`、`abs`、`round`、`divmod`、`pow`、`hex`、`oct`、`bin`、`min`、`max`、`sum`、`sorted`、`any`、`all`、`enumerate`、`zip`、`reversed`、`range`、`list`、`set`、`dict`、`str`、`int`、`float`、`ord`、`chr`、`input`、`print`。

详见[标准库速览](standard-library.md)。

## 目前不支持

- 宏
- 类继承
- 泛型特化、类型级编程
- 借用跨函数返回（要靠返回值移交所有权）

`zam check` 会为这些写法给出明确报错，不会静默放过。
