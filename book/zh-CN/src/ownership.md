# 移动与复制

Zamak 没有垃圾回收器，你也从来不用自己释放内存。取而代之的是：每个字符串、列表、字典、结构体和枚举都有且只有一个所有者，所有者不在了，Zamak 就释放这个值。这一章讲清楚其中的规则。如果你来自 Python、Go 或 Java，这是你主要需要学习的新东西。

## 每个值只有一个所有者

变量拥有它保存的值。变量所在的代码块结束时，值就被释放：

```zamak
fn main():
    let greeting = "hello"
    if true:
        let shout = greeting.upper()
        println(shout)
    println(greeting)
```

```text
HELLO
hello
```

`shout` 在 `if` 块结束时释放，`greeting` 在 `main` 结束时释放。这些释放由编译器替你插入，所以不会泄漏，也不会重复释放。

## 列表赋值会移动

把列表、字典或结构体赋给另一个变量，就是移动它。新变量成为所有者，旧变量不能再用：

```zamak,fails
fn main():
    let names = ["Ada"]
    let others = names
    println(others)
    println(names)
```

```text
错误[ZM301]：使用已移走的值：names
 --> main.zm:5:5
  |
5 |     println(names)
  |     ^^^^^^^^^^^^^^
  = 提示：之后还要用这个值，就在移走的地方写 copy(x)，或者让参数借用它，例如 fn show(xs: &[i64])
```

移动的开销很小：复制的是一个指针，而不是各个元素。又因为只有一个变量拥有这个列表，Zamak 能准确知道什么时候释放它。

在 Python 里，`names` 和 `others` 是同一个列表的两个名字，改了一个，另一个也跟着变。在 Zamak 里，赋值之后只剩一个能用，这种事不会发生。需要两个能各自修改的列表时，用下面的 `copy` 复制一份。

## 字符串和元组还能接着用

字符串改不了，所以两个变量是共用一段文字，还是各有一段相同的文字，没有区别。字符串存起来、传给函数或赋给别的变量之后，都能接着用，同 Python：

```zamak
struct Event:
    user: string
    place: (string, i64)

fn main():
    let user = "ada"
    let door = ("door", 2)
    let mut log: [Event] = []
    for _ in range(2):
        log.append(Event(user, door))
    println(user, door, len(log))
```

```text
ada ('door', 2) 2
```

最后一次使用时，Zamak 把字符串移走；存起来之后还要用的地方，才复制一份。只用一次的字符串不会被复制。

由数字、字符串和这类值组成的元组、枚举和 `Option` 也一样。里面有列表、字典或结构体时，值是能改的，所以仍然是移动。

## 传给函数也可能移动

参数类型里没有 `&` 的参数会接过所有权：

```zamak,fails
fn consume(items: [i64]) -> i64:
    len(items)

fn main():
    let numbers: [i64] = [1, 2, 3]
    println(consume(numbers))
    println(numbers)
```

```text
错误[ZM301]：使用已移走的值：numbers
 --> main.zm:7:5
  |
7 |     println(numbers)
  |     ^^^^^^^^^^^^^^^^
  = 提示：之后还要用这个值，就在移走的地方写 copy(x)，或者让参数借用它，例如 fn show(xs: &[i64])
```

大多数函数只需要看看参数，所以它们接收借用：`items: &[i64]`。借用时，所有权仍归调用方。下一章[借用](borrowing.md)会详细介绍。只有函数要留下这个值时（例如存进它返回的结构体），才接过所有权。

## 返回值交还所有权

函数可以通过返回值把所有权交给调用方：

```zamak
fn with_total(items: [i64]) -> [i64]:
    let mut result = items
    result.push(sum(result))
    result

fn main():
    let numbers: [i64] = [1, 2, 3]
    let extended = with_total(numbers)
    println(extended)
```

```text
[1, 2, 3, 6]
```

## 数字、布尔值和纯数据结构体会复制

`i64`、`f64` 和 `bool` 的值很小，赋值时直接复制，两个变量都能继续用：

```zamak
fn main():
    let a = 10
    let b = a
    println(a + b)
```

```text
20
```

只含数字、布尔值和这类值的结构体、枚举与元组也一样。它们没有要释放的内存，复制一份的开销和复制各个字段相同：

```zamak
struct Point:
    x: f64
    y: f64

fn main():
    let a = Point(x: 1.0, y: 2.0)
    let b = a
    println(a)
    println(b)
```

```text
Point(x=1.0, y=2.0)
Point(x=1.0, y=2.0)
```

只要结构体里有字符串、列表、字典或别的拥有内存的字段，赋值就又是移动。

## 显式复制

确实需要两个独立的值时，用 `copy` 复制一份。它对列表、字典、结构体和别的值做深复制：

```zamak
fn main():
    let original: [i64] = [1, 2, 3]
    let mut duplicate = copy(&original)
    duplicate.push(4)
    println(original)
    println(duplicate)
```

```text
[1, 2, 3]
[1, 2, 3, 4]
```

复制花费的时间和内存与值的大小成正比，所以 Zamak 从不悄悄复制列表、字典和结构体。看到 `copy`，就知道那里发生了复制。

## 把字段从结构体里移出来

字符串和元组字段读出来是副本。列表、字典或结构体字段太大，不会悄悄复制，所以从自己拥有的结构体里取出它，会用掉整个结构体，其余字段照常释放：

```zamak
struct Store:
    name: string
    tasks: [string]

fn main():
    let store = Store(name: "home", tasks: ["milk", "rent"])
    let tasks = store.tasks
    println(tasks)
```

```text
['milk', 'rent']
```

`let tasks = store.tasks` 之后再用 `store` 是编译错误。想保留结构体，就借用这个字段，或者用 `copy(&store.tasks)` 复制一份。

## 最后一次使用时再移动

只有在移动之后还用旧变量，才会出问题。把移动放在最后一次使用这个值的地方，就没有问题：

```zamak
struct Order:
    customer: string
    items: [string]

fn main():
    let customer = "Ada"
    let mut items: [string] = []
    items.push("notebook")
    items.push("pen")
    println(f"{customer} ordered {len(items)} items")
    let order = Order(customer: customer, items: items)
    println(order)
```

```text
Ada ordered 2 items
Order(customer='Ada', items=['notebook', 'pen'])
```

## 移动时内部发生了什么

前面说移动「复制的是一个指针」。这一节讲这个指针是什么、移动之后旧变量变成什么样。不读这一节也不影响写代码。

字符串变量里放的不是文字本身，而是一条很小的记录：文字在哪里、有多长。文字另外放在一块单独申请的内存里。Zamak 把程序编译成 C，这条记录在 C 里是：

```c
typedef struct { unsigned char *data; size_t len; size_t chars; } S;
```

`data` 是文字所在内存的地址，也就是前面说的指针；`len` 是字节数，`chars` 是字符数。列表和字典也一样：变量里是一条小记录，元素放在另一块内存里。

后面不再用 `name` 时，`let other = name` 大致编译成 `S other = take(&name);`。`take` 做两件事：

1. 把 `name` 的记录原样复制给 `other`。现在由 `other` 记着文字的地址。
2. 把 `name` 的记录清零：地址改成 `NULL`（不指向任何地方），长度改成 0。

文字本身没有移动，也没有释放，只是换了主人。代码块结束时，编译器为 `other` 和 `name` 各插入一次释放：释放 `other` 会归还文字占的内存；`name` 的地址是 `NULL`，释放它什么也不做。所以文字只释放一次。

`name` 清零后不指向任何地方，但这不是「悬空」。悬空是指还记着一个地址，而那块内存已经释放、可能已经存了别的数据，再去读就会读到错的东西。这里正好相反：文字好好地归 `other` 所有，`name` 不记着任何地址，后面也没有地方再用它。

后面还要用 `name` 时，这一行改为编译成 `S other = copy(&name);`：文字复制到另一块内存，两个变量各自释放自己的那一份。

列表、字典和结构体不会这样处理：在 Python 里它们是共用的，复制之后结果会不同，所以再用旧名字就报错。

## 为什么要有所有权

- **不需要垃圾回收器**：内存在确定的时刻释放，没有停顿，也不会为了以后回收而多占内存。
- **没有内存错误**：释放后使用和重复释放根本无法通过编译。
- **很少有隐藏的开销**：除非你写 `copy`，列表、字典和结构体不会被复制。字符串只在存起来之后还要用时才复制。

## 小结

- 每个字符串、列表、字典、结构体和枚举都只有一个所有者，所有者的代码块结束时释放。
- 列表、字典和结构体赋值或传参时移动；之后再用旧名字是错误。
- 字符串，以及由字符串和数字组成的元组、枚举，还能接着用。
- 数字、布尔值和只含这类值的结构体会复制。
- `copy(&x)` 显式地做深复制。
