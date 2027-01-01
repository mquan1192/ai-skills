//! Port of plugins/q-kb/engine/scripts/qkb.py @17eb07f4cf07.
//!
//! `q kb`: offline, source-grounded knowledge tools for a repository. `--root` stands before the command word, every other
//! option after it. Exit code: 0 done, 1 `verify` found a problem, 2 error, 3 / 4 a name stands for several nodes / none.

use crate::core::{
    Cfg, INDEX, KErr, NEW_KEYS, Res, Row, Scope, Store, UNREADABLE, VERSION, defaults, int, load_config, now, on, s, safe_path, size, strs, val,
};
use crate::engine::{self, Search, Walk};
use crate::gist::one_line;
use crate::semantic::{self, Review};
use crate::{benchmark, brief, context, exports, ingest, migrate, ops, overview, pending, reports, router, sources, usage, vectors};
use qlib::args::{self, Args, Opt, Pos, Spec};
use qlib::err::QErr;
use qlib::pyjson::{self, Opts, Value};
use qlib::text::{len, py_int, slice};
use qlib::{fs, obj, out};
use rusqlite::Connection;
use std::path::{Path, PathBuf};
use std::time::Instant;

// ---------------------------------------------------------------- command line

const FORMAT: Opt = Opt::value("format").choices(&["json", "text"]).help("json or text (default text)");
const MAX_CHARS: Opt = Opt::value("max-chars").int().help("Maximum rendered response characters, including metadata");
const MAX_TOKENS: Opt = Opt::value("max-tokens").int().help("Conservative UTF-8 byte-based token estimate budget");
const TOP: Opt = Opt::value("top").int().help("Maximum number of items");
const DEPTH: Opt = Opt::value("depth").int().help("Graph depth, 1 to 8");
const PROJECT: Opt = Opt::value("project").help("Only paths of this project (first segment below a project root)");
const SEMANTIC: Opt = Opt::value("semantic")
    .choices(&["auto", "on", "off"])
    .help("Model search: auto (only when the router needs it; default), on, off");
const DIRECTION: Opt = Opt::value("direction").choices(&["in", "out", "both"]).help("Edge direction");
const DEEP: Opt = Opt::flag("deep").help("Hash every scoped file, not only those whose size or modification time changed");
const DRY_RUN: Opt = Opt::flag("dry-run").help("Only report what would happen");
const APPLY: Opt = Opt::flag("apply").help("Write; without it the command only reports");
const QUERY: Pos = Pos::one("query");
const NODE: Pos = Pos::one("node");

/// A command: its words and its one-line description.
struct Command {
    spec: Spec,
    help: &'static str,
}

macro_rules! commands {
    ($($name:literal, $help:literal, [$($opt:expr),*], [$($pos:expr),*];)+) => {
        &[$(Command {
            spec: Spec::new(concat!("q kb ", $name), &[FORMAT, MAX_CHARS, MAX_TOKENS $(, $opt)*], &[$($pos),*]),
            help: $help,
        }),+]
    };
}

const COMMANDS: &[Command] = commands! {
    "doctor", "Check SQLite, FTS5 and configuration without modifying files", [], [];
    "init", "Preview scope or create missing configuration without overwrite", [DRY_RUN], [];
    "build", "Index configured corpus; existing history and approvals preserved",
        [Opt::flag("full").help("Reparse all scoped files; preserve review/history tables")], [];
    "update", "Hash-based incremental update", [], [];
    "status", "Check live file hashes and current scope",
        [DEEP, Opt::flag("quick").help("No folder walk; hash only indexed files whose size or modification time changed")], [];
    "search", "Compact ranked section/symbol search", [SEMANTIC, TOP, PROJECT], [QUERY];
    "explore", "Compact search plus bounded graph context in one response", [SEMANTIC, TOP, DEPTH, PROJECT], [QUERY];
    "read", "Read exact current source spans by chunk/section/node ID",
        [Opt::value("expand").int().help("Also return N neighbouring chunks before and after (default 1)")], [Pos::one("id")];
    "map", "Compact project map and directory subsystem candidates", [TOP, PROJECT], [];
    "related", "Explore current graph relationships", [TOP, DEPTH, PROJECT, DIRECTION], [NODE];
    "path", "Find a directed current approved path", [DEPTH, DIRECTION], [Pos::one("source"), Pos::one("target")];
    "impact", "Traverse incoming known dependency edges", [TOP, DEPTH, PROJECT], [NODE];
    "verify", "Validate SQLite, source freshness and graph integrity",
        [Opt::flag("links").help("Group extracted references by resolution; broken ones with file and line"), TOP], [];
    "semantic", "Import, inspect and explicitly review inferred proposals",
        [Opt::value("reviewer").help("Who decided"), Opt::value("reason").help("Why"),
         Opt::flag("human-approved").help("A person has reviewed the evidence"),
         Opt::flag("ack-conflicts").help("A person has resolved the conflicts shown")],
        [Pos::one("action").help("import, list, show, validate, approve or reject"), Pos::optional("value")];
    "export", "Bounded offline JSON/GraphML/Mermaid/HTML export",
        [TOP, DEPTH, Opt::value("kind").choices(&["json", "graphml", "mermaid", "html"]).help("Default html"),
         Opt::value("node").help("Start node")], [];
    "overview", "Beta: one offline page of the whole project: its parts, who uses whom, their files, tests and pages, and what no page describes",
        [Opt::flag("worksheet").help("First create .qkb/overview.json, or add the parts that it lacks: there a reader writes summaries, flows and the reading route")], [];
    "benchmark", "Run labeled local retrieval benchmark against a text baseline", [],
        [Pos::one("questions").help("Repository-relative JSON file containing labeled questions")];
    "backup", "Create a consistent SQLite backup inside .qkb/backups", [], [];
    "migrate", "Upgrade an older index schema: backup, keep proposals/reviews/history, rebuild, verify", [DRY_RUN], [];
    "embed", "Model search is not part of this version: explains what is configured", [APPLY], [];
    "maintain", "Maintenance: prune-history (after backup; dry run unless --apply)",
        [Opt::value("days").int().help("Prune history rows older than this many days (default 90)"), APPLY],
        [Pos::one("action").help("prune-history")];
    "query", "Route one question to search / explore / related / impact / path (route and reason shown)",
        [SEMANTIC, TOP, DEPTH, PROJECT], [Pos::one("question")];
    "changes", "List-only: files new / changed / deleted since the last update, and documents that no page took in yet (writes nothing)", [DEEP], [];
    "brief", "Before a change: who uses this file, folder or symbol, its tests, and what the KB says about it; --diff: the same for changed code",
        [Opt::flag("diff").help("The functions that differ from --base (working files, new files included)"),
         Opt::value("base").help("Commit, branch or tag for --diff (default HEAD)")],
        [Pos::optional("target").help("path, path:line, folder/, symbol name or ID")];
    "stamp", "Keep at the end of a page the state of the sources it cites, right after the page was compared with them; verify then names what changed",
        [APPLY], [Pos::one_or_more("page")];
    "pending", "What the KB lacks: folders of code without a page, the most used first, and pages whose sources changed; --asks: sections without example questions",
        [TOP, Opt::flag("asks").help("Sections that have no kb-ask line")], [];
    "hubs", "Hub pages (linked from the most other pages) and orphan pages (no inbound link)", [TOP, PROJECT], [];
};

impl Command {
    fn name(&self) -> &'static str {
        self.spec.prog.strip_prefix("q kb ").unwrap_or(self.spec.prog)
    }
}

/// One command with its options.
pub struct Call {
    pub command: &'static str,
    pub args: Args,
    max_chars: Option<usize>,
    max_tokens: Option<usize>,
}

impl Call {
    /// The question or node of a lookup command.
    pub fn subject(&self) -> &str {
        ["query", "question", "node", "target"].iter().find_map(|k| self.args.pos(k)).unwrap_or("")
    }

    fn number(&self, name: &str) -> Option<usize> {
        self.args.int(name).and_then(|n| usize::try_from(n).ok())
    }

    fn json(&self) -> bool {
        self.args.value("format") == Some("json")
    }
}

fn usage_err(message: &str) -> QErr {
    QErr::usage(format!("q kb: {message}"))
}

fn help() {
    out::line(&format!("usage: q kb [--root ROOT] <command> [options]\n\nQ-KnowledgeBase {VERSION} - offline Markdown knowledge engine\n"));
    out::line("  --root ROOT   Repository root; place this option before the command (default: this folder, or the nearest parent that holds .qkb/config.json)");
    out::line("  --version     Print the engine version\n\ncommands:");
    for c in COMMANDS {
        out::line(&format!("  {:<11}{}", c.name(), c.help));
    }
}

/// `--expand` takes an optional number: alone it means 1.
fn expand_default(argv: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for (i, word) in argv.iter().enumerate() {
        out.push(word.clone());
        if word == "--expand" && argv.get(i + 1).is_none_or(|next| py_int(next).is_none()) {
            out.push("1".into());
        }
    }
    out
}

/// `Ok(None)` = help or version was printed.
fn parse(argv: &[String]) -> Result<Option<(PathBuf, Call)>, QErr> {
    let mut root = String::new(); // empty = not given: `main` looks for the project
    let mut words = argv.iter();
    let command = loop {
        let word = words.next().ok_or_else(|| usage_err("the following arguments are required: command"))?;
        match word.as_str() {
            "--root" => root.clone_from(words.next().ok_or_else(|| usage_err("argument --root: expected one argument"))?),
            "--version" => {
                out::line(VERSION);
                return Ok(None);
            }
            "-h" | "--help" => {
                help();
                return Ok(None);
            }
            w if w.starts_with("--root=") => root = w.trim_start_matches("--root=").to_owned(),
            w if w.starts_with('-') => return Err(usage_err(&format!("unrecognized arguments: {w}"))),
            w => {
                let known = COMMANDS.iter().find(|c| c.name() == w);
                break known.ok_or_else(|| usage_err(&format!("argument command: invalid choice: '{w}'")))?;
            }
        }
    };
    let mut rest: Vec<String> = words.cloned().collect();
    if command.name() == "read" {
        rest = expand_default(&rest);
    }
    let Some(args) = args::parse(&command.spec, &rest)? else { return Ok(None) };
    for option in ["max-chars", "max-tokens", "top", "depth", "days"] {
        if args.int(option).is_some_and(|n| n < 1) {
            return Err(usage_err(&format!("argument --{option}: must be positive")));
        }
    }
    let actions: &[&str] = match command.name() {
        "maintain" => &["prune-history"],
        "semantic" => &["import", "list", "show", "validate", "approve", "reject"],
        _ => &[],
    };
    if let Some(action) = args.pos("action").filter(|a| !actions.contains(a)) {
        return Err(usage_err(&format!("argument action: invalid choice: '{action}'")));
    }
    let mut call = Call { command: command.name(), args, max_chars: None, max_tokens: None };
    call.max_chars = call.number("max-chars");
    call.max_tokens = call.number("max-tokens");
    Ok(Some((PathBuf::from(root), call)))
}

// ---------------------------------------------------------------- output

// Lookup output reaches the model: summary first, exact next commands, one hard size cap.
const LOOKUP: [&str; 5] = ["search", "query", "explore", "read", "changes"];
const MAX_LOOKUP_CHARS: usize = 30_000;
/// Summary lines in text output; the whole text stays under 40 lines.
const TEXT_LINES: usize = 30;

/// Structured text keeps identifiers and provenance and is readable in a terminal.
fn render(v: &Value, json: bool) -> String {
    pyjson::dumps(v, if json { Opts::utf8().compact() } else { Opts::utf8().indent(2) })
}

/// Retrieved text is data: one line, no control characters, at most `width` characters.
fn clean(text: &str, width: usize) -> String {
    let text = one_line(text);
    let kept = isize::try_from(width).unwrap_or(isize::MAX) - 1;
    if len(&text) <= width { text } else { format!("{}…", slice(&text, 0, Some(kept))) }
}

/// The ID a hit is read by.
fn hit_id(hit: &Row) -> &str {
    if s(hit, "section_id").is_empty() { s(hit, "id") } else { s(hit, "section_id") }
}

fn hits(data: &Row) -> Vec<&Row> {
    data.get("results").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_object).collect()
}

/// `n. score id path:start-end — heading`.
fn hit_line(n: usize, r: &Row) -> String {
    let mut span = clean(s(r, "path"), 120);
    let (first, last) = (int(r, "start"), int(r, "end"));
    if first.is_some() || last.is_some() {
        // Unknown line numbers (STALE result): the path only.
        let line = |n: Option<i64>| n.map_or_else(|| "?".to_owned(), |n| n.to_string());
        span.push_str(&format!(":{}-{}", line(first), line(last)));
    }
    let score = r.get("score").and_then(Value::as_f64).map_or_else(|| "-".to_owned(), |x| format!("{x:.1}"));
    let id = if hit_id(r).is_empty() { "-" } else { hit_id(r) };
    let status = s(r, "source_status");
    let flag = if matches!(status, "" | "CURRENT") { String::new() } else { format!(" [{}]", clean(status, 12)) };
    let title = if s(r, "heading").is_empty() { s(r, "title") } else { s(r, "heading") };
    clean(&format!("{n}. {score} {} {span}{flag} — {}", clean(id, 64), clean(title, 80)), 200)
}

/// `code: name (kind) path:start-end id — comment`.
fn code_line(r: &Row) -> String {
    let line = |key: &str| int(r, key).map_or_else(|| "?".to_owned(), |n| n.to_string());
    let status = s(r, "source_status");
    let flag = if matches!(status, "" | "CURRENT") { String::new() } else { format!(" [{}]", clean(status, 12)) };
    let place = format!("{}:{}-{}{flag}", clean(s(r, "path"), 120), line("start"), line("end"));
    let note = if s(r, "comment").is_empty() { s(r, "signature") } else { s(r, "comment") };
    clean(&format!("code: {} ({}) {place} {} — {}", clean(s(r, "label"), 80), s(r, "kind"), clean(s(r, "id"), 64), clean(note, 100)), 240)
}

/// Adds `summary` (one line per item) and `next` (exact commands) to search / query / changes results. `next` is built
/// only from engine identifiers and the caller's own arguments, never from page text.
fn summarize(data: &mut Row, call: &Call, cfg: &Cfg) {
    if data.contains_key("error") {
        return;
    }
    let (mut lines, mut next, mut code_lines) = (Vec::new(), Vec::new(), Vec::<String>::new());
    if call.command == "changes" {
        for (label, key) in [("new", "new"), ("changed", "changed"), ("deleted", "deleted")] {
            let paths = val(data, key);
            lines.extend(crate::core::texts(&paths).into_iter().map(|p| format!("{label} {}", clean(p, 160))));
        }
        let skipped = val(data, "skipped");
        let line = |v: &Value| v.as_object().map(|f| format!("skipped {}: {}", clean(s(f, "path"), 160), s(f, "reason")));
        let skipped: Vec<String> = skipped.as_array().into_iter().flatten().filter_map(line).collect();
        if !lines.is_empty() || on(data, "config_changed") || on(data, "text_format_old") || on(data, "link_rules_old") || on(data, "code_index_old") {
            next.push("qkb update".to_owned());
        }
        let waiting = val(data, "not_ingested");
        lines.extend(crate::core::texts(&waiting).into_iter().map(|p| format!("not ingested {}", clean(p, 160))));
        lines.extend(skipped);
    } else if matches!(call.command, "search" | "query") && data.get("results").is_some_and(Value::is_array) {
        let results = hits(data);
        lines.extend(results.iter().enumerate().map(|(i, r)| hit_line(i + 1, r)));
        let safe = |id: &&str| (8..=64).contains(&id.len()) && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
        let code = val(data, "code");
        let code: Vec<&Row> = code.as_array().into_iter().flatten().filter_map(Value::as_object).collect();
        code_lines = code.iter().map(|r| code_line(r)).collect();
        if let Some(best) = results.iter().chain(&code).map(|r| hit_id(r)).find(safe) {
            next.push(format!("qkb read {best}"));
        }
        let top = call.number("top").unwrap_or_else(|| size(cfg, "query_top_k"));
        if results.len() >= top && top < 1000 {
            let words = pyjson::dumps(&Value::from(clean(call.subject(), 200)), Opts::utf8());
            next.push(format!("qkb {} {words} --top {}", call.command, (top * 2).min(1000)));
        }
    } else {
        return;
    }
    data.insert("summary".into(), Value::from(lines));
    data.insert("next".into(), Value::from(next));
    if !code_lines.is_empty() {
        data.insert("code_summary".into(), Value::from(code_lines));
    }
}

/// Text output of search / query / changes: at most 40 short lines; the full result is `--format json`.
fn render_summary(data: &Row, call: &Call, limit: usize) -> String {
    let results = hits(data);
    let changes = call.command == "changes";
    let head = if changes {
        let config = if on(data, "config_changed") { " · config changed" } else { "" };
        let waiting = int(data, "not_ingested_count").filter(|n| *n > 0).map_or_else(String::new, |n| format!(" · {n} source(s) not ingested yet"));
        format!("changes: {} file(s) · state: {}{config}{waiting}", int(data, "count").unwrap_or(0), shown(data, "state"))
    } else {
        let of = int(data, "candidates").map_or_else(String::new, |n| format!(" of {n} candidates"));
        let route = s(data, "route");
        let route = if route.is_empty() { String::new() } else { format!(" · route: {}", clean(route, 20)) };
        // How much of the question the best section covers: "1 of 4 terms" is a weak hit.
        let part = |key: &str| data.get("coverage").and_then(|c| c.get(key)).and_then(Value::as_i64).unwrap_or(0);
        let (best, concepts) = (part("best"), part("concepts"));
        let matched = if best > 0 { format!(" · match: {best} of {concepts} terms") } else { String::new() };
        format!("{}: {} result(s){of}{matched}{route}", call.command, results.len())
    };
    let lines = |key: &str| -> Vec<String> { strs(data, key).into_iter().map(str::to_owned).collect() };
    let body = lines("summary");
    // The gist (one quoted sentence) under each hit, only while the whole text stays within 40 lines.
    let gists: Vec<&str> = if changes { Vec::new() } else { results.iter().map(|r| s(r, "gist")).collect() };
    let stale = results.iter().filter(|r| matches!(s(r, "source_status"), "STALE" | "BROKEN")).count();
    let mut tail = lines("code_summary");
    if stale > 0 {
        tail.push(format!(
            "⚠ Source is STALE: {stale} of {} result(s) changed after indexing; the KB may be out of date",
            results.len()
        ));
    } else if changes && s(data, "state") == "STALE" {
        tail.push("⚠ Source is STALE: the index is older than these files".to_owned());
    }
    tail.extend(lines("next").iter().map(|l| format!("next: {l}")));
    tail.push("full output: --format json".to_owned());
    let mut shown = body.len().min(TEXT_LINES);
    let mut with_gist = gists.iter().any(|g| !g.is_empty()) && shown * 2 <= TEXT_LINES;
    loop {
        let mut out = vec![head.clone()];
        for (i, line) in body.iter().take(shown).enumerate() {
            out.push(line.clone());
            if let Some(gist) = gists.get(i).filter(|g| with_gist && !g.is_empty()) {
                out.push(format!("   > {}", clean(gist, 160)));
            }
        }
        if shown < body.len() {
            out.push(format!("… {} more (use --format json)", body.len() - shown));
        }
        out.extend(tail.iter().cloned());
        let text = out.join("\n");
        if len(&text) < limit || shown == 0 {
            return text;
        }
        // A small budget drops the gists before it drops hits.
        if with_gist { with_gist = false } else { shown -= 1 }
    }
}

/// `str(data.get(key))`.
fn shown(data: &Row, key: &str) -> String {
    let v = val(data, key);
    v.as_str().map_or_else(|| pyjson::repr(&v), str::to_owned)
}

/// Every long text of a result (content, quotation), in document order.
fn each_text(v: &mut Value, visit: &mut dyn FnMut(&mut String)) {
    match v {
        Value::Object(m) => {
            for (key, value) in m.iter_mut().filter(|(k, _)| *k != "_output") {
                match value {
                    Value::String(t) if matches!(key.as_str(), "content" | "snippet" | "evidence" | "rationale") => {
                        if len(t) > 80 {
                            visit(t);
                        }
                    }
                    other => each_text(other, visit),
                }
            }
        }
        Value::Array(a) => a.iter_mut().for_each(|x| each_text(x, visit)),
        _ => {}
    }
}

/// Halve the longest text; false when there is none.
fn cut_longest(result: &mut Value) -> bool {
    let (mut longest, mut at, mut n) = (0, None, 0);
    each_text(result, &mut |t| {
        if len(t) > longest {
            (longest, at) = (len(t), Some(n));
        }
        n += 1;
    });
    let Some(at) = at else { return false };
    n = 0;
    each_text(result, &mut |t| {
        if n == at {
            let half = isize::try_from(longest / 2).unwrap_or(isize::MAX).max(40);
            *t = format!("{}… [output truncated]", slice(t, 0, Some(half)));
        }
        n += 1;
    });
    true
}

/// The key with the longest rendered value among those kept by `keep`, the first of equals.
fn largest(m: &Row, json: bool, keep: impl Fn(&str, &Value) -> bool) -> Option<String> {
    let mut best: Option<(usize, &String)> = None;
    for (k, v) in m.iter().filter(|(k, v)| keep(k, v)) {
        let n = len(&render(v, json));
        if best.is_none_or(|b| n > b.0) {
            best = Some((n, k));
        }
    }
    best.map(|b| b.1.clone())
}

/// The path of the list with the longest rendered text below the top level (lists inside nested objects).
fn longest_nested(v: &Value, path: &mut Vec<String>, json: bool, best: &mut Option<(usize, Vec<String>)>) {
    let Value::Object(m) = v else { return };
    for (key, child) in m {
        path.push(key.clone());
        match child {
            Value::Array(a) if path.len() > 1 && !a.is_empty() => {
                let n = len(&render(child, json));
                if best.as_ref().is_none_or(|b| n > b.0) {
                    *best = Some((n, path.clone()));
                }
            }
            Value::Object(_) => longest_nested(child, path, json, best),
            _ => {}
        }
        path.pop();
    }
}

/// Drop the last item of that list; false when there is none. The counts next to the lists stay.
fn pop_nested(result: &mut Value, json: bool) -> bool {
    let mut best = None;
    longest_nested(result, &mut Vec::new(), json, &mut best);
    let Some((_, path)) = best else { return false };
    let mut at = result;
    for key in &path {
        let Some(next) = at.get_mut(key.as_str()) else { return false };
        at = next;
    }
    at.as_array_mut().is_some_and(|list| list.pop().is_some())
}

/// The rendered result within the budget. One UTF-8 byte per estimated token is conservative on purpose. The cap holds
/// for the whole rendered text; the JSON stays valid: long texts are cut, then list items (top level first, then nested), then fields are left out.
pub fn fitted(data: Value, limit: usize, tokens: Option<usize>, json: bool) -> Res<String> {
    if limit < 200 || tokens.is_some_and(|t| t < 200) {
        return Err(KErr::q("Output budgets below 200 cannot hold a valid provenance envelope"));
    }
    let mut result = data;
    let note = |result: &mut Value, key: &str, value: Value| {
        if let Some(o) = result.get_mut("_output").and_then(Value::as_object_mut) {
            o.insert(key.into(), value);
        }
    };
    if let Value::Object(m) = &mut result {
        let estimate = "conservative UTF-8 bytes, not exact tokens";
        m.insert("_output".into(), obj! {"truncated" => false, "token_estimate" => estimate});
    }
    let mut omitted = 0;
    loop {
        let text = render(&result, json);
        if len(&text) < limit && tokens.is_none_or(|t| text.len() < t) {
            return Ok(text);
        }
        note(&mut result, "truncated", Value::Bool(true));
        if cut_longest(&mut result) {
            continue;
        }
        let Value::Object(m) = &mut result else { return Ok(text) };
        if let Some(key) = largest(m, json, |_, v| v.as_array().is_some_and(|a| !a.is_empty())) {
            if let Some(list) = m.get_mut(&key).and_then(Value::as_array_mut) {
                list.pop();
            }
            omitted += 1;
            note(&mut result, "omitted_items", Value::from(omitted));
            continue;
        }
        if pop_nested(&mut result, json) {
            omitted += 1;
            note(&mut result, "omitted_items", Value::from(omitted));
            continue;
        }
        let Value::Object(m) = &mut result else { return Ok(text) };
        if let Some(key) = largest(m, json, |k, _| !["_output", "error", "ok", "state", "code"].contains(&k)) {
            m.shift_remove(&key);
            continue;
        }
        // An error text must fit too; serialized JSON is never sliced.
        if let Some(Value::String(error)) = m.get_mut("error").filter(|e| e.as_str().is_some_and(|e| len(e) > 30)) {
            let half = isize::try_from(len(error) / 2).unwrap_or(isize::MAX);
            *error = format!("{}…", slice(error, 0, Some(half)));
            continue;
        }
        return Ok(render(&obj! {"_output" => obj! {"truncated" => true}, "error" => "Increase output budget"}, json));
    }
}

fn emit(mut data: Row, call: &Call, cfg: &Cfg) -> Res<()> {
    let limit = call.max_chars.unwrap_or_else(|| size(cfg, "query_max_chars"));
    summarize(&mut data, call, cfg);
    if call.command == "brief" && !call.json() && !data.contains_key("error") {
        out::line(&brief::text::render(&data, limit));
        return Ok(());
    }
    if call.command == "pending" && !call.json() && !data.contains_key("error") {
        out::line(&pending::render(&data, limit));
        return Ok(());
    }
    if call.command == "overview" && !call.json() && !data.contains_key("error") {
        out::line(&overview::render(&data, limit));
        return Ok(());
    }
    let listed = matches!(call.command, "search" | "query") && data.contains_key("results") || call.command == "changes";
    let text = if listed && !call.json() && !data.contains_key("error") {
        render_summary(&data, call, limit)
    } else {
        fitted(Value::Object(data), limit, call.max_tokens, call.json())?
    };
    out::line(&text);
    Ok(())
}

// ---------------------------------------------------------------- commands

fn row(v: Value) -> Row {
    match v {
        Value::Object(m) => m,
        _ => Row::new(),
    }
}

/// Write a new file with the line ends of the system.
fn write_new(path: &Path, text: &str) -> Res<()> {
    use std::io::Write;
    let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(path)?;
    Ok(file.write_all(fs::native_eol(text).as_bytes())?) // Python wrote this file in text mode
}

fn initialize(root: &Path, cfg: &Cfg, dry_run: bool) -> Res<Row> {
    let scope = Scope::new(root, cfg);
    let scan = scope.scan()?;
    let (mut bytes, mut skipped) = (0, Vec::new());
    for path in scan.keys() {
        let source = scope.load(path)?;
        bytes += source.size;
        if source.text.is_none() {
            skipped.push(obj! {"path" => path.as_str(), "reason" => UNREADABLE});
        }
    }
    let files: Vec<&str> = scan.keys().map(String::as_str).collect();
    let mut result = row(obj! {"dry_run" => dry_run, "knowledge_paths" => val(cfg, "knowledge_paths"),
        "source_paths" => val(cfg, "source_paths"), "files" => files, "count" => scan.len(), "bytes" => bytes,
        "note" => "Review scope and edit .qkb/config.json before build; original docs/code are not changed"});
    if !skipped.is_empty() {
        result.insert("skipped".into(), Value::from(skipped)); // these files stay out of the index
    }
    if dry_run {
        return Ok(result);
    }
    let file = safe_path(root, ".qkb/config.json")?;
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let config = if file.exists() {
        "preserved"
    } else {
        // Never the merged settings of data packs: the file holds the settings of this machine only. An unused newer key is
        // left out: engine 3.0.1 refuses unknown keys, and going back must stay possible.
        let mut plain = load_config(root, false)?;
        plain.retain(|k, v| !k.starts_with('_') && (pyjson::truthy(v) || !(engine::REPORT_ONLY.contains(&k.as_str()) || NEW_KEYS.contains(&k.as_str()))));
        write_new(&file, &(pyjson::dumps(&Value::Object(plain), Opts::utf8().indent(2)) + "\n"))?;
        "created"
    };
    result.insert("config".into(), Value::from(config));
    let ignore = safe_path(root, ".qkb/.gitignore")?;
    if !ignore.exists() {
        write_new(&ignore, "cache/\nexports/\nproposals/\nbackups/\n")?;
    }
    Ok(result)
}

fn doctor(root: &Path, cfg: &Cfg) -> Res<Row> {
    let fts = Connection::open_in_memory()?.execute_batch("CREATE VIRTUAL TABLE t USING fts5(text)").is_ok();
    safe_path(root, INDEX)?;
    let present = safe_path(root, ".qkb/config.json")?.exists();
    let enabled = on(cfg, "fts_enabled");
    let warning = "Fallback search active; large corpus queries may be slower";
    Ok(row(obj! {"version" => VERSION, "sqlite" => rusqlite::version(), "fts5_available" => fts, "fts5_enabled" => enabled,
        "dependencies" => "none: one program, SQLite built in", "network" => "engine never connects",
        "configuration" => if present { "present" } else { "defaults; preview with init --dry-run" },
        "data_location" => INDEX, "warning" => (!(fts && enabled)).then_some(warning)}))
}

fn dispatch(call: &Call, root: &Path, cfg: &Cfg) -> Res<Row> {
    let (name, args) = (call.command, &call.args);
    match name {
        "doctor" => return doctor(root, cfg),
        "init" => return initialize(root, cfg, args.flag("dry-run")),
        "status" | "changes" if !safe_path(root, INDEX)?.exists() => {
            let mut none = row(obj! {"state" => "UNVERIFIED", "note" => "Index missing; use init --dry-run before build"});
            if name == "changes" {
                add_waiting(&mut none, root, cfg);
            }
            return Ok(none);
        }
        _ => {}
    }
    let depth = call.number("depth").unwrap_or_else(|| size(cfg, "graph_default_depth"));
    let default_top = if matches!(name, "search" | "explore" | "query") { size(cfg, "query_top_k") } else { 30 };
    let top = call.number("top").unwrap_or(default_top);
    if depth > 8 || top > 1000 {
        return Err(KErr::q("Depth must be at most 8; top must be at most 1000"));
    }
    if name == "migrate" {
        let dry_run = args.flag("dry-run");
        let _lock = if dry_run { None } else { Some(ops::WriterLock::take(root)?) };
        return migrate::run(root, cfg, dry_run);
    }
    if matches!(name, "build" | "update") && !safe_path(root, ".qkb/config.json")?.exists() {
        return Err(KErr::q("Configuration missing; preview with init --dry-run, then init and review scope before build"));
    }
    // Writers take the lock file; every other command opens the index read-only.
    let locked = match name {
        "build" | "update" => true,
        "semantic" => matches!(args.pos("action"), Some("import" | "approve" | "reject")),
        "maintain" => args.flag("apply"),
        _ => false,
    };
    let _lock = if locked { Some(ops::WriterLock::take(root)?) } else { None };
    let readonly = !locked && !matches!(name, "backup" | "maintain");
    let store = Store::open(root, cfg, name == "build", readonly)?;
    run(call, &store, top, depth)
}

/// The documents that no page took in yet (`changes`): beside `count`, which is about the index alone.
fn add_waiting(data: &mut Row, root: &Path, cfg: &Cfg) {
    let waiting = ingest::waiting(root, cfg);
    if !waiting.is_empty() {
        data.insert("not_ingested_count".into(), Value::from(waiting.len()));
        data.insert("not_ingested".into(), Value::from(waiting));
    }
}

/// The commands that use the index.
fn run(call: &Call, store: &Store, top: usize, depth: usize) -> Res<Row> {
    let args = &call.args;
    let word = |name: &str| args.pos(name).unwrap_or("");
    let project = args.value("project");
    let opts = Search { top, project, semantic: args.value("semantic") };
    let walk = |direction, impact| Walk { depth, direction, impact, top, project };
    match call.command {
        "maintain" => {
            let days = args.int("days").and_then(|n| u64::try_from(n).ok()).unwrap_or(90);
            ops::prune_history(store, days, args.flag("apply")).map(row)
        }
        "build" | "update" => engine::update(store, args.flag("full")).map(row),
        "changes" => {
            let mut found = engine::changes(store, args.flag("deep")).map(row)?;
            add_waiting(&mut found, &store.root, &store.cfg);
            Ok(found)
        }
        "status" if args.flag("quick") => engine::quick_status(store),
        "status" => engine::status(store, args.flag("deep")),
        "search" => engine::search(store, word("query"), opts),
        "explore" => engine::explore(store, word("query"), opts, depth),
        "query" => router::query(store, word("question"), opts, depth),
        "embed" => vectors::refresh(store).map(row),
        "read" => match args.int("expand") {
            None => engine::read_section(store, word("id")).map(row),
            Some(n) => {
                let around = usize::try_from(n).ok().filter(|n| *n <= 20);
                let around = around.ok_or_else(|| KErr::q("--expand must be between 0 and 20"))?;
                context::expand(store, word("id"), around).map(row)
            }
        },
        "map" => engine::knowledge_map(store, top, project).map(row),
        "hubs" => reports::hub_report(store, top, project).map(row),
        "related" => engine::traverse(store, word("node"), &walk(args.value("direction").unwrap_or("both"), false)),
        "impact" => engine::traverse(store, word("node"), &walk("in", true)),
        "brief" => match args.pos("target") {
            Some(_) if args.flag("diff") => Err(KErr::q("Give a target or --diff, not both")),
            None if args.flag("diff") => brief::changed::brief(store, args.value("base").unwrap_or("HEAD")),
            Some(target) => brief::brief(store, target),
            None => Err(KErr::q("Give a file, folder or symbol, or --diff for the code that you changed")),
        },
        "path" => {
            engine::find_path(store, word("source"), word("target"), depth, args.value("direction").unwrap_or("out"))
        }
        "stamp" => sources::stamp(store, args.pos_all("page"), args.flag("apply")),
        "pending" if args.flag("asks") => pending::asks(store, top),
        "pending" => pending::report(store, top),
        "verify" => engine::verify(store, args.flag("links"), top),
        "semantic" => review(call, store).map(row),
        "export" => {
            exports::export_graph(store, args.value("kind").unwrap_or("html"), args.value("node"), top, depth).map(row)
        }
        "overview" => overview::overview(store, args.flag("worksheet")),
        "benchmark" => benchmark::run(store, word("questions")).map(row),
        "backup" => {
            let out = format!(".qkb/backups/index-{}.sqlite3", now().replace(':', "").replace('+', "_"));
            ops::copy_index(&store.db, &safe_path(&store.root, &out)?)?;
            Ok(row(obj! {"output" => out, "note" => "Backup contains sensitive knowledge and review history"}))
        }
        _ => Err(KErr::q("Unknown command")),
    }
}

fn review(call: &Call, store: &Store) -> Res<Value> {
    let args = &call.args;
    let (action, value) = (args.pos("action").unwrap_or(""), args.pos("value").unwrap_or(""));
    if action == "list" {
        return semantic::show(store, None);
    }
    if value.is_empty() {
        return Err(KErr::q("This semantic action requires a file or proposal ID"));
    }
    match action {
        "import" => semantic::import_proposals(store, value),
        "show" | "validate" => semantic::show(store, Some(value)),
        _ => {
            let review = Review {
                approve: action == "approve",
                reviewer: args.value("reviewer").unwrap_or(""),
                rationale: args.value("reason").unwrap_or(""),
                human_approved: args.flag("human-approved"),
                ack_conflicts: args.flag("ack-conflicts"),
            };
            semantic::review(store, value, &review)
        }
    }
}

fn execute(call: &Call, root: &Path, cfg: &mut Cfg) -> Res<i32> {
    *cfg = load_config(root, true)?;
    if call.max_chars.is_some_and(|n| n < 200) || call.max_tokens.is_some_and(|n| n < 200) {
        return Err(KErr::q("Minimum response budget is 200"));
    }
    if LOOKUP.contains(&call.command) && call.max_chars.is_some_and(|n| n > MAX_LOOKUP_CHARS) {
        return Err(KErr::q(format!(
            "--max-chars is at most {MAX_LOOKUP_CHARS} for {}; narrow with --top or read one section with: qkb read <id>",
            call.command
        )));
    }
    let started = Instant::now();
    let ms = || started.elapsed().as_secs_f64() * 1000.0;
    let result = match dispatch(call, root, cfg) {
        Ok(result) => result,
        Err(e) => {
            usage::record(root, cfg, call, &row(obj! {"ok" => false}), ms());
            return Err(e);
        }
    };
    usage::record(root, cfg, call, &result, ms());
    let failed = call.command == "verify" && !on(&result, "ok");
    emit(result, call, cfg)?;
    Ok(i32::from(failed))
}

/// The folder itself when `--root` names it, for `init`, or when it holds `.qkb/`; else the nearest parent with
/// `.qkb/config.json` (as `q flow` looks up for its configuration), and the folder itself when there is none.
pub fn project_root(start: &Path, given: bool, command: &str) -> PathBuf {
    if given || command == "init" || start.join(".qkb").is_dir() {
        return start.to_path_buf();
    }
    let above = start.ancestors().skip(1).find(|d| d.join(".qkb").join("config.json").is_file());
    above.map_or_else(|| start.to_path_buf(), Path::to_path_buf)
}

pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some((root, mut call)) = parse(argv)? else { return Ok(0) };
    let given = !root.as_os_str().is_empty();
    let start = fs::realpath(if given { root.as_path() } else { Path::new(".") });
    let root = project_root(&start, given, call.command);
    let mut cfg = defaults();
    let error = match execute(&call, &root, &mut cfg) {
        Ok(code) => return Ok(code),
        Err(e) => e,
    };
    let chars = call.max_chars.unwrap_or_else(|| size(&cfg, "query_max_chars"));
    call.max_chars = Some(chars.max(200));
    call.max_tokens = call.max_tokens.map(|n| n.max(200));
    let (code, answer) = match &error {
        KErr::Lookup(l) => (l.exit_code(), l.payload()),
        KErr::Q(m) => (2, obj! {"ok" => false, "error" => m.as_str()}),
        // No source text, SQL or paths in an error message.
        KErr::Other(class, _) => {
            let what = "operation failed; check configuration, permissions and UTF-8 input";
            (2, obj! {"ok" => false, "error" => format!("{class}: {what}")})
        }
    };
    emit(row(answer), &call, &cfg).map_err(|e| QErr::code(2, e.text()))?;
    Ok(code)
}
