//! 复合值（字符串、结构体、枚举、列表、字典）的深复制、相等与打印。
//! 每种类型生成四个 C 函数：`copyX`（深复制）、`eqX`（逐项相等）、`showX`（追加文本）、
//! `textX`（返回新字符串）。一个目标文件只要用到其中任何一种，就为它的全部结构体与容器生成。
use super::{ctype, key_pointer, list_suffix, map_name};
use crate::compiler::{
    compared_by_items, item_order, option_inner, own_comparison, record_id, tuple_fields, tuple_id,
    Elem, ItemOrder, Module, Type,
};
use std::collections::BTreeSet;

/// 文本拼接与基本值的显示，逐字同 Python：布尔是 `True`/`False`，字符串在容器与结构体里写成
/// `repr` 的样子（单引号优先，不可打印的字符写成转义）。
pub const PRELUDE: &str = r#"static size_t zam_room(size_t n) { size_t c = 16; while (c < n) { if (c > SIZE_MAX / 2) return n; c *= 2; } return c; }
// 只用于从空串开始拼出来的文本：容量总是 zam_room(len)，按 2 倍增长。
static void zam_append(S *out, const void *p, size_t n) {
    unsigned char *q;
    if (!n) return;
    if (n > SIZE_MAX - out->len) { fputs("zam: allocation failed\n", stderr); exit(1); }
    if (!out->data || zam_room(out->len + n) != zam_room(out->len)) {
        q = (unsigned char*)realloc(out->data, zam_room(out->len + n));
        if (!q) { fputs("zam: allocation failed\n", stderr); exit(1); }
        out->data = q;
    }
    memcpy(out->data + out->len, p, n);
    out->len += n;
    out->chars = 0;
}
static void zam_show_int(S *out, int64_t v) { char b[32]; int n = snprintf(b, sizeof b, "%" PRId64, v); zam_append(out, b, (size_t)n); }
static void zam_show_f64(S *out, double v) { char b[48]; size_t n = zam_f64_text(v, b); zam_append(out, b, n); }
static void zam_show_bool(S *out, int v) { if (v) zam_append(out, "True", 4); else zam_append(out, "False", 5); }
// Python 的 str.isprintable()：控制字符、格式字符、私用区和空格以外的空白不可打印。
static int zam_printable(int64_t c) {
    if (c < 0x7f) return c >= 0x20;
    if (c < 0xa1 || c == 0xad) return 0;
    if (c < 0x600) return 1;
    return !(c <= 0x605 || c == 0x61c || c == 0x6dd || c == 0x70f || c == 0x890 || c == 0x891 || c == 0x8e2 || c == 0x1680 || c == 0x180e
        || (c >= 0x2000 && c <= 0x200f) || (c >= 0x2028 && c <= 0x202f) || (c >= 0x205f && c <= 0x206f) || c == 0x3000
        || (c >= 0xe000 && c <= 0xf8ff) || c == 0xfeff || (c >= 0xfff0 && c <= 0xfffb) || c == 0xfffe || c == 0xffff
        || c == 0x110bd || c == 0x110cd || (c >= 0x13430 && c <= 0x1343f) || (c >= 0x1bca0 && c <= 0x1bca3) || (c >= 0x1d173 && c <= 0x1d17a) || c >= 0xe0000);
}
// 一个字符的转义：\\、\n、引号，或者 \xNN、\uNNNN、\UNNNNNNNN。返回 0 表示原样写。
static int zam_show_escape(S *out, int64_t c, char quote) {
    char e[12]; int n;
    if (c == quote || c == '\\') { e[0] = '\\'; e[1] = (char)c; n = 2; }
    else if (c == '\n') { e[0] = '\\'; e[1] = 'n'; n = 2; }
    else if (c == '\r') { e[0] = '\\'; e[1] = 'r'; n = 2; }
    else if (c == '\t') { e[0] = '\\'; e[1] = 't'; n = 2; }
    else if (zam_printable(c)) return 0;
    else if (c < 0x100) n = snprintf(e, sizeof e, "\\x%02x", (unsigned)c);
    else if (c < 0x10000) n = snprintf(e, sizeof e, "\\u%04x", (unsigned)c);
    else n = snprintf(e, sizeof e, "\\U%08x", (unsigned)c);
    zam_append(out, e, (size_t)n);
    return 1;
}
static char zam_show_quote(const unsigned char *p, size_t n) {
    return n && memchr(p, '\'', n) && !memchr(p, '"', n) ? '"' : '\'';
}
static void zam_show_str(S *out, S *s) {
    size_t i = 0, from = 0, step; int64_t c = 0;
    char quote = zam_show_quote(s->data, s->len);
    zam_append(out, &quote, 1);
    while (i < s->len) {
        step = zam_utf8_next(s->data + i, s->len - i, &c);
        if (!step) { step = 1; c = '?'; }
        if (c == quote || c == '\\' || !zam_printable(c)) {
            zam_append(out, s->data + from, i - from);
            zam_show_escape(out, c, quote);
            from = i + step;
        }
        i += step;
    }
    zam_append(out, s->data + from, i - from);
    zam_append(out, &quote, 1);
}
static void zam_show_bytes(S *out, const uint8_t *p, size_t n) {
    size_t i;
    char quote = zam_show_quote(p, n);
    zam_append(out, "b", 1);
    zam_append(out, &quote, 1);
    for (i = 0; i < n; i++) {
        if (p[i] < 0x7f) { if (!zam_show_escape(out, p[i], quote)) zam_append(out, p + i, 1); }
        else { char e[8]; zam_append(out, e, (size_t)snprintf(e, sizeof e, "\\x%02x", (unsigned)p[i])); }
    }
    zam_append(out, &quote, 1);
}
"#;

/// 复制一份 `*ptr`：标量按值，字符串与复合值深复制。
pub fn copy(ty: Type, ptr: &str) -> String {
    match ty {
        Type::Int | Type::Float | Type::Bool | Type::Func(_) | Type::FuncRef(_) => {
            format!("(*{ptr})")
        }
        Type::Owned => format!("copy({ptr})"),
        _ => format!("copy{}({ptr})", ctype(ty)),
    }
}

/// `*a` 与 `*b` 是否相等。浮点按 IEEE 754，NaN 与自己不相等。
pub fn equal(ty: Type, a: &str, b: &str) -> String {
    match ty {
        Type::Int | Type::Float | Type::Bool => format!("(*{a} == *{b})"),
        // 函数值：同一个函数、同一个环境才相等。
        Type::Func(_) | Type::FuncRef(_) => {
            format!("(({a})->call == ({b})->call && ({a})->env == ({b})->env)")
        }
        Type::Owned => format!("string_equal({a}, {b})"),
        _ => format!("eq{}({a}, {b})", ctype(ty)),
    }
}

/// 元组或列表 `*a op *b`（`<`、`<=`、`>`、`>=`）：调用 `ord<类型>`（见 `items_order`）。
pub fn order(ty: Type, a: &str, b: &str, op: &str) -> String {
    let code = ORDER_OPS.iter().position(|o| *o == op).unwrap_or(0);
    format!("ord{}({a}, {b}, {code})", ctype(ty))
}

/// `ord<类型>` 的第三个参数：运算符在这里的下标。
const ORDER_OPS: [&str; 4] = ["<", "<=", ">", ">="];

/// 一个值 `*a op *b`。用到结构体的运算符方法时，它的原型写进 `protos`。
pub fn compare(
    module: &Module,
    item: Type,
    op: &str,
    a: &str,
    b: &str,
    protos: &mut String,
) -> String {
    match item_order(&module.structs, &module.functions, item, op) {
        Some(ItemOrder::Scalar) => format!("*{a} {op} *{b}"),
        Some(ItemOrder::Text) => format!("string_compare({a}, {b}) {op} 0"),
        Some(ItemOrder::Items) => order(item, a, b, op),
        Some(ItemOrder::Method(name, swapped)) => {
            let (a, b) = if swapped { (b, a) } else { (a, b) };
            method_call(&name, item, a, b, protos)
        }
        // 检查器不让这样的项参与比较。
        None => "0".into(),
    }
}

/// 结构体的比较方法 `a.name(b)` 的 C 调用。
fn method_call(name: &str, ty: Type, a: &str, b: &str, protos: &mut String) -> String {
    let symbol: String = name.bytes().map(|b| format!("{b:02x}")).collect();
    let t = ctype(ty);
    protos.push_str(&format!("int f{symbol}({t}* p0, {t}* p1);\n"));
    format!("f{symbol}({a}, {b})")
}

/// 元组和列表的 `ord<类型>`。同 Python：先用 `==` 找到第一处不同的项，再对这一项做比较；全部相等时
/// 元组只有 `<=` 和 `>=` 为真，列表比长度。所以 `(nan, 1) < (nan, 2)` 是 false（NaN 与自己不相等，
/// 比较就停在第一项），和 Python 一样；不能写成“先比小于、再比大于”。
fn items_order(module: &Module, ty: Type, protos: &mut String, defs: &mut String) {
    let t = ctype(ty);
    protos.push_str(&format!("static int ord{t}({t} *a, {t} *b, int op);\n"));
    let mut decide = |item: Type, a: &str, b: &str| {
        let mut cases = String::new();
        for (code, op) in ORDER_OPS.iter().enumerate() {
            let test = compare(module, item, op, a, b, protos);
            cases.push_str(&format!("case {code}: return {test}; "));
        }
        let same = equal(item, a, b);
        format!("if (!{same}) switch (op) {{ {cases}default: return 0; }} ")
    };
    let body = match ty {
        Type::List(elem) => format!(
            "size_t i; for (i = 0; i < a->len && i < b->len; i++) {{ {}}} switch (op) {{ case 0: return a->len < b->len; case 1: return a->len <= b->len; case 2: return a->len > b->len; default: return a->len >= b->len; }}",
            decide(elem.ty(), "&a->data[i]", "&b->data[i]")
        ),
        _ => {
            let items = tuple_id(ty).and_then(tuple_fields).unwrap_or_default();
            let mut body = String::new();
            for (i, item) in items.into_iter().enumerate() {
                body.push_str(&decide(item, &format!("&a->m{i}"), &format!("&b->m{i}")));
            }
            body + "return op == 1 || op == 3;"
        }
    };
    defs.push_str(&format!(
        "static int ord{t}({t} *a, {t} *b, int op) {{ {body} }}\n"
    ));
}

/// 把 `*ptr` 的显示文本追加到 `out`。
fn show(ty: Type, out: &str, ptr: &str) -> String {
    match ty {
        Type::Int => format!("zam_show_int({out}, *{ptr});"),
        Type::Float => format!("zam_show_f64({out}, *{ptr});"),
        Type::Bool => format!("zam_show_bool({out}, *{ptr});"),
        Type::Owned => format!("zam_show_str({out}, {ptr});"),
        Type::Func(_) | Type::FuncRef(_) => format!("(void){ptr}; {}", text(out, "<fn>")),
        _ => format!("show{}({out}, {ptr});", ctype(ty)),
    }
}

/// 追加一段固定文本；每个字节都写成 `\xNN`，名字里有非 ASCII 字符也不受源码编码影响。
fn text(out: &str, value: &str) -> String {
    let bytes: String = value.bytes().map(|b| format!("\\x{b:02x}")).collect();
    format!("zam_append({out}, \"{bytes}\", {});", value.len())
}

/// 显示文本（新字符串）的 C 表达式：容器与结构体里的字符串加引号，顶层字符串原样。
pub fn text_call(ty: Type, ptr: &str) -> String {
    format!("text{}({ptr})", ctype(ty))
}

fn shared(ty: Type, protos: &mut String, defs: &mut String, body: (String, String, String)) {
    shared_text(ty, protos, defs, body, "");
}

/// `text` 是单独打印时和 `showX` 不同的情况：先处理好，提前返回。
fn shared_text(
    ty: Type,
    protos: &mut String,
    defs: &mut String,
    body: (String, String, String),
    text: &str,
) {
    let t = ctype(ty);
    protos.push_str(&format!(
        "static {t} copy{t}({t} *p);\nstatic int eq{t}({t} *a, {t} *b);\nstatic void show{t}(S *out, {t} *p);\nstatic S text{t}({t} *p);\n"
    ));
    let (copy_body, eq_body, show_body) = body;
    defs.push_str(&format!(
        "static {t} copy{t}({t} *p) {{ {copy_body} }}\nstatic int eq{t}({t} *a, {t} *b) {{ {eq_body} }}\nstatic void show{t}(S *out, {t} *p) {{ {show_body} }}\nstatic S text{t}({t} *p) {{ S out = {{0}}; {text}show{t}(&out, p); return out; }}\n"
    ));
}

/// 结构体自己的显示方法 `fn __str__(&self) -> string` 的 C 名字；没有时返回 None。
pub fn custom_text(module: &Module, name: &str) -> Option<String> {
    let method = format!("{name}.__str__");
    let function = module.functions.get(&method)?;
    let fits = function.generics.is_empty()
        && function.error.is_none()
        && function.result == Type::Owned
        && matches!(function.params.as_slice(), [(_, Type::RecordRef(_, false))]);
    fits.then(|| {
        let hex: String = method.bytes().map(|b| format!("{b:02x}")).collect();
        format!("f{hex}")
    })
}

/// 结构体或枚举的四个函数。枚举只复制、比较和显示选中变体的数据。
fn record(module: &Module, name: &str, protos: &mut String, defs: &mut String) {
    let structure = &module.structs[name];
    let id = record_id(name);
    // 接口值：显示里面的具体值；相等是同一个值；检查器不让复制，这里的复制只是兜底。
    if structure.interface {
        shared(
            Type::Record(id),
            protos,
            defs,
            (
                "(void)p; zam_panic_one(\"an interface value cannot be copied\"); exit(1);".into(),
                "return a->data == b->data;".into(),
                "if (p->data) p->vt->show(out, p->data);".into(),
            ),
        );
        return;
    }
    // C 句柄：比较指针；检查器不让复制，这里的复制只是兜底；显示成 `Db(<C handle>)`。
    if structure.handle.is_some() {
        let short = name.rsplit(':').next().unwrap_or(name);
        shared(
            Type::Record(id),
            protos,
            defs,
            (
                "(void)p; zam_panic_one(\"a C handle cannot be copied\"); exit(1);".into(),
                "return a->m0 == b->m0;".into(),
                format!("(void)p; {}", text("out", &format!("{short}(<C handle>)"))),
            ),
        );
        return;
    }
    let short = name.rsplit(':').next().unwrap_or(name);
    // 泛型实例 `Maybe[Int]` 显示成模板名 `Maybe`，与源码里的写法一致。
    let short = if short.starts_with('(') {
        short
    } else {
        short.split('[').next().unwrap_or(short)
    };
    let fields = &structure.fields;
    let mut copy_body = format!("R{id} out; memset(&out, 0, sizeof out); ");
    let mut eq_body = String::new();
    let mut show_body = String::new();
    if short.starts_with('(') {
        // 元组按位置显示：`(1, 'a')`，只有一项时是 `(1,)`。
        eq_body.push_str("return 1");
        show_body.push_str(&text("out", "("));
        for (i, (_, ty)) in fields.iter().enumerate() {
            copy_body.push_str(&format!("out.m{i} = {}; ", copy(*ty, &format!("&p->m{i}"))));
            eq_body.push_str(&format!(
                " && {}",
                equal(*ty, &format!("&a->m{i}"), &format!("&b->m{i}"))
            ));
            if i > 0 {
                show_body.push_str(&text("out", ", "));
            }
            show_body.push_str(&show(*ty, "out", &format!("&p->m{i}")));
        }
        eq_body.push(';');
        show_body.push_str(&text("out", if fields.len() == 1 { ",)" } else { ")" }));
    } else if structure.variants.is_empty() {
        eq_body.push_str("return 1");
        show_body.push_str(&text("out", &format!("{short}(")));
        for (i, (field, ty)) in fields.iter().enumerate() {
            copy_body.push_str(&format!("out.m{i} = {}; ", copy(*ty, &format!("&p->m{i}"))));
            eq_body.push_str(&format!(
                " && {}",
                equal(*ty, &format!("&a->m{i}"), &format!("&b->m{i}"))
            ));
            let label = if i == 0 {
                format!("{field}=")
            } else {
                format!(", {field}=")
            };
            show_body.push_str(&text("out", &label));
            show_body.push_str(&show(*ty, "out", &format!("&p->m{i}")));
        }
        eq_body.push(';');
        show_body.push_str(&text("out", ")"));
    } else {
        copy_body.push_str("out.m0 = p->m0; ");
        eq_body.push_str("if (a->m0 != b->m0) return 0; ");
        for (tag, (variant, first, count)) in structure.variants.iter().enumerate() {
            let payload = *first..first + count;
            copy_body.push_str(&format!("if (p->m0 == {tag}) {{ "));
            eq_body.push_str(&format!("if (a->m0 == {tag}) return 1"));
            show_body.push_str(&format!("if (p->m0 == {tag}) {{ "));
            show_body.push_str(&text("out", &format!("{short}.{variant}")));
            if *count > 0 {
                show_body.push_str(&text("out", "("));
            }
            for i in payload {
                let ty = fields[i].1;
                copy_body.push_str(&format!("out.m{i} = {}; ", copy(ty, &format!("&p->m{i}"))));
                eq_body.push_str(&format!(
                    " && {}",
                    equal(ty, &format!("&a->m{i}"), &format!("&b->m{i}"))
                ));
                if i > *first {
                    show_body.push_str(&text("out", ", "));
                }
                show_body.push_str(&show(ty, "out", &format!("&p->m{i}")));
            }
            if *count > 0 {
                show_body.push_str(&text("out", ")"));
            }
            copy_body.push_str("} ");
            eq_body.push_str("; ");
            show_body.push_str("} ");
        }
        eq_body.push_str("return 1;");
    }
    copy_body.push_str("return out;");
    // Option 显示成里面的值或者 `None`，同 Python；单独打印字符串时不加引号。里面还是 Option 时照旧写
    // `Option.Some(None)`，否则分不清是哪一层没有值。
    let mut alone = String::new();
    if let Some(inner) = option_inner(Type::Record(id)) {
        let (_, value, _) = structure.variants[0];
        if option_inner(inner).is_none() {
            show_body = format!(
                "if (p->m0) {{ {} }} else {{ {} }}",
                text("out", "None"),
                show(inner, "out", &format!("&p->m{value}"))
            );
        } else {
            show_body = show_body.replacen(&text("out", "Option.None"), &text("out", "None"), 1);
        }
        if inner == Type::Owned {
            alone = format!(
                "if (!p->m0) {{ zam_append(&out, p->m{value}.data, p->m{value}.len); return out; }} "
            );
        }
    }
    // 定义了 `fn __str__(&self) -> string` 的结构体或枚举：显示文本由它决定，println、str() 和
    // f"{x}" 都用它（同 Python）。方法的定义在函数原型之后，这里先声明一次。
    if let Some(symbol) = custom_text(module, name) {
        protos.push_str(&format!("S {symbol}(R{id}* p0);\n"));
        show_body = format!("S s = {symbol}(p); zam_append(out, s.data, s.len); drop(&s);");
    }
    // 定义了 `fn __eq__(&self, other: &Self) -> bool`：列表、元组、字典里的值也按它比较，同 Python。
    if let Some(method) = own_comparison(&module.structs, &module.functions, id, "__eq__") {
        let call = method_call(&method, Type::Record(id), "a", "b", protos);
        eq_body = format!("return {call};");
    }
    shared_text(
        Type::Record(id),
        protos,
        defs,
        (copy_body, eq_body, show_body),
        &alone,
    );
}

fn list(elem: Elem, protos: &mut String, defs: &mut String) {
    let l = list_suffix(elem);
    let ty = elem.ty();
    let copy_body = format!(
        "{l} out = {{0}}; size_t i; for (i = 0; i < p->len; i++) push{l}(&out, {}); return out;",
        copy(ty, "&p->data[i]")
    );
    let eq_body = format!(
        "size_t i; if (a->len != b->len) return 0; for (i = 0; i < a->len; i++) if (!{}) return 0; return 1;",
        equal(ty, "&a->data[i]", "&b->data[i]")
    );
    let show_body = if elem == Elem::Byte {
        "zam_show_bytes(out, p->data, p->len);".to_owned()
    } else {
        format!(
            "size_t i; {} for (i = 0; i < p->len; i++) {{ if (i) {} {} }} {}",
            text("out", "["),
            text("out", ", "),
            show(ty, "out", "&p->data[i]"),
            text("out", "]")
        )
    };
    shared(
        Type::List(elem),
        protos,
        defs,
        (copy_body, eq_body, show_body),
    );
}

/// 字典按插入顺序复制与显示；相等与顺序无关（同 Python 的 dict）：条目数相同、每个键的值相等。
fn map(key: Elem, value: Elem, protos: &mut String, defs: &mut String) {
    let m = map_name(key, value);
    let key_arg = if key_pointer(key) {
        "&e->key"
    } else {
        "e->key"
    };
    let copy_body = format!(
        "{m} out = {{0}}; size_t i; for (i = 0; i < p->len; i++) {{ E{m} *e = &p->entries[i]; if (e->live) set{m}(&out, {key_arg}, {}); }} return out;",
        copy(value.ty(), "&e->value")
    );
    let eq_body = format!(
        "size_t i; int64_t at; if (a->count != b->count) return 0; for (i = 0; i < a->len; i++) {{ E{m} *e = &a->entries[i]; if (!e->live) continue; at = find{m}(b, {key_arg}, e->hash); if (at < 0 || !{}) return 0; }} return 1;",
        equal(value.ty(), "&e->value", "&b->entries[at].value")
    );
    // 集合照 Python 显示：`{1, 2}`，空集合是 `set()`。
    let show_body = if value == crate::compiler::SET {
        format!(
            "size_t i; int first = 1; if (!p->count) {{ {} return; }} {} for (i = 0; i < p->len; i++) {{ E{m} *e = &p->entries[i]; if (!e->live) continue; if (!first) {} first = 0; {} }} {}",
            text("out", "set()"),
            text("out", "{"),
            text("out", ", "),
            show(key.ty(), "out", "&e->key"),
            text("out", "}")
        )
    } else {
        format!(
            "size_t i; int first = 1; {} for (i = 0; i < p->len; i++) {{ E{m} *e = &p->entries[i]; if (!e->live) continue; if (!first) {} first = 0; {} {} {} }} {}",
            text("out", "{"),
            text("out", ", "),
            show(key.ty(), "out", "&e->key"),
            text("out", ": "),
            show(value.ty(), "out", "&e->value"),
            text("out", "}")
        )
    };
    shared(
        Type::Map(key, value),
        protos,
        defs,
        (copy_body, eq_body, show_body),
    );
}

/// 一个目标文件里全部结构体与容器的复制、相等与显示函数：先给原型（它们互相调用），再给定义。
pub fn functions(
    module: &Module,
    records: &[String],
    ordered: &BTreeSet<Type>,
    lists: &[Elem],
    maps: &[(Elem, Elem)],
) -> String {
    let mut protos = String::new();
    let mut defs = String::new();
    for name in records {
        record(module, name, &mut protos, &mut defs);
    }
    // 比较过的元组和列表，连同里面的元组和列表（`ord<类型>` 递归调用它们的）。
    let mut pending: Vec<Type> = ordered.iter().copied().collect();
    let mut done = BTreeSet::new();
    while let Some(ty) = pending.pop() {
        if !compared_by_items(ty) || !done.insert(ty) {
            continue;
        }
        match ty {
            Type::List(elem) => pending.push(elem.ty()),
            _ => pending.extend(tuple_id(ty).and_then(tuple_fields).unwrap_or_default()),
        }
        items_order(module, ty, &mut protos, &mut defs);
    }
    for elem in lists {
        list(*elem, &mut protos, &mut defs);
    }
    for (key, value) in maps {
        map(*key, *value, &mut protos, &mut defs);
    }
    format!("{PRELUDE}{protos}{defs}")
}
