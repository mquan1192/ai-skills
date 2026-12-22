//! Port of plugins/q-flow/scripts/cardflow/cards.py @32a4bfc3df9c (RS-07).
//!
//! Card files, zones, the manifest (versioning without git), tickets and the approver's lines.
//!
//! Manifest = one line `<sha256>  <path>` per file the card adds, changes or removes (removed: hash `-`), sorted by
//! path; digest = SHA-256 of the manifest text (UTF-8, LF, final LF). `baseline.manifest` is written once at BUILD
//! start from the live targets; a missing baseline is never treated as empty.

use crate::core::{
    self, CLOSED, DOT, Name, OPEN_STATES, Project, ROLES, STATES, fail, icontains, ieq, prop, refuse, s, sv, to_name,
};
use qlib::err::QErr;
use qlib::pyjson::{Map, Value};
use qlib::re::{self, Re, StaticRe, flags};
use qlib::time::PyDt;
use qlib::{obj, re_static, text};
use std::path::{Path, PathBuf};

// T-2: `$` is the plain end; every subject is one line without its newline.
re_static!(FIELD, r"^([A-Za-z_]+):\s*(.*)$");
re_static!(COMMENT, r"\s+#.*$");
re_static!(HEADING, r"^##\s+(.+?)\s*$");
re_static!(PART_ZONE, r"^_(m|s)(/|$)", flags::I);
re_static!(BASELINE, r"^([0-9a-f]{64})  (.+)$", flags::I);
re_static!(WAIVED, r"^\s*review waived\b", flags::I);
re_static!(TICKET_FILE, r"^H-(\d{2,})\.json$", flags::I);

/// Static patterns of this module, for the `force_all` test.
pub fn statics() -> Vec<&'static StaticRe> {
    vec![&FIELD, &COMMENT, &HEADING, &PART_ZONE, &BASELINE, &WAIVED, &TICKET_FILE]
}

// ---------------------------------------------------------------- card

/// A front matter value: `key: text` or `key: [a, b]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Field {
    One(String),
    List(Vec<String>),
}

impl Field {
    fn text(&self) -> String {
        match self {
            Field::One(t) => t.clone(),
            Field::List(v) => v.join(" "),
        }
    }
    fn list(&self) -> Vec<String> {
        match self {
            Field::One(t) => vec![t.clone()],
            Field::List(v) => v.clone(),
        }
    }
}

/// The fields of the front matter, keys in lower case, in the order of the file.
#[derive(Debug, Clone, Default)]
pub struct Front(Vec<(String, Field)>);

impl Front {
    /// The last value of a key wins.
    pub fn get(&self, key: &str) -> Option<&Field> {
        self.0.iter().rev().find(|(k, _)| k == key).map(|(_, v)| v)
    }
    pub fn text(&self, key: &str) -> String {
        self.get(key).map(Field::text).unwrap_or_default()
    }
    pub fn list(&self, key: &str) -> Vec<String> {
        self.get(key).map(Field::list).unwrap_or_default()
    }
}

/// One card: `<cards>/<name>/CARD.md`.
#[derive(Debug, Clone)]
pub struct Card {
    pub name: String,
    pub dir: PathBuf,
    pub file: PathBuf,
    pub text: String,
    pub front: Front,
    /// The state under its new name; `state_raw` as written.
    pub state: String,
    pub state_raw: String,
    pub risk: String,
    pub zones: Vec<String>,
    pub protected: Vec<String>,
    /// The lines of the section Decisions.
    pub decisions: Vec<String>,
}

pub fn front_matter(t: &str, file: &Path) -> Result<Front, QErr> {
    let file = file.display();
    let t = t.replace("\r\n", "\n");
    let Some(rest) = t.strip_prefix("---\n") else {
        return refuse(format!("'{file}' has no front matter (--- ... ---)."));
    };
    let Some((head, _)) = rest.split_once("\n---") else {
        return refuse(format!("'{file}' front matter is not closed."));
    };
    let mut data = Vec::new();
    for line in head.split('\n') {
        let Some(m) = FIELD.get().and_then(|r| r.match_start(line)) else { continue };
        let (key, raw) = (m.group_str(1), m.group_str(2));
        let cut = COMMENT.get().and_then(|r| r.search(raw)).map_or(raw.len(), |c| c.start());
        let value = text::strip(raw.get(..cut).unwrap_or(raw));
        let field = match value.strip_prefix('[') {
            None => Field::One(value.to_owned()),
            Some(list) => match list.rfind(']').and_then(|close| list.get(..close)) {
                None => return refuse(format!("'{file}' front matter '{key}' list is not closed.")),
                Some(items) => Field::List(
                    items.split(',').map(text::strip).filter(|v| !v.is_empty()).map(str::to_owned).collect(),
                ),
            },
        };
        data.push((key.to_lowercase(), field));
    }
    Ok(Front(data))
}

/// The lines below `## <heading>` (any case) up to the next `##`; several sections of that name are joined.
pub fn section(t: &str, heading: &str) -> Vec<String> {
    let (mut found, mut inside) = (Vec::new(), false);
    for line in t.replace("\r\n", "\n").split('\n') {
        if let Some(m) = HEADING.get().and_then(|r| r.match_start(line)) {
            inside = ieq(m.group_str(1), heading);
        } else if inside {
            found.push(line.to_owned());
        }
    }
    found
}

pub fn get_card(p: &Project, name: &str) -> Result<Card, QErr> {
    if name.is_empty() {
        return refuse("card name is required (NNN-slug).");
    }
    if !core::is_card_name(name) {
        return refuse(format!("card name '{name}' is not NNN-slug (or retro-YYYY-Www)."));
    }
    let dir = p.path("cards")?.join(name);
    let file = dir.join("CARD.md");
    if !file.is_file() {
        return refuse(format!("card '{name}' not found ({}/{name}/CARD.md).", p.rel("cards")?));
    }
    let t = core::read_text(&file)?;
    let front = front_matter(&t, &file)?;
    let own = front.text("card");
    if !own.is_empty() && !ieq(&own, name) {
        return refuse(format!("CARD.md says card '{own}', folder is '{name}'."));
    }
    let state_raw = front.text("state");
    Ok(Card {
        name: name.to_owned(),
        state: to_name(Name::CardState, &state_raw),
        state_raw,
        risk: front.text("risk_class"),
        zones: front.list("zones"),
        protected: front.list("protected_paths"),
        decisions: section(&t, "Decisions"),
        dir,
        file,
        text: t,
        front,
    })
}

pub fn is_closed(state: &str) -> bool {
    icontains(CLOSED, state)
}

// ---------------------------------------------------------------- zones

/// What a zone is. The zone decides; when it does not exist yet, the live target does; neither -> Missing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZoneKind {
    Dir,
    File,
    Missing,
}

/// One zone of a card and the live target it maps to (the same path in mode in-place).
#[derive(Debug, Clone)]
pub struct Zone {
    pub zone: String,
    pub zone_full: PathBuf,
    pub target: String,
    pub target_full: PathBuf,
    pub kind: ZoneKind,
    pub in_place: bool,
}

/// One file of a zone or a live target: `path` = the path of the live target, `zone_rel` = the path in the zone.
#[derive(Debug, Clone)]
pub struct FileEntry {
    pub path: String,
    pub hash: String,
    pub zone_rel: String,
    pub full: PathBuf,
    pub time: PyDt,
}

fn kind(full: &Path) -> Option<ZoneKind> {
    if full.is_dir() {
        Some(ZoneKind::Dir)
    } else if full.is_file() {
        Some(ZoneKind::File)
    } else {
        None
    }
}

fn overlap(a: &str, b: &str) -> bool {
    let (a, b) = (a.to_lowercase(), b.to_lowercase());
    a == b || a.starts_with(&format!("{b}/")) || b.starts_with(&format!("{a}/"))
}

pub fn zone_map(p: &Project, card: &Card) -> Result<Vec<Zone>, QErr> {
    if card.zones.is_empty() {
        return refuse(format!("card '{}' has no zones.", card.name));
    }
    let in_place = p.in_place();
    let tasks = if in_place { String::new() } else { p.tasks_prefix()? };
    let task_zone = Re::new(
        &format!(r"^{}\d{{4}}-\d{{2}}/\d{{2}}_\d{{2}}-[^/]+/out/(.+)$", re::escape(&tasks)),
        flags::I, // T-2: one zone of the front matter, no newline
    )?;
    let mut found: Vec<Zone> = Vec::new();
    for z in &card.zones {
        let slashed = z.replace('\\', "/");
        let n = text::strip(&slashed).trim_end_matches('/');
        if n.starts_with('/') || n.contains(':') || n.split('/').any(|x| matches!(x, ".." | "." | "")) {
            return refuse(format!("zone '{z}' must be a plain relative path (no drive, no '..')."));
        }
        let target = if in_place {
            // in-place: the zone IS the live path. The cards folder cannot be (part of) a zone: tickets and receipts
            // are written there, so the manifest would change with every step.
            let cards = p.rel("cards")?;
            if overlap(n, &cards) {
                return refuse(format!(
                    "zone '{z}' overlaps the cards folder '{cards}' (zones.mode in-place: a zone is a project path \
                     outside the cards folder)."
                ));
            }
            n
        } else {
            let Some(m) = task_zone.match_start(n) else {
                return refuse(format!(
                    "zone '{z}' must be {tasks}<YYYY-MM>/<DD_NN-task>/out/<target path> (a folder or one file; \
                     <task>/out/ itself is not a zone)."
                ));
            };
            let target = m.group_str(1);
            if PART_ZONE.get().is_some_and(|r| r.match_start(target).is_some()) {
                return refuse(format!("zone '{z}' is a part sub-zone (_m / _s); list the merged zone instead."));
            }
            target
        };
        let (zone_full, target_full) = (core::join(&p.root, n), core::join(&p.root, target));
        let (zk, tk) = (kind(&zone_full), kind(&target_full));
        if let (Some(zk), Some(tk)) = (zk, tk)
            && zk != tk
        {
            let word = |k| if k == ZoneKind::File { "file" } else { "folder" };
            return refuse(format!("zone '{n}' is a {} but the live target '{target}' is a {}.", word(zk), word(tk)));
        }
        found.push(Zone {
            zone: n.to_owned(),
            zone_full,
            target: target.to_owned(),
            target_full,
            kind: zk.or(tk).unwrap_or(ZoneKind::Missing),
            in_place,
        });
    }
    for (i, a) in found.iter().enumerate() {
        for b in found.iter().skip(i + 1) {
            if overlap(&a.zone, &b.zone) {
                return refuse(format!("zones overlap (Zone '{}' / '{}').", a.zone, b.zone));
            }
            if overlap(&a.target, &b.target) {
                return refuse(format!("zones overlap (Target '{}' / '{}').", a.target, b.target));
            }
        }
    }
    for start in found.iter().flat_map(|m| [&m.zone_full, &m.target_full]) {
        for d in start.ancestors().take_while(|d| *d != p.root) {
            if core::is_link(d) {
                return refuse(format!(
                    "'{}' is a junction / symlink (a zone or target path must not pass through a link).",
                    d.display()
                ));
            }
        }
    }
    Ok(found)
}

/// Files of one zone map entry on one side (zone or live target): a folder zone lists the folder, a file zone the one
/// file.
pub fn map_files(p: &Project, m: &Zone, full: &Path) -> Result<Vec<core::Entry>, QErr> {
    match m.kind {
        ZoneKind::File => core::path_list_item(full),
        _ if m.in_place => core::path_list_under(full, &p.zone_ignore()?),
        _ => core::path_list_under(full, &[]),
    }
}

pub fn join_rel(base: &str, rel: &str) -> String {
    if rel.is_empty() { base.to_owned() } else { format!("{base}/{rel}") }
}

fn entries(p: &Project, m: &Zone, full: &Path) -> Result<Vec<FileEntry>, QErr> {
    let entry = |f: core::Entry| {
        Ok(FileEntry {
            path: join_rel(&m.target, &f.rel),
            hash: core::sha256_file(&f.full)?,
            zone_rel: join_rel(&m.zone, &f.rel),
            full: f.full,
            time: f.time,
        })
    };
    map_files(p, m, full)?.into_iter().map(entry).collect()
}

pub fn zone_entries(p: &Project, map: &[Zone]) -> Result<Vec<FileEntry>, QErr> {
    let mut found = Vec::new();
    for m in map {
        if m.kind == ZoneKind::Missing {
            return refuse(format!(
                "zone folder missing: {} (neither a folder nor a file exists at the zone or at its live target)",
                m.zone
            ));
        }
        if m.kind == ZoneKind::Dir && !m.zone_full.is_dir() {
            return refuse(format!("zone folder missing: {}", m.zone));
        }
        // a file zone whose file is gone while the live target exists lists nothing -> the target shows as removed
        found.extend(entries(p, m, &m.zone_full)?);
    }
    Ok(found)
}

pub fn target_entries(p: &Project, map: &[Zone]) -> Result<Vec<FileEntry>, QErr> {
    let mut found = Vec::new();
    for m in map {
        found.extend(entries(p, m, &m.target_full)?);
    }
    Ok(found)
}

/// `(path, hash)` of file entries, for `core::path_list_compare`.
pub fn pairs(entries: &[FileEntry]) -> impl Iterator<Item = (&str, &str)> {
    entries.iter().map(|e| (e.path.as_str(), e.hash.as_str()))
}

pub fn manifest_lines<'a>(entries: impl IntoIterator<Item = (&'a str, &'a str)>) -> Vec<String> {
    entries.into_iter().map(|(path, hash)| format!("{hash}  {path}")).collect()
}

pub fn manifest_text(lines: &[String]) -> String {
    if lines.is_empty() { String::new() } else { lines.join("\n") + "\n" }
}

/// `[(path, hash)]` of `baseline.manifest`.
pub fn read_baseline(p: &Project, card: &Card) -> Result<Vec<(String, String)>, QErr> {
    let f = card.dir.join("baseline.manifest");
    if !f.is_file() {
        return refuse(format!(
            "{}/{name}/baseline.manifest missing - run 'manifest {name} --baseline --as {}' at BUILD start (a missing \
             baseline is never treated as empty).",
            p.rel("cards")?,
            p.who("BUILD"),
            name = card.name,
        ));
    }
    let mut found = Vec::new();
    for (i, line) in core::read_text(&f)?.replace("\r\n", "\n").split('\n').enumerate() {
        if line.is_empty() {
            continue;
        }
        let Some(m) = BASELINE.get().and_then(|r| r.match_start(line)) else {
            return refuse(format!("baseline.manifest line {} is malformed.", i + 1));
        };
        found.push((m.group_str(2).to_owned(), m.group_str(1).to_owned()));
    }
    Ok(found)
}

/// The manifest of a card now.
#[derive(Debug, Clone)]
pub struct Manifest {
    pub map: Vec<Zone>,
    pub baseline: Vec<(String, String)>,
    pub zone: Vec<FileEntry>,
    pub changes: Vec<core::Change>,
    pub lines: Vec<String>,
    pub text: String,
    pub digest: String,
}

pub fn get_manifest(p: &Project, card: &Card) -> Result<Manifest, QErr> {
    let map = zone_map(p, card)?;
    let baseline = read_baseline(p, card)?;
    let zone = zone_entries(p, &map)?;
    let old = baseline.iter().map(|(path, hash)| (path.as_str(), hash.as_str()));
    let changes = core::path_list_compare(old, pairs(&zone));
    let lines = manifest_lines(changes.iter().map(|c| (c.path.as_str(), c.hash.as_str())));
    let text = manifest_text(&lines);
    let digest = core::sha256_text(&text);
    Ok(Manifest { map, baseline, zone, changes, lines, text, digest })
}

// ---------------------------------------------------------------- approver's lines

/// The entry of `protected_paths` that covers a path: a folder entry (ending in '/') or the same path, any case.
pub fn covering_entry<'a>(path: &str, entries: &'a [String]) -> Option<&'a String> {
    let p = path.replace('\\', "/").to_lowercase();
    entries.iter().find(|e| {
        let e = e.replace('\\', "/");
        let n = text::strip(&e).to_lowercase();
        if n.is_empty() || n.split('/').any(|x| x == "..") {
            false
        } else if n.ends_with('/') {
            p.starts_with(&n)
        } else {
            p == n
        }
    })
}

/// `- <name> <dd/MM HH:mm>: "<sentence>" -> `, then `rest`.
fn approver_line(approver: &str, rest: &str) -> Result<Re, QErr> {
    let head = concat!(r"\s+\d{2}/\d{2}\s+\d{2}:\d{2}:\s+", "[\"\u{201c}][^\"\u{201c}\u{201d}]{3,}[\"\u{201d}]");
    // T-2: one line of a section, no newline
    Re::new(&format!("^\\s*(?:-\\s+)?{}{head}\\s+(?:->|\u{2192})\\s+{rest}\\s*$", re::escape(approver)), 0)
}

/// The approver's typed approval has ONE fixed form in Decisions (strict, whole line; `<name>` = config approver):
/// `- <name> <dd/MM HH:mm>: "<the approver's sentence, 3+ chars>" -> approves <path>[, <path>...]`, with the arrow
/// `->` or U+2192 and the quotes `""` or U+201C / U+201D. `<path>` must equal the entry (case, `\` or `/` ignored).
pub fn has_approval(p: &Project, entry: &str, decisions: &[String]) -> Result<bool, QErr> {
    has_approval_by(&p.approver()?, entry, decisions)
}

/// `has_approval` with the name of the approver given.
pub fn has_approval_by(approver: &str, entry: &str, decisions: &[String]) -> Result<bool, QErr> {
    let name = |t: &str| text::strip(t).replace('\\', "/").to_lowercase();
    let n = name(entry);
    let rx = approver_line(approver, r"approves\s+(.+?)")?;
    Ok(decisions.iter().filter_map(|l| rx.match_start(l)).any(|m| m.group_str(1).split(',').any(|x| name(x) == n)))
}

/// `- <name> <dd/MM HH:mm>: "<sentence>" -> waives review` (same quote / arrow rules). Only the form is checked here;
/// release_check decides whether the card may use it.
pub fn has_waiver(p: &Project, decisions: &[String]) -> Result<bool, QErr> {
    let rx = approver_line(&p.approver()?, r"waives\s+review")?;
    Ok(decisions.iter().any(|l| rx.match_start(l).is_some()))
}

/// The LAST history entry of the ticket has a note starting with "review waived".
pub fn waived_note(t: &Ticket) -> bool {
    t.history.last().is_some_and(|h| WAIVED.get().is_some_and(|r| r.match_start(&h.note).is_some()))
}

// ---------------------------------------------------------------- tickets

const TICKET_FIELDS: &[&str] = &["card", "n", "from", "to", "phase", "manifest_digest", "state", "agent", "history"];

/// One history entry; `agent` = who did this step (accept / done … --agent), '' when not given. `report` = the review
/// report of a PASS and its SHA-256, '' when there is none (also in every ticket made before 4.0).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Step {
    pub at: String,
    pub by: String,
    pub state: String,
    pub note: String,
    pub agent: String,
    pub report: String,
    pub report_sha256: String,
    /// The sub-agent run that a hook recorded between accept and done; '' when there is no record.
    pub run_id: String,
    pub run_type: String,
}

/// One ticket `<cards>/<card>/handoff/H-NN.json`.
#[derive(Debug, Clone, Default)]
pub struct Ticket {
    pub card: String,
    pub n: i64,
    pub from: String,
    pub to: String,
    pub phase: String,
    pub manifest_digest: String,
    pub manifest: Option<Vec<String>>,
    pub state: String,
    pub agent: String,
    pub history: Vec<Step>,
    pub file: PathBuf,
}

pub fn to_ticket(d: &Value, file: &Path) -> Result<Ticket, QErr> {
    let shown = file.display();
    let d = Some(d);
    if let Some(key) = TICKET_FIELDS.iter().find(|k| !core::has_prop(d, k)) {
        return refuse(format!("ticket '{shown}' has no field '{key}'."));
    }
    let get = |key: &str| s(prop(d, key));
    let Some(n) = text::py_float(&get("n")).filter(|n| n.is_finite()) else {
        return fail(format!("ticket '{shown}': n is not a number."));
    };
    let mut history = Vec::new();
    for e in core::as_values(prop(d, "history")).into_iter().filter(|e| e.is_object()) {
        let get = |key: &str| s(prop(Some(e), key));
        history.push(Step {
            at: get("at"),
            by: get("by"),
            state: get("state"),
            note: get("note"),
            agent: get("agent"),
            report: get("report"),
            report_sha256: get("report_sha256"),
            run_id: get("run_id"),
            run_type: get("run_type"),
        });
    }
    let t = Ticket {
        card: get("card"),
        n: n.round_ties_even() as i64,
        from: get("from"),
        to: get("to"),
        phase: get("phase"),
        manifest_digest: get("manifest_digest"),
        manifest: core::has_prop(d, "manifest")
            .then(|| core::as_values(prop(d, "manifest")).into_iter().map(sv).collect()),
        state: get("state"),
        agent: get("agent"),
        history,
        file: file.to_owned(),
    };
    if !icontains(STATES, &to_name(Name::TicketState, &t.state)) {
        return refuse(format!("ticket '{shown}' has unknown state '{}'.", t.state));
    }
    if !icontains(ROLES, &t.from) || !icontains(ROLES, &t.to) {
        return refuse(format!("ticket '{shown}' has an unknown role in from / to."));
    }
    if t.history.is_empty() {
        return refuse(format!("ticket '{shown}' has an empty history."));
    }
    Ok(t)
}

impl Ticket {
    fn to_value(&self) -> Value {
        let text = |t: &str| Value::from(t);
        let list = |v: &[String]| Value::Array(v.iter().map(|x| text(x)).collect());
        let mut d = Map::new();
        d.insert("card".into(), text(&self.card));
        d.insert("n".into(), self.n.into());
        d.insert("from".into(), text(&self.from));
        d.insert("to".into(), text(&self.to));
        d.insert("phase".into(), text(&self.phase));
        d.insert("manifest_digest".into(), text(&self.manifest_digest));
        if let Some(m) = &self.manifest {
            d.insert("manifest".into(), list(m));
        }
        d.insert("state".into(), text(&self.state));
        d.insert("agent".into(), text(&self.agent));
        let step = |h: &Step| {
            let mut e = obj! {
                "at" => h.at.as_str(), "by" => h.by.as_str(), "state" => h.state.as_str(), "note" => h.note.as_str()
            };
            let more = [
                ("agent", &h.agent),
                ("report", &h.report),
                ("report_sha256", &h.report_sha256),
                ("run_id", &h.run_id),
                ("run_type", &h.run_type),
            ];
            if let Some(m) = e.as_object_mut() {
                m.extend(more.into_iter().filter(|(_, v)| !v.is_empty()).map(|(k, v)| (k.to_owned(), text(v))));
            }
            e
        };
        d.insert("history".into(), Value::Array(self.history.iter().map(step).collect()));
        Value::Object(d)
    }
}

pub fn t_state(t: &Ticket) -> String {
    to_name(Name::TicketState, &t.state).to_uppercase()
}

pub fn t_phase(t: &Ticket) -> String {
    to_name(Name::Phase, &t.phase)
}

pub fn t_to(t: &Ticket) -> String {
    t.to.to_uppercase()
}

pub fn is_open(t: &Ticket) -> bool {
    OPEN_STATES.contains(&t_state(t).as_str())
}

pub fn ticket_name(t: &Ticket) -> String {
    format!("H-{:02}", t.n)
}

/// The tickets of a card by number; at most one of them is open.
pub fn get_tickets(card: &Card) -> Result<Vec<Ticket>, QErr> {
    let folder = card.dir.join("handoff");
    let mut found: Vec<Ticket> = Vec::new();
    let mut seen: Vec<(i64, String)> = Vec::new();
    for name in core::path_list_in(&folder, false, "*")? {
        // every file in handoff/ must be a ticket H-NN.json - a misnamed one would hide an open ticket.
        let m = TICKET_FILE.get().and_then(|r| r.match_start(&name));
        let Some(num) = m.and_then(|m| text::py_int(m.group_str(1))) else {
            return refuse(format!(
                "handoff/{name} is not a ticket name (H-NN.json, at least two digits) - LEAD renames or removes it by \
                 hand."
            ));
        };
        if let Some((_, first)) = seen.iter().find(|(n, _)| *n == num) {
            return refuse(format!("handoff/ holds two tickets with n={num} ({first}, {name})."));
        }
        let file = folder.join(&name);
        let t = to_ticket(&core::read_json(&file)?, &file)?;
        if t.n != num {
            return refuse(format!("ticket '{name}' says n={}.", t.n));
        }
        if !ieq(&t.card, &card.name) {
            return refuse(format!("ticket '{name}' belongs to card '{}'.", t.card));
        }
        seen.push((num, name));
        found.push(t);
    }
    found.sort_by_key(|t| t.n);
    let open = found.iter().filter(|t| is_open(t)).count();
    if open > 1 {
        return refuse(format!(
            "card '{}' has {open} open tickets (only one allowed) - LEAD must fix by hand.",
            card.name
        ));
    }
    Ok(found)
}

pub fn open_ticket(tickets: &[Ticket]) -> Option<&Ticket> {
    tickets.iter().find(|t| is_open(t))
}

/// Writes the ticket file (`new`: never over another ticket), then reads it back.
pub fn save_ticket(t: &Ticket, new: bool) -> Result<(), QErr> {
    let text = core::to_json(&t.to_value()) + "\n";
    // validates before anything is written
    let back = to_ticket(&core::parse_json_text(&text, &t.file.to_string_lossy())?, &t.file)?;
    if back.state != t.state || back.n != t.n {
        return fail("ticket serialisation check failed.");
    }
    core::write_text(&t.file, &text, new)?;
    let again = to_ticket(&core::read_json(&t.file)?, &t.file)?;
    if again.state != t.state || again.history.len() != t.history.len() {
        return fail(format!("re-read of '{}' does not match.", t.file.display()));
    }
    Ok(())
}

/// The last DONE entry of the history: the one with the verdict.
fn done_entry(t: &Ticket) -> Option<&Step> {
    t.history.iter().rev().find(|h| ieq(&h.state, "DONE"))
}

/// The first word of the note of the last DONE entry, under its new name; '' when there is none.
pub fn verdict(t: &Ticket) -> String {
    let note = done_entry(t).map_or("", |h| h.note.as_str());
    let word = core::first_word(note).and_then(|(a, b)| note.get(a..b));
    word.map(|w| to_name(Name::Verdict, w)).unwrap_or_default()
}

/// The --agent recorded with the verdict (the last DONE entry); '' when none.
pub fn verdict_agent(t: &Ticket) -> &str {
    done_entry(t).map_or("", |h| h.agent.as_str())
}

/// The review report of the verdict as the ticket names it: `(path, SHA-256)`, '' when there is none.
pub fn verdict_report(t: &Ticket) -> (&str, &str) {
    done_entry(t).map_or(("", ""), |h| (h.report.as_str(), h.report_sha256.as_str()))
}

pub fn independent_review(t: &Ticket) -> bool {
    core::is_subagent(verdict_agent(t))
}

pub fn log_file(card: &Card) -> PathBuf {
    card.dir.join("log.md")
}

/// One line of `log.md`; texts = done, doing, next, check.
pub fn checkpoint_line(when: &PyDt, who: &str, texts: [&str; 4]) -> String {
    let [done, doing, next, check] = texts;
    let at = core::short_time(when);
    format!("- {at} {who} {DOT} done: {done} {DOT} doing: {doing} {DOT} next: {next} {DOT} check: {check}")
}
