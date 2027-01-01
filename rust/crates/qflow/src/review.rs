//! `q flow review start|done <card> --as SOLO`: the steps around the independent review of mode solo as one command for
//! each side of it. Not in the Python program. Every step is the command of its own name and refuses as it does alone.
//!
//! - `start`: scope-check, gate, ticket send --to REVIEW (freeze), ticket accept.
//! - `done`: scope-check (a pass only), ticket done with the verdict, then the checks of `release --dry-run`.
//!
//! One rule is stricter than in the single commands: a file outside the zones stops the command until `--outside`
//! says why it is there; the reason goes into the ticket.

use crate::cards::{self, Card, Ticket};
use crate::core::{self, Name, Project, out, refuse, short, to_name};
use crate::scope;
use crate::{gate, release, ticket};
use qlib::err::QErr;

/// The words of `q flow review`.
#[derive(Debug, Clone, Default)]
pub struct Opts<'a> {
    pub as_: &'a str,
    pub note: &'a str,
    pub agent: &'a str,
    pub report: &'a str,
    pub outside: &'a str,
}

/// At most this many changed files are printed for the brief.
const FILES: usize = 25;

pub fn review(p: &Project, action: &str, card_name: &str, o: &Opts) -> Result<i32, QErr> {
    if !p.solo() {
        return refuse(
            "review joins the steps of mode solo. In mode multi each role does its own: gate, ticket send, ticket \
             accept, ticket done.",
        );
    }
    if p.assert_role(o.as_, "--as")? != "SOLO" {
        return refuse("review is --as SOLO.");
    }
    let card = cards::get_card(p, card_name)?;
    if cards::is_closed(&card.state) {
        return refuse(format!("card '{card_name}' is {}.", card.state));
    }
    match action {
        "start" => start(p, &card, o),
        "done" => done(p, &card, o),
        _ => refuse("action must be start or done (q flow review --help)."),
    }
}

/// The note of the ticket with the reason for files outside the zones. Refused when there are such files and no reason.
fn scope_note(p: &Project, card: &Card, o: &Opts, note: &str) -> Result<String, QErr> {
    let found = scope::scan(&p.root, &card.name, "", false)?;
    found.screen_lines("").iter().for_each(out);
    if found.count() == 0 {
        return Ok(note.to_owned());
    }
    let why = core::one_line(o.outside);
    if why.is_empty() {
        return refuse(
            "files outside the zones: put them into the zones of the card, take the change back, or say why they are \
             there with --outside \"<why>\" (it goes into the ticket). Nothing was written.",
        );
    }
    Ok(format!("{note}{}outside the zones ({} file(s)): {why}", if note.is_empty() { "" } else { " - " }, found.count()))
}

fn send_phase(tickets: &[Ticket]) -> &'static str {
    let last = tickets.iter().rev().find(|t| cards::t_to(t) == "REVIEW" && cards::verdict(t) != "OUTDATED");
    if last.is_some_and(|t| cards::verdict(t) == "FAIL") { "VERIFY-FIX" } else { "REVIEW" }
}

fn start(p: &Project, card: &Card, o: &Opts) -> Result<i32, QErr> {
    let (name, tickets) = (card.name.as_str(), cards::get_tickets(card)?);
    if let Some(t) = cards::open_ticket(&tickets) {
        return refuse(format!(
            "{} is still open ({}, turn {}); q flow intake {name} names the next step.",
            cards::ticket_name(t),
            t.state,
            t.to
        ));
    }
    let note = scope_note(p, card, o, &core::one_line(o.note))?;
    let code = gate::gate(p, name, o.as_, None)?;
    if code != 0 {
        out("review start stopped: the gate is not PASS; no ticket was sent.");
        return Ok(code);
    }
    let phase = send_phase(&tickets);
    let send = ticket::Opts { as_: o.as_, to: "REVIEW", phase, note: &note, joined: true, ..ticket::Opts::default() };
    ticket::ticket(p, "send", name, &send)?;
    ticket::ticket(p, "accept", name, &ticket::Opts { as_: o.as_, joined: true, ..ticket::Opts::default() })?;
    let m = cards::get_manifest(p, card)?;
    let folder = format!("{}/{name}", p.rel("cards")?);
    out(format!("For the brief: card {folder}/CARD.md, manifest {}, changed files:", short(&m.digest)));
    m.changes.iter().take(FILES).for_each(|c| out(format!("  {} {}", c.change, c.path)));
    if m.changes.len() > FILES {
        out(format!("  ... {} more; full list: q flow manifest {name}", m.changes.len() - FILES));
    }
    let n = (1..).find(|n| !core::lexists(&card.dir.join(format!("receipts/review-{n:02}.md")))).unwrap_or(1);
    let file = format!("receipts/review-{n:02}.md");
    let pass = if phase == "VERIFY-FIX" { "FIX-VERIFIED" } else { "PASS" };
    out(format!(
        "Next: a read-only sub-agent reviews these files; save its answer unchanged as {folder}/{file}; then \
         q flow review done {name} --as SOLO --agent 'subagent:<model>' --report {file} --note '{pass} ...' (or 'FAIL ...')"
    ));
    Ok(0)
}

fn done(p: &Project, card: &Card, o: &Opts) -> Result<i32, QErr> {
    let note = core::one_line(o.note);
    let word = core::first_word(&note).and_then(|(a, b)| note.get(a..b)).unwrap_or("");
    let pass = ["PASS", "FIX-VERIFIED"].contains(&to_name(Name::Verdict, word).as_str());
    let note = if pass { scope_note(p, card, o, &note)? } else { note };
    let close = ticket::Opts { as_: o.as_, note: &note, agent: o.agent, report: o.report, ..ticket::Opts::default() };
    ticket::ticket(p, "done", &card.name, &close)?;
    let ready = release::ready(p, &card.name)?;
    Ok(i32::from(pass && !ready))
}
