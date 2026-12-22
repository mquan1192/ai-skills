//! test_cards_steplog.py: named steps per task (start / end / wait / resume), report (tables, filters, CSV), task-id
//! aliases, purge (whole pairs only, to the trash with TRASH-LOG.md); and several processes on one log.

use crate::core::{self, now, path_list_under, sha256_file, strftime};
use crate::steplog::{self, Line, add_months, add_step_line};
use crate::testkit::{CFG, Ran, Tree, json, run_in, solo_tree, tree};
use qlib::pyjson::Value;
use qlib::time::PyDt;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

const T: &str = "T-20260112-99";
const HOUR: u64 = 3600;

fn step(t: &Tree, args: &[&str]) -> Ran {
    t.run(&[&["steplog"], args].concat())
}

/// The log of this month below the folder `steps`.
fn month_log(log: &str) -> String {
    format!("{log}/steps/{}.jsonl", strftime(&now(), "%Y-%m"))
}

fn lines(t: &Tree, rel: &str) -> Vec<String> {
    let text = std::fs::read_to_string(t.p(rel)).unwrap_or_default();
    text.split('\n').filter(|l| !l.is_empty()).map(str::to_owned).collect()
}

fn last(t: &Tree, rel: &str) -> Value {
    json(lines(t, rel).last().unwrap())
}

/// One line as the log holds it; `rest` = step, type, session, result, note.
fn ev(at: &str, event: &str, task: &str, rest: [&str; 5]) -> String {
    let v = |x: &str| if x.is_empty() { "null".to_owned() } else { format!("\"{x}\"") };
    let [step, ty, session, result, note] = rest.map(v);
    format!(
        "{{\"at\":\"{at}\",\"event\":\"{event}\",\"task\":\"{task}\",\"step\":{step},\"type\":{ty},\
         \"session\":{session},\"model\":null,\"result\":{result},\"note\":{note}}}"
    )
}

/// Every file with its hash.
fn state(t: &Tree) -> Vec<(String, String)> {
    let all = path_list_under(&t.w, &[]).unwrap();
    all.into_iter().map(|e| (e.rel, sha256_file(&e.full).unwrap())).collect()
}

/// `days` days ago at `hour`:`minute`.
fn ago(days: u64, hour: u64, minute: u64) -> PyDt {
    let day = steplog::midnight(&now());
    PyDt {
        naive: day.naive - Duration::from_secs(days * 24 * HOUR) + Duration::from_secs(hour * HOUR + minute * 60),
        ..day
    }
}

fn iso(at: &PyDt) -> String {
    strftime(at, "%Y-%m-%dT%H:%M:%S")
}

#[test]
fn patterns_compile() {
    assert_eq!(qlib::re::force_all(&steplog::statics()), Vec::<String>::new());
}

#[test]
fn start_end_wait_resume() {
    let t = tree("steplog");
    let log = &month_log("process-log");
    let start = ["start", T, "--step", "BUILD", "--as", "Dev"];
    let with = |more: &[&str]| step(&t, &[&start, more].concat());
    step(&t, &["start", T, "--step", "FOO", "--as", "Dev"]).refused(r"unknown step code 'FOO' \(allowed: INTAKE, ");
    step(&t, &["start", T, "--as", "Dev"]).refused(r"--step is required \(INTAKE, POLICY");
    step(&t, &["start", "T-1", "--step", "BUILD", "--as", "Dev"]).refused("task 'T-1' is not a T-ID");
    step(&t, &["start", "--step", "BUILD", "--as", "Dev"]).refused("<task> is required");
    step(&t, &["start", T, "--step", "BUILD"]).refused("--as <session title> is required for start");
    step(&t, &["start", T, "--step", "BUILD", "--as", " "]).refused("--as <session title> is required for start");
    step(&t, &["start", T, "--step", "OTHER", "--as", "Dev"]).refused("OTHER needs --note");
    with(&["--type", "Bad Type"]).refused("--type 'Bad Type' must be a short lowercase slug");
    let secret = ["Zq", "x9Abcdefgh12345"].concat();
    with(&["--note", &["pass", "word = \"", &secret, "\""].concat()]).refused("secret").lacks(&secret);
    with(&["--note", &["ring lo", "cal_", &qlib::rand::uuid4().unwrap()].concat()]).refused("rule session-id");
    with(&["--note", &"\u{1ea1}".repeat(301)]).refused("--note is longer than 300 characters");
    step(&t, &["jump", T]).refused("action 'jump' is not start, end");
    step(&t, &[]).refused("action '' is not start, end");
    assert!(!t.p("process-log").exists(), "nothing is written by a refusal");

    let before = strftime(&now(), "%Y-%m-%dT%H:%M:%S");
    let r = step(
        &t,
        &[
            "start",
            T,
            "--step",
            "build",
            "--as",
            "Dev-1",
            "--type",
            "card",
            "--model",
            "Opus high",
            "--note",
            "two\nlines",
        ],
    );
    r.ok().has(&format!("OK: start {T} BUILD ")).has(" (Dev-1) -> process-log/steps/");
    assert_eq!(lines(&t, log).len(), 1);
    let o = last(&t, log);
    let keys: Vec<&String> = o.as_object().unwrap().keys().collect();
    assert_eq!(keys, ["at", "event", "task", "step", "type", "session", "model", "result", "note"]);
    let at = o["at"].as_str().unwrap();
    assert!(before.as_str() <= at && at <= strftime(&now(), "%Y-%m-%dT%H:%M:%S").as_str());
    assert_eq!((&o["event"], &o["step"], &o["type"]), (&"start".into(), &"BUILD".into(), &"card".into()));
    assert_eq!((&o["session"], &o["model"]), (&"Dev-1".into(), &"Opus high".into()));
    assert_eq!((&o["note"], &o["result"]), (&"two lines".into(), &Value::Null));
    let b1 = t.read(log);
    assert!(b1.starts_with("{\"at\":\"") && b1.ends_with("}\n") && !b1.contains('\r'), "no BOM, LF");
    step(&t, &["start", T, "--step", "BUILD", "--as", "dev-1"])
        .refused(&format!("{T} BUILD already started at .*end {T} --step BUILD --result PARTIAL"));
    assert_eq!(t.read(log), b1);
    step(&t, &["start", T, "--step", "BUILD", "--as", "Dev-2"]).ok(); // a parallel part

    step(&t, &["wait", T]).refused("wait needs --note");
    step(&t, &["resume", T]).refused("is not waiting");
    step(&t, &["wait", T, "--note", "owner chooses A or B", "--as", "Lead-1"]).ok().has(&format!("OK: wait {T} "));
    step(&t, &["wait", T, "--note", "again"]).refused("already waiting since .*; resume it first");
    step(&t, &["resume", T]).ok().matches(r"^OK: resume T-20260112-99 \S+ \S+ - waited \d+\.\d min\n$");
    let b2 = t.read(log);
    step(&t, &["end", T, "--step", "BUILD"]).refused(r"2 open starts for .* \(Dev-1, Dev-2\); give --as");
    step(&t, &["end", T, "--step", "BUILD", "--as", "Dev-2", "--result", "maybe"])
        .refused(r"--result 'maybe' \(allowed: OK, NG, PARTIAL\)");
    step(&t, &["end", T, "--step", "BUILD", "--as", "Dev-3"])
        .refused("no open start for T-20260112-99 BUILD by Dev-3 ");
    assert_eq!(t.read(log), b2);

    step(&t, &["end", T, "--step", "BUILD", "--as", "dev-2", "--result", "partial"]).ok();
    let o = last(&t, log);
    assert_eq!((&o["event"], &o["result"], &o["session"]), (&"end".into(), &"PARTIAL".into(), &"Dev-2".into()));
    step(&t, &["end", T, "--step", "BUILD"]).ok().matches(r"BUILD OK \S+ \S+ - \d+\.\d min \(waiting \d+\.\d min\)\n$");
    let o = last(&t, log);
    assert_eq!((&o["session"], &o["result"]), (&"Dev-1".into(), &"OK".into()));
    assert_eq!((&o["type"], &o["model"]), (&"card".into(), &"Opus high".into()));
    let b3 = t.read(log);
    step(&t, &["end", T, "--step", "BUILD"]).refused("no open start for T-20260112-99 BUILD \\(start it first");
    assert_eq!(t.read(log), b3);
    assert_eq!(lines(&t, log).iter().filter(|l| json(l).is_object()).count(), 6);
    assert!(b3.starts_with(&b1), "append-only");
}

#[test]
fn a_line_keeps_odd_text_and_mends_the_line_before() {
    let t = tree("steplog-line");
    let log = &month_log("process-log");
    t.write(log, "{\"half\": 1"); // a writer that was stopped in the middle
    step(&t, &["wait", T, "--note", "say \"\u{1ea1}\" or \\ \u{1}"]).ok();
    let all = lines(&t, log);
    assert_eq!(all[0], "{\"half\": 1");
    assert!(all[1].ends_with(r#""note":"say \"ạ\" or \\ \u0001"}"#), "{}", all[1]);
    assert_eq!(json(&all[1])["note"], "say \"\u{1ea1}\" or \\ \u{1}");
    assert_eq!(all.len(), 2);
}

#[test]
fn a_locked_log_is_left_alone() {
    let t = tree("steplog-lock");
    let log = &month_log("process-log");
    step(&t, &["wait", T, "--note", "q"]).ok();
    let before = t.read(log);
    let held = qlib::lock::FileLock::try_acquire(&t.p(log)).unwrap().unwrap();
    let e =
        add_step_line(&t.project(), &now(), &Line { event: "wait", task: T, ..Line::default() }).unwrap_err().line();
    assert!(e.starts_with("ERROR: could not lock '") && e.ends_with("nothing was changed - run it again."), "{e}");
    drop(held);
    assert_eq!(t.read(log), before);
}

/// A reader waits for a writer: it never sees the file in the middle of a rewrite.
#[test]
fn a_reader_waits_for_the_writer() {
    let t = tree("steplog-reader");
    let log = &month_log("process-log");
    t.write(log, "");
    let line = ev(&iso(&now()), "wait", T, ["", "", "S", "", ""]);
    let (half, rest) = line.split_at(40);
    let mut held = qlib::lock::FileLock::try_acquire(&t.p(log)).unwrap().unwrap();
    held.file().write_all(half.as_bytes()).unwrap();
    let p = t.project();
    let reader = std::thread::spawn(move || steplog::read_events(&p, None, None, &Default::default()).unwrap());
    std::thread::sleep(Duration::from_millis(150));
    held.file().write_all(rest.as_bytes()).unwrap();
    drop(held);
    let (events, bad) = reader.join().unwrap();
    assert_eq!((events.len(), bad), (1, Vec::new()));
}

fn report_tree() -> Tree {
    let t = tree("steplog-report");
    let e = |at: &str, event: &str, task: &str, step: &str, ty: &str, session: &str, result: &str, note: &str| {
        ev(at, event, task, [step, ty, session, result, note])
    };
    let (late, card, other, odd) = ("31_01-late-task", "T-20260105-01", "024-other-card", "07_01-odd-task");
    let oct = [
        e("2026-10-31T23:50:00", "start", late, "INTAKE", "translate", "S1", "", ""),
        e("2026-10-31T23:58:00", "end", late, "INTAKE", "translate", "S1", "OK", ""),
    ];
    let nov = [
        e("2026-10-31T23:59:00", "start", late, "BUILD", "translate", "S1", "", ""),
        e("2026-11-01T00:09:00", "end", late, "BUILD", "translate", "S1", "OK", ""),
        e("2026-11-05T10:00:00", "start", card, "INTAKE", "card", "S1", "", ""),
        e("2026-11-05T10:05:00", "end", card, "INTAKE", "card", "S1", "OK", ""),
        e("2026-11-05T10:05:00", "start", card, "BUILD", "card", "S1", "", ""),
        e("2026-11-05T10:20:00", "wait", card, "", "", "S1", "", "owner: A or B"),
        e("2026-11-05T10:30:00", "resume", card, "", "", "S1", "", ""),
        e("2026-11-05T10:45:00", "end", card, "BUILD", "card", "S1", "OK", ""),
        e("2026-11-05T10:45:00", "start", card, "QA", "card", "S2", "", ""),
        e("2026-11-05T11:00:00", "end", card, "QA", "card", "S2", "NG", ""),
        e("2026-11-06T09:00:00", "start", other, "INTAKE", "card", "S1", "", ""),
        e("2026-11-06T09:10:00", "end", other, "INTAKE", "card", "S1", "OK", ""),
        e("2026-11-06T09:10:00", "start", other, "BUILD", "card", "S1", "", ""),
        e("2026-11-06T09:40:00", "end", other, "BUILD", "card", "S1", "OK", ""),
        e("2026-11-06T09:40:00", "start", other, "QA", "card", "S2", "", ""),
        e("2026-11-06T09:50:00", "end", other, "QA", "card", "S2", "OK", ""),
        e("2026-11-07T08:00:00", "start", odd, "READ", "report", "S1", "", ""),
        e("2026-11-07T08:30:00", "end", odd, "PLAN", "report", "S1", "OK", ""),
        e("2026-11-07T08:40:00", "wait", odd, "", "", "S1", "", "q"),
        "this is { not json".into(),
        e("2026-11-07T09:00:00", "resume", other, "", "", "S1", "", ""),
    ];
    t.write("process-log/steps/2026-10.jsonl", &(oct.join("\n") + "\n"));
    t.write("process-log/steps/2026-11.jsonl", &(nov.join("\n") + "\n"));
    t.write("process-log/steps/notes.txt", "not a log");
    t.write("process-log/steps/2026-1x.jsonl", "not a month\n");
    t
}

#[test]
fn report_tables_and_filters() {
    let t = report_tree();
    let r = step(&t, &["report"]);
    r.ok().lacks("2026-1x").lacks("Task ids merged");
    for want in [
        "# Step log report\n\n## Steps\n\n| Task | Type | Step |",
        "| T-20260105-01 | card | BUILD | S1 | 2026-11-05 10:05 | 2026-11-05 10:45 | 40.0 | 10.0 | OK |",
        "| T-20260105-01 | card | QA | S2 | 2026-11-05 10:45 | 2026-11-05 11:00 | 15.0 | 0.0 | NG |",
        "| 31_01-late-task | translate | BUILD | S1 | 2026-10-31 23:59 | 2026-11-01 00:09 | 10.0 |",
        "| T-20260105-01 | card | 3 | 2026-11-05 10:00 | 2026-11-05 11:00 | 60.0 | 60.0 | 10.0 | 50.0 |",
        "| card | 2 | usual: INTAKE > BUILD > QA |",
        "| card | BUILD | 2 | 35.0 | 5.0 |",
        "- end without start: end 07_01-odd-task PLAN at 2026-11-07 08:30 by S1 (process-log/steps/2026-11.jsonl:18)",
        "- start without end: start 07_01-odd-task READ at 2026-11-07 08:00",
        "- wait without resume: wait 07_01-odd-task at 2026-11-07 08:40",
        "- resume without wait: resume 024-other-card",
        "- unreadable line: process-log/steps/2026-11.jsonl:20\n",
    ] {
        r.has(want);
    }
    r.lacks("| 07_01-odd-task | report | READ |").lacks("| 07_01-odd-task | report | PLAN |");
    let r = step(&t, &["report", "--task", "024-other-card"]);
    r.has("# Step log report (task 024-other-card)").has("| 024-other-card | card | BUILD").lacks("| T-20260105-01 |");
    let r = step(&t, &["report", "--type", "translate"]);
    r.has("| translate | 1 | usual: INTAKE > BUILD |").lacks("| T-20260105-01 |");
    let r = step(&t, &["report", "--from", "2026-11-06", "--to", "2026-11-06"]);
    r.has("(from 2026-11-06, to 2026-11-06)").has("| 024-other-card |");
    r.lacks("| T-20260105-01 |").lacks("31_01-late-task").lacks("07_01-odd-task");
    let r = step(&t, &["report", "--from", "2026-11-01"]);
    r.lacks("| 31_01-late-task | translate | BUILD").lacks("end 31_01-late-task"); // the pair starts the day before
    step(&t, &["report", "--from", "0001-01-01", "--to", "9999-12-31"]).ok().has("| 024-other-card |");
    for bad in ["06/11/2026", "2026-02-30", "2026-1-1"] {
        step(&t, &["report", "--from", bad]).refused(&format!("--from '{bad}' is not a date yyyy-MM-dd"));
    }
    step(&t, &["report", "--to", "x"]).refused("--to 'x' is not a date");
    step(&t, &["report", "--type", "A b"]).refused("--type 'A b' must be a short lowercase slug\\.");
    step(&t, &["report", "nope"]).refused("task 'nope' is not a T-ID");
    let r = step(&tree("steplog-empty"), &["report"]);
    r.ok().has("## Unpaired events (not counted)\n\n- none\n");
    assert_eq!(r.out.matches("| - | - | - | - | - |").count(), 3, "three empty tables with five cells or more");
}

#[test]
fn report_csv() {
    let t = report_tree();
    std::fs::create_dir_all(t.p("out")).unwrap();
    let csv = t.p("out/steps report.csv").to_string_lossy().into_owned();
    let r = step(&t, &["report", "--csv", &csv]);
    r.ok().has("OK: CSV 8 step row(s) -> ").has("note: 4 unpaired event(s), 1 unreadable line(s) - not in the CSV");
    let raw = t.read("out/steps report.csv");
    let rows: Vec<&str> = raw.strip_prefix('\u{feff}').unwrap().split("\r\n").collect();
    assert_eq!(rows.len(), 10, "a header, 8 rows, the end of the last line");
    assert_eq!(rows[0], "task,type,step,session,model,start,end,minutes,waiting_minutes,result");
    assert!(rows.contains(&"T-20260105-01,card,BUILD,S1,,2026-11-05 10:05,2026-11-05 10:45,40.0,10.0,OK"), "{raw}");
    step(&t, &["report", "--csv", &csv]).refused("never overwrites");
    assert_eq!(t.read("out/steps report.csv"), raw);
    let r = step(&t, &["report", "--csv", &t.p("no such folder/x.csv").to_string_lossy()]);
    assert_eq!(r.exit, 1);
    r.has("ERROR: [");
}

/// Four steps of 0.0, 0.1, 0.2 and 0.3 minutes: `sum()` of Python 3.12 and newer gives 0.6 and so an average of 0.1; a
/// plain sum gives 0.6000000000000001 and 0.2.
#[test]
fn averages_round_like_python() {
    assert_eq!((steplog::sum([0.0, 0.1, 0.2, 0.3]), steplog::sum([])), (0.6, 0.0));
    let t = tree("steplog-avg");
    let e = |at: &str, event: &str, step: &str| ev(&format!("2026-11-05T10:{at}"), event, T, [step, "", "S", "", ""]);
    let mut log = vec![e("20:00", "start", "FIX"), e("20:00", "end", "FIX")];
    for (minute, second) in [(0, 0), (10, 6), (30, 12), (40, 18)] {
        log.push(e(&format!("{minute:02}:00"), "start", "QA"));
        log.push(e(&format!("{minute:02}:{second:02}"), "end", "QA"));
    }
    t.write("process-log/steps/2026-11.jsonl", &log.join("\n"));
    let r = step(&t, &["report"]);
    r.ok().has("| (none) | QA | 4 | 0.1 | 0.0 |").has("| (none) | 1 | usual: QA > FIX > QA |");
}

#[test]
fn months() {
    let at = |d: &str| steplog::parse_day(d).unwrap();
    for (day, n, want) in [
        ("2026-01-31", -1, "2025-12"),
        ("2026-12-01", 1, "2027-01"),
        ("2026-06-15", 0, "2026-06"),
        ("9999-12-31", 1, "9999-12"),
        ("0001-01-01", -1, "0000-12"),
    ] {
        assert_eq!(add_months(&at(day), n), want, "{day} {n}");
    }
}

#[test]
fn aliases_and_csv_formula_guard() {
    let t = tree("steplog-alias");
    let card = "---\ncard: 024-fake-card\ntask: T-20260109-99\nzones: [2026-11/12_05-fake-folder/out/tools/x]   # c\n\
                state: BUILDING\n---\n\n# fake card\n";
    t.write("docs/cards/024-fake-card/CARD.md", card);
    t.write("docs/cards/025-no-end/CARD.md", "---\ntask: T-20260109-98\n");
    t.write("docs/cards/notes/CARD.md", card);
    let board = "# board\n\n| Task | What | Who | State | QA | Folder | Note |\n|---|---|---|---|---|---|---|\n\
        | T-20260110-05 | thing \u{2192} card `030-board-card` | x | doing | no | `2026-11/10_04-board-folder/out/` | x |\n\
        | T-20260110-06 | dup one | x | doing | no | `2026-11/10_09-dup-folder/out/` | x |\n\
        | T-20260110-07 | dup two | x | doing | no | `2026-11/10_09-dup-folder/out/` | x |\n\
        | T-20260110-06 | dup one again | x | doing | no | `2026-11/10_09-dup-folder/out/` | x |\n";
    t.write("lead/board.md", &board.replace('\n', "\r\n"));
    let log = &month_log("process-log");
    let link = "=HYPERLINK(\"x\")";
    step(&t, &["start", "024-FAKE-CARD", "--step", "INTAKE", "--as", "S1", "--type", "card"])
        .ok()
        .has("OK: start 024-fake-card (= T-20260109-99) INTAKE ");
    assert_eq!(last(&t, log)["task"], "024-fake-card");
    step(&t, &["end", "T-20260109-99", "--step", "INTAKE"]).ok();
    step(&t, &["start", "12_05-Fake-Folder", "--step", "BUILD", "--as", "S1"]).ok();
    step(&t, &["end", "t-20260109-99", "--step", "BUILD"]).ok();
    assert_eq!(last(&t, log)["task"], "T-20260109-99");
    step(&t, &["start", "030-board-card", "--step", "QA", "--as", link]).ok();
    step(&t, &["end", "T-20260110-05", "--step", "QA", "--as", link]).ok();
    step(&t, &["start", "10_09-dup-folder", "--step", "READ", "--as", "@S2"]).ok().lacks("(= ");
    step(&t, &["end", "T-20260110-06", "--step", "READ"]).refused("no open start");
    step(&t, &["end", "10_09-dup-folder", "--step", "READ"]).ok();
    let r = step(&t, &["report"]);
    for want in [
        "| T-20260109-99 | card | INTAKE |",
        "| T-20260109-99 | card | BUILD |",
        "| T-20260110-05 | - | QA |",
        "| 10_09-dup-folder | - | READ |",
        "| T-20260109-99 | card | 2 |",
        "- 024-fake-card -> T-20260109-99\n- 12_05-fake-folder -> T-20260109-99\n- 030-board-card -> T-20260110-05\n",
    ] {
        r.has(want);
    }
    r.lacks("10_09-dup-folder ->");
    let r = step(&t, &["report", "--task", "024-Fake-Card"]);
    r.has("| T-20260109-99 | card | BUILD |").lacks("T-20260110-05 |");
    step(&t, &["report", "--csv", &t.p("r.csv").to_string_lossy()]).ok();
    let csv = t.read("r.csv");
    assert!(csv.contains(",\"'=HYPERLINK(\"\"x\"\")\",") && csv.contains(",'@S2,"), "{csv}");
    assert!(!csv.contains(",=") && !csv.contains(",@"), "{csv}");
}

#[test]
fn custom_paths() {
    let t = tree("cfg-lead");
    t.set_cfg(|c| {
        c["paths"]["lead"] = "team/lead".into();
        c["paths"]["process_log"] = "logs/proc".into();
    });
    t.write("team/lead/board.md", "# board\n\n| Task | What |\n|---|---|\n| T-20260105-07 | card `077-from-board` |\n");
    let r = step(&t, &["start", "077-from-board", "--step", "BUILD", "--as", "Dev"]);
    r.ok().has("(= T-20260105-07)").has("-> logs/proc/steps/");
    assert_eq!(lines(&t, &month_log("logs/proc")).len(), 1);
}

#[test]
fn purge_switch() {
    let t = tree("cfg-purge");
    let dry = ["purge", "--as", "Dev", "--dry-run"];
    for off in ["false", "0", "\"\""] {
        t.set_cfg(|c| c["team"]["steplog"]["purge_enabled"] = json(off));
        step(&t, &dry).refused(r"purge is off \(steplog.purge_enabled = false in ");
    }
    t.set_cfg(|c| c["team"]["steplog"] = json(r#"{ "purge_enabled": true, "purge_days": 3 }"#));
    step(&t, &dry).ok().has("purge --days 3 ");
    t.set_cfg(|c| c["team"]["steplog"] = json(r#"{ "purge_enabled": true }"#));
    step(&t, &dry).ok().has("purge --days 90 ");
    t.set_cfg(|c| c["team"]["steplog"] = json(r#"{ "purge_days": 0.5 }"#));
    step(&t, &dry).refused(r"--days must be between 1 and 3650 \(got 0\)");
    step(&tree("cfg-purge-ex"), &dry).ok().has("purge --days 90 ");
    let solo = solo_tree("purge-solo");
    let r = step(&solo, &dry);
    assert_eq!(r.out.matches("purge --days").count(), 1, "the example as shipped, no team keys: {}", r.out);
    assert!(!solo.p(".workflow/trash").exists());
    assert!(solo.read(CFG).contains("\"schema\": 3"));
}

#[test]
fn purge() {
    let t = tree("steplog-purge");
    let (build, done) = (["BUILD", "card", "S1", "", ""], ["BUILD", "card", "S1", "OK", ""]);
    // (time, event, task, the rest, moves to the trash)
    let mut evs = vec![
        (ago(20, 10, 0), "start", "T-20260101-01", build, true), // an old pair
        (ago(20, 10, 30), "end", "T-20260101-01", done, true),
        (ago(15, 9, 0), "start", "T-20260101-02", build, false), // its end is new
        (ago(2, 9, 0), "end", "T-20260101-02", done, false),
        (ago(14, 9, 0), "wait", "T-20260101-03", ["", "", "S1", "", "q"], true), // an old wait
        (ago(13, 9, 0), "resume", "T-20260101-03", ["", "", "S1", "", ""], true),
        (ago(30, 9, 0), "start", "T-20260101-04", ["READ", "card", "S1", "", ""], false), // open
        (ago(25, 9, 0), "end", "T-20260101-05", ["PLAN", "card", "S1", "OK", ""], true),  // no start
        (ago(1, 9, 0), "start", "T-20260101-06", ["QA", "card", "S1", "", ""], false),
        (ago(1, 10, 0), "end", "T-20260101-06", ["QA", "card", "S1", "OK", ""], false),
    ];
    evs.sort_by_key(|e| e.0.naive);
    let mut files: std::collections::BTreeMap<String, Vec<String>> = Default::default();
    let (mut moved, mut kept) = (Vec::new(), vec!["this is { not json".to_owned()]);
    for (at, event, task, rest, moves) in &evs {
        let line = ev(&iso(at), event, task, *rest);
        files.entry(strftime(at, "%Y-%m")).or_default().push(line.clone());
        if *moves { &mut moved } else { &mut kept }.push(line);
    }
    let months = evs.iter().filter(|e| e.4).map(|e| strftime(&e.0, "%Y-%m"));
    let months: std::collections::BTreeSet<String> = months.collect();
    files.get_mut(&strftime(&ago(20, 10, 0), "%Y-%m")).unwrap().push("this is { not json".into());
    for (m, l) in &files {
        t.write(&format!("process-log/steps/{m}.jsonl"), &(l.join("\n") + "\n"));
    }
    let day = |n: u64| strftime(&ago(n, 0, 0), "%Y-%m-%d") + ".jsonl";
    for n in [12, 11, 10, 3] {
        t.write(&format!("process-log/turns/{}", day(n)), &format!("{{\"at\":\"x\",\"cwd\":\"d{n}\"}}\n"));
    }
    t.write("process-log/turns/notes.txt", "not a day file");
    t.write("process-log/turns/2026-02-30.jsonl", "not a day\n");
    t.write("process-log/other.txt", "outside steps / turns");

    let before = state(&t);
    step(&t, &["purge"]).refused("--as <session title> is required for purge .*By column of _trash/TRASH-LOG.md");
    step(&t, &["purge", "--as", "\t"]).refused("--as <session title> is required for purge");
    step(&t, &["purge", "--days", "0", "--as", "Tester"]).refused("--days must be between 1 and 3650");
    let r = step(&t, &["purge", "--days", "10", "--dry-run"]);
    r.ok().has("DRY RUN (nothing changed): purge --days 10 (cut-off ").has("older items would move)");
    r.matches(r": 5 step line\(s\) from \d month file\(s\), 2 turn file\(s\)\n");
    assert_eq!(state(&t), before);

    let stamp = strftime(&now(), "%Y%m%d");
    let bin = format!("_trash/{stamp}/process-log");
    t.write(&format!("{bin}/turns/{}", day(12)), "taken"); // the name is taken: the file gets -2
    let r = step(&t, &["purge", "--days", "10", "--as", "Tester"]);
    r.ok().matches(r"(?m)^OK: purge --days 10").has(": 5 step line(s)").has("2 turn file(s)");
    r.has(&format!(" -> _trash/{stamp}/process-log/ (logged in _trash/TRASH-LOG.md)"));
    let all = |folder: &str| {
        let mut l: Vec<String> = files.keys().flat_map(|m| lines(&t, &format!("{folder}/steps/{m}.jsonl"))).collect();
        l.sort();
        l
    };
    moved.sort();
    kept.sort();
    assert_eq!((all(&bin), all("process-log")), (moved, kept));
    let names = |rel: &str| core::path_list_in(&t.p(rel), false, "*").unwrap();
    let second = day(12).replace(".jsonl", "-2.jsonl");
    let mut want = [day(12), second.clone(), day(11)];
    want.sort();
    assert_eq!(names(&format!("{bin}/turns")), want);
    let mut want = ["2026-02-30.jsonl".to_owned(), day(10), day(3), "notes.txt".into()];
    want.sort();
    assert_eq!(names("process-log/turns"), want);
    assert!(t.read(&format!("{bin}/turns/{second}")).contains("\"cwd\":\"d12\""));

    let log = t.read("_trash/TRASH-LOG.md");
    let header = "# TRASH-LOG\n\nWritten by flow trash, one line per action. Size is in bytes.\n\n\
        | Time | Action | Id | Original path | Trash path | Size | Reason | By |\n|---|---|---|---|---|---|---|---|\n";
    let rows = log.strip_prefix(header).unwrap();
    let row = r"\| \d{4}-\d\d-\d\d \d\d[:]\d\d[:]\d\d \| (Move|MoveLines) \| - \| process-log/(steps|turns)/[^|]+ \| STAMP/process-log/(steps|turns)/[^|]+ \| \d+ \| process-log retention 10 days \| Tester \|";
    let row = qlib::re::Re::new(&row.replace("STAMP", &stamp), 0).unwrap();
    assert!(rows.lines().all(|l| row.fullmatch(l).is_some()), "{log}");
    assert_eq!(rows.lines().count(), months.len() + 2, "{log}");
    assert!(rows.contains("| MoveLines |") && !log.contains(&*t.w.to_string_lossy()), "no machine path");

    let r = step(&t, &["report"]);
    r.has("| T-20260101-02 | card | BUILD |").has("start without end: start T-20260101-04 READ");
    let before = state(&t);
    let r = step(&t, &["purge", "--days", "10", "--as", "Tester"]);
    r.ok().has(": 0 step line(s) from 0 month file(s), 0 turn file(s)\n").has("note: 1 open start");
    assert_eq!(state(&t), before);
}

const WORKER: &str = "QFLOW_STEPLOG_WORKER";
const ROUNDS: usize = 30;

/// Three processes start and end steps while this one purges the same month file again and again: no record is lost,
/// none is torn, none is there twice.
#[test]
fn several_processes_write_one_log() {
    if let Ok(root) = std::env::var(WORKER) {
        return worker(&root);
    }
    let t = tree("steplog-race");
    let log = &month_log("process-log");
    // one orphan for every purge, the oldest first
    let olds = (0..ROUNDS as u64).map(|i| ev(&iso(&ago(100 - i, 9, 0)), "end", T, ["FIX", "", "old", "OK", ""]));
    let olds: Vec<String> = olds.collect();
    t.write(log, &(olds.join("\n") + "\n"));
    let me = std::env::current_exe().unwrap();
    let start = |_| {
        let test = "cardtests::steplog::several_processes_write_one_log";
        let mut c = Command::new(&me);
        c.args(["--exact", test, "--nocapture"]).env(WORKER, &t.w).stdout(Stdio::piped()).stderr(Stdio::piped());
        c.spawn().unwrap()
    };
    let children: Vec<_> = (0..3).map(start).collect();
    // all of them wait for this file, so that they write at the same time
    while core::path_list_in(&t.w, false, "ready-*").unwrap().len() < children.len() {
        std::thread::sleep(Duration::from_millis(5));
    }
    t.write("go", "");
    for i in 0..ROUNDS {
        step(&t, &["purge", "--days", &(99 - i).to_string(), "--as", "P"]).ok().has(": 1 step line(s) from 1 month");
    }
    for c in children {
        let o = c.wait_with_output().unwrap();
        let said = format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
        assert!(o.status.success() && said.contains("1 passed"), "{said}");
    }
    let bin = format!("_trash/{}/process-log/steps/{}", strftime(&now(), "%Y%m%d"), log.rsplit('/').next().unwrap());
    assert_eq!(lines(&t, &bin), olds);
    let (events, bad) = steplog::read_events(&t.project(), None, None, &Default::default()).unwrap();
    assert_eq!((events.len(), bad), (3 * 2 * ROUNDS, Vec::new()));
    let pr = steplog::pairs(&events);
    assert_eq!((pr.steps.len(), pr.unpaired.len()), (3 * ROUNDS, 0));
    let mut notes: Vec<String> = lines(&t, log).iter().map(|l| json(l)["note"].as_str().unwrap().to_owned()).collect();
    notes.sort();
    notes.dedup();
    assert_eq!(notes.len(), 3 * 2 * ROUNDS, "every record once");
}

fn worker(root: &str) {
    let me = format!("w{}", std::process::id());
    let root_dir = Path::new(root);
    std::fs::write(root_dir.join(format!("ready-{me}")), "").unwrap();
    while !root_dir.join("go").exists() {
        std::thread::sleep(Duration::from_millis(1));
    }
    for i in 0..ROUNDS {
        for action in ["start", "end"] {
            let note = format!("{me} {action} {i} {}", "x".repeat(200));
            run_in(&["steplog", action, T, "--step", "QA", "--as", &me, "--note", &note, "--root", root], None).ok();
        }
    }
}
