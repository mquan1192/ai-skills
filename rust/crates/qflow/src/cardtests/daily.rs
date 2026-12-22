//! test_daily.py: the one-day report from the step log, the cards and the tickets.

use crate::daily::{percentages, run_on, statics};
use crate::steplog::parse_day;
use crate::testkit::{CFG, Ran, Tree, json, one_at_a_time, solo_tree};
use qlib::pyjson::{Value, dumps};
use qlib::re::Re;

const MARKER: &str = "DEMO-TRANSCRIPT-MARKER";
const DAY: &str = "2026-12-07";
const T1: &str = "T-20261207-01";
const T2: &str = "T-20261207-02";
const T3: &str = "T-20261206-03";
const REPORT: &str = ".workflow/reports/daily/2026-12-07.md";

fn ev(at: &str, event: &str, task: &str, step: &str, session: &str) -> String {
    format!(
        r#"{{"at": "{at}", "event": "{event}", "task": "{task}", "step": "{step}", "type": "", "session": "{session}"}}"#
    )
}

/// `ev` for a start and its end on `DAY`, or on the day in front of the times.
fn pair(from: &str, to: &str, task: &str, step: &str, session: &str) -> [String; 2] {
    let at = |t: &str| if t.contains('T') { t.to_owned() } else { format!("{DAY}T{t}") };
    [ev(&at(from), "start", task, step, session), ev(&at(to), "end", task, step, session)]
}

fn steps(t: &Tree, events: &[[String; 2]]) {
    t.write(".workflow/log/steps/2026-12.jsonl", &(events.concat().join("\n") + "\n"));
}

fn card(t: &Tree, name: &str, task: &str, state: &str, log: &[&str]) {
    let log: Vec<String> = log.iter().map(|x| format!("- {x}")).collect();
    let text = format!(
        "---\ncard: {name}\ntask: {task}\nstate: {state}\n---\n\n# demo\n\n## State log\n{}\n\n## NEXT\n- 07/12 10:00 x\n",
        log.join("\n")
    );
    t.write(&format!("docs/cards/{name}/CARD.md"), &text);
}

/// `history` = `at|by|state`.
fn ticket(t: &Tree, card: &str, n: usize, history: &[&str]) {
    let entry = |h: &&str| {
        let [at, by, state] = h.split('|').collect::<Vec<_>>().try_into().unwrap();
        qlib::obj! {"at" => at, "by" => by, "state" => state, "note" => "demo"}
    };
    let data = qlib::obj! {"card" => card, "n" => n, "from" => "LEAD", "to" => "BUILD",
    "history" => history.iter().map(entry).collect::<Vec<Value>>()};
    t.write(&format!("docs/cards/{card}/handoff/H-{n:02}.json"), &dumps(&data, Default::default()));
}

fn demo() -> Tree {
    let t = solo_tree("daily");
    t.write(CFG, r#"{"schema": 2, "mode": "solo"}"#);
    steps(
        &t,
        &[
            pair("09:00:00", "10:00:00", T1, "BUILD", "demo-session-a"),
            pair("10:00:00", "10:30:00", T1, "QA", "demo-session-a"),
            pair("11:00:00", "11:30:00", T2, "READ", "demo-session-b"),
            pair("2026-12-06T15:00:00", "2026-12-06T16:00:00", T3, "PLAN", "demo-session-a"),
        ],
    );
    card(&t, "001-demo-alpha", T1, "BUILDING", &["07/12 09:00 DRAFT > BUILDING LEAD", "06/12 08:00 DRAFT - LEAD"]);
    card(&t, "002-demo-beta", T3, "READY", &["06/12 08:00 DRAFT - LEAD"]);
    ticket(&t, "001-demo-alpha", 1, &["2026-12-07T09:05|LEAD|SENT", "2026-12-07T09:50|BUILD|DONE"]);
    ticket(&t, "001-demo-alpha", 2, &["2026-12-06T09:05|LEAD|SENT"]);
    // a fake transcript and a turn file that must never be read
    t.write(".claude/projects/demo/x.jsonl", &format!("{{\"text\": \"{MARKER}\"}}\n"));
    t.write(".workflow/log/turns/2026-12-07.jsonl", &format!("{{\"text\": \"{MARKER}\"}}\n"));
    t
}

fn config(t: &Tree, daily: &str) {
    t.write(CFG, &format!(r#"{{"schema": 2, "mode": "solo", "daily": {daily}}}"#));
}

fn day(t: &Tree, date: &str, more: &[&str]) -> Ran {
    let r = t.run(&[&["daily", "--date", date], more].concat());
    r.lacks(MARKER);
    assert!(qlib::text::len(&r.out) <= 30_001, "with the final newline");
    r
}

fn data(t: &Tree, date: &str) -> Value {
    json(&day(t, date, &["--json"]).ok().out)
}

fn texts<'a>(list: &'a Value, key: &str) -> Vec<&'a str> {
    list.as_array().unwrap().iter().map(|x| x[key].as_str().unwrap()).collect()
}

#[test]
fn patterns_compile() {
    assert_eq!(qlib::re::force_all(&statics()), Vec::<String>::new());
}

#[test]
fn counts_only_that_day() {
    let t = demo();
    let d = data(&t, DAY);
    assert_eq!(
        d["tasks"],
        json(&format!(
            r#"[{{"task": "{T1}", "steps": 2, "last_step": "QA", "minutes": 90.0, "percent": 75}},
                {{"task": "{T2}", "steps": 1, "last_step": "READ", "minutes": 30.0, "percent": 25}}]"#
        ))
    );
    assert_eq!(
        d["cards"],
        json(r#"[{"card": "001-demo-alpha", "state": "BUILDING", "changes": ["09:00 DRAFT > BUILDING LEAD"]}]"#)
    );
    assert_eq!(
        d["tickets"],
        json(
            r#"[{"card": "001-demo-alpha", "ticket": "H-01", "route": "LEAD > BUILD",
                 "events": ["09:05 SENT", "09:50 DONE"]}]"#
        )
    );
    let totals = r#"{"tasks": 2, "steps": 3, "cards_changed": 1, "tickets_sent": 1, "tickets_done": 1,
                     "unreadable_files": 0}"#;
    assert_eq!(d["totals"], json(totals));
    let keys: Vec<&String> = d.as_object().unwrap().keys().collect();
    assert_eq!(keys, ["date", "tasks", "folded", "cards", "tickets", "totals", "truncated", "report"]);
    assert_eq!((&d["date"], &d["truncated"]), (&DAY.into(), &false.into()));
    assert_eq!(d["report"], json(&format!(r#"{{"path": "{REPORT}", "written": false}}"#)));

    let d = data(&t, "2026-12-06");
    assert_eq!(texts(&d["tasks"], "task"), [T3]);
    assert_eq!(texts(&d["cards"], "card"), ["001-demo-alpha", "002-demo-beta"]);
    assert_eq!((&d["totals"]["tickets_sent"], &d["totals"]["tickets_done"]), (&1.into(), &0.into()));
}

/// Work is cut at midnight and counted without the waiting; a step that is still open counts as a step.
#[test]
fn minutes_of_the_day() {
    let t = demo();
    let waited =
        [ev("2026-12-07T23:10:00", "wait", T1, "", "demo"), ev("2026-12-07T23:20:00", "resume", T1, "", "demo")];
    let open = [ev("2026-12-07T08:00:00", "start", T2, "PLAN", "demo"), "not json".into()];
    steps(&t, &[pair("23:00:00", "2026-12-08T01:00:00", T1, "BUILD", "demo"), waited, open]);
    let d = data(&t, DAY);
    assert_eq!(texts(&d["tasks"], "task"), [T1, T2]);
    assert_eq!((&d["tasks"][0]["minutes"], &d["tasks"][1]["minutes"]), (&50.0.into(), &0.0.into()));
    assert_eq!((&d["tasks"][0]["percent"], &d["tasks"][1]["percent"]), (&95.into(), &5.into()));
    day(&t, "2026-12-08", &[]).ok().has("nothing to report");
}

#[test]
fn empty_day() {
    let t = demo();
    let said = "daily 2026-01-02: no step, card or ticket record for this day; nothing to report.\n";
    assert_eq!(day(&t, "2026-01-02", &[]).ok().out, said);
    assert_eq!(day(&t, "2026-01-02", &["--apply"]).ok().out, said);
    assert!(!t.p(".workflow/reports").exists());
}

#[test]
fn percentages_are_multiples_of_5_and_sum_to_100() {
    let many = [5.5, 0.3, 12.0, 99.0].into_iter().chain([1.0; 15]).chain([400.0]).collect();
    for weights in [
        vec![90.0, 30.0],
        vec![1.0; 3],
        vec![7.0, 3.0, 1.0, 1.0, 1.0, 1.0],
        vec![1.0; 20],
        vec![100.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0],
        many,
    ] {
        let got = percentages(&weights);
        assert_eq!(got.iter().sum::<i64>(), 100, "{weights:?}");
        assert!(got.iter().all(|x| x % 5 == 0 && *x >= 5), "{got:?}");
    }
    assert_eq!(percentages(&[90.0, 30.0]), [75, 25]);
    assert_eq!(percentages(&[1.0, 1.0, 1.0]), [35, 35, 30]);
    assert_eq!(percentages(&[100.0, 1.0, 1.0, 1.0]), [85, 5, 5, 5]);
    assert_eq!(percentages(&[]), Vec::<i64>::new());
}

#[test]
fn filters_of_the_config() {
    let t = demo();
    config(&t, r#"{"exclude_sessions": ["Demo-Session-B"]}"#);
    let d = data(&t, DAY);
    assert_eq!((texts(&d["tasks"], "task"), &d["tasks"][0]["percent"]), (vec![T1], &100.into()));
    config(&t, &format!(r#"{{"task_prefixes": ["{}", " "]}}"#, T2.to_lowercase()));
    let d = data(&t, DAY);
    assert_eq!(texts(&d["tasks"], "task"), [T2]);
    assert_eq!((&d["cards"], &d["tickets"]), (&json("[]"), &json("[]")));
    config(&t, r#"{"task_prefixes": ["001-"]}"#); // the name of the card
    let d = data(&t, DAY);
    assert_eq!((d["tasks"].as_array().unwrap().len(), texts(&d["cards"], "card")), (0, vec!["001-demo-alpha"]));
    config(&t, r#"{"exclude_sessions": ["BUILD"]}"#); // the "by" of a ticket
    let d = data(&t, DAY);
    assert_eq!((&d["totals"]["tickets_done"], &d["totals"]["tickets_sent"]), (&0.into(), &1.into()));
}

#[test]
fn a_bad_config_is_refused() {
    let t = demo();
    for (bad, why) in [
        (r#"{"exclude_sessions": "demo-session-b"}"#, r"daily\.exclude_sessions must be a list of text values"),
        (r#"{"task_prefixes": ["a", 1]}"#, r"daily\.task_prefixes must be a list of text values"),
        (r#"{"folder": "../elsewhere"}"#, r"daily\.folder '\.\./elsewhere' must be a plain relative path"),
        (r#"{"folder": "C:/x"}"#, "plain relative path"),
        (r#"{"folder": " / "}"#, "plain relative path"),
        (r#"["x"]"#, r#"'daily' must be an object like \{"folder": "\.workflow/reports/daily"\}"#),
    ] {
        config(&t, bad);
        day(&t, DAY, &["--apply"]).refused(why);
    }
    std::fs::remove_file(t.p(CFG)).unwrap();
    day(&t, DAY, &[]).refused("workflow.config.json");
}

#[test]
fn a_dry_run_writes_nothing() {
    let t = demo();
    let r = day(&t, DAY, &[]);
    assert_eq!(
        r.ok().out,
        format!(
            "daily {DAY}: 2 task(s), 3 step(s), 1 card(s) changed, 1 ticket(s) sent, 1 done\n\
             dry run, nothing written; report would go to: {REPORT}\n\
             tasks (percent, steps, last step):\n  \
             \x2075%  T-20261207-01                 2 step(s)  QA\n  \
             \x2025%  T-20261207-02                 1 step(s)  READ\n\
             cards that changed state:\n  001-demo-alpha -> BUILDING (1 change(s))\n\
             tickets:\n  001-demo-alpha H-01 LEAD > BUILD: 09:05 SENT, 09:50 DONE\n\
             next: q flow daily --date {DAY} --apply   (writes {REPORT})\n"
        )
    );
    assert!(!t.p(".workflow/reports").exists());
}

#[test]
fn apply_writes_the_report() {
    let t = demo();
    day(&t, DAY, &["--apply"]).ok().has(&format!("report written: {REPORT}\n")).lacks("next:");
    assert_eq!(
        t.read(REPORT),
        format!(
            "# Daily report {DAY}\n\n\
             Built by `q flow daily` from the step log, the cards and the tickets of this project only.\n\n\
             ## Tasks\n\n| Task | Steps | Last step | Percent |\n|---|---:|---|---:|\n\
             | {T1} | 2 | QA | 75% |\n| {T2} | 1 | READ | 25% |\n\n\
             ## Cards that changed state\n\n| Card | State now | Changes of the day |\n|---|---|---|\n\
             | 001-demo-alpha | BUILDING | 09:00 DRAFT > BUILDING LEAD |\n\n\
             ## Tickets sent or closed\n\n| Card | Ticket | Route | Events |\n|---|---|---|---|\n\
             | 001-demo-alpha | H-01 | LEAD > BUILD | 09:05 SENT; 09:50 DONE |\n\n\
             Totals: 2 task(s), 3 step(s), 1 card(s) changed, 1 ticket(s) sent, 1 done.\n"
        )
    );
    config(&t, r#"{"folder": "out\\demo-daily/"}"#);
    let r = day(&t, DAY, &["--apply", "--json"]);
    assert_eq!(json(&r.ok().out)["report"], json(r#"{"path": "out/demo-daily/2026-12-07.md", "written": true}"#));
    assert!(!t.read("out/demo-daily/2026-12-07.md").contains(MARKER));
}

#[test]
fn out_stays_inside_the_project() {
    let t = demo();
    day(&t, DAY, &["--apply", "--out", "notes/demo-day.md"]).ok().has("report written: notes/demo-day.md");
    assert!(t.p("notes/demo-day.md").is_file());
    let outside = t.top.0.join("demo-outside.md");
    // a folder next to the project whose name begins like the one of the project
    let beside = format!("../{}-2/x.md", t.w.file_name().unwrap().to_string_lossy());
    for bad in [&*outside.to_string_lossy(), "../demo-up.md", &beside] {
        let r = day(&t, DAY, &["--apply", "--out", bad]);
        assert_eq!(r.exit, 2, "{}", r.out);
        r.has("USAGE: --out '").has("is outside the project; give a path inside 'Proj Work");
    }
    let r = day(&t, DAY, &["--out", "docs"]);
    assert_eq!(r.exit, 2);
    r.has("USAGE: --out 'docs' is a folder; give a file name, for example .workflow/reports/daily/2026-12-07.md.");
    let r = day(&t, DAY, &["--apply", "--out", "notes/demo-day.md/x.md"]); // a file where a folder is needed
    assert_eq!(r.exit, 1);
    r.has("ERROR: ").has("; nothing else was changed.\n");
    let beside_it = |folders| crate::core::path_list_in(&t.top.0, folders, "*").unwrap().len();
    assert_eq!((beside_it(false), beside_it(true)), (0, 1), "only the project itself");
}

#[cfg(unix)]
#[test]
fn a_report_never_goes_through_a_link() {
    let t = demo();
    std::fs::create_dir_all(t.p("real")).unwrap();
    std::os::unix::fs::symlink(t.p("real"), t.p("linked")).unwrap();
    std::os::unix::fs::symlink(t.p("real/file.md"), t.p("file.md")).unwrap();
    day(&t, DAY, &["--apply", "--out", "linked/x.md"]).refused(r"goes through a link \(symlink / junction\): linked\.");
    day(&t, DAY, &["--apply", "--out", "file.md"]).refused("goes through a link .*: file.md");
    std::os::unix::fs::symlink(&t.top.0, t.p("up")).unwrap();
    assert_eq!(day(&t, DAY, &["--apply", "--out", "up/x.md"]).exit, 2);
    assert!(crate::core::path_list_in(&t.p("real"), false, "*").unwrap().is_empty() && !t.top.0.join("x.md").exists());
    // a linked card file or ticket is not read
    std::fs::rename(t.p("docs/cards/001-demo-alpha/handoff/H-01.json"), t.p("real/H-01.json")).unwrap();
    std::os::unix::fs::symlink(t.p("real/H-01.json"), t.p("docs/cards/001-demo-alpha/handoff/H-01.json")).unwrap();
    let d = data(&t, DAY);
    assert_eq!((&d["totals"]["tickets_sent"], &d["totals"]["unreadable_files"]), (&0.into(), &1.into()));
}

/// What the report must never read is broken on purpose: a folder in the place of every file outside the sources.
#[test]
fn other_records_are_never_opened() {
    let t = demo();
    for rel in [".workflow/log/turns/2026-12-07.jsonl", ".claude/projects/demo/x.jsonl"] {
        std::fs::remove_file(t.p(rel)).unwrap();
        std::fs::create_dir(t.p(rel)).unwrap();
    }
    t.write("docs/cards/001-demo-alpha/handoff/notes.json", "{");
    t.write("docs/cards/README/CARD.md", MARKER);
    assert_eq!(data(&t, DAY)["totals"]["unreadable_files"], 0);
    for more in [&[][..], &["--json"], &["--apply"]] {
        day(&t, DAY, more).ok();
    }
    assert!(!t.read(REPORT).contains(MARKER));
    t.write("docs/cards/001-demo-alpha/handoff/H-03.json", "{");
    t.write("docs/cards/001-demo-alpha/handoff/H-04.json", r#"{"history": "x"}"#);
    day(&t, DAY, &[]).ok().has("note: 2 unreadable card / ticket file(s) skipped\n");
}

#[test]
fn odd_text_stays_in_its_cell() {
    let t = demo();
    let long = "x".repeat(90);
    let first = format!("07/12 09:00 a|b\tc {long}");
    let log = [first.as_str(), "07/12 9:00 no time", "07/12 10:00 "];
    card(&t, "003-demo-pipe", "", "", &log);
    let d = data(&t, DAY);
    let c = d["cards"].as_array().unwrap().last().unwrap();
    assert_eq!((&c["card"], &c["state"]), (&"003-demo-pipe".into(), &"-".into()));
    assert_eq!(c["changes"][0], format!("09:00 a|b c {}~", "x".repeat(73)));
    assert_eq!((&c["changes"][1], c["changes"].as_array().unwrap().len()), (&"10:00 ".into(), 2));
    day(&t, DAY, &["--apply"]).ok();
    assert!(t.read(REPORT).contains("| 003-demo-pipe | - | 09:00 a/b c xxx"));
}

#[test]
fn the_summary_is_capped() {
    let t = demo();
    let task = |i: usize| format!("T-20261207-{i:02}");
    let events: Vec<_> = (0..60)
        .map(|i| pair(&format!("09:{i:02}:00"), &format!("09:{i:02}:30"), &task(i + 1), "BUILD", "demo"))
        .collect();
    steps(&t, &events);
    for i in 1..=30 {
        let name = format!("{i:03}-demo-card-{i:02}");
        card(&t, &name, T1, "BUILDING", &["07/12 09:00 DRAFT > BUILDING LEAD"]);
        ticket(&t, &name, 1, &["2026-12-07T09:05|LEAD|SENT"]);
    }
    let r = day(&t, DAY, &[]);
    let lines: Vec<&str> = r.ok().out.lines().collect();
    assert!(lines.len() <= 40 && lines.last().unwrap().starts_with("next:"));
    r.has("  ... 8 more row(s) in the report").has("  ... 25 more card(s) in the report");
    r.has("  ... 25 more ticket(s) in the report");
    let row = Re::new(r"^\s+\d+%\s", 0).unwrap();
    assert_eq!(lines.iter().filter(|l| row.is_match(l)).count(), 12);
    let d = data(&t, DAY);
    let tasks = d["tasks"].as_array().unwrap();
    assert_eq!((tasks.len(), d["folded"].as_array().unwrap().len()), (20, 41));
    assert_eq!(tasks.iter().map(|x| x["percent"].as_i64().unwrap()).sum::<i64>(), 100);
    assert_eq!(tasks[19]["task"], "(other 41 tasks)");
    assert_eq!((&tasks[19]["steps"], &tasks[19]["minutes"]), (&41.into(), &20.5.into()));
    day(&t, DAY, &["--apply"]).ok();
    assert!(t.read(REPORT).contains("Folded into one row (smallest weights): T-20261207-20, T-20261207-21, "));
}

#[test]
fn the_json_is_capped_at_30000_characters() {
    let t = demo();
    for i in 1..=400 {
        let log = format!("07/12 09:{:02} DRAFT > BUILDING LEAD {}", i % 60, "x".repeat(70));
        card(&t, &format!("{i:03}-demo-big-{i:03}"), T1, "BUILDING", &[&log]);
    }
    let r = day(&t, DAY, &["--json"]);
    assert!(qlib::text::len(&r.ok().out) > 29_000, "only what does not fit is cut");
    let d = json(&r.out);
    assert_eq!(d["truncated"], true);
    assert_eq!(d["totals"]["cards_changed"], 401, "the totals still count everything");
}

#[test]
fn wrong_use_is_exit_2() {
    let t = demo();
    for bad in ["07/12/2026", "2026-12-7", "yesterday"] {
        let r = day(&t, bad, &[]);
        assert_eq!(r.exit, 2, "{bad}");
        r.has(&format!("USAGE: --date '{bad}' is not a date; use yyyy-MM-dd, for example --date 2026-12-07.\n"));
    }
    for bad in ["2026-13-45", "2026-02-30"] {
        let r = day(&t, bad, &["--apply"]);
        assert_eq!(r.exit, 2, "{bad}");
        r.has(&format!("USAGE: --date '{bad}' is not a real calendar day; use yyyy-MM-dd"));
    }
    let r = t.run(&["daily", "--transcripts"]);
    assert_eq!((r.exit, r.out.as_str()), (2, "q flow daily: unrecognized arguments: --transcripts\n"));
    assert!(!t.p(".workflow/reports").exists());
    t.run(&["daily", "--help"]).ok().has("usage: q flow daily [-h] [--date DATE]");
}

#[test]
fn the_default_date_is_today() {
    let t = demo();
    let _one = one_at_a_time();
    let noon = qlib::time::PyDt {
        naive: parse_day(DAY).unwrap().naive + std::time::Duration::from_secs(43_200),
        offset: None,
    };
    let (o, _, code) = qlib::out::capture(|| run_on(&["--json".to_owned()], &t.w, &noon).unwrap());
    assert_eq!((code, &json(&o)["date"]), (0, &DAY.into()));
}
