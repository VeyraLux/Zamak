# Modules and packages

As a program grows, split it into modules. Each `.zm` file is a module, and a module chooses what other modules can use. Packages let you share modules between projects.

## Split a project into modules

In a project, the files in `src/` are modules named after the file. This project has two:

```zamak,project=shapes,file=src/geometry.zm
pub struct Rect:
    w: f64
    h: f64

    pub fn area(&self) -> f64:
        self.w * self.h

pub fn square(side: f64) -> Rect:
    Rect(w: side, h: side)

pub const UNIT = 1.0

fn helper() -> f64: 0.0
```

```zamak,project=shapes,file=src/main.zm
use geometry

fn main():
    let r = geometry.square(3)
    println(r.area())
    let big = geometry.Rect(w: 4, h: 2.5)
    println(big.area())
    println(geometry.UNIT)
```

```text
9.0
10.0
1.0
```

- `use geometry` imports the module in `src/geometry.zm`.
- Use an imported item by its module name and a dot: `geometry.square(3)`, `geometry.Rect(...)`, `geometry.UNIT`.
- Only items marked `pub` are visible outside their module. `helper` isn't, so `main.zm` can't call it, and you can change it freely without breaking other modules.

Modules can live in subfolders. `src/net/http.zm` is imported as `use net/http` and used as `http.get(...)`.

## Private fields

A field whose name starts with `_` is private to the module that defines the struct. Python treats a leading `_` as a hint; Zamak enforces it:

```zamak,project=bank,file=src/account.zm
pub struct Account:
    owner: string
    _cents: i64

    pub fn deposit(&mut self, cents: i64):
        if cents > 0:
            self._cents += cents

    pub fn balance(&self) -> i64:
        self._cents

pub fn open(owner: string) -> Account:
    Account(owner: owner, _cents: 0)
```

```zamak,project=bank,file=src/main.zm
use account

fn main():
    let mut a = account.open("ada")
    a.deposit(250)
    a.deposit(-1000)
    println(f"{a.owner} has {a.balance()} cents")
```

```text
ada has 250 cents
```

Outside `account.zm`, you can't read or write `_cents`, and you can't build an `Account` with a struct literal, so its methods decide every value `_cents` can hold. The other fields of such a struct are read-only outside its module, as Python's `date` is immutable:

```text
a._cents = 1000000   # error[ZM205]: Account._cents is private to account
a.owner = "bob"      # error[ZM205]: Account.owner is read-only outside account; use account.open(...)
```

Reading `a.owner`, comparing with `==`, copying, printing, calling methods, and replacing the whole value work as usual. The standard library uses this rule too: `datetime.Date`, `bigint.BigInt`, `re.Match`, and the `ui` widgets can only come from their module's functions.

`json.encode`, `json.decode`, and `cli.parse` read and fill private fields of the structs in your own project, so a MongoDB document's `_id` works. For a struct with private fields from the standard library or a package, they're errors, the same as a literal. As in Python, where `json.dumps(date)` raises `TypeError`, store plain values instead, such as `d.isoformat()`.

## The standard library

The modules of the standard library are ready to use. You don't import them:

```zamak
fn main():
    println(fmt.fixed(math.pi, 3))
```

```text
3.142
```

Python's `import math` is also accepted and changes nothing. If you give one of your own modules, variables, or parameters the name of a standard module, such as `path`, the name means yours. When you need both in one file, write `use std/path`; then `path.join(...)` calls the standard module.

[Standard library tour](standard-library.md) lists the modules, and the functions that need no module name, such as `println`, `len`, and `sorted`.

## Why modules make builds fast

`zam` compiles each module separately and caches the result by its content. When you change one module, only that module and the modules that depend on its public items are rebuilt. A one-line change in a large project rebuilds in about a second.

## Use a package

A package is a project that other projects can depend on. Find packages in the [package index](https://github.com/VeyraLux/zamak-index):

```sh
zam search json
```

Add one to your project:

```sh
zam add mathx
```

`zam add` writes the dependency to `zam.toml`:

```toml
[dependencies]
mathx = "^1.4.0"
```

Then import its modules like your own: `use mathx` or `use mathx/geo`.

Version requirements work like Cargo's: `^1.2` accepts any compatible 1.x version, `~1.2` accepts 1.2.x, and `=1.2.3` pins one version. `zam` picks the highest version that every package accepts and records the choice in `zam.lock`, so every build uses the same code, even offline.

You can also depend on a Git repository or a local folder:

```sh
zam add mathx https://github.com/you/mathx v1.0
zam add util ../util
```

To remove a dependency, run `zam remove mathx`. To move to the newest allowed versions, run `zam update`.

## Publish a package

To share your own library:

1. Give `zam.toml` a `version` and a `description`. A library has no `entry`.
2. Commit, tag the commit `v<version>`, such as `v1.0.0`, and push the tag.
3. Run `zam publish`.

`zam publish` checks the project, makes sure the tag matches the version, and prints the index entry to submit to the package index.

## Summary

- Each file is a module. `use name` imports it, and only `pub` items are visible outside. Methods with Python's double-underscore names, such as `__lt__` and `__str__`, need no `pub`: as in Python, they belong to the operators and built-ins that call them.
- A field that starts with `_` is private to its module. A struct with one is built and changed only inside that module.
- Standard modules, such as `math` and `json`, need no `use`.
- `zam add`, `zam remove`, and `zam update` manage dependencies in `zam.toml`, and `zam.lock` pins them.
- `zam publish` shares a library through the package index.
