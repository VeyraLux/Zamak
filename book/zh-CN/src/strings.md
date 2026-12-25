# 字符串

`string` 存放 UTF-8 文本。与 Python 一样，长度、下标和切片按字符计算，而不是按字节，所以任何语言的文字都能按你预期的方式处理。

## 书写字符串

字符串字面量用双引号或单引号，两种写法意思相同，与 Python 一样。转义序列以反斜杠开头：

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

转义序列有 `\n`（换行）、`\r`（回车）、`\t`（制表符）、`\0`、`\"`、`\'`、`\\`、`\a`、`\b`、`\f`、`\v`，以及按码点写字符的 `\xNN`、`\uXXXX` 和 `\UXXXXXXXX`，与 Python 相同。`\d` 这样不认识的转义会报错，请写 `\\d` 或用原始字符串。

写正则表达式、Windows 路径或 JSON 时，反斜杠和引号会很多。这时用原始字符串和三引号字符串：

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

- `r"..."` 是原始字符串：反斜杠原样保留。`rf"..."` 同时做插值。
- `"""..."""` 或 `'''...'''` 里可以直接写引号并跨越多行，原样保留换行，行尾的反斜杠把这一行和下一行接起来；`r"""..."""` 把原始文本和多行三引号合在一起，`b"""..."""` 写出多行字节串。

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

## 插值

引号前面写了 `f` 的字符串里，花括号会插入表达式的值。没有 `f` 时，花括号就是普通文字：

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

在 f 字符串里，花括号本身写成 `{{` 和 `}}`。如果忘了写 `f`，而花括号里又是你声明过的名字，例如 `"Hello, {name}!"`，编译器会指出来。确实要输出这段文字时，写 `r"Hello, {name}!"`。

插值里可以写任何表达式，包括字符串字面量、切片和调用，与 Python 3.12 相同：`f"{d["key"]} {s[:5]} {s.replace(",", " ")}"`。括号里的冒号属于表达式，只有括号外面的冒号才开始格式说明。

### 格式说明

表达式后面紧跟一个冒号，就按说明打印这个值。写法与 Python 的格式说明相同：`[[填充]对齐][符号][#][0][宽度][,|_][.精度][类型]`。对齐是 `<`（左）、`>`（右）或 `^`（居中），宽度是最少占几列；不写对齐时，数字靠右，其他值靠左。宽度前写 `0` 表示数字补零，零放在符号后面。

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

| 类型 | 意思 |
| --- | --- |
| `f` | `f64` 保留固定的小数位，`.2f` 是两位小数 |
| `e`、`g` | 科学计数；`g` 自动选定点或科学计数，精度是有效数字的位数 |
| `%` | 乘以 100 再加上 `%` |
| `d`、`x`、`X`、`o`、`b` | `i64` 写成十进制、十六进制、八进制或二进制；`#` 加上 `0x`、`0o` 或 `0b` 前缀 |

符号写 `+`（正数也写符号）或空格（正数前留一个空格）。`,` 和 `_` 是千位分隔；十六、八、二进制用 `_` 每 4 位分一组。

不写冒号时按值本来的样子打印。Python 里不写类型字母的 `{x:.2}` 是 2 位有效数字，不是 2 位小数，所以 Zamak 对这种写法报错，请你写清 `.2f` 或 `.2g`。小数位和 `f`、`e`、`g`、`%` 只能用在 `f64` 上：给 `i64` 写会直接报错，而不是悄悄转换；确实要那样就先写 `f64(n)` 转过去。

## 长度、下标与切片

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

- `len(s)` 统计字符数，`s.byte_len()` 统计 UTF-8 字节数。
- `s[i]` 是位置 `i` 上的字符，结果是只含一个字符的字符串。负数下标从末尾数起。能用字符串的地方都能用它：`word[0].upper()`、`int(s[i])`、`"x" in s[i]`。
- `s[a:b]` 复制从 `a` 到 `b`（不含 `b`）的字符。省略一端表示从开头开始或一直到结尾。越界的边界会被收拢，与 Python 相同。
- `s[a:b:step]` 每隔 `step` 个取一个字符，步长为负时倒着取，所以 `s[::-1]` 是倒过来的文字。

## 遍历字符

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

`ord` 和 `chr` 在字符和它的码点之间转换，与 Python 相同：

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

- `ord(ch)` 的参数必须是正好一个字符的字符串。`chr(n)` 的参数必须是 0 到 0x10FFFF 之间、不在代理区 0xD800 到 0xDFFF 之内的码点。其他值会让程序停下并说明原因。
- 参数是字面量时，例如 `ord("a")`，结果在编译时就算好了，写在循环里也没有开销。它还能当 `match` 的模式：`ord("a") | ord("e"): "vowel"`。

## 拼接与比较

`+` 把两个字符串拼成一个新字符串。`==` 和 `<` 比较内容：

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

字符串和数字不能用 `+` 拼接，Zamak 会报类型错误。改用插值：`f"n = {n}"`。

## 字符串方法

字符串函数可以用方法的形式调用。它们返回新字符串，从不修改原字符串：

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

方法的名字和参数都同 Python：

- `find(sub)` 返回第一个匹配的字符位置，找不到时返回 `-1`，`rfind` 找最后一个匹配。`index` 和 `rindex` 也是找位置，只是找不到时程序会停下。`count(sub)` 数有几处。这五个都能给范围：`s.find(sub, start, end)`。
- `startswith` 和 `endswith` 收一个字符串或一个元组：`url.startswith(("http://", "https://"))`。
- `strip`、`lstrip`、`rstrip` 去掉空白，或者去掉你给的那些字符：`"--x--".strip("-")`。`removeprefix` 和 `removesuffix` 去掉一整段。
- `replace(old, new)` 替换每一处，`replace(old, new, 1)` 只换第一处。
- `lower`、`upper`、`casefold`、`swapcase`、`capitalize`、`title` 只改 ASCII 字母，别的字母原样留着。`ljust`、`rjust`、`center`、`zfill`、`expandtabs` 用来对齐。
- `isdigit`、`isalpha`、`isalnum`、`isspace`、`isupper`、`islower`、`istitle`、`isascii`、`isidentifier`、`isprintable` 返回 `bool`。`isdigit`、`isdecimal`、`isnumeric` 只认 `0` 到 `9`。
- `string.digits`、`string.ascii_letters`、`string.punctuation` 等 Python `string` 模块里的常量都是字符串，可以写 `ch in string.digits`。

## 切分与连接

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

- `split(sep)` 保留空字段，与 Python 相同。分隔符是空串时程序会停下。
- 不带分隔符的 `split()` 按连续的空白切分，丢掉空的片段，与 Python 相同。`words()` 效果一样。空白按 Python 的定义：除了空格、制表符和换行，还包括中文里常见的全角空格 `\u3000`，所以 `"甲\u3000乙".split()` 是 `["甲", "乙"]`。`strip`、`lstrip`、`rstrip` 和 `isspace` 用同样的定义。
- `lines()` 按换行切分，去掉行尾的 `\r`，末尾的换行之后不会多出一个空行。`splitlines()` 还认 Python 的其他换行符，例如 `\u2028`；`splitlines(True)` 保留换行符。
- `sep.join(list)` 连接一个字符串列表。

只想切一两次时，给 `split` 第二个参数，或者用 `partition`：它返回分隔符前面的文字、分隔符、后面的文字。`rsplit` 和 `rpartition` 从右边开始：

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

找不到分隔符时，`partition` 给出整段文字和两个空串。`examples/values/text_parsing.zm` 用这种写法读一个小配置文件。

## 解析数字

`int(s)` 和 `float(s)` 解析文本。解析可能失败，所以必须处理结果；[处理错误](errors.md)一章会讲 `?` 和 `catch`：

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

和 Python 一样，数字两头可以有空白，数字之间可以有单个下划线。`float` 还认 `"inf"` 和 `"nan"`。其他写法，比如 `"4 2"`、`"1__0"`，会报 `invalid integer` 或 `invalid float`。

## 字节：bytes

文件内容、网络数据和哈希值这类原始字节，用 `bytes` 类型保存，写法与 Python 相同：`b"..."` 是字面量，下标读出来是 0 到 255 的整数。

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

- `b"..."` 里只能写 ASCII 字符，其他字节写成 `\xNN`。
- `s.encode()` 把字符串变成 UTF-8 字节；`b.decode()` 反过来，字节不是合法的 UTF-8 时返回错误。
- `bytes` 和列表的用法一样：`len`、下标、切片、`push`、`extend`、`for b in data`。写入 0 到 255 以外的数会让程序停下。
- `b.hex()` 得到十六进制文本；`std/bytes` 和 `std/fs` 里还有更多函数，见[标准库速览](standard-library.md)。

## 小结

- 字符串是 UTF-8，`len`、下标和切片按字符计算。
- `"{expr}"` 插入值，`+` 拼接字符串。
- 字符串函数可以当方法用：`s.strip()`、`s.split(",")`、`s.find("x")`。
- `int(s)` 和 `float(s)` 解析数字，可能失败。
- `bytes` 保存原始字节：`b"..."`、`s.encode()`、`b.decode()`。
