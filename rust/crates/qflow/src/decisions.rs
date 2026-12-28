//! Port of plugins/q-flow/scripts/cardflow/decisions.py @ab2fd5ef9ecb.
//!
//! `q flow task decide`: the coordinating session accepts or rejects a choice a task holder made alone.
//!
//!   q flow task decide <ID> CHOICE-n accept|reject [--by <label>]
//!   q flow task decide <ID> --all accept|reject [--by <label>]
//!   q flow task decide <ID>                       (read-only: the choices and their verdicts)
//!
//! The choices are the choices[] of the task's RESULT.json. The verdict goes to DECISIONS.json in the task folder, the
//! only file this command writes: {"task": "<ID>", "decisions": [{"choice", "verdict", "by", "at"}]}. Entries are only
//! added; the last entry of a choice is the one in force. The same verdict again writes nothing. On reject the line
//! names the undo text of the choice: the coordinating session hands that undo to a new task.
//!
//! Refused (exit 1): the task is not DONE (CANCELLED included); the choice is not in RESULT.json; a verdict other than
//! accept / reject; a DECISIONS.json of another layout.

use crate::core::{self, out, refuse, s};
use crate::tasks::{self, Ctx, Lock, State, Task};
use qlib::args::{self, Args, Opt, Pos, Spec};
use qlib::err::QErr;
use qlib::pyjson::Value;
use qlib::{obj, text};
use std::path::Path;

const DEFAULT_BY: &str = "coordinator";
const USAGE: &str = "task decide <ID> CHOICE-n accept|reject [--by <label>]   |   task decide <ID> --all \
                     accept|reject [--by <label>]   |   task decide <ID>   (list the choices)";

const SPEC: Spec = Spec::new(
    "q flow task decide",
    &[Opt::value("by"), Opt::value("all"), Opt::value("now"), Opt::value("hold-ms").int()],
    &[Pos::one("id"), Pos::optional("choice"), Pos::optional("verdict")],
)
.no_abbrev()
.on_error(|why| QErr::refused(format!("{why} ({USAGE})")));

/// `(CHOICE-n, choice)` from RESULT.json, in file order.
fn choices_of(t: &Task) -> Vec<(String, &Value)> {
    core::as_values(t.result.as_ref().and_then(|r| r.get("choices")))
        .into_iter()
        .map(|c| (text::strip(&s(c.get("id"))).to_uppercase(), c))
        .filter(|(id, _)| tasks::is_choice(id))
        .collect()
}

/// The choices of a task without a verdict.
pub fn undecided(t: &Task) -> Vec<String> {
    let verdicts = tasks::decision_map(t);
    choices_of(t).into_iter().map(|(id, _)| id).filter(|id| !verdicts.contains_key(id)).collect()
}

/// The entries of DECISIONS.json; a file with another layout is refused, never rewritten.
fn entries_of(ctx: &Ctx, t: &Task) -> Result<Vec<Value>, QErr> {
    let Some(data) = &t.decisions else {
        return Ok(Vec::new());
    };
    match data.get("decisions").and_then(Value::as_array) {
        Some(rows) if s(data.get("task")) == t.id && rows.iter().all(Value::is_object) => Ok(rows.clone()),
        _ => refuse(format!(
            "{}/{id}/DECISIONS.json is not {{\"task\": \"{id}\", \"decisions\": [...]}}; fix or move it by hand.",
            ctx.rel,
            id = t.id
        )),
    }
}

fn show(t: &Task) -> i32 {
    let (choices, verdicts) = (choices_of(t), tasks::decision_map(t));
    let line = |c: &Value, key: &str| core::one_line(&s(c.get(key)));
    for (id, c) in &choices {
        let verdict = verdicts.get(id).filter(|v| !v.is_empty()).map_or("waiting", String::as_str);
        out(format!("{} {id}: {verdict} - {} (undo: {})", t.id, line(c, "what"), line(c, "undo")));
    }
    out(format!(
        "decide: task {} - {} choice(s), {} waiting for accept / reject",
        t.id,
        choices.len(),
        undecided(t).len()
    ));
    0
}

/// --by: the label of the coordinating session ('coordinator' when left out).
fn by_of(a: &Args) -> Result<&str, QErr> {
    let by = a.value("by").map(text::strip).filter(|b| !b.is_empty()).unwrap_or(DEFAULT_BY);
    if !tasks::is_worker(by) {
        return refuse(format!("--by '{by}' must be letters, digits, space, '.', '_', '-' or '/' (at most 64)."));
    }
    core::assert_clean_text(&[by])?;
    Ok(by)
}

/// `decide <ID> --all accept|reject`: one verdict for every choice that has none yet.
fn decide_all(ctx: &Ctx, a: &Args, id: &str, raw_verdict: &str) -> Result<i32, QErr> {
    let verdict = text::strip(raw_verdict).to_lowercase();
    if verdict != "accept" && verdict != "reject" {
        return refuse(format!("--all '{raw_verdict}' must be accept or reject."));
    }
    let by = by_of(a)?;
    let lock = Lock::take(ctx, a)?;
    let t = Task::load(ctx, id)?;
    if t.state() != State::Done {
        return refuse(format!("task {} is {}; only a DONE task has choices to decide.", t.id, t.state().name()));
    }
    let open = undecided(&t);
    if open.is_empty() {
        out(format!("OK: task {} has no choice waiting for accept / reject; nothing written.", t.id));
        return Ok(0);
    }
    let mut rows = entries_of(ctx, &t)?;
    for cid in &open {
        rows.push(obj! {
            "choice" => cid.as_str(), "verdict" => verdict.as_str(), "by" => by, "at" => tasks::fmt(ctx.now),
        });
    }
    let data = obj! {"task" => t.id.as_str(), "decisions" => rows};
    lock.confirm()?;
    tasks::write_obj(&t.f("DECISIONS.json"), &data, false)?;
    drop(lock);
    for cid in &open {
        tasks::log(ctx, "decide", &t.id, by, &format!("{cid} {verdict} (--all)"));
    }
    out(format!("OK: task {} {} choice(s) {verdict}ed by {by}: {}", t.id, open.len(), open.join(", ")));
    if verdict == "reject" {
        for (cid, c) in choices_of(&t).iter().filter(|(cid, _)| open.contains(cid)) {
            out(format!("{} {cid} - undo: {}", t.id, core::one_line(&s(c.get("undo")))));
        }
    }
    Ok(0)
}

fn decide(ctx: &Ctx, a: &Args) -> Result<i32, QErr> {
    let word = |name: &str| a.pos(name).unwrap_or("");
    let (id, choice, raw_verdict) = (tasks::check_id(word("id"))?, word("choice"), word("verdict"));
    if let Some(all) = a.value("all") {
        if !choice.is_empty() {
            return refuse(format!("give CHOICE-n or --all, not both ({USAGE})."));
        }
        return decide_all(ctx, a, id, all);
    }
    if choice.is_empty() {
        if !raw_verdict.is_empty() || a.value("by").is_some_and(|b| !b.is_empty()) {
            return refuse(format!("give CHOICE-n and accept|reject ({USAGE})."));
        }
        return Ok(show(&Task::load(ctx, id)?));
    }
    let lock = Lock::take(ctx, a)?;
    let t = Task::load(ctx, id)?;
    let cid = text::strip(choice).to_uppercase();
    if !tasks::is_choice(&cid) {
        return refuse(format!("'{choice}' is not CHOICE-n."));
    }
    let verdict = text::strip(raw_verdict).to_lowercase();
    if verdict != "accept" && verdict != "reject" {
        return refuse(format!("verdict '{raw_verdict}' must be accept or reject."));
    }
    if t.state() != State::Done {
        return refuse(format!("task {} is {}; only a DONE task has choices to decide.", t.id, t.state().name()));
    }
    let choices = choices_of(&t);
    let Some((_, c)) = choices.iter().find(|(id, _)| *id == cid) else {
        let known: Vec<&str> = choices.iter().map(|(id, _)| id.as_str()).collect();
        return refuse(format!(
            "task {} has no {cid} in RESULT.json (choices: {}).",
            t.id,
            if known.is_empty() { "none".into() } else { known.join(", ") }
        ));
    };
    let by = by_of(a)?;
    let mut rows = entries_of(ctx, &t)?;
    let before = tasks::decision_map(&t).remove(&cid).unwrap_or_default();
    if before == verdict {
        out(format!("OK: task {} {cid} is already {verdict}ed; nothing written.", t.id));
        return Ok(0);
    }
    rows.push(obj! {"choice" => cid.as_str(), "verdict" => verdict.as_str(), "by" => by, "at" => tasks::fmt(ctx.now)});
    let data = obj! {"task" => t.id.as_str(), "decisions" => rows};
    lock.confirm()?;
    tasks::write_obj(&t.f("DECISIONS.json"), &data, false)?;
    drop(lock);
    let change = if before.is_empty() { before } else { format!(" (was {before})") };
    tasks::log(ctx, "decide", &t.id, by, &format!("{cid} {verdict}{change}"));
    let undo = if verdict == "reject" { format!(" - undo: {}", core::one_line(&s(c.get("undo")))) } else { ".".into() };
    out(format!("OK: task {} {cid} {verdict}ed{change} by {by}{undo}", t.id));
    Ok(0)
}

/// `q flow task decide …`: exit code 0 done, 1 refused. `tasks` printed the help before.
pub fn run(argv: &[String], root: &Path) -> Result<i32, QErr> {
    if argv.is_empty() {
        return refuse(format!("give the task ID ({USAGE})."));
    }
    let Some(a) = args::parse(&SPEC, argv)? else {
        return Ok(0);
    };
    decide(&Ctx::new(root, a.value("now").unwrap_or(""))?, &a)
}

#[cfg(test)]
mod tests;
