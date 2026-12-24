//! Port of shared/aiskills/auto_chain.py @394ee55a5e1b: the 10-step design chain of the router. Called once per
//! hook event by `router::decide`; keeps its state in the session entry ("chain": flags, done steps, idle count) and
//! gives at most one line in place of the line of items 3-6. Steps and texts: `data/auto.chain.json`.

use crate::router::{self, Ctx, Effective, jget, strs, sub_map};
use qlib::pyjson::{self, Map, Value};
use qlib::re::{Re, flags};
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::OnceLock;

const CHAIN_JSON: &str = include_str!("data/auto.chain.json");

type Obj = Map<String, Value>;

pub fn config() -> &'static Value {
    static C: OnceLock<Value> = OnceLock::new();
    C.get_or_init(|| pyjson::loads(CHAIN_JSON).unwrap_or(Value::Null))
}

fn steps() -> &'static [Value] {
    jget(config(), &["steps"]).as_array().map_or(&[], Vec::as_slice)
}

fn number(step: &Value) -> i64 {
    jget(step, &["n"]).as_i64().unwrap_or(0)
}

fn text<'a>(step: &'a Value, key: &str) -> &'a str {
    jget(step, &[key]).as_str().unwrap_or("")
}

fn skill_match(name: &str, wanted: &[&str]) -> bool {
    let low = qlib::text::strip(name).to_lowercase();
    let name = low.trim_start_matches('/');
    wanted.iter().any(|w| name == *w || name.ends_with(&format!(":{w}")))
}

fn prompt_flags(prompt: &str) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = ["ui", "doc", "csv", "print"]
        .into_iter()
        .filter(|f| router::has_word(prompt, &strs(jget(config(), &["keywords", f]))))
        .collect();
    if router::has_word(prompt, &strs(jget(router::rules(), &["keywords", "review", "outbound"]))) {
        out.push("outbound");
    }
    out
}

fn any_pattern(patterns: &Value, text: &str) -> bool {
    strs(patterns).iter().any(|p| Re::new(p, flags::I).is_ok_and(|r| r.is_match(text)))
}

/// Flags raised by a file written (or read) while the chain is open.
fn file_flags(rel: &str) -> Vec<&'static str> {
    let ext = router::ext_of(rel);
    let ext = ext.as_str();
    let ui = strs(jget(config(), &["extensions", "ui"])).contains(&ext);
    let rules = router::rules();
    let mut out = Vec::new();
    if ui {
        out.push("ui");
    }
    if strs(jget(config(), &["extensions", "csv"])).contains(&ext) {
        out.push("csv");
    }
    if strs(jget(rules, &["extensions", "code-check"])).contains(&ext) && !ui {
        out.push("code");
    }
    if strs(jget(config(), &["extensions", "doc"])).contains(&ext) {
        if any_pattern(jget(rules, &["patterns", "review-file"]), rel) {
            out.push("doc");
        }
        out.push("written");
    }
    out
}

/// A design file just written that `writing-file` says nothing about (`.html`): the chain names its next step by itself.
fn lone_design(rel: &str) -> bool {
    let ext = router::ext_of(rel);
    let within = |name: &str| strs(jget(router::rules(), &["extensions", name])).contains(&ext.as_str());
    within("review-file") && !within("writing-file") && any_pattern(jget(router::rules(), &["patterns", "review-file"]), rel)
}

fn dd_map_exists(project: &Path) -> bool {
    let cfg = config();
    let exts = strs(jget(cfg, &["dd_map_ext"]));
    for folder in strs(jget(cfg, &["dd_map_folders"])) {
        let mut path = project.to_path_buf();
        path.extend(folder.split('/').filter(|s| !s.is_empty()));
        let mut names = router::list_dir(&path);
        names.sort();
        let hit = |n: &String| {
            exts.contains(&router::ext_of(n).as_str()) && any_pattern(jget(cfg, &["patterns", "dd-map"]), n)
        };
        if names.iter().take(300).any(hit) {
            return true;
        }
    }
    false
}

fn flag(ch: &Obj, name: &str) -> bool {
    ch.get("flags").and_then(|f| f.get(name)).is_some_and(pyjson::truthy)
}

fn done(ch: &Obj, n: i64) -> bool {
    ch.get("done").and_then(Value::as_array).is_some_and(|d| d.iter().any(|v| v.as_i64() == Some(n)))
}

fn condition(name: &str, ch: &Obj, project: &Path) -> bool {
    match name {
        // the UI-only branch skips the document steps
        "doc_side" => !(flag(ch, "ui") && !flag(ch, "doc")),
        "dd_map" => dd_map_exists(project),
        other => flag(ch, other),
    }
}

/// True when the step is still to do in this chain: plugin present, condition met, not obsolete.
fn active(step: &Value, ch: &Obj, present: &BTreeSet<String>, project: &Path) -> bool {
    let on = |key: &str| pyjson::truthy(jget(step, &[key]));
    let plugin = text(step, "plugin");
    if !plugin.is_empty() && !present.contains(plugin) {
        return false;
    }
    if on("kb_config") && router::kb_config(project).is_none() {
        return false;
    }
    if on("before_write") && flag(ch, "written") || on("after_write") && !flag(ch, "written") {
        return false;
    }
    strs(jget(step, &["when"])).iter().all(|c| condition(c, ch, project))
}

fn next_step(ch: &Obj, present: &BTreeSet<String>, project: &Path) -> Option<&'static Value> {
    steps().iter().find(|s| !done(ch, number(s)) && active(s, ch, present, project))
}

/// Number of the first step this skill call completes.
fn claim_skill(ch: &Obj, name: &str, args: &str) -> Option<i64> {
    let written = flag(ch, "written");
    let hit = |step: &&Value| {
        let on = |key: &str| pyjson::truthy(jget(step, &[key]));
        let not = text(step, "args_not");
        !done(ch, number(step))
            && skill_match(name, &strs(jget(step, &["skills"])))
            && !(on("after_write") && !written)
            && !(on("before_write") && written)
            && (not.is_empty() || !Re::new(not, flags::I).is_ok_and(|r| r.is_match(args)))
    };
    steps().iter().find(hit).map(number)
}

fn claim_file(ch: &Obj, rel: &str, read: bool) -> Option<i64> {
    let cfg = config();
    let ext = router::ext_of(rel);
    for step in steps().iter().filter(|s| !done(ch, number(s))) {
        if read {
            let pats = jget(cfg, &["patterns", text(step, "reads")]);
            if !flag(ch, "written") && any_pattern(pats, rel) {
                return Some(number(step));
            }
            continue;
        }
        let files_ext = text(step, "files_ext");
        if !files_ext.is_empty() && strs(jget(cfg, &["extensions", files_ext])).contains(&ext.as_str()) {
            return Some(number(step));
        }
        if pyjson::truthy(jget(step, &["files_dd"]))
            && flag(ch, "code")
            && any_pattern(jget(router::rules(), &["patterns", "review-file"]), rel)
        {
            return Some(number(step));
        }
    }
    None
}

fn apply_to(ch: &mut Obj, flags_new: &[&str], claim: Option<i64>, idle: Option<i64>) {
    if !ch.get("done").is_some_and(Value::is_array) {
        ch.insert("done".into(), Value::Array(Vec::new()));
    }
    if let Some(f) = sub_map(ch, "flags") {
        for name in flags_new {
            f.insert((*name).to_owned(), Value::from(1));
        }
    }
    if let Some(n) = claim.filter(|n| !done(ch, *n))
        && let Some(d) = ch.get_mut("done").and_then(Value::as_array_mut)
    {
        d.push(Value::from(n));
    }
    match idle {
        Some(0) => {
            ch.insert("idle".into(), Value::from(0));
        }
        Some(_) => {
            let n = router::int_of(ch.get("idle")) + 1;
            ch.insert("idle".into(), Value::from(n));
        }
        None => {}
    }
}

/// The text of the session's language, else the Vietnamese one.
fn pick<'a>(v: &'a Value, lang: &str) -> &'a str {
    jget(v, &[lang]).as_str().filter(|s| !s.is_empty()).or(jget(v, &["vi"]).as_str()).unwrap_or("")
}

/// 'design k/10'.
fn marker(step: &Value, lang: &str) -> String {
    pick(jget(config(), &["marker"]), lang).replace("{k}", &number(step).to_string())
}

/// The marker for the first line of a session after a compact, or ''.
pub fn suffix(entry: &Obj, present: &BTreeSet<String>, project: &Path, lang: &str) -> String {
    let step = entry.get("chain").and_then(Value::as_object).and_then(|ch| next_step(ch, present, project));
    step.map_or(String::new(), |s| marker(s, lang))
}

/// What the chain records in the session entry after this event.
pub struct ChainFx {
    closing: bool,
    flags_new: Vec<&'static str>,
    claim: Option<i64>,
    idle: Option<i64>,
    said: bool,
    turn_no: i64,
}

impl ChainFx {
    /// The same record for a line that is not printed.
    pub fn unsaid(self) -> ChainFx {
        ChainFx { said: false, ..self }
    }

    pub fn apply(&self, e: &mut Obj, stamp: f64) {
        if self.closing {
            e.shift_remove("chain");
            return;
        }
        if let Some(ch) = sub_map(e, "chain") {
            apply_to(ch, &self.flags_new, self.claim, self.idle);
        }
        if self.said {
            if let Some(f) = sub_map(e, "fired") {
                f.insert("chain".into(), Value::from(self.turn_no));
            }
            if let Some(l) = sub_map(e, "last") {
                l.insert("chain".into(), pyjson::f64_value(stamp));
            }
        }
    }
}

/// (line, effect). Line None = leave the item line as it is, "" = say nothing in its place, text = replace it.
pub fn turn(
    ctx: &Ctx<'_>,
    entry: &Obj,
    eff: &Effective,
    lang: &str,
    best_n: i64,
    turn_no: i64,
) -> (Option<String>, Option<ChainFx>) {
    let none = (None, None);
    if !eff.chain_design {
        return none;
    }
    let (data, project) = (ctx.data, ctx.project);
    let old = entry.get("chain").and_then(Value::as_object);
    let open = old.is_some();
    let mut sim = old.cloned().unwrap_or_default();
    let mut flags_new: Vec<&'static str> = Vec::new();
    let (mut claim, mut idle, mut design, mut lone) = (None, None, false, false);
    if ctx.event == "UserPromptSubmit" {
        let prompt = qlib::text::strip(data.get("prompt").and_then(Value::as_str).unwrap_or(""));
        if prompt.is_empty() {
            return none;
        }
        if prompt.starts_with('/') {
            if !open {
                return none;
            }
            let head = prompt.split(qlib::text::is_space).next().unwrap_or("");
            let rest = prompt.strip_prefix(head).map_or("", qlib::text::lstrip);
            claim = claim_skill(&sim, head, rest);
        } else if router::asks_for_design(prompt) {
            (design, flags_new, idle) = (true, prompt_flags(prompt), Some(0));
        } else if !open {
            return none;
        } else {
            idle = Some(1);
        }
    } else if ctx.event == "PostToolUse" && open {
        let tool = data.get("tool_name").and_then(Value::as_str).unwrap_or("");
        let field = |k: &str| data.get("tool_input").and_then(|t| t.get(k)).and_then(Value::as_str).unwrap_or("");
        if tool == "Skill" {
            claim = claim_skill(&sim, field("skill"), field("args"));
            idle = claim.map(|_| 0);
        } else if router::SHELL_TOOLS.contains(&tool) {
            let exts = strs(jget(config(), &["extensions", "doc"]));
            let docs = router::command_files(project, router::command_text(data), &exts, ctx.cwd());
            if let Some(doc) = docs.first() {
                (flags_new, idle) = (file_flags(doc), Some(0));
                lone = lone_design(doc);
            }
        } else {
            let read = tool == "Read";
            let rel = if read || router::EDIT_TOOLS.contains(&tool) {
                router::rel_inside(project, router::tool_path(data), None)
            } else {
                String::new()
            };
            if !rel.is_empty() {
                flags_new = file_flags(&rel);
                if read {
                    // a read only tells that CSV data exists
                    flags_new.retain(|f| *f == "csv");
                }
                apply_to(&mut sim, &flags_new, None, None);
                claim = claim_file(&sim, &rel, read);
                lone = !read && lone_design(&rel);
                idle = (!flags_new.is_empty() || claim.is_some()).then_some(0);
            }
        }
    } else {
        return none;
    }
    apply_to(&mut sim, &flags_new, claim, idle);
    let limit = jget(config(), &["idle_turns"]).as_i64().unwrap_or(10);
    let closing = router::int_of(sim.get("idle")) >= limit;
    let step = if closing { None } else { next_step(&sim, ctx.present, project) };
    let mut line = None;
    if let Some(step) = step
        // on a prompt only for design work: the next request may be a mail
        && ((3..=6).contains(&best_n) && (design || ctx.event != "UserPromptSubmit") || (design || lone) && best_n == 0)
    {
        let said = entry.get("fired").and_then(|f| f.get("chain")).and_then(Value::as_i64) == Some(turn_no);
        line = Some(if said {
            String::new()
        } else {
            let (text, tail) = (pick(jget(step, &["text"]), lang), pick(jget(config(), &["tail"]), lang));
            router::fit(&format!("[qkit] [{}] {text} {tail}", marker(step, lang)))
        });
    }
    let said = line.as_ref().is_some_and(|l| !l.is_empty());
    (line, Some(ChainFx { closing, flags_new, claim, idle, said, turn_no }))
}
