# Enums, Option, and match

An enum is a type whose value is one of several variants. Each variant can carry its own data. Together with `match`, enums let you describe "one of these cases" precisely, and the compiler makes sure you handle every case.

## Declare an enum

List one variant per line. A variant can carry named data or none:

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

Create a value with the enum name, a dot, and the variant, passing the data by position: `Shape.Rect(2, 3)`.

## Read the data with match

`match` picks the arm for the variant and binds its data to names:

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

`match` borrows the value, so arms read the data without moving it. Use `_` in place of a name to skip a piece of data.

When you match the result of a call, nothing else can see that value, so the names in the arm own its data. You can change the data or move it, for example into a list:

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

## Every case must be handled

If a `match` misses a variant, the program doesn't compile:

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
error[ZM511]: match on Light does not cover Yellow; add an arm for each or a _ arm
 --> main.zm:7:5
  |
7 |     match light:
  |     ^^^^^^^^^^^^
  = help: add an arm for each missing variant or a final `_:` arm, and remove arms after `_`
```

This is the main reason to use an enum instead of a string or a number: when you add a variant later, the compiler points at every `match` that needs a new arm. A final `_` arm handles all remaining variants, but then you lose that help, so use it only when the remaining cases really are all the same.

## Methods on enums

Like structs, enums can have methods. Put them after the variants:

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

Two enum values compare with `==` when they're the same variant with equal data.

## Option: a value that might be missing

Zamak has no `null`. A value that might be absent has the type `Option[T]`, with the variants `Some(value)` and `None`. You can also write the type as `T | None`, as in Python:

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

Because the result is an `i64 | None`, not an `i64`, you can't use it as a number by accident. `match` makes you decide what happens when it's missing.

### Check for None

`None` is short for `Option.None`. Test for it with `x is None` or `x is not None`, as in Python. After the test, you use the variable or field as the value inside:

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

Zamak follows `if`, `elif`, `while`, `and`, `or`, `not`, `a if c else b`, `assert`, and an early `return`, `break`, or `continue`. Assigning a value that isn't `None` counts as well, so `if n is None: n = 10` makes `n` a number, and a loop with `n -= 1` keeps it one. Once the variable might be `None` again, because you assign a value that can be `None` or call a method that changes it, Zamak asks for another test:

```zamak,ignore
fn main():
    let stock = {"apple": 3}
    let count = stock.get("apple")
    println(count + 1)
```

```text
error[ZM200]: type mismatch: count may be None here; check it first with if count is not None:, or write count.unwrap_or(default)
 --> main.zm:4:5
  |
4 |     println(count + 1)
  |     ^^^^^^^^^^^^^^^^^^
```

A plain `if x:` follows Python too: `None`, `0`, `""`, and an empty list are all false. When `0` is a real value, write `x is not None`. `x or 5` gives the value of `x`, or `5` when `x` is false. `x == 5` compares the value inside, and `None` doesn't equal any number.

When you only need a quick check or fallback value, `Option[T]` also provides `is_some()`, `is_none()`, `unwrap()` (stops if `None`), and `unwrap_or(fallback)`:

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

### Plain values become Some

Where an `Option[T]` is expected, you can give a `T` value, and it becomes `Option.Some(value)`, just as Python's `Optional[str]` takes a string. This works for arguments, struct fields, `let` with a type, return values, assignment, and the elements of lists and dicts. Printing an `Option` shows the value or `None`:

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

A borrowed list, map, or struct, such as a `&[i64]` parameter, isn't wrapped. It would have to be copied, so it stays an error.

## Generic enums

Like structs, enums can take type parameters. `Option[T]` is one; you can declare your own:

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

For errors, Zamak has dedicated syntax that's shorter than this. See [Handle errors](errors.md).

## match on other values

`match` also works on integers, strings, characters, and booleans, as [Control flow](control-flow.md) showed. Combine alternatives with `|`:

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

## Summary

- `enum Name:` lists variants, which can carry data. Create values with `Name.Variant(...)`.
- `match` binds a variant's data, and it must cover every variant or end with `_`.
- `Option[T]`, also written `T | None`, replaces null: a value is either `Some(value)` or `None`. Where `Option[T]` is expected, a `T` value becomes `Some(value)`.
- Enums can have methods and type parameters.
