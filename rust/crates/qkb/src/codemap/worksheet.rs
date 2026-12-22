//! The worksheet: facts of every file as JSON, for a model to add descriptions. What comes back is data: a changed
//! fact is refused, a description of an older version of the file is not used.

use super::index::{File, Index, cap};
use super::pages::{Desc, plain, sym_id};
use super::{Sym, input_error};
use qlib::err::QErr;
use qlib::obj;
use qlib::pyjson::{Map, Value, truthy};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::Path;

pub const FORMAT: &str = "codemap-worksheet/1";
const FILE_DESC_MAX: usize = 400;
const SYMBOL_DESC_MAX: usize = 200;

/// The symbols that get a description.
fn wanted(f: &File) -> impl Iterator<Item = &Sym> {
    f.symbols.iter().filter(|s| matches!(&*s.kind, "class" | "struct" | "interface" | "trait" | "func" | "method"))
}

pub struct Worksheet {
    pub project: Value,
    pub sub: Value,
    pub files: Vec<Value>,
}

impl Worksheet {
    pub fn is_for(&self, project: &str, sub: &str) -> bool {
        self.project.as_str() == Some(project) && self.sub.as_str() == Some(sub)
    }

    pub fn tag(&self) -> String {
        format!("{}/{}", plain(&self.project), plain(&self.sub))
    }

    pub fn load(path: &str) -> Result<Worksheet, QErr> {
        if !Path::new(path).is_file() {
            return Err(input_error(&format!(
                "worksheet not found: {path}; give the file that `q kb codemap worksheet --out FILE` wrote"
            )));
        }
        let v = qlib::pyjson::load_file_sig(Path::new(path)).map_err(|e| {
            input_error(&format!(
                "worksheet {path} is not readable JSON ({}); rerun q kb codemap worksheet --out FILE",
                e.msg
            ))
        })?;
        let get = |k: &str| v.get(k).cloned().unwrap_or(Value::Null);
        match get("files") {
            Value::Array(files) if get("format") == FORMAT => {
                Ok(Worksheet { project: get("project"), sub: get("sub"), files })
            }
            _ => Err(input_error(&format!(
                "{path} is not a worksheet (format {FORMAT} expected); rerun q kb codemap worksheet --out FILE"
            ))),
        }
    }

    /// Files whose description is for the present version.
    pub fn described(&self, ix: &Index) -> HashSet<&str> {
        let mut out = HashSet::new();
        for e in &self.files {
            let get = |k: &str| e.get(k).and_then(Value::as_str);
            let Some(path) = get("path") else { continue };
            let sha = ix.files.get(path).and_then(|f| f.sha.as_deref());
            if e.get("description").is_some_and(truthy) && sha.is_some() && get("sha") == sha {
                out.insert(path);
            }
        }
        out
    }
}

/// The entries of a new worksheet.
pub fn entries(ix: &Index) -> Vec<Map<String, Value>> {
    let mut out = Vec::new();
    for (key, f) in ix.files.sorted().into_iter().filter(|(_, f)| f.parsed()) {
        let symbols: Vec<Value> = wanted(f)
            .map(|s| {
                obj! {
                    "name" => s.name.as_str(), "kind" => &*s.kind, "line" => s.line, "sig" => s.sig.as_str(),
                    "description" => "",
                }
            })
            .collect();
        let entry = obj! {
            "path" => key, "lang" => f.lang.as_str(), "sha" => f.sha.clone(), "lines" => f.lines,
            "imports" => f.facts.imports.iter().cloned().collect::<Vec<_>>(),
            "routes" => f.facts.routes.iter().cloned().collect::<Vec<_>>(),
            "symbols" => symbols, "description" => "",
        };
        if let Value::Object(m) = entry {
            out.push(m);
        }
    }
    out
}

/// A text value that is not empty.
fn text<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key).and_then(Value::as_str).filter(|s| !s.is_empty())
}

/// Take over the descriptions of files that did not change; mark the others stale.
pub fn merge(entries: &mut [Map<String, Value>], old: &Worksheet) {
    let old: HashMap<&str, &Value> =
        old.files.iter().filter_map(|e| Some((e.get("path")?.as_str()?, e))).collect();
    for e in entries {
        let Some(o) = e.get("path").and_then(Value::as_str).and_then(|p| old.get(p)) else { continue };
        let desc = text(o, "description");
        if o.get("sha") != e.get("sha") {
            e.insert("stale".into(), true.into());
            let prev = desc.or_else(|| text(o, "previous_description"));
            if let Some(p) = prev {
                e.insert("previous_description".into(), p.into());
            }
            continue;
        }
        e.insert("description".into(), desc.unwrap_or("").into());
        if desc.is_none() && o.get("stale") == Some(&Value::Bool(true)) {
            e.insert("stale".into(), true.into());
            if let Some(p) = text(o, "previous_description") {
                e.insert("previous_description".into(), p.into());
            }
        }
        let mut pool: HashMap<(String, String), VecDeque<&str>> = HashMap::new();
        for s in o.get("symbols").and_then(Value::as_array).into_iter().flatten() {
            let get = |k: &str| s.get(k).and_then(Value::as_str);
            if let (Some(name), Some(kind), Some(d)) = (get("name"), get("kind"), get("description")) {
                pool.entry((name.into(), kind.into())).or_default().push_back(d);
            }
        }
        for s in e.get_mut("symbols").and_then(Value::as_array_mut).into_iter().flatten().filter_map(Value::as_object_mut) {
            let get = |k: &str| s.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
            let found = pool.get_mut(&(get("name"), get("kind"))).and_then(VecDeque::pop_front);
            if let Some(d) = found {
                s.insert("description".into(), d.into());
            }
        }
    }
}

/// One line, at most `max` characters.
fn clean(v: Option<&Value>, place: &str, max: usize) -> Result<String, QErr> {
    match v {
        None | Some(Value::Null) => Ok(String::new()),
        Some(Value::String(s)) => Ok(cap(&qlib::text::split_ws(s).join(" "), max)),
        Some(_) => Err(input_error(&format!(
            "worksheet: {place} must be text; descriptions only; fix the file or rerun worksheet"
        ))),
    }
}

/// The descriptions for the pages, and a warning for each file that has none that fits.
pub fn apply(ws: &Worksheet, ix: &Index) -> Result<(HashMap<String, Desc>, Vec<String>), QErr> {
    let (mut descs, mut warns) = (HashMap::new(), Vec::new());
    for e in &ws.files {
        let Some(path) = e.get("path").and_then(Value::as_str) else {
            return Err(input_error("worksheet: a file entry has no path; rerun worksheet"));
        };
        let Some(f) = ix.files.get(path).filter(|f| f.parsed()) else {
            warns.push(format!(
                "warning: worksheet names {path}, which is not a parsed file of this map; rerun worksheet --merge"
            ));
            continue;
        };
        if e.get("sha").and_then(Value::as_str) != f.sha.as_deref() {
            warns.push(format!("warning: stale description for {path}; rerun worksheet --merge"));
            continue;
        }
        let changed = || {
            input_error(&format!(
                "worksheet facts changed by hand for {path}; descriptions only — rerun worksheet (then --merge OLD.json to \
                 keep the descriptions)"
            ))
        };
        let mut d = Desc {
            file: clean(e.get("description"), &format!("{path} description"), FILE_DESC_MAX)?,
            symbols: HashMap::new(),
        };
        let list = match e.get("symbols") {
            Some(Value::Array(a)) => a.as_slice(),
            Some(v) if truthy(v) => return Err(changed()),
            _ => &[],
        };
        for s in list {
            let same = |x: &&Sym| {
                s.get("name").and_then(Value::as_str) == Some(&x.name)
                    && s.get("kind").and_then(Value::as_str) == Some(&x.kind)
                    && s.get("line").and_then(Value::as_u64) == Some(x.line as u64)
                    && s.get("sig").and_then(Value::as_str) == Some(&x.sig)
            };
            let Some(x) = wanted(f).find(same) else { return Err(changed()) };
            let text = clean(s.get("description"), &format!("{path} symbol description"), SYMBOL_DESC_MAX)?;
            if !text.is_empty() {
                d.symbols.insert(sym_id(x), text);
            }
        }
        if !d.file.is_empty() || !d.symbols.is_empty() {
            descs.insert(path.to_owned(), d);
        }
    }
    Ok((descs, warns))
}
