# 结构体与方法

结构体把相关的值归到一个名字下。每个值是一个字段，有自己的名字和类型。

## 声明和创建结构体

每行声明一个字段；创建值时给每个字段一个值：

```zamak
struct Point:
    x: f64
    y: f64

fn main():
    let p = Point(3, 4)
    println(p.x)
    println(p)
    println(p == Point(x=3, y=4))
```

```text
3.0
Point(x=3.0, y=4.0)
True
```

值按声明的顺序对应字段，与 Python 的 dataclass 相同。顺序不明显时写出字段名：`Point(x=3, y=4)` 或 `Point(x: 3, y: 4)`。也可以前面按顺序、后面写名字：`Point(3, y=4)`。

字段可以有默认值，同 dataclass：

```zamak
struct Server:
    host: string
    port: i64 = 8080
    tags: [string] = []

fn main():
    let mut a = Server("alpha")
    let b = Server("beta", port=9000)
    a.tags.append("new")
    println(a)
    println(b)
```

```text
Server(host='alpha', port=8080, tags=['new'])
Server(host='beta', port=9000, tags=[])
```

默认值是常量：数字、字符串、`None`、`Level.Info` 这样的枚举变体，或者由它们组成的列表、字典、集合、元组。每个结构体都有自己的一份列表和字典，不需要写 `field(default_factory=list)`。有默认值的字段后面，其他字段也都要有默认值。

`println` 会显示结构体的名字和各个字段，样子与 Python 的 dataclass 相同。两个结构体用 `==` 比较时逐个字段比较。

## 修改字段

要修改字段，变量必须用 `let mut` 声明：

```zamak
struct Counter:
    name: string
    count: i64

fn main():
    let mut clicks = Counter(name: "clicks", count: 0)
    clicks.count += 1
    clicks.count += 1
    println(f"{clicks.name}: {clicks.count}")
```

```text
clicks: 2
```
## 方法

方法写在结构体的代码块里、字段之后。第一个参数说明方法怎样使用这个值：

- `&self` 读取它。
- `&mut self` 修改它。
- `self` 拿走它的所有权。

```zamak

struct Point:
    x: f64
    y: f64

    fn origin() -> Point:
        Point(x: 0, y: 0)

    fn distance(&self, other: &Point) -> f64:
        math.sqrt((self.x - other.x) ** 2 + (self.y - other.y) ** 2)

    fn shift(&mut self, dx: f64, dy: f64):
        self.x += dx
        self.y += dy

fn main():
    let mut p = Point(x: 3, y: 4)
    println(p.distance(Point.origin()))
    p.shift(1, -1)
    println(p)
```

```text
5.0
Point(x=4.0, y=3.0)
```

- `Point.origin()` 没有 `self`，所以在类型上调用。这样的函数常用作构造函数，例如 `Point.new(...)`。
- `p.distance(...)` 和 `p.shift(...)` 自动借用 `p`，接收者不用写 `&p` 或 `&mut p`。`shift` 会修改 `p`，所以 `p` 必须是 `let mut`。

## 包含其他值的结构体

字段可以是字符串、列表、字典和其他结构体。结构体拥有这些字段，释放结构体时它们一起释放：

```zamak
struct Team:
    name: string
    members: [string]

    fn add(&mut self, member: &string):
        self.members.push(member)

    fn size(&self) -> i64:
        len(self.members)

fn main():
    let mut team = Team(name: "core", members: [])
    team.add("Ada")
    team.add("Grace")
    println(f"{team.name} has {team.size()} members: {team.members}")
```

```text
core has 2 members: ['Ada', 'Grace']
```

## 结构体列表

用 `items[i].field` 读取和修改元素的字段，用 `for item in items` 遍历：

```zamak
struct Item:
    name: string
    qty: i64

fn main():
    let mut stock: [Item] = [Item(name: "pen", qty: 3), Item(name: "ink", qty: 0)]
    stock[1].qty += 5
    for item in stock:
        println(f"{item.name}: {item.qty}")
```

```text
pen: 3
ink: 5
```

不能用 `let x = stock[0]` 把结构体元素移出来，否则列表里会留下一个空洞。可以用 `&stock[0]` 借用它，用 `copy(&stock[0])` 复制它，或者用 `stock.pop()` 取出最后一个。

## 运算符

结构体可以自己定义 `+`、`-`、`<` 等运算符的意思，方法名和 Python 相同。`a + b` 调用的是 `a.__add__(b)`：

```zamak
struct Vec2:
    x: f64
    y: f64

    fn __add__(&self, other: &Vec2) -> Vec2:
        Vec2(x: self.x + other.x, y: self.y + other.y)

    fn __mul__(&self, k: f64) -> Vec2:
        Vec2(x: self.x * k, y: self.y * k)

    fn __lt__(&self, other: &Vec2) -> bool:
        self.x * self.x + self.y * self.y < other.x * other.x + other.y * other.y

fn main():
    let a = Vec2(x: 1.0, y: 2.0)
    let b = Vec2(x: 3.0, y: 4.0)
    println(a + b)
    println((a + b) * 2.0)
    println(a < b)
```

```text
Vec2(x=4.0, y=6.0)
Vec2(x=8.0, y=12.0)
True
```

| 运算符 | 方法 |
| --- | --- |
| `+`、`-`、`*`、`/`、`//`、`%` | `__add__`、`__sub__`、`__mul__`、`__truediv__`、`__floordiv__`、`__mod__` |
| `<`、`<=`、`>`、`>=` | `__lt__`、`__le__`、`__gt__`、`__ge__` |
| `==`、`!=` | `__eq__`；`!=` 是它的反面 |
| `-x` | `__neg__` |
| `println(x)`、`str(x)`、`f"{x}"` | `__str__`，返回一个 `string` |
| `len(x)`、`v in x` | `__len__`、`__contains__` |
| `if x:`、`not x`、`x or y` | `__bool__`，没有时用 `__len__` |

其他带双下划线的名字，例如 `__iter__`、`__repr__`，会报错，因为没有东西会调用它。

没有定义 `__eq__` 的结构体逐项比较，没有定义 `__str__` 的结构体显示各个字段。`in`、`count` 以及列表、元组、字典的 `==` 也用 `__eq__`，`sorted` 用 `__lt__`。

左边的值没有能接受右边的方法时，运算符会去问右边的值，和 Python 一样：`3.0 * v` 调用 `v.__rmul__(3.0)`。其他反射方法是 `__radd__`、`__rsub__`、`__rtruediv__`、`__rfloordiv__` 和 `__rmod__`。比较运算反过来问，`0.5 < v` 调用 `v.__gt__(0.5)`。

同一个运算符方法可以定义好几个，只要每个接受的类型不同。运算符按另一边的类型选用对应的那个：

```zamak
struct Vec2:
    x: f64
    y: f64

    fn __mul__(&self, k: f64) -> Vec2:
        Vec2(x: self.x * k, y: self.y * k)

    fn __mul__(&self, other: &Vec2) -> f64:
        self.x * other.x + self.y * other.y

    fn __rmul__(&self, k: f64) -> Vec2:
        Vec2(x: self.x * k, y: self.y * k)

fn main():
    let v = Vec2(x: 1.0, y: 2.0)
    println(v * 2.0)
    println(v * v)
    println(3.0 * v)
```

```text
Vec2(x=2.0, y=4.0)
5.0
Vec2(x=3.0, y=6.0)
```

两个版本接受同一种类型会报错。只有运算符方法可以重名。

## 泛型结构体

结构体可以带类型参数，写在名字后面的方括号里：

```zamak
struct Stack[T]:
    items: [T]

    fn push(&mut self, item: T):
        self.items.push(item)

    fn pop(&mut self) -> T:
        self.items.pop()

    fn is_empty(&self) -> bool:
        len(self.items) == 0

fn main():
    let mut s: Stack[string] = Stack(items: [])
    s.push("first")
    s.push("second")
    while not s.is_empty():
        println(s.pop())
```

```text
second
first
```

写类型时带上参数，例如 `Stack[string]`。值本身看不出类型时（例如 `items` 是空列表），给变量加上标注。

## 和面向对象语言比较

如果你写过 Python、Java 或 C++，可能想知道 Zamak 算不算面向对象。Zamak 有结构体和方法，能把数据和操作它的函数放在一起；没有类继承，但有接口（见下一节）。

在面向对象语言里，「几种动物都会叫，叫声各不相同」通常写成一个父类加几个子类。在 Zamak 里，用[枚举](enums.md)列出所有情况，在方法里用 `match` 分别处理：

```zamak
enum Animal:
    Dog(name: string)
    Cat(name: string, lives: i64)

    fn speak(&self) -> string:
        match self:
            Dog(name): f"{name} says woof"
            Cat(name, lives): f"{name} says meow ({lives} lives left)"

fn main():
    let pets: [Animal] = [Animal.Dog("Rex"), Animal.Cat("Tom", 9)]
    for pet in pets:
        println(pet.speak())
```

```text
Rex says woof
Tom says meow (9 lives left)
```

所有情况都写在一处。新增一种动物时，编译器会指出每一个需要补分支的 `match`。代价是，使用这个类型的人不能在不改 `Animal` 的情况下加一种新动物。需要让使用者自己扩展行为时，把函数存进字段：

```zamak
struct Button:
    label: string
    on_click: fn(i64) -> i64

fn main():
    let b = Button(label: "double", on_click: fn(n): n * 2)
    println(b.on_click(21))
```

```text
42
```

## 接口

接口列出一组方法。一个类型只要有这些方法（名字、参数和返回值都一样），就自动满足这个接口，不用写“实现了”。接口有两种用法：

```zamak
interface Shape:
    fn area(&self) -> f64
    fn name(&self) -> string

struct Circle:
    r: f64

    fn area(&self) -> f64: 3.0 * self.r * self.r
    fn name(&self) -> string: "circle"

struct Square:
    side: f64

    fn area(&self) -> f64: self.side * self.side
    fn name(&self) -> string: "square"

fn total[T: Shape](items: &[T]) -> f64:
    let mut sum = 0.0
    for item in items:
        sum += item.area()
    sum

fn main():
    let shapes: [Shape] = [Circle(r=1.0), Square(side=2.0)]
    for s in shapes:
        println(f"{s.name()}: {s.area()}")
    let squares: [Square] = [Square(side=1.0), Square(side=3.0)]
    println(total(squares))
```

```text
circle: 3.0
square: 4.0
10.0
```

- **接口当类型**：`[Shape]` 里可以放不同类型的值，调用方法时按各自的类型分派，和 Go 的接口、Java 的接口变量一样。值被移进接口值里，接口值离开作用域时一起释放。
- **接口当约束**：`fn total[T: Shape]` 的 `T` 可以是任何满足 `Shape` 的类型。每种类型各生成一份代码，调用没有分派的开销；类型缺方法时编译器会指出缺的是哪一个。
- 接口里的方法第一个参数是 `&self` 或 `&mut self`，没有函数体。
- 接口值不能复制，要共用就借用：`&Shape`、`&[Shape]`。

## 小结

- `struct Name:` 每行声明一个字段；`Name(field: value, ...)` 创建值。
- 方法写在结构体里，第一个参数是 `&self`、`&mut self` 或 `self`。没有 `self` 的函数在类型上调用。
- 结构体拥有它的字段；结构体列表通过 `items[i].field` 读写。
- `struct Name[T]:` 声明泛型结构体。
- 没有类继承：几种变体用枚举加 `match`，可替换的行为用函数类型的字段或接口。
- `interface Name:` 列出方法；有这些方法的类型自动满足它。接口可以当类型（`[Shape]`），也可以约束类型参数（`[T: Shape]`）。
