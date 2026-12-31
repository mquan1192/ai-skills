//! `q flow skills`: the skill names in a plan or a brief exist, and what sub-agents really opened. Read only.
//!
//! The list of skills is `data/skills.json`, written by `qdev skill-table --write` from the folders of the repository.
//! The runs come from the hook `flow-agentlog`.

use crate::core::{self, message_of, out, prop, s};
use crate::outscan::{MAX_LINES, options};
use qlib::args::{Args, Opt, Pos, Spec};
use qlib::err::{Kind, QErr};
use qlib::pyjson::{self, Map, Opts, Value};
use qlib::re::StaticRe;
use qlib::{obj, re_static, text};
use std::collections::BTreeMap;
use std::path::Path;

/// Written by the hook `flow-agentlog`: one JSON object a line for each sub-agent that ended.
pub const AGENT_RUNS: &str = ".workflow/local/agent-runs.jsonl";
const LIST: &str = include_str!("data/skills.json");
const HELP_TEXT: &str = include_str!("data/help/skills.txt");
const SPEC: Spec = Spec::new(
    "q flow skills",
    &[Opt::flag("help").short('h'), Opt::flag("runs"), Opt::flag("json")],
    &[Pos::many("file")],
);
// a word before the name (`xq-code:rust`) or a longer path is not a skill name
re_static!(NAME_RE, r"(?<![\w-])q-[a-z]+:[a-z][a-z0-9]*(?:-[a-z0-9]+)*(?![\w-])");

/// Static patterns of this module, for the `force_all` test.
pub fn statics() -> Vec<&'static StaticRe> {
    vec![&NAME_RE]
}

/// Skill -> tier (`listed`, `signal`, `typed`).
pub fn known() -> BTreeMap<String, String> {
    let data = pyjson::loads(LIST).unwrap_or_default();
    let skills = prop(Some(&data), "skills").and_then(Value::as_object);
    skills.into_iter().flatten().map(|(name, tier)| (name.clone(), s(Some(tier)))).collect()
}

/// The names in a text, each once, with the line of the first one.
pub fn names(t: &str) -> Vec<(String, usize)> {
    let Some(re) = NAME_RE.get() else { return Vec::new() };
    let mut found: Vec<(String, usize)> = Vec::new();
    for (i, line) in t.lines().enumerate() {
        for m in re.find_iter(line) {
            if found.iter().all(|(n, _)| n != m.as_str()) {
                found.push((m.as_str().to_owned(), i + 1));
            }
        }
    }
    found
}

/// Skills that became a part of another one (shared/rename-map.json, rows from 4.3.0 on).
const MERGED: &[(&str, &str)] = &[
    ("q-review:independent", "q-review:code (/q-review:code light)"),
    ("q-research:docs", "q-research:web (/q-research:web docs)"),
    ("q-research:brief", "q-research:compare (/q-research:compare brief)"),
];

/// What to write instead of an unknown name: the same skill of another plugin, else the skills of the plugin.
fn instead(name: &str, all: &BTreeMap<String, String>) -> String {
    if let Some((_, now)) = MERGED.iter().find(|(old, _)| *old == name) {
        return format!("it is now {now}");
    }
    let (plugin, skill) = name.split_once(':').unwrap_or((name, ""));
    let near = |test: &dyn Fn(&str, &str) -> bool| -> Vec<&str> {
        all.keys().filter(|k| k.split_once(':').is_some_and(|(p, n)| test(p, n))).map(String::as_str).collect()
    };
    let mut fits = near(&|_, n| n == skill);
    if fits.is_empty() {
        fits = near(&|p, _| p == plugin);
    }
    if fits.is_empty() { "q flow skills lists the names".into() } else { format!("there is {}", fits.join(", ")) }
}

/// Is this the plugin of a real skill, or one misspelled (a wrong letter for every three)? `q-api:latest` is an image.
fn near_plugin(name: &str, all: &BTreeMap<String, String>) -> bool {
    let plugin = |n: &str| -> Vec<char> { n.split(':').next().unwrap_or("").trim_start_matches("q-").chars().collect() };
    let given = plugin(name);
    all.keys().map(|k| plugin(k)).any(|real| distance(&given, &real) <= real.len() / 3)
}

/// How many letters to change, add or drop (Levenshtein).
fn distance(a: &[char], b: &[char]) -> usize {
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut next = vec![i + 1];
        for ((y, diagonal), above) in b.iter().zip(&row).zip(row.iter().skip(1)) {
            let left = next.last().copied().unwrap_or(0);
            next.push((diagonal + usize::from(x != y)).min(above + 1).min(left + 1));
        }
        row = next;
    }
    row.last().copied().unwrap_or(0)
}

/// `Err` = the line of an unknown name, `Ok(Some)` = a note about a skill that a sub-agent cannot open by name. The list
/// holds only Q Kit: a name without its `q-` belongs to another plugin or to the project and is not judged.
pub fn judge(name: &str, all: &BTreeMap<String, String>) -> Result<Option<String>, String> {
    match all.get(name).map(String::as_str) {
        None if !name.starts_with("q-") => Ok(None),
        None => Err(format!("{name} does not exist; {}", instead(name, all))),
        Some("typed") => Ok(Some(format!(
            "{name} is opened by the user only (/{name}): in a brief, give the path of its SKILL.md to read"
        ))),
        Some("signal") => Ok(Some(format!(
            "{name} is brought by the router when a file or the user's words fit; in a brief, give the path of its SKILL.md \
             to read"
        ))),
        Some(_) => Ok(None),
    }
}

fn check(root: &Path, files: &[String], json: bool) -> Result<i32, QErr> {
    let all = known();
    let (mut lines, mut rows, mut bad, mut count) = (Vec::new(), Vec::new(), 0, 0);
    for file in files {
        let full = qlib::kbcfg::inside(root, file)
            .filter(|f| f.is_file())
            .ok_or_else(|| QErr::usage(format!("{file} is not a file inside the project.")))?;
        for (name, line) in names(&core::read_text(&full)?) {
            count += 1;
            let verdict = judge(&name, &all).or_else(|why| {
                let other = || format!("{name} is no Q Kit skill (an image tag?): not checked");
                if near_plugin(&name, &all) { Err(why) } else { Ok(Some(other())) }
            });
            let (state, why) = match &verdict {
                Err(why) => ("unknown", why.as_str()),
                Ok(Some(note)) => ("note", note.as_str()),
                Ok(None) => ("ok", ""),
            };
            bad += i32::from(verdict.is_err());
            if !why.is_empty() {
                lines.push(format!("{} {file}:{line}: {why}", if state == "note" { "NOTE" } else { "FAIL" }));
            }
            rows.push(obj! {
                "skill" => name.as_str(), "file" => file.as_str(), "line" => line, "state" => state, "why" => why,
            });
        }
    }
    if json {
        print_json(&obj! {"count" => count, "unknown" => bad, "names" => rows});
    } else {
        lines.sort_by_key(|l| l.starts_with("NOTE")); // a stable sort: the faults first
        let more = lines.len().saturating_sub(MAX_LINES - 2);
        lines.iter().take(MAX_LINES - 2).for_each(out);
        if more > 0 {
            out(format!("... {more} more; the whole list: --json"));
        }
        out(if bad == 0 {
            format!("OK: {count} skill name(s), all exist.")
        } else {
            format!("FAIL: {bad} of {count} skill name(s) do not exist.")
        });
    }
    Ok(i32::from(bad > 0))
}

fn print_json(doc: &Value) {
    out(pyjson::dumps(doc, Opts::utf8().indent(1)));
}

/// The form of a skill name, of any plugin or of the project (`deploy`).
pub fn is_name(name: &str) -> bool {
    let plain = |p: &str| !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'));
    name.len() <= 80 && name.split(':').count() <= 2 && name.split(':').all(plain)
}

/// The skills of one line of the log, and whether only the agent's own report names them.
pub fn opened(run: &Value) -> (Vec<String>, bool) {
    let list = prop(Some(run), "skills").and_then(Value::as_array).map_or(&[][..], Vec::as_slice);
    let names = list.iter().filter_map(Value::as_str).filter(|n| is_name(n)).map(str::to_owned);
    (names.take(20).collect(), s(prop(Some(run), "skills_from")) == "report")
}

fn runs(root: &Path, json: bool) -> Result<i32, QErr> {
    let log = core::read_text(&core::join(root, AGENT_RUNS)).unwrap_or_default();
    let runs: Vec<Value> = log.lines().filter_map(|l| pyjson::loads(text::strip(l)).ok()).filter(Value::is_object).collect();
    let (mut with, mut said, mut per) = (0, 0, BTreeMap::<String, usize>::new());
    for run in &runs {
        let (skills, by_report) = opened(run);
        with += usize::from(!skills.is_empty());
        said += usize::from(!skills.is_empty() && by_report);
        for name in skills {
            *per.entry(name).or_default() += 1;
        }
    }
    let mut per: Vec<(String, usize)> = per.into_iter().collect();
    per.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    if json {
        let skills: Map<String, Value> = per.into_iter().map(|(k, n)| (k, n.into())).collect();
        print_json(&obj! {"runs" => runs.len(), "with_skill" => with, "by_report" => said, "skills" => skills});
        return Ok(0);
    }
    if runs.is_empty() {
        out(format!("no sub-agent run recorded in {AGENT_RUNS}."));
        return Ok(0);
    }
    let note = if said > 0 { format!(" ({said} by report)") } else { String::new() };
    out(format!("{} sub-agent run(s), {with} opened a skill{note}.", runs.len()));
    per.iter().take(MAX_LINES - 2).for_each(|(name, n)| out(format!("  {n:>3}  {name}")));
    Ok(0)
}

fn command(a: &Args, root: &Path) -> Result<i32, QErr> {
    let files = a.pos_all("file");
    let json = a.flag("json");
    match (a.flag("runs"), files.is_empty()) {
        (true, true) => runs(root, json),
        (true, false) => Err(QErr::usage("--runs takes no file.")),
        (false, false) => check(root, files, json),
        (false, true) => {
            let all = known();
            if json {
                let skills: Map<String, Value> = all.into_iter().map(|(k, v)| (k, v.into())).collect();
                print_json(&obj! {"skills" => skills});
                return Ok(0);
            }
            for tier in ["listed", "signal", "typed"] {
                let names: Vec<&str> = all.iter().filter(|(_, t)| *t == tier).map(|(n, _)| n.as_str()).collect();
                out(format!("{tier} ({}): {}", names.len(), names.join(", ")));
            }
            Ok(0)
        }
    }
}

fn run(argv: &[String], root: &Path) -> Result<i32, QErr> {
    let a = match options(&SPEC, HELP_TEXT, argv) {
        Ok(a) => a,
        Err(code) => return Ok(code),
    };
    command(&a, root).or_else(|e| {
        out(if e.kind == Kind::Usage { format!("USAGE: {}", e.msg) } else { message_of(&e) });
        Ok(2)
    })
}

/// `q flow skills …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    crate::cli::run_module(argv, run)
}

#[cfg(test)]
mod tests;
