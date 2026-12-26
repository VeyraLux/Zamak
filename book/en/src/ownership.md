# Moves and copies

Zamak has no garbage collector, and you never free memory yourself. Instead, every string, list, map, struct, and enum has exactly one owner. When the owner goes away, Zamak frees the value. This chapter explains the rules, which are the main thing that's new if you come from Python, Go, or Java.

## Each value has one owner

A variable owns the value it holds. When the variable's block ends, the value is freed:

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

`shout` is freed at the end of the `if` block, and `greeting` at the end of `main`. The compiler inserts these frees for you, so there are no leaks and no double frees.

## Assigning a list moves it

Assigning a list, map, or struct to another variable moves it. The new variable becomes the owner, and the old one can't be used anymore:

```zamak,fails
fn main():
    let names = ["Ada"]
    let others = names
    println(others)
    println(names)
```

```text
error[ZM301]: use after move: names
 --> main.zm:5:5
  |
5 |     println(names)
  |     ^^^^^^^^^^^^^^
  = help: to use a value again, write copy(x) where it was moved, or take it as a borrow, such as fn show(xs: &[i64])
```

Moving is cheap: it copies a pointer, not the elements. And because only one variable owns the list, Zamak knows exactly when to free it.

In Python, `names` and `others` would be two names for one list, and a change through one would show in the other. In Zamak only one of them is left after the assignment, so that can't happen. When you want two lists you can edit independently, use `copy`, below.

## Strings and tuples stay usable

A string can't change, so it makes no difference whether two variables share one text or hold two equal ones. You can store, pass, or assign a string and keep using it, as in Python:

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

Zamak moves the string at its last use, and copies it where you store it and use it again later. A string you use once is never copied.

The same goes for tuples, enums, and `Option` values made of numbers, strings, and other such values. When there's a list, map, or struct inside, the value can change, so it moves.

## Passing to a function can move too

A parameter whose type has no `&` takes ownership:

```zamak,fails
fn consume(items: [i64]) -> i64:
    len(items)

fn main():
    let numbers: [i64] = [1, 2, 3]
    println(consume(numbers))
    println(numbers)
```

```text
error[ZM301]: use after move: numbers
 --> main.zm:7:5
  |
7 |     println(numbers)
  |     ^^^^^^^^^^^^^^^^
  = help: to use a value again, write copy(x) where it was moved, or take it as a borrow, such as fn show(xs: &[i64])
```

Most functions only need to look at their argument, so they take a borrow instead: `items: &[i64]`. With a borrow, the caller keeps ownership. The next chapter, [Borrowing](borrowing.md), covers this in detail. Take ownership only when the function keeps the value, for example by storing it in a struct it returns.

## Returning gives ownership back

A function can hand ownership to its caller by returning the value:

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

## Numbers, booleans, and plain structs are copied

`i64`, `f64`, and `bool` values are small, so assigning them copies the value. Both variables stay usable:

```zamak
fn main():
    let a = 10
    let b = a
    println(a + b)
```

```text
20
```

The same goes for a struct, enum, or tuple that holds only numbers, booleans, and other such values. It owns nothing that needs freeing, so a copy costs no more than copying its fields:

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

As soon as a struct has a string, list, map, or another field that owns memory, assigning it moves it again.

## Make an explicit copy

When you really need two independent values, copy one with `copy`. It makes a deep copy of a list, map, struct, or any other value:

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

Copying costs time and memory in proportion to the size of the value, which is why Zamak never copies a list, map, or struct silently. When you see `copy`, you know a copy happens there.

## Move a field out of a struct

A string or tuple field is copied when you read it. A list, map, or struct field is too big to copy silently, so taking it out of a struct you own uses up the whole struct; the other fields are freed as usual:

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

After `let tasks = store.tasks`, using `store` is an error. To keep the struct, borrow the field instead, or copy it with `copy(&store.tasks)`.

## Move after the last use

A move is only a problem if you use the old variable afterwards. Moving a value as the last thing you do with it is fine:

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

## What a move does inside

Earlier, this chapter said a move "copies a pointer". This section shows what that pointer is and what happens to the old variable. You don't need it to write Zamak code.

A string variable doesn't hold the text itself. It holds a small record: where the text is and how long it is. The text lives in a separate block of memory. Zamak compiles your program to C, where the record looks like this:

```c
typedef struct { unsigned char *data; size_t len; size_t chars; } S;
```

`data` is the address of the text, which is the pointer. `len` counts bytes and `chars` counts characters. Lists and dictionaries work the same way: the variable holds a small record, and the elements live in another block of memory.

When `name` isn't used afterward, `let other = name` compiles to roughly `S other = take(&name);`. `take` does two things:

1. It copies the record from `name` to `other`. Now `other` holds the address of the text.
2. It clears the record in `name`: the address becomes `NULL`, which points nowhere, and the length becomes 0.

The text doesn't move and isn't freed. It only changes owner. At the end of the block, the compiler frees both `other` and `name`. Freeing `other` releases the text. Freeing `name` does nothing, because its address is `NULL`. So the text is freed exactly once.

After the move, `name` points nowhere, but it isn't dangling. A dangling pointer still holds an address whose memory was already freed and may now hold other data, so reading it gives wrong results. Here it's the opposite: the text is still alive and owned by `other`, `name` holds no address at all, and nothing uses `name` again.

When the program does use `name` later, the line compiles to `S other = copy(&name);` instead. The text is copied into a second block of memory, and each variable frees its own.

Zamak never does that to a list, map, or struct, because Python would share the value and a copy would behave differently. Using the old name is an error instead.

## Why ownership

- **No garbage collector.** Memory is freed at a known point, so there are no pauses and no extra memory held for later collection.
- **No memory bugs.** Use after free and double frees can't compile.
- **Few hidden costs.** Lists, maps, and structs are never copied unless you write `copy`. A string is copied only when you store it and keep using it.

## Summary

- Every string, list, map, struct, and enum has one owner, and it's freed when the owner's block ends.
- Assigning or passing a list, map, or struct moves it; using the old name afterwards is an error.
- Strings, and tuples and enums made of strings and numbers, stay usable.
- Numbers, booleans, and structs that hold only such values are copied.
- `copy(&x)` makes an explicit deep copy.
