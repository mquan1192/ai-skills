//! `q flow raid-check`: this week's table of issues and risks (課題管理表) against last week's. Reads only; no network.
//!
//! A long list that is written again every week loses things without a sound: a row, a due date that moved, an item
//! that was closed without a word on how. The program names them, so that nobody reads both lists by eye.
//!
//! FAIL only for what the two files prove; CHECK for a point a person must confirm or say. Exit code: 0 no FAIL, 1 a
//! FAIL, 2 wrong use or a file that cannot be read.

use crate::core::DOT;
use crate::sheet::{self, Day, Field, Findings, Order, Row, State, Table, iso, key, some};
use qlib::args::{self, Args, Opt, Pos, Spec};
use qlib::err::QErr;
use qlib::pyjson::Value;
use qlib::time::Clock;
use qlib::{obj, text};
use std::collections::{BTreeMap, HashMap, HashSet};

const HELP: &str = include_str!("data/help/raid-check.txt");
const STALE_DAYS: i64 = 14;
const SPEC: Spec = Spec::new(
    "q flow raid-check",
    &[
        Opt::flag("help").short('h'),
        Opt::value("prev"),
        Opt::value("today"),
        Opt::value("stale-days").int(),
        Opt::append("closed"),
        Opt::value("dates").choices(&["dmy", "mdy"]),
        Opt::append("col"),
        Opt::flag("all"),
        Opt::flag("json"),
    ],
    &[Pos::optional("now")],
);

const FIELDS: &[Field] = &[
    Field {
        name: "id",
        words: &[
            "id", "ma", "mavande", "issueid", "riskid", "課題no", "課題番号", "課題id", "リスクno", "リスク番号", "管理番号", "管理no", "番号", "項番",
            "key", "no", "stt", "so", "#",
        ],
    },
    Field {
        name: "item",
        words: &[
            "issue", "risk", "issuerisk", "item", "vande", "noidung", "noidungvande", "tenvande", "ruiro", "mota", "課題", "課題名", "課題内容",
            "課題リスク", "リスク", "リスク内容", "件名", "内容", "事象", "title", "description", "summary", "topic",
        ],
    },
    Field {
        name: "owner",
        words: &["owner", "assignee", "assignedto", "nguoi", "nguoiphutrach", "nguoixuly", "phutrach", "担当", "担当者", "対応者", "responsible", "pic", "who"],
    },
    Field {
        name: "due",
        words: &["due", "duedate", "deadline", "targetdate", "han", "hanxuly", "hanchot", "hanhoanthanh", "ngayhan", "期限", "対応期限", "期日", "完了期限", "完了予定日", "解決予定日"],
    },
    Field { name: "status", words: &["status", "state", "trangthai", "tinhtrang", "状況", "状態", "ステータス", "対応状況", "進捗", "進捗状況"] },
    Field {
        name: "result",
        words: &[
            "result", "resolution", "outcome", "ketqua", "ketquaxuly", "cachxuly", "huongxuly", "xuly", "bienphap", "giaiphap", "対応結果", "結果",
            "解決内容", "対応内容", "対応", "対応策", "処置", "対策", "action", "actiontaken", "response", "mitigation",
        ],
    },
    Field { name: "note", words: &["note", "notes", "remark", "remarks", "comment", "comments", "ghichu", "備考", "メモ", "コメント"] },
    Field {
        name: "updated",
        words: &["updated", "lastupdated", "lastupdate", "updatedat", "updatedon", "updatedate", "capnhat", "ngaycapnhat", "capnhatcuoi", "更新日", "最終更新日", "更新", "最終更新"],
    },
];

struct Item<'a> {
    row: &'a Row,
    id: String,
    item: String,
    owners: Vec<String>,
    due: Option<Day>,
    due_blank: bool,
    /// The due cell holds something that is not a date.
    due_bad: bool,
    state: State,
    status: String,
    updated: Option<Day>,
}

struct Options {
    order: Order,
    today: Day,
    stale: i64,
    closed: Vec<String>,
}

/// The comparison form of an item: spaces and case do not count.
fn plain(s: &str) -> String {
    key(s).split_whitespace().collect::<Vec<&str>>().join(" ")
}

/// The rows of a table; `f` takes what could not be read.
fn items<'a>(table: &'a Table, o: &Options, f: &mut Findings) -> Vec<Item<'a>> {
    let mut out: Vec<Item> = Vec::new();
    let mut seen: HashMap<String, usize> = HashMap::new();
    for row in &table.rows {
        let cell = |name: &str| table.cell(row, name);
        let id = cell("id");
        if table.too_wide(row) {
            f.fail("RC09", row.line, id, "more cells than the header has: put a text with a comma in quotes");
        }
        if sheet::blank(id) {
            let shown = text::slice(cell("item"), 0, Some(60));
            if !shown.is_empty() {
                f.fail("RC09", row.line, "", format!("a row without an id was not read: {shown}"));
            }
            continue;
        }
        let mut date = |field: &str| -> Option<Day> {
            let c = cell(field);
            if sheet::blank(c) {
                return None;
            }
            let d = sheet::date(c, o.order);
            if d.is_none() {
                f.fail("RC09", row.line, id, format!("{field} \"{c}\": {}", sheet::date_hint(c)));
            }
            d
        };
        let (due, updated) = (date("due"), date("updated"));
        if let Some(first) = seen.get(&key(id)) {
            f.fail("RC08", row.line, id, format!("the id is already used in line {first}; this row was not compared"));
            continue;
        }
        seen.insert(key(id), row.line);
        let status = cell("status").to_owned();
        let state = if o.closed.contains(&key(&status)) { State::Closed } else { sheet::state(&status) };
        let due_blank = sheet::blank(cell("due"));
        out.push(Item {
            row,
            id: id.to_owned(),
            item: cell("item").to_owned(),
            owners: sheet::people(cell("owner")),
            due,
            due_blank,
            due_bad: due.is_none() && !due_blank,
            state,
            status,
            updated,
        });
    }
    out
}

/// What could not be read in last week's file: no fault of this week, but nothing there was compared.
fn not_compared(prev: &str, lost: &Findings, f: &mut Findings) {
    if lost.0.is_empty() {
        return;
    }
    let one = |x: &sheet::Finding| {
        let id = if x.id.is_empty() { String::new() } else { format!(" [{}]", x.id) };
        format!("line {}{id} {}", x.line, x.text)
    };
    let list: Vec<String> = lost.0.iter().map(one).collect();
    f.check("RC12", 0, "", format!("not compared, {} place(s) of last week's file {prev} cannot be read: {}", list.len(), some(&list, 4)));
}

/// What this week's table alone shows.
fn check_now(table: &Table, now: &[Item], o: &Options, f: &mut Findings) {
    let ids = |list: &[&Item]| list.iter().map(|i| i.id.clone()).collect::<Vec<String>>();
    let open: Vec<&Item> = now.iter().filter(|i| i.state != State::Closed).collect();

    let mut late: Vec<(Day, &Item)> =
        open.iter().filter_map(|i| i.due.filter(|d| *d < o.today).map(|d| (d, *i))).collect();
    late.sort_by_key(|x| x.0);
    if !late.is_empty() {
        let shown: Vec<String> = late
            .iter()
            .map(|(d, i)| format!("{} {} d {}", i.id, o.today - d, i.owners.first().map_or("no owner", String::as_str)))
            .collect();
        f.check("RC03", 0, "", format!("{} open item(s) are overdue on {}: {}", late.len(), iso(o.today), some(&shown, 10)));
    }
    let mut old: Vec<(Day, &Item)> =
        open.iter().filter_map(|i| i.updated.filter(|d| o.today - d > o.stale).map(|d| (d, *i))).collect();
    old.sort_by_key(|x| x.0);
    if !old.is_empty() {
        let shown: Vec<String> = old.iter().map(|(d, i)| format!("{} {} d", i.id, o.today - d)).collect();
        f.check("RC04", 0, "", format!("{} open item(s) without an update for more than {} days: {}", old.len(), o.stale, some(&shown, 10)));
    }
    for (field, what) in [("owner", "an owner"), ("due", "a due date")] {
        let empty: Vec<&Item> =
            open.iter().filter(|i| if field == "owner" { i.owners.is_empty() } else { i.due_blank }).copied().collect();
        if table.has(field) && !empty.is_empty() {
            f.check("RC07", 0, "", format!("{} open item(s) without {what}: {}; ask, do not fill in a guess", empty.len(), some(&ids(&empty), 12)));
        }
    }
    let mut words: BTreeMap<&str, Vec<&Item>> = BTreeMap::new();
    for i in now.iter().filter(|i| i.state == State::Unknown) {
        words.entry(i.status.as_str()).or_default().push(i);
    }
    for (word, list) in words {
        let what = if sheet::blank(word) { "no status".to_owned() } else { format!("the status \"{word}\" is not known, read as open (--closed \"{word}\" if it means closed)") };
        f.check("RC10", 0, "", format!("{what}: {}", some(&ids(&list), 10)));
    }
}

/// Which row of this week belongs to a row of last week.
struct Mates {
    /// Per row of last week.
    of: Vec<Option<usize>>,
    /// Items that kept their text and got another id.
    moved: Vec<(usize, usize)>,
}

fn mates(prev: &[Item], now: &[Item]) -> Mates {
    let by_id: HashMap<String, usize> = now.iter().enumerate().map(|(k, i)| (key(&i.id), k)).collect();
    let once = |list: &[Item]| -> HashMap<String, usize> {
        let mut n: HashMap<String, (usize, usize)> = HashMap::new();
        for (k, i) in list.iter().enumerate().filter(|(_, i)| !i.item.is_empty()) {
            n.entry(plain(&i.item)).or_insert((0, k)).0 += 1;
        }
        n.into_iter().filter(|(_, (c, _))| *c == 1).map(|(t, (_, k))| (t, k)).collect()
    };
    let (texts_prev, texts_now) = (once(prev), once(now));
    let same_id = |i: &Item| by_id.get(&key(&i.id)).copied();
    let moved: Vec<(usize, usize)> = prev
        .iter()
        .enumerate()
        .filter_map(|(k, i)| {
            let t = plain(&i.item);
            let to = *texts_now.get(&t).filter(|_| texts_prev.contains_key(&t))?;
            (same_id(i) != Some(to)).then_some((k, to))
        })
        .collect();
    let mut of: Vec<Option<usize>> = prev.iter().map(&same_id).collect();
    if moved.len() < 2 {
        // one text under a new id: the row went there only when its own id is gone
        for (k, to) in &moved {
            if let Some(m) = of.get_mut(*k).filter(|m| m.is_none()) {
                *m = Some(*to);
            }
        }
        let moved = moved.into_iter().filter(|(k, _)| prev.get(*k).and_then(same_id).is_none()).collect();
        return Mates { of, moved };
    }
    // the list was numbered again: the text says which row is which
    of = prev
        .iter()
        .map(|i| texts_now.get(&plain(&i.item)).copied().or_else(|| same_id(i).filter(|n| now.get(*n).is_some_and(|x| plain(&x.item) == plain(&i.item)))))
        .collect();
    // a row whose text is new: its id says which one it is, unless that row is another item of last week
    let mut taken: HashSet<usize> = of.iter().flatten().copied().collect();
    for (i, m) in prev.iter().zip(&mut of).filter(|(_, m)| m.is_none()) {
        *m = same_id(i).filter(|n| taken.insert(*n));
    }
    Mates { of, moved }
}

#[derive(Default)]
struct Changes {
    new: Vec<String>,
    closed: Vec<String>,
    status: Vec<String>,
    owner: Vec<String>,
    due: Vec<Value>,
    other: Vec<String>,
}

fn compare(old: &Table, new: &Table, prev: &[Item], now: &[Item], o: &Options, f: &mut Findings) -> Changes {
    let m = mates(prev, now);
    let mut c = Changes::default();
    if m.moved.len() > 1 {
        let shown: Vec<String> = m.moved.iter().filter_map(|(a, b)| Some(format!("{} is now {}", prev.get(*a)?.id, now.get(*b)?.id))).collect();
        f.fail("RC01", 0, "", format!("{} item(s) got another id: {}; a number the customer has seen must stay", shown.len(), some(&shown, 6)));
    } else if let Some((a, b)) = m.moved.first().and_then(|(a, b)| Some((prev.get(*a)?, now.get(*b)?))) {
        f.fail("RC01", b.row.line, &b.id, format!("this item was {} last week; a number the customer has seen must stay", a.id));
    }
    let gone: Vec<&str> = old.header.iter().filter(|h| !text::strip(h).is_empty() && !new.has_title(h)).map(|h| text::strip(h)).collect();
    if !gone.is_empty() {
        f.check("RC12", 0, "", format!("column(s) of last week that are gone: {}", gone.join(", ")));
    }
    let both = |field: &str| old.has(field) && new.has(field);
    let absent: Vec<&str> = ["item", "owner", "due"].into_iter().filter(|c| new.has(c) && !old.has(c)).collect();
    if !absent.is_empty() {
        f.check("RC12", 0, "", format!("last week's file has no column for {}: not compared", absent.join(", ")));
    }
    // 2027/1/5 and 2027-01-05 are one date; a cell that cannot be read is no change
    let same = |a: &str, b: &str, dated: bool| {
        let (x, y) = (sheet::date(a, o.order), sheet::date(b, o.order));
        let unread = dated && ((x.is_none() && !sheet::blank(a)) || (y.is_none() && !sheet::blank(b)));
        plain(a) == plain(b) || (x.is_some() && x == y) || unread
    };
    let mut matched = vec![false; now.len()];
    let mut reworded = Vec::new();
    let mut silent = Vec::new();
    let mut bare = Vec::new();
    for (was, mate) in prev.iter().zip(&m.of) {
        let Some((k, is)) = mate.and_then(|k| Some((k, now.get(k)?))) else {
            let what = text::slice(&was.item, 0, Some(60));
            if was.state == State::Closed {
                f.check("RC01", 0, &was.id, format!("gone since last week, was closed ({}): {what}", was.status));
            } else {
                f.fail("RC01", 0, &was.id, format!("gone since last week, was open ({}): {what}", was.status));
            }
            continue;
        };
        if let Some(x) = matched.get_mut(k) {
            *x = true;
        }
        if both("item") && plain(&was.item) != plain(&is.item) {
            reworded.push(is.id.clone());
        }
        let (old_open, new_open) = (was.state != State::Closed, is.state != State::Closed);
        if old_open && !new_open {
            c.closed.push(is.id.clone());
            bare.push(k);
        } else if !old_open && new_open {
            f.check("RC05", is.row.line, &is.id, format!("open again: {} → {}; say why", was.status, is.status));
        } else if key(&was.status) != key(&is.status) {
            c.status.push(format!("{} {} → {}", is.id, was.status, is.status));
        }
        let names = |i: &Item| i.owners.iter().map(|o| key(o)).collect::<Vec<String>>();
        if both("owner") && names(was) != names(is) {
            let show = |i: &Item| if i.owners.is_empty() { "nobody".to_owned() } else { i.owners.join(", ") };
            c.owner.push(format!("{} {} → {}", is.id, show(was), show(is)));
        }
        if new_open && both("due") && was.due != is.due && !was.due_bad && !is.due_bad {
            let show = |i: &Item| i.due.map_or_else(|| "no date".to_owned(), iso);
            let by = was.due.zip(is.due).map_or(String::new(), |(a, b)| format!(" ({:+} days)", b - a));
            if was.due.is_some() {
                f.check("RC02", is.row.line, &is.id, format!("due date moved {} → {}{by}", show(was), show(is)));
            }
            c.due.push(obj! {"id" => is.id.as_str(), "from" => show(was), "to" => show(is)});
        }
        let is_updated = |h: &str| new.title("updated") == text::strip(h);
        let changed: Vec<&str> = old
            .header
            .iter()
            .filter(|h| !text::strip(h).is_empty() && !is_updated(h) && text::strip(h) != old.title("id"))
            .filter(|h| match (old.by_title(was.row, h), new.by_title(is.row, h)) {
                (Some(a), Some(b)) => !same(&a, &b, ["due", "updated"].iter().any(|c| new.has(c) && new.title(c) == text::strip(h))),
                _ => false,
            })
            .map(|h| text::strip(h))
            .collect();
        if !changed.is_empty() {
            c.other.push(format!("{} ({})", is.id, changed.join(", ")));
            let is_read = is.updated.is_some() || sheet::blank(new.cell(is.row, "updated"));
            if both("updated") && is_read && is.updated <= was.updated {
                silent.push(is.id.clone());
            }
        }
    }
    for (k, i) in now.iter().enumerate().filter(|(k, _)| matched.get(*k) == Some(&false)) {
        c.new.push(i.id.clone());
        if i.state == State::Closed {
            bare.push(k);
        }
    }
    if !reworded.is_empty() {
        f.check("RC13", 0, "", format!("the text of {} item(s) is not last week's: {}; same item?", reworded.len(), some(&reworded, 10)));
    }
    if !silent.is_empty() {
        f.check("RC11", 0, "", format!("{} row(s) changed but their \"{}\" date did not: {}", silent.len(), new.title("updated"), some(&silent, 10)));
    }
    no_result(new, now, Some(&bare), f);
    c
}

/// Closed without a word on how. `fresh`: rows closed since last week, when that is known.
fn no_result(table: &Table, now: &[Item], fresh: Option<&[usize]>, f: &mut Findings) {
    let Some(field) = ["result", "note"].into_iter().find(|c| table.has(c)) else { return };
    let empty = |i: &Item| {
        i.state == State::Closed && sheet::blank(table.cell(i.row, field)) && (field == "note" || sheet::blank(table.cell(i.row, "note")))
    };
    let title = table.title(field);
    let (mut now_closed, mut before) = (Vec::new(), Vec::new());
    for (k, i) in now.iter().enumerate().filter(|(_, i)| empty(i)) {
        if fresh.is_some_and(|x| x.contains(&k)) { now_closed.push(i.id.clone()) } else { before.push(i.id.clone()) }
    }
    if !now_closed.is_empty() {
        let text = format!("{} item(s) closed this week with an empty \"{title}\": {}; ask how it ended", now_closed.len(), some(&now_closed, 10));
        if field == "result" { f.fail("RC06", 0, "", text) } else { f.check("RC06", 0, "", text) }
    }
    if !before.is_empty() && field == "result" {
        f.check("RC06", 0, "", format!("{} closed item(s) with an empty \"{title}\": {}", before.len(), some(&before, 10)));
    }
}

fn options(a: &Args) -> Result<Options, QErr> {
    let stale = a.int("stale-days").unwrap_or(STALE_DAYS);
    if stale < 0 {
        return Err(QErr::usage(format!("--stale-days {stale}: write a number of days, 0 or more")));
    }
    let day = |v: &str| sheet::date(v, Order::None).ok_or_else(|| QErr::usage(format!("--today {v}: write YYYY-MM-DD")));
    Ok(Options {
        order: Order::from_arg(a.value("dates")),
        today: day(a.value("today").unwrap_or(&Clock::system().today_iso()))?,
        stale,
        closed: a.values("closed").iter().flat_map(|v| v.split(',')).map(key).filter(|w| !w.is_empty()).collect(),
    })
}

fn run(path: &str, a: &Args) -> Result<(Vec<String>, Vec<String>, Value, Findings), QErr> {
    let o = options(a)?;
    let mut f = Findings::default();
    let table = sheet::read(path, FIELDS, &["id", "status"], a.values("col"))?;
    let now = items(&table, &o, &mut f);
    if now.is_empty() {
        return Err(QErr::code(2, format!("{path}: no row has an id")));
    }
    let missing: Vec<&str> = ["item", "owner", "due", "updated"].into_iter().filter(|c| !table.has(c)).collect();
    if !missing.is_empty() {
        f.check("RC12", 0, "", format!("no column for {}: not checked (--col {}=<header> names one)", missing.join(", "), missing.first().unwrap_or(&"")));
    }
    if !table.has("result") {
        let note = if table.has("note") { "; its note column was read instead" } else { "" };
        f.check("RC12", 0, "", format!("no column for the result of an item{note} (--col result=<header>)"));
    }
    check_now(&table, &now, &o, &mut f);
    let closed = now.iter().filter(|i| i.state == State::Closed).count();
    let head = vec![format!("{path} {DOT} {} items: {} open, {closed} closed {DOT} today {}", now.len(), now.len() - closed, iso(o.today))];
    let mut tail = Vec::new();
    let mut changes = Value::Null;
    if let Some(prev) = a.value("prev") {
        let old = sheet::read(prev, FIELDS, &["id", "status"], a.values("col"))?;
        let mut lost = Findings::default();
        let was = items(&old, &o, &mut lost);
        not_compared(prev, &lost, &mut f);
        let c = compare(&old, &table, &was, &now, &o, &mut f);
        let mut line = |what: &str, list: &[String]| {
            if !list.is_empty() {
                tail.push(format!("{what} ({}): {}", list.len(), some(list, 12)));
            }
        };
        line("New", &c.new);
        line("Closed since last week", &c.closed);
        line("Status changed", &c.status);
        line("Owner changed", &c.owner);
        line("Rows changed", &c.other);
        if tail.is_empty() {
            let whole = lost.0.is_empty() && !f.0.iter().any(|x| ["RC08", "RC09"].contains(&x.code));
            let rest = if whole { "" } else { " in what was compared" };
            let what = if f.0.iter().any(|x| x.code == "RC01") { "Nothing else" } else { "Nothing" };
            tail.push(format!("{what} changed since last week{rest}"));
        }
        changes = obj! {
            "new" => c.new, "closed" => c.closed, "status" => c.status, "owner" => c.owner, "due" => c.due, "rows" => c.other,
        };
    } else {
        f.check("RC12", 0, "", "not compared with last week: no --prev file");
        no_result(&table, &now, None, &mut f);
    }
    f.0.sort_by_key(|x| (x.level, x.code, x.line));
    let json = obj! {
        "file" => path,
        "today" => iso(o.today),
        "result" => if f.count(sheet::Level::Fail) > 0 { "FAIL" } else if f.0.is_empty() { "OK" } else { "CHECK" },
        "items" => now.len(),
        "closed" => closed,
        "changes" => changes,
        "findings" => f.json(),
    };
    Ok((head, tail, json, f))
}

/// `q flow raid-check …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = args::parse(&SPEC, argv)?.filter(|a| !a.flag("help")) else {
        qlib::out::text(HELP);
        return Ok(0);
    };
    let Some(path) = a.pos("now") else {
        return Err(QErr::usage("q flow raid-check: name this week's table, a CSV file (q flow raid-check --help)"));
    };
    let (head, tail, json, found) = run(path, &a)?;
    if a.flag("json") {
        sheet::print_json(&json);
        return Ok(sheet::code(&found));
    }
    Ok(sheet::report("raid-check", &head, &found, &tail, a.flag("all")))
}

#[cfg(test)]
mod tests;
