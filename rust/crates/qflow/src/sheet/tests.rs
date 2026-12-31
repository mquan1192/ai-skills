//! Cells, dates and headers of the tables that `plan-check` and `raid-check` read.

use super::*;
use crate::testkit::Temp;

const F: &[Field] =
    &[Field { name: "id", words: &["id", "ma", "番号", "no"] }, Field { name: "task", words: &["task", "viec", "課題"] }];

fn table(bytes: &[u8]) -> Result<Table, QErr> {
    let t = Temp::new("sheet");
    let p = t.0.join("t.csv");
    std::fs::write(&p, bytes).unwrap();
    read(&p.to_string_lossy(), F, &["id", "task"], &[])
}

#[test]
fn days_and_weekdays() {
    assert_eq!(day(1970, 1, 1), 0);
    for d in [-800_000, -1, 0, 59, 11_016, 20_818, 700_000] {
        let (y, m, dd) = civil(d);
        assert_eq!(day(y, m, dd), d);
    }
    assert_eq!(iso_day(day(2027, 1, 11)), "2027-01-11 Mon");
    assert!(weekend(day(2028, 2, 27)) && !weekend(day(2028, 2, 29)));
}

#[test]
fn a_date_reads_one_way_or_not_at_all() {
    let want = Some(day(2027, 1, 5));
    for t in ["2027-01-05", "2027/1/5", "2027.1.5", "20270105", "2027年1月5日", "２０２７／０１／０５", "2027-01-05 (火)", "2027-01-05T09:00"] {
        assert_eq!(date(t, Order::None), want, "{t}");
    }
    assert_eq!(date("05/01/2027", Order::None), None);
    assert!(date_hint("05/01/2027").contains("--dates dmy"));
    assert_eq!(date("05/01/2027", Order::Dmy), want);
    assert_eq!(date("1/5/2027", Order::Mdy), want);
    for t in ["2027-02-30", "1/5", "5月1日", "soon", ""] {
        assert_eq!(date(t, Order::Dmy), None, "{t}");
    }
}

#[test]
fn numbers_with_units_and_both_decimal_signs() {
    for (t, n) in [("3", 3.0), ("2.5", 2.5), ("2,5", 2.5), ("1,200", 1200.0), ("3 ngày", 3.0), ("3人日", 3.0), ("０．５", 0.5), ("4d", 4.0)] {
        assert_eq!(number(t), Some(n), "{t}");
    }
    for t in ["3人月", "8h", "2-3", "=SUM(A1:A3)", "1,2,3", "nan", ""] {
        assert_eq!(number(t), None, "{t}");
    }
    assert_eq!(show(2.50), "2.5");
    assert_eq!(show(20.0), "20");
}

#[test]
fn persons_of_a_cell() {
    let names = |t: &str| people(t).join("|");
    assert_eq!(names("An (trưởng nhóm); Bình 50%"), "An|Bình");
    assert_eq!(names("An và Chi, an"), "An|Chi");
    assert_eq!(names("佐藤さん・鈴木、田中"), "佐藤|鈴木|田中");
    assert_eq!(names("グエン・アン"), "グエン・アン");
    assert_eq!(names("Ann & Bob/Cy"), "Ann|Bob|Cy");
    assert_eq!(names("お客様, 田中様"), "お客様|田中");
    assert_eq!(name_key("佐藤さん"), name_key("佐藤"));
    assert_eq!(names("-"), "");
}

#[test]
fn status_words() {
    for t in ["Open", "In progress", "Mở", "Đang làm", "Chờ khách", "Chưa làm", "未完了", "対応中", "確認待ち", "完了予定", "60%"] {
        assert_eq!(state(t), State::Open, "{t}");
    }
    for t in ["Closed", "done", "Đóng", "Đã xong", "Hoàn thành", "完了", "対応済み", "クローズ", "解決済", "100%"] {
        assert_eq!(state(t), State::Closed, "{t}");
    }
    assert_eq!(state("blue"), State::Unknown);
    assert_eq!(state(""), State::Unknown);
}

#[test]
fn the_header_is_found_in_three_languages_and_below_a_title() {
    let t = table("\u{feff}Mã,Việc\r\n1,\"a, b\"\r\n".as_bytes()).unwrap();
    assert_eq!(t.cell(&t.rows[0], "task"), "a, b");
    let t = table("課題管理表,,\n作成日,2027-01-05,\n\nNo.,課題（内容）,他\n1,遅い,x\n".as_bytes()).unwrap();
    assert_eq!((t.rows.len(), t.cell(&t.rows[0], "task")), (1, "遅い"));
    // Excel where the decimal sign is a comma, and a tab
    assert_eq!(table(b"id;task\n1;a,b\n").unwrap().cell(&table(b"id;task\n1;a,b\n").unwrap().rows[0], "task"), "a,b");
    assert_eq!(table(b"id\ttask\n1\ta\n").unwrap().rows.len(), 1);
    // Shift_JIS
    assert_eq!(table(b"\x94\xd4\x8d\x86,\x89\xdb\x91\xe8\n1,x\n").unwrap().rows.len(), 1);
}

#[test]
fn a_file_that_cannot_be_read_says_why() {
    let why = |b: &[u8]| {
        let e = table(b).err().unwrap();
        assert_eq!(e.exit_code(), 2);
        e.msg
    };
    assert!(why(b"PK\x03\x04rest").contains("Excel workbook"));
    assert!(why(b"").contains("empty"));
    assert!(why(b"a,b\n1,2\n").contains("no header row with the columns id, task"));
    assert!(why(b"id,task\n").contains("no row under it"));
    assert!(why(b"\xff\x00\x81\xfe\xfd,\n").contains("not text"));
    let e = read("/no/such.csv", F, &["id"], &[]).err().unwrap();
    assert!(e.exit_code() == 2 && e.msg.contains("cannot be opened"));
}

#[test]
fn a_column_can_be_named() {
    let t = Temp::new("sheet-col");
    let p = t.0.join("t.csv").to_string_lossy().into_owned();
    std::fs::write(&p, "Ref,What\n7,x\n").unwrap();
    let col = |c: &[&str]| read(&p, F, &["id", "task"], &c.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>());
    assert_eq!(col(&["id=Ref", "task=What"]).unwrap().title("id"), "Ref");
    assert!(col(&["id=Ref"]).is_err());
    assert!(col(&["nope=Ref"]).err().unwrap().msg.contains("fields: id, task"));
}

#[test]
fn the_report_stays_short() {
    let mut f = Findings::default();
    for i in 0..200 {
        f.fail("X01", i + 1, "", "a");
        f.check("X02", i + 1, "", "b");
    }
    let lines = f.lines(false, 30);
    assert_eq!(lines.len(), 12);
    assert!(lines.iter().any(|l| l.contains("… 195 more X01 (--all shows them)")));
    assert_eq!(f.lines(true, 30).len(), 400);
    assert_eq!(verdict(&f), "FAIL 200 · CHECK 200");
}
