//! `.qkb/overview.json`: what only a reader of the code can write. The names and summaries of the parts, the flows and the
//! reading route. It belongs to the project and is kept in git; the numbers of the page never stand in it.

use crate::core::{KErr, Res, Row, Store, int, safe_path};
use crate::rx;
use qlib::pyjson::{self, Opts, Value};
use qlib::text::len;
use qlib::{fs, obj};
use rusqlite::params;

pub const FILE: &str = ".qkb/overview.json";
const MAX_BYTES: u64 = 1 << 20;
const MAX_TEXT: usize = 1000;
const MAX_FLOWS: usize = 20;
const MAX_STEPS: usize = 30;
const MAX_ROUTE: usize = 40;

/// The file as it is; nothing when there is none.
fn read(store: &Store) -> Res<Option<Row>> {
    let path = safe_path(&store.root, FILE)?;
    let Ok(meta) = std::fs::metadata(&path) else { return Ok(None) };
    if meta.len() > MAX_BYTES {
        return Err(KErr::q(format!("{FILE} is larger than 1 MB; shorten it")));
    }
    let wrong = |why: &str| KErr::q(format!("{FILE}: {why}; correct it, or move it away and run: qkb overview --worksheet"));
    let text = fs::read_text_sig(&path).map_err(|_| wrong("not UTF-8 text"))?;
    match pyjson::loads(&text) {
        Ok(Value::Object(m)) => Ok(Some(m)),
        Ok(_) => Err(wrong("not a JSON object")),
        Err(e) => Err(wrong(&format!("not valid JSON ({})", e.msg))),
    }
}

fn wrong(at: &str, want: &str) -> KErr {
    KErr::q(format!("{FILE}: {at} must be {want}"))
}

/// A text of an object, on one line.
fn text(of: &Row, key: &str, at: &str) -> Res<String> {
    match of.get(key) {
        None | Some(Value::Null) => Ok(String::new()),
        Some(Value::String(t)) if len(t) <= MAX_TEXT => Ok(crate::gist::one_line(t)),
        Some(Value::String(_)) => Err(wrong(&format!("{at}{key}"), &format!("at most {MAX_TEXT} characters"))),
        Some(_) => Err(wrong(&format!("{at}{key}"), "a text")),
    }
}

fn list<'a>(of: &'a Row, key: &str, at: &str, most: usize) -> Res<Vec<&'a Row>> {
    let list = match of.get(key) {
        None | Some(Value::Null) => return Ok(Vec::new()),
        Some(Value::Array(l)) if l.len() <= most => l,
        Some(_) => return Err(wrong(&format!("{at}{key}"), &format!("a list of at most {most} objects"))),
    };
    let one = |(i, v): (usize, &'a Value)| v.as_object().ok_or_else(|| wrong(&format!("{at}{key}[{i}]"), "an object"));
    list.iter().enumerate().map(one).collect()
}

/// A misspelled key would be left out without a word.
fn known(of: &Row, keys: &[&str], at: &str) -> Res<()> {
    match of.keys().find(|k| !keys.contains(&k.as_str())) {
        Some(key) => Err(KErr::q(format!("{FILE}: unknown key {at}{key}; known here: {}", keys.join(", ")))),
        None => Ok(()),
    }
}

#[derive(Default)]
pub struct Notes {
    pub title: String,
    pub intro: String,
    /// Folder of the part, name, summary.
    pub parts: Vec<(String, String, String)>,
    /// As the page gets them.
    pub flows: Vec<Value>,
    pub route: Vec<Value>,
    /// What does not fit the project any more.
    pub problems: Vec<String>,
}

/// The place that a step names: `(line, is it there)`.
fn place(store: &Store, file: &str, symbol: &str) -> Res<(Option<i64>, bool)> {
    let there = safe_path(&store.root, file).is_ok_and(|p| p.exists());
    if symbol.is_empty() || !there {
        return Ok((None, there));
    }
    let sql = "SELECT s.line AS line FROM code_symbols s JOIN code_files f ON f.id=s.file WHERE f.path=?1 AND (s.name=?2 OR s.short=?2) ORDER BY s.name=?2 DESC, s.short=?2 COLLATE BINARY DESC, s.line LIMIT 1";
    let row = if crate::code::ready(store)? { store.row(sql, params![rx::tidy(&rx::slashes(file)), symbol])? } else { None };
    Ok((row.as_ref().and_then(|r| int(r, "line")), row.is_some()))
}

/// The checked texts. `part_at`: the part that holds a file.
pub fn load(store: &Store, part_at: &dyn Fn(&str) -> Option<String>) -> Res<Option<Notes>> {
    let Some(file) = read(store)? else { return Ok(None) };
    known(&file, &["title", "intro", "parts", "flows", "route"], "")?;
    let mut out = Notes { title: text(&file, "title", "")?, intro: text(&file, "intro", "")?, ..Notes::default() };
    match file.get("parts") {
        None | Some(Value::Null) => {}
        Some(Value::Object(parts)) => {
            for (dir, part) in parts {
                let at = format!("parts.{dir}.");
                let part = part.as_object().ok_or_else(|| wrong(at.trim_end_matches('.'), "an object"))?;
                known(part, &["name", "summary"], &at)?;
                out.parts.push((dir.clone(), text(part, "name", &at)?, text(part, "summary", &at)?));
            }
        }
        Some(_) => return Err(wrong("parts", "an object: folder of the part -> name, summary")),
    }
    for (i, flow) in list(&file, "flows", "", MAX_FLOWS)?.into_iter().enumerate() {
        let at = format!("flows[{i}].");
        known(flow, &["title", "steps"], &at)?;
        let mut steps = Vec::new();
        for (k, step) in list(flow, "steps", &at, MAX_STEPS)?.into_iter().enumerate() {
            let at = format!("{at}steps[{k}].");
            known(step, &["title", "text", "file", "symbol"], &at)?;
            let (path, symbol) = (text(step, "file", &at)?, text(step, "symbol", &at)?);
            let (line, there) = if path.is_empty() { (None, symbol.is_empty()) } else { place(store, &path, &symbol)? };
            if !there {
                let what = if symbol.is_empty() { path.clone() } else { format!("{symbol} in {path}") };
                out.problems.push(format!("{}: {what} is not there", at.trim_end_matches('.')));
            }
            steps.push(obj! {"title" => text(step, "title", &at)?, "text" => text(step, "text", &at)?, "file" => path.as_str(),
                "symbol" => symbol, "line" => line, "part" => part_at(&path), "missing" => !there});
        }
        out.flows.push(obj! {"title" => text(flow, "title", &at)?, "steps" => steps});
    }
    for (i, stop) in list(&file, "route", "", MAX_ROUTE)?.into_iter().enumerate() {
        let at = format!("route[{i}].");
        known(stop, &["file", "why"], &at)?;
        let path = text(stop, "file", &at)?;
        let there = place(store, &path, "")?.1;
        if !there {
            out.problems.push(format!("route[{i}]: {path} is not there"));
        }
        out.route.push(obj! {"file" => path.as_str(), "why" => text(stop, "why", &at)?, "part" => part_at(&path), "missing" => !there});
    }
    Ok(Some(out))
}

/// Create the file, or add the parts that it lacks. What stands in it stays. Returns the number of parts added.
pub fn worksheet(store: &Store, parts: &[&str]) -> Res<usize> {
    let mut file = read(store)?.unwrap_or_default();
    for (key, empty) in [("title", Value::from("")), ("intro", Value::from("")), ("parts", obj! {}), ("flows", Value::Array(Vec::new())), ("route", Value::Array(Vec::new()))] {
        file.entry(key.to_owned()).or_insert(empty);
    }
    let Some(known) = file.get_mut("parts").and_then(Value::as_object_mut) else {
        return Err(wrong("parts", "an object: folder of the part -> name, summary"));
    };
    let mut added = 0;
    for dir in parts {
        if !known.contains_key(*dir) {
            known.insert((*dir).to_owned(), obj! {"name" => "", "summary" => ""});
            added += 1;
        }
    }
    let path = safe_path(&store.root, FILE)?;
    fs::atomic_write(&path, (pyjson::dumps(&Value::Object(file), Opts::utf8().indent(2)) + "\n").as_bytes())?;
    Ok(added)
}

/// The first heading of a page.
pub fn title_of(path: &str, text: &str) -> String {
    let line = text.lines().take(60).find_map(|l| l.strip_prefix("# "));
    line.map_or_else(|| rx::basename(path).to_owned(), |l| crate::brief::text::clean(l.trim_end_matches(['#', ' ']), 100))
}
