# Structs and methods

A struct groups related values under one name. Each value is a field with its own name and type.

## Declare and create a struct

Declare the fields one per line, and create a value with one value per field:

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

Values go to the fields in the order they're declared, as in a Python dataclass. Name the fields when the order isn't obvious: `Point(x=3, y=4)`, or `Point(x: 3, y: 4)`. You can start with positional values and name the rest: `Point(3, y=4)`.

Fields can have default values, as in a dataclass:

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

A default is a constant: a number, a string, `None`, an enum value such as `Level.Info`, or a list, map, set, or tuple of these. Each struct gets its own list or map, so you don't need `field(default_factory=list)`. Fields after a field with a default need one too.

`println` shows the struct's name and fields, as Python does for a dataclass. Two structs compare with `==` field by field.

## Change fields

To change a field, the variable must be declared with `let mut`:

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
## Methods

Write methods inside the struct block, after the fields. The first parameter says how the method uses the value:

- `&self` reads it.
- `&mut self` changes it.
- `self` takes ownership of it.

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

- `Point.origin()` has no `self`, so you call it on the type. Functions like this are often used as constructors, such as `Point.new(...)`.
- `p.distance(...)` and `p.shift(...)` borrow `p` automatically; you don't write `&p` or `&mut p` for the receiver. `shift` changes `p`, so `p` must be `let mut`.

## Structs that hold other values

Fields can be strings, lists, maps, and other structs. The struct owns them, and they're freed together with it:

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

## Lists of structs

Read and change a field of an element with `items[i].field`, and loop with `for item in items`:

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

A struct element can't be moved out with `let x = stock[0]`, because the list would be left with a hole. Borrow it with `&stock[0]`, copy it with `copy(&stock[0])`, or take the last one out with `stock.pop()`.

## Operators

A struct can define what `+`, `-`, `<`, and the other operators mean, with the same method names as Python. `a + b` calls `a.__add__(b)`:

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

| Operator | Method |
| --- | --- |
| `+`, `-`, `*`, `/`, `//`, `%` | `__add__`, `__sub__`, `__mul__`, `__truediv__`, `__floordiv__`, `__mod__` |
| `<`, `<=`, `>`, `>=` | `__lt__`, `__le__`, `__gt__`, `__ge__` |
| `==`, `!=` | `__eq__`; `!=` is its opposite |
| `-x` | `__neg__` |
| `println(x)`, `str(x)`, `f"{x}"` | `__str__`, which returns a `string` |
| `len(x)`, `v in x` | `__len__`, `__contains__` |
| `if x:`, `not x`, `x or y` | `__bool__`, or `__len__` when there's no `__bool__` |

Any other name with double underscores, such as `__iter__` or `__repr__`, is an error, because nothing would call it.

A struct without `__eq__` compares field by field, and one without `__str__` prints its fields. `in`, `count`, and `==` on lists, tuples, and maps use `__eq__` too, and `sorted` uses `__lt__`.

When the left operand has no method that takes the right one, the operator asks the right operand, as Python does: `3.0 * v` calls `v.__rmul__(3.0)`. The other reflected methods are `__radd__`, `__rsub__`, `__rtruediv__`, `__rfloordiv__`, and `__rmod__`. A comparison asks the mirrored question, so `0.5 < v` calls `v.__gt__(0.5)`.

A struct can also define an operator method more than once, if each version takes a different type. The operator calls the one that matches the other operand:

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

Two versions that take the same type are an error. Only operator methods can share a name.

## Generic structs

A struct can take type parameters, written in brackets after its name:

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

Write the type with its parameter, as in `Stack[string]`. Annotate the variable when the value doesn't show the type, as with an empty `items` list.

## Compared with object-oriented languages

If you've written Python, Java, or C++, you might wonder whether Zamak is object-oriented. Zamak has structs and methods, so you can keep data together with the functions that work on it. It doesn't have class inheritance, but it has interfaces; see the next section.

In an object-oriented language, "several kinds of animal that each make a different sound" is usually a base class with a few subclasses. In Zamak, you list the cases in an [enum](enums.md) and handle each one with `match` in a method:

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

Every case is in one place. When you add a kind of animal, the compiler points to each `match` that needs a new branch. The trade-off is that code using the type can't add a new animal without changing `Animal`. When the users of a type need to plug in their own behavior, store a function in a field:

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

## Interfaces

An interface lists methods. Any type that has those methods, with the same names, parameters, and results, satisfies the interface automatically; you don't declare that it does. You can use an interface in two ways:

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

- **As a type**: a `[Shape]` list can hold values of different types, and each method call goes to the right type, like an interface in Go or Java. The value moves into the interface value and is freed with it.
- **As a bound**: `T` in `fn total[T: Shape]` can be any type that satisfies `Shape`. Each type gets its own copy of the code, so calls have no dispatch cost. When a type lacks a method, the compiler names the missing method.
- Interface methods take `&self` or `&mut self` first and have no body.
- Interface values can't be copied; borrow them to share them: `&Shape`, `&[Shape]`.

## Summary

- `struct Name:` declares fields one per line; `Name(field: value, ...)` creates a value.
- Methods go inside the struct and take `&self`, `&mut self`, or `self`. A function without `self` is called on the type.
- A struct owns its fields; lists of structs are read and changed through `items[i].field`.
- `struct Name[T]:` declares a generic struct.
- There is no class inheritance: use an enum with `match` for variants, and a field of function type or an interface for pluggable behavior.
- `interface Name:` lists methods, and any type with those methods satisfies it. Use an interface as a type (`[Shape]`) or as a bound on a type parameter (`[T: Shape]`).
