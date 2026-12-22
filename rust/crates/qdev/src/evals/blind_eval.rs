//! Port of tools/evals/blind_eval.py: blind comparison of two versions of a skill (base and candidate) on a fixed
//! set of tasks. Only `run`, after a level and a confirmation, starts `claude`.

use super::preload_measure::{self as preload, field, path_str, py_str, str_field, str_list, Run};
use super::trigger_eval::commas;
use qlib::args::{self, Opt, Pos, Spec};
use qlib::err::QErr;
use qlib::pyjson::{self, Map, Value};
use qlib::re::{flags, Re};
use qlib::{obj, out, text};
use std::collections::{BTreeMap, BTreeSet};
use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::time::Duration;

const VERSION: &str = "1.0.0";
const SIDES: [&str; 2] = ["base", "candidate"];
const DEFAULT_LEVEL: &str = "minimal";
const LEVEL_NAMES: [&str; 3] = ["minimal", "standard", "full"];
/// (runs: writer runs per version and task; aa: control pairs; model of every sub-agent; note)
const LEVELS: [(i64, i64, &str, &str); 3] = [
    (1, 1, "sonnet", "indicative only: one run per version, no majority; not a release threshold"),
    (3, 2, "sonnet", "majority of 3 runs; cheaper model than the full level"),
    (3, 3, "opus", "majority of 3 runs with the strongest model; use for a release decision"),
];
const TOP_KEYS: [&str; 4] = ["judge_prompt", "tasks", "versions", "writer_prompt"];
const OPTIONAL_TOP: [&str; 8] =
    ["aa_tasks", "blind_terms", "leak", "levels", "name", "note", "thresholds", "tokens"];
const TEXT_EXT: [&str; 9] = [".md", ".txt", ".json", ".yml", ".yaml", ".toml", ".py", ".sh", ".ps1"];
const WRITER_FOOTER: &str = "\n\n---\nWrite your final answer, and nothing else, to the file answer.md in the current \
folder. Do not read or write any other folder than the ones named above.\n";
const JUDGE_FOOTER: &str = "\n\n---\nWrite only this JSON to the file verdict.json in the current folder:\n\
{\"winner\": \"A\" | \"B\" | \"tie\", \"correct\": {\"A\": true | false, \"B\": true | false}, \
\"reason\": \"<one sentence>\"}\n";
const AGENT_PROMPT: &str = "Read prompt.md in the current folder and follow it.";

static OPTS: &[Opt] = &[
    Opt::value("level").help("minimal|standard|full"),
    Opt::value("out"),
    Opt::flag("yes"),
    Opt::value("timeout").int(),
];
static POS: &[Pos] = &[Pos::one("command"), Pos::one("config").help("test definition (JSON)")];
static SPEC: Spec = Spec::new("qdev evals blind", OPTS, POS);

/// A check that stops the tool: exit code 1.
fn refused(msg: impl AsRef<str>) -> QErr {
    QErr::code(1, format!("blind_eval: {}", msg.as_ref()))
}

/// Bad use: exit code 2.
fn usage(msg: impl AsRef<str>) -> QErr {
    QErr::code(2, format!("blind_eval: {}", msg.as_ref()))
}

// ---------------------------------------------------------------- definition

struct Task {
    id: Value,
    file: String,
    trap: bool,
    body: String,
}

impl Task {
    fn name(&self) -> String {
        py_str(&self.id)
    }
}

struct Level {
    runs: i64,
    aa: i64,
    model: String,
    note: &'static str,
}

struct Cfg {
    /// Folders in the order of `SIDES`.
    versions: [String; 2],
    tasks: Vec<Task>,
    writer_prompt: String,
    judge_prompt: String,
    blind_terms: Vec<String>,
    tokens: Map<String, Value>,
    leak: Map<String, Value>,
    thresholds: Map<String, Value>,
    levels: [Level; 3],
    aa_tasks: Vec<Value>,
}

impl Cfg {
    fn level(&self, name: &str) -> Result<&Level, QErr> {
        let i = LEVEL_NAMES.iter().position(|n| *n == name);
        i.and_then(|i| self.levels.get(i)).ok_or_else(|| usage(format!("unknown --level {}", text::repr(name))))
    }

    fn version(&self, side: &str) -> &str {
        let i = usize::from(side != "base");
        self.versions.get(i).map_or("", String::as_str)
    }

    fn token(&self, key: &str, default: i64) -> Result<i64, QErr> {
        number(&self.tokens, "tokens", key, default)
    }

    fn task(&self, id: &Value) -> Result<&Task, QErr> {
        self.tasks.iter().find(|t| t.id == *id).ok_or_else(|| QErr::failed(format!("KeyError: {}", pyjson::repr(id))))
    }
}

fn number(map: &Map<String, Value>, section: &str, key: &str, default: i64) -> Result<i64, QErr> {
    match map.get(key) {
        None => Ok(default),
        Some(v) => v.as_i64().ok_or_else(|| QErr::failed(format!("TypeError: {section}.{key} must be a whole number"))),
    }
}

/// The text of a file as `open(encoding="utf-8").read()`.
fn read_text(path: &Path) -> Result<String, QErr> {
    qlib::fs::read_text(path)
}

fn error_class(path: &Path) -> &'static str {
    match std::fs::read(path) {
        Err(e) => match e.kind() {
            std::io::ErrorKind::NotFound => "FileNotFoundError",
            std::io::ErrorKind::PermissionDenied => "PermissionError",
            _ if path.is_dir() => "IsADirectoryError",
            _ => "OSError",
        },
        Ok(b) if std::str::from_utf8(&b).is_err() => "UnicodeDecodeError",
        Ok(_) => "JSONDecodeError",
    }
}

fn joined(base: &Path, value: &Value) -> Result<PathBuf, QErr> {
    let s = value.as_str().ok_or_else(|| QErr::failed("TypeError: a path must be a string"))?;
    Ok(PathBuf::from(qlib::fs::normpath(&path_str(&base.join(s)))))
}

fn section(data: &Map<String, Value>, key: &str) -> Result<Map<String, Value>, QErr> {
    match data.get(key) {
        None => Ok(Map::new()),
        Some(Value::Object(m)) => Ok(m.clone()),
        Some(_) => Err(QErr::failed(format!("TypeError: {key} must be an object"))),
    }
}

/// Words that name a version: its folder name and the folder name above it, when they differ between the two.
fn auto_terms(versions: &[String]) -> BTreeSet<String> {
    let parts: Vec<BTreeSet<String>> = versions
        .iter()
        .map(|f| {
            let p = Path::new(f);
            let above = p.parent().map(crate::repo_lib::base_name).unwrap_or_default();
            [crate::repo_lib::base_name(p), above].into()
        })
        .collect();
    match parts.as_slice() {
        [a, b] => a.symmetric_difference(b).filter(|p| text::len(p) >= 3).cloned().collect(),
        _ => BTreeSet::new(),
    }
}

fn load_tasks(base: &Path, listed: Option<&Value>, errors: &mut Vec<String>) -> Result<Vec<Task>, QErr> {
    let mut tasks = Vec::new();
    let Some(listed) = listed.and_then(Value::as_array).filter(|l| !l.is_empty()) else {
        errors.push("tasks must be a non-empty list".to_owned());
        return Ok(tasks);
    };
    let id_rx = Re::new(r"^[A-Za-z0-9_-]+$", flags::PY_DOLLAR)?;
    let mut seen: Vec<&Value> = Vec::new();
    for (i, task) in listed.iter().enumerate() {
        let n = i + 1;
        let map = task.as_object().filter(|m| {
            m.contains_key("id") && m.contains_key("file") && m.keys().all(|k| ["id", "file", "trap"].contains(&k.as_str()))
        });
        let Some((map, id)) = map.and_then(|m| m.get("id").map(|id| (m, id))) else {
            errors.push(format!("task {n}: keys must be id, file + optional trap"));
            continue;
        };
        if !id_rx.is_match(&py_str(id)) || seen.contains(&id) {
            errors.push(format!("task {n}: id must be unique letters, digits, _ or -"));
            continue;
        }
        seen.push(id);
        let file = joined(base, map.get("file").unwrap_or(&Value::Null))?;
        if !file.is_file() {
            errors.push(format!("task {}: file not found", py_str(id)));
            continue;
        }
        let trap = map.get("trap") == Some(&Value::Bool(true));
        tasks.push(Task { id: id.clone(), body: read_text(&file)?, file: path_str(&file), trap });
    }
    Ok(tasks)
}

fn load_levels(overrides: &Map<String, Value>, errors: &mut Vec<String>) -> Result<[Level; 3], QErr> {
    let mut levels = Vec::new();
    for (name, (runs, aa, model, note)) in LEVEL_NAMES.iter().zip(LEVELS) {
        let extra = section(overrides, name)?;
        if extra.keys().any(|k| !["runs", "aa", "model"].contains(&k.as_str())) {
            errors.push(format!("levels.{name}: only runs, aa and model can be changed"));
        }
        let level = Level {
            runs: number(&extra, name, "runs", runs)?,
            aa: number(&extra, name, "aa", aa)?,
            model: extra.get("model").map_or_else(|| model.to_owned(), py_str),
            note,
        };
        if level.runs < 1 || level.aa < 0 {
            errors.push(format!("levels.{name}: runs must be >= 1 and aa >= 0"));
        }
        levels.push(level);
    }
    levels.try_into().map_err(|_| QErr::failed("levels"))
}

fn unknown(map: &Map<String, Value>, known: &[&str]) -> Vec<String> {
    let mut extra: Vec<String> = map.keys().filter(|k| !known.contains(&k.as_str())).cloned().collect();
    extra.sort();
    extra
}

/// The test definition with absolute paths and defaults.
fn load(given: &str) -> Result<Cfg, QErr> {
    let path = qlib::fs::abspath(Path::new(given));
    let base = path.parent().map(Path::to_path_buf).unwrap_or_default();
    let data = read_text(&path).and_then(|s| pyjson::loads(&s)).map_err(|_| {
        usage(format!("{}: not a readable JSON file ({})", crate::repo_lib::base_name(&path), error_class(&path)))
    })?;
    let Some(data) = data.as_object() else { return Err(usage("top level must be an object")) };
    let mut keys: Vec<&str> = data.keys().map(String::as_str).collect();
    keys.sort_unstable();
    if !TOP_KEYS.iter().all(|k| keys.contains(k))
        || keys.iter().any(|k| !TOP_KEYS.contains(k) && !OPTIONAL_TOP.contains(k))
    {
        return Err(usage(format!(
            "keys must be {} + optional {} (got {})",
            str_list(&TOP_KEYS),
            str_list(&OPTIONAL_TOP),
            str_list(&keys)
        )));
    }
    let mut errors = Vec::new();
    let mut versions = [String::new(), String::new()];
    let listed = data
        .get("versions")
        .and_then(Value::as_object)
        .filter(|v| v.len() == 2 && SIDES.iter().all(|s| v.contains_key(*s)));
    match listed {
        None => errors.push("versions must have exactly the keys base and candidate".to_owned()),
        Some(listed) => {
            for (side, slot) in SIDES.iter().zip(versions.iter_mut()) {
                let folder = joined(&base, listed.get(*side).unwrap_or(&Value::Null))?;
                if !folder.is_dir() {
                    errors.push(format!("versions.{side}: folder not found"));
                }
                *slot = path_str(&folder);
            }
        }
    }
    if !versions[0].is_empty() && versions[0] == versions[1] {
        errors.push("versions: base and candidate are the same folder".to_owned());
    }
    let tasks = load_tasks(&base, data.get("tasks"), &mut errors)?;
    let mut prompts = [String::new(), String::new()];
    for (key, slot) in ["writer_prompt", "judge_prompt"].iter().zip(prompts.iter_mut()) {
        let file = joined(&base, data.get(*key).unwrap_or(&Value::Null))?;
        if file.is_file() {
            *slot = read_text(&file)?;
        } else {
            errors.push(format!("{key}: file not found"));
        }
    }
    let [writer_prompt, judge_prompt] = prompts;
    if !writer_prompt.is_empty() && !(writer_prompt.contains("{task}") && writer_prompt.contains("{skill_dir}")) {
        errors.push("writer_prompt must contain {task} and {skill_dir}".to_owned());
    }
    for mark in ["{task}", "{answer_a}", "{answer_b}"] {
        if !judge_prompt.is_empty() && !judge_prompt.contains(mark) {
            errors.push(format!("judge_prompt must contain {mark}"));
        }
    }
    let given_terms: Option<Vec<&str>> = match data.get("blind_terms") {
        None => Some(Vec::new()),
        Some(v) => v.as_array().and_then(|a| {
            a.iter().map(|t| t.as_str().filter(|s| !text::strip(s).is_empty())).collect()
        }),
    };
    if given_terms.is_none() {
        errors.push("blind_terms must be a list of non-empty strings".to_owned());
    }
    let mut set: BTreeSet<String> =
        given_terms.unwrap_or_default().iter().map(|t| text::strip(t).to_owned()).collect();
    set.extend(auto_terms(if listed.is_some() { &versions } else { &[] }));
    let mut blind_terms: Vec<String> = set.into_iter().collect();
    blind_terms.sort_by_key(|t| t.to_lowercase());
    let thresholds = section(data, "thresholds")?;
    let extra =
        unknown(&thresholds, &["min_wins", "allow_trap_loss", "allow_correctness_fail", "max_aa_decisive"]);
    if !extra.is_empty() {
        errors.push(format!("thresholds: unknown key(s) {}", str_list(&extra)));
    }
    let overrides = section(data, "levels")?;
    let levels = load_levels(&overrides, &mut errors)?;
    let extra = unknown(&overrides, &LEVEL_NAMES);
    if !extra.is_empty() {
        errors.push(format!("levels: unknown level(s) {}", str_list(&extra)));
    }
    let ids: Vec<Value> = tasks.iter().map(|t| t.id.clone()).collect();
    let aa_tasks = match data.get("aa_tasks") {
        None | Some(Value::Null) => ids,
        Some(v) => match v.as_array().filter(|a| a.iter().all(|x| ids.contains(x))) {
            Some(a) => a.clone(),
            None => {
                errors.push("aa_tasks must list task ids".to_owned());
                ids
            }
        },
    };
    if !errors.is_empty() {
        let lines: Vec<String> = errors.iter().map(|e| format!("ERROR {e}")).collect();
        return Err(usage(lines.join("\n")));
    }
    Ok(Cfg {
        versions,
        tasks,
        writer_prompt,
        judge_prompt,
        blind_terms,
        tokens: section(data, "tokens")?,
        leak: section(data, "leak")?,
        thresholds,
        levels,
        aa_tasks,
    })
}

// ---------------------------------------------------------------- leak checks

struct Grams {
    word: Re,
    ja: Re,
    term: Re,
    words: usize,
    ja_chars: usize,
    min_terms: i64,
}

#[derive(Default)]
struct Features {
    phrases: BTreeSet<String>,
    ja: BTreeSet<String>,
    terms: BTreeSet<String>,
}

impl Grams {
    fn new(leak: &Map<String, Value>) -> Result<Grams, QErr> {
        let size = |key: &str, default: i64| -> Result<usize, QErr> {
            let n = number(leak, "leak", key, default)?;
            usize::try_from(n).ok().filter(|n| *n > 0).ok_or_else(|| QErr::failed(format!("leak.{key} must be >= 1")))
        };
        Ok(Grams {
            word: Re::new(r"\w+", 0)?,
            ja: Re::new("[\u{3040}-\u{30ff}\u{4e00}-\u{9fff}]+", 0)?,
            term: Re::new(r"^(?=\w*\d)\w{2,}$|^\w*[a-z]\w*[A-Z]\w*$|^[A-Z]{2,}\w*$", flags::PY_DOLLAR)?,
            words: size("ngram_words", 5)?,
            ja_chars: size("ja_chars", 8)?,
            min_terms: number(leak, "leak", "min_shared_terms", 4)?,
        })
    }

    fn of(&self, source: &str) -> Features {
        let found = self.word.findall(source);
        let lower: Vec<String> = found.iter().map(|w| w.to_lowercase()).collect();
        let mut f = Features {
            phrases: lower.windows(self.words).map(|w| w.join(" ")).collect(),
            ..Features::default()
        };
        for run in self.ja.findall(source) {
            let chars: Vec<char> = run.chars().collect();
            f.ja.extend(chars.windows(self.ja_chars).map(|w| w.iter().collect::<String>()));
        }
        f.terms = found.iter().filter(|w| self.term.match_start(w).is_some()).map(|w| (*w).to_owned()).collect();
        f
    }
}

/// (relative path, text) of the text files of a skill folder, in walk order.
fn skill_files(folder: &Path) -> Vec<(String, String)> {
    let mut found = Vec::new();
    qlib::fs::walk(folder, &mut |w| {
        w.dirs.sort();
        let mut names = w.files.to_vec();
        names.sort();
        for name in names {
            let lower = name.to_lowercase();
            if TEXT_EXT.iter().any(|e| lower.ends_with(e)) {
                let path = w.dir.join(&name);
                let rel = path.strip_prefix(folder).map(qlib::fs::as_posix).unwrap_or_default();
                found.push((rel, read_text(&path).unwrap_or_default()));
            }
        }
    });
    found
}

struct Leak {
    side: &'static str,
    rel: String,
    kind: String,
    n: usize,
}

/// Verbatim overlaps of every task with both versions (layer 1), by task id.
fn task_leaks(cfg: &Cfg) -> Result<BTreeMap<String, Vec<Leak>>, QErr> {
    let grams = Grams::new(&cfg.leak)?;
    let files: Vec<(&'static str, Vec<(String, Features)>)> = SIDES
        .iter()
        .map(|side| {
            let all = skill_files(Path::new(cfg.version(side)));
            (*side, all.into_iter().map(|(rel, body)| (rel, grams.of(&body))).collect())
        })
        .collect();
    let mut leaks: BTreeMap<String, Vec<Leak>> = BTreeMap::new();
    for task in &cfg.tasks {
        let mine = grams.of(&task.body);
        for (side, files) in &files {
            for (rel, theirs) in files {
                let mut add = |kind: String, n: usize| {
                    leaks.entry(task.name()).or_default().push(Leak { side, rel: rel.clone(), kind, n });
                };
                let n = mine.phrases.intersection(&theirs.phrases).count();
                if n > 0 {
                    add(format!("{}-word phrases", grams.words), n);
                }
                let j = mine.ja.intersection(&theirs.ja).count();
                if j > 0 {
                    add(format!("{}-character Japanese runs", grams.ja_chars), j);
                }
                let s = mine.terms.intersection(&theirs.terms).count();
                if s as i64 >= grams.min_terms {
                    add("shared numbers / codes / names".to_owned(), s);
                }
            }
        }
    }
    Ok(leaks)
}

/// 1-based numbers of the blind terms found in `source` as whole words, case ignored.
fn term_hits(source: &str, terms: &[String]) -> Result<Vec<String>, QErr> {
    let mut found = Vec::new();
    for (i, term) in terms.iter().enumerate() {
        let rx = Re::new(&format!(r"(?<!\w){}(?!\w)", qlib::re::escape(term)), flags::I)?;
        if rx.is_match(source) {
            found.push((i + 1).to_string());
        }
    }
    Ok(found)
}

/// The tasks and the judge prompt must not name a version.
fn blinding_errors(cfg: &Cfg) -> Result<Vec<String>, QErr> {
    let mut errors = Vec::new();
    for task in &cfg.tasks {
        let hits = term_hits(&task.body, &cfg.blind_terms)?;
        if !hits.is_empty() {
            errors.push(format!("task {} names a version (blind term #{})", task.name(), hits.join(",")));
        }
    }
    let hits = term_hits(&cfg.judge_prompt, &cfg.blind_terms)?;
    if !hits.is_empty() {
        errors.push(format!("judge_prompt names a version (blind term #{})", hits.join(",")));
    }
    Ok(errors)
}

fn report_checks(errors: &[String], leaks: &BTreeMap<String, Vec<Leak>>) {
    for e in errors {
        out::line(&format!("BLINDING {e}"));
    }
    for (id, found) in leaks {
        for l in found {
            out::line(&format!("LEAK task {id}: {} {}, {} {}", l.side, l.rel, l.n, l.kind));
        }
    }
}

// ---------------------------------------------------------------- plan and level

struct Plan {
    writers: i128,
    judges: i128,
    agents: i128,
    aa: i64,
    tokens: i128,
}

fn plan(cfg: &Cfg, level: &str) -> Result<Plan, QErr> {
    let lv = cfg.level(level)?;
    let (tasks, runs) = (cfg.tasks.len() as i128, i128::from(lv.runs));
    let aa = lv.aa.min(cfg.aa_tasks.len() as i64);
    let extra = if lv.runs < 2 { i128::from(aa) } else { 0 }; // with one run an A-A pair needs one more answer
    let writers = tasks.saturating_mul(runs).saturating_mul(2).saturating_add(extra);
    let judges = tasks.saturating_mul(runs).saturating_add(i128::from(aa));
    let tokens = writers
        .saturating_mul(cfg.token("writer", 30000)?.into())
        .saturating_add(judges.saturating_mul(cfg.token("judge", 58000)?.into()))
        .saturating_add(cfg.token("leak_check", 80000)?.into());
    Ok(Plan { writers, judges, agents: writers.saturating_add(judges).saturating_add(1), aa, tokens })
}

fn warning(cfg: &Cfg, level: &str) -> Result<String, QErr> {
    let (p, lv) = (plan(cfg, level)?, cfg.level(level)?);
    let suggested = if level == DEFAULT_LEVEL { " (suggested)" } else { "" };
    Ok(format!(
        "WARNING tokens: level {level}{suggested} - {} sub-agent(s) of model {} ({} writer, {} judge, 1 leak check); \
         {} task(s) x {} round(s) per version + {} A-A control pair(s); about {} tokens (estimate: {} per writer, {} \
         per judge). {}.",
        p.agents,
        lv.model,
        p.writers,
        p.judges,
        cfg.tasks.len(),
        lv.runs,
        p.aa,
        commas(p.tokens),
        commas(cfg.token("writer", 30000)?.into()),
        commas(cfg.token("judge", 58000)?.into()),
        lv.note
    ))
}

/// A question to the person at the terminal; `None` = no one can answer.
type Ask<'a> = Option<&'a dyn Fn(&str) -> String>;

/// The level to run. It comes from `--level` (then `--yes` or a typed "yes") or from a typed answer; nothing is
/// ever chosen for the user.
fn choose_level(cfg: &Cfg, level: Option<&str>, yes: bool, ask: Ask<'_>) -> Result<String, QErr> {
    if let Some(l) = level.filter(|l| !LEVEL_NAMES.contains(l)) {
        return Err(usage(format!("unknown --level {} (choose {})", text::repr(l), LEVEL_NAMES.join(", "))));
    }
    let Some(level) = level else {
        for name in LEVEL_NAMES {
            out::line(&warning(cfg, name)?);
        }
        let Some(ask) = ask else {
            return Err(usage(format!(
                "no level chosen: add --level {} (suggested {DEFAULT_LEVEL}); nothing was run",
                LEVEL_NAMES.join("|")
            )));
        };
        let question =
            format!("Type a level to start ({}; suggested {DEFAULT_LEVEL}), Enter stops: ", LEVEL_NAMES.join(" / "));
        let answer = text::strip(&ask(&question)).to_lowercase();
        if !LEVEL_NAMES.contains(&answer.as_str()) {
            return Err(usage("no level chosen; nothing was run"));
        }
        return Ok(answer);
    };
    out::line(&warning(cfg, level)?);
    if yes {
        return Ok(level.to_owned());
    }
    let Some(ask) = ask else {
        return Err(usage("this run spends tokens: add --yes after reading the warning; nothing was run"));
    };
    if text::strip(&ask(&format!("Type yes to start level {level}, Enter stops: "))).to_lowercase() != "yes" {
        return Err(usage("not confirmed; nothing was run"));
    }
    Ok(level.to_owned())
}

/// `input()`: the question on stdout, one line from stdin (end of input counts as Enter).
fn terminal_ask(question: &str) -> String {
    out::text(question);
    out::flush();
    let mut line = String::new();
    if std::io::stdin().read_line(&mut line).is_err() {
        line.clear();
    }
    line
}

// ---------------------------------------------------------------- pairing and tally

#[derive(Clone, PartialEq, Eq)]
struct Key {
    side: String,
    task: Value,
    round: String,
}

impl Key {
    fn new(side: &str, task: &Value, round: &str) -> Key {
        Key { side: side.to_owned(), task: task.clone(), round: round.to_owned() }
    }
    fn json(&self) -> Value {
        Value::Array(vec![Value::from(self.side.clone()), self.task.clone(), Value::from(self.round.clone())])
    }
    fn from_json(v: Option<&Value>) -> Result<Key, QErr> {
        match v.and_then(Value::as_array).map(Vec::as_slice) {
            Some([side, task, round]) => Ok(Key::new(&py_str(side), task, &py_str(round))),
            _ => Err(QErr::failed("key.json: an answer key must be [side, task, round]")),
        }
    }
    fn path(&self, outdir: &Path) -> PathBuf {
        outdir.join("answers").join(&self.side).join(format!("{}-{}.md", py_str(&self.task), self.round))
    }
}

struct Pair {
    pair: String,
    task: Value,
    round: i64,
    kind: &'static str,
    a: Key,
    b: Key,
}

impl Pair {
    fn json(&self) -> Value {
        obj! {"pair" => self.pair.clone(), "task" => self.task.clone(), "round" => self.round, "kind" => self.kind,
              "A" => self.a.json(), "B" => self.b.json()}
    }
}

/// Candidate is A when (task number + round) is even. A-A pairs: candidate round 1 against candidate round 2 (or
/// an extra candidate answer when runs is 1).
fn pairs(cfg: &Cfg, level: &str) -> Result<Vec<Pair>, QErr> {
    let lv = cfg.level(level)?;
    if lv.runs.saturating_mul(cfg.tasks.len() as i64) > 100_000 {
        return Err(refused("too many pairs: lower the runs of the level"));
    }
    let mut found = Vec::new();
    for (i, task) in cfg.tasks.iter().enumerate() {
        let n = i as i64 + 1;
        for k in 1..=lv.runs {
            let cand = Key::new("candidate", &task.id, &k.to_string());
            let base = Key::new("base", &task.id, &k.to_string());
            let (a, b) = if (n + k) % 2 == 0 { (cand, base) } else { (base, cand) };
            found.push(Pair { pair: format!("P{n:02}-{k}"), task: task.id.clone(), round: k, kind: "ab", a, b });
        }
    }
    let aa = usize::try_from(lv.aa).unwrap_or(0).min(cfg.aa_tasks.len());
    for (i, id) in cfg.aa_tasks.iter().take(aa).enumerate() {
        let n = i + 1;
        let first = Key::new("candidate", id, "1");
        let other = Key::new("candidate", id, if lv.runs >= 2 { "2" } else { "aa" });
        let (a, b) = if n % 2 == 1 { (first, other) } else { (other, first) };
        found.push(Pair { pair: format!("AA{n:02}"), task: id.clone(), round: 0, kind: "aa", a, b });
    }
    Ok(found)
}

fn answers_needed(list: &[Pair]) -> Vec<Key> {
    let mut keys: Vec<Key> = Vec::new();
    for p in list {
        for key in [&p.a, &p.b] {
            if !keys.contains(key) {
                keys.push(key.clone());
            }
        }
    }
    keys
}

struct Verdict {
    winner: String,
    correct: Map<String, Value>,
}

/// `None` when missing or not valid.
fn read_verdict(path: &Path) -> Option<Verdict> {
    let data = pyjson::loads(&read_text(path).ok()?).ok()?;
    let winner = data.get("winner")?.as_str().filter(|w| ["A", "B", "tie"].contains(w))?.to_owned();
    let correct = data.get("correct").and_then(Value::as_object).cloned().unwrap_or_default();
    Some(Verdict { winner, correct })
}

/// Majority per task, A-A noise and the thresholds: prints the lines, returns whether it passed.
fn tally(cfg: &Cfg, level: &str, verdicts: &[Option<Verdict>], list: &[Pair]) -> Result<bool, QErr> {
    let lv = cfg.level(level)?;
    let th = &cfg.thresholds;
    let allow = |key: &str| th.get(key).is_some_and(pyjson::truthy);
    let limit = |key: &str| match th.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => v.as_f64().map(Some).ok_or_else(|| QErr::failed(format!("TypeError: thresholds.{key}"))),
    };
    let mut failures = Vec::new();
    // [candidate, base, tie] in the order of the tasks
    let mut per_task = vec![[0i64; 3]; cfg.tasks.len()];
    let mut wrong: Vec<(&str, &str)> = Vec::new();
    let mut missing = Vec::new();
    let mut decisive = 0i64;
    for (p, v) in list.iter().zip(verdicts) {
        let Some(v) = v else {
            missing.push(p.pair.as_str());
            continue;
        };
        if p.kind == "aa" {
            decisive += i64::from(v.winner != "tie");
            continue;
        }
        let column = match v.winner.as_str() {
            "A" => usize::from(p.a.side != "candidate"),
            "B" => usize::from(p.b.side != "candidate"),
            _ => 2,
        };
        let at = cfg.tasks.iter().position(|t| t.id == p.task);
        let slot = at.and_then(|i| per_task.get_mut(i)).and_then(|row| row.get_mut(column));
        *slot.ok_or_else(|| QErr::failed(format!("KeyError: {}", pyjson::repr(&p.task))))? += 1;
        for (name, key) in [("A", &p.a), ("B", &p.b)] {
            if v.correct.get(name) == Some(&Value::Bool(false)) {
                wrong.push((&p.pair, &key.side));
            }
        }
    }
    let (mut wins, mut losses) = (0i64, 0i64);
    for (task, [cand, base, tie]) in cfg.tasks.iter().zip(per_task) {
        let result = if cand.saturating_mul(2) > lv.runs {
            wins += 1;
            "candidate"
        } else if base.saturating_mul(2) > lv.runs {
            losses += 1;
            if task.trap && !allow("allow_trap_loss") {
                failures.push(format!("trap task {} lost", task.name()));
            }
            "base"
        } else {
            "tie"
        };
        out::line(&format!(
            "{:<12} {} {cand}-{base}-{tie} (candidate-base-tie) -> {result}",
            task.name(),
            if task.trap { "trap" } else { "    " }
        ));
    }
    let min_wins = limit("min_wins")?.unwrap_or((cfg.tasks.len() / 2 + 1) as f64);
    if (wins as f64) < min_wins {
        failures.push(format!("candidate wins {wins} task(s), minimum {}", min_wins.trunc()));
    }
    let mut bad: Vec<&str> = wrong.iter().filter(|(_, side)| *side == "candidate").map(|(p, _)| *p).collect();
    bad.sort_unstable();
    if !bad.is_empty() && !allow("allow_correctness_fail") {
        failures.push(format!("candidate answer judged not correct in {}", bad.join(", ")));
    }
    let total = list.iter().filter(|p| p.kind == "aa").count();
    out::line(&format!(
        "A-A control: {decisive} of {total} pair(s) decisive (same version on both sides: a winner there is noise)"
    ));
    if let Some(max) = limit("max_aa_decisive")?.filter(|m| decisive as f64 > *m) {
        failures.push(format!("A-A control: {decisive} decisive, maximum {} (the judge is not stable)", max.trunc()));
    }
    if !missing.is_empty() {
        failures.push(format!(
            "{} pair(s) without a valid verdict: {} (run again: existing files are kept)",
            missing.len(),
            missing.join(", ")
        ));
    }
    for f in &failures {
        out::line(&format!("FAIL {f}"));
    }
    let pass = failures.is_empty();
    let note = if level == "minimal" { format!("; {}", lv.note) } else { String::new() };
    out::line(&format!(
        "blind: {} level {level}, candidate {wins} win(s) / {losses} loss(es) / {} task(s){note}",
        if pass { "PASS" } else { "FAIL" },
        cfg.tasks.len()
    ));
    Ok(pass)
}

// ---------------------------------------------------------------- sub-agents

/// The arguments after the program name.
fn claude_args(model: &str, read_dirs: &[String]) -> Vec<String> {
    let mut argv: Vec<String> = [
        "-p",
        AGENT_PROMPT,
        "--model",
        model,
        "--permission-mode",
        "acceptEdits",
        "--allowedTools",
        "Read,Write,Glob,Grep",
        "--output-format",
        "text",
    ]
    .map(str::to_owned)
    .to_vec();
    for folder in read_dirs {
        argv.push("--add-dir".to_owned());
        argv.push(folder.clone());
    }
    argv
}

struct Agents {
    claude: PathBuf,
    model: String,
    timeout: Duration,
}

impl Agents {
    /// One sub-agent in a new empty folder: prompt.md in, `result` out, copied to `target`. True when written.
    /// The output of claude is not kept: results come from files.
    fn run(&self, prompt: &str, result: &str, read_dirs: &[String], target: &Path) -> Result<bool, QErr> {
        let work = qlib::fs::temp_dir("blind-")?;
        let done = (|| {
            qlib::fs::write_text_lf(&work.join("prompt.md"), prompt)?;
            let run = Run { cwd: &work, env: &[], stdin: None, timeout: self.timeout, merge: false };
            preload::run_child(&self.claude, &claude_args(&self.model, read_dirs), run)?;
            let written = work.join(result);
            if !written.is_file() {
                return Ok(false);
            }
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::copy(&written, target)?;
            Ok(true)
        })();
        let _ = std::fs::remove_dir_all(&work);
        done
    }
}

fn leak_prompt(cfg: &Cfg) -> String {
    let tasks: Vec<String> = cfg.tasks.iter().map(|t| format!("- {}: {}", t.name(), t.file)).collect();
    let folders: Vec<String> = cfg.versions.iter().map(|v| format!("- {v}")).collect();
    format!(
        "You check a blind test for leaks. A leak is an example, case or scenario in the skill files that\n\
         is the same situation as one of the tasks, even when it is written with other words.\n\n\
         Tasks (read each file):\n{}\n\n\
         Skill files (read every file under each folder):\n{}\n\n\
         Write only this JSON to the file leak.json in the current folder:\n\
         {{\"leak\": true | false, \"items\": [{{\"task\": \"<task id>\", \"file\": \"<skill file>\", \"why\": \
         \"<one sentence>\"}}]}}\n",
        tasks.join("\n"),
        folders.join("\n")
    )
}

fn inside(path: &Path, folder: &Path) -> bool {
    let real = |p: &Path| qlib::fs::normcase(&path_str(&qlib::fs::realpath(p)));
    let (path, folder) = (real(path), real(folder));
    path == folder || path.starts_with(&format!("{folder}{}", std::path::MAIN_SEPARATOR))
}

fn out_folder(a: &args::Args) -> Result<PathBuf, QErr> {
    let given = a.value("out").filter(|v| !v.is_empty()).ok_or_else(|| usage("--out <folder> is required"))?;
    Ok(qlib::fs::abspath(Path::new(given)))
}

fn cmd_run(cfg: &Cfg, a: &args::Args, ask: Ask<'_>) -> Result<i32, QErr> {
    let level = choose_level(cfg, a.value("level"), a.flag("yes"), ask)?;
    let outdir = out_folder(a)?;
    for v in &cfg.versions {
        if inside(&outdir, Path::new(v)) || inside(Path::new(v), &outdir) {
            return Err(usage("--out must be outside both version folders"));
        }
    }
    let errors = blinding_errors(cfg)?;
    let leaks = task_leaks(cfg)?;
    if !errors.is_empty() || !leaks.is_empty() {
        report_checks(&errors, &leaks);
        return Err(refused("leak or blinding check failed; nothing was run"));
    }
    let claude = qlib::proc::which("claude").ok_or_else(|| usage("claude not found on PATH"))?;
    let limit = u64::try_from(a.int("timeout").unwrap_or(600)).unwrap_or(0);
    let agents = Agents {
        claude: qlib::fs::abspath(&claude),
        model: cfg.level(&level)?.model.clone(),
        timeout: Duration::from_secs(limit),
    };
    std::fs::create_dir_all(&outdir)?;
    let list = pairs(cfg, &level)?;
    let key = obj! {"tool" => "blind_eval", "version" => VERSION, "level" => level.clone(),
                    "pairs" => list.iter().map(Pair::json).collect::<Vec<_>>()};
    qlib::fs::write_text_lf(&outdir.join("key.json"), &pyjson::dumps(&key, pyjson::Opts::default().indent(1)))?;
    out::flush();
    // layer 2 of the task leak check: one sub-agent compares situations, not words
    let leak_file = outdir.join("leak.json");
    if !leak_file.is_file() {
        let task_dirs: BTreeSet<String> = cfg
            .tasks
            .iter()
            .map(|t| Path::new(&t.file).parent().map(path_str).unwrap_or_default())
            .collect();
        let mut dirs: Vec<String> = task_dirs.into_iter().collect();
        dirs.extend(cfg.versions.iter().cloned());
        agents.run(&leak_prompt(cfg), "leak.json", &dirs, &leak_file)?;
    }
    let leak = read_text(&leak_file).ok().and_then(|s| pyjson::loads(&s).ok()).filter(Value::is_object);
    if leak.as_ref().and_then(|l| l.get("leak")) != Some(&Value::Bool(false)) {
        let why = if leak.is_none() { "no valid result" } else { "the sub-agent found a leak" };
        return Err(refused(format!("leak check layer 2: {why}; see leak.json, fix the tasks and delete leak.json")));
    }
    let keys = answers_needed(&list);
    for (n, key) in keys.iter().enumerate() {
        let target = key.path(&outdir);
        if target.is_file() {
            continue;
        }
        let task = cfg.task(&key.task)?;
        let skill_dir = cfg.version(&key.side).to_owned();
        let prompt = cfg.writer_prompt.replace("{task}", &task.body).replace("{skill_dir}", &skill_dir);
        let ok = agents.run(&format!("{prompt}{WRITER_FOOTER}"), "answer.md", &[skill_dir], &target)?;
        out::line(&format!(
            "[writer {}/{}] {}-{}-{} {}",
            n + 1,
            keys.len(),
            key.side,
            task.name(),
            key.round,
            if ok { "ok" } else { "no answer" }
        ));
        out::flush();
    }
    // answers that name a version or show their source (layer 2 of blinding)
    let mut leaked = false;
    for key in &keys {
        let path = key.path(&outdir);
        if !path.is_file() {
            continue;
        }
        let hits = term_hits(&read_text(&path)?, &cfg.blind_terms)?;
        if !hits.is_empty() {
            leaked = true;
            let rel = qlib::fs::relpath(&path, &outdir)?.replace('\\', "/");
            out::line(&format!("ANSWER-LEAK {rel} names a version (blind term #{})", hits.join(",")));
        }
    }
    if leaked {
        return Err(refused("an answer shows its source; fix the writer prompt, delete those answers and run again"));
    }
    let mut verdicts = Vec::new();
    for (n, p) in list.iter().enumerate() {
        let target = outdir.join("verdicts").join(format!("{}.json", p.pair));
        let (first, second) = (p.a.path(&outdir), p.b.path(&outdir));
        if !target.is_file() && first.is_file() && second.is_file() {
            let prompt = cfg
                .judge_prompt
                .replace("{task}", &cfg.task(&p.task)?.body)
                .replace("{answer_a}", &read_text(&first)?)
                .replace("{answer_b}", &read_text(&second)?);
            agents.run(&format!("{prompt}{JUDGE_FOOTER}"), "verdict.json", &[], &target)?;
        }
        let verdict = read_verdict(&target);
        let shown = verdict.as_ref().map_or("no verdict", |v| v.winner.as_str());
        out::line(&format!("[judge {}/{}] {} {shown}", n + 1, list.len(), p.pair));
        out::flush();
        verdicts.push(verdict);
    }
    Ok(i32::from(!tally(cfg, &level, &verdicts, &list)?))
}

fn cmd_tally(cfg: &Cfg, a: &args::Args) -> Result<i32, QErr> {
    let Some(level) = a.value("level").filter(|l| LEVEL_NAMES.contains(l)) else {
        return Err(usage(format!("tally needs --level {} (the level of the run)", LEVEL_NAMES.join("|"))));
    };
    let outdir = out_folder(a)?;
    let key = read_text(&outdir.join("key.json"))
        .and_then(|s| pyjson::loads(&s))
        .map_err(|_| usage("cannot read key.json in --out"))?;
    let at = key.get("level").map_or_else(|| "None".to_owned(), py_str);
    if at != level {
        return Err(usage(format!("--out was run at level {at}, not {level}")));
    }
    let mut list = Vec::new();
    for p in field(&key, "pairs")?.as_array().map_or(&[][..], Vec::as_slice) {
        list.push(Pair {
            pair: str_field(p, "pair")?.to_owned(),
            task: field(p, "task")?.clone(),
            round: 0,
            kind: if str_field(p, "kind")? == "aa" { "aa" } else { "ab" },
            a: Key::from_json(p.get("A"))?,
            b: Key::from_json(p.get("B"))?,
        });
    }
    let verdicts: Vec<Option<Verdict>> =
        list.iter().map(|p| read_verdict(&outdir.join("verdicts").join(format!("{}.json", p.pair)))).collect();
    Ok(i32::from(!tally(cfg, level, &verdicts, &list)?))
}

/// `qdev evals blind …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = args::parse(&SPEC, argv)? else { return Ok(0) };
    let command = a.pos("command").unwrap_or_default();
    if !["validate", "plan", "run", "tally"].contains(&command) {
        return Err(QErr::usage(format!(
            "qdev evals blind: argument command: invalid choice: '{command}' (choose from 'validate', 'plan', 'run', \
             'tally')"
        )));
    }
    let cfg = load(a.pos("config").unwrap_or_default())?;
    match command {
        "validate" => {
            let (errors, leaks) = (blinding_errors(&cfg)?, task_leaks(&cfg)?);
            report_checks(&errors, &leaks);
            let ok = errors.is_empty() && leaks.is_empty();
            out::line(&format!(
                "validate: {} ({} task(s), {} blinding error(s), {} task(s) with a leak)",
                if ok { "OK" } else { "FAIL" },
                cfg.tasks.len(),
                errors.len(),
                leaks.len()
            ));
            Ok(i32::from(!ok))
        }
        "plan" => {
            let level = a.value("level");
            if let Some(l) = level.filter(|l| !LEVEL_NAMES.contains(l)) {
                return Err(usage(format!("unknown --level {}", text::repr(l))));
            }
            let names = level.map_or_else(|| LEVEL_NAMES.to_vec(), |l| vec![l]);
            for name in names {
                out::line(&warning(&cfg, name)?);
            }
            out::line("plan: nothing was run; 'run' needs --level and --yes");
            Ok(0)
        }
        "run" => {
            let ask: Ask<'_> = if std::io::stdin().is_terminal() { Some(&terminal_ask) } else { None };
            cmd_run(&cfg, &a, ask)
        }
        _ => cmd_tally(&cfg, &a),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> Cfg {
        let level = |i: usize| {
            let (runs, aa, model, note) = LEVELS.get(i).copied().unwrap_or((1, 1, "", ""));
            Level { runs, aa, model: model.to_owned(), note }
        };
        Cfg {
            versions: ["a".into(), "b".into()],
            tasks: vec![Task { id: "T01".into(), file: "t".into(), trap: false, body: String::new() }],
            writer_prompt: String::new(),
            judge_prompt: String::new(),
            blind_terms: Vec::new(),
            tokens: Map::new(),
            leak: Map::new(),
            thresholds: Map::new(),
            levels: [level(0), level(1), level(2)],
            aa_tasks: vec!["T01".into()],
        }
    }

    #[test]
    fn a_level_is_never_chosen_for_the_user() {
        let cfg = cfg();
        let (_, _, code) = out::capture(|| {
            let say = |answer: &'static str| move |_: &str| answer.to_owned();
            let (empty, wrong, typed, no) = (say("\n"), say("maximal"), say(" Standard\n"), say("no"));
            assert!(choose_level(&cfg, None, false, None).is_err());
            assert!(choose_level(&cfg, None, false, Some(&empty)).is_err());
            assert!(choose_level(&cfg, None, false, Some(&wrong)).is_err());
            assert_eq!(choose_level(&cfg, None, false, Some(&typed)).ok().as_deref(), Some("standard"));
            assert!(choose_level(&cfg, Some("full"), false, None).is_err());
            assert!(choose_level(&cfg, Some("full"), false, Some(&no)).is_err());
            let yes = say("YES\n");
            assert_eq!(choose_level(&cfg, Some("full"), false, Some(&yes)).ok().as_deref(), Some("full"));
            assert_eq!(choose_level(&cfg, Some("full"), true, None).ok().as_deref(), Some("full"));
            assert!(choose_level(&cfg, Some("huge"), true, None).is_err());
            0
        });
        assert_eq!(code, 0);
    }
}
