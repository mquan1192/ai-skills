//! Port of plugins/q-flow/scripts/cardflow/repocheck.py @4ff667d2f977 (RS-08).
//!
//! `q flow repo-check`: what the GitHub repository of the project allows. Read only.
//!
//! It asks the GitHub CLI (`gh api --method GET ...`, never another method, never a field) from the project root:
//!   repos/<repo>                                        allow_auto_merge, delete_branch_on_merge, default_branch
//!   repos/<repo>/rules/branches/<branch>                the rulesets that apply to the branch
//!   repos/<repo>/branches/<branch>/protection/required_status_checks   the classic branch protection
//! <repo> is --repo, else {owner}/{repo} (gh fills it in from the git remote). <branch> is --branch, else the default
//! branch of the repository. With --repo no project is needed: gh then runs in the current folder.
//!
//! An answer gh cannot give (HTTP 403, 404, no gh, no login, no git remote) makes the item UNKNOWN with that reason; it
//! is never read as "off" or "on". Autonomy may merge by itself only when required_checks is OK; UNKNOWN never allows
//! it. Exit code: 0 every item OK, 1 at least one WARN or UNKNOWN, 2 wrong input. The only network access is the gh
//! program it starts.

use crate::core::{self, DOT, out, s};
use qlib::args::{self, Opt, Spec};
use qlib::err::QErr;
use qlib::proc;
use qlib::pyjson::{self, Value};
use qlib::re::StaticRe;
use qlib::{obj, re_static, text};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

re_static!(REPO_RE, r"^[A-Za-z0-9_.\-]{1,100}/[A-Za-z0-9_.\-]{1,100}$");
re_static!(BRANCH_RE, r"^[A-Za-z0-9_./\-]{1,200}$");
re_static!(HTTP, r"HTTP (\d{3})");
const TIMEOUT: Duration = Duration::from_secs(60);
const HELP: &str = include_str!("data/help/repo-check.txt");

/// Static patterns of this module, for the `force_all` test.
pub fn statics() -> Vec<&'static StaticRe> {
    vec![&REPO_RE, &BRANCH_RE, &HTTP]
}

/// What gh gave for one path: the JSON answer, or a short reason why there is none.
pub type Answer = Result<Value, String>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Ok,
    Warn,
    Unknown,
}

impl State {
    pub fn name(self) -> &'static str {
        match self {
            State::Ok => "OK",
            State::Warn => "WARN",
            State::Unknown => "UNKNOWN",
        }
    }
}

/// One line of the answer.
#[derive(Debug, Clone)]
pub struct Item {
    pub item: &'static str,
    pub state: State,
    pub reason: String,
}

fn item(item: &'static str, state: State, reason: impl Into<String>) -> Item {
    Item { item, state, reason: reason.into() }
}

/// OWNER/NAME.
pub fn is_repo(t: &str) -> bool {
    REPO_RE.get().is_some_and(|r| r.match_start(t).is_some())
}

/// A branch name that can stand in a path of the API.
pub fn is_branch(t: &str) -> bool {
    BRANCH_RE.get().is_some_and(|r| r.match_start(t).is_some()) && !t.contains("..")
}

/// A short reason from gh's error output: the HTTP status when there is one; never the whole output.
fn why(t: &str) -> String {
    if let Some(m) = HTTP.get().and_then(|r| r.search(t)) {
        return match m.group_str(1) {
            "401" => "HTTP 401 (gh is not logged in)".into(),
            "403" => "HTTP 403 (no access to this setting)".into(),
            "404" => "HTTP 404 (not found, or no access)".into(),
            code => format!("HTTP {code}"),
        };
    }
    let line = core::one_line(text::strip(t).lines().next().unwrap_or(""));
    if line.is_empty() {
        "gh gave no answer".into()
    } else if !core::find_secrets_in_text(&line).is_empty() {
        "gh: [MASKED]".into()
    } else {
        format!("gh: {}", text::slice(&line, 0, Some(120)))
    }
}

/// The gh program: `--gh`, else gh on the PATH.
pub fn gh_program(gh: &str) -> Option<PathBuf> {
    proc::which(if gh.is_empty() { "gh" } else { gh })
}

/// One read-only call: `gh api --method GET <path>` in the folder `cwd`.
pub fn ask_gh(gh: Option<&Path>, cwd: &Path, path: &str) -> Answer {
    let Some(gh) = gh else {
        return Err("gh not found (install the GitHub CLI and run gh auth login)".into());
    };
    let args = ["api", "--method", "GET", "-H", "Accept: application/vnd.github+json", path];
    let opts = proc::Opts { cwd: Some(cwd.to_owned()), timeout: Some(TIMEOUT), ..proc::Opts::default() };
    let Ok(r) = proc::run(gh, &args, &opts) else {
        return Err("gh could not run".into());
    };
    if r.timed_out {
        return Err(format!("gh gave no answer in {} s", TIMEOUT.as_secs()));
    }
    let shown = String::from_utf8_lossy(&r.stdout);
    if r.code != Some(0) {
        return Err(why(&format!("{}\n{shown}", String::from_utf8_lossy(&r.stderr))));
    }
    pyjson::loads(if shown.is_empty() { "null" } else { &shown }).map_err(|_| "gh answer is not JSON".into())
}

/// A switch of the repository.
fn flag(name: &'static str, key: &str, repo: &Answer) -> Item {
    match repo.as_ref().map(|r| r.get(key)) {
        Err(why) => item(name, State::Unknown, why.as_str()),
        Ok(Some(Value::Bool(true))) => item(name, State::Ok, format!("{key} is on")),
        Ok(Some(Value::Bool(false))) => item(name, State::Warn, format!("{key} is off")),
        Ok(_) => item(name, State::Unknown, format!("{key} not in the answer (no admin view of the repository?)")),
    }
}

fn list(v: Option<&Value>) -> &[Value] {
    v.and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default()
}

/// The names of the required status checks in both answers, sorted.
fn required(rules: &Answer, protection: &Answer) -> BTreeSet<String> {
    let from_rules = list(rules.as_ref().ok())
        .iter()
        .filter(|r| r.get("type").is_some_and(|t| t == "required_status_checks"))
        .flat_map(|r| list(r.get("parameters").and_then(|p| p.get("required_status_checks"))))
        .map(|c| s(c.get("context")));
    let protection = protection.as_ref().ok();
    let contexts = list(protection.and_then(|p| p.get("contexts"))).iter().map(|c| s(Some(c)));
    let checks = list(protection.and_then(|p| p.get("checks"))).iter().map(|c| s(c.get("context")));
    from_rules.chain(contexts).chain(checks).filter(|name| !name.is_empty()).collect()
}

/// The answer of `repo-check`.
pub struct Found {
    pub items: Vec<Item>,
    pub repo: String,
    pub branch: String,
}

impl Found {
    /// Autonomy may merge by itself only when required_checks is OK.
    pub fn auto_merge_allowed(&self) -> bool {
        self.items.iter().any(|i| i.item == "required_checks" && i.state == State::Ok)
    }
}

/// Asks `ask` for the repository, the rulesets and the protection of the branch.
pub fn check(ask: &dyn Fn(&str) -> Answer, repo: &str, branch: &str) -> Found {
    let repo = if repo.is_empty() { "{owner}/{repo}" } else { repo };
    let seen = ask(&format!("repos/{repo}"))
        .and_then(|d| if d.is_object() { Ok(d) } else { Err("gh answer is not a repository".into()) });
    let mut items =
        vec![flag("auto_merge", "allow_auto_merge", &seen), flag("delete_branch", "delete_branch_on_merge", &seen)];
    let given = branch.to_owned();
    let branch =
        if given.is_empty() { seen.as_ref().map(|r| s(r.get("default_branch"))).unwrap_or_default() } else { given };
    if !is_branch(&branch) {
        let reason = seen.err().unwrap_or_else(|| "default branch not in the answer".into());
        items.push(item("rulesets", State::Unknown, reason.as_str()));
        items.push(item("required_checks", State::Unknown, reason));
        return Found { items, repo: repo.into(), branch };
    }
    let rules = ask(&format!("repos/{repo}/rules/branches/{branch}"));
    let protection = ask(&format!("repos/{repo}/branches/{branch}/protection/required_status_checks"));
    items.push(match &rules {
        Err(why) => item("rulesets", State::Unknown, why.as_str()),
        Ok(r) => match list(Some(r)).len() {
            0 => item("rulesets", State::Warn, format!("no ruleset rule on {branch}")),
            n => item("rulesets", State::Ok, format!("{n} rule(s) on {branch}")),
        },
    });
    let found = required(&rules, &protection);
    let reason = |a: &Answer| a.as_ref().err().cloned().unwrap_or_else(|| "none".into());
    items.push(if !found.is_empty() {
        let shown: Vec<&str> = found.iter().take(5).map(String::as_str).collect();
        item("required_checks", State::Ok, format!("required on {branch}: {}", shown.join(", ")))
    } else if rules.is_err() || protection.is_err() {
        let why = format!("rulesets: {}; protection: {}", reason(&rules), reason(&protection));
        item("required_checks", State::Unknown, why)
    } else {
        item("required_checks", State::Warn, format!("no required status check on {branch}"))
    });
    Found { items, repo: repo.into(), branch }
}

const SPEC: Spec = Spec::new(
    "q flow repo-check",
    &[
        Opt::flag("help").short('h'),
        Opt::value("repo"),
        Opt::value("branch"),
        Opt::value("gh"),
        Opt::flag("json"),
        Opt::value("root"),
    ],
    &[],
);

/// `ask`: tests only (no gh).
fn run(argv: &[String], ask: Option<&dyn Fn(&str) -> Answer>) -> Result<i32, QErr> {
    let Some(a) = args::parse(&SPEC, argv)?.filter(|a| !a.flag("help")) else {
        qlib::out::text(HELP);
        return Ok(0);
    };
    let val = |name: &str| a.value(name).unwrap_or("");
    let (repo, branch) = (val("repo"), val("branch"));
    let wrong = if !repo.is_empty() && !is_repo(repo) {
        Some(format!("--repo '{repo}' must be OWNER/NAME (letters, digits, _ . -)."))
    } else if !branch.is_empty() && !is_branch(branch) {
        Some(format!("--branch '{branch}' is not a branch name."))
    } else {
        None
    };
    if let Some(why) = wrong {
        out(format!("ERROR: {why}"));
        return Ok(2);
    }
    let root = match core::resolve_root(val("root")) {
        Ok(root) => root,
        Err(_) if !repo.is_empty() && val("root").is_empty() => PathBuf::from("."),
        Err(e) => {
            out(core::message_of(&e));
            return Ok(2);
        }
    };
    let gh = gh_program(val("gh"));
    let f = check(ask.unwrap_or(&|path| ask_gh(gh.as_deref(), &root, path)), repo, branch);
    let allowed = f.auto_merge_allowed();
    if a.flag("json") {
        let items: Vec<Value> = f
            .items
            .iter()
            .map(|i| obj! {"item" => i.item, "state" => i.state.name(), "reason" => i.reason.as_str()})
            .collect();
        let data = obj! {"repo" => f.repo, "branch" => f.branch, "items" => items, "auto_merge_allowed" => allowed};
        out(pyjson::dumps(&data, pyjson::Opts::utf8()));
    } else {
        for i in &f.items {
            out(format!("{:<7} {}: {}", i.state.name(), i.item, i.reason));
        }
        let count = |state: State| f.items.iter().filter(|i| i.state == state).count();
        out(format!(
            "repo-check: OK {} {DOT} WARN {} {DOT} UNKNOWN {} {DOT} auto-merge allowed: {}",
            count(State::Ok),
            count(State::Warn),
            count(State::Unknown),
            if allowed { "yes" } else { "no" }
        ));
    }
    Ok(i32::from(f.items.iter().any(|i| i.state != State::Ok)))
}

/// `q flow repo-check …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    run(argv, None)
}

#[cfg(test)]
pub mod tests;
