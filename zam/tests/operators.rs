mod common;

use common::Case;
use std::process::Output;

fn stdout(output: &Output) -> String {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).replace("\r\n", "\n")
}

fn rejected(output: &Output, message: &str, source: &str) {
    assert!(!output.status.success(), "accepted {source}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains(message), "{source}: {stderr}");
}

#[test]
fn structs_define_operators_as_python_does() {
    let case = Case::new("operators", "example");
    let output = case.run(include_str!("../../examples/structs/operators.zm"));
    assert_eq!(
        stdout(&output),
        "Vec2(x=4.0, y=7.0)\nVec2(x=2.0, y=3.0)\nVec2(x=8.0, y=14.0)\nVec2(x=-1.0, y=-2.0)\nVec2(x=4.0, y=7.0)\n4150\nTrue\nTrue\nTrue\n¥41.50\ntaxi: ¥23.00\n[¥18.50, ¥23.00]\n"
    );
}

#[test]
fn structs_without_operator_methods_say_what_to_define() {
    let case = Case::new("operators", "rejected");
    let point = "struct P:\n    x: i64\n";
    for (body, message) in [
        (
            "    println(P(x: 1) - P(x: 2))",
            "- needs numbers; define fn __sub__(&self, other: ...) in the struct to use -",
        ),
        (
            "    println(P(x: 1) < P(x: 2))",
            "define fn __lt__(&self, other: ...) in the struct to use <",
        ),
        // 左边是数字、右边的结构体没有 __rsub__：说出要定义的反射方法。
        (
            "    let a = P(x: 1)\n    let b = 5 - a",
            "define fn __rsub__(&self, other: ...) in the struct to use - with it on the right",
        ),
    ] {
        let source = format!("{point}fn main():\n{body}\n");
        rejected(&case.run(&source), message, &source);
    }
    // 方法的参数类型照常检查：给 &P 传了 5。
    let source = "struct P:\n    x: i64\n\n    fn __add__(&self, other: &P) -> P:\n        P(x: self.x + other.x)\nfn main():\n    println(P(x: 1) + 5)\n";
    rejected(
        &case.run(source),
        "this value is i64, but P is expected",
        source,
    );
    // 没定义 __eq__ 的结构体照旧逐项比较。
    let output = case.run("struct P:\n    x: i64\nfn main():\n    println(P(x: 1) == P(x: 1))\n    println(P(x: 1) != P(x: 1))\n");
    assert_eq!(stdout(&output), "True\nFalse\n");
}

#[test]
fn reflected_and_overloaded_operator_methods() {
    // Python tries the right operand's __rmul__ when the left one can't take it,
    // and a struct can define one __mul__ per operand type (#17).
    let case = Case::new("operators", "reflected");
    let source = r#"struct V:
    x: f64
    y: f64

    fn __mul__(&self, k: f64) -> V:
        V(x: self.x * k, y: self.y * k)

    fn __mul__(&self, other: &V) -> f64:
        self.x * other.x + self.y * other.y

    fn __rmul__(&self, k: f64) -> V:
        V(x: self.x * k, y: self.y * k)

    fn __radd__(&self, k: i64) -> V:
        V(x: self.x + f64(k), y: self.y + f64(k))

    fn __gt__(&self, k: f64) -> bool:
        self.x > k

fn main():
    let v = V(x: 1.0, y: 2.0)
    println(v * 2.0)
    println(v * v)
    println(3.0 * v)
    println(2 * v)
    println(1 + v)
    println(0.5 < v)
    println(1.5 < v)
    println(2.0 * v * v)
    let vs = [V(x: 1.0, y: 0.0)]
    println(10.0 * vs[0])
"#;
    assert_eq!(
        stdout(&case.run(source)),
        "V(x=2.0, y=4.0)\n5.0\nV(x=3.0, y=6.0)\nV(x=2.0, y=4.0)\nV(x=2.0, y=3.0)\nTrue\nFalse\n10.0\nV(x=10.0, y=0.0)\n"
    );
    // Two overloads that take the same operand type are ambiguous.
    let source = "struct V:\n    x: f64\n\n    fn __mul__(&self, k: f64) -> V:\n        V(x: self.x * k)\n\n    fn __mul__(&self, k: f64) -> f64:\n        self.x * k\nfn main():\n    println(V(x: 1.0) * 2.0)\n";
    rejected(
        &case.run(source),
        "error[ZM204]: duplicate method V.__mul__: two versions take f64; each version of an operator method must take a different type",
        source,
    );
    // Only operator methods can share a name.
    let source = "struct V:\n    x: f64\n\n    fn scale(&self, k: f64) -> f64:\n        self.x * k\n\n    fn scale(&self, k: i64) -> f64:\n        self.x\nfn main():\n    println(V(x: 1.0).scale(2.0))\n";
    rejected(&case.run(source), "duplicate method", source);
}

/// `len(x)`、`v in x` 调用结构体的 `__len__`、`__contains__`，同 Python；自己取名 `len`、`contains` 也行。
#[test]
fn len_and_in_call_the_structs_methods() {
    let case = Case::new("operators", "containers");
    for (len, contains) in [("__len__", "__contains__"), ("len", "contains")] {
        let output = case.run(&format!(
            "struct Bag:\n    items: [i64]\n    fn {len}(&self) -> i64: len(self.items)\n    fn {contains}(&self, item: i64) -> bool: item in self.items\nfn main():\n    let bag = Bag([1, 2, 3])\n    print(len(bag), 2 in bag, 9 in bag, 9 not in bag)\n"
        ));
        // 与 CPython 3.13 对同一段程序的输出相同。
        assert_eq!(
            String::from_utf8_lossy(&output.stdout),
            "3 True False True\n",
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}
