//! `f"{x:.2f}"` 里冒号后面的格式说明。
//!
//! 写法和意思都跟 Python 的 format spec 一样（只支持下面这些部分）：
//!
//! ```text
//! [[fill]align][sign][#][0][width][grouping][.precision][type]
//! align: '<' 左对齐、'>' 右对齐、'^' 居中
//! sign: '+' 正数也写符号、' ' 正数前留空格、'-' 默认
//! #: 进制前缀 0x、0o、0b（整数），或总写小数点（f64）
//! width: 最少占几列（不够时用 fill 补，默认空格）
//! grouping: ',' 或 '_' 千位分隔（十六、八、二进制每 4 位用 '_'）
//! .precision: f、e、% 是小数位数，g 是有效数字
//! type: 整数 d、x、X、o、b；f64 f、F、e、E、g、G、%；字符串 s
//! ```
//!
//! 数字还可以在宽度前面写 `0`（等价于 fill='0'、align='>'，零放在符号和前缀后面），
//! 用于 `f"{n:03}"`。
//!
//! Python 里 f64 的 `{x:.2}`（不写类型字母）是 2 位有效数字，不是 2 位小数。Zamak 不悄悄给出
//! 别的意思：这种写法报错，让用户写清 `.2f` 或 `.2g`。

use crate::compiler::Type;

/// 解析好的说明。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spec {
    /// 补白字符，默认空格。
    pub fill: char,
    /// 对齐方式；`None` 表示数字靠右、其他靠左。
    pub align: Option<char>,
    /// 符号：`+`、空格；`None` 是默认（只有负数写 `-`）。
    pub sign: Option<char>,
    /// `#`：整数写进制前缀，f64 总写小数点。
    pub alternate: bool,
    /// 最少占几列。
    pub width: usize,
    /// 千位分隔符 `,` 或 `_`。
    pub grouping: Option<char>,
    /// 宽度前的 `0`（没写对齐时）：数字补零，零放在符号与进制前缀后面，也参与千位分隔。
    pub zero: bool,
    /// 小数位数（g 是有效数字）。
    pub precision: Option<usize>,
    /// 类型字母。
    pub kind: Option<char>,
}

impl Spec {
    /// 要按数值本身格式化（不是先变成文本再补白）：写了类型字母、符号、`#` 或千位分隔。
    pub fn numeric(&self) -> bool {
        self.kind.is_some_and(|kind| kind != 's')
            || self.sign.is_some()
            || self.alternate
            || self.grouping.is_some()
    }
}

/// 解析说明；`Err` 里是给用户看的话。
pub fn parse(text: &str) -> Result<Spec, String> {
    let mut spec = Spec {
        fill: ' ',
        align: None,
        sign: None,
        alternate: false,
        width: 0,
        grouping: None,
        zero: false,
        precision: None,
        kind: None,
    };
    let chars: Vec<char> = text.chars().collect();
    let mut at = 0;
    let mut explicit_fill = false;
    // 对齐：`[fill]align`。fill 只能是单个字符，后面紧跟 `<`、`>`、`^`。
    if chars.len() >= 2 && matches!(chars[1], '<' | '>' | '^') {
        explicit_fill = true;
        if !chars[0].is_ascii() {
            return Err(format!(
                "unsupported format fill {:?}; the fill must be an ASCII character",
                chars[0]
            ));
        }
        spec.fill = chars[0];
        spec.align = Some(chars[1]);
        at = 2;
    } else if chars.first().is_some_and(|c| matches!(c, '<' | '>' | '^')) {
        spec.align = Some(chars[0]);
        at = 1;
    }
    match chars.get(at) {
        Some('+') | Some(' ') => {
            spec.sign = Some(chars[at]);
            at += 1;
        }
        Some('-') => at += 1,
        _ => {}
    }
    if chars.get(at) == Some(&'#') {
        spec.alternate = true;
        at += 1;
    }
    // 宽度前的 0：没写对齐时是补零、靠右（零放在符号后面）；写了对齐但没写填充字符时，
    // 填充字符是 0（同 Python：format(5, "<05") 是 50000）。
    if chars.get(at) == Some(&'0') {
        if spec.align.is_none() {
            spec.fill = '0';
            spec.align = Some('>');
            spec.zero = true;
        } else if !explicit_fill {
            spec.fill = '0';
        }
        at += 1;
    }
    let start = at;
    while chars.get(at).is_some_and(|c| c.is_ascii_digit()) {
        at += 1;
    }
    if at > start {
        let digits: String = chars[start..at].iter().collect();
        spec.width = digits
            .parse()
            .map_err(|_| format!("format width {digits} is too large"))?;
        if spec.width > 1024 {
            return Err(format!(
                "format width {digits} is too large; the limit is 1024"
            ));
        }
    }
    if let Some(&c @ (',' | '_')) = chars.get(at) {
        spec.grouping = Some(c);
        at += 1;
    }
    if chars.get(at) == Some(&'.') {
        at += 1;
        let start = at;
        while chars.get(at).is_some_and(|c| c.is_ascii_digit()) {
            at += 1;
        }
        if at == start {
            return Err(
                "write the number of decimals after the dot, such as {x:.2f} for two decimals"
                    .into(),
            );
        }
        let digits: String = chars[start..at].iter().collect();
        let precision: usize = digits
            .parse()
            .map_err(|_| format!("format precision {digits} is too large"))?;
        if precision > 17 {
            return Err(format!(
                "format precision {precision} is too large; an f64 has at most 17 digits"
            ));
        }
        spec.precision = Some(precision);
    }
    if let Some(&c) = chars.get(at) {
        if c.is_ascii_alphabetic() || c == '%' {
            if !"dxXobfFeEgG%s".contains(c) {
                return Err(match c {
                    'c' => "unsupported format type 'c'; write {chr(n)} for a character".into(),
                    _ => format!(
                        "unsupported format type {c:?}; use d, x, X, o or b for integers, f, e, g or % for f64, or s for strings"
                    ),
                });
            }
            spec.kind = Some(c);
            at += 1;
        }
    }
    if at != chars.len() {
        let rest: String = chars[at..].iter().collect();
        if let Some(width) = rest
            .strip_prefix('{')
            .and_then(|rest| rest.split('}').next())
        {
            return Err(format!(
                "unsupported format {rest:?}; for a width in a variable, write {{str(x).rjust({width})}} or {{str(x).ljust({width})}}"
            ));
        }
        return Err(format!(
            "unsupported format {rest:?}; write a width such as {{x:5}}, an alignment such as {{x:>5}}, or decimals such as {{x:.2f}}"
        ));
    }
    Ok(spec)
}

/// 检查说明与值的类型是否搭。数字的类型字母、符号、`#`、千位分隔只能用在对应的数上；
/// 对齐与宽度对所有类型都可以。
pub fn check(text: &str, ty: Type) -> Result<Spec, String> {
    let spec = parse(text)?;
    let float_kind = spec.kind.is_some_and(|k| "fFeEgG%".contains(k));
    let int_kind = spec.kind.is_some_and(|k| "dxXob".contains(k));
    match ty {
        Type::Float => {
            if int_kind {
                return Err(format!(
                    "the format type {} needs an integer; use f, e, g or % for an f64, or convert it with int(x)",
                    spec.kind.unwrap_or('d')
                ));
            }
            if spec.kind.is_none() {
                if let Some(p) = spec.precision {
                    return Err(format!(
                        "{{x:.{p}}} means {p} significant digits in Python; write {{x:.{p}f}} for {p} decimals or {{x:.{p}g}} for {p} significant digits"
                    ));
                }
            }
            if spec.kind == Some('s') {
                return Err("the format type s needs a string; use f, e, g or % for an f64".into());
            }
        }
        Type::Int => {
            if spec.precision.is_some() {
                return Err(
                    "only an f64 takes decimals in a format, such as {x:.2f}; drop the precision for other values"
                        .into(),
                );
            }
            if float_kind {
                return Err(format!(
                    "the format type {} needs an f64; convert the integer with f64(n) first",
                    spec.kind.unwrap_or('f')
                ));
            }
            if spec.kind == Some('s') {
                return Err(
                    "the format type s needs a string; use d, x, o or b for an integer".into(),
                );
            }
            let radix = spec.kind.is_some_and(|k| "xXob".contains(k));
            if spec.grouping == Some(',') && radix {
                return Err(
                    "use _ to group hexadecimal, octal or binary digits, such as {n:_x}".into(),
                );
            }
            if spec.alternate && !radix {
                return Err(
                    "# adds a 0x, 0o or 0b prefix, so it needs x, X, o or b, such as {n:#x}".into(),
                );
            }
        }
        // Python 的 `f"{True:>6}"` 是 `     1`：带说明时按整数显示。照做会让人意外，不照做又和
        // Python 不同，所以不收。
        Type::Bool => {
            return Err(
                "Python shows a bool as 1 or 0 when it has a format; write str(x) around it to align True or False, such as {str(x):>5}"
                    .into(),
            )
        }
        _ => {
            if let Some(p) = spec.precision {
                return Err(match ty {
                    Type::Owned | Type::Shared => format!(
                        "only an f64 takes decimals in a format, such as {{x:.2f}}; cut a string with a slice, such as {{s[:{p}]}}"
                    ),
                    _ => "only an f64 takes decimals in a format, such as {x:.2f}; drop the precision for other values"
                        .into(),
                });
            }
            if let Some(kind) = spec.kind.filter(|&k| k != 's') {
                return Err(format!(
                    "the format type {kind} needs a number; drop it for this value"
                ));
            }
            if spec.kind == Some('s') && !matches!(ty, Type::Owned | Type::Shared | Type::Mutable) {
                return Err("the format type s needs a string; drop it for this value".into());
            }
            if spec.numeric() {
                return Err(
                    "signs, # and thousands separators need a number; keep only the alignment and width for this value"
                        .into(),
                );
            }
        }
    }
    Ok(spec)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(fill: char, align: Option<char>, width: usize, precision: Option<usize>) -> Spec {
        Spec {
            fill,
            align,
            sign: None,
            alternate: false,
            width,
            grouping: None,
            zero: false,
            precision,
            kind: None,
        }
    }

    #[test]
    fn specs_parse_like_python() {
        assert_eq!(parse(">5").unwrap(), spec(' ', Some('>'), 5, None));
        assert_eq!(parse("*^7").unwrap(), spec('*', Some('^'), 7, None));
        // `03` 是补零、宽 3。
        assert_eq!(
            parse("03").unwrap(),
            Spec {
                zero: true,
                ..spec('0', Some('>'), 3, None)
            }
        );
        assert_eq!(parse("").unwrap(), spec(' ', None, 0, None));
        let full = parse("*>+#012,.3f").unwrap();
        assert_eq!(
            full,
            Spec {
                fill: '*',
                align: Some('>'),
                sign: Some('+'),
                alternate: true,
                width: 12,
                grouping: Some(','),
                zero: false,
                precision: Some(3),
                kind: Some('f'),
            }
        );
        assert_eq!(parse("08.3f").unwrap().width, 8);
        // 写了对齐时，0 只设填充字符；已经写了填充字符就不变。
        assert_eq!(parse("<05").unwrap(), spec('0', Some('<'), 5, None));
        assert_eq!(parse("*<05").unwrap(), spec('*', Some('<'), 5, None));
        assert_eq!(parse("_x").unwrap().grouping, Some('_'));
        assert_eq!(parse(" d").unwrap().sign, Some(' '));
    }

    #[test]
    fn bad_specs_say_what_to_write() {
        let error = parse("q").unwrap_err();
        assert!(error.contains("unsupported format type 'q'"), "{error}");
        let error = parse(".").unwrap_err();
        assert!(error.contains("decimals after the dot"), "{error}");
        let error = parse("5fx").unwrap_err();
        assert!(error.contains("unsupported format \"x\""), "{error}");
    }

    #[test]
    fn specs_must_fit_the_value() {
        assert!(check(".2f", Type::Float).is_ok());
        assert!(check(",.1%", Type::Float).is_ok());
        assert!(check("#010x", Type::Int).is_ok());
        assert!(check(">5", Type::Owned).is_ok());
        let error = check(".2", Type::Float).unwrap_err();
        assert!(
            error.contains("{x:.2} means 2 significant digits in Python"),
            "{error}"
        );
        let error = check(".2f", Type::Int).unwrap_err();
        assert!(error.contains("only an f64"), "{error}");
        let error = check("f", Type::Int).unwrap_err();
        assert!(error.contains("convert the integer with f64(n)"), "{error}");
        let error = check("d", Type::Float).unwrap_err();
        assert!(error.contains("needs an integer"), "{error}");
        let error = check(",x", Type::Int).unwrap_err();
        assert!(error.contains("use _ to group"), "{error}");
        let error = check("#d", Type::Int).unwrap_err();
        assert!(error.contains("0x, 0o or 0b prefix"), "{error}");
        let error = check("+", Type::Owned).unwrap_err();
        assert!(error.contains("need a number"), "{error}");
        let error = check(">5", Type::Bool).unwrap_err();
        assert!(error.contains("write str(x) around it"), "{error}");
    }
}
