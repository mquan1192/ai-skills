//! Port of shared/aiskills/i18n.py @66e3a8290ed9
//! String tables for fixed text. Each table is a flat JSON object `{"key": "text with {name} fields"}` per
//! language code. Lookup order: the chosen language → vi → en → ja; a key missing everywhere returns the key.
//! Several folders can be given; the first folder that has the key in the current language wins before falling
//! back to the next language. Tables of a plugin are embedded (Q-8); a folder on disk is read at run time.

use crate::pyjson::{self, Map, Value};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

pub const FALLBACK: [&str; 3] = ["vi", "en", "ja"];
pub const REQUIRED: [&str; 2] = ["vi", "en"];

/// One source of tables.
#[derive(Debug, Clone)]
pub enum Folder {
    /// (code, JSON text) pairs, from `include_str!` of the plugin's `i18n/<code>.json` (Q-8).
    Embedded(&'static [(&'static str, &'static str)]),
    /// A folder of `<code>.json` files read at run time.
    Dir(PathBuf),
}

type Table = Rc<Map<String, Value>>;

fn is_code(s: &str) -> bool {
    s.len() == 2 && s.bytes().all(|b| b.is_ascii_lowercase())
}

/// `_read_table`: the string values of a JSON object (BOM accepted); anything unreadable → empty.
fn parse_table(bytes: &[u8]) -> Map<String, Value> {
    match pyjson::loads_bytes(bytes) {
        Ok(Value::Object(m)) => m.into_iter().filter(|(_, v)| v.is_string()).collect(),
        _ => Map::new(),
    }
}

fn read_table(path: &Path) -> Map<String, Value> {
    std::fs::read(path).map(|b| parse_table(&b)).unwrap_or_default()
}

/// Languages to try, in order, without repeats.
pub fn order(language: &str) -> Vec<String> {
    let mut seq: Vec<String> = Vec::new();
    if is_code(language) {
        seq.push(language.to_owned());
    }
    for code in FALLBACK {
        if !seq.iter().any(|s| s == code) {
            seq.push(code.to_owned());
        }
    }
    seq
}

/// The tables of one run (`Strings(folders, language)`).
pub struct Strings {
    folders: Vec<Folder>,
    pub language: String,
    pub order: Vec<String>,
    cache: RefCell<HashMap<(usize, String), Table>>,
}

impl Strings {
    pub fn new(folders: Vec<Folder>, language: &str) -> Strings {
        Strings { folders, language: language.to_owned(), order: order(language), cache: RefCell::new(HashMap::new()) }
    }

    fn table(&self, idx: usize, code: &str) -> Table {
        let key = (idx, code.to_owned());
        if let Some(t) = self.cache.borrow().get(&key) {
            return Rc::clone(t);
        }
        let t = Rc::new(match self.folders.get(idx) {
            Some(Folder::Embedded(list)) => {
                list.iter().find(|(c, _)| *c == code).map(|(_, j)| parse_table(j.as_bytes())).unwrap_or_default()
            }
            Some(Folder::Dir(d)) => read_table(&d.join(format!("{code}.json"))),
            None => Map::new(),
        });
        self.cache.borrow_mut().insert(key, Rc::clone(&t));
        t
    }

    /// (text, language) of the first table that holds `key`; (key, None) when none does.
    pub fn lookup(&self, key: &str) -> (String, Option<String>) {
        for code in &self.order {
            for idx in 0..self.folders.len() {
                if let Some(text) = self.table(idx, code).get(key).and_then(Value::as_str) {
                    return (text.to_owned(), Some(code.clone()));
                }
            }
        }
        (key.to_owned(), None)
    }

    /// `t(key, **fields)`: no fields → the text unchanged (braces kept); a format error → the text unchanged.
    pub fn t(&self, key: &str, fields: &[(&str, &str)]) -> String {
        let text = self.lookup(key).0;
        if fields.is_empty() {
            return text;
        }
        format_fields(&text, fields).unwrap_or(text)
    }
}

/// Python `str.format(**fields)` for `{name}`, `{{`, `}}`. A missing name, a positional field, a conversion or
/// format spec, or a lone brace → `None` (Python's KeyError / IndexError / ValueError; the tables use none of
/// the extra forms).
pub fn format_fields(text: &str, fields: &[(&str, &str)]) -> Option<String> {
    let mut out = String::with_capacity(text.len());
    let mut it = text.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '{' if it.peek() == Some(&'{') => {
                it.next();
                out.push('{');
            }
            '}' if it.peek() == Some(&'}') => {
                it.next();
                out.push('}');
            }
            '}' => return None,
            '{' => {
                let mut name = String::new();
                loop {
                    match it.next() {
                        Some('}') => break,
                        Some(ch) => name.push(ch),
                        None => return None,
                    }
                }
                if name.is_empty() || name.contains(['!', ':', '.', '[', '{']) {
                    return None;
                }
                let v = fields.iter().find(|(k, _)| *k == name)?.1;
                out.push_str(v);
            }
            c => out.push(c),
        }
    }
    Some(out)
}

fn tables_of(folder: &Path) -> Vec<(String, Map<String, Value>)> {
    let mut names: Vec<String> = std::fs::read_dir(folder)
        .map(|rd| rd.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect())
        .unwrap_or_default();
    names.sort();
    names
        .into_iter()
        .filter_map(|n| {
            let code = n.strip_suffix(".json")?.to_owned();
            is_code(&code).then(|| (code, read_table(&folder.join(&n))))
        })
        .collect()
}

/// {code: sorted keys present in some table of `folder` but absent from `<code>.json`}, in `required` order.
pub fn missing_keys(folder: &Path, required: &[&str]) -> Vec<(String, Vec<String>)> {
    let tables = tables_of(folder);
    let mut every: Vec<&String> = tables.iter().flat_map(|(_, t)| t.keys()).collect();
    every.sort();
    every.dedup();
    required
        .iter()
        .map(|code| {
            let have = tables.iter().find(|(c, _)| c == code).map(|(_, t)| t);
            let miss = every.iter().filter(|k| !have.is_some_and(|t| t.contains_key(k.as_str()))).map(|k| (*k).clone());
            ((*code).to_owned(), miss.collect())
        })
        .collect()
}

fn field_set(s: &str) -> Vec<String> {
    // `{(\w+)}` of Python: word characters between braces
    let mut v: Vec<String> = Vec::new();
    let cs: Vec<char> = s.chars().collect();
    let mut i = 0;
    while let Some(&c) = cs.get(i) {
        i += 1;
        if c != '{' {
            continue;
        }
        let start = i;
        while cs.get(i).is_some_and(|c| c.is_alphanumeric() || *c == '_') {
            i += 1;
        }
        if i > start && cs.get(i) == Some(&'}') {
            v.push(cs.get(start..i).map(|x| x.iter().collect()).unwrap_or_default());
        }
    }
    v.sort();
    v.dedup();
    v
}

/// [(code, key)] where a table uses other `{fields}` than the vi table for the same key.
pub fn field_mismatch(folder: &Path) -> Vec<(String, String)> {
    let base = read_table(&folder.join("vi.json"));
    let mut bad = Vec::new();
    for (code, table) in tables_of(folder) {
        if code == "vi" {
            continue;
        }
        for (key, text) in &table {
            if let (Some(b), Some(t)) = (base.get(key).and_then(Value::as_str), text.as_str())
                && field_set(t) != field_set(b)
            {
                bad.push((code.clone(), key.clone()));
            }
        }
    }
    bad
}

#[cfg(test)]
mod tests {
    use super::*;

    static T1: &[(&str, &str)] = &[("vi", r#"{"a": "A-vi {n}", "only_vi": "x"}"#), ("en", r#"{"a": "A-en", "b": "B-en"}"#)];
    static T2: &[(&str, &str)] = &[("en", r#"{"a": "second", "c": 3}"#), ("ja", r#"{"c": "C-ja"}"#)];

    #[test]
    fn lookup_order() {
        assert_eq!(order("ja"), vec!["ja", "vi", "en"]);
        assert_eq!(order("xx1"), vec!["vi", "en", "ja"]);
        let s = Strings::new(vec![Folder::Embedded(T1), Folder::Embedded(T2)], "en");
        assert_eq!(s.lookup("a"), ("A-en".to_string(), Some("en".to_string())));
        assert_eq!(s.lookup("c"), ("C-ja".to_string(), Some("ja".to_string()))); // 3 is not a string
        assert_eq!(s.lookup("zz"), ("zz".to_string(), None));
        let s = Strings::new(vec![Folder::Embedded(T1)], "vi");
        assert_eq!(s.t("a", &[("n", "5")]), "A-vi 5");
        assert_eq!(s.t("a", &[]), "A-vi {n}");
        assert_eq!(s.t("a", &[("m", "5")]), "A-vi {n}"); // KeyError → text
        assert_eq!(format_fields("{{x}} {a}", &[("a", "1")]), Some("{x} 1".to_string()));
        assert_eq!(format_fields("{0}", &[("a", "1")]), None);
        assert_eq!(format_fields("a}", &[("a", "1")]), None);
    }

    #[test]
    fn table_checks() -> Result<(), crate::err::QErr> {
        let d = crate::fs::temp_dir("qlib-i18n-")?;
        std::fs::write(d.join("vi.json"), r#"{"a": "{x} {y}", "b": "b"}"#)?;
        std::fs::write(d.join("en.json"), r#"{"a": "{y}{x}{x}", "c": "{z}"}"#)?;
        std::fs::write(d.join("ja.json"), r#"{"a": "{x}", "b": "{q}"}"#)?;
        assert_eq!(
            missing_keys(&d, &REQUIRED),
            vec![("vi".to_string(), vec!["c".to_string()]), ("en".to_string(), vec!["b".to_string()])]
        );
        assert_eq!(field_mismatch(&d), vec![("ja".to_string(), "a".to_string()), ("ja".to_string(), "b".to_string())]);
        std::fs::remove_dir_all(&d)?;
        Ok(())
    }
}
