//! `std/math`：名字、结果和算不出来时停下的地方都同 Python 的 math 模块。C 的 `sqrt(-1)` 给 NaN、
//! `log(0)` 给无穷大，Python 停下报错，这里也停下。
//!
//! 实参能多能少的函数（`math.gcd(a, b, c)`、`math.log(x, base)`）由 `arranged` 在解析名字之后排成
//! 固定个数的内建函数；要看类型的（`math.prod(xs)` 是整数还是小数）由 `rewrite` 经 `desugar` 改写。

use crate::compiler::{item_type, keyword_arg, tuple_fields, Elem, Expr, Instruction, Type};
use crate::desugar::{block_value, hidden, listed, place, Rewritten, Scope};
use crate::native::Builtin;
use crate::strings::{bound, method, tuple_items, Method};

pub const MODULE: &str = "std/math:";

/// `math.pi` 这类常量。
pub const CONSTANTS: &[(&str, f64)] = &[
    ("pi", std::f64::consts::PI),
    ("e", std::f64::consts::E),
    ("tau", std::f64::consts::TAU),
    ("inf", f64::INFINITY),
    ("nan", f64::NAN),
];

/// f64 → f64 的单参数函数：(名字, 函数体)。
macro_rules! unary {
    ($($name:literal => $body:literal),* $(,)?) => {
        &[$(Builtin {
            name: concat!("std/math:", $name),
            params: &[Type::Float],
            result: Type::Float,
            fallible: false,
            body: $body,
        }),*]
    };
}

pub static UNARY: &[Builtin] = unary! {
    "sqrt" => r#"if (p0 < 0) { zam_panic_one("math.sqrt(x): x is negative"); exit(1); }
return sqrt(p0);"#,
    "cbrt" => "return cbrt(p0);",
    "exp" => r#"double r = exp(p0);
if (r == HUGE_VAL && p0 != HUGE_VAL) { zam_panic_one("math.exp(x): the result does not fit in f64"); exit(1); }
return r;"#,
    "exp2" => r#"double r = exp2(p0);
if (r == HUGE_VAL && p0 != HUGE_VAL) { zam_panic_one("math.exp2(x): the result does not fit in f64"); exit(1); }
return r;"#,
    "expm1" => r#"double r = expm1(p0);
if (r == HUGE_VAL && p0 != HUGE_VAL) { zam_panic_one("math.expm1(x): the result does not fit in f64"); exit(1); }
return r;"#,
    "log" => r#"if (p0 <= 0) { zam_panic_one("math.log(x): x must be greater than 0"); exit(1); }
return log(p0);"#,
    "log2" => r#"if (p0 <= 0) { zam_panic_one("math.log2(x): x must be greater than 0"); exit(1); }
return log2(p0);"#,
    "log10" => r#"if (p0 <= 0) { zam_panic_one("math.log10(x): x must be greater than 0"); exit(1); }
return log10(p0);"#,
    "log1p" => r#"if (p0 <= -1) { zam_panic_one("math.log1p(x): x must be greater than -1"); exit(1); }
return p0 == 0 ? p0 : log1p(p0);"#,
    "sin" => r#"if (p0 == HUGE_VAL || p0 == -HUGE_VAL) { zam_panic_one("math.sin(x): x is infinite"); exit(1); }
return sin(p0);"#,
    "cos" => r#"if (p0 == HUGE_VAL || p0 == -HUGE_VAL) { zam_panic_one("math.cos(x): x is infinite"); exit(1); }
return cos(p0);"#,
    "tan" => r#"if (p0 == HUGE_VAL || p0 == -HUGE_VAL) { zam_panic_one("math.tan(x): x is infinite"); exit(1); }
return tan(p0);"#,
    "asin" => r#"if (p0 < -1 || p0 > 1) { zam_panic_one("math.asin(x): x must be from -1 to 1"); exit(1); }
return asin(p0);"#,
    "acos" => r#"if (p0 < -1 || p0 > 1) { zam_panic_one("math.acos(x): x must be from -1 to 1"); exit(1); }
return acos(p0);"#,
    "atan" => "return atan(p0);",
    "sinh" => r#"double r = sinh(p0);
if ((r == HUGE_VAL || r == -HUGE_VAL) && r != p0) { zam_panic_one("math.sinh(x): the result does not fit in f64"); exit(1); }
return r;"#,
    "cosh" => r#"double r = cosh(p0);
if (r == HUGE_VAL && p0 != HUGE_VAL && p0 != -HUGE_VAL) { zam_panic_one("math.cosh(x): the result does not fit in f64"); exit(1); }
return r;"#,
    "tanh" => "return tanh(p0);",
    "asinh" => "return asinh(p0);",
    "acosh" => r#"if (p0 < 1) { zam_panic_one("math.acosh(x): x must be at least 1"); exit(1); }
return acosh(p0);"#,
    "atanh" => r#"if (p0 <= -1 || p0 >= 1) { zam_panic_one("math.atanh(x): x must be between -1 and 1"); exit(1); }
return atanh(p0);"#,
    "erf" => "return erf(p0);",
    "erfc" => "return erfc(p0);",
    "degrees" => "return p0 * (180.0 / 3.14159265358979323846);",
    "radians" => "return p0 * (3.14159265358979323846 / 180.0);",
    "fabs" => "return fabs(p0);",
    "abs" => "return fabs(p0);",
    // Python 的 math 没有 round；这里的四舍五入离零远的一边，结果还是 f64。
    "round" => "return round(p0);",
    "ulp" => r#"double next;
p0 = fabs(p0);
if (p0 != p0 || p0 == HUGE_VAL) return p0;
next = nextafter(p0, HUGE_VAL);
return next == HUGE_VAL ? p0 - nextafter(p0, 0) : next - p0;"#,
};

const FLOAT: Type = Type::Float;
const FLOATS: Type = Type::ListRef(Elem::Float, false);
const INTS: Type = Type::ListRef(Elem::Int, false);

const fn function(
    name: &'static str,
    params: &'static [Type],
    result: Type,
    body: &'static str,
) -> Builtin {
    Builtin {
        name,
        params,
        result,
        fallible: false,
        body,
    }
}

pub static FUNCTIONS: &[Builtin] = &[
    // 结果是整数，同 Python；NaN、无穷大和超出 i64 的值停下。i64 的实参原样返回，见 `overload`。
    function(
        "std/math:floor",
        &[FLOAT],
        Type::Int,
        r#"p0 = floor(p0);
if (!(p0 >= -9223372036854775808.0 && p0 < 9223372036854775808.0)) { zam_panic_one("f64 value out of i64 range"); exit(1); }
return (int64_t)p0;"#,
    ),
    function(
        "std/math:ceil",
        &[FLOAT],
        Type::Int,
        r#"p0 = ceil(p0);
if (!(p0 >= -9223372036854775808.0 && p0 < 9223372036854775808.0)) { zam_panic_one("f64 value out of i64 range"); exit(1); }
return (int64_t)p0;"#,
    ),
    function(
        "std/math:trunc",
        &[FLOAT],
        Type::Int,
        r#"if (!(p0 >= -9223372036854775808.0 && p0 < 9223372036854775808.0)) { zam_panic_one("f64 value out of i64 range"); exit(1); }
return (int64_t)p0;"#,
    ),
    function(
        "std/math:$log_base",
        &[FLOAT, FLOAT],
        FLOAT,
        r#"if (p0 <= 0) { zam_panic_one("math.log(x): x must be greater than 0"); exit(1); }
if (p1 <= 0 || p1 == 1) { zam_panic_one("math.log(x, base): base must be greater than 0 and not 1"); exit(1); }
return log(p0) / log(p1);"#,
    ),
    function(
        "std/math:pow",
        &[FLOAT, FLOAT],
        FLOAT,
        r#"double r = pow(p0, p1);
if (isfinite(p0) && isfinite(p1) && !isfinite(r)) {
    if (r != r) { zam_panic_one("math.pow(x, y): x is negative and y is not a whole number"); exit(1); }
    if (p0 == 0) { zam_panic_one("math.pow(x, y): x is 0 and y is negative"); exit(1); }
    zam_panic_one("math.pow(x, y): the result does not fit in f64"); exit(1);
}
return r;"#,
    ),
    function(
        "std/math:fmod",
        &[FLOAT, FLOAT],
        FLOAT,
        r#"if (p0 == p0 && p1 == p1 && (p1 == 0 || p0 == HUGE_VAL || p0 == -HUGE_VAL)) { zam_panic_one("math.fmod(x, y): x is infinite or y is 0"); exit(1); }
return fmod(p0, p1);"#,
    ),
    function(
        "std/math:remainder",
        &[FLOAT, FLOAT],
        FLOAT,
        r#"if (p0 == p0 && p1 == p1 && (p1 == 0 || p0 == HUGE_VAL || p0 == -HUGE_VAL)) { zam_panic_one("math.remainder(x, y): x is infinite or y is 0"); exit(1); }
return remainder(p0, p1);"#,
    ),
    function(
        "std/math:atan2",
        &[FLOAT, FLOAT],
        FLOAT,
        "return atan2(p0, p1);",
    ),
    function(
        "std/math:copysign",
        &[FLOAT, FLOAT],
        FLOAT,
        "return copysign(p0, p1);",
    ),
    function(
        "std/math:nextafter",
        &[FLOAT, FLOAT],
        FLOAT,
        "return nextafter(p0, p1);",
    ),
    function(
        "std/math:ldexp",
        &[FLOAT, Type::Int],
        FLOAT,
        r#"double r;
if (p0 == 0 || !isfinite(p0)) return p0;
r = ldexp(p0, p1 > 10000 ? 10000 : p1 < -10000 ? -10000 : (int)p1);
if (!isfinite(r)) { zam_panic_one("math.ldexp(x, i): the result does not fit in f64"); exit(1); }
return r;"#,
    ),
    function(
        "std/math:min",
        &[FLOAT, FLOAT],
        FLOAT,
        "return fmin(p0, p1);",
    ),
    function(
        "std/math:max",
        &[FLOAT, FLOAT],
        FLOAT,
        "return fmax(p0, p1);",
    ),
    function("std/math:isnan", &[FLOAT], Type::Bool, "return p0 != p0;"),
    // `isnan` 早先的名字。
    function("std/math:is_nan", &[FLOAT], Type::Bool, "return p0 != p0;"),
    function(
        "std/math:isinf",
        &[FLOAT],
        Type::Bool,
        "return p0 == HUGE_VAL || p0 == -HUGE_VAL;",
    ),
    function(
        "std/math:isfinite",
        &[FLOAT],
        Type::Bool,
        "return p0 == p0 && p0 != HUGE_VAL && p0 != -HUGE_VAL;",
    ),
    function(
        "std/math:isclose",
        &[FLOAT, FLOAT, FLOAT, FLOAT],
        Type::Bool,
        r#"double gap;
if (p2 < 0 || p3 < 0) { zam_panic_one("math.isclose(a, b): rel_tol and abs_tol must not be negative"); exit(1); }
if (p0 == p1) return 1;
if (p0 == HUGE_VAL || p0 == -HUGE_VAL || p1 == HUGE_VAL || p1 == -HUGE_VAL) return 0;
gap = fabs(p1 - p0);
return gap <= fabs(p2 * p1) || gap <= fabs(p2 * p0) || gap <= p3;"#,
    ),
    function(
        "std/math:hypot",
        &[FLOAT, FLOAT],
        FLOAT,
        r#"double v[2];
v[0] = p0; v[1] = p1;
return zam_norm(v, 2);"#,
    ),
    // `math.hypot(x, y, z)`。
    function(
        "std/math:$hypot_n",
        &[FLOATS],
        FLOAT,
        r#"double r, *v = (double *)malloc(p0->len ? p0->len * sizeof(double) : 1);
if (!v) zam_alloc_failed();
if (p0->len) memcpy(v, p0->data, p0->len * sizeof(double));
r = zam_norm(v, p0->len);
free(v);
return r;"#,
    ),
    function(
        "std/math:dist",
        &[FLOATS, FLOATS],
        FLOAT,
        r#"double r, *v; size_t i;
if (p0->len != p1->len) { zam_panic_one("math.dist(p, q): p and q must have the same number of items"); exit(1); }
v = (double *)malloc(p0->len ? p0->len * sizeof(double) : 1);
if (!v) zam_alloc_failed();
for (i = 0; i < p0->len; i++) v[i] = p0->data[i] - p1->data[i];
r = zam_norm(v, p0->len);
free(v);
return r;"#,
    ),
    // 精确相加，最后只舍入一次：Shewchuk 的部分和算法，同 Python。
    function(
        "std/math:fsum",
        &[FLOATS],
        FLOAT,
        r#"double few[32], *part = few, *grown, x, y, high, low, back, special = 0, infinite = 0;
size_t count = 0, room = 32, i, j, k;
for (k = 0; k < p0->len; k++) {
    x = p0->data[k];
    for (i = j = 0; j < count; j++) {
        y = part[j];
        if (fabs(x) < fabs(y)) { high = x; x = y; y = high; }
        high = x + y; back = high - x; low = y - back;
        if (low != 0) part[i++] = low;
        x = high;
    }
    count = i;
    if (x == 0) continue;
    if (!isfinite(x)) {
        if (isfinite(p0->data[k])) { zam_panic_one("math.fsum(xs): the sum does not fit in f64"); exit(1); }
        if (p0->data[k] == p0->data[k]) infinite += p0->data[k];
        special += p0->data[k];
        count = 0;
        continue;
    }
    if (count == room) {
        room *= 2;
        grown = (double *)malloc(room * sizeof(double));
        if (!grown) zam_alloc_failed();
        memcpy(grown, part, count * sizeof(double));
        if (part != few) free(part);
        part = grown;
    }
    part[count++] = x;
}
high = 0;
if (special != 0) {
    if (infinite != infinite) { zam_panic_one("math.fsum(xs): inf and -inf cannot be added"); exit(1); }
    high = special;
} else if (count) {
    low = 0;
    high = part[--count];
    while (count) {
        x = high; y = part[--count];
        high = x + y; back = high - x; low = y - back;
        if (low != 0) break;
    }
    // 剩下的正好是半个末位时，看再后面的部分决定往哪边舍入。
    if (count && ((low < 0 && part[count - 1] < 0) || (low > 0 && part[count - 1] > 0))) {
        y = low * 2; x = high + y; back = x - high;
        if (y == back) high = x;
    }
}
if (part != few) free(part);
return high;"#,
    ),
    function(
        "std/math:prod",
        &[INTS, Type::Int],
        Type::Int,
        "size_t i; for (i = 0; i < p0->len; i++) p1 = mul(p1, p0->data[i]); return p1;",
    ),
    function(
        "std/math:$prod_f64",
        &[FLOATS, FLOAT],
        FLOAT,
        "size_t i; for (i = 0; i < p0->len; i++) p1 *= p0->data[i]; return p1;",
    ),
    // `math.fsum` 和 `math.dist` 收到整数列表时先换成小数。
    function(
        "std/math:$floats",
        &[INTS],
        Type::List(Elem::Float),
        "Lf out = {0}; size_t i; for (i = 0; i < p0->len; i++) pushLf(&out, (double)p0->data[i]); return out;",
    ),
    function(
        "std/math:gcd",
        &[Type::Int, Type::Int],
        Type::Int,
        "uint64_t g = zam_gcd(p0, p1); if (g > INT64_MAX) arithmetic_error(); return (int64_t)g;",
    ),
    function(
        "std/math:lcm",
        &[Type::Int, Type::Int],
        Type::Int,
        r#"uint64_t g;
if (!p0 || !p1) return 0;
g = zam_gcd(p0, p1);
if (g > INT64_MAX) arithmetic_error();
p0 = mul(p0 / (int64_t)g, p1);
if (p0 == INT64_MIN) arithmetic_error();
return p0 < 0 ? -p0 : p0;"#,
    ),
    function(
        "std/math:isqrt",
        &[Type::Int],
        Type::Int,
        r#"uint64_t n = (uint64_t)p0, r;
if (p0 < 0) { zam_panic_one("math.isqrt(n): n is negative"); exit(1); }
r = (uint64_t)sqrt((double)p0);
while (r * r > n) r--;
while ((r + 1) * (r + 1) <= n) r++;
return (int64_t)r;"#,
    ),
    function(
        "std/math:factorial",
        &[Type::Int],
        Type::Int,
        r#"int64_t r = 1, i;
if (p0 < 0) { zam_panic_one("math.factorial(n): n is negative"); exit(1); }
if (p0 > 20) { zam_panic_one("math.factorial(n): the result fits in i64 only up to n = 20"); exit(1); }
for (i = 2; i <= p0; i++) r *= i;
return r;"#,
    ),
    function(
        "std/math:comb",
        &[Type::Int, Type::Int],
        Type::Int,
        r#"int64_t r = 1, i, g, d;
if (p0 < 0 || p1 < 0) { zam_panic_one("math.comb(n, k): n and k must not be negative"); exit(1); }
if (p1 > p0) return 0;
if (p1 > p0 - p1) p1 = p0 - p1;
// r 是 comb(n - k + i, i)，一路变大：先约分再乘，乘不下就是结果放不下。
for (i = 1; i <= p1; i++) {
    g = (int64_t)zam_gcd(r, i); d = i / g;
    r = mul(r / g, (p0 - p1 + i) / d);
}
return r;"#,
    ),
    function(
        "std/math:perm",
        &[Type::Int, Type::Int],
        Type::Int,
        r#"int64_t r = 1, i;
if (p0 < 0 || p1 < 0) { zam_panic_one("math.perm(n, k): n and k must not be negative"); exit(1); }
if (p1 > p0) return 0;
for (i = 0; i < p1; i++) r = mul(r, p0 - i);
return r;"#,
    ),
];

/// 几个函数共用的 C：放在 `native.rs` 的 STD_PRELUDE 后面。
pub const PRELUDE: &str = r#"static uint64_t zam_gcd(int64_t a, int64_t b) {
    uint64_t x = a < 0 ? 0 - (uint64_t)a : (uint64_t)a, y = b < 0 ? 0 - (uint64_t)b : (uint64_t)b, t;
    while (y) { t = x % y; x = y; y = t; }
    return x;
}
// a * b 的精确结果是 *high + *low（Dekker 的拆分；|a|、|b| 不超过 1，不会溢出）。
static void zam_exact(double a, double b, double *high, double *low) {
    double t, ah, al, bh, bl;
    t = a * 134217729.0; ah = t - (t - a); al = a - ah;
    t = b * 134217729.0; bh = t - (t - b); bl = b - bh;
    *high = a * b;
    *low = ((ah * bh - *high) + ah * bl + al * bh) + al * bl;
}
// sqrt(v[0]^2 + v[1]^2 + ...)，会改写 v。先按最大的一项缩放，平方和的误差一路记着，最后修正一次：
// 结果和 Python 的 math.hypot 逐位相同，C 的 hypot 在有的平台上末位不同。
static double zam_norm(double *v, size_t n) {
    double most = 0, scale, whole = 1, part = 0, rest = 0, high, low, sum, root;
    size_t i;
    int power, nan = 0, small = 0;
    for (i = 0; i < n; i++) {
        v[i] = fabs(v[i]);
        if (v[i] != v[i]) nan = 1;
        else if (v[i] > most) most = v[i];
    }
    if (most == HUGE_VAL) return most;
    if (nan) return NAN;
    if (most == 0 || n <= 1) return most;
    frexp(most, &power);
    // 全是非规格化的小数：先除以最小的规格化数，不丢精度。
    if (power < -1023) {
        small = 1;
        for (i = 0; i < n; i++) v[i] /= 2.2250738585072014e-308;
        frexp(most / 2.2250738585072014e-308, &power);
    }
    scale = ldexp(1.0, -power);
    for (i = 0; i < n; i++) {
        zam_exact(v[i] * scale, v[i] * scale, &high, &low);
        sum = whole + high; rest += (whole - sum) + high; whole = sum;
        part += low;
    }
    root = sqrt(whole - 1 + (part + rest));
    zam_exact(-root, root, &high, &low);
    sum = whole + high; rest += (whole - sum) + high; whole = sum;
    part += low;
    root += (whole - 1 + (part + rest)) / (2 * root);
    root /= scale;
    return small ? root * 2.2250738585072014e-308 : root;
}
"#;

const TOLERANCES: &[&str] = &["a", "b", "rel_tol", "abs_tol"];

/// 实参的个数不固定，或者能写成 `名字=值` 的函数。
#[rustfmt::skip]
const ARRANGED: &[Method] = &[
    method("math.log", &["x", "base"], &[], 1, &[], "math.log(x), math.log(x, base)"),
    method("math.perm", &["n", "k"], &[], 1, &[], "math.perm(n), math.perm(n, k)"),
    method("math.prod", &["xs", "start"], &["start"], 1, &[], "math.prod(xs), math.prod(xs, start=1)"),
    method("math.isclose", TOLERANCES, &["rel_tol", "abs_tol"], 2, &[], "math.isclose(a, b), math.isclose(a, b, rel_tol=1e-9, abs_tol=0.0)"),
];

fn call(name: &str, args: Vec<Expr>) -> Expr {
    Expr::Call(format!("{MODULE}{name}"), args)
}

/// 名字和实参都解析好以后，把实参排成内建函数要的个数。不用改时是 None。
pub fn arranged(name: &str, args: &[Expr]) -> Result<Option<Expr>, String> {
    let Some(name) = name.strip_prefix(MODULE) else {
        return Ok(None);
    };
    let words = args.iter().any(|arg| keyword_arg(arg).is_some());
    // 收几个数都行的：两个两个地算。
    if matches!(name, "gcd" | "lcm") && !words && args.len() != 2 {
        let none = if name == "gcd" { 0 } else { 1 };
        let args = args.iter().cloned();
        let args = args
            .clone()
            .chain((args.len() < 2).then_some(Expr::Int(none)));
        let all = args.reduce(|all, next| call(name, vec![all, next]));
        return Ok(all);
    }
    if name == "hypot" && !words && args.len() != 2 {
        return Ok(Some(match args {
            [] => Expr::Float(0.0),
            args => call("$hypot_n", vec![Expr::Array(args.to_vec())]),
        }));
    }
    let known = |method: &&Method| method.name.strip_prefix("math.") == Some(name);
    let Some(method) = ARRANGED.iter().find(known) else {
        return Ok(None);
    };
    let plain = args.iter().filter(|arg| keyword_arg(arg).is_none()).count();
    if !method.keywords.is_empty() && plain > method.required {
        return Err(format!(
            "argument count mismatch: {} is called as {}",
            method.name, method.usage
        ));
    }
    let mut given = bound(method, args)?.into_iter();
    let mut next = || given.next().flatten();
    let first = next().expect("required");
    Ok(match name {
        "log" => next().map(|base| call("$log_base", vec![first, base])),
        "perm" => match next().filter(|k| !crate::collections::is_none(k)) {
            None => Some(call("factorial", vec![first])),
            Some(k) => Some(call("perm", vec![first, k])),
        },
        "prod" => Some(call("prod", vec![first, next().unwrap_or(Expr::Int(1))])),
        _ => {
            let second = next().expect("required");
            let relative = next().unwrap_or(Expr::Float(1e-9));
            let absolute = next().unwrap_or(Expr::Float(0.0));
            Some(call("isclose", vec![first, second, relative, absolute]))
        }
    })
}

/// 改写后会调用的内建函数，生成器按这个把它们的 C 实现带上。
pub fn helpers(name: &str) -> &'static [&'static str] {
    match name.strip_prefix(MODULE) {
        Some("prod") => &["std/math:$prod_f64"],
        Some("fsum" | "dist") => &["std/math:$floats"],
        _ => &[],
    }
}

/// 报错里 `$log_base` 这类内建函数写成用户写的名字。
pub fn written_as(helper: &str) -> Option<&'static str> {
    Some(match helper {
        "$log_base" => "log",
        "$hypot_n" => "hypot",
        "$prod_f64" => "prod",
        "$floats" => "fsum",
        _ => return None,
    })
}

/// 看了类型才能定的写法。
pub fn rewrite(scope: &dyn Scope, name: &str, args: &[Expr]) -> Rewritten {
    let name = name.strip_prefix(MODULE)?;
    let float = |ty: Option<Type>| ty == Some(Type::Float);
    match (name, args) {
        ("prod", [xs, start]) => {
            if let Some(xs) = items(scope, xs) {
                return Some(Ok(call("prod", vec![xs, start.clone()])));
            }
            let floats = match xs {
                Expr::Array(items) => items.iter().any(|item| float(scope.owned_type(item))),
                xs => float(item_type(scope.owned_type(xs)?)),
            };
            if floats {
                return Some(Ok(call("$prod_f64", args.to_vec())));
            }
            float(scope.owned_type(start)).then(|| {
                Err("type mismatch: math.prod multiplies i64 items, but the start is an f64; write math.prod(float(x) for x in xs) to multiply them as f64".into())
            })
        }
        ("fsum", [xs]) => Some(Ok(call("fsum", vec![floats(scope, xs)?]))),
        ("dist", [p, q]) => {
            let (left, right) = (floats(scope, p), floats(scope, q));
            if left.is_none() && right.is_none() {
                return None;
            }
            let kept = |new: Option<Expr>, old: &Expr| new.unwrap_or_else(|| old.clone());
            Some(Ok(call("dist", vec![kept(left, p), kept(right, q)])))
        }
        _ => None,
    }
}

/// 元组、集合、字典里的数收成列表；已经是列表的不用收，是 None。
fn items(scope: &dyn Scope, xs: &Expr) -> Option<Expr> {
    let ty = scope.owned_type(xs)?;
    if matches!(ty, Type::Map(..)) {
        return listed(scope, xs);
    }
    if let Some(items) = tuple_items(scope, xs) {
        return Some(Expr::Array(items.into_iter().map(read).collect()));
    }
    // 函数返回的元组：先存下来，再一项一项地取。
    let Type::Record(id) = ty else {
        return None;
    };
    tuple_fields(id)?;
    let point = hidden(scope, "point");
    let kept = Instruction::Let(point.clone(), false, None, xs.clone());
    let count = tuple_fields(id)?.len();
    let items = (0..count).map(|i| place(&format!("{point}.{i}")));
    Some(block_value(vec![kept], Expr::Array(items.collect())))
}

/// `tuple_items` 给的是各项的借用；数字直接读出来。
fn read(item: Expr) -> Expr {
    match item {
        Expr::Borrow(path, _) => place(&path),
        Expr::BorrowIndex(path, index, field, _) => Expr::IndexField(path, index, field),
        item => item,
    }
}

/// 换成小数列表；已经是的不用换，是 None。
fn floats(scope: &dyn Scope, xs: &Expr) -> Option<Expr> {
    if matches!(xs, Expr::Array(_)) {
        return None;
    }
    if let Some(items) = items(scope, xs) {
        return Some(items);
    }
    let ints = scope.owned_type(xs)? == Type::List(Elem::Int);
    ints.then(|| call("$floats", vec![xs.clone()]))
}
