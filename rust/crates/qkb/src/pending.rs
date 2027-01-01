//! `q kb pending`: what the KB does not say yet. Folders of code that no page describes, the most used first; pages whose
//! sources changed since they were written; with `--asks`, sections that have no example question for the search.

use crate::core::{Res, Row, Store, int, owned, s, strs, texts};
use crate::codelinks::{self, Aliases};
use crate::rx::{self, slashes};
use crate::brief::text::{self, clean, n, rows};
use crate::{code, notes, sources};
use qlib::obj;
use qlib::pyjson::{self, Value};
use qlib::text::{splitlines, strip};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// Pages that list or log others: a question never leads to them.
const LISTS: [&str; 5] = ["readme.md", "index.md", "_sources.md", "changelog.md", "version.md"];
/// Lines of text that a section needs before a question makes sense.
const TEXT_LINES: usize = 2;

struct Folder {
    files: i64,
    symbols: i64,
    users: i64,
}

/// The pages of the KB with their text: no history, no imported pack.
pub fn pages(store: &Store) -> Res<Vec<(String, String)>> {
    let mut out = Vec::new();
    let packs: Vec<String> = strs(&store.cfg, "knowledge_paths").iter().filter(|p| p.starts_with(".qkb/")).map(|p| format!("{p}/")).collect();
    for row in store.rows("SELECT path FROM files WHERE category='markdown' ORDER BY path", [])? {
        let path = owned(&row, "path");
        if rx::suffix_fold(&path) != ".md" || store.scope.is_history(&path) || packs.iter().any(|p| path.starts_with(p.as_str())) {
            continue;
        }
        if let Some(text) = store.scope.load(&path).ok().and_then(|x| x.text) {
            out.push((path, text));
        }
    }
    Ok(out)
}

/// Folders that a page names in backticks with a slash at the end: a module page says so which code it is about.
pub fn named_folders(text: &str) -> BTreeSet<String> {
    let lines = splitlines(text, false);
    let mut dirs = Aliases::new();
    for (alias, target) in lines.iter().flat_map(|l| codelinks::alias_declarations(l)).filter(|(a, _)| a.ends_with('/')) {
        codelinks::set_alias(&mut dirs, alias, target);
    }
    let mut out = BTreeSet::new();
    for m in lines.iter().flat_map(|l| rx::all(&codelinks::BACKTICK, l)) {
        let written = slashes(strip(m.group_str(1)));
        if written.ends_with('/') && written.len() > 1 && !written.contains([' ', '*', '<']) {
            out.extend(codelinks::expand_aliases(&written, &Aliases::new(), &dirs).into_iter().next().map(|p| rx::normpath(&p)));
        }
    }
    out
}

/// `(local name, last part of the module)` of the imports of a file.
fn imported(json: &str) -> Vec<(String, String)> {
    let list = pyjson::loads(json).unwrap_or_default();
    let one = |v: &Value| {
        let t = texts(v);
        Some(((*t.first()?).to_owned(), last_part(t.get(1)?).to_owned()))
    };
    list.as_array().into_iter().flatten().filter_map(one).collect()
}

fn last_part(path: &str) -> &str {
    path.rsplit(['/', '.', ':']).find(|p| !p.is_empty()).unwrap_or("")
}

/// Enough to rank by: `context.Context` is not our `Context`, and an imported name must come from a module of this file.
fn may_mean(path: &str, name: &str, qual: &str, imports: &[(String, String)]) -> bool {
    let folder = rx::parent(path);
    let ours = |module: &str| module == rx::stem(path) || module == rx::basename(&folder);
    if let Some(written) = qual.strip_prefix('=') {
        return imports.iter().any(|(local, module)| local == written && ours(module));
    }
    // `f()` inside an anonymous class is written like any other call
    if !qual.is_empty() && !qual.ends_with('^') {
        let first = qual.split(['.', ':']).next().unwrap_or("");
        return ours(last_part(qual)) || imports.iter().any(|(local, module)| local == first && ours(module));
    }
    imports.iter().find(|(local, _)| local == name).is_none_or(|(_, module)| ours(module))
}

/// Folders with code that is no test, and how many files outside them use a name that only they define. A method name such
/// as `Close` says nothing about whose method it is: it does not count.
fn folders(store: &Store) -> Res<BTreeMap<String, Folder>> {
    let mut out: BTreeMap<String, Folder> = BTreeMap::new();
    let mut dir_of: HashMap<i64, String> = HashMap::new();
    let sql = "SELECT f.id AS id, f.path AS path, f.test AS test, (SELECT count(*) FROM code_symbols s WHERE s.file=f.id) AS n FROM code_files f";
    for row in store.rows(sql, [])? {
        let (id, dir) = (int(&row, "id").unwrap_or(0), rx::parent(s(&row, "path")));
        dir_of.insert(id, dir.clone());
        if int(&row, "test") == Some(0) && int(&row, "n") > Some(0) {
            let entry = out.entry(dir).or_insert(Folder { files: 0, symbols: 0, users: 0 });
            entry.files += 1;
            entry.symbols += int(&row, "n").unwrap_or(0);
        }
    }
    let sql = "WITH one AS (SELECT short, min(file) AS file FROM code_symbols GROUP BY short \
               HAVING min(file)=max(file) AND max(kind IN ('method','property','field','ctor','dtor'))=0) \
               SELECT DISTINCT one.file AS home, a.path AS path, one.short AS name, c.qual AS qual, c.file AS user, b.imports AS imports \
               FROM one JOIN code_calls c ON c.name=one.short JOIN code_files a ON a.id=one.file JOIN code_files b ON b.id=c.file \
               WHERE c.file!=one.file AND (a.lang=b.lang OR a.lang IN ('java','kt') AND b.lang IN ('java','kt')) AND b.test=0 ORDER BY c.file";
    let mut users: BTreeMap<&str, BTreeSet<i64>> = BTreeMap::new();
    let mut imports: (i64, Vec<(String, String)>) = (0, Vec::new());
    for row in store.rows(sql, [])? {
        let (home, user) = (int(&row, "home").unwrap_or(0), int(&row, "user").unwrap_or(0));
        let (Some(a), Some(b)) = (dir_of.get(&home), dir_of.get(&user)) else { continue };
        if a == b {
            continue;
        }
        if imports.0 != user {
            imports = (user, imported(s(&row, "imports")));
        }
        if may_mean(s(&row, "path"), s(&row, "name"), s(&row, "qual"), &imports.1) {
            users.entry(a.as_str()).or_default().insert(user);
        }
    }
    for (dir, list) in users {
        if let Some(f) = out.get_mut(dir) {
            f.users = i64::try_from(list.len()).unwrap_or(i64::MAX);
        }
    }
    Ok(out)
}

pub fn report(store: &Store, top: usize) -> Res<Row> {
    let mut out = Row::new();
    let pages = pages(store)?;
    if code::wanted(store) && code::ready(store)? {
        let mut told: BTreeSet<String> = BTreeSet::new();
        for (_, text) in &pages {
            told.extend(named_folders(text));
        }
        let sql = "SELECT DISTINCT n.path AS path FROM edges e JOIN nodes n ON n.id=e.target WHERE e.relation='REFERENCES' AND e.state='CURRENT' AND n.type='CODE_FILE'";
        let cited: BTreeSet<String> = store.rows(sql, [])?.iter().map(|r| rx::parent(s(r, "path"))).collect();
        let all = folders(store)?;
        let count = all.len();
        let mut open: Vec<(String, Folder)> = all.into_iter().filter(|(dir, _)| !cited.contains(dir) && !told.contains(dir)).collect();
        open.sort_by_key(|(dir, f)| (-f.users, -f.symbols, dir.clone()));
        let above = |dir: &str| told.iter().filter(|t| dir.starts_with(&format!("{t}/"))).max_by_key(|t| t.len()).cloned();
        let one = |(dir, f): &(String, Folder)| {
            obj! {"folder" => dir.as_str(), "files" => f.files, "symbols" => f.symbols, "user_files" => f.users, "described_above" => above(dir)}
        };
        out.insert("folders".into(), Value::from(count));
        out.insert("without_page_count".into(), Value::from(open.len()));
        out.insert("without_page".into(), Value::from(open.iter().take(top).map(one).collect::<Vec<_>>()));
    } else if code::old(store)? {
        out.insert("code_missing".into(), Value::Bool(true));
    }
    let checked = sources::check(store, top)?;
    for key in ["rewrite_count", "rewrite", "unstamped"] {
        out.insert(key.into(), checked.get(key).cloned().unwrap_or(Value::Null));
    }
    Ok(out)
}

/// Headings of a page whose own text has no `kb-ask` note, with the lines they start at.
fn without_ask(text: &str) -> Vec<(usize, String)> {
    let mut out: Vec<(usize, String)> = Vec::new();
    // (line, heading, lines of text, has a question)
    let mut open: Option<(usize, String, usize, bool)> = None;
    let mut close = |x: Option<(usize, String, usize, bool)>| {
        if let Some((line, title, _, _)) = x.filter(|x| x.2 >= TEXT_LINES && !x.3) {
            out.push((line, title));
        }
    };
    let blank = notes::without_block(text);
    let lines = splitlines(&blank, false);
    for (i, (line, fenced)) in lines.iter().zip(notes::fenced(&lines)).enumerate() {
        let bare = line.trim_start();
        let level = line.len() - line.trim_start_matches('#').len();
        if !fenced && (1..=6).contains(&level) && line.get(level..).is_some_and(|t| t.starts_with(' ')) {
            close(open.take());
            open = Some((i + 1, strip(line.trim_start_matches('#')).to_owned(), 0, false));
        } else if let Some(x) = &mut open {
            match notes::note(line).filter(|_| !fenced) {
                Some((kind, list)) => x.3 |= kind == "ask" && !list.is_empty(),
                None => x.2 += usize::from(!bare.is_empty()),
            }
        }
    }
    close(open);
    out
}

pub fn asks(store: &Store, top: usize) -> Res<Row> {
    let (mut list, mut sections, mut done) = (Vec::new(), 0, 0);
    for (path, text) in pages(store)? {
        if LISTS.contains(&rx::basename(&path).to_lowercase().as_str()) {
            continue;
        }
        let open = without_ask(&text);
        if open.is_empty() {
            done += 1;
            continue;
        }
        sections += open.len();
        let shown: Vec<Value> = open.iter().map(|(line, title)| obj! {"line" => *line, "heading" => title.as_str()}).collect();
        list.push((open.len(), obj! {"path" => path, "count" => open.len(), "sections" => shown}));
    }
    list.sort_by_key(|x| std::cmp::Reverse(x.0));
    let mut out = Row::new();
    out.insert("sections_without_ask".into(), Value::from(sections));
    out.insert("pages_without_ask_count".into(), Value::from(list.len()));
    out.insert("pages_done".into(), Value::from(done));
    out.insert("pages_without_ask".into(), Value::from(list.into_iter().take(top).map(|x| x.1).collect::<Vec<_>>()));
    Ok(out)
}

/// The text form of both reports: one line for each folder or page.
pub fn render(data: &Row, limit: usize) -> String {
    let mut out = Vec::new();
    let more = |all: i64, shown: usize| {
        let left = all - i64::try_from(shown).unwrap_or(0);
        (left > 0).then(|| format!("  … {left} more (--top N)"))
    };
    if data.contains_key("pages_without_ask") {
        let list = rows(data, "pages_without_ask");
        out.push(format!("asks: {} section(s) of {} page(s) have no kb-ask line · {} page(s) complete", n(data, "sections_without_ask"), n(data, "pages_without_ask_count"), n(data, "pages_done")));
        for p in &list {
            let heads: Vec<String> = rows(p, "sections").iter().take(4).map(|x| format!("{}:{}", clean(s(x, "heading"), 40), n(x, "line"))).collect();
            let tail = if n(p, "count") > 4 { " …" } else { "" };
            out.push(format!("  {} ({}) {}{tail}", clean(s(p, "path"), 120), n(p, "count"), heads.join(" · ")));
        }
        out.extend(more(n(data, "pages_without_ask_count"), list.len()));
        return text::clean_lines(&out.join("\n"), limit);
    }
    if data.contains_key("folders") {
        let list = rows(data, "without_page");
        out.push(format!("code: {} of {} folder(s) have no page that names or cites them", n(data, "without_page_count"), n(data, "folders")));
        for f in &list {
            let above = if s(f, "described_above").is_empty() { String::new() } else { format!(" · a page names {}/", clean(s(f, "described_above"), 120)) };
            out.push(format!("  {}/ · {} file(s), {} symbol(s), used by {} file(s) outside{above}", clean(s(f, "folder"), 120), n(f, "files"), n(f, "symbols"), n(f, "user_files")));
        }
        out.extend(more(n(data, "without_page_count"), list.len()));
    } else if data.get("code_missing").and_then(Value::as_bool) == Some(true) {
        out.push("code: the index holds no code symbols yet; next: qkb update".to_owned());
    }
    let list = rows(data, "rewrite");
    out.push(format!("pages to look at again: {} · {} page(s) that cite code have no stamp", n(data, "rewrite_count"), n(data, "unstamped")));
    for p in &list {
        out.push(format!("  {} (written {})", clean(s(p, "path"), 120), s(p, "stamped")));
        let changes = rows(p, "changes");
        for c in changes.iter().take(6) {
            let symbol = if s(c, "symbol").is_empty() { String::new() } else { format!(" {}", clean(s(c, "symbol"), 80)) };
            let now = if s(c, "now").is_empty() { String::new() } else { format!(" → {}", clean(s(c, "now"), 120)) };
            out.push(format!("    {}:{symbol} {}{now}", s(c, "state"), clean(s(c, "source"), 120)));
        }
        if changes.len() > 6 {
            out.push(format!("    … {} more", changes.len() - 6));
        }
    }
    out.extend(more(n(data, "rewrite_count"), list.len()));
    text::clean_lines(&out.join("\n"), limit)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_counts_when_a_page_names_it_with_its_slash() {
        let page = "- Source: `app/src/net/` · Files: 3\n- Alias: `SRC/` = `app/src/`\nSee `SRC/store/` and `app/src/ui`.\n";
        let want: BTreeSet<String> = ["app/src", "app/src/net", "app/src/store"].map(str::to_owned).into();
        assert_eq!(named_folders(page), want);
    }

    #[test]
    fn a_name_of_another_module_does_not_count() {
        let imports = [("Row".to_owned(), "table".to_owned()), ("useT".to_owned(), "react-i18next".to_owned())];
        assert!(may_mean("web/hooks/table.ts", "Row", "", &imports));
        assert!(!may_mean("web/hooks/lang.ts", "useT", "", &imports));
        assert!(may_mean("app/store/file.go", "Open", "store", &[]));
        assert!(!may_mean("app/store/file.go", "Context", "context", &[]));
        assert!(may_mean("app/util.h", "fold", "", &[]));
    }

    #[test]
    fn a_section_with_text_and_no_question_is_named() {
        let page = "# T\n\n## Short\none line\n\n## Open\na\nb\n\n## Done\n<!-- kb-ask: When? -->\na\nb\n\n```\n# no heading\n```\n";
        assert_eq!(without_ask(page), [(6, "Open".to_owned())]);
    }
}
