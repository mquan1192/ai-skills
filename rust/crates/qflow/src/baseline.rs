//! What `manifest --baseline` keeps beside `baseline.manifest`, and the checks that use it. Not in the Python program:
//! there, a baseline taken after the change, or a test command replaced after the baseline, still led to a release.
//!
//! - `baseline.policy.json`: the gate.tests list and the release rules at the baseline. `release` compares them with the
//!   config of now; a difference needs the approver's line for the config file.
//! - `baseline.copy/` (only with `--keep-copy`): the files themselves, to go back in a project without git.

use crate::cards::{self, Card, FileEntry, Zone};
use crate::core::{self, CFG_REL, Project, prop, refuse, s};
use crate::gate;
use qlib::err::QErr;
use qlib::pyjson::Value;
use qlib::{obj, proc};
use std::path::Path;

pub const POLICY_FILE: &str = "baseline.policy.json";
pub const COPY_DIR: &str = "baseline.copy";
/// `--keep-copy` is for source files; a larger zone belongs in git or in a backup.
const COPY_LIMIT: u64 = 200 * 1024 * 1024;

/// A manifest without a line has nothing to test, review or release. `None` = there is a change.
pub fn no_change(p: &Project, card: &Card, m: &cards::Manifest) -> Option<String> {
    if !m.lines.is_empty() {
        return None;
    }
    let zones: Vec<&str> = m.map.iter().map(|z| z.zone.as_str()).collect();
    let cards = p.rel("cards").unwrap_or_default();
    Some(format!(
        "the manifest is empty: no file in the zones differs from baseline.manifest. Nothing is changed yet; or the \
         baseline was written after the change, or the zones ({}) do not hold the changed files. Then correct 'zones' in the card; or put the \
         old files back, move {cards}/{name}/baseline.manifest away by hand (with a Decisions line in the card) and \
         write the baseline again before the change",
        zones.join(", "),
        name = card.name,
    ))
}

// ---------------------------------------------------------------- tests and release rules at the baseline

fn rules_now(p: &Project) -> Result<Value, QErr> {
    let tests = gate::gate_tests(p)?;
    // the text is for the reader; the comparison uses the hash, so a masked secret does no harm
    let mut shown = gate::tests_value(&tests);
    for t in shown.as_array_mut().into_iter().flatten().filter_map(Value::as_object_mut) {
        let run = gate::clean(p, &s(t.get("run")));
        t.insert("run".into(), run.into());
    }
    Ok(obj! {
        "tests_sha256" => gate::tests_hash(&tests),
        "policy_sha256" => gate::policy_hash(p)?,
        "tests" => shown,
        "policy" => gate::policy(p)?,
    })
}

/// Written just before `baseline.manifest`, which alone is write-once: a run that stopped between the two is repeated.
/// `dirty` = the files that git showed as changed at that moment.
pub fn write_rules(p: &Project, card: &Card, dirty: &[String]) -> Result<(), QErr> {
    let mut v = rules_now(p)?;
    if let Some(m) = v.as_object_mut().filter(|_| !dirty.is_empty()) {
        m.insert("changed_before".into(), dirty.len().into());
        m.insert("changed_before_files".into(), dirty.iter().take(20).map(|f| Value::from(f.as_str())).collect());
    }
    core::write_text(&card.dir.join(POLICY_FILE), &(core::to_json(&v) + "\n"), false)
}

/// What the baseline says against a release, and what the approver should see even when nothing stops it.
#[derive(Debug, Default)]
pub struct Since {
    pub reason: Option<String>,
    pub notes: Vec<String>,
}

/// Compares the tests and the release rules of now with the ones of the baseline.
pub fn since(p: &Project, card: &Card) -> Result<Since, QErr> {
    let file = card.dir.join(POLICY_FILE);
    let mut res = Since::default();
    let (changed, approver) = if file.is_file() {
        let old = core::read_json(&file)?;
        let now = rules_now(p)?;
        let get = |v: &Value, key: &str| s(prop(Some(v), key));
        let at = |v: &Value, key: &str| core::plain(prop(prop(Some(v), "policy"), key));
        if let Some(n) = prop(Some(&old), "changed_before").and_then(Value::as_u64) {
            let files = core::as_values(prop(Some(&old), "changed_before_files"));
            let names: Vec<String> = files.iter().take(5).map(|f| core::sv(f)).collect();
            res.notes.push(format!(
                "the baseline came after {n} change(s) in the zones that gate and review did not see: {}{}",
                names.join(", "),
                if files.len() > 5 { ", ..." } else { "" }
            ));
        }
        let approver = s(prop(prop(Some(&old), "policy"), "approver"));
        if approver.is_empty() || get(&old, "tests_sha256").is_empty() {
            return refuse("the file is not complete; restore it, or start the card again.");
        }
        let mut names: Vec<String> = Vec::new();
        if get(&old, "tests_sha256") != get(&now, "tests_sha256") {
            names.push("gate.tests".into());
        }
        let keys = prop(Some(&now), "policy").and_then(Value::as_object).into_iter().flat_map(|m| m.keys());
        names.extend(keys.filter(|k| at(&old, k) != at(&now, k)).map(|k| k.replace("gate_", "gate.")));
        if names.is_empty() {
            return Ok(res);
        }
        // the line comes from the approver of the baseline: a changed `approver` key cannot approve itself
        (format!("changed since the baseline: {}", names.join(", ")), approver)
    } else {
        let why = format!(
            "{POLICY_FILE} is missing (a baseline made before 4.0, or the file was removed), so a change of the tests \
             or release rules since the baseline cannot be ruled out"
        );
        (why, p.approver()?)
    };
    if cards::has_approval_by(&approver, CFG_REL, &card.decisions)? {
        // one line stands for every later change of the file, so the change of now is always named
        res.notes.push(format!("{CFG_REL}: {changed} - approved by a Decisions line of {approver}"));
    } else {
        res.reason = Some(format!(
            "{CFG_REL}: {changed} - put the config back, or add the approver's Decisions line (form: - {approver} \
             <dd/MM HH:mm>: \"<sentence>\" -> approves {CFG_REL})"
        ));
    }
    Ok(res)
}

// ---------------------------------------------------------------- a baseline that comes too late

/// The changed files of the zones as git sees them; empty without git, outside a repository or on any error. Only
/// for in-place zones: a task folder is new anyway, and its baseline comes from the live files.
pub fn dirty(p: &Project, map: &[Zone]) -> Vec<String> {
    let Some(git) = proc::which("git").filter(|_| p.in_place()) else { return Vec::new() };
    // no hook or monitor program of the repository runs, and the index is not refreshed
    let fixed = ["--no-optional-locks", "-c", "core.fsmonitor=false", "-c", "core.quotePath=false", "status"];
    let mut args: Vec<&str> = fixed.to_vec();
    args.extend(["--porcelain", "--untracked-files=all", "--ignore-submodules=all", "--"]);
    args.extend(map.iter().map(|z| z.zone.as_str()));
    let opts = proc::Opts {
        cwd: Some(p.root.clone()),
        timeout: Some(std::time::Duration::from_secs(20)),
        ..Default::default()
    };
    match proc::run(&git, &args, &opts) {
        Ok(o) if o.code == Some(0) => {
            let text = core::decode_text(&o.stdout);
            text.lines().filter_map(|l| l.get(3..)).map(git_name).collect()
        }
        _ => Vec::new(),
    }
}

/// `new` of `old -> new`, without the quotes.
fn git_name(path: &str) -> String {
    path.rsplit_once(" -> ").map_or(path, |(_, new)| new).trim_matches('"').to_owned()
}

// ---------------------------------------------------------------- the copy

/// Copies the live files to `baseline.copy/` and compares every hash. Nothing of an earlier copy is replaced.
pub fn keep_copy(card: &Card, live: &[FileEntry]) -> Result<usize, QErr> {
    let top = card.dir.join(COPY_DIR);
    if core::lexists(&top) {
        return refuse(format!("{COPY_DIR}/ exists in the card folder; move it away by hand first."));
    }
    let size: u64 = live.iter().filter_map(|f| std::fs::metadata(&f.full).ok()).map(|md| md.len()).sum();
    if size > COPY_LIMIT {
        return refuse(format!(
            "--keep-copy: the zone files hold {} MB, more than {} MB - keep them in git or a backup instead.",
            size / 1024 / 1024,
            COPY_LIMIT / 1024 / 1024
        ));
    }
    let copied = live.iter().try_for_each(|f| copy_one(&top, f));
    if let Err(e) = copied {
        let _ = std::fs::remove_dir_all(&top); // made by this call: see the check above
        return Err(e);
    }
    Ok(live.len())
}

fn copy_one(top: &Path, f: &FileEntry) -> Result<(), QErr> {
    let to = core::join(top, &f.path);
    if let Some(folder) = to.parent() {
        core::ensure_dir(folder)?;
    }
    std::fs::write(&to, core::read_bytes(&f.full)?).map_err(|e| core::os_error(&e, &to))?;
    if core::sha256_file(&to)? != f.hash {
        return refuse(format!("--keep-copy: '{}' changed while it was copied; run the command again.", f.path));
    }
    Ok(())
}
