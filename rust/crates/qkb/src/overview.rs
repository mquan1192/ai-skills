//! `q kb overview` (beta): one offline page that shows a whole project. Its parts and who uses whom, what each part holds,
//! which tests and pages go with it, and what no page describes. The numbers come from the index and the manifests; the
//! sentences that only a reader can write come from `.qkb/overview.json` (see `notes`).

pub mod links;
pub mod notes;
pub mod parts;

use crate::brief::text::{clean, n, rows};
use crate::core::{KErr, Res, Row, Store, now, owned, s, safe_path, strs};
use crate::{code, engine, exports, gist, pending, rx, secrets};
use links::CodeFile;
use parts::{Manifest, Part};
use qlib::pyjson::{self, Opts, Value};
use qlib::{fs, obj};
use std::collections::{BTreeMap, BTreeSet, HashMap};

const TEMPLATE: &str = include_str!("data/overview.html");
const TEXTS: [(&str, &str); 3] = [
    ("vi", include_str!("data/overview/vi.json")),
    ("en", include_str!("data/overview/en.json")),
    ("ja", include_str!("data/overview/ja.json")),
];
const PAGE: &str = ".qkb/exports/overview.html";
const DATA: &str = ".qkb/exports/overview.json";

/// The name that `init` writes when nobody gives one.
const UNNAMED: &str = "MyProject";

/// Parts that folders are divided into, for code and for documents.
const CODE_PARTS: usize = 24;
const DOC_PARTS: usize = 12;
/// Items of one list of a part.
pub const LISTED: usize = 8;
/// Folders without a page that are named.
const GAPS: usize = 12;
/// Lines at the top of a file that are looked at for a sentence about it.
const HEAD: usize = 40;
/// Lines at the top of a page that say which folder it is about.
const TOP: usize = 20;

/// A page of the KB.
struct Page {
    path: String,
    title: String,
    text: String,
}

/// Everything that is read once.
struct Project {
    name: String,
    files: Vec<CodeFile>,
    /// The files with code that are no tests, by their place in `parts[..].files`.
    source: Vec<usize>,
    code: Vec<Part>,
    pages: Vec<Page>,
    docs: Vec<Part>,
}

impl Project {
    fn path_of(&self, place: usize) -> Option<&CodeFile> {
        self.files.get(*self.source.get(place)?)
    }
}

fn read(store: &Store) -> Res<Project> {
    let files = if code::wanted(store) && code::ready(store)? { links::code_files(store)? } else { Vec::new() };
    let source: Vec<usize> = files.iter().enumerate().filter(|(_, f)| !f.test).map(|(i, _)| i).collect();
    let paths: Vec<String> = source.iter().filter_map(|i| files.get(*i)).map(|f| f.path.clone()).collect();
    // The page is made to be handed on: what looks like a password or a key is masked here, whatever `skip_secrets` says.
    let masked = |(path, text): (String, String)| {
        let text = secrets::mask(&text).0;
        Page { title: notes::title_of(&path, &text), path, text }
    };
    let pages: Vec<Page> = pending::pages(store)?.into_iter().map(masked).collect();
    let docs: Vec<String> = pages.iter().map(|p| p.path.clone()).collect();
    let folder = || store.root.file_name().map_or_else(|| "project".to_owned(), |n| n.to_string_lossy().into_owned());
    let name = Some(owned(&store.cfg, "project_name")).filter(|n| !n.is_empty() && n != UNNAMED).unwrap_or_else(folder);
    Ok(Project {
        name,
        code: parts::divide(&paths, parts::manifests(store, &paths), CODE_PARTS),
        docs: parts::divide(&docs, BTreeMap::new(), DOC_PARTS),
        files,
        source,
        pages,
    })
}

/// The id of a part on the page and in `.qkb/overview.json`: its folder; a folder of documents ends with a slash, because
/// code can stand in the same one.
fn id_of(part: &Part, docs: bool) -> String {
    if docs { format!("{}/", part.dir) } else { part.dir.clone() }
}

/// The sentence that a file begins with: its first comment that is no licence and no directive.
fn headline(text: &str) -> String {
    let marks = ["//!", "///", "//", "/**", "/*", "*", "\"\"\"", "'''", "#", "--", "<#"];
    let legal = ["copyright", "license", "licence", "spdx", "hereby granted", "without warranty", "applicable law", "\"as is\"", "free software", "in the hope that"];
    let quiet = ["eslint", "@ts-", "pylint", "coding:", "-*-", "use strict"];
    let origin = ["generated", "port of"];
    let (mut open, mut out) = (false, String::new());
    // the mark of the paragraph that holds a licence or says where the file comes from, as long as it goes on
    let mut skip: Option<Option<&&str>> = None;
    for line in text.lines().take(HEAD).map(str::trim) {
        let mark = marks.iter().find(|m| line.starts_with(**m));
        let (comment, was_open) = (mark.is_some() || open, open);
        match mark {
            Some(&("/**" | "/*" | "<#")) => open = !(line.ends_with("*/") || line.ends_with("#>")),
            Some(m @ &("\"\"\"" | "'''")) => open = !was_open && line.matches(*m).count() < 2,
            _ if line.ends_with("*/") || line.ends_with("\"\"\"") || line.ends_with("'''") || line.ends_with("#>") => open = false,
            _ => {}
        }
        if !out.is_empty() && (!comment || out.ends_with(['.', '。', ':', '!', '?'])) {
            break;
        }
        let before = ["#!", "#[", "#include", "#pragma", "#ifndef", "#define", "import", "from ", "use ", "using ", "package", "<?php", "declare(", "'use", "\"use", "@"];
        if line.is_empty() || before.iter().any(|b| line.starts_with(b)) {
            continue;
        }
        if !comment {
            break; // a comment inside the code speaks of its own place
        }
        let said = line.trim_start_matches(|c: char| "/!*#-<\"'".contains(c)).trim_end_matches(['*', '/', '"', '\'', '#', '>', '-', '=']).trim();
        let small = said.to_lowercase();
        if said.is_empty() || skip.is_some_and(|m| m != mark) {
            skip = None;
        }
        if out.is_empty() && (legal.iter().any(|q| small.contains(q)) || origin.iter().any(|q| small.contains(q))) {
            skip = Some(mark);
        }
        if skip.is_some() {
            continue;
        }
        if !out.is_empty() {
            if said.is_empty() || said.starts_with(['@', '\\']) {
                break;
            }
            out = format!("{out} {said}"); // the sentence goes on
            continue;
        }
        if is_sentence(said) && !said.starts_with(['@', '\\']) && !quiet.iter().any(|q| small.contains(q)) {
            said.clone_into(&mut out);
        }
    }
    clean(&out, 200)
}

/// Enough words to say something. Japanese has no spaces.
fn is_sentence(text: &str) -> bool {
    text.split_whitespace().count() > 2 || text.chars().filter(|c| !c.is_ascii()).count() > 8
}

/// Is there no sentence on this line, only links, marks or facts: badges, the switch between two languages, `v1.2 · MIT · beta`?
fn only_links(line: &str) -> bool {
    if line.matches(" · ").count() > 1 {
        return true;
    }
    let mut rest = line.replace("**", "");
    let marked = rest != line || line.contains("](") || line.trim_start().starts_with('<');
    // `[text](target)` and `![text](target)`
    while let Some((start, end)) = rest.find("](").and_then(|mid| Some((rest.get(..mid)?.rfind('[')?, mid + rest.get(mid..)?.find(')')? + 1))) {
        rest.replace_range(start..end, "");
    }
    marked && (line.trim_start().starts_with('<') || rest.split_whitespace().count() < 5)
}

/// The first sentence of a page, without its title.
fn first_sentence(text: &str) -> Option<String> {
    // a sentence can go on over several lines
    let goes_on = |line: &str| line.trim_start().starts_with(|c: char| c.is_alphabetic() || "`\"(“".contains(c)) && line == line.trim_start();
    let mut out = String::new();
    let mut plain = false;
    for line in text.lines().filter(|l| !only_links(l)) {
        out.push(if plain && goes_on(line) { ' ' } else { '\n' });
        out.push_str(line.trim_end());
        plain = goes_on(line);
    }
    gist::sentence(&out, &[]).filter(|t| t.split_whitespace().count() > 3 || t.chars().filter(|c| !c.is_ascii()).count() > 8)
}

/// What a part is, as the project itself says it: the manifest, its README, or a page that names its folder at the top.
fn about(project: &Project, part: &Part, code: bool) -> (String, String) {
    if let Some(m) = part.manifest.as_ref().filter(|m| !m.about.trim().is_empty()) {
        return (clean(&m.about, 300), m.path.clone());
    }
    let page = |want: &dyn Fn(&Page) -> bool| project.pages.iter().filter(|p| want(p)).find_map(|p| Some((first_sentence(&p.text)?, p.path.clone())));
    let top = |p: &Page| p.text.lines().take(TOP).collect::<Vec<_>>().join("\n");
    let in_folder = |dir: &str| page(&|p| rx::parent(&p.path) == dir && stands_for_folder(&p.path));
    // the README of a package can stand above the folder of its code
    let readme = in_folder(&part.dir).or_else(|| in_folder(&rx::parent(&part.manifest.as_ref()?.path)));
    // another page counts when it names the folder at its top and the sentence itself speaks of it
    let speaks = |(said, _): &(String, String)| said.to_lowercase().contains(&rx::basename(&part.dir).to_lowercase());
    let named = || project.pages.iter().filter(|p| pending::named_folders(&top(p)).contains(&part.dir)).filter_map(|p| Some((first_sentence(&p.text)?, p.path.clone()))).find(speaks);
    readme.or_else(|| if code && part.dir != "." { named() } else { None }).unwrap_or_default()
}

/// `README.md`, `index.md`
fn stands_for_folder(path: &str) -> bool {
    matches!(rx::stem(path).to_lowercase().as_str(), "readme" | "index")
}

/// Every folder with code somewhere below it.
fn code_folders(project: &Project) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for place in &project.source {
        let mut dir = project.files.get(*place).map_or_else(|| ".".to_owned(), |f| rx::parent(&f.path));
        while out.insert(dir.clone()) && dir != "." {
            dir = rx::parent(&dir);
        }
    }
    out
}

fn shown(list: &[Value]) -> Value {
    Value::from(list.to_vec())
}

/// Every part as the page shows it.
fn build(store: &Store, project: &Project) -> Res<(Vec<Row>, usize)> {
    let code_ids: BTreeSet<String> = project.code.iter().map(|p| p.dir.clone()).collect();
    let place: HashMap<&str, usize> = project.code.iter().enumerate().map(|(i, p)| (p.dir.as_str(), i)).collect();
    let part_at = |path: &str| parts::owner(path, &code_ids).and_then(|d| place.get(d.as_str()).copied());
    let mut part_of: HashMap<i64, usize> = project.files.iter().filter(|f| f.test).filter_map(|f| Some((f.id, part_at(&f.path)?))).collect();
    for (i, part) in project.code.iter().enumerate() {
        part_of.extend(part.files.iter().filter_map(|f| Some((project.path_of(*f)?.id, i))));
    }
    let found = links::follow(store, &project.files, &part_of, &project.code)?;

    // ---- the pages: which part each one is about, and which pages lead to which
    let page_at: HashMap<&str, usize> = project.pages.iter().enumerate().map(|(i, p)| (p.path.as_str(), i)).collect();
    let code_at: HashMap<&str, usize> = project.files.iter().filter(|f| !f.test).filter_map(|f| Some((f.path.as_str(), *part_of.get(&f.id)?))).collect();
    let doc_of: HashMap<usize, usize> = project.docs.iter().enumerate().flat_map(|(i, p)| p.files.iter().map(move |f| (*f, i))).collect();
    let mut told: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); project.code.len()];
    let folders = code_folders(project);
    for (i, page) in project.pages.iter().enumerate() {
        for dir in pending::named_folders(&page.text) {
            // a folder inside a part, or the part; a folder above several says nothing about one
            if let Some(list) = part_at(&format!("{dir}/x")).filter(|_| dir != "." && folders.contains(&dir)).and_then(|p| told.get_mut(p)) {
                list.insert(i);
            }
        }
    }
    let mut inbound: HashMap<usize, BTreeSet<usize>> = HashMap::new();
    let mut doc_links: BTreeMap<(usize, usize), BTreeSet<usize>> = BTreeMap::new();
    for row in store.rows(&format!("{} AND e.relation!='CONTAINS'", links::PAIRS), [])? {
        let Some(from) = page_at.get(s(&row, "a")).copied() else { continue };
        if let Some(to) = page_at.get(s(&row, "b")).copied() {
            inbound.entry(to).or_default().insert(from);
            if let Some((a, b)) = doc_of.get(&from).zip(doc_of.get(&to)).filter(|(a, b)| a != b) {
                doc_links.entry((*a, *b)).or_default().insert(from);
            }
        } else if let Some(list) = code_at.get(s(&row, "b")).and_then(|p| told.get_mut(*p)) {
            list.insert(from);
        }
    }

    // ---- the parts with code
    let counts = store.rows("SELECT file,count(*) AS n FROM code_symbols WHERE test=0 GROUP BY file", [])?;
    let symbols: HashMap<i64, i64> = counts.iter().map(|r| (n(r, "file"), n(r, "n"))).collect();
    let row_of = links::rows(project.code.len(), &found.links);
    let names = parts::names(&project.code, &project.name);
    let page = |i: usize| project.pages.get(i).map(|p| obj! {"path" => p.path.as_str(), "title" => p.title.as_str()});
    let linked = |i: &usize| inbound.get(i).map_or(0, BTreeSet::len);
    let mut out = Vec::new();
    for i in links::order(&row_of, &found.links) {
        let (Some(part), Some(name)) = (project.code.get(i), names.get(i)) else { continue };
        let mut files: Vec<(i64, &CodeFile)> = part.files.iter().filter_map(|f| project.path_of(*f)).map(|f| (symbols.get(&f.id).copied().unwrap_or(0), f)).collect();
        files.sort_by(|a, b| (b.0, &a.1.path).cmp(&(a.0, &b.1.path)));
        let main: Vec<Value> = files
            .iter()
            .take(LISTED)
            .map(|(n, f)| {
                let text = store.scope.read(&f.path).map(|x| x.0).unwrap_or_default();
                let text = secrets::mask(&text.lines().take(HEAD).collect::<Vec<_>>().join("\n")).0;
                obj! {"path" => f.path.as_str(), "symbols" => *n, "about" => headline(&text)}
            })
            .collect();
        let uses: Vec<Value> = found
            .links
            .iter()
            .filter(|((a, _), _)| *a == i)
            .filter_map(|((_, b), l)| Some(obj! {"id" => id_of(project.code.get(*b)?, false), "files" => l.files.len(), "declared" => l.declared, "sure" => l.sure || l.declared}))
            .collect();
        let used: Vec<Value> = found.used.get(i).into_iter().flatten().map(|u| obj! {"name" => u.name.as_str(), "path" => u.path.as_str(), "line" => u.line, "files" => u.files(), "sure" => u.certain()}).collect();
        let mut pages: Vec<usize> = told.get(i).into_iter().flatten().copied().collect();
        pages.sort_by_key(|p| (std::cmp::Reverse(linked(p)), *p));
        let (text, from) = about(project, part, true);
        let row = obj! {"id" => id_of(part, false), "kind" => "code", "name" => name.as_str(), "about" => text, "about_from" => from,
            "manifest" => part.manifest.as_ref().map(|m: &Manifest| m.path.as_str()), "joined" => part.joined, "row" => row_of.get(i).copied().flatten(),
            "files" => files.len(), "symbols" => files.iter().map(|f| f.0).sum::<i64>(), "tests" => found.tests.get(i).map_or(0, BTreeSet::len),
            "uses" => uses, "main" => shown(&main), "used" => used, "page_count" => pages.len(),
            "pages" => pages.iter().take(LISTED).filter_map(|p| page(*p)).collect::<Vec<_>>()};
        out.extend(row.as_object().cloned());
    }

    // ---- the parts with documents
    let names = parts::names(&project.docs, &project.name);
    for (i, (part, name)) in project.docs.iter().zip(names).enumerate() {
        let mut list = part.files.clone();
        // where to begin: the page that stands for the folder, then the ones that most pages lead to
        let first = |p: &usize| project.pages.get(*p).is_some_and(|x| stands_for_folder(&x.path) && rx::parent(&x.path) == part.dir);
        list.sort_by_key(|p| (!first(p), std::cmp::Reverse(linked(p)), *p));
        let main: Vec<Value> = list.iter().take(LISTED).filter_map(|p| project.pages.get(*p).map(|x| (p, x))).map(|(p, x)| obj! {"path" => x.path.as_str(), "title" => x.title.as_str(), "linked" => linked(p)}).collect();
        let uses: Vec<Value> = doc_links.iter().filter(|((a, _), _)| *a == i).filter_map(|((_, b), l)| Some(obj! {"id" => id_of(project.docs.get(*b)?, true), "files" => l.len(), "declared" => false, "sure" => true})).collect();
        let covers: Vec<Value> = told.iter().enumerate().filter_map(|(c, l)| {
            let count = l.iter().filter(|p| doc_of.get(p) == Some(&i)).count();
            (count > 0).then_some(())?;
            Some(obj! {"id" => id_of(project.code.get(c)?, false), "files" => count, "declared" => false, "sure" => true})
        }).collect();
        let (text, from) = about(project, part, false);
        let row = obj! {"id" => id_of(part, true), "kind" => "docs", "name" => name, "about" => text, "about_from" => from,
            "files" => part.files.len(), "uses" => uses, "covers" => covers, "main" => main};
        out.extend(row.as_object().cloned());
    }
    let links = found.links.len() + doc_links.len();
    Ok((out, links))
}

/// The page and its data; with `worksheet`, first `.qkb/overview.json` with every part that it lacks.
pub fn overview(store: &Store, worksheet: bool) -> Res<Row> {
    let project = read(store)?;
    if project.source.is_empty() && project.pages.is_empty() {
        return Err(KErr::q("The index holds neither pages nor code other than tests; check source_paths and knowledge_paths in .qkb/config.json, then run: qkb update"));
    }
    let (mut parts, links) = build(store, &project)?;
    let ids: Vec<String> = parts.iter().map(|p| owned(p, "id")).collect();

    let dirs: BTreeSet<String> = project.code.iter().map(|p| p.dir.clone()).collect();
    let docs: BTreeSet<String> = project.docs.iter().map(|p| p.dir.clone()).collect();
    let folders = code_folders(&project);
    let pages: BTreeSet<&str> = project.pages.iter().map(|p| p.path.as_str()).collect();
    let part_at = |path: &str| {
        if path.is_empty() {
            return None;
        }
        let path = rx::tidy(&rx::slashes(path));
        let home = if folders.contains(&path) { format!("{path}/x") } else { path.clone() };
        match (pages.contains(path.as_str()), folders.contains(&rx::parent(&home))) {
            (true, _) => parts::owner(&path, &docs).map(|d| format!("{d}/")),
            (false, true) => parts::owner(&home, &dirs).cloned(),
            (false, false) => None,
        }
    };
    let written = notes::load(store, &part_at)?;
    // only after the file was found to be in order
    let added = if worksheet { Some(notes::worksheet(store, &ids.iter().map(String::as_str).collect::<Vec<_>>())?) } else { None };
    let has_notes = written.is_some() || worksheet;
    let mut notes = written.unwrap_or_default();
    for (dir, name, summary) in std::mem::take(&mut notes.parts) {
        let Some(part) = parts.iter_mut().find(|p| s(p, "id") == dir) else {
            notes.problems.push(format!("parts.{dir}: no part has this folder now"));
            continue;
        };
        if !name.is_empty() {
            part.insert("name".into(), Value::from(name));
            part.insert("joined".into(), Value::from(0)); // the reader says what it is
        }
        if !summary.is_empty() {
            part.insert("about".into(), Value::from(summary));
            part.insert("about_from".into(), Value::from(notes::FILE));
        }
    }
    let gaps = pending::report(store, GAPS)?;
    let drift = engine::drift(store)?;
    let (stale, moved) = (drift.changed.len() + drift.deleted.len(), drift.folders.len());
    let tests = project.files.iter().filter(|f| f.test).count();
    let silent = parts.iter().filter(|p| s(p, "about_from") != notes::FILE).count();
    let count = |kind: &str| parts.iter().filter(|p| s(p, "kind") == kind).count();
    let (code_parts, doc_parts) = (count("code"), count("docs"));
    let problems = notes.problems.clone();
    let (flows, route) = (notes.flows.len(), notes.route.len());
    let brief: Vec<Value> = parts.iter().map(|p| obj! {"id" => owned(p, "id"), "kind" => owned(p, "kind"), "name" => owned(p, "name"), "files" => n(p, "files"), "uses" => rows(p, "uses").len()}).collect();
    let mut data = obj! {"at" => now(), "title" => if notes.title.is_empty() { project.name.clone() } else { notes.title }, "intro" => notes.intro, "stale" => stale, "stale_folders" => moved,
        "counts" => obj! {"files" => project.source.len(), "tests" => tests, "pages" => project.pages.len(), "links" => links,
            "symbols" => parts.iter().map(|p| n(p, "symbols")).sum::<i64>()},
        "parts" => parts.into_iter().map(Value::Object).collect::<Vec<_>>(), "flows" => notes.flows, "route" => notes.route,
        "gaps" => obj! {"folders" => n(&gaps, "folders"), "open" => n(&gaps, "without_page_count"), "rewrite" => n(&gaps, "rewrite_count"),
            "list" => gaps.get("without_page").cloned().unwrap_or(Value::Array(Vec::new()))}};
    secrets::mask_json(&mut data);
    let page = exports::page(store, TEMPLATE, &TEXTS, &data)?;
    for (path, text) in [(PAGE, page), (DATA, pyjson::dumps(&data, Opts::utf8().indent(1)) + "\n")] {
        let out = safe_path(&store.root, path)?;
        if let Some(folder) = out.parent() {
            std::fs::create_dir_all(folder)?;
        }
        fs::atomic_write(&out, text.as_bytes())?;
    }

    let mut next = Vec::new();
    if stale + moved > 0 {
        next.push("qkb update".to_owned());
    }
    if !has_notes {
        next.push("qkb overview --worksheet".to_owned());
    }
    let mut out = Row::new();
    for (key, value) in [("output", Value::from(PAGE)), ("data", Value::from(DATA)), ("beta", Value::Bool(true)), ("code_parts", Value::from(code_parts)),
        ("doc_parts", Value::from(doc_parts)), ("links", Value::from(links)), ("parts", Value::from(brief)), ("without_summary", Value::from(silent)),
        ("flows", Value::from(flows)), ("route", Value::from(route)), ("problems", Value::from(problems)), ("stale", Value::from(stale)), ("stale_folders", Value::from(moved)), ("next", Value::from(next))]
    {
        out.insert(key.into(), value);
    }
    if let Some(added) = added {
        out.insert("worksheet".into(), Value::from(notes::FILE));
        out.insert("worksheet_added".into(), Value::from(added));
    }
    Ok(out)
}

/// The text form: where the page is, its parts, and what does not fit any more.
pub fn render(data: &Row, limit: usize) -> String {
    const SHOWN: usize = 20;
    let mut out = vec![
        format!("overview (beta): {}", s(data, "output")),
        format!("data: {} · {} part(s) with code, {} with documents, {} link(s)", s(data, "data"), n(data, "code_parts"), n(data, "doc_parts"), n(data, "links")),
    ];
    let parts = rows(data, "parts");
    for p in parts.iter().take(SHOWN) {
        let id = if s(p, "name") == s(p, "id") { String::new() } else { format!(" ({})", clean(s(p, "id"), 100)) };
        out.push(format!("  {}{id} · {} file(s), uses {}", clean(s(p, "name"), 60), n(p, "files"), n(p, "uses")));
    }
    if parts.len() > SHOWN {
        out.push(format!("  … {} more", parts.len() - SHOWN));
    }
    out.push(format!("written by a reader: {} of {} summaries, {} flow(s), {} stop(s) of the route", parts.len().saturating_sub(usize::try_from(n(data, "without_summary")).unwrap_or(0)), parts.len(), n(data, "flows"), n(data, "route")));
    if data.contains_key("worksheet") {
        out.push(format!("worksheet: {} ({} part(s) added); fill it in and run: qkb overview", s(data, "worksheet"), n(data, "worksheet_added")));
    }
    let problems = strs(data, "problems");
    out.extend(problems.iter().take(8).map(|p| format!("  ⚠ {}", clean(p, 200))));
    if problems.len() > 8 {
        out.push(format!("  ⚠ … {} more (--format json)", problems.len() - 8));
    }
    if n(data, "stale") > 0 {
        out.push(format!("⚠ {} file(s) changed after indexing: update first, then make the page again", n(data, "stale")));
    } else if n(data, "stale_folders") > 0 {
        out.push(format!("⚠ {} folder(s) changed after indexing, files may be new or gone: update first, then make the page again", n(data, "stale_folders")));
    }
    out.extend(strs(data, "next").iter().map(|l| format!("next: {l}")));
    crate::brief::text::clean_lines(&out.join("\n"), limit)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_sentence_of_a_page_goes_on_over_its_lines() {
        let page = "# Shop\n\n**[English](README.en.md)**\n\nVersion 2.1 · MIT licence · part of the Shop set.\n\nOne list of the sites and of\nwhat runs where. More.\n\n- a\n- b\n";
        assert_eq!(first_sentence(page).as_deref(), Some("One list of the sites and of what runs where."));
        assert_eq!(first_sentence("# Shop\n\n- one thing\n"), None);
    }

    #[test]
    fn the_first_comment_that_says_something() {
        for (text, want) in [
            ("//! Who uses whom.\nuse x;", "Who uses whom."),
            ("#!/usr/bin/env python\n# -*- coding: utf-8 -*-\n\"\"\"Reads all the orders.\"\"\"\nimport os", "Reads all the orders."),
            ("/*\n * Copyright 2026 A B C\n */\n\n/**\n * Keeps the stock in order.\n * @module x\n */", "Keeps the stock in order."),
            ("// eslint-disable-next-line all of it\nimport a from 'a';\n// Draws the page of orders", "Draws the page of orders"),
            ("#include <a b c>\n#pragma once and more\nint a b c;", ""),
            ("\"\"\"\nRules for the price.\n\"\"\"\nplain words here stay out", "Rules for the price."),
            ("'''Doc'''\nplain words here stay out", ""),
            ("// Copyright 2015 The Project. See the COPYRIGHT\n// file at the top of this distribution\n//\n// Licensed under X\n// at your option\n//\n// Unless required by applicable law, it\n// comes as it is\n\n//! A list of things.", "A list of things."),
            ("import {\n  a,\n} from 'a';\n// Goes on until the end", ""),
            ("fn a() {}\n// Goes on until the end", ""),
            ("//! Port of tools/orders.py, the\n//! set of tasks. Only `run` changes files.\n//!\n//! Reads all the orders.", "Reads all the orders."),
            ("\"\"\"注文を受け付けて保存するためのモジュール\"\"\"\ndef a():", "注文を受け付けて保存するためのモジュール"),
            ("// Draws the page\n// of all orders. And more.\n// Not this.", "Draws the page of all orders. And more."),
            ("// Draws the page of orders\nlet x = 1;\n// not this one here", "Draws the page of orders"),
            ("", ""),
        ] {
            assert_eq!(headline(text), want, "{text}");
        }
    }
}
