# Control flow

Zamak has the control flow you know from Python: `if`, `while`, and `for`, plus `match` for choosing between many cases.

## if, elif, and else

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

A condition can be any value with a clear yes or no, as in Python. `0`, `0.0`, `""`, and an empty list, map, or set are false, and everything else is true. A struct uses its `__bool__` method, or `__len__` when it has no `__bool__`:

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

`a or b` gives `a` when `a` is true, and `b` otherwise. `a and b` gives `b` when `a` is true. Both sides need the same type. To get a `bool` from any value, write `bool(x)`.

Three kinds of values are errors in a condition, because the answer would always be the same or would hide a mistake:

- A tuple is never empty.
- A struct without `__bool__` or `__len__` is always true.

Writing `=` where you meant `==` is a common typo. In a condition, Zamak reports it as an error:

```zamak,fails
fn main():
    let n = 3
    if n = 3:
        println("three")
```

```text
error[ZM110]: expected `==` to compare in the if condition; a single `=` assigns a value
 --> main.zm:3:10
  |
3 |     if n = 3:
  |          ^
  = help: compare with `==`, for example `score == 60`; a single `=` only assigns
```

## Choose a value

To pick one of two values, use a conditional expression, as in Python:

```zamak
fn main():
    let score = 72
    let result = "pass" if score >= 60 else "fail"
    println(result)
```

```text
pass
```

For more than two choices, write `if` as an expression. Each branch is a single expression, and `else` is required:

```zamak
fn main():
    let temperature = 18
    let feel = if temperature < 10: "cold" elif temperature < 25: "mild" else: "hot"
    println(feel)
```

```text
mild
```

## while loops

`while` repeats its block as long as the condition is true. `break` leaves the loop, and `continue` skips to the next round:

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

## for loops over ranges

`range(n)` counts from 0 up to, but not including, `n`. `range(a, b)` starts at `a`:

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

A third number is the step, and a negative step counts down:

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

## for loops over collections

`for` also walks through lists, maps, sets, and strings. `enumerate` adds the position, and `items()` gives the keys and values of a map:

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

`zip` walks two or more lists together and stops at the end of the shortest one. `reversed` goes backwards. When the items are tuples, name their parts in the loop:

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

Strings, sets, maps, and ranges work here too: a string gives its characters, and a map gives its keys. `map(f, xs)` gives `f(x)` for each item, and `filter(f, xs)` gives the items for which `f` is true. The same goes for the functions that take a list, such as `sorted`, `sum`, `max`, and `", ".join(...)`:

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

Like `range`, these four give one value at a time. To store the values, write `list(zip(a, b))` or `list(map(f, xs))`. A function that can fail has no place for its `?` inside `map`, so write a comprehension instead: `[int(s)? for s in line.split()]`.

A `for` loop borrows the collection, so you can still use it after the loop. Inside the loop, you can assign to elements of the same list, and to the keys that the dict already has:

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

The loop variable can get a new value too. The list keeps its values, and the next round starts with the next item:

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

You can't add or remove elements while the loop runs: `names.append(...)` or `stock["bag"] = 1` in the loops over `names` and `stock` is an error. To do that, loop over a copy, such as `for item in list(stock):`.

## else after a loop

As in Python, an `else` after a `for` or `while` loop runs when the loop ends without `break`:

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

`match` compares a value against several patterns and runs the first arm that fits. Separate alternatives with `|`, and use `_` for everything else:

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

`match` works on integers, strings, characters, and booleans, and it's most useful with enums, which [Enums, Option, and match](enums.md) covers.

## Empty blocks

A block can't be empty. When you need one, such as a placeholder, write `pass`:

```zamak
fn main():
    for i in range(3):
        pass
    println("done")
```

```text
done
```

## Summary

- `0`, `""`, and empty collections are false in a condition, as in Python; compare with `==`.
- `a if cond else b` and `if c: a elif d: b else: e` choose a value.
- `while` loops while a condition holds; `break` and `continue` work in both kinds of loop, and an `else` after the loop runs if there was no `break`.
- `for i in range(n)` counts, and `for x in items` walks a list, map, or string.
- `match` picks the first arm whose pattern fits, and `_` matches anything.
