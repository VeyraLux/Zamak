# 控制流

Zamak 的控制流你在 Python 里都见过：`if`、`while`、`for`，再加上在多种情况之间做选择的 `match`。

## if、elif 和 else

```zamak
fn describe(n: i64) -> string:
    if n < 0:
        return "negative"
    elif n == 0:
        return "zero"
    else:
        return "positive"

fn main():
    println(describe(-3))
    println(describe(0))
    println(describe(8))
```

```text
negative
zero
positive
```

条件可以是任何能分出真假的值，与 Python 相同。`0`、`0.0`、`""` 和空的列表、字典、集合为假，其他为真。结构体看它的 `__bool__` 方法，没有就看 `__len__`：

```zamak
fn main():
    let mut queue = ["ann", "bob"]
    while queue:
        print(queue.pop(0))
    if not queue:
        print("nobody left")
    let nickname = ""
    print(nickname or "guest")
```

```text
ann
bob
nobody left
guest
```

`a or b` 在 `a` 为真时得到 `a`，否则得到 `b`；`a and b` 在 `a` 为真时得到 `b`。两边要是同一种类型。想从任何值得到 `bool`，写 `bool(x)`。

有三种值不能当条件，因为答案永远一样，或者会掩盖错误：

- 元组不会是空的。
- 没有 `__bool__` 和 `__len__` 的结构体永远为真。

把 `==` 写成 `=` 是常见的笔误。在条件里，Zamak 会把它报告为错误：

```zamak,fails
fn main():
    let n = 3
    if n = 3:
        println("three")
```

```text
错误[ZM110]：if 的条件里比较要用 `==`；单个 `=` 是赋值
 --> main.zm:3:10
  |
3 |     if n = 3:
  |          ^
  = 提示：比较用 `==`，例如 `score == 60`；单个 `=` 只用来赋值
```

## 选择一个值

要在两个值中挑一个，用条件表达式，与 Python 相同：

```zamak
fn main():
    let score = 72
    let result = "pass" if score >= 60 else "fail"
    println(result)
```

```text
pass
```

选项多于两个时，把 `if` 写成表达式。每个分支是一个表达式，并且必须有 `else`：

```zamak
fn main():
    let temperature = 18
    let feel = if temperature < 10: "cold" elif temperature < 25: "mild" else: "hot"
    println(feel)
```

```text
mild
```

## while 循环

条件为真时，`while` 反复执行它的代码块。`break` 跳出循环，`continue` 直接进入下一轮：

```zamak
fn main():
    let mut n = 0
    while true:
        n += 1
        if n % 2 == 0:
            continue
        if n > 7:
            break
        println(n)
```

```text
1
3
5
7
```

## 遍历区间的 for 循环

`range(n)` 从 0 数到 `n`，不包括 `n`。`range(a, b)` 从 `a` 开始：

```zamak
fn main():
    for i in range(3):
        println(i)
    let mut total = 0
    for i in range(1, 11):
        total += i
    println(total)
```

```text
0
1
2
55
```

第三个数是步长，负数就是倒着数：

```zamak
fn main():
    for i in range(0, 10, 4):
        print(i)
    for i in range(3, 0, -1):
        print(i)
```

```text
0
4
8
3
2
1
```

## 遍历集合的 for 循环

`for` 也能遍历列表、字典、集合和字符串。`enumerate` 同时给出位置，`items()` 同时给出字典的键和值：

```zamak
fn main():
    let fruits = ["apple", "banana", "cherry"]
    for fruit in fruits:
        print(fruit)
    for i, fruit in enumerate(fruits):
        print(f"{i}: {fruit}")
    let stock = {"apple": 5, "banana": 0}
    for name, count in stock.items():
        print(f"{name} -> {count}")
```

```text
apple
banana
cherry
0: apple
1: banana
2: cherry
apple -> 5
banana -> 0
```

`zip` 同时走两个或更多列表，走到最短的那个结束。`reversed` 倒着走。每一项是元组时，可以直接给各部分起名字：

```zamak
fn main():
    let names = ["Ada", "Linus", "Grace"]
    let ages = [36, 54]
    for name, age in zip(names, ages):
        print(name, age)
    for i, (name, age) in enumerate(zip(names, ages), start=1):
        print(i, name, age)
    for name in reversed(names):
        print(name)
    for x, y in [(1, 2), (3, 4)]:
        print(x + y)
```

```text
Ada 36
Linus 54
1 Ada 36
2 Linus 54
Grace
Linus
Ada
3
7
```

字符串、集合、字典和 range 也能放在这里：字符串给出一个个字符，字典给出键。`map(f, xs)` 对每一项给出 `f(x)`，`filter(f, xs)` 只给出 `f` 为真的项。收列表的函数也一样，例如 `sorted`、`sum`、`max` 和 `", ".join(...)`：

```zamak
fn main():
    let words = ["pear", "Fig", "apple"]
    for a, b in zip("abc", reversed("xyz")):
        print(a, b)
    print(sum(map(len, words)), list(map(str.lower, words)))
    print(list(filter(fn(w): len(w) > 3, words)))
    print(sorted("cab"), sorted({3, 1}), max({"a": 1, "b": 2}))
```

```text
a z
b y
c x
12 ['pear', 'fig', 'apple']
['pear', 'apple']
['a', 'b', 'c'] [1, 3] b
```

这四个和 `range` 一样，一次只给一个值。要把值存下来，写 `list(zip(a, b))`、`list(map(f, xs))`。会失败的函数放进 `map` 里就没有地方写 `?` 了，改用推导式：`[int(s)? for s in line.split()]`。

`for` 循环借用集合，所以循环结束后还能继续用它。循环体里可以给同一个列表的元素赋值，也可以给字典已有的键赋值：

```zamak
fn main():
    let mut names = [" Ada", "Grace "]
    for i, name in enumerate(names):
        names[i] = name.strip()
    print(names)
    let mut stock = {"pen": 3, "cup": 0}
    for item in stock:
        stock[item] += 10
    print(stock)
```

```text
['Ada', 'Grace']
{'pen': 13, 'cup': 10}
```

循环变量也可以重新赋值。列表里的值不变，下一轮从下一个元素开始：

```zamak
fn main():
    let lines = [" a ", "", "b "]
    for line in lines:
        line = line.strip()
        if not line:
            continue
        print(line)
    for i in range(3):
        i = i * 10
        print(i)
    print(lines)
```

```text
a
b
0
10
20
[' a ', '', 'b ']
```

循环进行期间不能增删元素：在遍历 `names`、`stock` 的循环里写 `names.append(...)` 或 `stock["bag"] = 1` 会报错。需要增删时，走一份副本，例如 `for item in list(stock):`。

## 循环后面的 else

同 Python，`for` 或 `while` 循环后面可以写 `else`，循环没有被 `break` 打断时执行：

```zamak
fn main():
    for n in range(2, 8):
        for d in range(2, n):
            if n % d == 0:
                print(n, "=", d, "*", n // d)
                break
        else:
            print(n, "is prime")
```

```text
2 is prime
3 is prime
4 = 2 * 2
5 is prime
6 = 2 * 3
7 is prime
```

## match

`match` 把一个值依次和几个模式比较，执行第一个匹配的分支。用 `|` 分隔几种可能，用 `_` 匹配其余所有情况：

```zamak
fn kind(day: i64) -> string:
    match day:
        6 | 7: "weekend"
        1 | 2 | 3 | 4 | 5: "weekday"
        _: "not a day"

fn main():
    println(kind(3))
    println(kind(7))
    println(kind(9))
```

```text
weekday
weekend
not a day
```

`match` 可以用于整数、字符串、字符和布尔值，用在枚举上最能发挥作用，[枚举、Option 与 match](enums.md)一章会详细介绍。

## 空代码块

代码块不能是空的。需要一个空块时（例如占位），写 `pass`：

```zamak
fn main():
    for i in range(3):
        pass
    println("done")
```

```text
done
```

## 小结

- 条件里 `0`、`""` 和空的容器为假，同 Python；比较用 `==`。
- `a if cond else b` 和 `if c: a elif d: b else: e` 用来选择一个值。
- 条件成立时 `while` 一直循环；两种循环里都能用 `break` 和 `continue`，循环后面的 `else` 在没有 `break` 时执行。
- `for i in range(n)` 计数，`for x in items` 遍历列表、字典或字符串。
- `match` 选择第一个匹配的分支，`_` 匹配任何值。
