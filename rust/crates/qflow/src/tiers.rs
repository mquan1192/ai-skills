//! Port of plugins/q-flow/scripts/cardflow/tiers.py @d45b2d1faccb (RS-08).
//!
//! The tier picker: which model tier and effort a task should run at.
//!
//! `tier_inputs` are the five fields of TASK.json "tier_inputs"; a missing field counts as not stated: spec_complete,
//! auto_check, design_open (false), reversible (true: only an explicit false sends the task to rule 3),
//! failed_rounds (0). `label` is compared without case; of the config only tiers.default is read.
//!
//! Rules, in order; the first rule that matches wins:
//!   1 failed_rounds >= 2                                          fable  high    (the only way to Fable)
//!   2 design_open                                                 opus   high
//!   3 reversible is false                                         opus   high
//!   4 spec_complete, auto_check and a mechanical label            haiku  low
//!     (scan, inventory, rename, format)
//!   5 spec_complete and auto_check                                sonnet medium
//!   6 anything else                                               tiers.default (opus) medium
//!
//! The model table (tiers.table, default .workflow/models.json) maps a tier alias to a model ID and the efforts it
//! supports. No network: the table is updated with each release. Bad input is `Err(text)` that names the field.
//!
//! `q flow task tier <ID>` is the entry point of the flow; `q flow task tier --task <TASK.json> [--config <file>]
//! [--table <models.json>]` is the quick look at one file.

use crate::core::{self, out};
use qlib::args::{self, Opt, Spec};
use qlib::err::QErr;
use qlib::pyjson::{self, Value, repr};
use qlib::text;
use qlib::time;
use std::path::Path;

pub const TIERS: &[&str] = &["fable", "opus", "sonnet", "haiku"];
pub const EFFORTS: &[&str] = &["low", "medium", "high", "xhigh", "max"];
const MECHANICAL_LABELS: &[&str] = &["scan", "inventory", "rename", "format"];
const FIELDS: &[&str] = &["spec_complete", "auto_check", "reversible", "design_open", "failed_rounds"];
const DEFAULT_TIER: &str = "opus";
const FABLE_ROUNDS: u64 = 2;

/// The answer of `pick`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pick {
    pub tier: &'static str,
    pub effort: &'static str,
    pub reason: String,
}

struct Inputs {
    spec_complete: bool,
    auto_check: bool,
    reversible: bool,
    design_open: bool,
    failed_rounds: u64,
}

/// `type(value).__name__` of a JSON value.
fn type_name(v: &Value) -> &'static str {
    match v {
        Value::Null => "NoneType",
        Value::Bool(_) => "bool",
        Value::Number(n) if n.is_f64() => "float",
        Value::Number(_) => "int",
        Value::String(_) => "str",
        Value::Array(_) => "list",
        Value::Object(_) => "dict",
    }
}

fn inputs(raw: Option<&Value>) -> Result<Inputs, String> {
    let empty = pyjson::Map::new();
    let m = match raw {
        None | Some(Value::Null) => &empty,
        Some(Value::Object(m)) => m,
        Some(v) => {
            return Err(format!("tier_inputs must be an object, got {}", type_name(v)));
        }
    };
    if let Some(k) = m.keys().filter(|k| !FIELDS.contains(&k.as_str())).min() {
        return Err(format!("tier_inputs.{k} is not a field (fields: {})", FIELDS.join(", ")));
    }
    let flag = |key: &str, missing: bool| match m.get(key) {
        None | Some(Value::Null) => Ok(missing),
        Some(Value::Bool(b)) => Ok(*b),
        Some(v) => Err(format!("tier_inputs.{key} must be true or false, got {}", repr(v))),
    };
    let failed_rounds = match m.get("failed_rounds") {
        None | Some(Value::Null) => 0,
        Some(v) => v
            .as_u64()
            .ok_or_else(|| format!("tier_inputs.failed_rounds must be a whole number 0 or more, got {}", repr(v)))?,
    };
    Ok(Inputs {
        spec_complete: flag("spec_complete", false)?,
        auto_check: flag("auto_check", false)?,
        reversible: flag("reversible", true)?,
        design_open: flag("design_open", false)?,
        failed_rounds,
    })
}

/// The alias in `TIERS` that a word names, any case.
pub fn known(word: &str) -> Option<&'static str> {
    let low = text::strip(word).to_lowercase();
    TIERS.iter().find(|t| **t == low).copied()
}

/// tiers.default of the config when it is a known alias, else opus.
fn default_tier(cfg: Option<&Value>) -> &'static str {
    let value = cfg.and_then(|c| c.get("tiers")).and_then(|t| t.get("default")).and_then(Value::as_str);
    value.and_then(known).unwrap_or(DEFAULT_TIER)
}

/// Tier, effort and reason for one task; the rules are in the module text.
pub fn pick(tier_inputs: Option<&Value>, label: Option<&Value>, cfg: Option<&Value>) -> Result<Pick, String> {
    let v = inputs(tier_inputs)?;
    let label = match label {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(t)) => text::strip(t).to_lowercase(),
        Some(v) => return Err(format!("label must be text, got {}", repr(v))),
    };
    let got = |tier, effort, reason: String| Ok(Pick { tier, effort, reason });
    if v.failed_rounds >= FABLE_ROUNDS {
        return got("fable", "high", format!("rule 1: failed {} rounds", v.failed_rounds));
    }
    if v.design_open {
        return got("opus", "high", "rule 2: design still open".into());
    }
    if !v.reversible {
        return got("opus", "high", "rule 3: cannot be undone".into());
    }
    if v.spec_complete && v.auto_check {
        if MECHANICAL_LABELS.contains(&label.as_str()) {
            let why = format!("rule 4: complete spec, automatic check, mechanical label '{label}'");
            return got("haiku", "low", why);
        }
        return got("sonnet", "medium", "rule 5: complete spec and automatic check".into());
    }
    let missing: Vec<&str> = [("no spec_complete", v.spec_complete), ("no auto_check", v.auto_check)]
        .iter()
        .filter(|(_, there)| !there)
        .map(|(word, _)| *word)
        .collect();
    got(default_tier(cfg), "medium", format!("rule 6: default tier ({})", missing.join(", ")))
}

/// Tier and effort of the check step: "full" runs in a fresh context at opus / high; otherwise no rule.
pub fn check_tier(check_level: &str) -> Option<(&'static str, &'static str)> {
    (check_level == "full").then_some(("opus", "high"))
}

// ---------------------------------------------------------------- model table

/// One row of the model table; `efforts` in the order of `EFFORTS`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Model {
    pub alias: &'static str,
    pub id: String,
    pub efforts: Vec<&'static str>,
}

/// A checked models.json.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Table {
    pub checked_at: String,
    pub models: Vec<Model>,
}

impl Table {
    pub fn row(&self, tier: &str) -> Option<&Model> {
        self.models.iter().find(|m| m.alias == tier)
    }

    /// The alias of a model ID ('' when the table does not know it).
    pub fn alias_of(&self, model: &str) -> &'static str {
        self.models.iter().find(|m| m.id == model).map_or("", |m| m.alias)
    }
}

fn read(path: &Path, what: &str) -> Result<Value, String> {
    let name = core::file_name(path);
    let data = std::fs::read(path).map_err(|e| {
        let class = if e.kind() == std::io::ErrorKind::NotFound { "FileNotFoundError" } else { "OSError" };
        format!("{what} {name}: cannot read ({class})")
    })?;
    pyjson::loads_bytes(&data)
        .map_err(|e| format!("{what} {name}: cannot read ({})", e.msg.split(':').next().unwrap_or("JSONDecodeError")))
}

pub fn load_table(path: &Path) -> Result<Table, String> {
    check_table(&read(path, "model table")?)
}

pub fn check_table(data: &Value) -> Result<Table, String> {
    if !data.is_object() {
        return Err("model table must be a JSON object".into());
    }
    let raw = data.get("checked_at").unwrap_or(&Value::Null);
    let checked_at = raw
        .as_str()
        .filter(|t| time::strptime(t, "%Y-%m-%d").is_some())
        .ok_or_else(|| format!("model table checked_at must be YYYY-MM-DD, got {}", repr(raw)))?;
    let Some(rows) = data.get("models").and_then(Value::as_array).filter(|a| !a.is_empty()) else {
        return Err("model table models must be a non-empty list".into());
    };
    let mut models: Vec<Model> = Vec::new();
    for (n, row) in rows.iter().enumerate() {
        if !row.is_object() {
            return Err(format!("model table models[{n}] must be an object"));
        }
        let raw = row.get("alias").unwrap_or(&Value::Null);
        let Some(alias) = raw.as_str().and_then(|a| TIERS.iter().find(|t| **t == a)) else {
            return Err(format!(
                "model table models[{n}].alias must be one of {}, got {}",
                TIERS.join(", "),
                repr(raw)
            ));
        };
        if models.iter().any(|m| m.alias == *alias) {
            return Err(format!("model table models[{n}].alias {alias} is listed twice"));
        }
        let id = row.get("id").and_then(Value::as_str).map(text::strip).unwrap_or_default();
        if id.is_empty() {
            return Err(format!("model table models[{n}].id must be a model ID"));
        }
        let listed = row.get("efforts").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
        let is = |e: &Value, name: &str| e.as_str() == Some(name);
        if listed.is_empty() || listed.iter().any(|e| !EFFORTS.iter().any(|name| is(e, name))) {
            return Err(format!("model table models[{n}].efforts must list some of {}", EFFORTS.join(", ")));
        }
        let efforts = EFFORTS.iter().filter(|name| listed.iter().any(|e| is(e, name))).copied().collect();
        models.push(Model { alias, id: id.to_owned(), efforts });
    }
    let missing: Vec<&str> = TIERS.iter().filter(|t| !models.iter().any(|m| m.alias == **t)).copied().collect();
    if !missing.is_empty() {
        return Err(format!("model table has no row for {}", missing.join(", ")));
    }
    Ok(Table { checked_at: checked_at.to_owned(), models })
}

/// Model ID and effort for a tier: the effort lowered to the highest one the model supports (the lowest supported one
/// when none is lower).
pub fn resolve(tier: &str, effort: &str, table: &Table) -> Result<(String, &'static str), String> {
    let row = table.row(tier).ok_or_else(|| format!("model table has no row for {tier}"))?;
    let rank = |e: &str| EFFORTS.iter().position(|x| *x == e);
    let Some(want) = rank(effort) else {
        return Err(format!("effort must be one of {}, got {}", EFFORTS.join(", "), text::repr(effort)));
    };
    let best = row.efforts.iter().rfind(|e| rank(e).is_some_and(|r| r <= want)).or(row.efforts.first());
    Ok((row.id.clone(), best.copied().unwrap_or("medium")))
}

/// One line for a TASK.json object: tier, effort, model (when a table is given) and the reason.
pub fn describe(task: &Value, cfg: Option<&Value>, table: Option<&Table>) -> Result<String, String> {
    if !task.is_object() {
        return Err("TASK.json must be an object".into());
    }
    let p = pick(task.get("tier_inputs"), task.get("label"), cfg)?;
    Ok(match table {
        Some(table) => {
            let (model, effort) = resolve(p.tier, p.effort, table)?;
            format!("tier {} - effort {effort} - model {model} - {}", p.tier, p.reason)
        }
        None => format!("tier {} - effort {} - {}", p.tier, p.effort, p.reason),
    })
}

// ---------------------------------------------------------------- command line

const FILE_SPEC: Spec = Spec::new(
    "q flow task tier",
    &[
        Opt::value("task").help("TASK.json of the task"),
        Opt::value("config").help("workflow.config.json (tiers.default)"),
        Opt::value("table").help("models.json (adds the model ID)"),
    ],
    &[],
);

fn of_files(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = args::parse(&FILE_SPEC, argv)? else {
        return Ok(0);
    };
    let read = |name: &str, what: &str| a.value(name).map(|f| read(Path::new(f), what)).transpose();
    let line = || {
        let cfg = read("config", "config")?;
        let table = a.value("table").map(|f| load_table(Path::new(f))).transpose()?;
        describe(&read("task", "task")?.unwrap_or(Value::Null), cfg.as_ref(), table.as_ref())
    };
    Ok(match line() {
        Ok(line) => {
            out(line);
            0
        }
        Err(why) => {
            out(format!("tier: REFUSED - {why}"));
            1
        }
    })
}

/// `q flow task tier …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    if argv.iter().any(|w| w == "--task" || w.starts_with("--task=")) {
        return of_files(argv);
    }
    let mut words = vec!["tier".to_owned()];
    words.extend_from_slice(argv);
    crate::tasks::main(&words)
}

#[cfg(test)]
mod tests;
