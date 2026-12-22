//! Python `json` (C-JSON-1…8). Every reader goes through `loads*`, every writer through `dumps`; nobody calls
//! `serde_json::to_string` for output.

use crate::err::QErr;
use crate::text;
pub use serde_json::{Map, Number, Value};

/// Options of `json.dumps` (the 16 option sets of the tree map onto these four fields).
#[derive(Debug, Clone, Copy)]
pub struct Opts {
    /// `ensure_ascii` (Python default true, C-JSON-2).
    pub ensure_ascii: bool,
    /// `indent=N`; `Some(0)` = newlines without spaces, as Python.
    pub indent: Option<usize>,
    /// `sort_keys` (code-point order, C-JSON-3).
    pub sort_keys: bool,
    /// `separators=(",", ":")` (C-JSON-1).
    pub compact: bool,
}

impl Default for Opts {
    fn default() -> Self {
        Self { ensure_ascii: true, indent: None, sort_keys: false, compact: false }
    }
}

impl Opts {
    /// `ensure_ascii=False`, the most common set (112 sites).
    pub const fn utf8() -> Self {
        Self { ensure_ascii: false, indent: None, sort_keys: false, compact: false }
    }
    pub const fn indent(mut self, n: usize) -> Self {
        self.indent = Some(n);
        self
    }
    pub const fn sorted(mut self) -> Self {
        self.sort_keys = true;
        self
    }
    pub const fn compact(mut self) -> Self {
        self.compact = true;
        self
    }
}

/// Build an object in the written order: `obj!{"a" => 1, "b" => "x"}` (C-JSON-8).
#[macro_export]
macro_rules! obj {
    () => { $crate::pyjson::Value::Object($crate::pyjson::Map::new()) };
    ($($k:expr => $v:expr),+ $(,)?) => {{
        let mut m = $crate::pyjson::Map::new();
        $( m.insert(::std::string::String::from($k), $crate::pyjson::Value::from($v)); )+
        $crate::pyjson::Value::Object(m)
    }};
}

/// `json.loads(str)`: a BOM is refused, as Python does on `str` (C-EOL-5). `NaN` / `Infinity` and integers beyond
/// 64 bits are not representable (C-JSON-4, C-JSON-7): they fail here; a golden case that shows one.
pub fn loads(s: &str) -> Result<Value, QErr> {
    if s.starts_with('\u{feff}') {
        return Err(QErr::failed("Unexpected UTF-8 BOM (decode using utf-8-sig)"));
    }
    serde_json::from_str(s).map_err(|e| QErr::failed(format!("JSONDecodeError: {e}")))
}

/// `json.loads(bytes)`: UTF-8, a leading BOM accepted (Measured: Python accepts it on bytes).
pub fn loads_bytes(b: &[u8]) -> Result<Value, QErr> {
    let b = b.strip_prefix(b"\xef\xbb\xbf").unwrap_or(b);
    let s = std::str::from_utf8(b).map_err(|e| QErr::failed(format!("UnicodeDecodeError: {e}")))?;
    loads(s)
}

/// `json.load(open(path, encoding="utf-8"))`: strict UTF-8, BOM refused.
pub fn load_file(path: &std::path::Path) -> Result<Value, QErr> {
    let raw = std::fs::read(path)?;
    let s = String::from_utf8(raw).map_err(|e| QErr::failed(format!("UnicodeDecodeError: {e}")))?;
    loads(&s)
}

/// `json.loads(f.read().decode("utf-8-sig"))` (the common config reader): BOM dropped.
pub fn load_file_sig(path: &std::path::Path) -> Result<Value, QErr> {
    loads_bytes(&std::fs::read(path)?)
}

/// `json.dumps(value, …)` (C-JSON-1…6). No newline at the end.
pub fn dumps(v: &Value, o: Opts) -> String {
    let mut out = String::new();
    write_value(&mut out, v, o, 0);
    out
}

fn item_sep(o: Opts) -> &'static str {
    if o.compact || o.indent.is_some() { "," } else { ", " }
}

fn key_sep(o: Opts) -> &'static str {
    if o.compact { ":" } else { ": " }
}

fn newline(out: &mut String, o: Opts, level: usize) {
    if let Some(n) = o.indent {
        out.push('\n');
        out.push_str(&" ".repeat(n * level));
    }
}

fn write_value(out: &mut String, v: &Value, o: Opts, level: usize) {
    match v {
        Value::Null => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Number(n) => out.push_str(&number(n)),
        Value::String(s) => write_str(out, s, o.ensure_ascii),
        Value::Array(a) => {
            if a.is_empty() {
                out.push_str("[]");
                return;
            }
            out.push('[');
            for (i, x) in a.iter().enumerate() {
                if i > 0 {
                    out.push_str(item_sep(o));
                }
                newline(out, o, level + 1);
                write_value(out, x, o, level + 1);
            }
            newline(out, o, level);
            out.push(']');
        }
        Value::Object(m) => {
            if m.is_empty() {
                out.push_str("{}");
                return;
            }
            let mut items: Vec<(&String, &Value)> = m.iter().collect();
            if o.sort_keys {
                items.sort_by(|a, b| a.0.cmp(b.0));
            }
            out.push('{');
            for (i, (k, x)) in items.iter().enumerate() {
                if i > 0 {
                    out.push_str(item_sep(o));
                }
                newline(out, o, level + 1);
                write_str(out, k, o.ensure_ascii);
                out.push_str(key_sep(o));
                write_value(out, x, o, level + 1);
            }
            newline(out, o, level);
            out.push('}');
        }
    }
}

/// A number as Python prints it (C-JSON-4): integers as digits, floats as `repr`.
pub fn number(n: &Number) -> String {
    if let Some(i) = n.as_i64() {
        return i.to_string();
    }
    if let Some(u) = n.as_u64() {
        return u.to_string();
    }
    float(n.as_f64().unwrap_or(f64::NAN))
}

/// A float as `json.dumps` prints it: `repr`, or `NaN`, `Infinity`, `-Infinity`.
pub fn float(x: f64) -> String {
    if x.is_nan() {
        "NaN".into()
    } else if x.is_infinite() {
        if x > 0.0 { "Infinity".into() } else { "-Infinity".into() }
    } else {
        text::float_repr(x)
    }
}

/// A float value for `pyjson` output (`time.time()` and other computed floats, C-TIME-3). Non-finite → null,
/// because `serde_json::Number` cannot hold it; write such a value with `float` by hand.
pub fn f64_value(x: f64) -> Value {
    Number::from_f64(x).map_or(Value::Null, Value::Number)
}

fn write_str(out: &mut String, s: &str, ensure_ascii: bool) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\x08' => out.push_str("\\b"),
            '\x0c' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c if ensure_ascii && (c as u32) > 0x7e => {
                let mut buf = [0u16; 2];
                for u in c.encode_utf16(&mut buf) {
                    out.push_str(&format!("\\u{:04x}", u));
                }
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

/// `bool(value)` of Python: `None`, `False`, `0`, `0.0`, `""`, `[]`, `{}` are false.
pub fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|x| x != 0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(m) => !m.is_empty(),
    }
}

/// `repr(value)` / `%r` / `str(list)` of a JSON value, as Python prints the dict / list / str / number
/// (C-STR-9; config warnings use it).
pub fn repr(v: &Value) -> String {
    match v {
        Value::Null => "None".into(),
        Value::Bool(b) => text::py_bool(*b).into(),
        Value::Number(n) => match n.as_f64() {
            Some(x) if !(n.is_i64() || n.is_u64()) => text::py_str_f64(x),
            _ => number(n),
        },
        Value::String(s) => text::repr(s),
        Value::Array(a) => format!("[{}]", a.iter().map(repr).collect::<Vec<_>>().join(", ")),
        Value::Object(m) => format!(
            "{{{}}}",
            m.iter().map(|(k, x)| format!("{}: {}", text::repr(k), repr(x))).collect::<Vec<_>>().join(", ")
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes() {
        let v = obj! {"k" => "é\u{2028}\x7f\x01\"\\/\u{1F600}"};
        // probe2 json_esc
        assert_eq!(dumps(&v, Opts::default()), r#"{"k": "\u00e9\u2028\u007f\u0001\"\\/\ud83d\ude00"}"#);
        let v = obj! {"k" => "é\u{2028}\x7f\x01\"\\/\u{1F600}\t\x08\x0c"};
        assert_eq!(dumps(&v, Opts::utf8()), "{\"k\": \"é\u{2028}\x7f\\u0001\\\"\\\\/\u{1F600}\\t\\b\\f\"}");
    }

    #[test]
    fn layout() {
        // probe2 json_ind (keys 1, None, 1.5 written as strings, C-JSON-5)
        let v = obj! {"a" => Value::Array(vec![]), "b" => obj!{}, "c" => Value::Array(vec![1.into(), obj!{"d" => Value::Null}]),
                      "1" => 4, "null" => 2, "1.5" => 3};
        assert_eq!(
            dumps(&v, Opts::default().indent(1)),
            "{\n \"a\": [],\n \"b\": {},\n \"c\": [\n  1,\n  {\n   \"d\": null\n  }\n ],\n \"1\": 4,\n \"null\": 2,\n \"1.5\": 3\n}"
        );
        // probe2 json_sep
        let v = obj! {"a" => vec![1, 2], "b" => 1.5};
        assert_eq!(dumps(&v, Opts::default()), r#"{"a": [1, 2], "b": 1.5}"#);
        let v = obj! {"b" => 1, "a" => 2};
        assert_eq!(dumps(&v, Opts::default().sorted().compact()), r#"{"a":2,"b":1}"#);
        // probe2 sortkeys: code-point order
        let v = obj! {"b" => 1, "a\u{10000}" => 2, "a\u{ffff}" => 3, "A" => 4};
        assert_eq!(dumps(&v, Opts::utf8().sorted()), "{\"A\": 4, \"a\u{ffff}\": 3, \"a\u{10000}\": 2, \"b\": 1}");
    }

    #[test]
    fn numbers_and_reading() -> Result<(), QErr> {
        // probe2 json_dup: dumps(loads('[1.0, 1e5, 1E-7, 0.1e1, 1e23]')) → [1.0, 100000.0, 1e-07, 1.0, …]
        let v = loads("[1.0, 1e5, 1E-7, 0.1e1, -0.0, 3]")?;
        assert_eq!(dumps(&v, Opts::default()), "[1.0, 100000.0, 1e-07, 1.0, -0.0, 3]");
        // probe2 json_dup: repeated key keeps first position, last value
        let v = loads(r#"{"a": 1, "b": 2, "a": 3}"#)?;
        assert_eq!(dumps(&v, Opts::default()), r#"{"a": 3, "b": 2}"#);
        // probe2 bom / bom_str
        assert!(loads("\u{feff}{}").is_err());
        assert_eq!(loads_bytes(b"\xef\xbb\xbf{}")?, obj! {});
        assert_eq!(float(f64::INFINITY), "Infinity");
        assert_eq!(repr(&obj! {"a" => 1}), "{'a': 1}");
        assert_eq!(repr(&Value::Array(vec![1.into(), "a".into(), Value::Null])), "[1, 'a', None]");
        Ok(())
    }
}
