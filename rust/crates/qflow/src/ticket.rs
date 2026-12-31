//! Port of plugins/q-flow/scripts/cardflow/ticket.py @c57585b507e2.
//!
//! Tickets (send / accept / done / hold / takeover), checkpoint lines and the manifest command.
//!
//! One open ticket per card; only the receiver changes a ticket. A send to REVIEW (or --freeze) freezes the manifest:
//! manifest_digest + manifest lines go into the ticket. REVIEW closes with --note PASS | FAIL | FIX-VERIFIED and only
//! at the frozen digest (else OUTDATED, no verdict). Mode solo: --as SOLO does every step and --to may be the sender's
//! own role; a REVIEW verdict needs --agent 'subagent:<model>' (logged, not proven). Mode multi: SOLO is refused.

use crate::cards::{self, Card, FileEntry, Step, Ticket};
use crate::core::{
    self, ARROW, DASH, DOT, Name, PHASES, Project, VERDICTS, one_line, out, prop, refuse, s, short, to_name, warn,
};
use crate::skills::{AGENT_RUNS, opened};
use crate::{baseline, board, gate, report};
use qlib::err::QErr;
use qlib::pyjson::{Value, truthy};
use qlib::text;
use qlib::time::PyDt;

const ACTIONS: &[&str] = &["send", "accept", "done", "hold", "takeover"];

/// The options of `q flow ticket`.
#[derive(Debug, Clone, Default)]
pub struct Opts<'a> {
    pub as_: &'a str,
    pub to: &'a str,
    pub phase: &'a str,
    pub note: &'a str,
    pub agent: &'a str,
    pub session: &'a str,
    pub report: &'a str,
    pub freeze: bool,
    pub session_map: &'a str,
    /// Called by `q flow review`, which prints the next step itself.
    pub joined: bool,
}

/// A card without an open ticket (often: the first ticket H-01 was never sent) -> say which command opens one.
fn no_ticket_hint(card: &str) -> String {
    format!(" - LEAD sends a ticket first: q flow ticket send {card} --as LEAD --to <ROLE> --phase <PHASE>")
}

/// `{ "<ROLE>": { "title": …, "id": … } }` of this machine; `None` when there is none or it cannot be read.
fn read_session_map(p: &Project, map_file: &str) -> Option<Value> {
    let file = if map_file.is_empty() {
        let slashed = s(p.get("session_map_file")).replace('\\', "/");
        let rel = text::strip(&slashed).trim_matches('/');
        if rel.is_empty() {
            return None;
        }
        if rel.contains(':') || rel.split('/').any(|x| x == "..") {
            warn(format!(
                "session_map_file '{rel}' must be a relative path inside the project - paste the bell by hand."
            ));
            return None;
        }
        core::join(&p.root, rel)
    } else {
        map_file.into()
    };
    if !file.is_file() {
        return None;
    }
    let map = core::read_json(&file);
    if map.is_err() {
        warn(format!("session map unreadable ({}) - paste the bell by hand.", file.display()));
    }
    map.ok()
}

fn bell(p: &Project, t: &Ticket, session: &str, when: &PyDt) -> Result<[String; 4], QErr> {
    let (n, c, cards_rel) = (cards::ticket_name(t), &t.card, p.rel("cards")?);
    Ok([
        format!("[TICKET {c} {n}] {} {ARROW} {} {DOT} {}", t.from, t.to, cards::t_phase(t)),
        format!("Card: {cards_rel}/{c}/CARD.md (Takeover)"),
        format!("Ticket: {cards_rel}/{c}/handoff/{n}.json {DOT} manifest {}", short(&t.manifest_digest)),
        format!("Sent {} by {session}", core::short_time(when)),
    ])
}

/// The words of one ticket command after the common checks.
struct Request<'a> {
    card: Card,
    role: &'static str,
    note: String,
    agent: String,
    session: String,
    when: PyDt,
    /// Mode solo: SOLO does every step (it passes every turn check) and a ticket may go to the sender's own role.
    wild: bool,
    opts: &'a Opts<'a>,
}

/// `q flow ticket <action> <card> …`
pub fn ticket(p: &Project, action: &str, card_name: &str, o: &Opts) -> Result<i32, QErr> {
    let action = action.to_lowercase();
    if !ACTIONS.contains(&action.as_str()) {
        return refuse(format!("action must be one of {}.", ACTIONS.join(" | ")));
    }
    let role = p.assert_role(o.as_, "--as")?;
    let card = cards::get_card(p, card_name)?;
    if cards::is_closed(&card.state) {
        return refuse(format!("card '{card_name}' is {}.", card.state));
    }
    let [note, agent, session] = [o.note, o.agent, o.session].map(one_line);
    core::assert_clean_text(&[&note, &agent, &session])?;
    let tickets = cards::get_tickets(&card)?;
    let wild = p.solo() && role == "SOLO";
    let r = Request { card, role, note, agent, session, when: core::now(), wild, opts: o };
    if action == "send" {
        send(p, r, &tickets)?
    } else {
        change(p, r, &tickets, &action)?
    }
    board::board_safe(p);
    Ok(0)
}

fn send(p: &Project, r: Request, tickets: &[Ticket]) -> Result<(), QErr> {
    let (role, solo) = (r.role, p.solo());
    if let Some(o) = cards::open_ticket(tickets) {
        return refuse(format!(
            "{} is still open ({}, turn {}) - one open ticket per card; the holder closes it first (ticket done).",
            cards::ticket_name(o),
            o.state,
            o.to
        ));
    }
    match tickets.last() {
        Some(last) if role != cards::t_to(last) && role != "LEAD" && !r.wild => {
            return refuse(format!(
                "not {role}'s turn to send (last ticket {} went to {}; LEAD may always send).",
                cards::ticket_name(last),
                last.to
            ));
        }
        None if role != "LEAD" && !r.wild => {
            let more = if solo { " (mode solo: or by SOLO)" } else { "" };
            return refuse(format!("the first ticket of a card is sent by LEAD{more}."));
        }
        _ => {}
    }
    let to = p.assert_role(r.opts.to, "--to")?;
    if to == role && !solo {
        return refuse("--to must be another role (a ticket to the own role is only for mode solo).");
    }
    let phase = to_name(Name::Phase, &r.opts.phase.to_uppercase());
    if !PHASES.contains(&phase.as_str()) {
        return refuse(format!(
            "--phase must be one of {} (old names P1, GATE, FIXES, VERIFY are still read).",
            PHASES.join(", ")
        ));
    }
    let frozen = if r.opts.freeze || to == "REVIEW" { Some(cards::get_manifest(p, &r.card)?) } else { None };
    let n = tickets.last().map_or(1, |t| t.n + 1);
    let folder = r.card.dir.join("handoff");
    core::ensure_dir(&folder)?;
    let t = Ticket {
        card: r.card.name.clone(),
        n,
        from: role.into(),
        to: to.into(),
        phase: phase.clone(),
        manifest_digest: frozen.as_ref().map(|m| m.digest.clone()).unwrap_or_default(),
        manifest: frozen.as_ref().map(|m| m.lines.clone()),
        state: "SENT".into(),
        agent: r.agent,
        history: vec![Step {
            at: core::now_text(&r.when),
            by: role.into(),
            state: "SENT".into(),
            note: r.note,
            ..Step::default()
        }],
        file: folder.join(format!("H-{n:02}.json")),
    };
    // never over another ticket: of two sends at the same time one fails here
    cards::save_ticket(&t, true)?;
    let map = read_session_map(p, r.opts.session_map);
    let entry = |role: &str, key: &str| prop(prop(map.as_ref(), role), key).filter(|v| truthy(v)).map(core::sv);
    let session =
        if r.session.is_empty() { entry(role, "title").unwrap_or_else(|| role.to_owned()) } else { r.session };
    let digest = short(&t.manifest_digest);
    let more = frozen.map_or(String::new(), |m| format!(", manifest {digest}, {} line(s)", m.lines.len()));
    out(format!("OK: {} written ({role} {ARROW} {to}, {phase}, SENT{more}).", cards::ticket_name(&t)));
    if solo {
        if to == "REVIEW" && !r.opts.joined {
            out(format!(
                "mode solo: give the frozen manifest {digest} to an independent read-only sub-agent; then ticket \
                 accept, and ticket done --agent 'subagent:<model>' --note 'PASS ...' --report <file> (or FAIL ...)."
            ));
        }
        return Ok(());
    }
    out("");
    bell(p, &t, &session, &r.when)?.iter().for_each(out);
    out("");
    match entry(to, "id") {
        Some(id) => out(format!("Ring (local map, not stored): {} {id}", s(prop(prop(map.as_ref(), to), "title")))),
        None => out(format!("Ring: no local session map entry for {to} - paste the 4 bell lines to that session.")),
    }
    Ok(())
}

/// Refuses when the ticket is not in one of the states that the action needs.
fn needs(name: &str, old: &str, states: &[&str], why: &str) -> Result<(), QErr> {
    if states.contains(&old) { Ok(()) } else { refuse(format!("{name} is {old}; {why}.")) }
}

struct Run {
    id: String,
    kind: String,
    at: String,
    /// The skills it opened, as text; empty = none recorded.
    skills: String,
}

/// The newest recorded sub-agent run after the last accept of the ticket. Without the file or a fitting line: `None`;
/// a line that cannot be read is skipped. It shows that a sub-agent ran, not that it did this review.
fn subagent_run(p: &Project, t: &Ticket) -> Option<Run> {
    let taken = |h: &&Step| ["ACCEPTED", "TAKEN-OVER", "TAKEOVER"].contains(&h.state.to_uppercase().as_str());
    let since = core::parse_at(&t.history.iter().rev().find(taken)?.at)?.timestamp();
    let log = core::read_text(&core::join(&p.root, AGENT_RUNS)).ok()?;
    log.lines().rev().find_map(|line| {
        let v = qlib::pyjson::loads(text::strip(line)).ok()?;
        let get = |key: &str| one_line(&s(prop(Some(&v), key)));
        let at = get("at");
        let ended = qlib::time::parse_at(&at)?.timestamp();
        let short = |t: String| text::slice(&t, 0, Some(80)).to_owned();
        (ended >= since).then(|| Run {
            id: short(get("agent_id")),
            kind: short(get("agent_type")),
            at,
            skills: match opened(&v) {
                (names, _) if names.is_empty() => String::new(),
                (names, true) => format!("; skills by its own report: {}", names.join(", ")),
                (names, false) => format!("; skills opened: {}", names.join(", ")),
            },
        })
    })
}

/// `--report <file>` of a PASS: `(path in the project, SHA-256)`. A relative path is read from the card folder, then from
/// the project root. The file proves no review; it gives the approver the text that the verdict rests on.
fn review_report(p: &Project, r: &Request, tickets: &[Ticket]) -> Result<(String, String), QErr> {
    let given = text::strip(r.opts.report);
    if given.is_empty() {
        return refuse(
            "a PASS or FIX-VERIFIED needs --report <file>: save the reviewer's answer unchanged, e.g. as \
             receipts/review-01.md in the card folder. Nothing was written.",
        );
    }
    let inside = std::path::Path::new(given).strip_prefix(&p.root).ok().map(|x| x.to_string_lossy().into_owned());
    let slashed = inside.as_deref().unwrap_or(given).replace('\\', "/");
    if slashed.starts_with('/') || slashed.contains(':') || slashed.split('/').any(|x| x == "..") {
        return refuse(format!("--report '{given}' must be a file inside the project."));
    }
    let card = format!("{}/{}", p.rel("cards")?, r.card.name);
    let slashed = qlib::fs::normpath(&slashed).replace('\\', "/");
    let mut paths = vec![format!("{card}/{slashed}"), slashed];
    if inside.is_some() {
        paths.remove(0);
    }
    let Some((rel, full)) =
        paths.into_iter().map(|x| (core::join(&p.root, &x), x)).find(|(f, _)| f.is_file()).map(|(f, x)| (x, f))
    else {
        return refuse(format!("--report '{given}': no such file in {card}/ or in the project."));
    };
    if full.ancestors().take_while(|d| *d != p.root).any(core::is_link) {
        return refuse(format!("--report '{given}' goes through a link; name the file itself."));
    }
    // a file that the flow writes, or a file under review, is no answer of a reviewer
    let low = rel.to_lowercase();
    let own = low.strip_prefix(&format!("{}/", card.to_lowercase())).is_some_and(|x| {
        ["card.md", "log.md"].contains(&x)
            || ["baseline.", "handoff/", "receipts/gate.", "receipts/release."].iter().any(|s| x.starts_with(s))
    });
    let under =
        |z: &cards::Zone| low == z.zone.to_lowercase() || low.starts_with(&format!("{}/", z.zone.to_lowercase()));
    if own || cards::zone_map(p, &r.card)?.iter().any(under) {
        return refuse(format!(
            "--report '{given}' is a file of the card or of its zones, not the answer of a reviewer; save the answer as a \
             file of its own."
        ));
    }
    let body = core::read_text(&full)?;
    if text::strip(&body).is_empty() {
        return refuse(format!("--report '{given}' is empty."));
    }
    let read = report::read(&body)?;
    if !read.against.is_empty() {
        return refuse(format!(
            "--report '{given}' does not carry a pass: {}. Close the ticket with --note 'FAIL ...' and fix it, or save \
             the full answer of the reviewer; a review without file:line is run again. If the line means something else, \
             ask the reviewer for a new answer with one clear state for each item and the last line PASS; do not edit the \
             report. Nothing was written.",
            read.against.join("; ")
        ));
    }
    read.notes.iter().for_each(|n| warn(format!("--report '{given}': {n}.")));
    let sha = core::sha256_file(&full)?;
    if let Some(t) = tickets.iter().find(|t| cards::verdict_report(t).1 == sha) {
        return refuse(format!(
            "--report '{given}' is already the report of {}; each review has its own answer.",
            cards::ticket_name(t)
        ));
    }
    Ok((rel, sha))
}

fn change(p: &Project, r: Request, tickets: &[Ticket], action: &str) -> Result<(), QErr> {
    let (role, card_name) = (r.role, &r.card.name);
    let Some(o) = cards::open_ticket(tickets) else {
        return refuse(format!("no open ticket on card '{card_name}'{}.", no_ticket_hint(card_name)));
    };
    let (name, to, old) = (cards::ticket_name(o), cards::t_to(o), cards::t_state(o));
    let first_word = |t: &str| core::first_word(t).and_then(|(a, b)| t.get(a..b)).unwrap_or("").to_owned();
    // a REVIEW ticket whose frozen manifest no longer matches the zone can be closed with a note starting OUTDATED
    // (old: STALE; no verdict) by REVIEW, or by LEAD as fallback when REVIEW is gone.
    let outdated = action == "done" && to == "REVIEW" && ["STALE", "OUTDATED"].contains(&first_word(&r.note).as_str());
    if role != to && !r.wild && !(outdated && role == "LEAD") {
        return refuse(format!("only the receiver ({}) changes {name}; {role} cannot {action} it.", o.to));
    }
    let frozen = short(&o.manifest_digest);
    let (mut closed, mut verdict_by) = (String::new(), "");
    let mut report = (String::new(), String::new());
    let mut run = None;
    let new = match action {
        "accept" => {
            needs(&name, &old, &["SENT", "ON-HOLD", "TAKEN-OVER"], "accept needs SENT, ON-HOLD or TAKEN-OVER")?;
            "ACCEPTED"
        }
        "done" if outdated => {
            // no verdict - only when the current manifest really differs from the frozen one
            needs(
                &name,
                &old,
                &["SENT", "ACCEPTED", "ON-HOLD", "TAKEN-OVER"],
                "an OUTDATED close needs SENT, ACCEPTED, ON-HOLD or TAKEN-OVER",
            )?;
            let m = cards::get_manifest(p, &r.card)?;
            if m.digest == o.manifest_digest {
                return refuse(format!(
                    "{name} is not OUTDATED - the current manifest equals the frozen {frozen}; REVIEW closes with \
                     --note starting PASS, FAIL or FIX-VERIFIED."
                ));
            }
            closed = format!("closed OUTDATED at {frozen} (current {})", short(&m.digest));
            "DONE"
        }
        "done" => {
            needs(&name, &old, &["ACCEPTED", "TAKEN-OVER"], "accept it first (done needs ACCEPTED)")?;
            if to == "REVIEW" {
                if !VERDICTS.contains(&to_name(Name::Verdict, &first_word(&r.note)).as_str()) {
                    return refuse(
                        "REVIEW closes with --note starting PASS, FAIL or FIX-VERIFIED (old NG / FIXES_VERIFIED are \
                         read too; OUTDATED when the zone changed after the freeze).",
                    );
                }
                let m = cards::get_manifest(p, &r.card)?;
                if m.digest != o.manifest_digest {
                    return refuse(format!(
                        "OUTDATED review - current manifest {} differs from the frozen {frozen} in {name}; close it \
                         with --note 'OUTDATED ...' (no verdict), then send a new frozen ticket.",
                        short(&m.digest)
                    ));
                }
                // mode solo: the verdict comes from an independent read-only sub-agent and names it
                if p.solo() && !core::is_subagent(&r.agent) {
                    return refuse(
                        "mode solo: a REVIEW verdict is recorded with --agent 'subagent:<model>' (the independent \
                         read-only sub-agent that reviewed the frozen manifest). The session that built the change \
                         does not review it. Without a review: the approver's Decisions line '... -> waives review'.",
                    );
                }
                // release takes PASS and FIX-VERIFIED alike, so both need the report that they rest on
                if to_name(Name::Verdict, &first_word(&r.note)) != "FAIL" {
                    report = review_report(p, &r, tickets)?;
                }
                if core::is_subagent(&r.agent) {
                    run = subagent_run(p, o);
                }
                verdict_by = &r.agent;
            }
            "DONE"
        }
        "hold" => {
            needs(&name, &old, &["SENT", "ACCEPTED", "TAKEN-OVER"], "hold needs SENT, ACCEPTED or TAKEN-OVER")?;
            if r.note.is_empty() {
                return refuse("hold needs --note (why).");
            }
            "ON-HOLD"
        }
        _ => {
            needs(&name, &old, &["SENT", "ACCEPTED", "ON-HOLD"], "takeover needs SENT, ACCEPTED or ON-HOLD")?;
            if r.session.is_empty() {
                return refuse("takeover needs --session <new session title>.");
            }
            "TAKEN-OVER"
        }
    };
    let takeover = new == "TAKEN-OVER";
    let digest_now = if takeover {
        cards::get_manifest(p, &r.card).map_or_else(|_| o.manifest_digest.clone(), |m| m.digest)
    } else {
        String::new()
    };
    let mut note = r.note.clone();
    if takeover && note.is_empty() {
        note = format!("{} took over", r.session);
    }
    // write the new name: an old first word (NG, FIXES_VERIFIED, STALE) of a REVIEW close becomes the new one
    if action == "done"
        && to == "REVIEW"
        && let Some((a, b)) = core::first_word(&note)
    {
        let word = to_name(Name::Verdict, note.get(a..b).unwrap_or(""));
        note.replace_range(a..b, &word);
    }
    if !closed.is_empty() {
        note = format!("{note} - {closed}");
    }
    let mut t = o.clone();
    t.history.push(Step {
        at: core::now_text(&r.when),
        by: role.into(),
        state: new.into(),
        note,
        agent: r.agent.clone(),
        report: report.0,
        report_sha256: report.1,
        run_id: run.as_ref().map_or_else(String::new, |r: &Run| r.id.clone()),
        run_type: run.as_ref().map_or_else(String::new, |r| r.kind.clone()),
    });
    t.state = new.into();
    cards::save_ticket(&t, false)?;
    let more = if closed.is_empty() { String::new() } else { format!(", {closed} - no verdict") };
    out(format!("OK: {name} {old} {ARROW} {new} ({role}){more}."));
    if !verdict_by.is_empty() {
        out(format!("review verdict by {verdict_by} (logged, not proven: a script cannot prove who reviewed)."));
        if core::is_subagent(verdict_by) {
            out(match &run {
                Some(r) => format!("agent log: a sub-agent ({}) ended at {} after the accept{} (a log, no proof of the review).", r.kind, r.at, r.skills),
                None => format!(
                    "agent log: no sub-agent run since the accept in {AGENT_RUNS} (the hook is not installed, or \
                     no sub-agent ran)."
                ),
            });
        }
    }
    let (log, at) = (cards::log_file(&r.card), core::short_time(&r.when));
    if !closed.is_empty() {
        core::add_line(&log, &format!("- {at} {role} {name} {closed} (no verdict)"))?;
        out(format!(
            "log.md: OUTDATED line appended. Next: LEAD (or {role}) sends a new ticket, e.g. ticket send --to REVIEW \
             --freeze at the current manifest."
        ));
    }
    if takeover {
        let digest = if digest_now.is_empty() { DASH } else { &digest_now };
        core::add_line(&log, &format!("- {at} {} as {role} took over {card_name} at {digest}", r.session))?;
        out("log.md: takeover line appended.");
    }
    Ok(())
}

/// Appends ONE line to `<cards>/<card>/log.md`. Refused when --as is not the turn holder of the open ticket; with no
/// open ticket only LEAD may write (mode solo: SOLO writes at any time). texts = done, doing, next, check.
pub fn checkpoint(p: &Project, card_name: &str, as_: &str, texts: [&str; 4]) -> Result<i32, QErr> {
    let role = p.assert_role(as_, "--as")?;
    let texts = texts.map(one_line);
    if let Some((key, _)) = ["done", "doing", "next", "check"].iter().zip(&texts).find(|(_, v)| v.is_empty()) {
        return refuse(format!("--{key} is required (use '-' when there is nothing)."));
    }
    let texts = texts.each_ref().map(String::as_str);
    core::assert_clean_text(&texts)?;
    let c = cards::get_card(p, card_name)?;
    let tickets = cards::get_tickets(&c)?;
    let wild = p.solo() && role == "SOLO";
    match cards::open_ticket(&tickets) {
        Some(o) if role != cards::t_to(o) && !wild => {
            return refuse(format!(
                "turn holder is {} ({} {}); {role} cannot write a checkpoint now.",
                o.to,
                cards::ticket_name(o),
                o.state
            ));
        }
        None if role != "LEAD" && !wild => {
            return refuse(format!(
                "no open ticket on '{card_name}' - only LEAD writes a checkpoint now (card start / close){}.",
                no_ticket_hint(card_name)
            ));
        }
        _ => {}
    }
    let line = cards::checkpoint_line(&core::now(), role, texts);
    core::add_line(&cards::log_file(&c), &line)?;
    out("OK: log.md + 1 line");
    out(line);
    board::board_safe(p);
    Ok(0)
}

/// Prints the manifest (added / changed / removed vs baseline.manifest) and its digest; --baseline writes
/// baseline.manifest from the live targets (write-once; the turn holder at BUILD start, or SOLO).
pub fn manifest(p: &Project, card_name: &str, baseline: bool, keep_copy: bool, as_: &str) -> Result<i32, QErr> {
    if keep_copy && !baseline {
        return refuse("--keep-copy goes with --baseline: the copy is made at the start of the change.");
    }
    let c = cards::get_card(p, card_name)?;
    if baseline {
        return write_baseline(p, &c, keep_copy, as_);
    }
    let m = cards::get_manifest(p, &c)?;
    m.lines.iter().for_each(out);
    out("---");
    out(format!("digest: {}", m.digest));
    let count = |k: &str| m.changes.iter().filter(|c| c.change == k).count();
    let zones: Vec<String> = m.map.iter().map(|z| format!("{} {ARROW} {}", z.zone, z.target)).collect();
    out(format!(
        "entries: {} (added {}, changed {}, removed {}) {DOT} zone files: {} {DOT} zones: {}",
        m.lines.len(),
        count("added"),
        count("changed"),
        count("removed"),
        m.zone.len(),
        zones.join("; ")
    ));
    let protected: Vec<String> =
        m.changes.iter().filter(|c| p.protected(&c.path)).map(|c| format!("{} ({})", c.path, c.change)).collect();
    out(format!("protected: {}", if protected.is_empty() { "none".into() } else { protected.join(", ") }));
    Ok(0)
}

fn write_baseline(p: &Project, c: &Card, keep_copy: bool, as_: &str) -> Result<i32, QErr> {
    let role = p.assert_role(as_, "--as")?;
    let tickets = cards::get_tickets(c)?;
    let open = cards::open_ticket(&tickets);
    // mode solo: SOLO writes the baseline before the first change; no ticket is needed for it
    let wild = p.solo() && role == "SOLO";
    if !wild && open.is_none_or(|o| cards::t_to(o) != role) {
        return refuse(format!(
            "baseline is written by the turn holder at BUILD start (open ticket holder: {}).",
            open.map_or("none", |o| &o.to)
        ));
    }
    let f = c.dir.join("baseline.manifest");
    if f.exists() {
        return refuse(
            "baseline.manifest exists and is write-once; a new baseline needs a Decisions line in the card and is \
             done by hand.",
        );
    }
    let map = cards::zone_map(p, c)?;
    let live = cards::target_entries(p, &map)?;
    let sorted = core::path_list_compare([], cards::pairs(&live));
    let lines = cards::manifest_lines(sorted.iter().map(|c| (c.path.as_str(), c.hash.as_str())));
    let copied = if keep_copy { Some(baseline::keep_copy(c, &live)?) } else { None };
    let dirty = baseline::dirty(p, &map);
    baseline::write_rules(p, c, &dirty)?;
    core::write_text(&f, &cards::manifest_text(&lines), true)?;
    let targets: Vec<&str> = map.iter().map(|m| m.target.as_str()).collect();
    out(format!("OK: baseline.manifest written ({} live target file(s): {}).", lines.len(), targets.join(", ")));
    let files: Vec<FileEntry> = live.into_iter().chain(cards::zone_entries(p, &map).unwrap_or_default()).collect();
    if gate::gate_tests(p)?.is_empty() && gate::test_files(&files).is_empty() {
        warn(format!(
            "no test yet: gate.tests is empty and the zones hold no test_*.py or *.Tests.ps1, so the gate will FAIL. Add \
             a test file inside the zones with the change; or, before the first edit, put the project's test command \
             into gate.tests, remove baseline.manifest of the card and write the baseline again. A command added to \
             gate.tests later needs the approver's line -> approves {}.",
            core::CFG_REL
        ));
    }
    if let Some(n) = copied {
        let folder = format!("{}/{}/{}", p.rel("cards")?, c.name, baseline::COPY_DIR);
        out(format!(
            "copy: {n} file(s) in {folder}/ - copy a file back from there to undo a change; remove the folder by hand."
        ));
    }
    if !dirty.is_empty() {
        let more = if dirty.len() > 5 { ", ..." } else { "" };
        warn(format!(
            "git shows {} changed file(s) in the zones already ({}{more}) - a change made before the baseline is not in \
             the manifest, so gate and review do not see it.",
            dirty.len(),
            dirty.iter().take(5).map(String::as_str).collect::<Vec<_>>().join(", ")
        ));
    }
    Ok(0)
}
