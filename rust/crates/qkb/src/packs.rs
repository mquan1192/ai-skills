//! Port of plugins/q-kb/engine/scripts/packs.py @e4a4f705bd7a (RS-09).
//!
//! Imported KB data packs, read-only for the engine: the pack importer writes `.qkb/packs/<project>/`. The settings of a
//! pack are merged into the configuration when it is loaded; the local `.qkb/config.json` always wins (lists are extended,
//! dictionaries only get missing keys). A pack that cannot be used (wrong format, needs a newer engine, invalid settings)
//! is listed with the state "IGNORED (<reason>)" and changes nothing.

use crate::core::{Cfg, KErr, Res, Row, VERSION, alias_map, read_text, relative, resolved, s, safe_path, string_list, strs, texts, val};
use crate::rx::{self, bare, push_new, slashes};
use qlib::pyjson::{self, Map, Value, truthy};
use qlib::re::{Re, StaticRe};
use qlib::text::{self, strip};
use qlib::{obj, re_static};
use std::path::Path;

pub const FORMAT: &str = "kb-data-pack";
pub const FORMAT_VERSION: i64 = 1;
const INFO_KEYS: [&str; 6] = ["pack_id", "title", "kb_version", "created", "previous_version", "engine_min"];
const MAX_PATTERN: usize = 200;

re_static!(VERSION_RE, r"(\d+)\.(\d+)\.(\d+)(?:-([a-z]+)(\d*))?");
re_static!(REPEAT, r"\{\d*,\d*\}");
re_static!(CHAR_SET, r"\[[^\]]*\]");
re_static!(INNER_REPEAT, r"[+*|]|\{\d*,\d*\}");
re_static!(BACK_REFERENCE, r"\\[1-9]|\\g<|\(\?P=|\(\?\(");
re_static!(DRIVE, r"[A-Za-z]:");

/// The static patterns of this module (R-3).
pub fn statics() -> [&'static StaticRe; 6] {
    [&VERSION_RE, &REPEAT, &CHAR_SET, &INNER_REPEAT, &BACK_REFERENCE, &DRIVE]
}

type VersionKey = (u64, u64, u64, String, u64);

/// Comparable form of "2.1.0-d2": (2, 1, 0, "d", 2); a release without suffix ranks after its pre-releases.
pub fn version_key(version: &str) -> Option<VersionKey> {
    let m = rx::full(&VERSION_RE, strip(version))?;
    let number = |i: usize| m.group(i).filter(|n| !n.is_empty()).map_or(0, |n| n.parse().unwrap_or(u64::MAX));
    Some((number(1), number(2), number(3), m.group(4).unwrap_or("~").to_owned(), number(5)))
}

pub fn kb_root(cfg: &Cfg) -> String {
    bare(strs(cfg, "knowledge_paths").first().copied().unwrap_or("kb"))
}

/// The entries `merge` left in the configuration.
pub fn entries(cfg: &Cfg) -> Vec<&Row> {
    cfg.get("_packs").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_object).collect()
}

struct Found {
    folder: String,
    manifest: Result<Map<String, Value>, String>,
    changelog: Option<String>,
}

/// Every pack folder, by name.
fn read_all(root: &Path) -> Res<Vec<Found>> {
    let folder = safe_path(root, ".qkb/packs")?;
    let mut out = Vec::new();
    if !folder.is_dir() {
        return Ok(out);
    }
    let base = resolved(root);
    for item in std::fs::read_dir(&folder)? {
        let item = item?;
        let path = item.path();
        if !path.is_dir() {
            continue;
        }
        let (manifest, changelog) = (path.join("PACK.json"), path.join("CHANGELOG.md"));
        let read = || match read_text(&manifest).and_then(|t| Ok(pyjson::loads(&t)?)) {
            Ok(Value::Object(m)) => Ok(m),
            Ok(_) => Err("not an object".to_owned()),
            Err(e) => Err(format!("PACK.json unreadable: {}", e.class())),
        };
        out.push(Found {
            folder: item.file_name().to_string_lossy().into_owned(),
            manifest: if manifest.is_file() { read() } else { Err("PACK.json missing".into()) },
            changelog: changelog.is_file().then(|| relative(&changelog, &base)),
        });
    }
    out.sort_by(|a, b| a.folder.cmp(&b.folder));
    Ok(out)
}

/// Folder name -> (project, sub): `<project>` or `<project>__<sub>` (pack of a part of the project).
fn folder_project(folder: &str) -> (&str, Option<&str>) {
    let (project, sub) = folder.split_once("__").unwrap_or((folder, ""));
    (project, Some(sub).filter(|x| !x.is_empty()))
}

/// `str(value)`.
fn shown(v: &Value) -> String {
    v.as_str().map_or_else(|| pyjson::repr(v), str::to_owned)
}

fn mismatch(folder: &str, data: &Map<String, Value>) -> Option<String> {
    let get = |key: &str| val(data, key);
    if get("format") != FORMAT || get("format_version").as_f64() != Some(FORMAT_VERSION as f64) {
        return Some(format!("format {} v{} not supported", shown(&get("format")), shown(&get("format_version"))));
    }
    let (project, sub) = folder_project(folder);
    if get("project") != project {
        return Some(format!("project {} does not match folder {}", pyjson::repr(&get("project")), text::repr(folder)));
    }
    if sub.is_some_and(|sub| !get("sub").is_null() && get("sub") != sub) {
        return Some(format!("sub {} does not match folder {}", pyjson::repr(&get("sub")), text::repr(folder)));
    }
    let need = get("engine_min");
    if !truthy(&need) {
        return None;
    }
    match version_key(&shown(&need)) {
        None => Some(format!("engine_min {} unreadable", pyjson::repr(&need))),
        Some(want) if version_key(VERSION).is_none_or(|have| have < want) => {
            Some(format!("needs engine {} or newer (this is {VERSION})", shown(&need)))
        }
        Some(_) => None,
    }
}

fn word_map(v: &Value, depth: usize) -> bool {
    if depth == 0 {
        return string_list(Some(v));
    }
    v.as_object().is_some_and(|m| m.values().all(|x| word_map(x, depth - 1)))
}

/// Type check per key: PACK.json is untrusted input, a key of the wrong type makes the pack IGNORED.
fn bad_key(data: &Map<String, Value>) -> Option<&'static str> {
    const DEPTHS: [(&str, usize); 7] = [
        ("glossary_files", 0),
        ("history_paths", 0),
        ("issue_id_patterns", 0),
        ("id_patterns", 1),
        ("issue_fields", 1),
        ("query_routes", 2),
        ("source_roots_expected", 0),
    ];
    let empty = |v: &Value| match v {
        Value::Null => true,
        Value::Array(a) => a.is_empty(),
        Value::Object(m) => m.is_empty(),
        _ => false,
    };
    if data.get("route_keywords").is_some_and(|v| v.is_object() && !empty(v) && !word_map(v, 2)) {
        return Some("route_keywords");
    }
    let bad = |(key, depth): &&(&'static str, usize)| data.get(*key).is_some_and(|v| !empty(v) && !word_map(v, *depth));
    if let Some((key, _)) = DEPTHS.iter().find(bad) {
        return Some(key);
    }
    data.get("code_aliases").is_some_and(|v| !empty(v) && !alias_map(Some(v))).then_some("code_aliases")
}

/// True when a group that repeats (`+`, `*`, `{n,}`, `{n,m}`) holds another repetition or an alternation, at any depth:
/// `(a+)+`, `((a+))*`, `(a|aa)+`, `(\w*x)*` - the shapes that backtrack without end.
fn risky_repetition(pattern: &str) -> bool {
    let chars: Vec<char> = pattern.chars().collect();
    let at = |i: usize| chars.get(i).copied();
    let text = |a: usize, b: usize| -> String { chars.get(a..b.min(chars.len())).unwrap_or_default().iter().collect() };
    let mut stack = Vec::new();
    let mut i = 0;
    while let Some(c) = at(i) {
        match c {
            '\\' => i += 1,
            '[' => {
                i += 1;
                i += usize::from(at(i) == Some('^'));
                i += usize::from(at(i) == Some(']'));
                while at(i).is_some_and(|c| c != ']') {
                    i += if at(i) == Some('\\') { 2 } else { 1 };
                }
            }
            '(' => stack.push(i),
            ')' => {
                if let Some(start) = stack.pop() {
                    let following = text(i + 1, i + 12);
                    if following.starts_with(['+', '*']) || rx::start(&REPEAT, &following).is_some() {
                        let inner = rx::cut(&CHAR_SET, "x", &text(start + 1, i).replace('.', ""));
                        if rx::hit(&INNER_REPEAT, &inner) {
                            return true;
                        }
                    }
                }
            }
            _ => {}
        }
        i += 1;
    }
    false
}

/// Why an ID pattern of a pack is refused, or `None`. Same rules as the importer: length, back-references, nested or
/// alternated repetition, compile test, never an empty match.
pub fn unsafe_pattern(pattern: &str) -> Option<String> {
    if pattern.is_empty() || text::len(pattern) > MAX_PATTERN {
        return Some(format!("length 1-{MAX_PATTERN}"));
    }
    if rx::hit(&BACK_REFERENCE, pattern) {
        return Some("back-reference".into());
    }
    if risky_repetition(pattern) {
        return Some("nested or alternated repetition".into());
    }
    match Re::new(pattern, 0) {
        Err(_) => Some("does not compile".into()),
        Ok(re) if re.match_start("").is_some() => Some("matches empty text".into()),
        Ok(_) => None,
    }
}

fn list<'a>(data: &'a Map<String, Value>, key: &str) -> Vec<&'a str> {
    data.get(key).map_or_else(Vec::new, texts)
}

/// Pack file paths stay inside the pack's data folder: relative, no `..`, glossaries are Markdown.
fn unsafe_paths(data: &Map<String, Value>) -> Option<String> {
    for key in ["glossary_files", "history_paths"] {
        for value in list(data, key) {
            let p = slashes(value);
            if p.starts_with('/') || rx::start(&DRIVE, &p).is_some() || p.split('/').any(|c| c == "..") {
                return Some(format!("unsafe path in {key}"));
            }
            if key == "glossary_files" && !text::casefold(&p).ends_with(".md") {
                return Some("glossary file is not Markdown".into());
            }
        }
    }
    None
}

fn unsafe_ids(data: &Map<String, Value>) -> Option<String> {
    let kinds = data.get("id_patterns").and_then(Value::as_object).into_iter().flatten();
    let patterns = list(data, "issue_id_patterns").into_iter().chain(kinds.flat_map(|(_, v)| texts(v)));
    patterns.into_iter().find_map(unsafe_pattern).map(|why| format!("unsafe ID pattern ({why})"))
}

/// Append the words of `more` that the list `target[key]` does not hold yet.
fn extend(target: &mut Map<String, Value>, key: &str, more: Vec<String>) {
    let mut out: Vec<String> = Vec::new();
    for word in list(target, key).into_iter().map(str::to_owned).chain(more) {
        push_new(&mut out, word);
    }
    target.insert(key.to_owned(), Value::from(out));
}

/// `target[key]` as an object, created when missing.
fn child<'a>(target: &'a mut Map<String, Value>, key: &str) -> Option<&'a mut Map<String, Value>> {
    target.entry(key).or_insert_with(|| obj! {}).as_object_mut()
}

/// The configuration with the settings of one pack; its paths are made repository-relative (the data lives in
/// `<kb_root>/<project>/`). Router keywords come from `query_routes`, else from `route_keywords` when it has the shape
/// `{route: {language: [keywords]}}`; a plain list there (the older hook word list) is not for the engine.
fn merged(cfg: &Cfg, project: &str, data: &Map<String, Value>) -> Cfg {
    let base = format!("{}/{project}/", kb_root(cfg));
    let owned = |v: &Value| -> Vec<String> { texts(v).into_iter().map(str::to_owned).collect() };
    let mut out = cfg.clone();
    for (key, from) in [("glossary_paths", "glossary_files"), ("history_paths", "history_paths")] {
        let paths = list(data, from).into_iter().map(|p| format!("{base}{}", slashes(p).trim_start_matches('/')));
        extend(&mut out, key, paths.collect());
    }
    extend(&mut out, "issue_id_patterns", data.get("issue_id_patterns").map_or_else(Vec::new, owned));
    for key in ["id_patterns", "issue_fields"] {
        let Some(target) = child(&mut out, key) else { continue };
        for (kind, items) in data.get(key).and_then(Value::as_object).into_iter().flatten() {
            extend(target, kind, owned(items));
        }
    }
    let routes = data.get("query_routes").filter(|v| truthy(v)).or(data.get("route_keywords"));
    if let Some(target) = child(&mut out, "query_routes") {
        for (route, languages) in routes.and_then(Value::as_object).into_iter().flatten() {
            if !["related", "impact", "path", "explore"].contains(&route.as_str()) {
                continue;
            }
            let Some(target) = child(target, route) else { continue };
            for (language, words) in languages.as_object().into_iter().flatten() {
                extend(target, language, owned(words));
            }
        }
    }
    out
}

/// `cfg` with every usable pack merged; `cfg["_packs"]` lists all packs (state, version, changelog). Other files in a pack
/// folder are ignored.
pub fn merge(root: &Path, cfg: Cfg) -> Res<Cfg> {
    let (mut result, mut info) = (cfg, Vec::new());
    for found in read_all(root)? {
        let (project, sub) = folder_project(&found.folder);
        let mut entry = Map::new();
        entry.insert("folder".into(), Value::from(found.folder.as_str()));
        entry.insert("project".into(), Value::from(project));
        entry.insert("sub".into(), Value::from(sub));
        entry.insert("changelog".into(), Value::from(found.changelog.clone()));
        let checked = found.manifest.and_then(|data| {
            if !data.is_empty() {
                entry.extend(INFO_KEYS.iter().map(|k| ((*k).to_owned(), val(&data, k))));
                let problem = mismatch(&found.folder, &data)
                    .or_else(|| bad_key(&data).map(|k| format!("invalid key {k}")))
                    .or_else(|| unsafe_ids(&data))
                    .or_else(|| unsafe_paths(&data));
                if let Some(p) = problem {
                    return Err(p);
                }
            }
            let candidate = merged(&result, project, &data);
            match crate::core::validate_config(root, &candidate) {
                Ok(()) => Ok((candidate, data)),
                Err(KErr::Q(m)) => Err(format!("invalid settings: {m}")),
                Err(e) => Err(format!("invalid settings: {}", e.class())),
            }
        });
        match checked {
            Ok((candidate, data)) => {
                result = candidate;
                let aliases = data.get("code_aliases").filter(|v| truthy(v)).cloned().unwrap_or_else(|| obj! {});
                let roots: Vec<String> = list(&data, "source_roots_expected").into_iter().map(bare).collect();
                entry.insert("state".into(), Value::from("OK"));
                entry.insert("code_aliases".into(), aliases);
                entry.insert("source_roots_expected".into(), Value::from(roots));
            }
            Err(problem) => {
                entry.insert("state".into(), Value::from(format!("IGNORED ({problem})")));
            }
        }
        info.push(entry);
    }
    if !info.is_empty() {
        result.insert("_packs".into(), Value::from(info));
    }
    Ok(result)
}

/// The usable packs of one project together (a project may come as several packs of its parts).
pub struct Pack {
    pub code_aliases: Vec<(String, String)>,
    pub source_roots_expected: Vec<String>,
}

/// `None` when the project has no usable pack.
pub fn of_project(cfg: &Cfg, project: Option<&str>) -> Option<Pack> {
    let project = project?;
    let usable: Vec<&Row> = entries(cfg).into_iter().filter(|e| s(e, "project") == project && s(e, "state") == "OK").collect();
    if usable.is_empty() {
        return None;
    }
    let mut pack = Pack { code_aliases: Vec::new(), source_roots_expected: Vec::new() };
    for e in usable {
        for (alias, target) in e.get("code_aliases").and_then(Value::as_object).into_iter().flatten() {
            if !pack.code_aliases.iter().any(|(a, _)| a == alias) {
                pack.code_aliases.push((alias.clone(), target.as_str().unwrap_or("").to_owned()));
            }
        }
        for r in list(e, "source_roots_expected") {
            push_new(&mut pack.source_roots_expected, r.to_owned());
        }
    }
    Some(pack)
}

/// `status` / `verify` view of the packs (no settings, no aliases).
pub fn summary(cfg: &Cfg) -> Value {
    const KEYS: [&str; 11] = [
        "folder", "project", "sub", "pack_id", "title", "kb_version", "created", "previous_version", "engine_min", "changelog",
        "state",
    ];
    let view = |e: &Row| -> Map<String, Value> { KEYS.iter().map(|k| ((*k).to_owned(), val(e, k))).collect() };
    Value::from(entries(cfg).into_iter().map(view).collect::<Vec<_>>())
}
