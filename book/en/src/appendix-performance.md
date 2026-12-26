# Appendix B: Performance

Zamak compiles through C, so well-written Zamak code usually runs close to the speed of C. This appendix shows measured results, including where Zamak is slower, explains where Zamak's safety checks cost time and how the compiler removes them, and gives tips for fast code.

## Measured results

The repository's [comparison benchmark](https://github.com/VeyraLux/Zamak/tree/main/bench/compare) runs the same programs in seven languages on one machine (Windows, with GCC 16.1.0 compiling both C and Zamak). Run time in milliseconds from the 2026-12-03 run with Zamak 0.2.3 (`compare-20261203-214255`, lower is better):

| Program | Zamak | C | Rust | Go | Java | Node.js | Python |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| n-body | 181 | 154 | 92 | 186 | 389 | 371 | 18,712 |
| spectral-norm | 211 | 220 | 205 | 329 | 738 | 542 | 48,677 |
| fannkuch-redux | 210 | 203 | 209 | 221 | 421 | 350 | 12,353 |
| binary-trees | 294 | 1,035 | 1,178 | 519 | 417 | 440 | 2,828 |
| primes | 200 | 512 | 196 | 522 | 655 | 321 | 9,018 |
| word frequency | 148 | 133 | 255 | 196 | 705 | 1,036 | 758 |

Read the table with these caveats:

- **n-body**: Rust is about 40% faster than C, and Zamak is 18% slower than C in this run. In later runs, Zamak was 7 to 9% slower.
- **word frequency**: Zamak is 11% slower than C in this run, and 4 to 32% slower in later runs.
- **binary-trees** measures allocation strategy, not code generation. The C reference calls `malloc` for every node, while Zamak reuses small list buffers. A C version with an arena allocator takes 63 ms.
- **primes**: Zamak and Rust divide in 32 bits when both numbers fit, and GCC compiles the C reference's 64-bit `%` as a full 64-bit division.
- **spectral-norm** uses `@wrapping` on its hot function; see below.
- Giving C the `-funroll-loops` flag that Zamak's back end adds doesn't make C faster.
- Results move between runs, because other programs use the machine too. The benchmark's README has the runs, the machine, and the commands to reproduce them.

Zamak 0.3.0 runs these programs as fast as 0.2.3. We ran both versions and C in turn, nine times each, and compared the fastest run. The numbers are the time each program measures for its own work, in milliseconds:

| Program | Zamak 0.2.3 | Zamak 0.3.0 | C |
| --- | ---: | ---: | ---: |
| n-body | 185 | 173 | 159 |
| spectral-norm | 207 | 180 | 196 |
| fannkuch-redux | 187 | 186 | 187 |
| binary-trees | 225 | 212 | 986 |
| primes | 220 | 197 | 592 |
| word frequency | 107 | 104 | 90 |

A hello world is 17 KB on Linux, about the size of C's. On Windows, Zamak links the C runtime statically, so a hello world is about 143 KB.

## What the safety checks cost

Zamak checks integer overflow, division by zero, and list indexes. Each check is a compare and a rarely taken branch, but in a tight loop it can stop the C compiler from vectorizing or reordering code. The compiler removes checks it can prove unnecessary:

- **Range analysis** tracks the possible values of integers. In `for i in range(len(xs))`, it proves `xs[i]` is in range when `xs` doesn't change length inside the loop, and accesses the element directly.
- **Constant divisors** never need a zero check, and division by a power of two becomes a shift.
- **Small integers** that can't overflow, such as loop counters below a list's length, use plain arithmetic.

## Make a hot function faster

When a hot function does integer arithmetic that the compiler can't prove safe, and wrapping is acceptable, mark it `@wrapping`. In the spectral-norm benchmark, this one line takes the program from about 375 ms to about 200 ms:

```zamak
@wrapping
fn a(i: i64, j: i64) -> f64:
    1.0 / ((i + j) * (i + j + 1) // 2 + i + 1)

fn main():
    println(a(1, 2))
```

```text
0.125
```

Other tips:

- **Borrow instead of copying.** Take `&[T]`, `&string`, and `&Point` parameters, which cost nothing, and avoid `copy` in loops.
- **Loop with ranges over a list's length** when you need indexes: `for i in range(len(xs))` lets the compiler drop index checks.
- **Build lists with literals or `push`.** A list literal allocates exactly once, and freed small lists are reused.
- **Count with the idiom** `m[k] = m.get(k, 0) + 1`, which Zamak turns into a single lookup.
- **Loop over `text.words()` or `text.lines()` directly.** When `text` doesn't change in the loop, Zamak walks it without copying each word.

## Look at the generated C

To see exactly what Zamak produces, set `ZAMAK_DUMP_C` to a folder:

```sh
ZAMAK_DUMP_C=out zam build app.zm
```

`zam` writes one C file per module to `out`. A call such as `add(a, b)` is a checked addition, `at…(list, i)` is a checked index, and plain C operators mean the compiler proved the check unnecessary.
