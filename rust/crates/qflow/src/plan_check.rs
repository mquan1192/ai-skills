//! `q flow plan-check`: a project plan (WBS) saved as CSV. Reads only; no network.
//!
//! What a table hides from the eye and a program can prove: ids, links and loops, dates against links, totals, work
//! against the days there are, people against their capacity, days off. It also adds up what a reader would add up by
//! hand: total work, end date, critical path, slack, load of each person.
//!
//! FAIL only for what contradicts something the files or options say; CHECK for a point a person must confirm. Days
//! off come only from a file that is named. Exit code: 0 no FAIL, 1 a FAIL, 2 wrong use or a file that cannot be read.

mod network;

use crate::core::{self, DOT};
use crate::sheet::{self, Day, Field, Findings, Order, State, Table, iso, iso_day, key, show, some, weekend};
use network::Net;
use qlib::args::{self, Args, Opt, Pos, Spec};
use qlib::err::QErr;
use qlib::pyjson::{Value, f64_value};
use qlib::{obj, text};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

const HELP: &str = include_str!("data/help/plan-check.txt");
const SPEC: Spec = Spec::new(
    "q flow plan-check",
    &[
        Opt::flag("help").short('h'),
        Opt::append("capacity"),
        Opt::append("holidays"),
        Opt::append("country"),
        Opt::append("work-on"),
        Opt::value("deadline"),
        Opt::value("today"),
        Opt::value("dates").choices(&["dmy", "mdy"]),
        Opt::append("col"),
        Opt::flag("links-only"),
        Opt::flag("all"),
        Opt::flag("json"),
    ],
    &[Pos::optional("plan")],
);

const FIELDS: &[Field] = &[
    Field {
        name: "id",
        words: &[
            "id", "ma", "maviec", "macongviec", "wbs", "wbsid", "wbsno", "wbs番号", "wbscode", "taskid", "taskno", "code", "key",
            "タスクid", "タスク番号", "作業番号", "作業id", "管理番号", "番号", "項番", "no", "stt", "#",
        ],
    },
    Field {
        name: "parent",
        words: &["parent", "parentid", "parenttask", "cha", "macha", "vieccha", "thuoc", "親", "親id", "親タスク", "親番号", "親wbs", "親作業", "上位タスク"],
    },
    Field {
        name: "task",
        words: &[
            "task", "taskname", "viec", "tenviec", "congviec", "tencongviec", "noidungcongviec", "hangmuc", "noidung", "タスク", "タスク名",
            "作業", "作業名", "作業項目", "作業内容", "項目", "内容", "name", "title", "activity", "summary", "description",
        ],
    },
    Field { name: "deliverable", words: &["deliverable", "deliverables", "sanpham", "sanphamgiao", "sanphambangiao", "ketqua", "output", "成果物"] },
    Field {
        name: "owner",
        words: &[
            "owner", "owners", "assignee", "assignees", "assignedto", "nguoi", "nguoilam", "nguoiphutrach", "nguoithuchien", "phutrach",
            "担当", "担当者", "作業者", "responsible", "resource", "resources", "person", "who", "pic",
        ],
    },
    Field {
        name: "effort",
        words: &[
            "effort", "effortdays", "effortday", "cong", "congngay", "socong", "socongngay", "ngaycong", "nguoingay", "congsuc", "uocluong",
            "予定工数", "見積工数", "計画工数", "工数", "工数人日", "人日", "見積", "estimate", "estimatedays", "manday", "mandays", "persondays",
        ],
    },
    Field { name: "low", words: &["low", "effortlow", "lowest", "congthap", "congitnhat", "thapnhat", "itnhat", "最小", "最小工数", "工数下限", "下限"] },
    Field { name: "high", words: &["high", "efforthigh", "highest", "congcao", "congnhieunhat", "caonhat", "nhieunhat", "最大", "最大工数", "工数上限", "上限"] },
    Field {
        name: "start",
        words: &[
            "plannedstart", "開始予定日", "予定開始日", "開始予定", "start", "startdate", "batdau", "ngaybatdau", "batdaudukien", "開始日", "開始",
            "着手日", "begin", "from",
        ],
    },
    Field {
        name: "end",
        words: &[
            "plannedend", "plannedfinish", "終了予定日", "予定終了日", "完了予定日", "終了予定", "end", "enddate", "finish", "finishdate", "ketthuc",
            "ngayketthuc", "ketthucdukien", "終了日", "終了", "完了日", "due", "duedate", "期限", "han", "to",
        ],
    },
    Field {
        name: "after",
        words: &[
            "dependson", "depends", "dependencies", "dependency", "predecessor", "predecessors", "after", "blockedby", "viectruoc",
            "congviectruoc", "phuthuoc", "phuthuocvao", "先行", "先行タスク", "先行作業", "先行id", "前提", "前提タスク", "依存", "依存関係", "依存先",
        ],
    },
    Field { name: "status", words: &["status", "state", "trangthai", "tinhtrang", "状況", "状態", "ステータス", "進捗状況", "進捗", "tiendo", "progress"] },
];

const DAYS_OFF: &[Field] = &[
    Field {
        name: "date",
        words: &[
            "date", "day", "ngay", "ngaynghi", "日付", "月日", "国民の祝日休日月日", "年月日", "dates", "period", "start", "startdate", "from",
            "datefrom", "fromdate", "firstday", "begin", "batdau", "ngaybatdau", "nghitu", "tungay", "tu", "thoigian", "thoigiannghi",
            "開始日", "開始", "自", "から", "期間", "休暇期間", "休業期間",
        ],
    },
    // the last day off, when one row holds several
    Field {
        name: "until",
        words: &[
            "until", "till", "to", "end", "enddate", "dateto", "todate", "through", "lastday", "denngay", "den", "nghiden", "denhet", "ketthuc",
            "ngayketthuc", "ngaycuoi", "終了日", "終了", "至", "まで", "最終日",
        ],
    },
    Field { name: "days", words: &["days", "numberofdays", "noofdays", "duration", "songay", "songaynghi", "日数", "休日数", "休暇日数"] },
    Field {
        name: "name",
        words: &["name", "holiday", "ten", "tenngaynghi", "ngayle", "lydo", "名称", "祝日名", "祝日", "休日名", "国民の祝日休日名称", "名前"],
    },
    Field { name: "who", words: &["who", "for", "country", "owner", "nuoc", "quocgia", "nguoi", "apdung", "国", "対象", "担当", "担当者", "scope"] },
];

/// Names that are not one person: their capacity is not known, so nothing about them is certain. A whole word in
/// Latin letters, the start of a Vietnamese name, any part of a Japanese one.
const GROUP_WORDS: &[&str] = &["team", "teams", "group", "all", "everyone", "dept", "department", "members"];
const GROUP_STARTS: &[&str] = &["đội", "nhóm", "cả ", "tất cả", "mọi ", "phòng ", "bên "];
const GROUP_PARTS: &[&str] = &["チーム", "全員", "各", "メンバー", "グループ"];
const CUSTOMERS: &[&str] = &["khách", "customer", "client", "客", "先方", "vendor", "nhà cung cấp", "ベンダ", "ユーザ", "người dùng"];

fn is_group(k: &str) -> bool {
    k.split(|c: char| !c.is_alphanumeric()).any(|w| GROUP_WORDS.contains(&w))
        || GROUP_STARTS.iter().any(|w| k.starts_with(w))
        || GROUP_PARTS.iter().any(|w| k.contains(w))
}

pub(crate) struct Person {
    name: String,
    capacity: f64,
    /// The capacity was given, not assumed to be 1.
    given: bool,
    group: bool,
    customer: bool,
    country: Option<String>,
    off: BTreeSet<Day>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    /// The usual link: starts after the other ends.
    Fs,
    Ss,
    Ff,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Link {
    pub pred: usize,
    pub kind: Kind,
    /// Working days; negative = overlap.
    pub lag: i64,
}

#[derive(Default)]
pub(crate) struct Task {
    line: usize,
    pub id: String,
    deliverable: String,
    pub owners: Vec<usize>,
    /// The cell; `None` when empty or not a number.
    effort: Option<f64>,
    effort_bad: bool,
    range: (Option<f64>, Option<f64>),
    pub start: Option<Day>,
    pub end: Option<Day>,
    state: Option<State>,
    parent: Option<usize>,
    children: Vec<usize>,
    pub links: Vec<Link>,
}

impl Task {
    pub fn leaf(&self) -> bool {
        self.children.is_empty()
    }
    pub fn span(&self) -> Option<(Day, Day)> {
        Some((self.start?, self.end?)).filter(|(a, b)| a <= b)
    }
    fn work(&self) -> f64 {
        self.effort.unwrap_or(0.0)
    }
}

/// The days somebody works.
#[derive(Default)]
pub(crate) struct Calendar {
    /// Day off for everybody -> its name.
    all: BTreeSet<Day>,
    names: BTreeMap<Day, String>,
    /// `--work-on`: worked although it is a weekend or a holiday.
    worked: BTreeSet<Day>,
}

impl Calendar {
    fn base(&self, d: Day) -> bool {
        self.worked.contains(&d) || !(weekend(d) || self.all.contains(&d))
    }
    fn person(&self, p: &Person, d: Day) -> bool {
        self.worked.contains(&d) || (self.base(d) && !p.off.contains(&d))
    }
}

pub(crate) struct Plan {
    pub tasks: Vec<Task>,
    people: Vec<Person>,
    cal: Calendar,
}

impl Plan {
    /// Whether somebody of the task works on this day.
    pub fn open(&self, t: &Task, d: Day) -> bool {
        let mut owners = t.owners.iter().filter_map(|i| self.people.get(*i)).peekable();
        if owners.peek().is_none() { self.cal.base(d) } else { owners.any(|p| self.cal.person(p, d)) }
    }

    /// Working days of a task in `[a, b]`.
    pub fn days(&self, t: &Task, a: Day, b: Day) -> i64 {
        (a..=b).filter(|d| self.open(t, *d)).count().try_into().unwrap_or(0)
    }

    /// Days on which a person can do the task: a task planned to start or end on a weekend is worked there (PL10 says
    /// so once).
    fn own_days(&self, p: &Person, a: Day, b: Day) -> i64 {
        (a..=b).filter(|d| self.cal.person(p, *d) || ((*d == a || *d == b) && weekend(*d))).count().try_into().unwrap_or(0)
    }

    fn owners<'a>(&'a self, t: &'a Task) -> impl Iterator<Item = (usize, &'a Person)> {
        t.owners.iter().filter_map(|i| self.people.get(*i).map(|p| (*i, p)))
    }

    /// Person-days the owners have between start and end.
    fn room(&self, t: &Task) -> f64 {
        let Some((a, b)) = t.span() else { return 0.0 };
        self.owners(t).map(|(_, p)| p.capacity * to_f(self.own_days(p, a, b))).sum()
    }

    /// How full the days of a task are: 0 for a milestone, 1 for a wait or a full-time task.
    pub fn density(&self, t: &Task) -> f64 {
        let Some((a, b)) = t.span() else { return 1.0 };
        let work = t.work();
        let room = self.room(t);
        if work <= 0.0 {
            if a == b { 0.0 } else { 1.0 }
        } else if room <= 0.0 {
            1.0
        } else {
            (work / room).min(1.0)
        }
    }

    pub fn ids(&self, list: &[usize]) -> Vec<String> {
        list.iter().filter_map(|i| self.tasks.get(*i).map(|t| t.id.clone())).collect()
    }

    fn leaves(&self) -> impl Iterator<Item = (usize, &Task)> {
        self.tasks.iter().enumerate().filter(|(_, t)| t.leaf())
    }

    /// The task and what is below it, leaves only.
    pub fn leaves_of(&self, i: usize) -> Vec<usize> {
        let (mut out, mut todo) = (Vec::new(), vec![i]);
        while let Some(i) = todo.pop() {
            match self.tasks.get(i) {
                Some(t) if t.leaf() => out.push(i),
                Some(t) => todo.extend(t.children.iter().rev()),
                None => {}
            }
        }
        out
    }

    /// First start and last end below a task.
    fn rolled(&self, i: usize) -> Option<(Day, Day)> {
        let spans: Vec<(Day, Day)> =
            self.leaves_of(i).iter().filter_map(|l| self.tasks.get(*l).and_then(Task::span)).collect();
        Some((spans.iter().map(|s| s.0).min()?, spans.iter().map(|s| s.1).max()?))
    }

    fn above(&self, mut i: usize, top: usize) -> bool {
        while let Some(p) = self.tasks.get(i).and_then(|t| t.parent) {
            if p == top {
                return true;
            }
            i = p;
        }
        false
    }
}

pub(crate) fn to_f(n: i64) -> f64 {
    // working days of a plan: far below the exact range of f64
    #[allow(clippy::cast_precision_loss)]
    let x = n as f64;
    x
}

/// `3.2`, `3.2FS+2`, `3.2 SS-1d`: the id, the kind, the lag. `Err` = a finish that waits for a start.
fn link_of(token: &str, ids: &HashMap<String, usize>) -> Option<Result<Link, ()>> {
    let t = key(token);
    let whole = |s: &str| ids.get(&key(s)).copied();
    if let Some(pred) = whole(&t) {
        return Some(Ok(Link { pred, kind: Kind::Fs, lag: 0 }));
    }
    // the lag: a sign and a whole number of days at the end
    let bare = t.trim_end_matches(|c: char| c.is_alphabetic() || c == ' ');
    let digits = bare.len() - bare.trim_end_matches(|c: char| c.is_ascii_digit()).len();
    let (head, tail) = bare.split_at(bare.len() - digits);
    let unit = t.get(bare.len()..).unwrap_or("").trim();
    let signed = head.trim_end().strip_suffix(['+', '-']);
    let (head, lag) = match (signed, tail.parse::<i64>().ok()) {
        (Some(h), Some(n)) if matches!(unit, "" | "d" | "day" | "days" | "ngày" | "日") => {
            (h.trim_end(), if head.trim_end().ends_with('-') { -n } else { n })
        }
        _ => (t.as_str(), 0),
    };
    for (word, kind) in [("fs", Some(Kind::Fs)), ("ss", Some(Kind::Ss)), ("ff", Some(Kind::Ff)), ("sf", None)] {
        if let Some(pred) = head.strip_suffix(word).and_then(whole) {
            return Some(kind.map(|kind| Link { pred, kind, lag }).ok_or(()));
        }
    }
    whole(head).filter(|_| lag != 0).map(|pred| Ok(Link { pred, kind: Kind::Fs, lag }))
}

/// `1.2.3` is below `1.2`, else below `1`, when a row has that id.
fn implied_parent(id: &str, ids: &HashMap<String, usize>) -> Option<usize> {
    let mut head = key(id);
    while let Some(cut) = head.rfind(['.', '-', '_']) {
        head.truncate(cut);
        if let Some(i) = ids.get(&head) {
            return Some(*i);
        }
    }
    None
}

fn is_total(name: &str) -> bool {
    matches!(key(name).as_str(), "total" | "sum" | "grand total" | "tổng" | "tổng cộng" | "tổng công" | "合計" | "総計" | "計")
}

struct Loaded {
    plan: Plan,
    /// Rows named "total" without an id: (line, value).
    totals: Vec<(usize, f64)>,
    skipped: usize,
}

struct Options {
    order: Order,
    deadline: Option<Day>,
    today: Option<Day>,
}

fn opt_date(a: &Args, name: &str) -> Result<Option<Day>, QErr> {
    a.value(name)
        .map(|v| sheet::date(v, Order::None).ok_or_else(|| QErr::usage(format!("--{name} {v}: write YYYY-MM-DD"))))
        .transpose()
}

fn load(table: &Table, a: &Args, o: &Options, f: &mut Findings) -> Result<Loaded, QErr> {
    let mut tasks: Vec<Task> = Vec::new();
    let mut raw: Vec<(String, String, String)> = Vec::new(); // parent, after, owner
    let mut ids: HashMap<String, usize> = HashMap::new();
    let (mut totals, mut skipped) = (Vec::new(), 0);
    for row in &table.rows {
        let cell = |name: &str| table.cell(row, name);
        let id = cell("id");
        let name = cell("task");
        let line = row.line;
        if table.too_wide(row) {
            f.fail("PL11", line, id, "more cells than the header has: put a text with a comma in quotes");
        }
        if sheet::blank(id) || (is_total(id) && !is_total(name)) {
            let effort = cell("effort");
            if is_total(name) || is_total(id) {
                totals.extend(sheet::number(effort).map(|n| (line, n)));
            } else if !(sheet::blank(effort) && sheet::blank(cell("start")) && sheet::blank(cell("end"))) {
                f.fail("PL11", line, "", format!("a row with work or dates but no id was not read: {}", text::slice(name, 0, Some(60))));
            } else {
                skipped += 1;
            }
            continue;
        }
        let mut t = Task { line, id: id.to_owned(), ..Task::default() };
        let mut num = |field: &str| -> Option<f64> {
            let c = cell(field);
            if sheet::blank(c) {
                return None;
            }
            let n = sheet::number(c).filter(|n| *n >= 0.0);
            if n.is_none() {
                f.fail("PL11", line, id, format!("{field} \"{c}\" is not a number of days"));
            }
            n
        };
        t.effort = num("effort");
        t.range = (num("low"), num("high"));
        t.effort_bad = t.effort.is_none() && !sheet::blank(cell("effort"));
        let mut date = |field: &str| -> Option<Day> {
            let c = cell(field);
            if sheet::blank(c) {
                return None;
            }
            let d = sheet::date(c, o.order);
            if d.is_none() {
                f.fail("PL11", line, id, format!("{field} \"{c}\": {}", sheet::date_hint(c)));
            }
            d
        };
        (t.start, t.end) = (date("start"), date("end"));
        if !sheet::blank(cell("deliverable")) {
            t.deliverable = cell("deliverable").to_owned();
        }
        t.state = Some(cell("status")).filter(|c| !sheet::blank(c)).map(sheet::state);
        match ids.get(&key(id)) {
            Some(first) => {
                let before = tasks.get(*first).map_or(0, |t| t.line);
                let excel = key(id).split_once('.').is_some_and(|(a, b)| !b.contains('.') && num_only(a) && num_only(b));
                let why = if excel { "; Excel turns 1.10 into 1.1 when it saves a CSV" } else { "" };
                f.fail("PL01", line, id, format!("the id is already used in line {before}{why}"));
            }
            None => {
                ids.insert(key(id), tasks.len());
            }
        }
        raw.push((cell("parent").to_owned(), cell("after").to_owned(), cell("owner").to_owned()));
        tasks.push(t);
    }
    if tasks.is_empty() {
        return Err(QErr::code(2, format!("{}: no row has an id", table.file)));
    }

    let people = people_of(&raw, a, f)?;
    let known: HashMap<String, usize> = people.iter().enumerate().map(|(i, p)| (key(&p.name), i)).collect();
    for (i, (parent, after, owner)) in raw.iter().enumerate() {
        let Some(t) = tasks.get_mut(i) else { continue };
        t.owners = sheet::people(owner).iter().filter_map(|n| known.get(&key(n)).copied()).collect();
        if !table.has("parent") {
            t.parent = implied_parent(&t.id, &ids);
        } else if !sheet::blank(parent) {
            t.parent = ids.get(&key(parent)).copied();
            if t.parent.is_none() {
                f.fail("PL02", t.line, &t.id, format!("the parent \"{parent}\" is not an id of this file"));
            }
        }
        t.parent = t.parent.filter(|p| *p != i);
        if sheet::blank(after) {
            continue;
        }
        let mut one = |token: &str, f: &mut Findings| match link_of(token, &ids) {
            Some(Ok(l)) => t.links.push(l),
            Some(Err(())) => {
                f.check("PL14", t.line, &t.id, format!("the link \"{token}\" (start to finish) is not checked"));
            }
            None => f.fail("PL02", t.line, &t.id, format!("the predecessor \"{token}\" is not an id of this file")),
        };
        if link_of(after, &ids).is_some() {
            one(after, f);
            continue;
        }
        for part in after.split([',', ';', '、', '，', '；', '\n', '\r', '&']).map(text::strip).filter(|p| !sheet::blank(p)) {
            if link_of(part, &ids).is_some() || !part.contains(' ') {
                one(part, f);
            } else {
                part.split(' ').filter(|w| !w.is_empty()).for_each(|w| one(w, f));
            }
        }
    }
    if table.has("parent")
        && raw.iter().all(|r| sheet::blank(&r.0))
        && let Some(t) = tasks.iter().find(|t| t.id.contains('.') && implied_parent(&t.id, &ids).is_some())
    {
        let text = format!("the column \"{}\" is empty, so every task was read as a top one, also {}; fill it, or leave the column out", table.title("parent"), t.id);
        f.check("PL14", 0, "", text);
    }
    cut_parent_loops(&mut tasks, f);
    let below: Vec<(usize, usize)> = tasks.iter().enumerate().filter_map(|(i, t)| Some((t.parent?, i))).collect();
    for (p, i) in below {
        if let Some(t) = tasks.get_mut(p) {
            t.children.push(i);
        }
    }
    Ok(Loaded { plan: Plan { tasks, people, cal: Calendar::default() }, totals, skipped })
}

fn num_only(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

fn cut_parent_loops(tasks: &mut [Task], f: &mut Findings) {
    for i in 0..tasks.len() {
        let (mut at, mut seen) = (i, vec![i]);
        while let Some(p) = tasks.get(at).and_then(|t| t.parent) {
            if p == i {
                let names: Vec<String> = seen.iter().filter_map(|k| tasks.get(*k).map(|t| t.id.clone())).collect();
                let (line, id) = tasks.get(i).map_or((0, String::new()), |t| (t.line, t.id.clone()));
                f.fail("PL03", line, &id, format!("each is the parent of the other: {}", names.join(" → ")));
                if let Some(t) = tasks.get_mut(i) {
                    t.parent = None;
                }
                break;
            }
            if seen.contains(&p) {
                break;
            }
            seen.push(p);
            at = p;
        }
    }
}

fn people_of(raw: &[(String, String, String)], a: &Args, f: &mut Findings) -> Result<Vec<Person>, QErr> {
    let mut people: Vec<Person> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for name in raw.iter().flat_map(|r| sheet::people(&r.2)) {
        let k = key(&name);
        if !seen.insert(k.clone()) {
            continue;
        }
        let customer = CUSTOMERS.iter().any(|w| k.contains(w));
        let group = customer || is_group(&k);
        people.push(Person { name, capacity: 1.0, given: false, group, customer, country: None, off: BTreeSet::new() });
    }
    let mut unknown = Vec::new();
    for (name, value) in sheet::pairs(a.values("capacity"), "capacity")? {
        let share = value.strip_suffix('%').and_then(text::py_float).map(|p| p / 100.0).or_else(|| text::py_float(&value));
        let share = share
            .filter(|c| c.is_finite() && *c >= 0.0)
            .ok_or_else(|| QErr::usage(format!("--capacity {name}={value}: write a part of a day, for example 0.5")))?;
        match people.iter_mut().find(|p| key(&p.name) == sheet::name_key(&name)) {
            Some(p) => (p.capacity, p.given, p.group) = (share, true, false),
            None => unknown.push(name),
        }
    }
    for part in a.values("country").iter().flat_map(|v| v.split(';')).filter(|p| !text::strip(p).is_empty()) {
        let (land, names) = part
            .split_once('=')
            .ok_or_else(|| QErr::usage(format!("--country {part}: write country=names, for example --country \"VN=An,Chi\"")))?;
        for name in sheet::people(names) {
            // a name without a task is no fault here: one list of the team serves every plan
            if let Some(p) = people.iter_mut().find(|p| key(&p.name) == key(&name)) {
                p.country = Some(key(land));
            }
        }
    }
    if !unknown.is_empty() {
        f.check("PL14", 0, "", format!("--capacity names {}, who owns no task of the plan", unknown.join(", ")));
    }
    Ok(people)
}

/// Reads the `--holidays` files into the calendar and the persons. Returns a line about days off that count for nobody.
fn days_off(plan: &mut Plan, a: &Args, o: &Options, years: &BTreeSet<i64>, f: &mut Findings) -> Result<Option<String>, QErr> {
    for v in a.values("work-on").iter().flat_map(|v| v.split([',', ';'])).map(text::strip).filter(|v| !v.is_empty()) {
        let d = sheet::date(v, Order::None).ok_or_else(|| QErr::usage(format!("--work-on {v}: write YYYY-MM-DD")))?;
        plan.cal.worked.insert(d);
    }
    if a.values("holidays").is_empty() {
        f.check("PL14", 0, "", "holidays were not checked: no --holidays file (weekends only)");
        return Ok(None);
    }
    // countries and persons of the options: a day off for one of them who owns no task is no fault
    let parts = |v: &'_ str| v.split_once('=').map(|(a, b)| (key(a), sheet::people(b))).unwrap_or_default();
    let options: Vec<(String, Vec<String>)> = a.values("country").iter().flat_map(|v| v.split(';')).map(parts).collect();
    let known = |w: &str| options.iter().any(|(land, names)| land == w || names.iter().any(|n| key(n) == sheet::name_key(w)));
    // who -> days off in the years of the plan, for a word that is no person of the plan
    let mut lands: BTreeMap<String, BTreeSet<Day>> = BTreeMap::new();
    let mut served: BTreeSet<String> = BTreeSet::new();
    for v in a.values("holidays") {
        let (scope, path) = match v.split_once('=') {
            Some((s, p)) if !std::path::Path::new(v).exists() => (Some(text::strip(s)), text::strip(p)),
            _ => (None, v.as_str()),
        };
        let table = sheet::read(path, DAYS_OFF, &["date"], &[])?;
        let mut covered = BTreeSet::new();
        for row in &table.rows {
            let c = table.cell(row, "date");
            if sheet::blank(c) {
                continue;
            }
            let bad = |field: &str, c: &str, why: &str| QErr::code(2, format!("{path}: line {}: {field} \"{c}\": {why}", row.line));
            let Some((first, mut last)) = sheet::dates(c, o.order) else {
                return Err(bad("date", c, sheet::date_hint(c)));
            };
            let until = table.cell(row, "until");
            if !sheet::blank(until) {
                last = sheet::date(until, o.order).ok_or_else(|| bad("last day", until, sheet::date_hint(until)))?;
                if last < first {
                    return Err(bad("last day", until, &format!("before the first day {}", iso(first))));
                }
            }
            if last - first > 731 {
                return Err(bad("date", c, "more than two years off in one row"));
            }
            let several = sheet::number(table.cell(row, "days")).filter(|n| *n > 1.0 && first == last);
            if let Some(n) = several.filter(|_| years.contains(&sheet::civil(first).0)) {
                let title = table.title("days");
                f.check("PL14", 0, "", format!("{path} line {}: \"{title}\" says {}, but only {} was read as a day off; give the last day in a column \"until\"", row.line, show(n), iso(first)));
            }
            covered.extend(sheet::civil(first).0..=sheet::civil(last).0);
            let own = table.cell(row, "who");
            let who = if sheet::blank(own) { scope.unwrap_or("") } else { own };
            let name = table.cell(row, "name");
            for d in first..=last {
                plan.cal.names.entry(d).or_insert_with(|| if name.is_empty() { "holiday".into() } else { name.to_owned() });
            }
            if sheet::blank(who) || matches!(key(who).as_str(), "all" | "tất cả" | "全員" | "全社") {
                plan.cal.all.extend(first..=last);
                continue;
            }
            for w in who.split([',', ';', '、', '/', '+']).map(key).filter(|w| !w.is_empty()) {
                let (mut person, name) = (false, sheet::name_key(&w));
                for p in &mut plan.people {
                    person |= key(&p.name) == name;
                    if key(&p.name) == name || p.country.as_ref() == Some(&w) {
                        p.off.extend(first..=last);
                    }
                }
                let mut here = (first..=last).filter(|d| years.contains(&sheet::civil(*d).0)).peekable();
                if !person && here.peek().is_some() {
                    served.insert(w.clone());
                    lands.entry(w).or_default().extend(here);
                }
            }
        }
        for title in table.other_dates(o.order) {
            f.check("PL14", 0, "", format!("{path}: the column \"{title}\" holds dates and was not read; the last day of a row stands in a column \"until\""));
        }
        let missing: Vec<String> = years.difference(&covered).map(i64::to_string).collect();
        if !missing.is_empty() {
            f.check("PL14", 0, "", format!("{path} has no day in {}: holidays of that year were not checked", missing.join(", ")));
        }
    }
    let lost: Vec<&str> = plan.people.iter().filter(|p| p.country.is_none()).map(|p| p.name.as_str()).collect();
    if options.is_empty() && !lost.is_empty() {
        if let Some(land) = lands.keys().next() {
            f.check("PL14", 0, "", no_country(&lost, &lands, land));
        }
        return Ok(None);
    }
    let (mut named, nobody): (BTreeMap<_, _>, BTreeMap<_, _>) = lands.into_iter().partition(|(w, _)| known(w));
    named.retain(|w, _| options.iter().any(|(land, _)| land == w));
    if let Some(land) = named.keys().next().filter(|_| !lost.is_empty()) {
        f.check("PL14", 0, "", no_country(&lost, &named, land));
    }
    let days = |n: usize| if n == 1 { "1 day".to_owned() } else { format!("{n} days") };
    let nobody: Vec<String> = nobody.iter().map(|(w, d)| format!("\"{w}\" ({})", days(d.len()))).collect();
    // `Vietnam` in the file and `VN` in the option: a country without a single day off
    let bare: BTreeSet<&String> = plan.people.iter().filter_map(|p| p.country.as_ref()).filter(|c| !served.contains(*c)).collect();
    let everybody = plan.cal.all.iter().any(|d| years.contains(&sheet::civil(*d).0));
    if bare.is_empty() || (nobody.is_empty() && everybody) {
        // one file may serve many countries and the whole team
        return Ok((!nobody.is_empty()).then(|| format!("Days off for nobody in the plan were left out: {}", some(&nobody, 6))));
    }
    let bare: Vec<&String> = bare.into_iter().collect();
    let hint = if nobody.is_empty() { String::new() } else { format!("; the files have days for {}, which matches nobody", some(&nobody, 6)) };
    f.check("PL14", 0, "", format!("no day off in the files for \"{}\" of --country{hint}", some(&bare, 6)));
    Ok(None)
}

fn no_country(lost: &[&str], lands: &BTreeMap<String, BTreeSet<Day>>, land: &str) -> String {
    let lands: Vec<&String> = lands.keys().collect();
    format!("no country given for {}: the holidays of {} were not counted for them; --country \"{land}={}\"", some(lost, 6), some(&lands, 4), lost.join(","))
}

/// Ids, links, dates: what one row or two rows contradict.
fn check_rows(plan: &Plan, table: &Table, totals: &[(usize, f64)], o: &Options, f: &mut Findings) {
    let (mut no_owner, mut no_effort, mut no_product, mut no_date, mut late) = (vec![], vec![], vec![], vec![], vec![]);
    let (has_owner, has_effort) = (table.has("owner"), table.has("effort"));
    let has_dates = table.has("start") && table.has("end");
    for (i, t) in plan.leaves() {
        let customer = plan.owners(t).any(|(_, p)| p.customer);
        let point = t.effort.is_none() && !t.effort_bad && t.start.is_some() && t.start == t.end;
        let quiet = t.effort == Some(0.0) || point || (customer && t.effort.is_none());
        if has_effort && t.effort.is_none() && !t.effort_bad && !quiet {
            no_effort.push(i);
        }
        if has_owner && t.owners.is_empty() && !quiet {
            no_owner.push(i);
        }
        if table.has("deliverable") && t.deliverable.is_empty() && !quiet {
            no_product.push(i);
        }
        let empty = |field: &str| table.rows.iter().find(|r| r.line == t.line).is_some_and(|r| sheet::blank(table.cell(r, field)));
        if has_dates && (empty("start") || empty("end")) {
            no_date.push(i);
        }
        if let (Some(today), Some(end)) = (o.today, t.end)
            && end < today
            && t.state != Some(State::Closed)
        {
            late.push(i);
        }
        if let (Some(e), (low, high)) = (t.effort, t.range)
            && (low.is_some_and(|l| l > e) || high.is_some_and(|h| h < e))
        {
            let side = |v: Option<f64>| v.map_or("?".into(), show);
            f.fail("PL17", t.line, &t.id, format!("effort {} lies outside its own range {} to {}", show(e), side(low), side(high)));
        }
    }
    let lines = |list: &[usize]| list.first().and_then(|i| plan.tasks.get(*i)).map_or(0, |t| t.line);
    let mut group = |list: &[usize], level: sheet::Level, code: &'static str, what: &str| {
        if !list.is_empty() {
            f.add(level, code, lines(list), "", format!("{} task(s) {what}: {}", list.len(), some(&plan.ids(list), 10)));
        }
    };
    group(&no_owner, sheet::Level::Fail, "PL06", "without an owner");
    group(&no_effort, sheet::Level::Fail, "PL06", "without effort (write 0 for a wait or a milestone)");
    group(&no_product, sheet::Level::Check, "PL06", "without a deliverable");
    group(&no_date, sheet::Level::Fail, "PL11", "without a start or an end");
    if table.has("status") {
        group(&late, sheet::Level::Check, "PL16", "should have ended and are not marked done");
    }

    for t in &plan.tasks {
        if let (Some(a), Some(b)) = (t.start, t.end)
            && b < a
        {
            f.fail("PL07", t.line, &t.id, format!("ends {} before it starts {}", iso(b), iso(a)));
        }
    }
    for (i, t) in plan.tasks.iter().enumerate().filter(|(_, t)| !t.leaf()) {
        let below = plan.leaves_of(i);
        let leaves: Vec<&Task> = below.iter().filter_map(|l| plan.tasks.get(*l)).collect();
        let sum: f64 = leaves.iter().map(|l| l.work()).sum();
        let sure = leaves.iter().all(|l| !l.effort_bad) && !no_effort.iter().any(|n| below.contains(n));
        if let Some(own) = t.effort
            && (own - sum).abs() > 0.051
            && (sure || own < sum)
        {
            f.fail("PL05", t.line, &t.id, format!("total {} but the tasks below add up to {}", show(own), show(sum)));
        }
        let Some((first, last)) = plan.rolled(i) else { continue };
        if t.start.is_some_and(|s| s > first) || t.end.is_some_and(|e| e < last) {
            f.fail("PL12", t.line, &t.id, format!("the tasks below run {} to {}, outside its own dates", iso(first), iso(last)));
        } else if t.start.is_some_and(|s| s < first) || t.end.is_some_and(|e| e > last) {
            f.check("PL12", t.line, &t.id, format!("its dates are wider than the tasks below ({} to {})", iso(first), iso(last)));
        }
    }
    let all: f64 = plan.leaves().map(|(_, t)| t.work()).sum();
    for (line, n) in totals {
        if (n - all).abs() > 0.051 {
            f.fail("PL05", *line, "", format!("the total row says {} but the tasks add up to {}", show(*n), show(all)));
        }
    }
}

/// Links against dates, on the rows as written (a parent stands for all tasks below it).
fn check_links(plan: &Plan, f: &mut Findings) {
    let mut same_day = Vec::new();
    for (i, t) in plan.tasks.iter().enumerate() {
        for l in &t.links {
            let Some(p) = plan.tasks.get(l.pred) else { continue };
            if l.pred == i || plan.above(i, l.pred) || plan.above(l.pred, i) {
                continue; // PL03
            }
            let (Some((ss, se)), Some((ps, pe))) = (plan.rolled(i), plan.rolled(l.pred)) else { continue };
            let one = Task { owners: t.owners.clone(), ..Task::default() };
            if network::holds(plan, &one, *l, false, (ps, pe), (ss, se)) {
                continue;
            }
            let lag = match l.lag {
                0 => String::new(),
                n if n > 0 => format!(" + {n} day(s)"),
                n => format!(", {} day(s) of overlap allowed", -n),
            };
            if l.kind == Kind::Fs && l.lag == 0 && ss == pe {
                if t.leaf() && p.leaf() && plan.density(p) + plan.density(t) > 1.001 {
                    same_day.push(format!("{} on {}", t.id, p.id));
                }
                continue;
            }
            let text = match l.kind {
                Kind::Fs => format!("starts {} but its predecessor {} ends {}{lag}", iso(ss), p.id, iso(pe)),
                Kind::Ss => format!("starts {} but may start only after {} has started {}{lag}", iso(ss), p.id, iso(ps)),
                Kind::Ff => format!("ends {} but may end only after {} has ended {}{lag}", iso(se), p.id, iso(pe)),
            };
            f.fail("PL04", t.line, &t.id, text);
        }
    }
    if !same_day.is_empty() {
        let n = same_day.len();
        f.check("PL04", 0, "", format!("{n} task(s) start on the last full day of the predecessor: {}", some(&same_day, 6)));
    }
}

fn check_days(plan: &Plan, f: &mut Findings) {
    for (_, t) in plan.leaves() {
        let Some((a, b)) = t.span() else { continue };
        let ends: Vec<(&str, Day)> = if a == b { vec![("is", a)] } else { vec![("starts", a), ("ends", b)] };
        for (word, d) in ends {
            if plan.open(t, d) {
                continue;
            }
            if weekend(d) {
                f.check("PL10", t.line, &t.id, format!("{word} on a weekend ({}); worked on purpose: --work-on {}", iso_day(d), iso(d)));
            } else {
                let name = plan.cal.names.get(&d).map_or("holiday", String::as_str);
                let who: Vec<&str> = plan.owners(t).map(|(_, p)| p.name.as_str()).collect();
                let who = if who.is_empty() { String::new() } else { format!(" for {}", some(&who, 3)) };
                f.fail("PL10", t.line, &t.id, format!("{word} on a day off{who}: {} {name}", iso_day(d)));
            }
        }
        let work = t.work();
        let room = plan.room(t);
        if work <= 0.0 || t.owners.is_empty() || work <= room * 1.001 + 1e-9 {
            continue;
        }
        let who: Vec<String> = plan.owners(t).map(|(_, p)| format!("{} at {}", p.name, show(p.capacity))).collect();
        let text = format!(
            "{} day(s) of work, but {} to {} has {} for {}",
            show(work),
            iso(a),
            iso(b),
            show(room),
            who.join(", ")
        );
        if plan.owners(t).any(|(_, p)| p.group) {
            f.check("PL08", t.line, &t.id, format!("{text}; more than one person: --capacity \"name=3\""));
        } else {
            f.fail("PL08", t.line, &t.id, text);
        }
    }
}

pub(crate) struct Load {
    name: String,
    work: f64,
    /// Capacity between the first and the last day of the plan.
    room: f64,
    capacity: f64,
}

/// A person against the days there are. FAIL when no order of work fits: some stretch of days holds more work that must
/// be done inside it than the person has there. CHECK when it fits only by leaving some tasks still while others run.
fn check_load(plan: &Plan, span: (Day, Day), f: &mut Findings) -> Vec<Load> {
    let mut out = Vec::new();
    let mut skipped = Vec::new();
    for (i, p) in plan.people.iter().enumerate() {
        let mine: Vec<(&Task, Day, Day)> = plan
            .leaves()
            .filter(|(_, t)| t.owners.contains(&i) && t.work() > 0.0)
            .filter_map(|(_, t)| t.span().map(|(a, b)| (t, a, b)))
            .collect();
        if mine.is_empty() {
            continue;
        }
        let works = |d: Day| plan.cal.person(p, d) || (weekend(d) && mine.iter().any(|(_, a, b)| d == *a || d == *b));
        // the part of each task that falls to this person: by capacity, never more than fits (PL08 says that)
        let part = |t: &Task, a: Day, b: Day| {
            let own = p.capacity * to_f(plan.own_days(p, a, b));
            let room = plan.room(t);
            if room > 0.0 { (t.work() * own / room).min(own) } else { 0.0 }
        };
        let work: f64 = mine.iter().map(|(t, a, b)| part(t, *a, *b)).sum();
        let room = p.capacity * to_f((span.0..=span.1).filter(|d| works(*d)).count().try_into().unwrap_or(0));
        if p.group {
            skipped.push(p.name.as_str());
            continue;
        }
        out.push(Load { name: p.name.clone(), work, room, capacity: p.capacity });
        // what the others cannot take over must be done by this person
        let must = |t: &Task, a: Day, b: Day| {
            let own = p.capacity * to_f(plan.own_days(p, a, b));
            (t.work() - (plan.room(t) - own)).clamp(0.0, own)
        };
        let mut left: Vec<(&Task, Day, Day, f64)> = mine.iter().map(|(t, a, b)| (*t, *a, *b, must(t, *a, *b))).collect();
        left.sort_by_key(|x| x.2);
        let mut taken: Vec<(Day, Day)> = Vec::new();
        for _ in 0..5 {
            let mut worst: Option<(f64, f64, f64, Day, Day)> = None;
            let starts: BTreeSet<Day> = left.iter().map(|x| x.1).collect();
            for a in starts {
                let (mut need, mut have, mut at) = (0.0, 0.0, a);
                for (k, (_, _, b, w)) in left.iter().enumerate().filter(|(_, x)| x.1 >= a) {
                    need += w;
                    while at <= *b {
                        have += if works(at) { p.capacity } else { 0.0 };
                        at += 1;
                    }
                    if left.get(k + 1).is_some_and(|n| n.2 == *b && n.1 >= a) {
                        continue; // more tasks end on the same day
                    }
                    let over = need - have;
                    if over > (have * 0.001).max(0.01) && worst.is_none_or(|x| over > x.0 + 1e-9) {
                        worst = Some((over, need, have, a, *b));
                    }
                }
            }
            let Some((_, need, have, a, b)) = worst else { break };
            let inside: Vec<String> = left.iter().filter(|x| x.1 >= a && x.2 <= b && x.3 > 0.0).map(|x| x.0.id.clone()).collect();
            let rate = if have > 0.0 { format!("{:.0} %", need / have * 100.0) } else { "no working day".into() };
            f.fail(
                "PL09",
                0,
                &p.name,
                format!("{} day(s) of work in {} to {}, which has {} ({rate}): {}", show(need), iso(a), iso(b), show(have), some(&inside, 6)),
            );
            left.retain(|x| x.1 > b || x.2 < a);
            taken.push((a, b));
        }
        spread(plan, p, &mine, &works, &must, &taken, f);
    }
    if !skipped.is_empty() {
        f.check(
            "PL14",
            0,
            "",
            format!("load not checked for {}: not one person; --capacity \"{}=3\" sets it", some(&skipped, 5), skipped.first().unwrap_or(&"")),
        );
    }
    out
}

/// Work spread evenly over the days of each task, added up by week. Of a task with several owners only what the others
/// cannot take over counts: how they share it is not in the file.
fn spread(
    plan: &Plan,
    p: &Person,
    mine: &[(&Task, Day, Day)],
    works: &dyn Fn(Day) -> bool,
    must: &dyn Fn(&Task, Day, Day) -> f64,
    taken: &[(Day, Day)],
    f: &mut Findings,
) {
    // the same work spread in two ways; a week counts as too full only when both say so
    let mut load: BTreeMap<Day, f64> = BTreeMap::new();
    let mut packed: BTreeMap<Day, f64> = BTreeMap::new();
    for (t, a, b) in mine {
        let days: Vec<Day> = (*a..=*b).filter(|d| plan.cal.person(p, *d) || ((d == a || d == b) && weekend(*d))).collect();
        // one task ends and the next starts on the same day: that day takes only what the other days cannot hold
        let seam = |d: Day| mine.iter().any(|(_, x, y)| (d == *b && d == *x && y > b) || (d == *a && d == *y && x < a));
        let count = |on: bool| to_f(days.iter().filter(|d| seam(**d) == on).count().try_into().unwrap_or(0));
        let work = must(t, *a, *b);
        let inner = if count(false) > 0.0 { (work / count(false)).min(p.capacity) } else { 0.0 };
        let edge = (work - inner * count(false)) / count(true).max(1.0);
        let even = work / (count(true) + count(false)).max(1.0);
        for d in days {
            *packed.entry(d).or_default() += if seam(d) { edge } else { inner };
            *load.entry(d).or_default() += even;
        }
    }
    let monday = |d: Day| d - sheet::weekday(d);
    let weeks: BTreeSet<Day> = load.keys().map(|d| monday(*d)).collect();
    let mut over: Vec<(Day, f64)> = Vec::new();
    let mut days = 0;
    for w in weeks {
        if taken.iter().any(|(a, b)| *a <= w + 6 && *b >= w) {
            continue;
        }
        let have = p.capacity * to_f((w..w + 7).filter(|d| works(*d)).count().try_into().unwrap_or(0));
        let sum = |of: &BTreeMap<Day, f64>| of.range(w..w + 7).map(|(_, v)| v).sum::<f64>();
        let need = sum(&load).min(sum(&packed));
        if have > 0.0 && need > have * 1.05 {
            over.push((w, need / have * 100.0));
            days += load.range(w..w + 7).filter(|(_, v)| **v > p.capacity * 1.05).count();
        }
    }
    let Some(worst) = over.iter().copied().reduce(|a, b| if b.1 > a.1 { b } else { a }) else { return };
    let busy: Vec<String> =
        mine.iter().filter(|(_, a, b)| *a <= worst.0 + 6 && *b >= worst.0).map(|(t, _, _)| t.id.clone()).collect();
    let weeks: Vec<String> = over.iter().map(|(w, r)| format!("{} {r:.0} %", iso(*w))).collect();
    f.check(
        "PL09",
        0,
        &p.name,
        format!(
            "above capacity on {days} day(s) in {} week(s) when each task is spread evenly; weeks of {}; in the worst one: {}",
            over.len(),
            some(&weeks, 5),
            some(&busy, 6)
        ),
    );
}

fn check_ids(plan: &Plan, f: &mut Findings) {
    let bad = |id: &str| {
        id.split_once('.').is_some_and(|(a, b)| num_only(a) && num_only(b) && b.ends_with('0'))
            || id.split_once(['-', '/']).is_some_and(|(a, b)| num_only(a) && num_only(b) && a.len() < 3 && b.len() < 3)
    };
    let hit: Vec<&str> = plan.tasks.iter().filter(|t| bad(&t.id)).map(|t| t.id.as_str()).collect();
    if !hit.is_empty() {
        f.check(
            "PL15",
            0,
            "",
            format!("Excel changes these ids when it opens and saves the CSV (1.10 becomes 1.1): {}; start ids with a letter, A1.10", some(&hit, 8)),
        );
    }
}

/// Whether the header of a column of work leaves room for days: `Effort (hrs)`, `工数[h]`, `見積(人月)` do not. The remark in
/// brackets decides, else the name; of two units the first one: `Effort (days, 8 h each)`.
fn in_days(title: &str) -> bool {
    let t = key(title);
    let remark = t.split_once(['(', '[', '【']).map_or("", |x| x.1);
    [remark, &t].into_iter().find_map(unit_is_day).unwrap_or(true)
}

fn unit_is_day(t: &str) -> Option<bool> {
    const DAYS: &[&str] = &["d", "day", "days", "md", "pd", "manday", "mandays", "ngày", "ngay"];
    const OTHER: &[&str] = &[
        "h", "hr", "hrs", "hour", "hours", "mh", "manhour", "manhours", "giờ", "gio", "minute", "minutes", "phút", "week",
        "weeks", "wk", "wks", "tuần", "month", "months", "mm", "manmonth", "manmonths", "tháng", "thang", "year", "years", "sp", "pt", "pts",
        "point", "points",
    ];
    const DAYS_JA: &[&str] = &["人日", "日"];
    const OTHER_JA: &[&str] = &["人月", "人時", "人年", "時間", "ヶ月", "か月", "カ月"];
    // 工数[時], but not 見積時工数
    const ENDS_JA: &[char] = &['時', '月', '週', '分'];
    let latin = |c: char| c.is_alphabetic() && !matches!(c, '\u{3040}'..='\u{30ff}' | '\u{4e00}'..='\u{9fff}');
    let mut rest = t;
    while let Some(c) = rest.chars().next() {
        let word = rest.split(|c| !latin(c)).next().unwrap_or("");
        if DAYS.contains(&word) || DAYS_JA.iter().any(|w| rest.starts_with(w)) {
            return Some(true);
        }
        if OTHER.contains(&word) || OTHER_JA.iter().any(|w| rest.starts_with(w))
            || rest.strip_prefix(ENDS_JA).is_some_and(|x| x.is_empty() || x.starts_with([')', ']', '】', '/']))
        {
            return Some(false);
        }
        rest = rest.get(word.len().max(c.len_utf8())..).unwrap_or("");
    }
    None
}

struct Answer {
    head: Vec<String>,
    tail: Vec<String>,
    json: Value,
    found: Findings,
}

fn run(path: &str, a: &Args) -> Result<Answer, QErr> {
    let o = Options { order: Order::from_arg(a.value("dates")), deadline: opt_date(a, "deadline")?, today: opt_date(a, "today")? };
    let mut f = Findings::default();
    let table = sheet::read(path, FIELDS, &["id", "task"], a.values("col"))?;
    for field in ["effort", "low", "high"] {
        if !in_days(table.title(field)) {
            return Err(QErr::code(2, format!("{path}: the column \"{}\" is not in days of one person; give a column in days", core::one_line(table.title(field)))));
        }
    }
    let Loaded { mut plan, totals, skipped } = load(&table, a, &o, &mut f)?;
    for (field, used, _) in &table.twice {
        f.check("PL14", 0, "", format!("two columns \"{used}\"; the first was read as {field}"));
    }
    let missing: Vec<&str> =
        ["owner", "effort", "deliverable", "start", "end", "after"].into_iter().filter(|c| !table.has(c)).collect();
    if !missing.is_empty() {
        f.check(
            "PL14",
            0,
            "",
            format!("no column for {}: what depends on it was not checked (--col {}=<header> names one)", missing.join(", "), missing.first().unwrap_or(&"")),
        );
    }
    let spans: Vec<(Day, Day)> = plan.leaves().filter_map(|(_, t)| t.span()).collect();
    let span = spans.iter().map(|s| s.0).min().zip(spans.iter().map(|s| s.1).max());
    let years: BTreeSet<i64> = span.map_or(BTreeSet::new(), |(x, y)| (sheet::civil(x).0..=sheet::civil(y).0).collect());
    let note = days_off(&mut plan, a, &o, &years, &mut f)?;
    check_rows(&plan, &table, &totals, &o, &mut f);
    check_links(&plan, &mut f);
    check_days(&plan, &mut f);
    check_ids(&plan, &mut f);
    let load = span.map_or(Vec::new(), |s| check_load(&plan, s, &mut f));
    if let (Some(d), Some((_, end))) = (o.deadline, span)
        && end > d
    {
        let days = (d + 1..=end).filter(|x| plan.cal.base(*x)).count();
        f.fail("PL13", 0, "", format!("the plan ends {}, {days} working day(s) after the deadline {}", iso(end), iso(d)));
    }
    let net = Net::new(&plan, !a.flag("links-only"));
    let all = a.flag("all");
    for (line, id, text) in net.loops(&plan, all) {
        f.fail("PL03", line, &id, text);
    }
    f.0.sort_by_key(|x| (x.level, x.code, x.line));
    let mut out = answer(path, &plan, &net, load, span, f, all);
    if skipped > 0 {
        out.head.push(format!("{skipped} row(s) without an id, dates or work were left out"));
    }
    out.head.extend(note);
    Ok(out)
}

fn answer(path: &str, plan: &Plan, net: &Net, load: Vec<Load>, span: Option<(Day, Day)>, found: Findings, all: bool) -> Answer {
    let leaves: Vec<&Task> = plan.leaves().map(|(_, t)| t).collect();
    let work: f64 = leaves.iter().map(|t| t.work()).sum();
    let ranged = leaves.iter().any(|t| t.range.0.is_some() && t.range.1.is_some());
    let side = |pick: fn(&Task) -> Option<f64>| leaves.iter().map(|t| pick(t).or(t.effort).unwrap_or(0.0)).sum::<f64>();
    let (low, high) = (side(|t| t.range.0), side(|t| t.range.1));
    let range = if ranged { format!(" (range {} to {})", show(low), show(high)) } else { String::new() };
    let head = vec![format!(
        "{path} {DOT} {} tasks under {} parents {DOT} {} days of work{range}",
        leaves.len(),
        plan.tasks.len() - leaves.len(),
        show(work)
    )];
    let working = span.map(|(a, b)| (a..=b).filter(|d| plan.cal.base(*d)).count());
    let (path_ids, slack) = net.answer(plan);
    let mut tail = Vec::new();
    if let (Some((a, b)), Some(n)) = (span, working) {
        tail.push(format!("Dates: {} to {}, {n} working days", iso_day(a), iso_day(b)));
    }
    if !load.is_empty() {
        let one = |l: &Load| {
            let rate = if l.room > 0.0 { l.work / l.room * 100.0 } else { 0.0 };
            let cap = if (l.capacity - 1.0).abs() < 1e-9 { String::new() } else { format!(" at {}", show(l.capacity)) };
            format!("{}{cap} {} of {} ({rate:.0} %)", l.name, show(l.work), show(l.room))
        };
        let rows: Vec<String> = load.iter().map(one).collect();
        tail.push(format!("Work of available days: {}", some(&rows, 12)));
        let guess: Vec<&str> = plan.people.iter().filter(|p| !p.given && !p.group).map(|p| p.name.as_str()).collect();
        if !guess.is_empty() {
            tail.push(format!("Full time assumed for {}; part time: --capacity \"name=0.5\"", some(&guess, 8)));
        }
    }
    tail.extend(net.lines(plan, &path_ids, &slack, all));
    let slack_json: BTreeMap<String, i64> =
        slack.iter().filter_map(|(i, n)| plan.tasks.get(*i).map(|t| (t.id.clone(), *n))).collect();
    let slack_json: Vec<Value> = slack_json.iter().map(|(id, n)| obj! {"id" => id.as_str(), "days" => *n}).collect();
    let people: Vec<Value> = load
        .iter()
        .map(|l| obj! {"name" => l.name.as_str(), "capacity" => f64_value(l.capacity), "work" => f64_value(l.work), "available" => f64_value(l.room)})
        .collect();
    let json = obj! {
        "file" => path,
        "result" => if found.count(sheet::Level::Fail) > 0 { "FAIL" } else if found.0.is_empty() { "OK" } else { "CHECK" },
        "tasks" => leaves.len(),
        "effort" => f64_value(work),
        "effort_low" => if ranged { f64_value(low) } else { Value::Null },
        "effort_high" => if ranged { f64_value(high) } else { Value::Null },
        "start" => span.map_or(Value::Null, |s| Value::from(iso(s.0))),
        "end" => span.map_or(Value::Null, |s| Value::from(iso(s.1))),
        "working_days" => working.map_or(Value::Null, Value::from),
        "critical_path" => plan.ids(&path_ids.iter().map(|x| x.task).collect::<Vec<usize>>()),
        "slack" => slack_json,
        "people" => people,
        "findings" => found.json(),
    };
    Answer { head, tail, json, found }
}

/// `q flow plan-check …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = args::parse(&SPEC, argv)?.filter(|a| !a.flag("help")) else {
        qlib::out::text(HELP);
        return Ok(0);
    };
    let Some(path) = a.pos("plan") else {
        return Err(QErr::usage("q flow plan-check: name the plan, a CSV file (q flow plan-check --help)"));
    };
    let r = run(path, &a)?;
    if a.flag("json") {
        sheet::print_json(&r.json);
        return Ok(sheet::code(&r.found));
    }
    Ok(sheet::report("plan-check", &r.head, &r.found, &r.tail, a.flag("all")))
}

#[cfg(test)]
mod tests;
