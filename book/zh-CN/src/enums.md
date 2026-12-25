# 枚举、Option 与 match

枚举是这样一种类型：它的值是几个变体中的一个，每个变体可以带自己的数据。枚举配合 `match`，可以精确地表达「是这几种情况之一」，编译器还会确保你处理了每一种情况。

## 声明枚举

每行列出一个变体。变体可以带有名字的数据，也可以不带：

```zamak
enum Shape:
    Circle(r: f64)
    Rect(w: f64, h: f64)
    Empty

fn main():
    let shapes: [Shape] = [Shape.Circle(1.5), Shape.Rect(2, 3), Shape.Empty]
    for s in shapes:
        println(s)
```

```text
Shape.Circle(1.5)
Shape.Rect(2.0, 3.0)
Shape.Empty
```

创建值时写枚举名、点和变体名，数据按位置传入：`Shape.Rect(2, 3)`。

## 用 match 读取数据

`match` 选出与变体对应的分支，并把数据绑定到名字上：

```zamak
enum Shape:
    Circle(r: f64)
    Rect(w: f64, h: f64)
    Empty

fn area(s: &Shape) -> f64:
    match s:
        Circle(r): 3.14159 * r * r
        Rect(w, h): w * h
        Empty: 0.0

fn main():
    println(area(Shape.Circle(1)))
    println(area(Shape.Rect(2, 3)))
    println(area(Shape.Empty))
```

```text
3.14159
6.0
0.0
```

`match` 借用这个值，所以分支读取数据时不会把它移走。不需要的数据用 `_` 代替名字跳过。

对调用结果做 `match` 时，别处都看不到这个值，所以分支里的名字拥有它的数据：可以修改，也可以移走，例如放进列表：

```zamak
struct Task:
    title: string
    tags: [string]

fn next_task() -> Option[Task]:
    Option.Some(Task(title: "write", tags: []))

fn main():
    let mut done: [Task] = []
    match next_task():
        Some(task):
            task.tags.append("today")
            done.append(task)
        None: pass
    println(done)
```

```text
[Task(title='write', tags=['today'])]
```

## 每种情况都要处理

`match` 漏掉某个变体时，程序无法通过编译：

```zamak,fails
enum Light:
    Red
    Yellow
    Green

fn next(light: &Light) -> Light:
    match light:
        Red: Light.Green
        Green: Light.Yellow

fn main():
    println(next(Light.Red))
```

```text
错误[ZM511]：对 Light 的 match 没有覆盖 Yellow；给每一个都加上分支，或者加一个 _ 分支
 --> main.zm:7:5
  |
7 |     match light:
  |     ^^^^^^^^^^^^
  = 提示：给每个缺少的变体加一个分支，或在最后加 `_:` 分支，并删掉 `_` 之后的分支
```

这正是用枚举而不用字符串或数字的主要原因：以后新增一个变体时，编译器会指出每一个需要补分支的 `match`。最后写一个 `_` 分支可以处理剩下的所有变体，但这样就失去了这份帮助，所以只在剩下的情况确实都一样时才用。

## 枚举的方法

和结构体一样，枚举也可以有方法，写在变体之后：

```zamak
enum Light:
    Red
    Yellow
    Green

    fn next(&self) -> Light:
        match self:
            Red: Light.Green
            Green: Light.Yellow
            Yellow: Light.Red

    fn seconds(&self) -> i64:
        match self:
            Red: 30
            Yellow: 3
            Green: 25

fn main():
    let mut light = Light.Red
    for i in range(4):
        println(f"{light} for {light.seconds()}s")
        light = light.next()
```

```text
Light.Red for 30s
Light.Green for 25s
Light.Yellow for 3s
Light.Red for 30s
```

两个枚举值是同一个变体且数据相等时，用 `==` 比较结果为真。

## Option：可能不存在的值

Zamak 没有 `null`。可能不存在的值，类型是 `Option[T]`，它有两个变体：`Some(value)` 和 `None`。这个类型也可以写成 `T | None`，同 Python：

```zamak
fn find(names: &[string], wanted: &string) -> i64 | None:
    for i, name in enumerate(names):
        if name == wanted: return i
    return None

fn main():
    let names: [string] = ["Ada", "Grace", "Linus"]
    for wanted in ["Grace", "Guido"]:
        match find(names, wanted):
            Some(i): println(f"{wanted} is at {i}")
            None: println(f"{wanted} is missing")
```

```text
Grace is at 1
Guido is missing
```

因为结果是 `i64 | None` 而不是 `i64`，你不会不小心把它当数字用。`match` 迫使你决定值不存在时该怎么办。

### 判断 None

`None` 是 `Option.None` 的简写。判断有没有值，写 `x is None` 或 `x is not None`，同 Python。判断过之后，变量或字段就能直接当里面的值用：

```zamak
struct User:
    name: string
    email: string | None

fn describe(user: &User) -> string:
    if user.email is None:
        return user.name + " has no email"
    return user.name + " <" + user.email.lower() + ">"

fn main():
    println(describe(User("Ada", "ADA@example.com")))
    println(describe(User("Lin", None)))
    let stock = {"apple": 3, "pear": 0}
    for name in ["apple", "fig"]:
        let count = stock.get(name)
        if count is not None:
            println(name, count + 1)
        else:
            println(name, "is not sold here")
```

```text
Ada <ada@example.com>
Lin has no email
apple 4
fig is not sold here
```

`if`、`elif`、`while`、`and`、`or`、`not`、`a if c else b`、`assert`，以及提前的 `return`、`break`、`continue`，Zamak 都看得懂。赋一个不是 `None` 的值也算：写了 `if n is None: n = 10`，`n` 就是数字了，之后在循环里写 `n -= 1` 也还是。赋的值可能是 `None`，或者调用了会改它的方法之后，它可能又是 `None`，这时要重新判断：

```zamak,ignore
fn main():
    let stock = {"apple": 3}
    let count = stock.get("apple")
    println(count + 1)
```

```text
错误[ZM200]：类型不匹配：count 在这里可能是 None；先用 if count is not None: 判断，或者写 count.unwrap_or(默认值)
 --> main.zm:4:5
  |
4 |     println(count + 1)
  |     ^^^^^^^^^^^^^^^^^^
```

直接写 `if x:` 也同 Python：`None`、`0`、`""` 和空列表都是假。`0` 也算有值时，写 `x is not None`。`x or 5` 在 `x` 为真时是 `x` 里面的值，否则是 `5`。`x == 5` 比较的是里面的值，`None` 不等于任何数字。

只需要简单判空或给出回退值时，`Option[T]` 还提供 `is_some()`、`is_none()`、`unwrap()`（遇到 `None` 时终止）以及 `unwrap_or(fallback)` 方法：

```zamak
fn main():
    let hit: Option[i64] = 7
    let miss: Option[i64] = None
    println(f"{hit.is_some()} {miss.is_none()}")
    println(hit.unwrap())
    println(miss.unwrap_or(0))
```

```text
True True
7
0
```

### 直接给值就是 Some

要 `Option[T]` 的地方可以直接给 `T` 的值，它会变成 `Option.Some(值)`，就像 Python 的 `Optional[str]` 收字符串一样。参数、结构体字段、带类型的 `let`、返回值、赋值，以及列表和字典的元素都是这样。打印 `Option` 时，显示里面的值或者 `None`：

```zamak
struct Contact:
    name: string
    email: Option[string]

fn contact(name: string, email: Option[string] = None) -> Contact:
    Contact(name=name, email=email)

fn first_long(names: &[string]) -> Option[i64]:
    for i, name in enumerate(names):
        if len(name) > 4: return i
    return None

fn main():
    let people = [contact("Ada", email="ada@example.com"), contact("Lin")]
    for p in &people:
        match p.email:
            Some(address): println(f"{p.name}: {address}")
            None: println(f"{p.name}: no email")
    let names: [string] = ["Ada", "Grace"]
    println(first_long(names))
```

```text
Ada: ada@example.com
Lin: no email
1
```

借来的列表、字典和结构体（比如 `&[i64]` 参数）不会自动包：要复制才能放进去，所以仍然报错。

## 泛型枚举

和结构体一样，枚举也可以带类型参数。`Option[T]` 就是一个，你也可以声明自己的：

```zamak
enum Result[T]:
    Ok(value: T)
    Err(message: string)

fn half(n: i64) -> Result[i64]:
    if n % 2 != 0: return Result.Err(f"{n} is odd")
    Result.Ok(n // 2)

fn main():
    for n in [10, 7]:
        match half(n):
            Ok(v): println(v)
            Err(m): println(m)
```

```text
5
7 is odd
```

处理错误时，Zamak 有比这更简短的专门语法，见[处理错误](errors.md)。

## 对其他值使用 match

如[控制流](control-flow.md)一章所示，`match` 也能用于整数、字符串、字符和布尔值。用 `|` 合并几种可能：

```zamak
fn command(word: &string) -> string:
    match word:
        "quit" | "exit": "bye"
        "help": "commands: help, quit"
        _: "unknown command"

fn main():
    println(command("exit"))
    println(command("help"))
    println(command("dance"))
```

```text
bye
commands: help, quit
unknown command
```

## 小结

- `enum Name:` 列出变体，变体可以带数据。用 `Name.Variant(...)` 创建值。
- `match` 绑定变体的数据，必须覆盖每个变体，或者以 `_` 结尾。
- `Option[T]`（也写成 `T | None`）取代 null：值要么是 `Some(value)`，要么是 `None`。要 `Option[T]` 的地方直接给 `T` 的值，就是 `Some(值)`。
- 枚举可以有方法和类型参数。
