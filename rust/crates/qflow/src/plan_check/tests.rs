//! Every rule on a plan with the fault and on one without it, in Vietnamese, Japanese and English.

use super::*;
use crate::testkit::Temp;

struct Ran {
    out: String,
    exit: i32,
}

impl Ran {
    fn has(&self, part: &str) -> &Ran {
        assert!(self.out.contains(part), "{part:?} is not in: {}", self.out);
        self
    }
    fn not(&self, part: &str) -> &Ran {
        assert!(!self.out.contains(part), "{part:?} is in: {}", self.out);
        self
    }
    fn exits(&self, code: i32) -> &Ran {
        assert_eq!(self.exit, code, "{}", self.out);
        self
    }
}

/// Runs the command on `plan` with the days off `off`; `more` are further words.
fn run_with(plan: &str, off: &str, more: &[&str]) -> Ran {
    let t = Temp::new("plan");
    let p = |n: &str| t.0.join(n).to_string_lossy().into_owned();
    std::fs::write(p("plan.csv"), plan).unwrap();
    std::fs::write(p("off.csv"), off).unwrap();
    let mut a = vec![p("plan.csv"), "--holidays".into(), p("off.csv")];
    a.extend(more.iter().map(|m| (*m).to_owned()));
    let (out, err, exit) = qlib::out::capture(|| qlib::err::finish(main(&a)));
    Ran { out: out + &err, exit }
}

const OFF: &str = "date,name,who\n2027-02-08,Tết,VN\n2027-01-11,成人の日,JP\n2027-06-01,company day,\n";
const LANDS: [&str; 2] = ["--country", "VN=An,Bình,Chi,Ann,Bob,Bo,Khách;JP=佐藤"];

fn run(plan: &str) -> Ran {
    run_with(plan, OFF, &LANDS)
}

/// A clean plan; each test breaks one thing. 2027-01-04 is a Monday.
const VI: &str = "Mã,Việc,Sản phẩm giao,Người phụ trách,Công (ngày),Bắt đầu,Kết thúc,Việc trước,Trạng thái
A1,Thiết kế,,,8,2027-01-04,2027-01-22,,
A1.1,Viết,Bản thiết kế,An,5,2027-01-04,2027-01-08,,Xong
A1.2,Khách duyệt,,佐藤,0,2027-01-12,2027-01-18,A1.1,Đang làm
A1.3,Sửa,Bản chốt,An,3,2027-01-19,2027-01-22,A1.2,Chưa làm
A2,Lập trình,,,\"9,5\",2027-01-25,2027-02-09,A1,
A2.1,API,API,\"An; Bình\",8,2027-01-25,2027-01-29,A1.3,
A2.2,Màn hình,Màn hình,Bình,\"1,5\",2027-02-05,2027-02-09,A2.1,
";
const JA: &str = "工程表,,,,,,,,
,,,,,,,,
WBS番号,タスク名,成果物,担当者,工数（人日）,開始日,終了日,先行タスク,状況
A1,設計,,,5,2027/1/4,2027/1/8,,
A1.1,設計書作成,設計書,佐藤,5,2027/1/4,2027/1/8,－,完了
A2,製造,,,3,2027年1月12日,2027年1月14日,A1、,
A2.1,実装,プログラム,佐藤,3,2027年1月12日,2027年1月14日,A1.1,未着手
,合計,,,8,,,,
";
const EN: &str = "id,parent,task,deliverable,owner,effort,low,high,start,end,depends on,status
T1,,Design,Design note,Ann,4,3,6,2027-01-04,2027-01-07,,done
T2,,Build,Program,Bob,4,3,6,2027-01-08,2027-01-14,T1,open
T3,,Go live,,,0,,,2027-01-15,2027-01-15,T2; T1,open
";

#[test]
fn clean_plans_are_ok() {
    for plan in [VI.to_owned(), JA.to_owned(), format!("\u{feff}{}", EN.replace('\n', "\r\n"))] {
        run(&plan).exits(0).has("plan-check: OK").not("FAIL").not("CHECK");
    }
    run(VI).has("plan.csv · 5 tasks under 2 parents · 17.5 days of work").has("Dates: 2027-01-04 Mon to 2027-02-09 Tue");
    run(EN).has("8 days of work (range 6 to 12)").has("Critical path to 2027-01-15 (3 tasks): T1 → T2 → T3");
}

/// The plan with one text replaced; the text must be there.
fn with(plan: &str, from: &str, to: &str) -> Ran {
    assert!(plan.contains(from), "{from}");
    run(&plan.replacen(from, to, 1))
}

#[test]
fn ids_and_references() {
    with(VI, "A1.3,Sửa", "A1.2,Sửa").exits(1).has("FAIL PL01 line 5 [A1.2]: the id is already used in line 4");
    with(EN, "T2; T1", "T2; T9").exits(1).has("FAIL PL02 line 4 [T3]: the predecessor \"T9\"").not("\"T2\"");
    with(EN, "T2,,Build", "T2,T7,Build").exits(1).has("the parent \"T7\" is not an id");
    with(JA, "A1.1,未着手", "A1.1と,未着手").exits(1).has("PL02");
    // 1.10 saved by Excel is 1.1 for the second time
    let dotted = "id,task\n1.1,a\n1.1,b\n1.20,c\n";
    run(dotted).has("Excel turns 1.10 into 1.1 when it saves").has("CHECK PL15: Excel changes these ids when it opens and saves the CSV (1.10 becomes 1.1): 1.20");
    with(EN, "T1,,", "T10,,").not("PL15");
}

#[test]
fn a_loop_is_printed() {
    let plan = "id,task,owner,effort,start,end,after\nA,a,An,1,2027-01-04,2027-01-04,C\nB,b,An,1,2027-01-05,2027-01-05,A\nC,c,An,1,2027-01-06,2027-01-06,B\nD,d,An,1,2027-01-07,2027-01-07,C\n";
    run(plan).exits(1).has("the predecessors form a loop: A → B → C → A").has("Critical path: not computed");
    run(&plan.replace("01-04,C", "01-04,")).not("PL03").has("A → B → C → D");
    // through a parent, on itself, on its own parent
    let up = "id,task,after\nP,p,Q1\nP.1,a,\nQ,q,\nQ1,b,P\n";
    run(up).has("PL03").has("P.1 → Q1 → P.1");
    run("id,task,after\nA,a,A\n").has("PL03 line 2 [A]: waits for itself");
    run("id,task,after\nA,a,\nA.1,b,A\n").has("waits for A, the parent or child of it");
    run("id,parent,task\nA,B,a\nB,A,b\n").has("each is the parent of the other");
}

#[test]
fn dates_against_links() {
    with(EN, "2027-01-08,2027-01-14", "2027-01-06,2027-01-14")
        .exits(1)
        .has("FAIL PL04 line 3 [T2]: starts 2027-01-06 but its predecessor T1 ends 2027-01-07");
    // a full day on both sides of the same day is a question; two halves are none
    with(EN, "2027-01-08,2027-01-14", "2027-01-07,2027-01-12").exits(0).has("CHECK PL04: 1 task(s) start on the last full day").has("T2 on T1");
    let half = "id,task,deliverable,owner,effort,start,end,after\nA,a,x,An,0.5,2027-01-05,2027-01-05,\nB,b,x,An,0.5,2027-01-05,2027-01-05,A\nM,m,,,0,2027-01-05,2027-01-05,B\n";
    run(half).exits(0).not("PL04").not("PL09");
    // an overlap that the plan states is no fault, more than that is
    let lap = |link: &str| with(EN, "2027-01-08,2027-01-14,T1", &format!("2027-01-06,2027-01-14,{link}"));
    lap("T1-2").exits(0).not("PL04");
    lap("T1FS-2d").not("PL04");
    lap("T1-1").has("1 day(s) of overlap allowed");
    lap("T1SS+2").not("PL04");
    lap("T1 SS+3 days").has("may start only after T1 has started 2027-01-04 + 3 day(s)");
    lap("T1FF").not("PL04");
    lap("T1SF").has("PL14").has("start to finish");
    with(EN, "01-14,T1,", "01-14,T1+2,").has("PL04 line 3 [T2]: starts 2027-01-08 but its predecessor T1 ends 2027-01-07 + 2 day(s)");
    // a link to a parent is a link to its last task
    with(VI, "2027-01-25,2027-02-09,A1,", "2027-01-25,2027-02-09,A1;A2.1,").has("PL03");
    with(VI, "A2.2,Màn hình,Màn hình,Bình,\"1,5\",2027-02-05,2027-02-09,A2.1", "A2.2,Màn hình,Màn hình,Bình,\"1,5\",2027-01-21,2027-02-09,A1")
        .has("predecessor A1 ends 2027-01-22")
        .not("PL02");
}

#[test]
fn totals() {
    with(VI, "\"9,5\"", "10").exits(1).has("FAIL PL05 line 6 [A2]: total 10 but the tasks below add up to 9.5");
    with(JA, "合計,,,8", "合計,,,9").exits(1).has("the total row says 9 but the tasks add up to 8");
    with(VI, "\"9,5\"", "").not("PL05"); // no total is no wrong total
}

#[test]
fn empty_cells() {
    with(EN, "Program,Bob", "Program,").exits(1).has("PL06").has("1 task(s) without an owner: T2");
    with(EN, "Bob,4,3,6", "Bob,,,").exits(1).has("without effort (write 0 for a wait or a milestone): T2");
    with(EN, "Program,Bob", ",Bob").exits(0).has("CHECK PL06 line 3: 1 task(s) without a deliverable: T2");
    // a wait of the customer and a milestone need none of the three
    with(VI, "佐藤,0,", "Khách,,").exits(0).not("PL06");
    with(EN, "Go live,,,0,", "Go live,,,,").exits(0).not("PL06");
    with(EN, "2027-01-08,2027-01-14", ",2027-01-14").exits(1).has("without a start or an end: T2");
}

#[test]
fn cells_that_cannot_be_read() {
    with(EN, "2027-01-08", "08/01/2027").exits(1).has("PL11 line 3 [T2]: start \"08/01/2027\": day and month cannot be told apart");
    with(EN, "Bob,4,", "Bob,about 4,").exits(1).has("effort \"about 4\" is not a number of days");
    with(EN, "Build,Program", "Build, test,Program").exits(1).has("put a text with a comma in quotes");
    with(EN, "T2,,Build", ",,Build").exits(1).has("a row with work or dates but no id was not read: Build");
    let hours = EN.replace(",effort,", ",effort (hours),");
    run(&hours).exits(2).has("not in days of one person");
    let day_first = "id,task,deliverable,owner,effort,start,end,after\nA,a,x,An,1,04/01/2027,04/01/2027,\nB,b,x,An,1,05/01/2027,05/01/2027,A\n";
    run_with(day_first, OFF, &["--dates", "dmy", "--country", "VN=An"]).exits(0).has("plan-check: OK");
}

#[test]
fn work_that_does_not_fit() {
    with(EN, "2027-01-08,2027-01-14", "2027-01-14,2027-01-08").exits(1).has("FAIL PL07 line 3 [T2]: ends 2027-01-08 before it starts 2027-01-14");
    with(EN, "Program,Bob,4,3,6", "Program,Bob,6,3,6")
        .exits(1)
        .has("FAIL PL08 line 3 [T2]: 6 day(s) of work, but 2027-01-08 to 2027-01-14 has 5 for Bob at 1")
        .not("PL09");
    // two persons have twice the days, a team has as many as it is told
    with(EN, "Program,Bob,4,3,6", "Program,\"Bob, Ann\",6,3,6").not("PL08");
    let team = EN.replace("Bob,4,3,6", "Dev team,9,3,9");
    run(&team).exits(0).has("CHECK PL08").has("--capacity");
    run_with(&team, OFF, &["--capacity", "Dev team=2"]).not("PL08");
    run_with(&team, OFF, &["--capacity", "Dev team=1"]).exits(1).has("FAIL PL08");
    with(EN, "Bob,4,3,6", "Bob,4,5,6").exits(1).has("PL17 line 3 [T2]: effort 4 lies outside its own range 5 to 6");
}

const LOAD: &str = "id,task,deliverable,owner,effort,start,end,after
A,a,x,An,4,2027-01-04,2027-01-08,
B,b,x,An,4,2027-01-05,2027-01-08,
C,c,x,Chi,1,2027-01-04,2027-01-08,
";

#[test]
fn a_person_over_capacity() {
    let lands = LANDS;
    let go = |plan: &str, more: &[&str]| run_with(plan, OFF, &[&lands[..], more].concat());
    // no order of work fits
    go(LOAD, &[]).exits(1).has("FAIL PL09 [An]: 8 day(s) of work in 2027-01-04 to 2027-01-08, which has 5 (160 %): A, B");
    go(&LOAD.replace("B,b,x,An", "B,b,x,Chi"), &[]).exits(0).not("PL09");
    // two tasks that touch in one day fit in the week
    let touch = LOAD.replace("An,4,2027-01-04,2027-01-08", "An,2,2027-01-04,2027-01-06").replace("An,4,2027-01-05", "An,2,2027-01-06");
    go(&touch, &[]).exits(0).not("PL09");
    // a light task that runs along full ones: it can be done, but not evenly
    let long = "id,task,deliverable,owner,effort,start,end,after
A,a,x,An,10,2027-01-04,2027-01-15,
B,b,x,An,4,2027-01-04,2027-01-29,
";
    go(long, &[]).exits(0).has("CHECK PL09 [An]: above capacity on 10 day(s) in 2 week(s)").has("weeks of 2027-01-04 120 %, 2027-01-11 120 %");
    go(&long.replace("An,4,", "An,0.4,"), &[]).not("PL09");
    // half a day a day
    go(&long.replace("An,10,", "An,5,").replace("An,4,", "An,0.2,"), &["--capacity", "An=50%"]).exits(0).not("PL0").has("An at 0.5 5.2 of 10 (52 %)");
    go(long, &["--capacity", "An=0.5"]).exits(1).has("PL08").has("at 0.5");
    // what the other owner can take over is not certain
    go(&LOAD.replace("B,b,x,An,4", "B,b,x,\"An, Chi\",4"), &[]).not("FAIL PL09");
    // half days at both ends of the week of 11 January: evenly spread it would look like 112 %
    let halves = "id,task,deliverable,owner,effort,start,end,after
A,a,x,An,2.5,2027-01-07,2027-01-11,
B,b,x,An,4,2027-01-11,2027-01-15,
C,c,x,An,1.5,2027-01-15,2027-01-18,
";
    go(halves, &[]).exits(0).not("PL09");
    // each of the two ways to spread the work finds another week too full: no week is
    let seam = "id,task,deliverable,owner,effort,start,end,after
A,a,x,An,5,2027-03-01,2027-03-08,
B,b,x,An,4,2027-03-08,2027-03-12,A-1
M,m,x,An,1,2027-03-01,2027-03-12,
";
    go(seam, &[]).exits(0).not("PL09");
    // nor is how two owners share a light task; a full one needs both
    let shared = |work: &str| long.replace("An,10,", &format!("\"An, Chi\",{work},"));
    go(&shared("10"), &[]).exits(0).not("PL09");
    go(&shared("20"), &[]).has("CHECK PL09 [An]").not("PL09 [Chi]");
    go(LOAD, &["--capacity", "Ann=0.5"]).has("--capacity names Ann, who owns no task");
}

#[test]
fn days_off() {
    with(VI, "2027-02-05,2027-02-09,A2.1", "2027-02-05,2027-02-08,A2.1")
        .exits(1)
        .has("FAIL PL10 line 8 [A2.2]: ends on a day off for Bình: 2027-02-08 Mon Tết");
    // the Japanese holiday is no day off in Vietnam
    with(VI, "2027-01-04,2027-01-08,,Xong", "2027-01-04,2027-01-11,,Xong").not("PL10");
    with(VI, "2027-01-12,2027-01-18", "2027-01-11,2027-01-18").has("PL10 line 4 [A1.2]: starts on a day off for 佐藤: 2027-01-11 Mon 成人の日");
    // a day off for everybody
    with(EN, "2027-01-15,2027-01-15", "2027-06-01,2027-06-01").has("is on a day off: 2027-06-01 Tue company day");
    // a weekend may be meant
    let sat = EN.replace("2027-01-15,2027-01-15", "2027-01-16,2027-01-16");
    run(&sat).exits(0).has("CHECK PL10 line 4 [T3]: is on a weekend (2027-01-16 Sat)");
    run_with(&sat, OFF, &["--work-on", "2027-01-16"]).exits(0).not("PL10");
    // work on a Saturday that is planned counts as a day
    let shift = "id,task,deliverable,owner,effort,start,end,after\nA,a,x,An,2,2027-01-16,2027-01-17,\n";
    run_with(shift, OFF, &["--country", "VN=An"]).exits(0).has("PL10").not("PL08").not("PL09");
    // days off count: ten working days less one
    let across = "id,task,deliverable,owner,effort,start,end,after\nA,a,x,An,10,2027-02-01,2027-02-12,\n";
    run_with(across, OFF, &["--country", "VN=An"]).exits(1).has("has 9 for An at 1");
}

#[test]
fn what_was_not_checked_is_said() {
    let t = Temp::new("plan-none");
    let p = t.0.join("p.csv").to_string_lossy().into_owned();
    std::fs::write(&p, EN).unwrap();
    let (out, _, exit) = qlib::out::capture(|| qlib::err::finish(main(std::slice::from_ref(&p))));
    assert!(exit == 0 && out.contains("CHECK PL14: holidays were not checked: no --holidays file") && !out.contains("plan-check: OK"), "{out}");
    run_with(EN, "date,name\n2026-01-01,x\n", &[]).has("off.csv has no day in 2027");
    run_with(VI, OFF, &[]).has("no country given for An, 佐藤, Bình: the holidays of jp, vn were not counted for them; --country \"jp=An,佐藤,Bình\"");
    run(&EN.replace(",owner,", ",whose,")).exits(0).has("CHECK PL14: no column for owner").not("PL06");
    run_with(EN, OFF, &["--country", "VN=Ann;JP=Sato"]).has("no country given for Bob: the holidays of jp, vn");
    run(&EN.replace("Bob,4", "Dev team,4")).has("load not checked for Dev team");
    run_with(EN, "day off\n1\n", &[]).exits(2).has("no header row");
    run_with(EN, "date,name\n5/1/2027,x\n", &[]).exits(2).has("off.csv: line 2: date \"5/1/2027\"");
}

#[test]
fn one_file_for_each_country() {
    let t = Temp::new("plan-lands");
    let p = |n: &str| t.0.join(n).to_string_lossy().into_owned();
    std::fs::write(p("p.csv"), VI.replace("2027-01-12,2027-01-18", "2027-01-11,2027-01-18")).unwrap();
    std::fs::write(p("jp.csv"), "国民の祝日・休日月日,国民の祝日・休日名称\n2027/1/11,成人の日\n").unwrap();
    std::fs::write(p("vn.csv"), "ngày,tên\n2027-02-08,Tết\n").unwrap();
    let args = |jp: &str| {
        let a = [p("p.csv"), "--holidays".into(), format!("{jp}={}", p("jp.csv")), "--holidays".into(), format!("VN={}", p("vn.csv"))];
        [&a[..], &LANDS.map(str::to_owned)[..]].concat()
    };
    let (out, _, exit) = qlib::out::capture(|| qlib::err::finish(main(&args("JP"))));
    assert!(exit == 1 && out.contains("[A1.2]: starts on a day off for 佐藤"), "{out}");
    let (out, _, exit) = qlib::out::capture(|| qlib::err::finish(main(&args("VN"))));
    assert!(exit == 0 && !out.contains("PL10"), "{out}");
}

#[test]
fn parents_deadline_late_tasks() {
    with(VI, "8,2027-01-04,2027-01-22", "8,2027-01-04,2027-01-21").exits(1).has("FAIL PL12 line 2 [A1]: the tasks below run 2027-01-04 to 2027-01-22");
    with(VI, "8,2027-01-04,2027-01-22", "8,2027-01-04,2027-01-29").exits(0).has("CHECK PL12").not("PL04"); // the link looks at the tasks, not at the parent row
    with(VI, "2027-01-25,2027-02-09,A1", "2027-01-25,2027-02-12,A1").exits(0).has("CHECK PL12 line 6 [A2]: its dates are wider");
    run_with(EN, OFF, &["--deadline", "2027-01-13"]).exits(1).has("FAIL PL13: the plan ends 2027-01-15, 2 working day(s) after the deadline 2027-01-13");
    run_with(EN, OFF, &["--deadline", "2027-01-15"]).exits(0).not("PL13");
    run_with(EN, OFF, &["--today", "2027-01-20"]).exits(0).has("CHECK PL16 line 3: 2 task(s) should have ended and are not marked done: T2, T3");
    run_with(EN, OFF, &["--today", "2027-01-14"]).not("PL16");
}

/// By hand: A (Mon-Tue) → B (Wed-Fri) → D (Mon 11-Tue 12); C (Wed 6) → D; E (Mon 4) has nothing behind it.
const NET: &str = "id,task,deliverable,owner,effort,start,end,after
A,a,x,An,2,2027-01-04,2027-01-05,
B,b,x,Bo,3,2027-01-06,2027-01-08,A
C,c,x,Chi,1,2027-01-06,2027-01-06,A
D,d,x,An,2,2027-01-11,2027-01-12,B;C
E,e,x,Dan,1,2027-01-04,2027-01-04,
F,f,x,Dan,1,2027-01-07,2027-01-07,
";

#[test]
fn critical_path_and_slack() {
    let off = "date,name\n2027-06-01,x\n";
    run_with(NET, off, &["--links-only"])
        .exits(0)
        .has("Critical path to 2027-01-12 (3 tasks): A → B → D")
        .has("Slack in working days, smallest first (links only): C 2, F 3, E 6");
    // E can move by two days only: Dan does F after it
    run_with(NET, off, &[]).has("(links, and each person in the planned order): C 2, F 3, E 5");
    // a free day before a task, and a step that only the person explains
    let late = NET.replace("2027-01-11,2027-01-12,B;C", "2027-01-12,2027-01-13,B;C");
    run_with(&late, off, &["--links-only"]).has("A → B →(1 free)→ D");
    let same = "id,task,deliverable,owner,effort,start,end,after\nA,a,x,An,2,2027-01-04,2027-01-05,\nB,b,x,An,3,2027-01-06,2027-01-08,\nC,c,x,Bo,1,2027-01-11,2027-01-11,B\n";
    run_with(same, off, &[]).has("Critical path to 2027-01-11 (3 tasks): A →(An)→ B → C");
    run_with(same, off, &["--links-only"]).has("(2 tasks): B → C").has("A 4");
}

#[test]
fn json_has_the_same_answer() {
    let r = run_with(EN, OFF, &["--json", "--deadline", "2027-01-13"]);
    let v = qlib::pyjson::loads(r.exits(1).out.trim()).unwrap();
    assert_eq!((v["result"].as_str(), v["effort"].as_f64(), v["end"].as_str()), (Some("FAIL"), Some(8.0), Some("2027-01-15")));
    assert_eq!(v["findings"][0]["code"], "PL13");
    assert_eq!(v["critical_path"].as_array().unwrap().len(), 3);
}

#[test]
fn wrong_use() {
    let go = |a: &[&str]| qlib::out::capture(|| qlib::err::finish(main(&a.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>())));
    assert_eq!(go(&[]).2, 2);
    assert_eq!(go(&["/no/such.csv"]).2, 2);
    assert!(go(&["--help"]).0.starts_with("usage: q flow plan-check"));
    run_with(EN, OFF, &["--capacity", "Bob"]).exits(2).has("write name=value");
    run_with(EN, OFF, &["--capacity", "Bob=fast"]).exits(2).has("a part of a day");
    run_with(EN, OFF, &["--deadline", "soon"]).exits(2).has("write YYYY-MM-DD");
}

#[test]
fn a_big_broken_plan_stays_under_40_lines() {
    let mut plan = String::from("id,task,deliverable,owner,effort,start,end,after\n");
    for i in 0..300 {
        plan += &format!("T{i},t,,P{},9,2027-01-16,2027-01-1{},T{}\n", i % 9, i % 10, i + 900);
    }
    let lines = |r: &Ran| r.out.lines().count();
    let r = run(&plan);
    assert!(r.exit == 1 && lines(&r) <= 40, "{}", lines(&r));
    assert!(lines(&run_with(&plan, OFF, &["--all"])) > 300);
}

#[test]
fn the_template_of_the_skill_is_clean() {
    let plan = include_str!("../../../../../plugins/q-flow/skills/plan/assets/plan.csv");
    let r = run_with(plan, "date,name\n2027-01-01,New Year\n", &["--capacity", "Hoa=0.5"]);
    r.exits(0).has("plan-check: OK");
}
