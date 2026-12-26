# Zamak language reference

Zamak is a statically typed language compiled to native code. Blocks are defined by indentation, like Python. Statements are separated by newlines; there are no semicolons. Comments start with `#`; there are no block comments (`//` is floor division, as in Python).

## Program shape

```
fn main() -> !string:
    let text = io.read_all()?
    println(len(text))
```

`main` takes no parameters. It returns nothing (`fn main():`) or may fail (`fn main() -> !string:`). If `main` fails, the error message is written to standard error and the program exits with status 1. To print a line to standard error, use `io.eprintln(&text)`.

## Blocks and indentation

- A line that opens a block ends with `:` — `fn`, `struct`, `enum`, `if`, `elif`, `else`, `while`, `for`, `match`, each `match` arm, and `catch e`.
- After the `:`, either write one statement on the same line (`if n < 0: return 0`) or put the block on the following lines, indented 4 spaces deeper than the opening line. Every line of a block has the same indentation; the block ends at the first line that is indented less.
- Use spaces, not tabs. An empty block is written `pass`.
- A string alone on the first line of a function, struct, enum, interface, or file is a docstring. A function whose whole body is one string returns it, so `fn name() -> string: "Ada"` gives `"Ada"`.
- Inside `( )`, `[ ]` and `{ }` newlines and indentation are ignored, so long calls, lists and maps can span lines.
- Braces are only used for map literals, map types and string interpolation, never for blocks.

## Values and bindings

- Types: `i64`, `f64`, `bool`, `string` (UTF-8, owned), `bytes` (raw bytes), structs, enums, lists `[T]`, maps `{K: V}`, tuples `(i64, string)`, `T | None` (the same type as `Option[T]`), and function types such as `fn(i64) -> bool`.
- `let x = 1`, `let mut x = 1`, `let mut x: i64 = 1`. Only `let mut` bindings can be reassigned. Several at once: `a, b = b, a + b`, `xs[i], xs[j] = xs[j], xs[i]`, `q, r = f()`; `a = b = 0` is an error. A name cannot be declared twice in the same function scope chain (no shadowing).
- Top-level constants: `const LIMIT = 100`, `const RATE: f64 = 0.25`, `const NAME = "x"`. Names are UPPER_CASE; the value is computed at compile time from literals, earlier constants and operators. `pub const` is visible from other modules as `config.LIMIT`.
- Integer literals may use `_` between digits: `1_000_000`. `ord("a")` is the `i64` code point of a character (a compile-time constant; useful with `string.byte_at`).
- Operators: `+ - * / // % **`, `== != < <= > >=`, `in`, `not in`, unary `-`, parentheses. Division follows Python: `/` always gives `f64` (`7 / 2` is `3.5`), `//` is floor division (`-7 // 2` is `-4`), `%` takes the sign of the divisor (`-7 % 2` is `1`), `**` is a power (`2 ** 10` is `1024`, right-associative). `x in xs` / `x not in xs` test membership in a list, map (keys) or string (substring). The boolean values are `True` and `False` (`true` and `false` work too). Logical operators are the words `and`, `or`, `not`, as in Python: `if a > 0 and not done:`. They short-circuit, and their precedence from lowest to highest is `or`, `and`, `not`, comparisons. `&&`, `||` and prefix `!` are errors; `!` only appears in error types such as `i64!string`. Bitwise operators on `i64`: `& | ^ ~ << >>` with Python's precedence (`x & 1 == 1` is `(x & 1) == 1`); shift counts must be 0 to 63. Integer literals may be written `0xFF`, `0b1010`, `0o17`. Compound assignment `+= -= *= /= //= %= &= |= ^= <<= >>=` works on variables, fields and elements. On strings, `+` concatenates (`a + b` makes a new string and moves neither side) and `== != < <= > >=` compare contents. Strings and integers cannot be mixed: `"n=" + 1` is an error; use interpolation.
- Integer overflow, division by zero, and out-of-range indexes stop the program with an error.
- `@wrapping` on the line before a top-level `fn` turns off overflow checks in that function only, for hot loops such as hashes and random number generators: integer `+ - *` and unary `-` wrap around (two's complement), and `f64` `/ // %` by zero give `inf` or `NaN` instead of stopping. Integer `//` and `%` by zero, and indexes, are still checked. Use it only where wrapping is intended or values are known to be small.
- Structs, enums, lists and maps support `==` and `!=` (field by field; maps ignore order) and can be printed with `println(x)` or `f"{x}"`, which shows exactly what Python shows: `True`, `[1, 2]`, `{'a': 1}`, `(1, 'x')`, `Point(x=1, y=2)` (as a dataclass), and `Shape.Circle(1.5)` for an enum. `copy(&x)` makes a deep copy of a string, list, map, struct or enum. Comparing, printing and copying never move the value.
- A field named `_x` is private to the module that defines the struct. Other modules can't read or write it, can't build the struct with a literal (call the module's functions, such as `datetime.date(y, m, d)?`, `bigint.from_int(n)`, `ui.label(t)`), and can't assign the struct's other fields either (`d.year = 2027` is an error; build a new value). `json.encode`/`json.decode`/`cli.parse` handle `_` fields of your own project's structs (a MongoDB `_id` works) but refuse std or package structs with private fields: store `d.isoformat()`, not a `Date`.

## Floats

- `f64` literals need a digit on both sides of the point or an exponent: `1.5`, `0.25`, `2e-3`, `1_000.5`.
- `f64` follows IEEE 754, and `+ - * /` give `inf` when the result is too large; dividing by zero (`/`, `//`, `%`) stops the program, as in Python, and so does a power without an `f64` result (`(-8.0) ** 0.5`, `0.0 ** -1.0`, `1e200 ** 2`). Use `math.inf` for infinity. `//`, `%`, `sum` and int-float comparisons give exactly what Python 3.12+ gives.
- Mixing `i64` and `f64` in arithmetic or comparisons converts the integer to `f64`, as in Python: `x * 2`, `1 + 0.5`, `n < 2.5`. An integer is also accepted wherever an `f64` is expected: `let x: f64 = 2`, `area(2)`, `Circle(r: 1)`, `xs.push(3)` on `[f64]`. Convert with `f64(n)`/`float(n)` and `i64(x)`/`int(x)` (truncates toward zero; stops the program on `NaN` or out-of-range values). Round first with `math.round(x)` if needed.
- `println(x)` and `f"{x}"` print the shortest text that reads back as the same value, as Python's `str` does: `0.1`, `2.0`, `1e+16`, `2.5e-07`. For a fixed number of decimals write `f"{x:.2f}"` or use `fmt.fixed(x, 2) -> string`.
- `[f64]` lists and `{K: f64}` map values work like `i64` ones.

## Strings

- `"text"` and `'text'` are the same, as in Python.
- Only `f"..."` interpolates, as in Python: `f"{name}: {p.age + 1}"`, `f"{d['key']}"`. Any expression may appear inside. In an f-string `{{` and `}}` are literal braces; in a plain string `{` and `}` are ordinary characters.
- Build strings with `+`, interpolation or `string.join`; `"-" * 20` repeats, as in Python.
- Any `std/string` function whose first parameter is `&string` can be called on a string variable, as in `s.upper()`, `line.trim().len()`, `csv.split(",")`, `s.contains("x")`. `s.len()` and `len(s)` count characters, as in Python (`len("你好")` is 2); `s.byte_len()` counts UTF-8 bytes.
- Indexes and slices count characters, as in Python: `s[0]` is the first character (a string), `s[-1]` the last, and `s[a:b]`, `s[:b]`, `s[a:]`, `s[a:b:step]` copy a part (negative counts from the end; out-of-range bounds are clamped; `s[::-1]` reverses).
- Methods also work on literals and Python names work: `"a,b".split(",")`, `line.split()` (no separator: splits on runs of whitespace, as in Python), `", ".join(words)`, `s.split(",", 1)`, `s.rsplit(",", 1)`, `s.split(None, 1)`, `s.splitlines()`, `let key, sep, value = line.partition("=")`, `s.rpartition(".")`, `s.strip()`, `s.lstrip("0")`, `s.rstrip("\n")`, `s.startswith(p)`, `s.endswith((".md", ".txt"))` (a string or a tuple), `s.find(sub, start, end)`, `s.rfind`, `s.index`, `s.rindex`, `s.count(sub)`, `s.replace(a, b, 1)`, `s.isdigit()`, `s.isalpha()`, `s.isalnum()`, `s.isspace()`, `s.isidentifier()`, `s.ljust(n)`, `s.rjust(n)`, `s.center(n)`, `s.zfill(n)`, `s.expandtabs(4)`, `s.swapcase()`, `s.title()`, `string.digits`, `string.ascii_letters`, `string.punctuation`. `upper`, `lower` and the other case methods change only ASCII letters. Whitespace is Python's: space, tabs, newlines, `\x0b`, `\x0c`, `\x1c` to `\x1f`, `\x85`, `\xa0`, the full-width space `\u3000` and the other Unicode spaces (not the zero-width `\u200b`).
- A borrowed string is copied automatically where an owned string is needed: `return ch`, `out.push(w)` inside `for w in words`. Reading a string element or field also gives a copy: `let arg = args[i]`, `let name = p.name` (the list or struct is unchanged).
- `for ch in s:` loops over the characters (each `ch` is a one-character string); `for i, ch in enumerate(s):` also gives the position.

## String literals

Escapes: `\n \r \t \0 \" \' \\ \a \b \f \v`, `\xNN`, `\uXXXX`, `\UXXXXXXXX`. `r"C:\dir"` is a raw string (no escapes); `rf"..."` is raw and interpolates. `"""..."""` (or `'''`) may contain quotes and span multiple lines (preserving newlines and interior spaces verbatim, normalizing `\r\n` to `\n`). `r"""{"a": 1}"""` combines raw text with multi-line triple quotes, and `b"""..."""` creates multi-line raw `bytes` (ASCII and escapes).

## More standard library

- `std/process` (like `subprocess`, no shell; first item is the program): `process.run(args, input="", capture=true, show_console=false) -> Completed!string` with fields `code`, `stdout`, `stderr`; `process.check_output(args, input="") -> string!string` (error when the exit code is not 0); `process.call(args) -> i64!string` (inherits the terminal). On Windows, valid UTF-8 output is kept as-is while ANSI code page output (such as GBK) is decoded to UTF-8, and child console windows are hidden by default when `capture=true` or in `--noconsole` programs (pass `capture=false, show_console=true` to show one).
- `std/json`: `json.loads(&text) -> Json!string`, `json.dumps(&value, indent=0) -> string!string` (fails on NaN or infinity, with a path like `[1].due`; it never writes `null` for them). `Json` is an enum `Null | Bool(bool) | Int(i64) | Float(f64) | Str(string) | Array([Json]) | Object({string: Json})` (write `json.Json.Int(1)`; like Python, `1` loads as Int and `1.0` as Float, and each dumps back unchanged; `as_f64()` accepts Int too, `as_i64()` only Int). Accessors return copies and can fail, so chain with `?`: `doc.get("user")?.get("name")?.as_str()?`; also `item(i)`, `as_f64()`, `as_i64()`, `as_bool()`, `is_null()`, `len()`, `keys()`.
- `std/re` (Python names, positions in characters, linear-time engine, no backreferences or lookaround): `re.search/match/fullmatch(pattern, text, flags=0) -> Option[Match]!string`, `re.findall(...) -> [string]!string` (whole matches, or group 1 when the pattern has groups), `re.finditer(...) -> [Match]!string`, `re.sub(pattern, repl, text, count=0, flags=0)` (`\1`, `\g<name>` in repl), `re.split(pattern, text, maxsplit=0, flags=0)`, `re.escape(text)`, `re.compile(pattern, flags=0) -> Pattern!string` with the same methods. Flags `re.IGNORECASE`, `re.MULTILINE`, `re.DOTALL` or `(?i)`. `Match`: `group(i=0)`, `named(name)?`, `groups()`, `start(i=0)`, `end(i=0)`. Use `match re.search(...)?: Some(m): ... None: ...`.
- `std/http` (http:// and https://; https checks certificates against system roots or `SSL_CERT_FILE`; follows redirects unless `follow=false`; `http.urljoin(base, link)` resolves relative links): `http.get(url, timeout=30.0) -> Response!string`, `http.post(url, body: &string, content_type="text/plain; charset=utf-8")`, `http.post_json(url, &value)`, `http.request(method, url, &body_bytes, &headers_map)`; `Response` has `status`, `reason`, `url` (final URL after redirects), `headers` (lowercase keys; read with `headers.get("content-type", "")`), `body: bytes`, `text()`, `json()`, `ok()`. Server: `http.serve(host, port, handler)` where `fn handler(req: &http.Request) -> http.Response`, or `http.serve_with[S](host, port, state, handler)` (plus `http.serve_one_with[S]`) where `fn handler(state: &S, req: &http.Request) -> http.Response!string` receives a per-worker copy of `state` and returns HTTP 500 if it fails; build responses with `http.respond(status, text)` or `http.respond_json(status, value)`; `Request` has `method`, `path`, `query`, `headers`, `body`. HTTPS server: `http.serve(host, port, handler, cert_file="cert.pem", key_file="key.pem")`.
- `std/net` (TCP): `net.connect(host, port, timeout=30.0) -> Conn!string`, `net.listen(host, port) -> Listener!string` (port 0 picks a free port: `listener.port()`), `listener.accept()?`, `conn.send(&bytes)?`, `conn.recv(max=65536)? -> bytes` (empty when the peer closed), `conn.recv_all()?`, `conn.set_timeout(seconds)`. They close when they go out of scope. TLS: `conn.start_tls(host)?` (needs `let mut conn`), `listener.accept_tls(cert_file, key_file)?`.
- `std/thread`: `thread.spawn(work, args...)` (or `thread.spawn[T](work, args...)` when `work` has type parameters) runs a named function on a new thread; arguments move (no `&T` parameters, no closures). It returns `thread.Task[R]` (or `thread.Thread` when `work` returns nothing); `t.join()?` waits and returns the result or the function's error (thread functions fail with strings). Queues: `let q: thread.Queue[T] = thread.queue()`, `q.put(item)?`, `q.get() -> Option[T]` (waits; `None` once closed and empty), `q.close()`, `q.clone()` (another handle to give to a thread), `q.len()`. `thread.cpu_count()`. Collect results: `let mut tasks: [thread.Task[i64]] = []`, then `for t in &tasks: total += t.join()?`.
- `std/ui` (native windows; main thread only): create controls with `ui.window(title, w, h)`, `ui.label(t)`, `ui.button(t)`, `ui.entry(t="")`, `ui.password()`, `ui.text_area()`, `ui.checkbox(t, checked=false)`, `ui.choice(items)`, `ui.radio(items)`, `ui.slider(lo, hi)`, `ui.spinbox(lo, hi)`, `ui.progress()`; lay out with `ui.column()` / `ui.row()` (`.add(c, stretchy=false)`), `ui.form()` (`.add("Label", c)`), `ui.grid()`, `ui.group(t)`, `ui.tabs()`, then `window.set_child(layout)`. Control values are copyable handles: keep them in a state struct. `let app: ui.App[State] = ui.app()`, `app.on_click(button, f)`, `app.on_change(control, f)`, `app.every(ms, f)`, `app.on_close(f)` with `fn f(s: &mut State)` (named function, no captures), then `let state = app.run(window, State(...))`. `ui.quit()` ends `run`. Reading: `label.text()`, `entry.text()`, `check.checked()`, `slider.value()`, `choice.selected()`; dialogs `window.message(t, text)`, `window.error(t, text)`, `window.open_file() -> Option[string]`, `save_file()`, `open_folder()`.
- `std/sqlite` (SQLite built in): `let db = sqlite.connect("app.db")?` (`":memory:"` too); `db.execute(sql, [sqlite.text(s), sqlite.integer(n), sqlite.real(x), sqlite.null()]) -> i64!string` with `?` placeholders (returns changed rows); `db.execute_named("INSERT ... VALUES (:title, :done)", &value)` fills `:name` from struct fields; `db.execute_script(sql)` for several statements; `let rows: [T] = db.query(sql, params)?` reads rows into structs by column name (NULL -> `Option.None`, `BOOLEAN` columns -> bool); `db.query_rows`, `db.last_id()`, `db.changes()`. One statement per `execute`/`query`. Lists have `append` (same as `push`).
- `http.serve(host, port, handler, workers=0)` runs `handler` (a named `fn(&http.Request) -> http.Response`; it can't capture locals) on several threads; `req.args()`, `req.arg("q", default="")`, `req.text()`, `req.json()`; `http.respond(status, text)`, `http.respond_json(status, value)` for any value (struct, list, Json); `http.quote`/`unquote`/`parse_query`. Read a JSON body with `let d: Draft = json.decode(req.text()?)?`.
- `ui.table(["Col", ...])` read-only text table: `t.set_rows(rows)?` (rows: `[[string]]`, one cell per column), `t.selected()` (-1 none), `t.set_selected(i)`; `app.on_change(t, f)` on user selection. `s.ljust(w, "0")`/`rjust`/`center` take a fill char.
- Custom drawing: `let c = ui.canvas()`; `app.on_draw(c, draw)` with `fn draw(s: &mut S, p: &ui.Painter)`; `app.on_mouse(c, f)` with `&ui.Mouse` (`x()`, `y()`, `down()`/`up()` 1=left, `dragging()`), `app.on_key(c, f)` with `&ui.Key` (`name()`); `c.redraw()`. Painter: `begin/move_to/line_to/curve_to/arc/add_rect/add_round_rect/add_circle/close`, `fill(color)`, `stroke(color, width)`, `fill_linear`, `fill_radial`, `fill_rect(r, c)`, `fill_round_rect(r, radius, c)`, `fill_circle`, `line`, `text(x, y, s, color, size=13.0, bold=false)`, `text_in(rect, s, color, align=ui.CENTER)`, `draw_image(r, img_width, img_height, &rgba, opacity=1.0)`, `draw_image_fit(r, img_width, img_height, &rgba, opacity=1.0)`, `save/translate/rotate/scale/clip/restore`, `width()/height()/bounds()`. `ui.rgb(0xRRGGBB)`, `ui.rgba(hex, a)`, `color.mix/lighter/darker/alpha`; `ui.rect(x, y, w, h)` with `contains`, `inset`. `std/widgets`: `light()`/`dark()` Theme, `draw_background`, `draw_card` (returns content rect), `draw_button`, `draw_switch`/`draw_switch_row`, `draw_checkbox`, `draw_slider` + `slider_value(x, rect)`, `draw_progress`, `draw_ring`, `draw_line_chart`, `draw_bar_chart`, `draw_badge`, `draw_text_field`, `draw_tabs` + `tab_at`, `draw_dropdown` + `dropdown_item_at`, `draw_tooltip`, `draw_table` + `table_row_at`, `draw_image_box`, and easing helpers `clamp01`/`lerp`/`ease_in`/`ease_out`/`ease_in_out`/`ease_out_cubic`/`ease_in_out_cubic` — immediate mode, state lives in your struct.
- `std/cli` (argparse by struct): declare `struct Options:` with fields `flag: bool` (`--flag`), `count: i64` / `ratio: f64` / `name: string` (required `--count 3` or `--count=3`), `due: Option[string]` (optional), `port: i64 = 8080` (optional, with a default), `color: bool = true` (`--no-color` turns it off), `tag: [string]` (repeatable `--tag a --tag b`), `args: [string]` (positional; everything after `--`). `dry_run` is `--dry-run`. `let o: Options = cli.parse_or_exit(env.args())` (prints the error, exits 2; `--help` prints usage) or `cli.parse(args)?`. Subcommands: `cli.parse(args[1:])`. `env.args()` excludes the program name; `env.program()` is it.
- `http.get(url, params={"q": "x"}, headers={"Accept": "application/json"}, timeout=30.0)`; `http.post(url, body, params=..., headers=...)`; `http.post_json(url, value)` for any value. Default parameter values can be `[]` / `{}` (lists or maps of constants).
- `match f():` (matching a call result) gives arms owned, mutable bindings you can move (`Some(job): out.append(job)`); `match local:` borrows.
- JSON for any type: `json.encode(value, indent=0) -> string!string` and `let x: T = json.decode(text)?` convert structs (objects keyed by field name), lists, `{string: V}`/`{i64: V}` maps, `Option` (null or value; a missing key is `None`) and enums (`"Unit"` or `{"type": "Variant", fields...}`); errors give a path like `[0].tags[1]: ...`. Write JSON literals as raw strings `r"""{"a": 1}"""` (normal strings interpolate braces).
- Moving a list/map/struct field out of an owned local struct uses up the struct (`let tasks = store.tasks`); string fields are copied instead.
- `std/bigint`: `bigint.parse("123...")?`, `bigint.from_int(n)`; `+ - * // %`, `-x`, comparisons, `n.pow(e)`, `n.abs()`, `n.to_int()?`; prints its digits. Exact; `//` rounds down as in Python. Operators look at the left operand: `n * bigint.from_int(3)`.
- `std/datetime`: `datetime.date(y, m, d)?`, `datetime.today()`, `datetime.date_from_iso("2026-11-01")?`, `d.isoformat()`, `d.weekday()` (Monday 0), `d.add_days(n)`, `d.days_since(&other)`, `d.strftime("%Y-%m-%d")`; `datetime.now()` / `utcnow()` / `from_timestamp(t)` / `datetime_from_iso(text)?` give a `DateTime` with `hour`, `minute`, `second`, `microsecond`, `offset`, `timestamp()`, `isoformat()`, `add_seconds(s)`, `to_utc()`. `end - start` gives a `TimeDelta` (`days`, `seconds`, `microseconds`, `total_seconds()`); `datetime.timedelta(days=1, hours=2)` makes one; `t + delta`, `t - delta`, `3 * delta`, and `<`/`==` on times work (a date minus a delta subtracts its whole days, as in Python). Years go from 1 to 9999 as in Python: `date(0, 1, 1)` fails, ISO text takes ASCII digits only (`+123-01-01` and `T8:30` fail), and arithmetic past the range stops the program. Dates are plain values (copied) and immutable, as in Python: read `d.year`, but build a new value instead of assigning it, such as `d.replace(day=1)?` or `t.replace(hour=0, minute=0)?` (any of `year`, `month`, `day`, and for a `DateTime` also `hour`, `minute`, `second`, `microsecond`, `offset`; fails if the result doesn't exist). `println(d)` shows `2026-11-01`; a `DateTime` shows `2026-11-01 08:30:00+08:00`.
- Call results take indexes, slices, fields and methods: `line.split(",")[0]`, `s.upper()[:3]`, `user().name`; `xs[i].method()?` works.
- `std/hashlib`: `sha256`, `sha1`, `md5(&bytes) -> bytes`, `hmac_sha256(&key, &data) -> bytes`; call `.hex()` for text. `std/base64`: `b64encode(&bytes) -> string`, `b64decode(&text) -> bytes!string`, `urlsafe_b64encode`, `urlsafe_b64decode`.
- `std/zlib` (pure Zamak): `crc32(&bytes) -> i64`, `adler32(&bytes) -> i64`, `compress(&bytes, level=6) -> bytes!string`, `decompress(&bytes) -> bytes!string`, `deflate(&bytes, level=6)`, `inflate(&bytes)`, `gzip_compress(&bytes)`, `gzip_decompress(&bytes)`.
- `std/image` (pure Zamak RGBA8 `Image` with `width`, `height`, `pixels: bytes`, PNG & baseline JPEG): `image.new(w, h, r=0, g=0, b=0, a=255)?`, `image.from_rgba(w, h, pixels)?`, `image.load(&path)?`, `image.save(&img, &path, quality=85)?` / `img.save(&path, quality=85)?`, `image.decode(&bytes)?`, `image.encode_png(&img)?`, `image.decode_png(&bytes)?`, `image.encode_jpeg(&img, quality=85)?`, `image.decode_jpeg(&bytes)?`; methods `get_pixel(x, y)? -> (i64, i64, i64, i64)`, `set_pixel(x, y, r, g, b, a=255)?`, `fill(r, g, b, a=255)?`, `crop(x, y, w, h)?`, `resize(w, h)?`, `flip_horizontal()`, `flip_vertical()`.
- `std/csv` (pure Zamak, RFC 4180): `csv.parse(&text, delimiter=",") -> [[string]]!string`, `csv.parse_dicts(&text, delimiter=",") -> [{string: string}]!string`, `csv.format(&rows, delimiter=",") -> string!string`, `csv.format_dicts(&rows, &headers, delimiter=",") -> string!string`, `csv.read(&path, delimiter=",")`, `csv.read_dicts(&path, delimiter=",")`, `csv.write(&path, &rows, delimiter=",")`.

## Bytes

- `bytes` holds raw bytes, as in Python: `b"GIF\x89"` (ASCII characters and `\xNN` only), `s.encode()` (UTF-8), `b.decode() -> string!string`, `b.hex() -> string`. Indexing gives an `i64` from 0 to 255; `len`, slices, `push`, `extend`, `in` and `for b in data` work as on lists; writing a value outside 0 to 255 stops the program. `for x in &mut data` is not supported; assign `data[i] = v` instead. Parameters take `&bytes` or `&mut bytes`.
- `std/bytes`: `bytes.from_hex(&text) -> bytes!string` (pairs of hex digits, spaces allowed between pairs), `bytes.zeros(n) -> bytes`.

## Calling C

- `extern fn name(x: i64, s: &string) -> f64` declares a C function; there is no body. Parameters are `i64`, `f64`, `bool`, `&string`, `&bytes`/`&mut bytes` (C gets a pointer; pass the length separately) or a C handle; results are nothing, `i64`, `f64`, `bool`, `string` or `Option[Handle]`.
- `extern type Db: "sqlite3", close = sqlite3_close` declares a C handle. It has one owner, moves like a string, can be borrowed as `&Db`, and is closed exactly once when it goes out of scope; it cannot be copied or constructed in Zamak. A C function returning a handle is declared `-> Option[Db]` (NULL is `None`); an output parameter `sqlite3 **` is `&mut Option[Db]`. Use the handle through `match`: `match open(path): Some(db): ...`.
- `zam.toml` `[app]` (Windows only; other systems print a NOTE and ignore it): `console = false` builds a program with no console window, and `icon = "assets/app.ico"` sets its icon (a `.ico` file; other formats are an error). The command line takes `zam build --noconsole --icon app.ico`. Without a console, `println` does nothing.
- `zam.toml` `[native]`: `sources` (C files), `include` (folders), `headers` (such as `["sqlite3.h"]`: Zamak then calls through the library's own prototypes), `libraries`, `library_paths`.

## Ownership and borrowing

- Assigning, storing or passing a list, map or struct moves it; using it afterwards is an error (write `copy(x)` where you store it). Strings stay usable, as in Python, and so do tuples, enums and `Option` values made of strings and numbers: `names.append(s)` and `User(s)` leave `s` alone. `i64`, `f64` and `bool` are copied, and so are structs whose fields are all numbers, bools, function values or other such types (`let b = a` with `a: Point(x: f64, y: f64)` leaves `a` usable; reading `s.p` copies such a field out).
- Parameters typed `&string`, `&[T]`, `&{K: V}`, `&Point` borrow read-only, and a variable, field or element is borrowed automatically: `show(name)`, `show(p.name)`, `show(xs[i])` (writing `&name` also works). Parameters typed `&mut string`, `&mut [T]`, `&mut {K: V}`, `&mut Point` borrow mutably and need an explicit `&mut x` at the call site (the owner must be `let mut`). Borrows cannot be stored in struct fields or returned. A read-only borrow can be kept in a local without a type annotation: `let entry = &entries[i]`, `let name = &p.name`; until the end of that block the borrowed value cannot be replaced, resized or moved (its numbers and fields can change). Numbers and bools are copied instead: `let n = xs[i]`.
- A `&string` parameter also accepts a string literal or an f-string directly: `string.find(&s, ",")`.
- Inside a function, a parameter that is already a borrow is passed on without `&`: `fn f(s: &string): g(s)`.

## Functions

```
fn add(a: i64, b: i64) -> i64:
    a + b

fn double(n: i64) -> i64: n * 2
```

The last expression of the function body (or of the final `if`/`elif`/`else` branches) is the return value; `return expr` also works. Function names start with a lowercase letter. Only `pub fn` is visible from other modules (single-file programs do not need `pub`).

Parameters may have defaults and calls may name arguments, as in Python: `fn connect(host: &string, port: i64 = 80, timeout: f64 = 5.0)`, called as `connect("a")`, `connect("a", 8080)` or `connect("a", timeout=1.5)`. A default is a constant: a literal, a `const`, an operation on them, `None`, an enum value, or a list, map, set or tuple of these; every parameter after a defaulted one needs a default; positional arguments come before `name=value`. Methods take keyword arguments too (`p.moved(dy=5)`), and structs can be built as `Point(x=1, y=2)`. There are no `*args` or `**kwargs`.

Parameters and loop variables can be assigned, as in Python: `s = s.strip()`, `if n is None: n = 10`, `n -= 1`, `for line in lines: line = line.strip()`. The caller's value and the list don't change (a `&mut` parameter does change the caller's). A borrowed list, map or struct (`xs: &[i64]`) takes a new value only in a statement directly in the function body: `xs = sorted(xs)`, `path = path + [x]`. Inside `if` or a loop, or with `+=`, use another name: `let mut ys = copy(xs)`.

## Generic functions

```
fn largest[T](items: &[T]) -> T:
    let mut best = items[0]
    for item in items:
        if item > best: best = item
    best
```

Type parameters are uppercase names in brackets after the function name. Calls infer types from the arguments by default (`largest(numbers)`); when a type parameter appears only in the return type or when you want the type explicit, either annotate the receiving variable (`let b: Box[i64] = empty()`) or pass explicit call-site type arguments in brackets before the call arguments: `json.decode[User](text)?`, `cli.parse[Options](args)?`, `obj.map[string](f)`. The body is checked for each concrete type used.

## Generic types and Option

```
struct Stack[T]:
    items: [T]

    fn push(&mut self, item: T):
        self.items.push(item)

fn find(names: &[string], wanted: &string) -> i64 | None:
    for i, name in enumerate(names):
        if name == wanted: return i          # same as return Option.Some(i)
    Option.None

fn main():
    let mut s: Stack[string] = Stack(items: [])
    s.push("a")
    match find(s.items, "a"):
        Some(i): println(f"at {i}")
        None: println("missing")
```

`struct Name[T]` and `enum Name[T]` take type parameters; write the type as `Stack[string]` or `Option[i64]`. A constructor infers the type arguments from its values; when it cannot (`Option.None`, `Stack(items: [])`), annotate the variable or rely on the parameter or return type. `Option[T]` is built in, with variants `Some(value)` and `None`, plus helper methods `is_some() -> bool`, `is_none() -> bool`, `unwrap() -> T` (consumes `Option[T]` and stops on `None`), and `unwrap_or(fallback: T) -> T` (consumes `Option[T]`). As with Python's `Optional`, a `T` value is accepted wherever `Option[T]` is expected and becomes `Option.Some(value)`: arguments (`f(due="today")` for `due: Option[string] = Option.None`), struct fields, `let x: Option[i64] = 5`, return values, assignment, list and dict elements. Borrows (`&string`, `&[i64]`) are not wrapped.

## Function values

```
fn double(n: i64) -> i64: n * 2

fn count_if(xs: &[string], keep: fn(&string) -> bool) -> i64:
    let mut n = 0
    for x in xs:
        if keep(x): n += 1
    n

fn main():
    let words: [string] = ["apple", "kiwi"]
    let min_len = 5
    println(count_if(words, fn(w): len(w) >= min_len))
    let f = double
    println(f(21))
```

A function type is `fn(T1, T2) -> R` (no `-> R` means no result). Pass a named function by name (`double`, `util.double`) or write an anonymous fn `fn(x: i64) -> i64: x * 2`; its body is one expression (or one `println(...)`) on the same line, and parameter types may be omitted when the expected function type is known. For longer code, declare `fn name(x: i64) -> i64:` with an indented body inside the function. Anonymous and nested fns can read the enclosing function's variables and change those declared with `let mut`; such a closure can be called, bound with `let`, and passed as an argument, but not stored in a struct or list or returned. A function-typed parameter can only be called or passed on. Functions without captures can be stored in variables, struct fields, lists (`[fn(i64) -> i64]`) and maps, and returned. A generic function can be passed where the function type is known: `apply(identity, 7)`. Call a list element directly: `steps[0](x)`. A function type can fail: `fn(&string) -> i64!string` or `fn(&string) -> !string`; calling through it needs `?` or `catch`, and a one-line fn may use `?` or `fail` when its expected type has `!E`. A struct field of function type is called like a method: `button.on_click(1)`.

## Assertions and tests

`assert cond` or `assert cond, "message"` stops the program with exit status 1 when `cond` is false. `zam test` runs every function named `test_...` (no parameters, no result, may be `-> !string`) in its own process and reports each one.

## Control flow

```
if n < 0:
    println("negative")
elif n == 0:
    println("zero")
else:
    println("positive")
```

- Conditions follow Python: `0`, `0.0`, `""` and empty lists, maps and sets are false; a struct uses `__bool__` or `__len__`. `name or "guest"` and `xs and ys` give one of the two values (same type on both sides); `bool(x)` gives a `bool`. An `Option` is false when it's `None` or holds a false value. A tuple or a plain struct in a condition is an error. A single `=` in a condition is an error. There is no `else if`; write `elif`.
- Comparisons chain: `0 <= i < len(xs)`; the middle value is evaluated once. `x in range(a, b, step)` works on an `i64` and builds no list.
- Evaluation order is Python's: left to right, the right side of `=` before the index on the left (`xs[len(xs) - 1] = xs.pop()`), named arguments as written, and `print` works out all its values before it writes. Arguments may use the value the call changes: `stack.push(stack.pop() + stack.pop())`.
- To choose a value, write `let v = a if c else b` (as in Python) or `let v = if c: a elif d: b else: e`; it needs `else`, and each branch is a single expression.
- `while cond:`, `break`, `continue`. An `else:` after a `for` or `while` loop runs if there was no `break`, as in Python.
- `for i in range(n):`, `range(a, b)`, `range(a, b, step)` and `a..b` iterate integers up to but not including the end. `for x in xs:` is the same as `for x in &xs:` (it borrows, it does not move).
- Python's loop helpers work: `enumerate(xs)`, `enumerate(xs, 1)`, `zip(xs, ys)`, `reversed(xs)`, `d.items()`, `for a, b in pairs:` and `for i, (a, b) in enumerate(pairs):`. They, `sorted`, `min`, `max`, `sum`, `", ".join` and `xs.extend` take lists, strings (characters), sets, dicts (keys) and ranges. `map(f, xs)` and `filter(f, xs)` work too; `f` is a `fn`, a built-in (`len`, `str`) or `str.strip`. All of these give one value at a time: write `list(map(f, xs))` to store them, and `[int(s)? for s in parts]` when `f` can fail. `for i, x in xs:` over a list is an error: write `enumerate(xs)`. `for k in map:` iterates keys in insertion order; for values too, write `for k, v in map.items():` (`for k, v in map:` is an error).
- Comprehensions: `[f(x) for x in xs if x > 0]`, `{k: v for ...}`, `{x for ...}`, several `for`/`if`, and generator arguments: `sum(x * x for x in xs)`, `any(...)`, `all(...)`, `", ".join(...)`. `list(...)`, `set(...)`, `dict(zip(ks, vs))` store what a loop would give. `?` inside one leaves the function. String elements/keys are read-only borrows.
- Inside a loop you may assign to elements of the list or dict it walks, as in Python: `for i, x in enumerate(xs): xs[i] = x * 2`, `for k in d: d[k] += 1`, `grid[r][c] = "."`, `xs[i].count += 1`. Adding or removing elements or keys there is an error (ZM421): walk a copy, `for k in list(d): d.remove(k)`. `for x in &mut list:` and `for k, v in &mut map:` also change elements in place: `x = x * 2` writes the element.

## Errors

- A function that can fail declares `-> T!string` (returns T or an error message) or `-> !string` (only fails).
- `fail "message"` returns an error. Interpolation works: `fail f"bad line {n}"`.
- `call()?` returns the error to the caller (the current function must also be declared `!string`).
- `None` is short for `Option.None`, and an `Option` prints as the value inside or `None`: `return None`, `let mut best: i64 | None = None`, `x is None`, `x is not None`. After such a test, a variable or field is the value inside, as in Python: `if v is None: return 0`, then `v + 1`; `if best is None or x > best: best = x`. Without a test, `v + 1` is an error (`v may be None here`). `d.get(k) or "none"` and `d.get(k) == 5` work.
- `call() catch e: value` uses `value` when the call fails, as in `let port = int(text) catch e: 8080` or `let home = env.var("HOME") catch e: "unknown"`; the value must be a single expression on the same line.
- `call() catch e:` followed by an indented block handles the error in place; `e` is the error value. When the call's value is used (`let v = f() catch e:`), the block must end every path with `return` or `fail` (or `break`/`continue` inside a loop). When the call has no value or stands alone as a statement, the program continues after the block.
- The error type can also be a struct or an enum: `fn parse(t: &string) -> i64!ParseError`, `fail ParseError.Empty`, and `match e:` inside `catch`. `?` only passes an error to a function with the same error type; convert others in a `catch` block.

```
let value = string.parse_i64(&text) catch e:
    fail f"invalid number: {text}"
```

## Structs

```
struct Point:
    x: i64
    y: i64

let p = Point(1, 2)
```

Fields are declared one per line. Build a value as with a Python dataclass, with a value for every field: `Point(1, 2)`, `Point(1, y=2)`, or `Point(x=1, y=2)` (`Point(x: 1, y: 2)` also works). Fields take defaults: `port: i64 = 8080`, `tags: [string] = []` (a new list each time), `level: Level = Level.Info`; `json.decode` uses them for missing keys. Read and assign fields with `p.x`.

Methods go inside the struct or enum block, after the fields or variants. The first parameter is `&self` (read), `&mut self` (modify) or `self` (consume); the receiver is borrowed automatically, so call `p.norm()` or `p.scale(2.0)`. A function without `self` is called on the type, such as `Point.new(1, 2)`. Mark methods `pub fn` to call them from other modules; double-underscore methods such as `__lt__` and `__str__` need no `pub`.

```
struct Point:
    x: i64
    y: i64

    fn new(x: i64, y: i64) -> Point: Point(x: x, y: y)

    fn sum(&self) -> i64: self.x + self.y

    fn shift(&mut self, d: i64):
        self.x += d
```

Operators call Python's method names on the left operand: `a + b` is `a.__add__(b)` (also `__sub__`, `__mul__`, `__truediv__`, `__floordiv__`, `__mod__`, `__lt__`, `__le__`, `__gt__`, `__ge__`, `__eq__` for `==` with `!=` its opposite, and `__neg__` for `-x`). When the left operand has no method that takes the right one, Python's reflected method on the right runs: `2.0 * v` is `v.__rmul__(2.0)` (also `__radd__`, `__rsub__`, `__rtruediv__`, `__rfloordiv__`, `__rmod__`; `0.5 < v` is `v.__gt__(0.5)`). An operator method can be defined several times with different operand types (`fn __mul__(&self, k: f64)` and `fn __mul__(&self, other: &Vec2)`); the operator picks the one that matches. Without `__eq__`, `==` compares field by field. `fn __str__(&self) -> string` decides what `println(x)`, `str(x)`, and `f"{x}"` show. `len(x)` calls `__len__`, `v in x` calls `__contains__`, and a condition calls `__bool__`. Any other double-underscore name, such as `__iter__`, `__repr__`, or `__init__`, is an error.

## Interfaces

```
interface Shape:
    fn area(&self) -> f64
    fn name(&self) -> string
```

Any struct or enum with these methods (same parameters and results) satisfies `Shape`; there is no `impl` declaration. Use an interface as a type for values of different types: `let shapes: [Shape] = [Circle(r=1.0), Square(side=2.0)]`, `fn biggest(shapes: &[Shape])`, struct fields and return types; calls dispatch to each value's own method, and `&mut self` methods work through it. Or use it as a bound: `fn total[T: Shape](items: &[T]) -> f64` (one copy per type; a missing method is a compile error). Interface methods take `&self` or `&mut self` and have no body. Interface values cannot be copied (borrow them) or built directly (`Shape()` is an error).

## Tuples

- Type `(i64, string)`, value `(3, "three")`, items `t[0]`, `t[-1]` (or `t.0`). The index is a plain number, because items can have different types; a tuple can't be sliced or changed. `x in (1, 2)` and `for x in (1, 2):` work. A function returns several values as a tuple: `fn divmod(a: i64, b: i64) -> (i64, i64): (a // b, a % b)`.
- `let q, r = divmod(17, 5)` unpacks a tuple (`_` skips an item). Tuples can be stored in lists (`[(string, i64)]`) and printed. Tuples of the same type, and lists, compare with `==`, `<`, `<=`, `>`, `>=` item by item, as in Python (`(1, "b") < (1, "c")`), so a list of tuples takes `sorted(xs)`, `xs.sort()`, `min(xs)`, `max(xs)` without a key; each item needs an order (numbers, `bool`, `string`, tuples, lists, or structs with `__lt__`).

## Enums and match

```
enum Shape:
    Circle(r: f64)
    Rect(w: f64, h: f64)
    Empty

let s = Shape.Circle(2.0)
let area = match s:
    Circle(r): 3.14 * r * r
    Rect(w, h): w * h
    Empty: 0.0
```

- One variant per line; variant names start with an uppercase letter. Build values with positional arguments: `Shape.Rect(1.0, 2.0)`, `Shape.Empty`.
- `match` arms are `Variant(a, b): ...` (bind data by position, `_` skips one) or `_: ...` as the last arm, one arm per line. Arms must cover every variant or end with `_`.
- As a statement, an arm is one statement on the same line or an indented block; as a value (`let x = match ...`), each arm is one expression.
- `match` borrows the value: numbers and booleans are copied into the bindings, strings and structs are read-only borrows. Enums compare with `==` (same variant and equal data); use `match` to read the data.
- Enums that hold a list, map or struct move like structs; other enums stay usable. They can be stored in lists, maps and struct fields, or borrowed as `&Shape`.
- `match` also branches on literal values: integers, characters (`ord("a")`), strings and booleans, with `|` for alternatives: `1 | 2: "small"`, `"quit": return`, `_: ...`. A statement match may omit `_`; a match expression needs `_` (or both `true` and `false`).

## Lists `[T]`

`T` is `i64`, `f64`, `bool`, `string`, a struct, an enum, or another list or map: `[[i64]]`, `[{string: i64}]`, `{string: [string]}`.

- Nested elements: indexes and fields chain to any depth, for reading and writing: `grid[i][j]`, `cube[i][j][k] += 1`, `boxes[i].items[j].tags[k]`, `d["a"]["b"].append(x)`, `load().items[0].name` (string elements are read as copies). `grid[i].push(x)` and `m[k].len()` call methods on an inner container, `len(grid[i])`, `sum(grid[i])`, `sorted(grid[i])` and `x in grid[i]` read it in place, `for row in &grid:` gives `&[i64]`, and `&grid[i]` borrows a row. `let row = grid[i]` (also a struct element, `p.items`, or a borrowed parameter) borrows it for the rest of the block without a copy; `let mut row = copy(grid[i])` makes your own.

- `let mut xs: [i64] = []` (an empty list needs a type annotation), `let xs: [string] = ["a", "b"]`. Without an annotation, a list literal takes its first item's type, as in Python: `let nums = [1, 2]` is `[i64]` and `let names = ["a", "b"]` is `[string]`. A fixed-size array needs its length in the type: `let a: [i64; 3] = [0, 0, 0]`.
- `xs.len()` (or `len(xs)`), `xs.push(v)`, `xs.pop()` / `xs.pop(i)` (removes and returns the last element / element `i`, like Python), `xs.insert(i, v)` (clamps `i` like Python), `xs.remove(x)` (removes the first element equal to `x`, like Python; an error if absent), `xs.swap(i, j)`, `xs.reverse()`, `xs.clear()`, `del xs[i]`, `del xs[a:b]`, `xs.extend(ys)` or `xs += ys` (adds all of `ys` at the end; `ys` stays usable when its elements are numbers, strings or tuples of them, else it moves: write `xs += copy(ys)` to keep it), `xs.copy()` (an independent copy; `m.copy()` and `s.copy()` for dicts and sets too).
- Any list whose elements compare: `xs.sort()` (ascending, stable, in place), `xs.sorted()` or `sorted(xs)` (a sorted copy), `xs.contains(v)` or `v in xs`, `xs.index(v)` (stops the program when absent, like Python), `xs.index_of(v)` (-1 when absent), `xs.count(v)`, `xs.min()`/`min(xs)` and `xs.max()`/`max(xs)` (stop the program on an empty list). Searching uses `==` and sorting uses `<`, so elements can be numbers, strings, tuples, lists (`(r, c) not in seen`, `sorted([[2], [1, 5]])`) or structs, whose own `__eq__` and `__lt__` count. For `i64` and `f64` elements: `xs.sum()` or `sum(xs)`.
- `xs + ys` joins into a new list and `[0] * n` repeats, as in Python. A 2D grid is `[[0] * w for _ in range(h)]`; `[[0] * w] * h` is an error, because in Python every row would be the same list.
- `*` unpacks in `print(*xs, sep=", ")`, `[*xs, y]` and `{*xs, y}`, and `**` in `{**a, "k": v}`. Not in other calls (`f(*xs)`), in `zip(*rows)` (write `[[row[i] for row in rows] for i in range(len(rows[0]))]`) or in `a, *rest = xs` (write `xs[0]` and `xs[1:]`).
- Indexes and slices follow Python: `xs[-1]` is the last element; `xs[a:b]`, `xs[:b]`, `xs[a:]`, `xs[a:b:step]`, `xs[::-1]` copy a part, with negative bounds counted from the end and out-of-range bounds clamped. They work on elements and literals too: `grid[0][1:]`, `["no", "yes"][n]`. A slice can't be assigned.
- Any list, structs included, takes `key=` and `reverse=` as in Python: `sorted(people, key=fn(p): p.age, reverse=True)` (a new list), `people.sort(key=fn(p): p.name)` (in place), `max(people, key=fn(p): p.age)` and `min(...)` (a copy of the first best element; an empty list stops the program, so write `max(xs, default=0)`, or `default=None` for an `Option`). `key=len`, `key=str.lower` and `key=counts.get` work. The key runs once per element and returns `i64`, `f64`, `bool` (`false < true`), `string`, a tuple or list of these, or a struct with `__lt__`; sorting stays stable with `reverse=True`. Sort by several things with a tuple key: `people.sort(key=fn(p): (-p.age, p.name))` (age descending, then name). A list of structs needs `__lt__` for `xs.sort()` without a key.
- Any list: `xs.sort_by(fn(a, b): a.age < b.age)` sorts in place (stable); the fn returns true when `a` goes before `b`. Use it when no key fits.
- `xs[i]` reads an element and `xs[i] = v` writes. Reading a string element gives a copy (`let w = words[i]`), and `words[i]` can be passed to a `&string` parameter or used with a method, `int()`, `len()` or `in` directly. For a string `s`, `s[i]` is its `i`th character as a one-character string and works the same way: `s[i].upper()`, `int(s[i])`.
- Struct elements: read and write fields with `xs[i].field` (also `+=`), pass `&xs[i]` / `&mut xs[i]` to `&Point` / `&mut Point` parameters, pass `&xs[i].name` to a `&string` parameter, call `xs[i].tags.push(v)`. `for p in &xs` gives a read-only `&Point`. Structs move on assignment: `let p = xs[i]` is an error; write `copy(&xs[i])` for an independent copy, `xs.pop()` to take the last one out, `xs.swap(i, j)` to reorder, and `xs[i] = Point(...)` to replace.
- Methods can be called on variables, fields and call results: `parts.len()`, `string.split(&s, ",").len()`, `xs.slice(0, 2).len()`.

## Sets `{K}`

`{1, 2, 3}` is a set; its type is `{i64}`, `{string}`, or `{(i64, i64)}`: anything that can be a map key (an empty set needs an annotation: `let s: {i64} = {}`). Same methods and operators as Python: `s.add(x)`, `s.discard(x)`, `s.remove(x)` (stops if `x` is missing), `s.update(xs)`, `s.pop()`, `s.clear()`, `x in s`, `len(s)`, `for x in s`, `a | b`, `a & b`, `a - b`, `a ^ b`, `a <= b`, `|=`, `union`, `intersection`, `difference`, `symmetric_difference`, `issubset`, `issuperset`, `isdisjoint` (methods also take lists and strings), `sorted(s)` (a sorted list), `d.keys() & e.keys()`. Sets have no indexes and no order; they print as `{1, 2}` and `set()`.

## Maps `{K: V}`

`K` is `i64`, `f64`, `bool`, `string`, or a tuple of them (not a list or a struct); `V` is `i64`, `f64`, `bool`, `string`, a struct, an enum, a list, a set or a map.

- `let mut m: {string: i64} = {}` (an empty map needs a type annotation), `let m = {"a": 1, "b": 2}`.
- `m[k]` reads (stops the program if the key is missing); `m[k] = v` inserts or replaces.
- Looking up a key only borrows it: `m[name]`, `m["literal"]`, `(name, day) in seen`, and `m[(name, day)] = 1` leave `name` usable.
- Tuple keys, as in Python: `let mut grid: {(i64, i64): string} = {}`, `grid[(r, c)]` or `grid[r, c]`, `grid.get((r, c), ".")`, `(r, c) in grid`, `seen.add((r, c))`, `for r, c in seen:`, `for (r, c), v in grid.items():`.
- `len(m)`, `k in m`, `m.get(k, default)`, `m.get(k)` (an `Option`; only for numbers, booleans and strings), `m.pop(k)`, `m.pop(k, default)`, `m.popitem()`, `m.setdefault(k, v)`, `m.update(other)`, `a | b`, `a |= b`, `del m[k]`, `m.remove(k)` (returns `bool`), `m.keys()`, `m.values()`, `m.items()` (insertion order), `m.copy()`, `m.clear()`, `dict.fromkeys(keys, 0)`.
- Group values: `groups.setdefault(key, []).append(x)`. Read a group: `for x in groups.get(key, []):`, `let xs = groups.get(key, [])` (borrows the list inside the map; write `copy(groups.get(key, []))` to change or store it). `groups.get(key, []).append(x)` is an error: use `setdefault`.
- Counting idiom: `counts[word] = counts.get(word, 0) + 1`.

## Standard library

Standard modules need no import: write `json.loads(text)?` or `math.pi` directly. (`import json` is accepted; `use geometry` imports your own `geometry.zm`.) `print(x)` is Python's `print`: several values are separated by spaces (`print("total:", n)`) or by `sep=", "`, `end=""` replaces the newline, and `flush=True` writes the text out right away. `println(x)` is the same but always ends the line (no `end=`). A call result can be passed to a read-only borrow parameter directly: `string.parse_i64(string.trim(&line))`. `for` can loop over a call result: `for name in fs.list(dir)?:`.

- `std/io`: `io.print(&text)` (no newline), `io.flush()` (write out buffered standard output), `io.eprintln(&text)` (standard error), `io.read_line(&mut line) -> bool!string` reads the next line into `line` without its trailing `\n` or `\r\n` and returns `false` at end of input (typical loop: `let mut line = ""` then `while io.read_line(&mut line)?:`); `io.read_all() -> string!string`.
- `std/env`: `env.args() -> [string]` (program arguments, without the program name), `env.arg(i) -> string!string`, `env.arg_count() -> i64`, `env.var(&name) -> string!string` (an environment variable), `env.exit(code)` (ends the program with status 0 to 255; a `catch` block may end with it instead of `return`).
- Built-in functions, as in Python: `len(x)` (characters in a string, items in a list, map or set), `str(x)` (same as `f"{x}"`), `int(x)` (truncates an `f64`; parses a string and can fail, so write `int(s)?` or catch it; as in Python, whitespace around the number and single `_` between digits are allowed: `int(" 1_000\n")` is 1000), `float(x)` (converts an `i64`; parses a string the same way and can fail), `abs(x)`, `round(x)` (an `i64`, halves go to even), `round(x, 2)`, `divmod(a, b)`, `pow(a, b)`, `pow(a, b, m)`, `hex(n)`, `oct(n)`, `bin(n)`, `int(text, 16)?`, `min(a, b, ...)`, `max(a, b, ...)` (all of the same type), `min(xs)`, `max(xs)`, `sum(xs)`, `sum(xs, start)`, `sum(x > 1 for x in xs)` (counts), `sorted(xs)` (`min`, `max` and `sorted` also take `key=`, and `sorted` takes `reverse=`), `ord(ch)` / `chr(n)` (code point of a one-character string and back; `ord('a')` is 97; anything else stops the program), `input(prompt)` (shows the prompt without a newline and returns the next line of input without its line ending; at the end of input the program stops, so loop with `io.read_line` to read everything).
- `std/fs`: `fs.read(&path) -> string!string`, `fs.write(&path, &text) -> !string`, `fs.append(&path, &text) -> !string`, `fs.exists(&path) -> bool`, `fs.is_file`, `fs.is_dir`, `fs.size(&path) -> i64!string`, `fs.list(&dir) -> [string]!string` (sorted names), `fs.mkdir(&path) -> !string` (creates parents), `fs.remove(&path) -> !string` (file or empty directory), `fs.rename(&from, &to) -> !string`, `fs.open_folder(&path) -> !string` (opens an existing folder in the system file manager; never creates it), `fs.read_bytes(&path) -> bytes!string`, `fs.write_bytes(&path, &data) -> !string`, `fs.append_bytes(&path, &data) -> !string`.
- `std/path` (text only): `path.join(&a, &b) -> string`, `path.parent`, `path.name`, `path.stem`, `path.suffix` (`.txt`, or empty).
- `std/math` is Python's `math`, with the same names, arguments, and results: `sqrt`, `cbrt`, `pow(x, y)`, `exp`, `log(x)`, `log(x, base)`, `log2`, `log10`, `sin`, `cos`, `tan`, `asin`, `acos`, `atan`, `atan2(y, x)`, `sinh`, `cosh`, `tanh`, `degrees`, `radians`, `hypot(x, y, ...)`, `dist(p, q)` (tuples or lists), `fsum(xs)`, `prod(xs, start=1)`, `gcd(a, b, ...)`, `lcm(a, b, ...)`, `factorial(n)`, `comb(n, k)`, `perm(n, k)`, `isqrt(n)`, `isclose(a, b, rel_tol=1e-9, abs_tol=0.0)`, `isnan(x)`, `isinf(x)`, `isfinite(x)`, `fabs`, `fmod`, `copysign`. `math.floor(x)`, `math.ceil(x)`, and `math.trunc(x)` return an `i64`, so `xs[math.floor(x)]` works. Constants: `math.pi`, `math.e`, `math.tau`, `math.inf`, `math.nan`. A call without a result, such as `math.sqrt(-1)` or `math.log(0)`, stops the program, where Python raises an error. `math.round(x)` (half away from zero), `math.abs`, `math.min(a, b)`, and `math.max(a, b)` are Zamak's own and return `f64`. Not there: `modf`, `frexp`, `gamma`, `lgamma`.
- `std/fmt`: `fmt.fixed(x, digits) -> string` (0 to 30 digits).
- `std/time`: `time.time() -> f64` (seconds since 1970), `time.monotonic() -> f64` (for measuring durations), `time.sleep(seconds: f64)`, `time.iso_utc(t) -> string` (`1970-01-01T00:00:00Z`), `time.iso_local(t) -> string`.
- `std/random`: `random.randint(a, b) -> i64` (both ends included), `random.randrange(a, b) -> i64` (b excluded), `random.random() -> f64` in [0, 1), `random.uniform(a, b) -> f64`, `random.seed(n)`.
- `std/string` (positions count characters, as in Python; the `byte_*` functions use UTF-8 byte offsets):
  - `len(&s) -> i64` (characters), `byte_len(&s) -> i64`, `char_at(&s, i) -> string` (same as `s[i]`), `byte_at(&s, i) -> i64` (the byte value)
  - `equal(&a, &b) -> bool`, `starts_with(&s, &p) -> bool`, `ends_with(&s, &p) -> bool`, `contains(&s, &p) -> bool`
  - `find(&s, &needle) -> i64` and `find_from(&s, &needle, start) -> i64` (-1 when absent); `index(&s, &needle) -> i64` (`s.index(sub)`; stops the program when absent, like Python); `byte_find`, `byte_find_from` return byte offsets
  - `slice(&s, start, end) -> string` (same as `s[start:end]`), `byte_slice(&s, start, end) -> string` (byte offsets; stops the program inside a multi-byte character), `trim(&s) -> string`, `lower(&s) -> string`, `upper(&s) -> string`, `replace(&s, &from, &to) -> string`, `copy(&s) -> string`
  - `parse_i64(&s) -> i64!string` (same as `int(s)`: decimal, optional sign, surrounding whitespace and single `_` between digits allowed), `parse_f64(&s) -> f64!string` (same as `float(s)`: decimal with optional fraction and exponent, or `inf`/`nan`; no hex)
  - `split(&s, &sep) -> [string]` (keeps empty fields), `words(&s) -> [string]` (splits on whitespace; `s.split()` is the same), `lines(&s) -> [string]` (drops `\r`; no empty item after a final newline), `join(&list, &sep) -> string`
  - `chars(&s) -> [string]` (one string per character), `codepoints(&s) -> [i64]`, `from_code(n) -> string`, `bytes(&s) -> [i64]`, `from_bytes(&list) -> string!string`
  - `repeat(&s, n) -> string`, `count(&s, &sub) -> i64`, `pad_left(&s, width) -> string` and `pad_right(&s, width) -> string` (pad with spaces to `width` characters)

## Example

```
fn main() -> !string:
    let text = io.read_all()?
    let mut counts: {string: i64} = {}

    for word in text.split():
        counts[word] = counts.get(word, 0) + 1

    for word, n in counts.items():
        print(f"{word}: {n}")
```
