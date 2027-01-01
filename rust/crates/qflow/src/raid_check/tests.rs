//! Every rule on a table with the fault and on one without it, in Vietnamese, Japanese and English.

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

fn run_with(prev: Option<&str>, now: &str, more: &[&str]) -> Ran {
    let t = Temp::new("raid");
    let p = |n: &str| t.0.join(n).to_string_lossy().into_owned();
    std::fs::write(p("now.csv"), now).unwrap();
    let mut a = vec![p("now.csv"), "--today".into(), "2027-01-25".into()];
    if let Some(prev) = prev {
        std::fs::write(p("last.csv"), prev).unwrap();
        a.extend(["--prev".into(), p("last.csv")]);
    }
    a.extend(more.iter().map(|m| (*m).to_owned()));
    let (out, err, exit) = qlib::out::capture(|| qlib::err::finish(main(&a)));
    Ran { out: out + &err, exit }
}

const VI: &str = "Mã,Vấn đề,Người phụ trách,Hạn,Trạng thái,Kết quả,Cập nhật
K-1,Mail nhắc đến trễ,An,2027-01-29,Đang làm,,2027-01-20
K-2,Sai múi giờ,Bình,2027-01-28,Mở,,2027-01-20
K-3,Lỗi font,Chi,2027-01-15,Đóng,Đổi font,2027-01-15
";
const JA: &str = "課題管理表,,,,,,
No.,課題,担当,期限,状況,対応,更新日
1,メールが遅い,佐藤,2027/1/29,対応中,調査中,2027/1/20
2,時差の誤り,鈴木,2027/1/28,未着手,,2027/1/20
3,文字化け,田中,2027/1/15,完了,フォント変更,2027/1/15
";
const EN: &str = "id,issue,owner,due,status,resolution,updated
R1,Mail comes late,Ann,2027-01-29,In progress,,2027-01-20
R2,Wrong time zone,Bob,2027-01-28,Open,,2027-01-20
R3,Broken font,Cy,2027-01-15,Closed,New font,2027-01-15
";

/// `text` with one part replaced; the part must be there.
fn put(text: &str, from: &str, to: &str) -> String {
    assert!(text.contains(from), "{from}");
    text.replacen(from, to, 1)
}

#[test]
fn a_clean_week_is_ok() {
    for t in [VI, JA, EN] {
        run_with(Some(t), t, &[]).exits(0).has("raid-check: OK").has("Nothing changed").has("3 items: 2 open, 1 closed");
    }
    // moved forward and closed, with all that belongs to it
    let now = put(EN, "2027-01-28,Open,,2027-01-20", "2027-01-28,Closed,UTC+9 everywhere,2027-01-25");
    run_with(Some(EN), &now, &[]).exits(0).has("raid-check: OK").has("Closed since last week (1): R2");
}

#[test]
fn a_row_that_is_gone() {
    for (t, row, id) in [
        (VI, "K-2,Sai múi giờ,Bình,2027-01-28,Mở,,2027-01-20\n", "K-2"),
        (JA, "2,時差の誤り,鈴木,2027/1/28,未着手,,2027/1/20\n", "2"),
        (EN, "R2,Wrong time zone,Bob,2027-01-28,Open,,2027-01-20\n", "R2"),
    ] {
        run_with(Some(t), &put(t, row, ""), &[]).exits(1).has(&format!("FAIL RC01 [{id}]: gone since last week, was open"));
    }
    run_with(Some(EN), &put(EN, "R3,Broken font,Cy,2027-01-15,Closed,New font,2027-01-15\n", ""), &[]).exits(0).has("CHECK RC01 [R3]");
}

#[test]
fn a_list_that_was_numbered_again() {
    let rows = |n: std::ops::Range<usize>, skip: usize| {
        let mut out = String::from("No,課題,担当,期限,状況,対応\n");
        for (k, i) in n.filter(|i| *i != skip).enumerate() {
            out += &format!("{},事象{i},佐藤,2027-02-10,対応中,\n", k + 1);
        }
        out
    };
    let r = run_with(Some(&rows(0..8, 99)), &rows(0..8, 3), &[]);
    r.exits(1).has("RC01: 4 item(s) got another id: 5 is now 4").has("RC01 [4]: gone since last week, was open (対応中): 事象3").not("RC13").not("[8]");
    run_with(Some(EN), &EN.replace("R2,", "R9,"), &[]).exits(1).has("RC01 line 3 [R9]: this item was R2 last week").not("gone");
}

#[test]
fn due_dates_owner_status() {
    let now = put(JA, "鈴木,2027/1/28,未着手,,2027/1/20", "田中,2027/2/26,対応中,,2027/1/25");
    run_with(Some(JA), &now, &[])
        .exits(0)
        .has("CHECK RC02 line 4 [2]: due date moved 2027-01-28 → 2027-02-26 (+29 days)")
        .has("Status changed (1): 2 未着手 → 対応中")
        .has("Owner changed (1): 2 鈴木 → 田中");
    run_with(Some(EN), &put(EN, "2027-01-28", ""), &[]).has("due date moved 2027-01-28 → no date").has("RC07");
    // a due date that comes in late did not move
    run_with(Some(&put(EN, "2027-01-28", "")), EN, &[]).not("RC02");
}

#[test]
fn overdue_and_stale() {
    let late = put(VI, "2027-01-28", "2027-01-20");
    run_with(Some(&late), &late, &[]).exits(0).has("CHECK RC03: 1 open item(s) are overdue on 2027-01-25: K-2 5 d Bình");
    // due today is not late; a closed item is never late (K-3)
    let today = put(VI, "2027-01-28", "2027-01-25");
    run_with(Some(&today), &today, &[]).not("RC03");
    let old = put(VI, "Mở,,2027-01-20", "Mở,,2027-01-10");
    run_with(Some(&old), &old, &[]).has("RC04: 1 open item(s) without an update for more than 14 days: K-2 15 d");
    run_with(Some(&old), &old, &["--stale-days", "15"]).not("RC04");
}

#[test]
fn open_again_and_closed_without_result() {
    let again = put(EN, "Closed,New font,2027-01-15", "Open,New font,2027-01-25").replace("2027-01-15", "2027-01-30");
    run_with(Some(EN), &again, &[]).exits(0).has("CHECK RC05 line 4 [R3]: open again: Closed → Open");
    let shut = |t: &str, from: &str, to: &str| run_with(Some(t), &put(t, from, to), &[]);
    shut(VI, "Mở,,2027-01-20", "Đã xong,,2027-01-25").exits(1).has("FAIL RC06").has("closed this week with an empty \"Kết quả\": K-2");
    shut(JA, "未着手,,2027/1/20", "完了,,2027/1/25").exits(1).has("RC06").has("\"対応\": 2");
    // closed before last week: a question, not a fault of this week
    let old = put(EN, "New font", "");
    run_with(Some(&old), &old, &[]).exits(0).has("CHECK RC06: 1 closed item(s) with an empty \"resolution\": R3");
    // only a note column: its text counts, and an empty one is a question
    let note = |t: &str| t.replace(",resolution,", ",note,");
    run_with(Some(&note(EN)), &note(EN), &[]).exits(0).not("RC06").has("RC12: no column for the result of an item; its note column was read instead");
    run_with(Some(&note(EN)), &note(&put(EN, "Open,,2027-01-20", "Closed,,2027-01-25")), &[]).exits(0).has("CHECK RC06");
}

#[test]
fn what_an_open_item_needs() {
    let none = put(EN, "Bob,2027-01-28", ",");
    run_with(Some(&none), &none, &[]).exits(0).has("RC07: 1 open item(s) without an owner: R2").has("RC07: 1 open item(s) without a due date: R2");
    let shut = put(EN, "Cy,2027-01-15,Closed", ",,Closed");
    run_with(Some(&shut), &shut, &[]).not("RC07");
}

#[test]
fn ids_cells_and_words() {
    let twice = put(EN, "R2,", "R1,");
    run_with(None, &twice, &[]).exits(1).has("FAIL RC08 line 3 [R1]: the id is already used in line 2");
    run_with(None, &put(EN, "2027-01-28", "28/01/2027"), &[]).exits(1).has("RC09 line 3 [R2]: due \"28/01/2027\"").not("RC07");
    run_with(None, &put(EN, "2027-01-28", "28/01/2027").replace("2027-01-29", "29/01/2027"), &["--dates", "dmy"]).exits(0);
    run_with(None, &put(EN, "R2,", ","), &[]).exits(1).has("a row without an id was not read: Wrong time zone");
    run_with(None, &put(EN, "Wrong time zone", "Wrong, time zone"), &[]).exits(1).has("put a text with a comma in quotes");
    let odd = put(EN, "Open", "blue");
    run_with(Some(&odd), &odd, &[]).exits(0).has("RC10: the status \"blue\" is not known, read as open");
    run_with(Some(&odd), &odd, &["--closed", "blue"]).not("RC10").has("1 open, 2 closed");
    run_with(None, EN, &[]).exits(0).has("RC12: not compared with last week: no --prev file").not("raid-check: OK");
    run_with(None, "id,issue\n1,a\n", &[]).exits(2).has("no header row with the columns id, status");
}

#[test]
fn changes_nobody_wrote_down() {
    let quiet = put(EN, "Bob,", "Cy,");
    run_with(Some(EN), &quiet, &[]).exits(0).has("RC11: 1 row(s) changed but their \"updated\" date did not: R2");
    run_with(Some(EN), &put(&quiet, "Open,,2027-01-20", "Open,,2027-01-25"), &[]).not("RC11").has("Rows changed (1): R2 (owner)");
    run_with(Some(EN), &put(EN, "Wrong time zone", "Login fails"), &[]).has("RC13: the text of 1 item(s) is not last week's: R2");
    // spaces and case are no other text; a lost column is named
    run_with(Some(EN), &put(EN, "Wrong time zone", "wrong  time zone "), &[]).has("raid-check: OK");
    let narrow: String = EN.lines().map(|l| l.rsplit_once(',').unwrap().0.to_owned() + "\n").collect();
    run_with(Some(EN), &narrow, &[]).has("column(s) of last week that are gone: updated");
    let more = format!("{EN}R4,New one,Ann,2027-02-05,Open,,2027-01-25\n");
    run_with(Some(EN), &more, &[]).exits(0).has("New (1): R4").has("raid-check: OK");
}

#[test]
fn what_last_week_does_not_say_is_not_compared() {
    // a due date nobody can read: no change is claimed, and the line is named
    let odd = put(&put(EN, "2027-01-29", "29/01/2027"), "2027-01-28", "28/01/2027");
    let now = put(&put(EN, "2027-01-29", "2027-03-20"), ",,2027-01-20", ",,2027-01-25");
    run_with(Some(&odd), &now, &[])
        .exits(0)
        .has("CHECK RC12: not compared, 2 place(s) of last week's file")
        .has("line 2 [R1] due \"29/01/2027\": day and month cannot be told apart")
        .has("line 3 [R2] due")
        .not("Rows changed")
        .not("RC11")
        .has("Nothing changed since last week in what was compared")
        .not("raid-check: OK");
    run_with(Some(&odd), &now, &["--dates", "dmy"]).has("RC02 line 2 [R1]: due date moved 2027-01-29 → 2027-03-20").not("[R2]").not("RC12");
    // an id twice, a row without an id, a comma without quotes
    let twice = put(EN, "R2,", "R1,");
    run_with(Some(&twice), &put(EN, "R2,Wrong time zone,Bob,2027-01-28,Open,,2027-01-20\n", ""), &[]).exits(0).has("RC12").has("line 3 [R1] the id is already used in line 2").not("raid-check: OK");
    run_with(Some(&put(EN, "R2,", ",")), EN, &[]).has("RC12: not compared, 1 place(s)").has("a row without an id was not read: Wrong time zone");
    run_with(Some(&put(EN, "Wrong time zone", "Wrong, time zone")), EN, &[]).has("RC12: not compared").has("more cells than the header has");
    run_with(Some(&put(EN, "New font", "\"New font")), EN, &[]).exits(2).has("last.csv: line 4: a quote");
    // a column that is new this week
    let narrow: String = EN.lines().map(|l| { let c: Vec<&str> = l.split(',').collect(); [&c[..3], &c[4..]].concat().join(",") + "\n" }).collect();
    run_with(Some(&narrow), EN, &[]).exits(0).has("last week's file has no column for due: not compared").not("RC02");
    run_with(Some(EN), &put(EN, "2027-01-28", "TBD"), &[]).exits(1).has("RC09 line 3 [R2]: due \"TBD\"").has("Nothing changed since last week in what was compared");
    // the same dates in another form
    run_with(Some(&EN.replace("2027-01-", "2027/1/")), EN, &[]).exits(0).has("raid-check: OK").has("Nothing changed since last week");
}

#[test]
fn a_status_that_only_ends_like_a_closed_one_stays_open() {
    let list = |s: &str| put(JA, "2027/1/28,未着手", &format!("2027/1/20,{s}"));
    for s in ["連絡済", "確認済み", "調査完了"] {
        run_with(Some(&list(s)), &list(s), &[]).has(&format!("RC10: the status \"{s}\" is not known, read as open")).has("RC03").has("2 open, 1 closed");
    }
    for s in ["一部完了", "起票済", "一部対応済み"] {
        run_with(Some(&list(s)), &list(s), &[]).not("RC10").has("RC03").has("2 open, 1 closed");
    }
    run_with(Some(&list("連絡済")), &list("連絡済"), &["--closed", "連絡済"]).not("RC10").has("1 open, 2 closed");
}

#[test]
fn a_due_cell_with_two_dates_is_no_date() {
    let two = put(EN, "2027-01-28", "2027-01-05 → 2027-01-30");
    run_with(None, &two, &[]).exits(1).has("RC09 line 3 [R2]: due").has("two dates in one cell").not("RC03");
    run_with(None, &put(EN, "R1,Mail comes late", "R1,\"Mail 15"), &[]).exits(2).has("now.csv: line 2: a quote");
}

#[test]
fn swapped_ids_and_one_new_text() {
    let now = put(&put(&put(EN, "R1,", "Rx,"), "R2,", "R1,"), "Rx,", "R2,");
    let now = put(&now, "Broken font", "Broken font (server B)");
    run_with(Some(EN), &now, &[]).exits(1).has("RC01: 2 item(s) got another id: R1 is now R2").has("RC13: the text of 1 item(s) is not last week's: R3").not("gone since").not("New (").not("R1 (id)");
    // the id of a lost row now belongs to another item: the row is gone
    let was = "id,issue,status\n1,a,open\n2,b,open\n3,c,open\n4,d,open\n";
    run_with(Some(was), "id,issue,status\n1,a,open\n2,c,open\n3,d,open\n", &[]).exits(1).has("[2]: gone since last week, was open").not("RC13").has("Nothing else changed");
}

#[test]
fn json_and_wrong_use() {
    let r = run_with(Some(EN), &put(EN, "2027-01-28", "2027-02-01"), &["--json"]);
    let v = qlib::pyjson::loads(r.exits(0).out.trim()).unwrap();
    assert_eq!((v["result"].as_str(), v["changes"]["due"][0]["to"].as_str()), (Some("CHECK"), Some("2027-02-01")));
    let go = |a: &[&str]| qlib::out::capture(|| qlib::err::finish(main(&a.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>())));
    assert_eq!(go(&[]).2, 2);
    assert!(go(&["--help"]).0.starts_with("usage: q flow raid-check"));
    run_with(None, EN, &["--today", "x"]).exits(2);
    run_with(None, EN, &["--stale-days", "-5"]).exits(2).has("--stale-days -5: write a number of days, 0 or more");
    run_with(None, EN, &["--stale-days=-1"]).exits(2);
    run_with(None, EN, &["--stale-days", "0"]).exits(0).has("RC04");
}

#[test]
fn a_long_list_stays_under_40_lines() {
    let list = |d: usize| {
        let mut t = String::from("id,issue,owner,due,status,updated\n");
        for i in 0..400 {
            t += &format!("K{i},i{i},,2027-01-{:02},Open,2026-12-01\n", d + i % 9);
        }
        t
    };
    let r = run_with(Some(&list(1)), &list(12), &[]);
    assert!(r.out.lines().count() <= 40, "{}", r.out);
    assert!(run_with(Some(&list(1)), &list(12), &["--all"]).out.lines().count() > 400);
}

#[test]
fn the_template_of_the_skill_is_clean() {
    let list = include_str!("../../../../../plugins/q-flow/skills/plan/assets/issues.csv");
    run_with(Some(list), list, &[]).exits(0).has("raid-check: OK");
}
