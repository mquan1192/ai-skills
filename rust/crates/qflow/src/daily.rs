//! Port of plugins/q-flow/scripts/cardflow/daily.py @f909e9119c2f (RS-07).
//!
//! `q flow daily`: a one-day work report built only from the project's own records:
//!   step log   `<paths.process_log>/steps/*.jsonl`   events of that day (start / end / wait / resume)
//!   cards      `<paths.cards>/*/CARD.md`             state (front matter) and the "State log" lines of that day
//!   tickets    `<paths.cards>/*/handoff/H-NN.json`   history entries whose "at" is on that day
//! No option reads anything more: no session transcript, no turn file, nothing outside the project root.
//!
//! The default is a dry run: a summary of at most 40 lines and the path `<folder>/<date>.md` the report would go to.
//! The file is written only with `--apply`. State log lines have no year (dd/MM HH:mm): a line counts for the day
//! when its dd/MM equals the day.
//!
//! Config key "daily" (missing keys use the defaults): `folder` (a plain relative path), `exclude_sessions` (session
//! titles left out: step log sessions, ticket "by"), `task_prefixes` (only tasks / cards whose id starts with one).

use crate::core::{self, CFG_REL, Project, out, refuse, strftime};
use crate::steplog::{self, minutes, parse_day, sum, wait_in};
use qlib::args::{self, Opt, Spec};
use qlib::err::{Kind, QErr, finish};
use qlib::num::round_n;
use qlib::pyjson::{self, Value};
use qlib::re::{StaticRe, flags};
use qlib::time::PyDt;
use qlib::{fs as qfs, obj, re_static, text};
use std::path::{Path, PathBuf};

const DEFAULT_FOLDER: &str = ".workflow/reports/daily";
const MAX_CHARS: usize = 30_000;
const UNITS: usize = 20;
// Rows of each section on the screen. With the lines around them they stay below 40.
const SCREEN_TASKS: usize = 12;
const SCREEN_CARDS: usize = 6;
const SCREEN_TICKETS: usize = 6;
const HELP: &str = include_str!("data/help/daily.txt");
const SPEC: Spec =
    Spec::new("q flow daily", &[Opt::value("date"), Opt::flag("json"), Opt::value("out"), Opt::flag("apply")], &[]);

re_static!(LOG_LINE, r"^-\s+(\d{2}/\d{2})\s+(\d{2}:\d{2})\s+(.*)$");
re_static!(LOG_HEAD, r"^##\s+State log\s*$", flags::I);
re_static!(NEXT_HEAD, r"^##\s");
re_static!(FRONT, r"^---\r?\n(.*?)\r?\n---", flags::S);
re_static!(STATE, r"^state:[ \t]*([A-Za-z_\-]+)", flags::M);
re_static!(TASK, r"^task:[ \t]*([A-Za-z0-9_\-]+)", flags::M);

/// Static patterns of this module, for the `force_all` test (R-3).
pub fn statics() -> [&'static StaticRe; 6] {
    [&LOG_LINE, &LOG_HEAD, &NEXT_HEAD, &FRONT, &STATE, &TASK]
}

// ---------------------------------------------------------------- small helpers

/// One line without control characters.
fn text_of(t: &str) -> String {
    text::split_ws(&t.replace(|c: char| c.is_ascii_control(), " ")).join(" ")
}

/// `text_of`, at most `limit` characters.
fn cut(t: &str, limit: usize) -> String {
    let t = text_of(t);
    if text::len(&t) > limit { format!("{}~", text::slice(&t, 0, Some(limit as isize - 1))) } else { t }
}

fn dash(t: String) -> String {
    if t.is_empty() { "-".into() } else { t }
}

fn cell(t: &str) -> String {
    dash(text_of(t).replace('|', "/"))
}

fn parse_date(value: &str) -> Result<PyDt, QErr> {
    let what = if steplog::has_form(value, "0000-00-00") { "a real calendar day" } else { "a date" };
    parse_day(value).ok_or_else(|| {
        QErr::usage(format!(
            "--date '{}' is not {what}; use yyyy-MM-dd, for example --date 2026-12-07.",
            cut(value, 40)
        ))
    })
}

fn plain_rel(value: &str, what: &str) -> Result<String, QErr> {
    let slashed = value.replace('\\', "/");
    let v = text::strip(&slashed).trim_matches('/');
    if v.contains(':') || v.split('/').any(|part| part.is_empty() || part == "..") {
        return refuse(format!(
            "{CFG_REL}: {what} '{}' must be a plain relative path inside the project (fix it in \
             .workflow/workflow.config.json).",
            cut(value, 60)
        ));
    }
    Ok(v.to_owned())
}

/// The config key "daily".
struct Config {
    folder: String,
    /// Both in lower case.
    exclude: Vec<String>,
    prefixes: Vec<String>,
}

impl Config {
    fn read(p: &Project) -> Result<Config, QErr> {
        let raw = p.get("daily");
        if raw.is_some_and(|r| !r.is_object()) {
            return refuse(format!("{CFG_REL}: 'daily' must be an object like {{\"folder\": \"{DEFAULT_FOLDER}\"}}."));
        }
        let folder = core::s(core::prop(raw, "folder"));
        let list = |key: &str| {
            let texts: Option<Vec<&str>> = match core::prop(raw, key) {
                None => Some(Vec::new()),
                Some(v) => v.as_array().and_then(|a| a.iter().map(Value::as_str).collect()),
            };
            match texts {
                Some(t) => {
                    Ok(t.iter().map(|v| text::strip(v).to_lowercase()).filter(|v| !v.is_empty()).collect::<Vec<_>>())
                }
                None => refuse(format!("{CFG_REL}: daily.{key} must be a list of text values, for example [].")),
            }
        };
        Ok(Config {
            folder: plain_rel(if folder.is_empty() { DEFAULT_FOLDER } else { &folder }, "daily.folder")?,
            exclude: list("exclude_sessions")?,
            prefixes: list("task_prefixes")?,
        })
    }

    fn session_ok(&self, session: &str) -> bool {
        !self.exclude.contains(&session.to_lowercase())
    }

    /// One of the ids starts with a prefix of the config (no prefix there: every id does).
    fn id_ok(&self, ids: &[&str]) -> bool {
        self.prefixes.is_empty()
            || ids.iter().map(|id| id.to_lowercase()).any(|id| self.prefixes.iter().any(|x| id.starts_with(x)))
    }
}

// ---------------------------------------------------------------- percent

/// Whole percentages (multiples of 5, sum 100) for a list of weights (> 0, at most `UNITS` entries): 20 units of 5 %,
/// each task at least one, the rest one by one to the largest remainder (exact - units; ties: the larger weight). When
/// the minimum units overshoot, a unit goes back from the task that loses the least relative to its exact share.
pub fn percentages(weights: &[f64]) -> Vec<i64> {
    struct Row {
        w: f64,
        exact: f64,
        units: f64,
    }
    impl Row {
        fn rem(&self) -> f64 {
            self.exact - self.units
        }
        fn loss(&self) -> f64 {
            (self.exact - (self.units - 1.0)) / self.exact
        }
    }
    let total = sum(weights.iter().copied());
    let mut rows: Vec<Row> = weights
        .iter()
        .map(|w| w / total * UNITS as f64)
        .zip(weights)
        .map(|(exact, w)| Row { w: *w, exact, units: exact.floor().max(1.0) })
        .collect();
    let mut left = if rows.is_empty() { 0.0 } else { UNITS as f64 - rows.iter().map(|r| r.units).sum::<f64>() };
    // `reduce` keeps the first of equal rows
    while left > 0.0 {
        let best = rows.iter_mut().reduce(|a, b| if (b.rem(), b.w) > (a.rem(), a.w) { b } else { a });
        best.into_iter().for_each(|r| r.units += 1.0);
        left -= 1.0;
    }
    while left < 0.0 {
        let best = rows.iter_mut().filter(|r| r.units > 1.0).reduce(|a, b| if b.loss() < a.loss() { b } else { a });
        best.into_iter().for_each(|r| r.units -= 1.0);
        left += 1.0;
    }
    rows.iter().map(|r| r.units as i64 * 5).collect()
}

// ---------------------------------------------------------------- collecting

struct Task {
    task: String,
    steps: usize,
    last_step: String,
    minutes: f64,
    percent: i64,
}

impl Task {
    fn weight(&self) -> f64 {
        self.minutes.max(1.0)
    }
}

struct Card {
    card: String,
    state: String,
    changes: Vec<String>,
}

struct Ticket {
    card: String,
    ticket: String,
    route: String,
    events: Vec<String>,
}

struct Data {
    date: String,
    tasks: Vec<Task>,
    folded: Vec<String>,
    cards: Vec<Card>,
    tickets: Vec<Ticket>,
    /// Before the smallest tasks were folded into one row.
    all_tasks: usize,
    steps: usize,
    sent: usize,
    done: usize,
    unreadable: usize,
}

/// The tasks of the day: work = step minutes from start to end, cut at midnight, minus the waiting inside them.
fn collect_steps(p: &Project, day: &PyDt, cfg: &Config) -> Result<Vec<Task>, QErr> {
    let end = steplog::next_day(day);
    let (from, to) = (steplog::add_months(day, -1), steplog::add_months(day, 1));
    let events = steplog::read_events(p, Some(&from), Some(&to), &steplog::alias_map(p)?)?.0;
    let pr = steplog::pairs(&events);
    let ok = |e: &steplog::Ev| {
        day.naive <= e.at.naive && e.at.naive < end.naive && cfg.session_ok(&e.session) && cfg.id_ok(&[&e.task])
    };
    let mut tasks: Vec<Task> = Vec::new();
    let mut edit = |task: &str, change: &dyn Fn(&mut Task)| {
        if let Some(t) = tasks.iter_mut().find(|t| t.task == task) {
            return change(t);
        }
        let mut t = Task { task: task.to_owned(), steps: 0, last_step: "-".into(), minutes: 0.0, percent: 0 };
        change(&mut t);
        tasks.push(t);
    };
    for e in events.iter().filter(|e| e.event == "start" && ok(e)) {
        edit(&e.task, &|t| {
            t.steps += 1;
            t.last_step = dash(e.step.clone()); // the events are in the order of time
        });
    }
    for x in pr.steps.iter().filter(|x| ok(x.start)) {
        let stop = if x.end.at.naive < end.naive { &x.end.at } else { &end };
        let work = minutes(&x.start.at, stop) - wait_in(&pr.waits, &x.start.key, &x.start.at, stop);
        edit(&x.start.task, &|t| t.minutes += work.max(0.0));
    }
    Ok(tasks)
}

/// `(state, task)` of the front matter; '-' and '' when they are not there.
fn card_front(t: &str) -> (String, String) {
    let front = FRONT.get().and_then(|r| r.match_start(t)).map_or("", |m| m.group_str(1));
    let get = |rx: &'static StaticRe| {
        rx.get().and_then(|r| r.search(front)).map(|m| m.group_str(1).to_owned()).unwrap_or_default()
    };
    (dash(get(&STATE)), get(&TASK))
}

/// The lines of the "State log" section that are dated `dd/MM`, as `HH:mm text`.
fn state_changes(t: &str, day: &str) -> Vec<String> {
    let is = |rx: &'static StaticRe, line: &str| rx.get().is_some_and(|r| r.match_start(line).is_some());
    let section = t.split('\n').skip_while(|l| !is(&LOG_HEAD, l));
    // a second heading of the same name goes on with the section
    let lines = section.take_while(|l| !is(&NEXT_HEAD, l) || is(&LOG_HEAD, l));
    lines
        .filter_map(|l| LOG_LINE.get()?.match_start(l))
        .filter(|m| m.group_str(1) == day)
        .map(|m| format!("{} {}", m.group_str(2), cut(m.group_str(3), 80)))
        .collect()
}

/// Cards changed that day, tickets with an entry that day, number of unreadable files.
fn collect_cards_tickets(p: &Project, day: &PyDt, cfg: &Config) -> Result<(Vec<Card>, Vec<Ticket>, usize), QErr> {
    let (cards_dir, dd_mm, today) = (p.path("cards")?, strftime(day, "%d/%m"), day.naive.date());
    let (mut cards, mut tickets, mut bad) = (Vec::new(), Vec::new(), 0);
    for name in core::path_list_in(&cards_dir, true, "*")? {
        if !core::is_card_name(&name) {
            continue;
        }
        let dir = cards_dir.join(&name);
        let f = dir.join("CARD.md");
        let (mut state, mut task, mut changes) = ("-".to_owned(), String::new(), Vec::new());
        if f.is_file() && !core::is_link(&f) {
            if let Ok(t) = core::read_text(&f) {
                let t = t.replace("\r\n", "\n");
                (state, task) = card_front(&t);
                changes = state_changes(&t, &dd_mm);
            } else {
                bad += 1;
            }
        }
        if !cfg.id_ok(&[&name, &task]) {
            continue;
        }
        if !changes.is_empty() {
            cards.push(Card { card: name.clone(), state, changes });
        }
        for hf in core::path_list_in(&dir.join("handoff"), false, "H-*.json")? {
            let full = dir.join("handoff").join(&hf);
            let data = if core::is_link(&full) { None } else { core::read_json(&full).ok() };
            let Some(history) = core::prop(data.as_ref(), "history").and_then(Value::as_array) else {
                bad += 1;
                continue;
            };
            let get = |h: Option<&Value>, key: &str| core::s(core::prop(h, key));
            let events: Vec<String> = history
                .iter()
                .filter_map(|h| {
                    let at = core::parse_at(&get(Some(h), "at")).filter(|at| at.naive.date() == today)?;
                    let state = dash(cut(&get(Some(h), "state"), 20));
                    cfg.session_ok(&get(Some(h), "by")).then(|| format!("{} {state}", strftime(&at, "%H:%M")))
                })
                .collect();
            if !events.is_empty() {
                let side = |key: &str| dash(cut(&get(data.as_ref(), key), 20));
                let route = format!("{} > {}", side("from"), side("to"));
                let ticket = hf.rsplit_once('.').map_or(hf.as_str(), |(stem, _)| stem).to_owned();
                tickets.push(Ticket { card: name.clone(), ticket, route, events });
            }
        }
    }
    Ok((cards, tickets, bad))
}

fn build(p: &Project, day: &PyDt, cfg: &Config) -> Result<Data, QErr> {
    let mut tasks = collect_steps(p, day, cfg)?;
    let (cards, tickets, unreadable) = collect_cards_tickets(p, day, cfg)?;
    let (all_tasks, steps) = (tasks.len(), tasks.iter().map(|t| t.steps).sum());
    tasks.sort_by(|a, b| b.weight().total_cmp(&a.weight()));
    let mut weights: Vec<f64> = tasks.iter().map(Task::weight).collect();
    let mut folded = Vec::new();
    if tasks.len() > UNITS {
        let small = tasks.split_off(UNITS - 1);
        weights.truncate(UNITS - 1);
        weights.push(sum(small.iter().map(Task::weight)));
        tasks.push(Task {
            task: format!("(other {} tasks)", small.len()),
            steps: small.iter().map(|t| t.steps).sum(),
            last_step: "-".into(),
            minutes: sum(small.iter().map(|t| round_n(t.minutes, 1))),
            percent: 0,
        });
        folded = small.into_iter().map(|t| t.task).collect();
    }
    for (t, percent) in tasks.iter_mut().zip(percentages(&weights)) {
        t.percent = percent;
        t.minutes = round_n(t.minutes, 1);
    }
    let count = |end: &str| tickets.iter().flat_map(|t| &t.events).filter(|e| e.ends_with(end)).count();
    let (sent, done) = (count(" SENT"), count(" DONE"));
    let date = strftime(day, "%Y-%m-%d");
    Ok(Data { date, tasks, folded, cards, tickets, all_tasks, steps, sent, done, unreadable })
}

// ---------------------------------------------------------------- output

impl Data {
    fn is_empty(&self) -> bool {
        self.tasks.is_empty() && self.cards.is_empty() && self.tickets.is_empty()
    }

    fn totals(&self) -> String {
        format!(
            "{} task(s), {} step(s), {} card(s) changed, {} ticket(s) sent, {} done",
            self.all_tasks,
            self.steps,
            self.cards.len(),
            self.sent,
            self.done
        )
    }

    fn markdown(&self) -> String {
        let mut o = vec![
            format!("# Daily report {}\n", self.date),
            "Built by `q flow daily` from the step log, the cards and the tickets of this project only.\n".into(),
            "## Tasks\n\n| Task | Steps | Last step | Percent |\n|---|---:|---|---:|".into(),
        ];
        for x in &self.tasks {
            o.push(format!("| {} | {} | {} | {}% |", cell(&x.task), x.steps, cell(&x.last_step), x.percent));
        }
        if self.tasks.is_empty() {
            o.push("| - | 0 | - | - |".into());
        }
        o.push("\n## Cards that changed state\n\n| Card | State now | Changes of the day |\n|---|---|---|".into());
        for c in &self.cards {
            o.push(format!("| {} | {} | {} |", cell(&c.card), cell(&c.state), cell(&c.changes.join("; "))));
        }
        if self.cards.is_empty() {
            o.push("| - | - | - |".into());
        }
        o.push("\n## Tickets sent or closed\n\n| Card | Ticket | Route | Events |\n|---|---|---|---|".into());
        for x in &self.tickets {
            let events = cell(&x.events.join("; "));
            o.push(format!("| {} | {} | {} | {events} |", cell(&x.card), cell(&x.ticket), cell(&x.route)));
        }
        if self.tickets.is_empty() {
            o.push("| - | - | - | - |".into());
        }
        o.push(format!("\nTotals: {}.", self.totals()));
        if !self.folded.is_empty() {
            let names: Vec<String> = self.folded.iter().map(|x| cell(x)).collect();
            o.push(format!("Folded into one row (smallest weights): {}.", names.join(", ")));
        }
        o.join("\n") + "\n"
    }

    fn value(&self, path: &str, written: bool) -> Value {
        let tasks: Vec<Value> = self
            .tasks
            .iter()
            .map(|t| {
                obj! {"task" => t.task.as_str(), "steps" => t.steps, "last_step" => t.last_step.as_str(),
                "minutes" => pyjson::f64_value(t.minutes), "percent" => t.percent}
            })
            .collect();
        let cards: Vec<Value> = self
            .cards
            .iter()
            .map(|c| obj! {"card" => c.card.as_str(), "state" => c.state.as_str(), "changes" => c.changes.clone()})
            .collect();
        let tickets: Vec<Value> = self
            .tickets
            .iter()
            .map(|t| {
                obj! {"card" => t.card.as_str(), "ticket" => t.ticket.as_str(), "route" => t.route.as_str(),
                "events" => t.events.clone()}
            })
            .collect();
        let totals = obj! {"tasks" => self.all_tasks, "steps" => self.steps, "cards_changed" => self.cards.len(),
        "tickets_sent" => self.sent, "tickets_done" => self.done, "unreadable_files" => self.unreadable};
        obj! {"date" => self.date.as_str(), "tasks" => tasks, "folded" => self.folded.clone(), "cards" => cards,
        "tickets" => tickets, "totals" => totals, "truncated" => false,
        "report" => obj! {"path" => path, "written" => written}}
    }

    fn summary(&self, path: &str, written: bool) -> String {
        let done = if written { "report written" } else { "dry run, nothing written; report would go to" };
        let mut o = vec![format!("daily {}: {}", self.date, self.totals()), format!("{done}: {path}")];
        let mut section = |title: &str, rows: Vec<String>, max: usize, what: &str| {
            if rows.is_empty() {
                return;
            }
            let more = rows.len().saturating_sub(max);
            o.push(title.to_owned());
            o.extend(rows.into_iter().take(max));
            if more > 0 {
                o.push(format!("  ... {more} more {what}(s) in the report"));
            }
        };
        let tasks = self.tasks.iter().map(|x| {
            let (task, last) = (cut(&x.task, 28), cut(&x.last_step, 12));
            format!("  {:3}%  {task:<28} {:2} step(s)  {last}", x.percent, x.steps)
        });
        section("tasks (percent, steps, last step):", tasks.collect(), SCREEN_TASKS, "row");
        let cards = self
            .cards
            .iter()
            .map(|c| format!("  {} -> {} ({} change(s))", cut(&c.card, 40), cut(&c.state, 12), c.changes.len()));
        section("cards that changed state:", cards.collect(), SCREEN_CARDS, "card");
        let tickets = self
            .tickets
            .iter()
            .map(|x| format!("  {} {} {}: {}", cut(&x.card, 30), x.ticket, x.route, cut(&x.events.join(", "), 40)));
        section("tickets:", tickets.collect(), SCREEN_TICKETS, "ticket");
        if self.unreadable > 0 {
            o.push(format!("note: {} unreadable card / ticket file(s) skipped", self.unreadable));
        }
        if !written {
            o.push(format!("next: q flow daily --date {} --apply   (writes {path})", self.date));
        }
        o.join("\n")
    }
}

/// JSON text of at most `MAX_CHARS` characters: the longest list loses its last item until it fits.
fn capped_json(mut data: Value) -> String {
    loop {
        let t = pyjson::dumps(&data, pyjson::Opts::utf8().indent(1));
        if text::len(&t) <= MAX_CHARS {
            return t;
        }
        let size = |key: &&str| data.get(*key).map_or(0, |v| pyjson::dumps(v, pyjson::Opts::default()).len());
        let sizes = ["tasks", "cards", "tickets", "folded"].map(|key| (size(&key), key));
        let longest = sizes.into_iter().reduce(|a, b| if b.0 > a.0 { b } else { a }).map_or("", |(_, key)| key);
        if data.get_mut(longest).and_then(Value::as_array_mut).and_then(Vec::pop).is_none() {
            let get = |key: &str| data.get(key).cloned().unwrap_or_default();
            let short = obj! {"date" => get("date"), "totals" => get("totals"), "truncated" => true};
            return pyjson::dumps(&short, pyjson::Opts::default());
        }
        if let Some(cut) = data.get_mut("truncated") {
            *cut = true.into();
        }
    }
}

/// `(full path, shown path)` of the report: a plain file path inside the project that goes through no link.
fn target_path(p: &Project, folder: &str, day: &str, out_arg: &str) -> Result<(PathBuf, String), QErr> {
    let full = if out_arg.is_empty() {
        core::join(&p.root, folder).join(format!("{day}.md"))
    } else {
        let root = qfs::realpath(&p.root);
        let full = qfs::abspath(&p.root.join(out_arg));
        let real = qfs::realpath(full.parent().unwrap_or(&full));
        let (real, base) = (qfs::normcase(&real.to_string_lossy()), qfs::normcase(&root.to_string_lossy()));
        if !Path::new(&real).starts_with(&base) {
            return Err(QErr::usage(format!(
                "--out '{}' is outside the project; give a path inside '{}' (the report never writes elsewhere).",
                cut(out_arg, 80),
                core::file_name(&root)
            )));
        }
        if full.is_dir() {
            return Err(QErr::usage(format!(
                "--out '{}' is a folder; give a file name, for example {folder}/{day}.md.",
                cut(out_arg, 80)
            )));
        }
        full
    };
    let rel = qfs::as_posix(Path::new(&qfs::relpath(&full, &p.root)?));
    let mut at = p.root.clone();
    for part in rel.split('/') {
        at.push(part);
        if core::is_link(&at) {
            return refuse(format!("the report path goes through a link (symlink / junction): {}.", cut(part, 60)));
        }
    }
    Ok((full, rel))
}

fn daily(a: &args::Args, root: &Path, today: &PyDt) -> Result<i32, QErr> {
    let day = match a.value("date").filter(|d| !d.is_empty()) {
        Some(d) => parse_date(d)?,
        None => steplog::midnight(today),
    };
    let p = Project::new(root)?;
    let cfg = Config::read(&p)?;
    let (full, shown) = target_path(&p, &cfg.folder, &strftime(&day, "%Y-%m-%d"), a.value("out").unwrap_or(""))?;
    let data = build(&p, &day, &cfg)?;
    let written = a.flag("apply") && !data.is_empty();
    if written {
        full.parent().map_or(Ok(()), core::ensure_dir)?;
        core::write_text(&full, &data.markdown(), false)?;
    }
    if a.flag("json") {
        out(capped_json(data.value(&shown, written)));
    } else if data.is_empty() {
        out(format!("daily {}: no step, card or ticket record for this day; nothing to report.", data.date));
    } else {
        out(data.summary(&shown, written));
    }
    Ok(0)
}

/// `q flow daily` for the project at `root`, on the day `today` when there is no `--date`. Exit code: 0 done,
/// 1 refused or failed, 2 wrong usage.
pub fn run_on(argv: &[String], root: &Path, today: &PyDt) -> Result<i32, QErr> {
    if argv.iter().any(|w| w == "-h" || w == "--help") {
        qlib::out::text(HELP);
        return Ok(0);
    }
    let a = match args::parse(&SPEC, argv) {
        Ok(a) => a.unwrap_or_default(),
        Err(e) => return Ok(finish(Err(e))),
    };
    daily(&a, root, today).or_else(|e| match e.kind {
        Kind::Usage => {
            out(format!("USAGE: {}", e.msg));
            Ok(2)
        }
        // an error of the system, not a refusal of q
        Kind::Failed if e.msg.starts_with('[') || e.msg.contains(" (os error ") => {
            Err(QErr::failed(format!("{}; nothing else was changed.", e.msg)))
        }
        _ => Err(e),
    })
}

/// `q flow daily …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    crate::cli::run_module(argv, |argv, root| run_on(argv, root, &core::now()))
}
