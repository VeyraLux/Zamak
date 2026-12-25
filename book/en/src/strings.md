# Strings

A `string` holds UTF-8 text. As in Python, lengths, indexes, and slices count characters, not bytes, so text in any language works the way you expect.

## Write strings

String literals use double or single quotes, as in Python; the two mean the same. Escape sequences start with a backslash:

```zamak
fn main():
    println("Tab:\tafter tab")
    println("Quote: \"hi\"")
    println('Quote: "hi"')
    println("Backslash: \\")
    println("Two\nlines")
```

```text
Tab:	after tab
Quote: "hi"
Quote: "hi"
Backslash: \
Two
lines
```

The escapes are `\n` (newline), `\r` (carriage return), `\t` (tab), `\0`, `\"`, `\'`, `\\`, `\a`, `\b`, `\f`, and `\v`, plus `\xNN`, `\uXXXX`, and `\UXXXXXXXX` for a character by its code point, as in Python. An unknown escape such as `\d` is an error; write `\\d` or a raw string.

Regular expressions, Windows paths, and JSON have many backslashes and quotes. Use raw and triple-quoted strings for them:

```zamak
fn main():
    println(r"C:\new\{folder}")
    println(f"""say "hi" to {1 + 1} people""")
    println(r"""{"name": "Ada"}""")
```

```text
C:\new\{folder}
say "hi" to 2 people
{"name": "Ada"}
```

- `r"..."` is a raw string: backslashes stay as written. `rf"..."` also interpolates.
- `"""..."""` or `'''...'''` can contain quotes and span multiple lines, and keeps the newlines. A backslash at the end of a line joins it to the next one. `r"""..."""` combines raw text with multi-line triple quotes, and `b"""..."""` creates multi-line raw byte buffers.

```zamak
fn main():
    let poem = """line 1
"quoted"
line 3"""
    let tmpl = r"""{keep}\nliteral"""
    println(poem)
    println(tmpl)
```

```text
line 1
"quoted"
line 3
{keep}\nliteral
```

## Interpolation

In a string with an `f` before the quote, braces insert the value of an expression. Without the `f`, braces are plain text:

```zamak
fn main():
    let name = "Ada"
    let items: [i64] = [3, 4]
    println(f"Hello, {name}!")
    println(f"{name} has {len(items)} items, total {items[0] + items[1]}")
    println("{} is an empty dictionary")
    println(f"{{literal braces}} and {name}")
```

```text
Hello, Ada!
Ada has 2 items, total 7
{} is an empty dictionary
{literal braces} and Ada
```

In an f-string, write `{{` and `}}` for literal braces. If you forget the `f` and the braces hold a name you've declared, as in `"Hello, {name}!"`, the compiler reports it. When you do want that text, write `r"Hello, {name}!"`.

An interpolated expression can be any expression, including string literals, slices, and calls, as in Python 3.12: `f"{d["key"]} {s[:5]} {s.replace(",", " ")}"`. A colon inside brackets belongs to the expression; only a colon outside them starts a format specifier.

### Format specifiers

A colon right after the expression sets how the value is printed. The specifiers are Python's: `[[fill]align][sign][#][0][width][,|_][.precision][type]`. `align` is `<` (left), `>` (right), or `^` (centered), and `width` is the least number of columns. Without an alignment, numbers go right and other values go left. A `0` before the width pads a number with zeros after its sign.

```zamak
fn main():
    let ratio = 2.0 / 3.0
    let name = "Ada"
    println(f"{ratio:.3f}")
    println(f"{ratio:8.2f}|")
    println(f"{ratio:.1%} {1234567.891:,.2f} {0.000123:.2e}")
    println(f"{255:#x} {255:08b} {1234567:_} {-42:+05}")
    println(f"[{name:>6}]")
    println(f"[{name:^6}]")
    println(f"[{name:6}] [{42:6}]")
    println(f"[{7:03}]")
```

```text
0.667
    0.67|
66.7% 1,234,567.89 1.23e-04
0xff 11111111 1_234_567 -0042
[   Ada]
[ Ada  ]
[Ada   ] [    42]
[007]
```

| Type | Meaning |
| --- | --- |
| `f` | Fixed decimals for an `f64`; `.2f` is two decimals |
| `e`, `g` | Scientific notation; `g` picks fixed or scientific, and its precision counts significant digits |
| `%` | Multiplies by 100 and adds `%` |
| `d`, `x`, `X`, `o`, `b` | An `i64` in decimal, hexadecimal, octal, or binary; `#` adds `0x`, `0o`, or `0b` |

The sign is `+` (always write one) or a space (a space before positive numbers). `,` and `_` group thousands; hexadecimal, octal, and binary group every four digits with `_`.

Without a `:` you get the value's usual text. In Python, `{x:.2}` without a type letter means two significant digits, not two decimals, so Zamak rejects it and asks you to write `.2f` or `.2g`. Decimals and the types `f`, `e`, `g`, and `%` need an `f64`; writing them for an `i64` is an error rather than a silent conversion, so convert first with `f64(n)` when that's what you want.

## Length, indexes, and slices

```zamak
fn main():
    let word = "naïve 你好"
    println(len(word))
    println(word.byte_len())
    println(word[0])
    println(word[-1])
    println(word[0].upper())
    println(word[2:5])
    println(word[:5])
    println(word[6:])
    println(word[::-1])
```

```text
8
13
n
好
N
ïve
naïve
你好
好你 evïan
```

- `len(s)` counts characters. `s.byte_len()` counts UTF-8 bytes.
- `s[i]` is the character at position `i`, as a one-character string. A negative index counts from the end. It works wherever a string does: `word[0].upper()`, `int(s[i])`, `"x" in s[i]`.
- `s[a:b]` copies the characters from `a` up to, but not including, `b`. Leave out either end to start at the beginning or stop at the end. Bounds out of range are clamped, as in Python.
- `s[a:b:step]` takes every `step`th character, and a negative step goes backward, so `s[::-1]` is the text reversed.

## Loop over characters

```zamak
fn main():
    for ch in "héllo":
        print(ch)
    for i, ch in enumerate("abc"):
        println(f"{i}={ch}")
```

```text
h
é
l
l
o
0=a
1=b
2=c
```

`ord` and `chr` convert between a character and its code point, as in Python:

```zamak
fn main():
    println(ord("A"))
    println(chr(26446))
    let mut shifted = ""
    for ch in "abc":
        shifted += chr(ord(ch) + 1)
    println(shifted)
```

```text
65
李
bcd
```

- `ord(ch)` needs a string of exactly one character. `chr(n)` needs a code point from 0 to 0x10FFFF, outside the surrogates 0xD800 to 0xDFFF. Anything else stops the program with a message.
- `ord("a")` with a literal is computed when the program compiles, so it costs nothing in a loop, and it works as a `match` pattern: `ord("a") | ord("e"): "vowel"`.

## Build and compare strings

`+` joins two strings into a new one. `==` and `<` compare contents:

```zamak
fn main():
    let first = "Grace"
    let last = "Hopper"
    let full = first + " " + last
    println(full)
    println(full == "Grace Hopper")
    println("apple" < "banana")
    let mut log = ""
    for i in range(3):
        log += f"[{i}]"
    println(log)
```

```text
Grace Hopper
True
True
[0][1][2]
```

A string and a number can't be joined with `+`; Zamak reports a type error. Use interpolation instead: `f"n = {n}"`.

## String methods

Call string functions as methods. They return new strings and never change the original:

```zamak
fn main():
    let text = "  Hello, World  "
    println(text.strip())
    println(text.lower())
    println(text.upper().strip())
    println(text.replace("World", "Zamak"))
    println(text.contains("World"))
    println(text.strip().startswith("Hello"))
    println(text.find("World"))
    println("ab" * 3)
```

```text
Hello, World
  hello, world  
HELLO, WORLD
  Hello, Zamak  
True
True
9
ababab
```

The methods have Python's names and take the same arguments:

- `find(sub)` returns the character position of the first match, or `-1`, and `rfind` finds the last match. `index` and `rindex` are the same, but stop the program when there's no match. `count(sub)` counts matches. All five take a range: `s.find(sub, start, end)`.
- `startswith` and `endswith` take one string or a tuple: `url.startswith(("http://", "https://"))`.
- `strip`, `lstrip`, and `rstrip` remove whitespace, or the characters you name: `"--x--".strip("-")`. `removeprefix` and `removesuffix` remove a whole string.
- `replace(old, new)` replaces every match, and `replace(old, new, 1)` only the first.
- `lower`, `upper`, `casefold`, `swapcase`, `capitalize`, and `title` change ASCII letters and leave other letters as they are. `ljust`, `rjust`, `center`, `zfill`, and `expandtabs` align text.
- `isdigit`, `isalpha`, `isalnum`, `isspace`, `isupper`, `islower`, `istitle`, `isascii`, `isidentifier`, and `isprintable` return a `bool`. `isdigit`, `isdecimal`, and `isnumeric` accept only `0` to `9`.
- `string.digits`, `string.ascii_letters`, `string.punctuation`, and the other constants of Python's `string` module are strings, so `ch in string.digits` works.

## Split and join

```zamak
fn main():
    let csv = "red,green,,blue"
    let parts = csv.split(",")
    println(parts)
    println(len(parts))
    println("one  two\tthree".split())
    println(" | ".join(parts))
    println("line 1\nline 2\n".lines())
```

```text
['red', 'green', '', 'blue']
4
['one', 'two', 'three']
red | green |  | blue
['line 1', 'line 2']
```

- `split(sep)` keeps empty fields, as in Python. An empty separator stops the program.
- `split()` with no separator splits on any run of whitespace and drops empty pieces, as in Python. `words()` does the same. Whitespace is Python's: besides spaces, tabs, and newlines, it includes the full-width space `\u3000` common in Chinese text, so `"甲\u3000乙".split()` is `["甲", "乙"]`. `strip`, `lstrip`, `rstrip`, and `isspace` use the same definition.
- `lines()` splits on newlines, drops a trailing `\r`, and doesn't add an empty line after a final newline. `splitlines()` also splits on Python's other line endings, such as `\u2028`, and `splitlines(True)` keeps the endings.
- `sep.join(list)` joins a list of strings.

To split only once or twice, give `split` a second argument, or use `partition`, which returns the text before the separator, the separator, and the text after it. `rsplit` and `rpartition` start from the right:

```zamak
fn main():
    let key, _, value = "path = /a=b/".partition("=")
    print(key.strip(), value.strip(), value.strip(" /"))
    print("a,b,c".split(",", 1), "a,b,c".rsplit(",", 1), "1  2  3".split(None, 1))
    print("one\ntwo\r\nthree\n".splitlines())
```

```text
path /a=b/ a=b
['a', 'b,c'] ['a,b', 'c'] ['1', '2  3']
['one', 'two', 'three']
```

When the separator isn't there, `partition` gives the whole text and two empty strings. `examples/values/text_parsing.zm` reads a small config file this way.

## Parse numbers

`int(s)` and `float(s)` parse text. Parsing can fail, so the result must be handled; [Handle errors](errors.md) explains `?` and `catch`:

```zamak
fn main() -> !string:
    let n = int(" 42\n")?
    let x = float("2.5")?
    println(n + 1)
    println(x * 2)
    println(int("1_000_000")?)
```

```text
43
5.0
1000000
```

As in Python, whitespace around the number and single underscores between digits are allowed. `float` also reads `"inf"` and `"nan"`. Anything else, such as `"4 2"` or `"1__0"`, fails with `invalid integer` or `invalid float`.

## Bytes

Use the `bytes` type for raw bytes, such as file contents, network data, or hashes. It works as in Python: `b"..."` is a literal, and indexing gives an integer from 0 to 255.

```zamak
fn main() -> !string:
    let mut data = b"GIF\x89"
    println(data)
    println(data[3])
    data.push(10)
    println(len(data))
    let text = "你好".encode()
    println(text)
    println(text.decode()?)
```

```text
b'GIF\x89'
137
5
b'\xe4\xbd\xa0\xe5\xa5\xbd'
你好
```

- A `b"..."` literal holds ASCII characters only. Write other bytes as `\xNN`.
- `s.encode()` turns a string into UTF-8 bytes. `b.decode()` goes the other way and returns an error when the bytes aren't valid UTF-8.
- `bytes` works like a list: `len`, indexes, slices, `push`, `extend`, and `for b in data`. Writing a number outside 0 to 255 stops the program.
- `b.hex()` gives hexadecimal text. `std/bytes` and `std/fs` have more functions; see [A tour of the standard library](standard-library.md).

## Summary

- Strings are UTF-8, and `len`, indexes, and slices count characters.
- `"{expr}"` inserts a value; `+` joins strings.
- String functions are methods: `s.strip()`, `s.split(",")`, `s.find("x")`.
- `int(s)` and `float(s)` parse numbers and can fail.
- `bytes` holds raw bytes: `b"..."`, `s.encode()`, and `b.decode()`.
