//! The text form of a brief: short lines, the counts first, whole lists only with `--format json`.

use crate::core::{Row, int, on, s};
use crate::gist::one_line;
use qlib::pyjson::Value;
use qlib::text::{len, slice};

pub fn clean(text: &str, width: usize) -> String {
    let text = one_line(text);
    let kept = isize::try_from(width).unwrap_or(isize::MAX) - 1;
    if len(&text) <= width { text } else { format!("{}…", slice(&text, 0, Some(kept))) }
}

fn items<'a>(data: &'a Row, key: &str) -> &'a [Value] {
    data.get(key).and_then(Value::as_array).map_or(&[], Vec::as_slice)
}

pub fn rows<'a>(data: &'a Row, key: &str) -> Vec<&'a Row> {
    items(data, key).iter().filter_map(Value::as_object).collect()
}

fn words(data: &Row, key: &str) -> Vec<String> {
    items(data, key).iter().filter_map(Value::as_str).map(|w| clean(w, 90)).collect()
}

pub fn n(data: &Row, key: &str) -> i64 {
    int(data, key).unwrap_or(0)
}

/// `label: a, b … 4 more`
fn listed(label: &str, list: &[String], all: i64, top: usize) -> Option<String> {
    let shown: Vec<&str> = list.iter().take(top).map(String::as_str).collect();
    let more = all - i64::try_from(shown.len()).unwrap_or(0);
    let tail = if more > 0 { format!(" … {more} more") } else { String::new() };
    (!shown.is_empty()).then(|| format!("{label}: {}{tail}", shown.join(", ")))
}

/// `path:12 (3 places, likely) in a, b`
fn user(u: &Row) -> String {
    let mut notes = Vec::new();
    if n(u, "places") > 1 {
        notes.push(format!("{} places", n(u, "places")));
    }
    if s(u, "tier") == "likely" {
        notes.push("likely".to_owned());
    }
    let notes = if notes.is_empty() { String::new() } else { format!(" ({})", notes.join(", ")) };
    let callers = words(u, "in").join(", ");
    let callers = if callers.is_empty() { String::new() } else { format!(" in {callers}") };
    let path = clean(s(u, "path"), 120);
    if n(u, "line") == 0 { format!("{path} (imports it)") } else { format!("{path}:{}{notes}{callers}", n(u, "line")) }
}

fn same_name(used: &Row, check: &str) -> Option<String> {
    let places = n(used, "same_name");
    let check = if check.is_empty() { "run brief on one function for the check command".to_owned() } else { format!("check: {}", clean(check, 100)) };
    (places > 0).then(|| format!("not counted: {places} place(s) in {} file(s) share only the name; {check}", n(used, "same_name_files")))
}

fn users(data: &Row, top: usize, out: &mut Vec<String>) {
    let Some(used) = data.get("used_by").and_then(Value::as_object) else { return };
    let (files, places, tests) = (n(used, "files"), n(used, "places"), n(used, "test_files"));
    if places == 0 {
        let named = data.get("named_in").and_then(Value::as_object).is_some_and(|m| n(m, "files") > 0);
        let known = match (named, n(used, "same_name") > 0) {
            (_, true) => "no use found that is sure or likely",
            (true, _) => "no call found, but the name stands in other files",
            _ => "no use found in the indexed code of this language (reflection, configuration and other repositories are not seen)",
        };
        out.push(format!("used by: {known}"));
    } else {
        let split = if n(used, "likely") > 0 { format!(" ({} sure, {} likely)", n(used, "sure"), n(used, "likely")) } else { String::new() };
        out.push(format!("used by: {places} place(s){split} · {files} file(s), {} other folder(s) · {tests} test file(s)", n(used, "other_folders")));
        let list = rows(used, "list");
        out.extend(list.iter().take(top).map(|u| format!("  {}", user(u))));
        let more = files - i64::try_from(list.len().min(top)).unwrap_or(0);
        if more > 0 {
            out.push(format!("  … {more} more file(s)"));
        }
    }
    out.extend(Some(s(data, "not_seen")).filter(|t| !t.is_empty()).map(|t| format!("note: {t}")));
    out.extend(mentions("also in", data, top.div_ceil(2)));
    let quiet: Vec<String> = [("not_followed", "type(s) or constant(s)"), ("functions_not_followed", "function(s)")].iter().filter(|q| n(data, q.0) > 0).map(|q| format!("{} {}", n(data, q.0), q.1)).collect();
    if !quiet.is_empty() {
        out.push(format!("not followed: {} without a call that is seen; ask brief for one by its name", quiet.join(", ")));
    }
    out.extend(contracts(data, top));
    out.extend(same_name(used, s(data, "check")));
    out.extend(listed("tests", &words(used, "tests"), tests, top.div_ceil(2)));
}

/// Files that hold the word: types in signatures, constants, handlers, and comments as well.
fn mentions(label: &str, data: &Row, top: usize) -> Option<String> {
    let found = data.get("named_in")?.as_object()?;
    let list: Vec<String> = rows(found, "list").iter().map(|m| format!("{}:{}", clean(s(m, "path"), 120), n(m, "line"))).collect();
    listed(&format!("{label} {} file(s), as a word only", n(found, "files")), &list, n(found, "files"), top)
}

/// Interfaces and types that must change together with a signature.
fn contracts(data: &Row, top: usize) -> Option<String> {
    let list: Vec<String> = rows(data, "same_contract").iter().map(|c| format!("{} {}:{}", clean(s(c, "name"), 80), clean(s(c, "path"), 120), n(c, "line"))).collect();
    listed("same contract (a new signature must reach these and their callers too)", &list, n(data, "same_contract_count"), top)
}

fn page(p: &Row) -> String {
    let status = if s(p, "status").is_empty() { String::new() } else { format!(" [{}]", clean(s(p, "status"), 20)) };
    let kind = if s(p, "type").is_empty() { "page".to_owned() } else { clean(s(p, "type"), 20) };
    let risk = if on(p, "risk") { " ⚠" } else { "" };
    let title = if s(p, "heading") == s(p, "title") || s(p, "title").is_empty() { clean(s(p, "heading"), 90) } else { format!("{} > {}", clean(s(p, "title"), 60), clean(s(p, "heading"), 60)) };
    format!("  {kind}{status}{risk} {title} — {}:{} ({}) {}", clean(s(p, "path"), 120), n(p, "start"), s(p, "why"), clean(s(p, "id"), 64))
}

fn pages(data: &Row, top: usize, out: &mut Vec<String>) {
    let list = rows(data, "pages");
    if n(data, "kb_pages") == 0 {
        out.push("KB: no page is indexed".to_owned());
        return;
    }
    if list.is_empty() {
        out.push(format!("KB: nothing cites or names it ({} pages read)", n(data, "kb_pages")));
        return;
    }
    out.push(format!("KB: {} section(s) about it", n(data, "page_count")));
    out.extend(list.iter().take(top).map(|p| page(p)));
    let more = n(data, "page_count") - i64::try_from(list.len().min(top)).unwrap_or(0);
    if more > 0 {
        out.push(format!("  … {more} more"));
    }
}

fn folders(data: &Row, key: &str, label: &str, top: usize, out: &mut Vec<String>) {
    let list = rows(data, key);
    if !list.is_empty() {
        out.push(format!("{label}:"));
        out.extend(list.iter().take(top).map(|f| format!("  {} ({}): {}", clean(s(f, "folder"), 120), n(f, "places"), words(f, "names").join(", "))));
    }
}

fn change(c: &Row, out: &mut Vec<String>) {
    let place = format!("{} {}:{}", clean(s(c, "name"), 80), clean(s(c, "path"), 120), n(c, "line"));
    match s(c, "state") {
        "removed" => {
            let named = n(c, "still_named");
            let list: Vec<String> = rows(c, "list").iter().map(|p| format!("{}:{}", clean(s(p, "path"), 120), n(p, "line"))).collect();
            let other = if on(c, "name_exists_elsewhere") { " (the name exists elsewhere too)" } else { "" };
            out.push(match mentions("still in", c, 4) {
                found if named > 0 => format!("removed: {place} · {named} place(s) still name it{other}: {}{}", list.join(", "), found.map(|f| format!(" · {f}")).unwrap_or_default()),
                Some(found) => format!("removed: {place} · {found}{other}"),
                None => format!("removed: {place} · not found in the {} files read", s(c, "language")),
            });
        }
        state => {
            let used = c.get("used_by").and_then(Value::as_object).cloned().unwrap_or_default();
            let label = if state == "signature" { "signature changed" } else { "changed" };
            let users: Vec<String> = rows(&used, "list").iter().map(|u| user(u)).collect();
            let same = if n(&used, "same_name") > 0 { format!(" · {} place(s) share only the name", n(&used, "same_name")) } else { String::new() };
            let inside = c.get("in_change").and_then(Value::as_object).cloned().unwrap_or_default();
            let also = if n(&inside, "places") > 0 { format!(" · {} place(s) in changed files", n(&inside, "places")) } else { String::new() };
            let word = mentions(" · also in", c, 3).unwrap_or_default();
            out.push(format!("{label}: {place} · used by {} file(s) outside this change{also}{same}{word}", n(&used, "files")));
            if !users.is_empty() {
                let more = n(&used, "files") - i64::try_from(users.len()).unwrap_or(0);
                let more = if more > 0 { format!("; … {more} more") } else { String::new() };
                out.push(format!("  {}{more}", users.join("; ")));
            }
            if state == "signature" {
                let list: Vec<String> = rows(&inside, "list").iter().map(|p| format!("{}:{}", clean(s(p, "path"), 120), n(p, "line"))).collect();
                out.extend(listed("  look at these in the change too", &list, n(&inside, "places"), 6));
            }
            out.extend(Some(s(c, "not_seen")).filter(|t| !t.is_empty()).map(|t| format!("  note: {t}")));
            out.extend(contracts(c, 4).map(|line| format!("  {line}")));
        }
    }
}

fn diff(data: &Row, top: usize) -> Vec<String> {
    let count = data.get("count").and_then(Value::as_object).cloned().unwrap_or_default();
    let mut out = vec![format!(
        "brief --diff {}: {} code file(s) · {} removed, {} with a new signature, {} changed inside, {} new",
        clean(s(data, "base"), 60), n(data, "code_files"), n(&count, "removed"), n(&count, "signature"), n(&count, "body"), n(&count, "new")
    )];
    let list = rows(data, "changes");
    for c in list.iter().take(top * 2) {
        change(c, &mut out);
    }
    let all: i64 = ["removed", "signature", "body"].iter().map(|k| n(&count, k)).sum();
    let more = all - i64::try_from(list.len().min(top * 2)).unwrap_or(0);
    if more > 0 {
        out.push(format!("… {more} more change(s)"));
    }
    out.extend(listed("new", &words(data, "new"), n(&count, "new"), top));
    if n(data, "left_out") > 0 {
        out.push(format!("⚠ {} more code file(s) of this change were not read", n(data, "left_out")));
    }
    out.extend(listed("⚠ has merge conflicts, only the first side is read", &words(data, "merge_conflicts"), i64::try_from(items(data, "merge_conflicts").len()).unwrap_or(0), 4));
    out.extend(listed("⚠ too large, packed or not readable", &words(data, "not_read"), i64::try_from(items(data, "not_read").len()).unwrap_or(0), 4));
    out.extend(listed("not in the index", &words(data, "not_indexed"), i64::try_from(items(data, "not_indexed").len()).unwrap_or(0), 4));
    out.extend(listed("tests", &words(data, "tests"), n(data, "test_files"), top));
    out
}

fn one(data: &Row, top: usize) -> Vec<String> {
    let target = data.get("target").and_then(Value::as_object).cloned().unwrap_or_default();
    let label = clean(s(&target, "label"), 120);
    let mut out = Vec::new();
    match s(&target, "type") {
        "CODE_SYMBOL" => {
            out.push(format!("brief: {label} ({}) {}:{}-{}", s(&target, "kind"), clean(s(&target, "path"), 120), n(&target, "start"), n(&target, "end")));
            let note = if s(&target, "comment").is_empty() { s(&target, "signature") } else { s(&target, "comment") };
            if !note.is_empty() {
                out.push(format!("  {}", clean(note, 200)));
            }
        }
        "FOLDER" => out.push(format!("brief: {label}/ · {} code file(s), {} symbol(s)", n(&target, "files"), n(data, "symbol_count"))),
        _ => out.push(format!("brief: {label} · {} symbol(s)", n(data, "symbol_count"))),
    }
    users(data, top, &mut out);
    let used: Vec<String> = rows(data, "symbols").iter().map(|x| format!("{} ({} files)", clean(s(x, "name"), 80), n(x, "files"))).collect();
    out.extend(listed("most used", &used, 0, top));
    folders(data, "called_by_folders", "called by", top, &mut out);
    folders(data, "calls_folders", "calls", top, &mut out);
    let calls = words(data, "calls");
    out.extend(listed("calls", &calls, 0, top));
    out
}

/// At most `limit` characters: every list becomes shorter, the counts stay.
pub fn render(data: &Row, limit: usize) -> String {
    let mut top = 10;
    loop {
        let mut out = if data.contains_key("base") { diff(data, top) } else { one(data, top) };
        pages(data, top, &mut out);
        if on(data, "stale") || n(data, "index_older_for") > 0 {
            out.push("⚠ the index is older than these files: update, then ask again".to_owned());
        } else if let Some(since) = data.get("changed_since").and_then(Value::as_object) {
            out.push(format!("note: {} file(s) and {} folder(s) changed since the last update; a use written there is not seen", n(since, "files"), n(since, "folders")));
        }
        let next: Vec<String> = words(data, "next");
        out.extend(next.iter().map(|l| format!("next: {l}")));
        let text = out.join("\n");
        if len(&text) < limit || top <= 1 {
            return if len(&text) < limit { text } else { clean_lines(&text, limit) };
        }
        top = top * 2 / 3;
    }
}

pub fn clean_lines(text: &str, limit: usize) -> String {
    let mut out = String::new();
    for line in text.lines() {
        if len(&out) + len(line) + 40 > limit {
            out.push_str("… cut: use --max-chars or --format json");
            break;
        }
        out.push_str(line);
        out.push('\n');
    }
    out.trim_end().to_owned()
}
