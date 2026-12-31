//! Port of plugins/q-flow/scripts/cardflow/release.py @5fdbca13117d.
//!
//! The single release check (release --if-safe, its --dry-run and intake), release itself, intake and the suggested
//! next step.
//!
//! release --if-safe refuses unless: a REVIEW ticket is DONE with PASS / FIX-VERIFIED at the current manifest digest
//! (mode solo: its verdict recorded with --agent 'subagent:<model>'; or the approver's "-> waives review" line), the
//! gate receipt is PASS at that digest with every test file and every gate.tests command, the same gate.tests list and
//! the same release rules (policy_sha256), no other ticket is open, the live target is unchanged since
//! baseline.manifest (task-folder zones), and every changed protected path is listed on the card and covered by the
//! approver's line.

use crate::cards::{self, Card, Manifest, Step, Ticket};
use crate::core::{self, ARROW, Change, DASH, DOT, Project, as_values, fail, message_of, out, prop, refuse, s, short};
use crate::{baseline, board, gate};
use qlib::err::QErr;
use qlib::pyjson::Value;
use qlib::re::{StaticRe, flags};
use qlib::time::PyDt;
use qlib::{obj, re_static, text};

re_static!(STATE_LINE, r"^state:[ \t]*[A-Za-z_\-]+", flags::M);
re_static!(STATE_LOG, r"^##\s+State log\s*$", flags::I); // T-2: one line without its newline
re_static!(ANY_HEADING, r"^##\s");

/// Static patterns of this module, for the `force_all` test.
pub fn statics() -> Vec<&'static StaticRe> {
    vec![&STATE_LINE, &STATE_LOG, &ANY_HEADING]
}

/// What the release check found. No reason = safe to release.
#[derive(Debug, Default)]
pub struct Check {
    pub reasons: Vec<String>,
    pub manifest: Option<Manifest>,
    pub tickets: Vec<Ticket>,
    pub review: Option<Ticket>,
    pub gate: Option<Value>,
    pub gate_state: String,
    pub protected: Vec<String>,
    pub shared: Vec<Change>,
    pub waived: bool,
    /// What to do about the baseline before any other step; '' = nothing.
    pub start: &'static str,
    /// What the approver should see even when nothing stops the release.
    pub notes: Vec<String>,
}

impl Check {
    pub fn open(&self) -> Option<&Ticket> {
        cards::open_ticket(&self.tickets)
    }
    fn digest(&self) -> &str {
        self.manifest.as_ref().map_or("", |m| m.digest.as_str())
    }
    /// The value, or a reason "<what>: <error>".
    fn try_get<T>(&mut self, what: &str, r: Result<T, QErr>) -> Option<T> {
        r.map_err(|e| self.reasons.push(format!("{what}: {}", message_of(&e)))).ok()
    }
}

fn first_three<'a>(names: impl Iterator<Item = &'a str>) -> String {
    names.take(3).collect::<Vec<_>>().join(", ")
}

/// Read-only.
pub fn release_check(p: &Project, card: &Card) -> Result<Check, QErr> {
    let mut res = Check { gate_state: "missing".into(), ..Check::default() };
    if cards::is_closed(&card.state) {
        res.reasons.push(format!("card is {}", card.state));
    }
    res.tickets = res.try_get("tickets", cards::get_tickets(card)).unwrap_or_default();
    res.manifest = res.try_get("manifest", cards::get_manifest(p, card));
    check_review(p, card, &mut res)?;
    // the ticket release closes itself: open with LEAD (mode multi) or with LEAD / SOLO (mode solo)
    if let Some(o) = res.open() {
        let to = cards::t_to(o);
        // with a valid waiver, a REVIEW ticket ON-HOLD whose last note starts with "review waived" does not block
        let held = res.waived && to == "REVIEW" && cards::t_state(o) == "ON-HOLD" && cards::waived_note(o);
        if to != "LEAD" && !(p.solo() && to == "SOLO") && !held {
            let why = format!("{} is open with {} ({})", cards::ticket_name(o), o.to, cards::t_state(o));
            res.reasons.push(why);
        }
    }
    check_gate(p, card, &mut res)?;
    if let Some(m) = res.manifest.take() {
        if let Some(why) = baseline::no_change(p, card, &m) {
            res.reasons.push(why);
            // no gate and no review yet: the usual state between the baseline and the first edit
            let fresh = res.gate_state == "missing" && res.tickets.iter().all(|t| cards::t_to(t) != "REVIEW");
            res.start = if fresh {
                "make the change inside the zones; made already: correct the zones of the card or its baseline"
            } else {
                "correct the zones of the card or its baseline"
            };
        }
        let since = res.try_get(baseline::POLICY_FILE, baseline::since(p, card)).unwrap_or_default();
        res.notes = since.notes;
        if let Some(why) = since.reason {
            if res.reasons.is_empty() {
                res.start = "put the config back, or get the approver's Decisions line for it";
            }
            res.reasons.push(why);
        }
        check_live(p, &m, &mut res);
        check_protected(p, card, &m, &mut res)?;
        res.shared = m.changes.iter().filter(|c| p.shared(&c.path)).cloned().collect();
        res.manifest = Some(m);
    }
    Ok(res)
}

/// The REVIEW verdict at the current digest, or the approver's waiver in its place.
fn check_review(p: &Project, card: &Card, res: &mut Check) -> Result<(), QErr> {
    let mut why = Vec::new();
    // an OUTDATED close has no verdict - it is not a review result and not a "recorded review" for the waiver.
    let done =
        |t: &&Ticket| cards::t_to(t) == "REVIEW" && cards::t_state(t) == "DONE" && cards::verdict(t) != "OUTDATED";
    res.review = res.tickets.iter().rev().find(done).cloned();
    match &res.review {
        None => why.push("no REVIEW ticket DONE".to_owned()),
        Some(r) => {
            let (v, name) = (cards::verdict(r), cards::ticket_name(r));
            if v != "PASS" && v != "FIX-VERIFIED" {
                why.push(format!("REVIEW verdict is '{v}' in {name} (needs PASS or FIX-VERIFIED)"));
            }
            if let Some(m) = res.manifest.as_ref().filter(|m| m.digest != r.manifest_digest) {
                why.push(format!(
                    "reviewed manifest {} != current {} (files changed after review)",
                    short(&r.manifest_digest),
                    short(&m.digest)
                ));
            }
            why.extend(report_problem(p, card, r, &v));
            // mode solo: the verdict must come from an independent sub-agent (recorded with it; logged, not proven)
            if p.solo() && !cards::independent_review(r) {
                why.push(format!(
                    "mode solo: no independent review - the verdict in {name} names no 'subagent:<model>' agent (send \
                     a new REVIEW ticket and close it with --agent 'subagent:<model>')"
                ));
            }
        }
    }
    if !why.is_empty() && cards::has_waiver(p, &card.decisions)? {
        match waiver_refused(p, res) {
            None => {
                res.waived = true;
                why.clear();
            }
            Some(no) => why.push(no),
        }
    }
    res.reasons.append(&mut why);
    Ok(())
}

/// The report behind a PASS is there and is still the file that the ticket names. A card from before 4.0 (no rules
/// file beside its baseline) has none.
fn report_problem(p: &Project, card: &Card, t: &Ticket, verdict: &str) -> Option<String> {
    if !["PASS", "FIX-VERIFIED"].contains(&verdict) || !card.dir.join(baseline::POLICY_FILE).is_file() {
        return None;
    }
    let (name, (path, sha)) = (cards::ticket_name(t), cards::verdict_report(t));
    if path.is_empty() {
        return Some(format!(
            "the {verdict} in {name} names no review report (send a new REVIEW ticket and close it with --report <file>)"
        ));
    }
    let same = core::sha256_file(&core::join(&p.root, path)).is_ok_and(|now| now == sha);
    if same { None } else { Some(format!("the review report {path} of {name} is missing or changed; put it back")) }
}

/// A valid "-> waives review" line replaces the REVIEW PASS only when
///   - no REVIEW ticket is DONE, or the latest REVIEW ticket is ON-HOLD with "review waived" as its last note (a
///     recorded review - FAIL or an old PASS - is never overridden);
///   - task-folder zones: deliverable only: no live target of the card exists (nothing is installed anywhere), so every
///     change is 'added', and no changed path is shared or protected;
///   - in-place zones: no changed path is shared or protected.
///
/// `None` = the waiver counts, else the reason against it.
fn waiver_refused(p: &Project, res: &Check) -> Option<String> {
    let last = res.tickets.iter().rev().find(|t| cards::t_to(t) == "REVIEW");
    let held = last.is_some_and(|t| cards::t_state(t) == "ON-HOLD" && cards::waived_note(t));
    if let Some(r) = res.review.as_ref().filter(|_| !held) {
        return Some(format!(
            "review waiver not allowed: {} is a REVIEW ticket DONE ('{}'); a recorded review is not overridden",
            cards::ticket_name(r),
            cards::verdict(r)
        ));
    }
    let Some(m) = &res.manifest else { return Some("review waiver: manifest unreadable".into()) };
    let blocked = |hit: &dyn Fn(&Change) -> bool| {
        let names = first_three(m.changes.iter().filter(|c| hit(c)).map(|c| c.path.as_str()));
        if names.is_empty() { None } else { Some(names) }
    };
    if p.in_place() {
        let names = blocked(&|c| p.shared(&c.path))?;
        return Some(format!("review waiver not allowed: shared / protected path changed ({names})"));
    }
    // the target and every parent folder below the root must be absent (a new folder inside a shared folder is an
    // install, too)
    let live = |target: &str| target.split('/').next().is_some_and(|top| core::join(&p.root, top).exists());
    let names = first_three(m.map.iter().map(|z| z.target.as_str()).filter(|t| live(t)));
    if !names.is_empty() {
        return Some(format!(
            "review waiver not allowed: live target exists in the workspace ({names}) - deliverable cards only"
        ));
    }
    let names = blocked(&|c| p.shared(&c.path) || c.change != "added" || core::join(&p.root, &c.path).is_file())?;
    Some(format!("review waiver not allowed: shared / protected or existing path changed ({names})"))
}

/// The gate receipt: PASS at the current digest, complete, made with the config of now.
fn check_gate(p: &Project, card: &Card, res: &mut Check) -> Result<(), QErr> {
    match board::read_gate(card) {
        Ok(g) => res.gate = g,
        Err(e) => {
            res.reasons.push(format!("gate.json: {}", message_of(&e)));
            res.gate_state = "unreadable".into();
        }
    }
    let declared = res.try_get("gate.tests", gate::gate_tests(p));
    let Some(g) = res.gate.take() else {
        if res.gate_state == "missing" {
            res.reasons.push("gate receipt missing (receipts/gate.json)".into());
        }
        return Ok(());
    };
    let get = |key: &str| s(prop(Some(&g), key));
    let (digest, result) = (get("manifest_digest"), get("result"));
    if let Some(now) = res.manifest.as_ref().map(|m| m.digest.clone()).filter(|now| *now != digest) {
        res.gate_state = "OUTDATED".into();
        res.reasons.push(format!("gate receipt OUTDATED ({} != current {})", short(&digest), short(&now)));
    } else if result != "PASS" {
        res.reasons.push(format!("gate result is '{result}'"));
        res.gate_state = result;
    } else {
        let mut state = "PASS";
        // the receipt must show PASS on every host each test file in the zones needs - a hand-made or one-host receipt
        // does not count.
        let entries: Vec<&Value> = as_values(prop(Some(&g), "tests")).into_iter().filter(|e| e.is_object()).collect();
        let has_pass = |file: &str, host: &str| {
            let is = |e: &Value, key: &str, want: &str| s(prop(Some(e), key)) == want;
            entries.iter().any(|e| is(e, "file", file) && is(e, "host", host) && is(e, "result", "PASS"))
        };
        let files = res.manifest.as_ref().map(|m| gate::test_files(&m.zone)).unwrap_or_default();
        let mut why = Vec::new();
        let list = declared.as_deref().unwrap_or_default();
        if files.is_empty() && list.is_empty() {
            state = "INCOMPLETE";
            why.push(
                "gate receipt: no test_*.py or *.Tests.ps1 in the zones and no gate.tests command (no tests)".into(),
            );
        }
        // every declared command needs its PASS entry, and the receipt must be made with the same gate.tests list
        // (tests_sha256): a command removed, added or edited after the gate does not count.
        for name in list.iter().map(|t| &t.name).filter(|n| !has_pass(&format!("cmd:{n}"), "cmd")) {
            state = "INCOMPLETE";
            why.push(format!("gate receipt has no PASS for the declared test '{name}' (cmd:{name})"));
        }
        if let Some(list) = &declared {
            let (then, now) = (get("tests_sha256"), gate::tests_hash(list));
            let then = if then.is_empty() { gate::tests_hash(&[]) } else { then };
            if then != now {
                state = "OUTDATED";
                why.push(format!(
                    "gate.tests changed since the gate (receipt {} != config {}) - run gate again",
                    short(&then),
                    short(&now)
                ));
            }
        }
        // the release rules must be the ones the gate ran with; a receipt made before this check (no policy_sha256)
        // does not count either.
        let (then, now) = (get("policy_sha256"), gate::policy_hash(p)?);
        if then.is_empty() {
            state = "OUTDATED";
            why.push("gate receipt has no policy_sha256 (made before the policy check) - run gate again".into());
        } else if then != now {
            state = "OUTDATED";
            why.push(format!(
                "policy keys changed since the gate (receipt {} != config {}) - run gate again",
                short(&then),
                short(&now)
            ));
        }
        for f in files {
            for host in gate::hosts_needed(p, &f.path, &f.full)? {
                if !has_pass(&f.zone_rel, host) {
                    state = "INCOMPLETE";
                    why.push(format!("gate receipt has no {host} PASS for {}", f.zone_rel));
                }
            }
        }
        res.gate_state = state.into();
        res.reasons.append(&mut why);
    }
    res.gate = Some(g);
    Ok(())
}

/// Task-folder zones: the live target must be what it was at the baseline. In-place zones: the zone is the live
/// target, so there is no second copy that could drift.
fn check_live(p: &Project, m: &Manifest, res: &mut Check) {
    if p.in_place() {
        return;
    }
    let Some(live) = res.try_get("live target", cards::target_entries(p, &m.map)) else { return };
    let old = m.baseline.iter().map(|(path, hash)| (path.as_str(), hash.as_str()));
    let mut drift = core::path_list_compare(old, cards::pairs(&live));
    if p.solo() {
        // a target file that already equals its manifest line is not drift: a release that stopped half-way can be run
        // again
        let installed = |d: &Change| d.hash != "-" && m.changes.iter().any(|c| c.path == d.path && c.hash == d.hash);
        drift.retain(|d| !installed(d));
    }
    if !drift.is_empty() {
        let names = first_three(drift.iter().map(|d| d.path.as_str()));
        res.reasons.push(format!("live target changed since baseline.manifest ({names}) - LEAD decides"));
    }
}

fn check_protected(p: &Project, card: &Card, m: &Manifest, res: &mut Check) -> Result<(), QErr> {
    for Change { path, change, .. } in m.changes.iter().filter(|c| p.protected(&c.path)) {
        let state = match cards::covering_entry(path, &card.protected) {
            None => {
                res.reasons.push(format!("protected path changed but not in protected_paths: {path} ({change})"));
                "NOT in protected_paths".into()
            }
            Some(e) if !cards::has_approval(p, e, &card.decisions)? => {
                let who = p.approver()?;
                res.reasons.push(format!(
                    "protected path {path}: no Decisions line with the owner's quoted sentence naming '{e}' (form: - \
                     {who} <dd/MM HH:mm>: \"<sentence>\" -> approves {e})"
                ));
                format!("no {who} sentence for '{e}' in Decisions")
            }
            Some(_) => "ok".into(),
        };
        res.protected.push(format!("{path} ({change}): {state}"));
    }
    Ok(())
}

/// What a release copied to the live targets.
struct Applied {
    /// `(path, hash of the copy or "error: …", equal to the manifest line)`
    files: Vec<(String, String, bool)>,
    not_deleted: Vec<String>,
}

impl Applied {
    fn bad(&self) -> Option<&str> {
        self.files.iter().find(|(_, _, ok)| !ok).map(|(path, _, _)| path.as_str())
    }
}

/// Mode solo + task-folder zones + release.apply: copy every added / changed zone file to its live target and re-hash
/// the copy against the manifest line. Stops at the first mismatch. Never deletes: 'removed' is reported.
fn apply_copy(p: &Project, m: &Manifest) -> Applied {
    let mut done = Applied { files: Vec::new(), not_deleted: Vec::new() };
    for c in &m.changes {
        if c.change == "removed" {
            done.not_deleted.push(c.path.clone());
            continue;
        }
        let copy = || {
            let dest = core::join(&p.root, &c.path);
            let from = m.zone.iter().find(|z| z.path == c.path);
            let data = core::read_bytes(&from.ok_or_else(|| QErr::failed("not in the zone"))?.full)?;
            if let Some(folder) = dest.parent() {
                core::ensure_dir(folder)?;
            }
            std::fs::write(&dest, data).map_err(|e| core::os_error(&e, &dest))?;
            core::sha256_file(&dest)
        };
        let hash = copy().unwrap_or_else(|e| format!("error: {}", e.msg));
        let ok = hash == c.hash;
        done.files.push((c.path.clone(), hash, ok));
        if !ok {
            break;
        }
    }
    done
}

/// `q flow release <card> --if-safe --as LEAD|SOLO [--dry-run]`
pub fn release(p: &Project, card_name: &str, as_: &str, if_safe: bool, dry_run: bool) -> Result<i32, QErr> {
    let solo = p.solo();
    let who = if solo { "SOLO" } else { "LEAD" };
    if !if_safe {
        return refuse(format!(
            "there is no release without --if-safe (use: release <card> --if-safe --as {who} [--dry-run])."
        ));
    }
    if as_.to_uppercase() != who {
        let limit =
            "Limit: --as is logged, not proven - without worktrees a script cannot prove which session calls it.";
        if solo {
            return refuse(format!("mode solo: release is --as SOLO. {limit}"));
        }
        let more = if as_.to_uppercase() == "SOLO" { "; --as SOLO is only for mode solo" } else { "" };
        return refuse(format!("release is LEAD only (--as LEAD){more}. {limit}"));
    }
    let c = cards::get_card(p, card_name)?;
    let r = release_check(p, &c)?;
    let zones = if p.in_place() { "in-place" } else { "task-folder" };
    let apply = solo && !p.in_place() && p.release_apply()?;
    let (digest, policy) = (r.digest(), gate::policy_hash(p)?);
    out(format!(
        "release --if-safe {card_name} {}{DOT} manifest {} {DOT} gate {} {DOT} policy {} {DOT} caller --as {who} \
         (logged, not proven)",
        if dry_run { "(DRY RUN) " } else { "" },
        short(digest),
        r.gate_state,
        short(&policy)
    ));
    let review = r.review.as_ref().filter(|_| !r.waived);
    if solo {
        let by = review.map_or(String::new(), |t| {
            let (name, agent) = (cards::ticket_name(t), cards::verdict_agent(t));
            format!(" {DOT} review {name} by {agent} (logged, not proven)")
        });
        out(format!("  mode solo {DOT} zones {zones}{by}"));
    }
    if r.waived {
        let by = p.approver()?;
        out(format!("  review: waived by {by} (Decisions line \"-> waives review\"; no shared / protected change)"));
    }
    r.notes.iter().for_each(|n| out(format!("  note: {n}")));
    let Some(m) = r.manifest.as_ref().filter(|_| r.reasons.is_empty()) else {
        r.reasons.iter().for_each(|x| out(format!("  - {x}")));
        let more = if dry_run { " (dry run, nothing written)" } else { "; nothing written" };
        return refuse(format!("release --if-safe: {} check(s) failed{more}.", r.reasons.len()));
    };
    if dry_run {
        let n = m.changes.iter().filter(|c| c.change != "removed").count();
        let more = if apply { format!(" A real run copies {n} file(s) to the live target(s).") } else { String::new() };
        out(format!("DRY RUN: all checks pass; nothing written.{more}"));
        return Ok(0);
    }
    let when = core::now();
    let waived =
        if r.waived { format!("; released without review (waived by {})", p.approver()?) } else { String::new() };
    // 0. mode solo: copy the zone to its live target (task-folder zones + release.apply), re-hash, release.json
    let applied = apply.then(|| apply_copy(p, m));
    if solo {
        let review = match review {
            Some(t) => format!("{} {}", cards::ticket_name(t), cards::verdict_agent(t)),
            None => format!("waived by {}", p.approver()?),
        };
        write_receipt(p, &c, &r, applied.as_ref(), &review, &when)?;
    }
    // 1. close the last ticket (open with LEAD / SOLO)
    if let Some(o) = r.open() {
        let mut t = o.clone();
        t.state = "DONE".into();
        t.history.push(Step {
            at: core::now_text(&when),
            by: who.into(),
            state: "DONE".into(),
            note: format!("released at {} (--as {who} logged){waived}", short(digest)),
            ..Step::default()
        });
        cards::save_ticket(&t, false)?;
    }
    // 2. CARD.md: state -> RELEASED + State log line
    let log_line = format!(
        "- {} {} {ARROW} RELEASED {DASH} {who} (release --if-safe, manifest {}{waived}; --as {who} logged, not proven)",
        core::short_time(&when),
        c.state,
        short(digest)
    );
    core::write_text(&c.file, &released_text(&c.text, &log_line), false)?;
    // 3. log.md
    let next = if !solo && !p.in_place() && !r.shared.is_empty() { "DOCS install request" } else { "-" };
    let copied =
        applied.as_ref().map_or(String::new(), |a| format!("; {} file(s) copied and re-hashed", a.files.len()));
    let done = format!("release --if-safe (--as {who}) at {}{waived}{copied}", short(digest));
    let line = cards::checkpoint_line(&when, who, [&done, "-", next, "all release checks passed"]);
    core::add_line(&cards::log_file(&c), &line)?;
    out(format!("OK: {card_name} RELEASED (manifest {digest}){waived}."));
    say_what_is_left(p, card_name, &r, m, applied.as_ref())?;
    board::board_safe(p);
    Ok(0)
}

/// `receipts/release.json` of mode solo. A copy that does not match its manifest line stops the release here.
fn write_receipt(
    p: &Project,
    c: &Card,
    r: &Check,
    applied: Option<&Applied>,
    review: &str,
    when: &PyDt,
) -> Result<(), QErr> {
    let bad = applied.and_then(Applied::bad);
    let file = |(path, hash, ok): &(String, String, bool)| {
        obj! { "path" => path.as_str(), "sha256" => hash.as_str(), "result" => if *ok { "OK" } else { "MISMATCH" } }
    };
    let receipt = obj! {
        "card" => c.name.as_str(),
        "manifest_digest" => r.digest(),
        "policy_sha256" => gate::policy_hash(p)?,
        "mode" => "solo",
        "zones_mode" => if p.in_place() { "in-place" } else { "task-folder" },
        "review" => review,
        "applied" => applied.is_some(),
        "files" => applied.map(|a| a.files.iter().map(file).collect::<Vec<Value>>()).unwrap_or_default(),
        "not_deleted" => applied.map(|a| a.not_deleted.clone()).unwrap_or_default(),
        "result" => if bad.is_some() { "FAIL" } else { "PASS" },
        "by" => "SOLO",
        "at" => core::now_text(when),
    };
    let folder = c.dir.join("receipts");
    core::ensure_dir(&folder)?;
    core::write_text(&folder.join("release.json"), &(core::to_json(&receipt) + "\n"), false)?;
    let (Some(bad), Some(a)) = (bad, applied) else { return Ok(()) };
    let n = a.files.len();
    core::add_line(
        &cards::log_file(c),
        &format!(
            "- {} SOLO release --if-safe stopped: re-hash mismatch at {bad} ({n} file(s) touched; card not RELEASED)",
            core::short_time(when)
        ),
    )?;
    fail(format!(
        "release stopped: the copy of '{bad}' does not match its manifest line (zone changed during the release, or \
         the copy failed). {n} file(s) touched - see {}/{}/receipts/release.json. Card NOT released: fix by hand, run \
         gate and review again.",
        p.rel("cards")?,
        c.name
    ))
}

/// CARD.md with `state: RELEASED` in the front matter and `log_line` at the end of the section State log (made when it
/// is missing). The newlines of the file stay.
fn released_text(t: &str, log_line: &str) -> String {
    let nl = if t.contains("\r\n") { "\r\n" } else { "\n" };
    let end = t.get(3..).and_then(|x| x.find(&format!("{nl}---"))).map_or(t.len(), |at| at + 3);
    let (front, body) = t.split_at(end);
    let front = STATE_LINE.get().map_or_else(|| front.to_owned(), |r| r.sub_fn(front, 0, |_| "state: RELEASED".into()));
    let t = front + body;
    let mut lines: Vec<&str> = t.split(nl).collect();
    let is = |r: &StaticRe, l: &str| r.get().is_some_and(|r| r.match_start(l).is_some());
    match lines.iter().position(|l| is(&STATE_LOG, l)) {
        None => lines.extend(["", "## State log", log_line]),
        Some(head) => {
            let next = lines.iter().skip(head + 1).position(|l| is(&ANY_HEADING, l));
            let section = lines.get(head + 1..next.map_or(lines.len(), |n| head + 1 + n)).unwrap_or_default();
            let used = section.iter().rposition(|l| !text::strip(l).is_empty()).map_or(0, |n| n + 1);
            lines.insert(head + 1 + used, log_line);
        }
    }
    lines.join(nl)
}

/// The last lines of a release: what was copied, or what somebody still has to install.
fn say_what_is_left(
    p: &Project,
    card_name: &str,
    r: &Check,
    m: &Manifest,
    applied: Option<&Applied>,
) -> Result<(), QErr> {
    let cards_rel = p.rel("cards")?;
    let receipt = format!("receipt {cards_rel}/{card_name}/receipts/release.json");
    let targets: Vec<String> = m.map.iter().map(|z| format!("{} {ARROW} {}", z.zone, z.target)).collect();
    let targets = targets.join("; ");
    if let Some(a) = applied {
        out(format!(
            "applied: {} file(s) copied to the live target(s) and re-hashed (all match) {DOT} {receipt}",
            a.files.len()
        ));
        for x in &a.not_deleted {
            out(format!("  not deleted (removed in the manifest; delete by hand if intended): {x}"));
        }
    } else if p.solo() && p.in_place() {
        out(format!("in-place zones: nothing to copy (the reviewed files are the live files) {DOT} {receipt}"));
    } else if p.solo() {
        out(format!(
            "release.apply is false: nothing copied. Copy by hand and re-hash against the manifest: {targets}"
        ));
    } else if p.in_place() {
        out("in-place zones: nothing to install (the reviewed files are the live files).");
    } else if !r.shared.is_empty() {
        let count = |k: &str| r.shared.iter().filter(|x| x.change == k).count();
        out("");
        out("--- install request for DOCS (shared / protected paths; DOCS installs and re-hashes) ---");
        out(format!("install card {card_name}"));
        out(format!("Type: install {DOT} Card: {cards_rel}/{card_name}/CARD.md {DOT} Manifest digest: {}", m.digest));
        out(format!("Source {ARROW} target: {targets}"));
        out("Content:");
        out(format!(
            "- install the frozen manifest {} ({} added, {} changed, {} removed; lines in the REVIEW ticket {}); \
             after copying, re-hash the targets - every line must match, else stop",
            m.digest,
            count("added"),
            count("changed"),
            count("removed"),
            r.review.as_ref().map_or(DASH.into(), cards::ticket_name)
        ));
        r.shared.iter().for_each(|x| out(format!("  {}  {}", x.hash, x.path)));
    }
    Ok(())
}

/// One suggested next step.
fn next_step(p: &Project, card: &Card, r: &Check, has_baseline: bool) -> Result<String, QErr> {
    if cards::is_closed(&card.state) {
        return Ok(format!("none (card {})", card.state));
    }
    if p.solo() { next_solo(p, &card.name, r, has_baseline) } else { next_multi(p, &card.name, r, has_baseline) }
}

/// The frozen digest of a REVIEW ticket differs from the current one.
fn is_outdated(t: &Ticket, r: &Check) -> bool {
    cards::t_to(t) == "REVIEW"
        && !t.manifest_digest.is_empty()
        && r.manifest.is_some()
        && r.digest() != t.manifest_digest
}

fn next_solo(p: &Project, cn: &str, r: &Check, has_baseline: bool) -> Result<String, QErr> {
    if !has_baseline {
        return Ok(format!("manifest {cn} --baseline --as SOLO (before the first change)"));
    }
    let Some(why) = r.reasons.first() else {
        let more = if r.waived { format!(" (review waived by {})", p.approver()?) } else { String::new() };
        return Ok(format!("release {cn} --if-safe --as SOLO{more}"));
    };
    if let Some(o) = r.open() {
        let (n, to) = (cards::ticket_name(o), cards::t_to(o));
        if is_outdated(o, r) {
            return Ok(format!(
                "{n} is OUTDATED (files changed after the freeze): ticket done {cn} --as SOLO --note 'OUTDATED ...', \
                 then gate and a new ticket send --to REVIEW"
            ));
        }
        if to == "REVIEW" && cards::t_state(o) != "ACCEPTED" {
            return Ok(format!(
                "independent sub-agent reviews manifest {}; then ticket accept {cn} --as SOLO",
                short(&o.manifest_digest)
            ));
        }
        if to == "REVIEW" {
            return Ok(format!(
                "review done {cn} --as SOLO --agent 'subagent:<model>' --note 'PASS ...' --report <file> (or FAIL ...) with the \
                 sub-agent's verdict"
            ));
        }
        if to != "SOLO" && to != "LEAD" {
            return Ok(format!("finish {} on {n}, then ticket done {cn} --as SOLO", cards::t_phase(o)));
        }
    }
    if !r.start.is_empty() {
        return Ok(format!("{} (see the reasons above)", r.start));
    }
    let failed = |t: &&Ticket| cards::verdict(t) == "FAIL" && r.manifest.is_some() && r.digest() == t.manifest_digest;
    if let Some(t) = r.review.as_ref().filter(failed) {
        return Ok(format!(
            "fix the findings of {}, then review start {cn} --as SOLO",
            cards::ticket_name(t)
        ));
    }
    Ok(format!("review start {cn} --as SOLO ({why})"))
}

fn next_multi(p: &Project, cn: &str, r: &Check, has_baseline: bool) -> Result<String, QErr> {
    if !has_baseline {
        return Ok(format!("BUILD: manifest {cn} --baseline --as BUILD (BUILD start)"));
    }
    let why = r.reasons.first();
    if r.waived && why.is_none() {
        return Ok(format!("LEAD: release {cn} --if-safe --as LEAD (review waived by {})", p.approver()?));
    }
    if let Some(o) = r.open() {
        let (n, to, frozen) = (cards::ticket_name(o), cards::t_to(o), short(&o.manifest_digest));
        // the OUTDATED hint comes first, for every open state (SENT and ON-HOLD too)
        if is_outdated(o, r) {
            return Ok(format!(
                "REVIEW (or LEAD): {n} is OUTDATED (frozen {frozen}, current {}) - ticket done --note 'OUTDATED ...', \
                 then LEAD sends a new frozen ticket",
                short(r.digest())
            ));
        }
        return Ok(match (cards::t_state(o).as_str(), to.as_str(), why) {
            ("SENT", ..) => format!("{to}: ticket accept {cn} --as {to}  ({n})", to = o.to),
            ("ON-HOLD", ..) => format!("{} / LEAD: resolve the ON-HOLD on {n}", o.to),
            (_, "BUILD", _) => {
                format!("BUILD: finish {}, gate {cn}, ticket done, then ticket send --to REVIEW", cards::t_phase(o))
            }
            (_, "REVIEW", _) => {
                format!(
                    "REVIEW: review manifest {frozen}, then ticket done --note PASS | FAIL | FIX-VERIFIED (a pass with --report <file>)"
                )
            }
            (_, "LEAD", None) => format!("LEAD: release {cn} --if-safe --as LEAD"),
            (_, "LEAD", Some(why)) => format!("LEAD: decide ({why})"),
            _ => format!("{}: finish {} on {n}", o.to, cards::t_phase(o)),
        });
    }
    let Some(why) = why else { return Ok(format!("LEAD: release {cn} --if-safe --as LEAD")) };
    if !r.start.is_empty() {
        return Ok(format!("LEAD: {} (see the reasons above)", r.start));
    }
    if r.review.as_ref().is_some_and(|t| cards::verdict(t) == "FAIL") {
        return Ok("LEAD: send the FIX ticket to BUILD (ticket send --to BUILD --phase FIX)".into());
    }
    if r.gate_state != "PASS" {
        return Ok(format!("BUILD / OPS: gate {cn}"));
    }
    Ok(format!("LEAD: send the next ticket ({why})"))
}

/// The end of `q flow review done`: what a release would refuse now, and the next step. True = nothing.
pub fn ready(p: &Project, card_name: &str) -> Result<bool, QErr> {
    let c = cards::get_card(p, card_name)?;
    let r = release_check(p, &c)?;
    if r.reasons.is_empty() {
        out("Release dry-run: SAFE");
    } else {
        out(format!("Release dry-run: REFUSED ({}) - the verdict is recorded; do not run this command again", r.reasons.len()));
        r.reasons.iter().for_each(|x| out(format!("  - {x}")));
    }
    r.notes.iter().for_each(|n| out(format!("  note: {n}")));
    out(format!("Next: {}", next_step(p, &c, &r, c.dir.join("baseline.manifest").is_file())?));
    Ok(r.reasons.is_empty())
}

/// Read-only: open ticket, manifest digest vs the last frozen ticket, gate state, changed protected paths, the
/// release --if-safe dry-run reasons (same check as release) and one suggested next step. Writes nothing.
pub fn intake(p: &Project, card_name: &str) -> Result<i32, QErr> {
    let c = cards::get_card(p, card_name)?;
    let r = release_check(p, &c)?;
    let or_none = |v: &[String], sep: &str| if v.is_empty() { "none".to_owned() } else { v.join(sep) };
    out(format!(
        "Card {card_name} {DOT} state {} {DOT} risk {} {DOT} protected_paths: {}",
        c.state,
        c.risk,
        or_none(&c.protected, ", ")
    ));
    match r.open() {
        Some(o) => out(format!(
            "Open ticket: {} {} {ARROW} {} {DOT} {} {DOT} {} {DOT} manifest {}",
            cards::ticket_name(o),
            o.from,
            o.to,
            cards::t_phase(o),
            cards::t_state(o),
            short(&o.manifest_digest)
        )),
        None => out(format!("Open ticket: none ({} ticket(s))", r.tickets.len())),
    }
    match &r.manifest {
        Some(m) => {
            let frozen = r.tickets.iter().rev().find(|t| !t.manifest_digest.is_empty());
            let last = frozen.map_or(String::new(), |t| {
                let same = if t.manifest_digest == m.digest { "MATCH" } else { "DIFFERENT" };
                format!(" {DOT} last frozen {} in {}: {same}", short(&t.manifest_digest), cards::ticket_name(t))
            });
            let n = m.lines.len();
            out(format!("Manifest: {} ({n} entr{}){last}", short(&m.digest), if n == 1 { "y" } else { "ies" }));
        }
        None => out("Manifest: not available (see reasons)"),
    }
    let at = r.gate.as_ref().filter(|g| qlib::pyjson::truthy(g)).map_or(String::new(), |g| {
        let get = |key: &str| s(prop(Some(g), key));
        format!(" at {} for {}", get("at"), short(&get("manifest_digest")))
    });
    out(format!("Gate: {}{at}", r.gate_state));
    out(format!("Protected changed: {}", or_none(&r.protected, "; ")));
    if r.reasons.is_empty() {
        out("Release dry-run: SAFE");
    } else {
        out(format!("Release dry-run: REFUSED ({})", r.reasons.len()));
        r.reasons.iter().for_each(|x| out(format!("  - {x}")));
    }
    r.notes.iter().for_each(|n| out(format!("  note: {n}")));
    out(format!("Next: {}", next_step(p, &c, &r, c.dir.join("baseline.manifest").is_file())?));
    Ok(0)
}
