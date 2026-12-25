# Numbers and operators

Zamak's operators work the way they do in Python, including division. The difference is safety: when an integer result doesn't fit in 64 bits, Zamak stops the program instead of returning a wrong number.

## Arithmetic

```zamak
fn main():
    println(7 + 2)
    println(7 - 2)
    println(7 * 2)
    println(7 / 2)
    println(7 // 2)
    println(7 % 2)
    println(2 ** 10)
```

```text
9
5
14
3.5
3
1
1024
```

| Operator | Meaning |
| --- | --- |
| `+`, `-`, `*` | Add, subtract, multiply |
| `/` | Divide. The result is always an `f64`, so `7 / 2` is `3.5`. |
| `//` | Floor division: divide and round down. |
| `%` | Remainder. The result has the same sign as the divisor. |
| `**` | Power. It groups from the right: `2 ** 3 ** 2` is `2 ** 9`. The program stops when the result doesn't fit, as in `(-8.0) ** 0.5`. |

Floor division and the remainder round toward negative infinity, as in Python, so they stay consistent for negative numbers:

```zamak
fn main():
    println(-7 // 2)
    println(-7 % 2)
    println(7.5 // 2)
    println(1.0 // 0.1)
```

```text
-4
1
3.0
9.0
```

The last result is `9.0` because the `f64` closest to 0.1 is slightly more than 0.1. Python gives the same answer.

## Mix integers and floats

When you add, subtract, multiply, or divide an `i64` and an `f64`, the integer becomes an `f64` first. A comparison uses the exact values:

```zamak
fn main():
    let price = 2.5
    let count = 4
    println(price * count)
    println(count < 4.5)
```

```text
10.0
True
```

To convert explicitly, use `float(n)` or `int(x)`. `int` drops the fractional part, rounding toward zero:

```zamak
fn main():
    println(float(3))
    println(int(3.9))
    println(int(-3.9))
```

```text
3.0
3
-3
```
`f64(n)` and `i64(x)` are other names for the same conversions.

## How floats print

`println` prints the shortest text that reads back as exactly the same `f64`. A float always shows a decimal point or an exponent, so you can tell it apart from an integer:

```zamak

fn main():
    println(2.0)
    println(0.1 + 0.2)
    println(1e16)
    println(fmt.fixed(3.14159, 2))
```

```text
2.0
0.30000000000000004
1e+16
3.14
```

`0.1 + 0.2` isn't exactly `0.3` in any language that uses binary floating point. `sum(xs)` keeps track of what each addition rounds off, as Python 3.12 and later do, so `sum([0.1] * 10)` is `1.0`. To print a fixed number of decimal places, write `f"{x:.2f}"` as in Python (see [Format specifiers](strings.md#format-specifiers)), or call `fmt.fixed`.

## Overflow and division by zero

An `i64` holds values up to 9,223,372,036,854,775,807. When a result goes past that limit, Zamak stops the program with an error:

```zamak,panics
fn largest() -> i64: 9223372036854775807

fn main():
    println("before")
    println(largest() + 1)
    println("after")
```

```text
before
zam: integer arithmetic error
```

In C, signed overflow is undefined behavior, and Rust's release builds wrap around to a negative number; either way, the program carries on with a wrong value. Zamak checks every integer `+`, `-`, `*`, `//`, `%`, and `**`. Dividing by zero stops the program too, for integers and floats alike:

```zamak,panics
fn zero() -> i64: 0

fn main():
    println(10 // zero())
```

```text
zam: division by zero
```

These checks are cheap. The compiler proves most of them unnecessary, for example when a loop counter can't exceed a list's length, and removes them. See [Appendix B](appendix-performance.md) for measurements.

## Turn off overflow checks in one function

Some code wants integers to wrap around, such as hash functions and random number generators. Mark that function with `@wrapping`:

```zamak
@wrapping
fn hash(text: &string) -> i64:
    let mut h = 1469598103934665603
    for code in text.codepoints():
        h = (h ^ code) * 1099511628211
    h

fn main():
    println(hash("zamak"))
```

```text
3838841982605952249
```

Inside a `@wrapping` function, integer `+`, `-`, `*`, and negation wrap around. Floating-point division by zero gives infinity or NaN, as in C, instead of stopping the program. Everything else stays checked, including integer division by zero and list indexes. Only the marked function changes; the rest of the program keeps its checks.

## Comparison and logic

Comparisons give a `bool`: `==`, `!=`, `<`, `<=`, `>`, `>=`. Combine conditions with the words `and`, `or`, and `not`:

```zamak
fn main():
    let age = 30
    let member = true
    println(age >= 18 and member)
    println(not member or age > 65)
```

```text
True
False
```

Comparisons chain, as in Python. `0 <= i < 10` means `0 <= i and i < 10`, and the value in the middle is worked out once:

```zamak
fn main():
    for i in [-1, 5, 10]:
        println(0 <= i < 10)
```

```text
False
True
False
```

`x in range(a, b)` tests whether a whole number is in a range, without counting through it: `5 in range(0, 10, 2)` is `False`.

`and` and `or` stop as soon as the result is known, so the right side runs only when it's needed. Their precedence follows Python: `not` binds tighter than `and`, which binds tighter than `or`.

Zamak doesn't accept `&&`, `||`, or `!` for logic; it reports an error that suggests the word to use.

## The order values are worked out

Zamak works out values in the same order as Python. In an expression, it goes from left to right. In an assignment, the right side of `=` comes before the index on the left. Named arguments run in the order you write them. The order matters when a call changes something that another value uses:

```zamak
fn main():
    let mut xs = [1, 2, 3, 4]
    xs[len(xs) - 1] = xs.pop()
    print(xs)
    print(xs, xs.pop(), len(xs))
```

```text
[1, 2, 4]
[1, 2] 4 2
```

`xs.pop()` runs first, so `len(xs) - 1` is 2. `print` works out all its values before it writes the first one, so the list prints without its last item.

## Bitwise operators

Integers support `&` (and), `|` (or), `^` (exclusive or), `~` (not), `<<` (shift left), and `>>` (shift right). Precedence follows Python, so `x & 1 == 1` means `(x & 1) == 1`:

```zamak
fn main():
    let flags = 0b1010
    println(flags & 0b0010)
    println(flags | 1)
    println(1 << 4)
    println(flags & 1 == 0)
```

```text
2
11
16
True
```
A shift count must be from 0 to 63.

## Math functions

`abs`, `min`, `max`, `round`, `divmod`, `pow`, `hex`, `oct`, and `bin` are built in and work as in Python. For square roots, logarithms, and trigonometry, use the `math` module:

```zamak
fn main():
    println(abs(-5))
    println(max(2.5, 1))
    println(round(3.14159, 2))
    println(round(2.5), round(3.5))
    println(divmod(17, 5))
    println(hex(255))
    println(math.sqrt(2.0))
    println(math.pi)
```

```text
5
2.5
3.14
2 4
(3, 2)
0xff
1.4142135623730951
3.141592653589793
```

`round` takes a value exactly halfway to the even neighbor, as in Python. `math.round` takes it away from zero, so `math.round(2.5)` is `3.0`.

## Summary

- Division follows Python: `/` gives an `f64`, `//` and `%` round toward negative infinity.
- Mixing `i64` and `f64` converts the integer; `int` and `float` convert explicitly.
- Integer overflow and division by zero stop the program. `@wrapping` turns off overflow checks in one function.
- Logic uses the words `and`, `or`, and `not`.
