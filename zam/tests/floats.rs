mod common;

use common::Case;

fn stdout(output: &std::process::Output) -> String {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).replace("\r\n", "\n")
}

/// f64 的字面量、运算、打印、结构体字段、列表、字典、转换与 std/math。
#[test]
fn floats_example_runs() {
    let case = Case::new("floats", "example");
    let output = case.run(include_str!("../../examples/values/floats.zm"));
    assert_eq!(
        stdout(&output),
        "0.30000000000000004\n3.5\n1e+16\n2.5e-07\n-1.5\n3.5\nTrue\narea 12.566\nmean 5.0 stddev 2.0 min 2.0\ntotal 8.00\n9\n10\n0.75\n1024.0\n-2\n6.02e+23\ninvalid float: 1.2.3\n"
    );
}

/// 打印同 Python 的 str(float)：能精确读回的最短十进制；指数在 [-4, 16) 内写定点，否则写科学计数法，
/// 指数带符号、至少两位。期望值取自 CPython 的 str(x)。
#[test]
fn printing_uses_shortest_round_trip_text() {
    let case = Case::new("floats", "print");
    let values = [
        ("1.0", "1.0"),
        ("-2.5", "-2.5"),
        ("0.1", "0.1"),
        ("100.0", "100.0"),
        ("123456789.125", "123456789.125"),
        ("1e15", "1000000000000000.0"),
        ("1e16", "1e+16"),
        ("-1e16", "-1e+16"),
        ("1.5e300", "1.5e+300"),
        ("0.0001", "0.0001"),
        ("0.000123", "0.000123"),
        ("0.00001", "1e-05"),
        ("0.000015", "1.5e-05"),
        ("0.000001", "1e-06"),
        ("1.7976931348623157e308", "1.7976931348623157e+308"),
        ("5e-324", "5e-324"),
        // 2 的整数次幂：两边的邻居离得不一样远，最短的写法不一定是最近的那个。
        ("7.120236347223045e-307", "7.120236347223045e-307"),
        ("5.858190679279809e-244", "5.858190679279809e-244"),
        ("9007199254740992.0", "9007199254740992.0"),
        ("-0.0", "-0.0"),
        ("1_000.000_5", "1000.0005"),
        ("2.5E3", "2500.0"),
        ("math.inf - math.inf", "nan"),
        ("-math.inf", "-inf"),
        ("1.0 / 3.0", "0.3333333333333333"),
        ("2.0 / 3.0 * 3.0", "2.0"),
    ];
    let body: String = values
        .iter()
        .map(|(expr, _)| format!("    println({expr})\n    println(f\"{{{expr}}}\")\n"))
        .collect();
    let output = case.run(&format!("use std/math\nfn main():\n{body}"));
    let expected: String = values
        .iter()
        .map(|(_, text)| format!("{text}\n{text}\n"))
        .collect();
    assert_eq!(stdout(&output), expected);
}

/// 比较、取负、取余、if 表达式、复合赋值与区间循环里的计数器都能和 f64 一起用。
#[test]
fn float_operators_follow_ieee() {
    let case = Case::new("floats", "operators");
    let output = case.run(
        "use std/math\nfn half(x: f64) -> f64:\n    x / 2.0\nfn main():\n    let nan = math.inf - math.inf\n    println(nan == nan)\n    println(nan != nan)\n    println(math.is_nan(nan))\n    println(math.isnan(math.nan))\n    println(math.tau / 2.0 == math.pi)\n    println(-0.0 == 0.0)\n    println(2.5 >= 2.5)\n    println(-half(5.0))\n    println(7.5 % 2.0)\n    let mut x = 1.0\n    for i in 0..4:\n        x *= 1.5\n    x -= 0.0625\n    println(x)\n    let sign = if x > 0.0: 1.0 else: -1.0\n    println(sign)\n    println(math.max(math.abs(-3.0), 2.0))\n    println(math.trunc(-2.7))\n    println(math.ceil(2.1))\n    println(math.atan2(1.0, 1.0) * 4.0)\n    println(math.log(math.e))\n    println(math.log10(1000.0))\n    println(math.exp(0.0))\n",
    );
    assert_eq!(
        stdout(&output),
        "False\nTrue\nTrue\nTrue\nTrue\nTrue\nTrue\n-2.5\n1.5\n5.0\n1.0\n3.0\n-2\n3\n3.141592653589793\n1.0\n3.0\n1.0\n"
    );
}

/// `a * b - c` 每一步都舍入，在 ARM 上也一样：合成一条指令时结果是 9.02e-19。
#[test]
fn every_operation_rounds_on_its_own() {
    let case = Case::new("floats", "rounding");
    let output = case.run(
        "fn main() -> !string:\n    let a = float(\"0.1\")?\n    let c = float(\"0.01\")?\n    print(a * a - c)\n",
    );
    assert_eq!(stdout(&output), "1.734723475976807e-18\n");
}

/// 期望值是 Python 3 的 math 模块对同样程序的输出。超越函数的末位随 C 库而变，只比 12 位小数。
#[test]
fn math_module_matches_python() {
    let case = Case::new("floats", "math");
    let output = case.run(include_str!("../../examples/values/math_functions.zm"));
    assert_eq!(
        stdout(&output),
        "16:9 60\n5 -3 -2\n11.0 3.0\n1.0 True\n13983816 120 42 9\n10.0 -3.0 30.0\n"
    );
    let output = case.run(
        r#"fn cell(n: i64) -> (i64, i64):
    return (n, n + 1)

fn main():
    print(math.floor(-2.5), math.ceil(-2.5), math.trunc(-2.5), math.floor(9007199254740993), math.ceil(7), -math.floor(0.5))
    print(math.gcd(), math.gcd(-7), math.gcd(12, -18), math.gcd(12, 18, 27), math.lcm(), math.lcm(4, 6, 10), math.lcm(0, 3))
    print(math.factorial(0), math.factorial(20), math.comb(66, 33), math.comb(3, 5), math.perm(5, 2), math.perm(5), math.perm(3, 5))
    print(math.isqrt(0), math.isqrt(15), math.isqrt(9223372030926249000), math.isqrt(9223372030926249001), math.isqrt(9223372036854775807))
    let xs = [2, 3, 7]
    let p = (3, 4.5)
    print(math.prod(xs), math.prod(xs, start=10), math.prod([0.5, 3]), math.prod({2, 5}), math.prod(cell(4)), math.prod(x + 1 for x in xs))
    print(math.fsum([1e16, 1, -1e16]), math.fsum(xs), math.fsum(p), math.fsum(x / 10 for x in range(10)), math.fsum([1e308, 1e292, -1e308]))
    print(math.hypot(), math.hypot(-5), math.hypot(1, 1), math.hypot(1, 2, 3), math.hypot(3e-320, 4e-320), math.hypot(1e308, 1e308))
    print(math.dist(p, (0, 0.5)), math.dist(cell(2), cell(5)), math.dist(xs, [1, 1, 1]), xs, p)
    print(math.isclose(1, 1 + 1e-10), math.isclose(1, 1.1), math.isclose(1, 1.1, rel_tol=0.2), math.isclose(0, 1e-9, abs_tol=1e-8), math.isclose(math.inf, 1))
    print(math.fabs(-3), math.copysign(3, -0.0), math.fmod(-7, 3), math.remainder(7, 4), math.ulp(1.0), math.nextafter(1, 2), math.ldexp(0.5, 3))
    print(math.sqrt(-0.0), math.sqrt(math.inf), math.exp(-math.inf), math.log(math.inf), math.pow(0, 0), math.pow(-2, 3), math.isfinite(1), math.isinf(-math.inf))
    print(list(map(math.sqrt, [1, 4, 9])), max([1.0, -4.0], key=math.fabs), any(math.isnan(x) for x in [1.0, math.nan]))
"#,
    );
    assert_eq!(
        stdout(&output),
        "-3 -2 -2 9007199254740993 7 0\n0 7 6 3 1 60 0\n1 2432902008176640000 7219428434016265740 0 20 120 0\n0 3 3037000498 3037000499 3037000499\n42 420 1.5 10 20 96\n1.0 12.0 7.5 4.5 1e+292\n0.0 5.0 1.4142135623730951 3.7416573867739413 5e-320 1.4142135623730951e+308\n5.0 4.242640687119285 6.4031242374328485 [2, 3, 7] (3, 4.5)\nTrue False True True False\n3.0 -3.0 -1.0 -1.0 2.220446049250313e-16 1.0000000000000002 4.0\n-0.0 inf 0.0 inf 1.0 -8.0 True True\n[1.0, 2.0, 3.0] -4.0 True\n"
    );
    let output = case.run(
        r#"fn main():
    print(f"{math.exp(1):.12f}")
    print(f"{math.exp2(0.5):.12f}")
    print(f"{math.expm1(1e-5):.12f}")
    print(f"{math.log(10):.12f}")
    print(f"{math.log(8, 2):.12f}")
    print(f"{math.log2(10):.12f}")
    print(f"{math.log10(2):.12f}")
    print(f"{math.log1p(1e-5):.12f}")
    print(f"{math.cbrt(-27):.12f}")
    print(f"{math.sin(1):.12f}")
    print(f"{math.cos(1):.12f}")
    print(f"{math.tan(1):.12f}")
    print(f"{math.asin(0.5):.12f}")
    print(f"{math.acos(0.5):.12f}")
    print(f"{math.atan(2):.12f}")
    print(f"{math.atan2(1, -2):.12f}")
    print(f"{math.sinh(1):.12f}")
    print(f"{math.cosh(1):.12f}")
    print(f"{math.tanh(1):.12f}")
    print(f"{math.asinh(1):.12f}")
    print(f"{math.acosh(2):.12f}")
    print(f"{math.atanh(0.5):.12f}")
    print(f"{math.erf(0.5):.12f}")
    print(f"{math.erfc(0.5):.12f}")
    print(f"{math.degrees(1):.12f}")
    print(f"{math.radians(90):.12f}")
    print(f"{math.pow(2, 0.5):.12f}")
"#,
    );
    assert_eq!(
        stdout(&output),
        "2.718281828459\n1.414213562373\n0.000010000050\n2.302585092994\n3.000000000000\n3.321928094887\n0.301029995664\n0.000009999950\n-3.000000000000\n0.841470984808\n0.540302305868\n1.557407724655\n0.523598775598\n1.047197551197\n1.107148717794\n2.677945044589\n1.175201193644\n1.543080634815\n0.761594155956\n0.881373587020\n1.316957896925\n0.549306144334\n0.520499877813\n0.479500122187\n57.295779513082\n1.570796326795\n1.414213562373\n"
    );
}

/// Python 抛 ValueError、OverflowError 的地方，程序停下并说明原因，不给 nan 或 inf。
#[test]
fn math_stops_where_python_raises() {
    let case = Case::new("floats", "math-stops");
    for (call, message) in [
        ("math.sqrt(-1)", "math.sqrt(x): x is negative"),
        ("math.log(0)", "math.log(x): x must be greater than 0"),
        (
            "math.log(8, 1)",
            "math.log(x, base): base must be greater than 0 and not 1",
        ),
        ("math.asin(1.5)", "math.asin(x): x must be from -1 to 1"),
        ("math.sin(math.inf)", "math.sin(x): x is infinite"),
        (
            "math.exp(1000)",
            "math.exp(x): the result does not fit in f64",
        ),
        (
            "math.pow(-8, 0.5)",
            "math.pow(x, y): x is negative and y is not a whole number",
        ),
        (
            "math.pow(0, -1)",
            "math.pow(x, y): x is 0 and y is negative",
        ),
        (
            "math.fmod(1, 0)",
            "math.fmod(x, y): x is infinite or y is 0",
        ),
        ("math.floor(math.nan)", "f64 value out of i64 range"),
        (
            "math.factorial(21)",
            "math.factorial(n): the result fits in i64 only up to n = 20",
        ),
        (
            "math.comb(-1, 2)",
            "math.comb(n, k): n and k must not be negative",
        ),
        ("math.comb(70, 35)", "integer arithmetic error"),
        ("math.isqrt(-1)", "math.isqrt(n): n is negative"),
        (
            "math.dist([1], [1, 2])",
            "math.dist(p, q): p and q must have the same number of items",
        ),
    ] {
        let output = case.run(&format!("fn main():\n    print({call})\n"));
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(!output.status.success(), "{call}");
        assert!(stderr.contains(message), "{call}\n{stderr}");
    }
}

#[test]
fn math_misuse_says_what_to_write() {
    let case = Case::new("floats", "math-misuse");
    for (call, message) in [
        ("math.log(8, 2, 1)", "argument count mismatch: math.log is called as math.log(x), math.log(x, base)"),
        ("math.log(8, base=2)", "math.log takes no keyword arguments; it is called as math.log(x), math.log(x, base)"),
        ("math.isclose(1, 2, 0.1)", "math.isclose is called as math.isclose(a, b), math.isclose(a, b, rel_tol=1e-9, abs_tol=0.0)"),
        ("math.isclose(1, 2, tol=1)", "math.isclose got an unexpected keyword argument tol; it takes only rel_tol=, abs_tol="),
        ("math.prod([1, 2], start=1.5)", "math.prod multiplies i64 items, but the start is an f64; write math.prod(float(x) for x in xs)"),
        ("math.gcd(1.5, 2)", "found an f64 literal; convert with i64(x)"),
    ] {
        let output = case.run(&format!("fn main():\n    print({call})\n"));
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(!output.status.success(), "{call}");
        assert!(stderr.contains(message), "{call}\n{stderr}");
    }
}

/// fmt.fixed 按位数四舍五入（作用在二进制值上），NaN 与无穷照常打印。
#[test]
fn fixed_formats_with_digits() {
    let case = Case::new("floats", "fixed");
    let output = case.run(
        "use std/fmt\nuse std/math\nfn main():\n    println(fmt.fixed(3.14159, 2))\n    println(fmt.fixed(2.5, 0))\n    println(fmt.fixed(-1.0, 3))\n    println(fmt.fixed(1e20, 1))\n    println(fmt.fixed(math.inf - math.inf, 2))\n    println(fmt.fixed(math.inf, 2))\n    println(fmt.fixed(1.0, 31))\n",
    );
    assert!(!output.status.success());
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).replace("\r\n", "\n"),
        "3.14\n2\n-1.000\n100000000000000000000.0\nnan\ninf\n"
    );
    assert!(String::from_utf8_lossy(&output.stderr)
        .contains("zam: fmt.fixed digits must be between 0 and 30"));
}

/// string.parse_f64 认十进制写法和 inf、nan；i64(x) 遇到 NaN 或超出范围的值在运行时报错。
#[test]
fn parsing_and_conversions_check_their_input() {
    let case = Case::new("floats", "parse");
    let output = case.run(
        "use std/string\nfn parse(text: &string):\n    let value = string.parse_f64(text) catch e:\n        println(e)\n        return\n    println(value)\nfn main():\n    let texts: [string] = [\"42\", \"-0.5\", \"+.5\", \"5.\", \"1e3\", \"2.5E-3\", \"\", \"-\", \".\", \"1e\", \"1 x\", \"inf\", \"nan\", \"0x10\", \"1e999\"]\n    for text in &texts:\n        parse(text)\n    println(i64(-7.9))\n    println(i64(9.2e18))\n    println(f64(9007199254740993))\n    println(i64(1e19))\n",
    );
    assert!(!output.status.success());
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).replace("\r\n", "\n"),
        "42.0\n-0.5\n0.5\n5.0\n1000.0\n0.0025\ninvalid float: \ninvalid float: -\ninvalid float: .\ninvalid float: 1e\ninvalid float: 1 x\ninf\nnan\ninvalid float: 0x10\nfloat out of range: 1e999\n-7\n9200000000000000000\n9007199254740992.0\n"
    );
    assert!(String::from_utf8_lossy(&output.stderr).contains("zam: f64 value out of i64 range"));
}

/// 没有隐式转换：i64 与 f64 混用、字面量写错类型都在检查阶段报错并给出改法。
#[test]
fn checker_rejects_float_misuse() {
    let case = Case::new("floats", "reject");
    for (body, message) in [
        (
            "let n: i64 = 2.5",
            "found an f64 literal; convert with i64(x)",
        ),
        (
            "let x = 2.5\n    let n: i64 = x",
            "x is f64 but i64 is expected",
        ),
        (
            "let n: i64 = 1.5 * 2.0",
            "this f64 expression is used as i64",
        ),
        ("println(f64(1.5))", "type mismatch"),
        ("for i in 0..2.5: pass", "mismatch"),
        ("let m: {[f64]: i64} = {}", "unsupported map key type"),
        ("let x = 1.5e", "expected digits in the f64 exponent"),
        ("let x = 1e400", "f64 literal is out of range"),
        (
            "let x = 1_.5",
            "integer separators must occur between digits",
        ),
        ("let x = 1.5_", "digit separators must occur between digits"),
        (
            "println(math.golden)",
            "std/math has the constants pi, e, tau, inf and nan",
        ),
        (
            "let xs: [f64] = [1.0]\n    take(&xs[0])",
            "scalar references are not supported",
        ),
    ] {
        let source = format!("use std/math\nfn take(s: &string): pass\nfn main():\n    {body}\n");
        let output = case.run(&source);
        assert!(!output.status.success(), "accepted {source}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains(message), "{source}\n{stderr}");
    }
    let output = case.run("fn f64(): pass\nfn main(): pass\n");
    assert!(String::from_utf8_lossy(&output.stderr).contains("reserved type name f64"));
}

#[test]
fn integers_where_floats_are_expected() {
    let case = Case::new("floats", "int-to-float");
    // 期望 f64 的位置给整数（变量标注、参数、返回值、字段、列表、字典、赋值、分支）时当小数用，与 Python 相同。
    assert_eq!(
        stdout(&case.run("struct Circle:\n    r: f64\n\nfn area(r: f64) -> f64: 3.0 * r * r\nfn half(n: i64) -> f64: n\n\nfn main():\n    let x: f64 = 1\n    println(x)\n    println(area(2))\n    println(half(3))\n    let c = Circle(r: 2)\n    println(c.r)\n    let mut xs: [f64] = [1, 2.5]\n    xs.push(3)\n    println(xs)\n    let mut m: {string: f64} = {}\n    m[\"a\"] = 4\n    println(m)\n    let mut y = 0.5\n    y = 7\n    println(y)\n    let n = 5\n    let z: f64 = n * 2\n    println(z)\n    println(max(1.5, 2))\n")),
        "1.0\n12.0\n3.0\n2.0\n[1.0, 2.5, 3.0]\n{'a': 4.0}\n7.0\n10.0\n2.0\n"
    );
    assert_eq!(
        stdout(&case.run("enum Shape:\n    Circle(r: f64)\n    Empty\n\nfn main():\n    let s = Shape.Empty\n    let x = match s:\n        Circle(r): r\n        _: 1\n    println(x)\n    let y = if x > 5.0: 2.5 else: 3\n    println(y)\n    println(i64(2))\n")),
        "1.0\n3.0\n2\n"
    );
}

/// 要小数的地方给了整数，存的就是小数：之后加上的小数部分不能丢。期望值用 CPython 核对过。
#[test]
fn a_whole_number_becomes_a_float_where_one_is_wanted() {
    let case = Case::new("floats", "whole");
    let output = case.run(
        "fn main():\n    let mut total: f64 = 0\n    for x in [0.5, 0.25]:\n        total += x\n    let n = 3\n    let mut half: f64 = n\n    half /= 2\n    let mut pick: f64 = 1 if n > 2 else 2\n    pick -= 0.75\n    total = total + 1\n    let mut best: f64 = -1\n    best = 2\n    best /= 8\n    print(total, half, pick, best)\n",
    );
    assert_eq!(stdout(&output), "1.75 1.5 0.25 0.25\n");
}

/// `//`、`%`、`/`、比大小、`sum`、`min`、`max` 的每一位都同 CPython 3.13，期望值由它算出。
#[test]
fn numbers_match_cpython_to_the_last_digit() {
    let case = Case::new("floats", "cpython");
    let output = case.run(
        r#"const RATE: f64 = 1
const ROOT = 2 ** 0.5
const WIDE = 9007199254740993 == 9007199254740992.0
const HALF = 3 / 2 > 1

fn divide(a: i64, b: i64) -> f64:
    return a / b

fn compare(n: i64, x: f64):
    print(n == x, n != x, n < x, n <= x, n > x, n >= x, x == n, x < n, x <= n, x > n, x >= n)

fn main():
    for a, b in [(1.0, 0.1), (7.0, 0.1), (1e23, 1e22), (-5.5, 0.5), (0.3, -0.1), (-1.0, math.inf), (1e300, 7.3)]:
        print(a // b, a % b, divmod(a, b))
    print(divide(9007199254740993, 3), divide(9223372036854775807, 9007199254740993))
    print(divide(-4611686018427387905, 7), divide(9007199254740993, -9223372036854775807 - 1), divide(0, -5))
    print(1234567890123456789 / 10, 7 / 2)
    compare(9007199254740993, 9007199254740992.0)
    compare(9223372036854775807, 9223372036854775808.0)
    compare(1, math.nan)
    let n = 9007199254740993
    print(n == 9007199254740992.0, n > 9007199254740992.0, n > 0.5, 9007199254740992.0 < 9007199254740993)
    print(sum([0.1] * 10), sum([1e100, 1.0, -1e100]), sum([0.1, 0.2, 0.3], 0.5), sum([0.1] * 6, 3))
    print(sum([math.inf, 1.0]), sum([1e308, 1e308, -1e308]), sum([math.inf, -math.inf]))
    let gap = math.nan
    print(min([gap, 1.0]), max([gap, 1.0]), min([3.0, gap, 2.0]), max([1.0, gap, 2.0]))
    print(RATE, ROOT, WIDE, HALF)
"#,
    );
    assert_eq!(
        stdout(&output),
        "9.0 0.09999999999999995 (9.0, 0.09999999999999995)\n69.0 0.09999999999999962 (69.0, 0.09999999999999962)\n9.0 9.999999999999992e+21 (9.0, 9.999999999999992e+21)\n-11.0 0.0 (-11.0, 0.0)\n-3.0 -2.7755575615628914e-17 (-3.0, -2.7755575615628914e-17)\n-1.0 inf (-1.0, inf)\n1.3698630136986302e+299 0.7299664879653811 (1.3698630136986302e+299, 0.7299664879653811)\n3002399751580331.0 1023.9999999999999\n-6.588122883467697e+17 -0.0009765625 -0.0\n1.2345678901234568e+17 3.5\nFalse True False False True True False True True False False\nFalse True True True False False False False False True True\nFalse True False False False False False False False False False\nFalse True True True\n1.0 1.0 1.1 3.6\ninf inf nan\nnan nan 2.0 2.0\n1.0 1.4142135623730951 False True\n"
    );
}

/// `**` 的结果放不进 f64 时停下；Python 在这几处报错，或者给出复数。
#[test]
fn a_power_without_an_f64_result_stops_the_program() {
    let case = Case::new("floats", "power");
    for (x, y, message) in [
        ("-8.0", "0.5", "x is negative and y is not a whole number"),
        ("0.0", "-1.0", "x is 0 and y is negative"),
        ("1e200", "2.0", "the result does not fit in f64"),
    ] {
        let output = case.run(&format!(
            "fn power(x: f64, y: f64) -> f64: x ** y\nfn main(): print(power({x}, {y}))\n"
        ));
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(!output.status.success(), "accepted {x} ** {y}");
        assert!(
            stderr.contains(&format!("zam: x ** y: {message}")),
            "{stderr}"
        );
    }
    let output = case.run("fn main():\n    let big = float(\"-Infinity\") catch e: 0.0\n    print(big ** 2, 2.0 ** big, (-2.0) ** 3, (-2.0) ** -2.0, math.nan ** 0)\n");
    assert_eq!(stdout(&output), "inf 0.0 -8.0 0.25 1.0\n");
}
