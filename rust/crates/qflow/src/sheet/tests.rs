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
    for t in ["2027-02-30", "1/5", "5月1日", "soon", "", "2027-13-01", "2027-01-05-06", "202701051"] {
        assert_eq!(date(t, Order::Dmy), None, "{t}");
    }
}

#[test]
fn only_a_weekday_or_a_time_may_stand_behind_a_date() {
    let want = Some(day(2027, 1, 5));
    for t in [
        "2027-01-05 09:00", "2027/1/5 0:00:00", "2027-01-05T09:00:00Z", "2027-01-05T09:00:00.000+09:00", "2027/1/5 9:30 PM", "2027-01-05 9h30",
        "2027年1月5日 9時30分", "2027年1月5日（火）", "2027年 1月 5日", "2027-01-05 Tue", "2027/1/5(火・祝) 10:00", "2027-01-05 thứ 3", "2027-01-05, Tuesday",
    ] {
        assert_eq!(date(t, Order::None), want, "{t}");
    }
    for t in [
        "2027-01-05 → 2027-01-30", "2027-01-05 - 2027-01-30", "2027/1/5〜1/30", "2027-01-05 or later", "2027-01-05 dự kiến", "2027/1/5(仮)", "2027年1月5日頃",
        "2027-01-05 30", "2027-01-05 25:00", "2027-01-05, 2027-01-06",
    ] {
        assert_eq!(date(t, Order::None), None, "{t}");
    }
    assert!(date_hint("2027-01-05 → 2027-01-30").contains("two dates in one cell"));
    assert!(date_hint("2027-01-05 or later").contains("not a date"));
}

#[test]
fn a_range_of_days_in_one_cell() {
    let feb = |a: i64, b: i64| Some((day(2027, 2, a), day(2027, 2, b)));
    for t in [
        "2027-02-05 - 2027-02-11", "2027-02-05 → 2027-02-11", "2027/2/5〜2027/2/11", "2027/2/5～2/11", "2027年2月5日〜11日", "2027年2月5日から2月11日まで",
        "2027-02-05 -> 2027-02-11", "2027-02-05 to 2027-02-11", "từ 2027-02-05 đến 2027-02-11", "2027-02-05 – 2027-02-11", "2027/2/5(金)〜2/11(木)", "2027-02-05-2027-02-11",
    ] {
        assert_eq!(dates(t, Order::None), feb(5, 11), "{t}");
    }
    assert_eq!(dates("2027-02-05", Order::None), feb(5, 5));
    assert_eq!(dates("05/02/2027 - 11/02/2027", Order::Dmy), feb(5, 11));
    assert_eq!(dates("05/02/2027 - 11/02", Order::Dmy), feb(5, 11));
    assert_eq!(dates("2026-12-29〜1/3", Order::None), Some((day(2026, 12, 29), day(2027, 1, 3))));
    for t in ["2027-02-11 - 2027-02-05", "2027-02-05, 2027-02-08", "2027-02-05 and more", "05/02/2027 - 11/02/2027", "2027-02-05 -", "2027/2/5〜2/30"] {
        assert_eq!(dates(t, Order::None), None, "{t}");
    }
}

#[test]
fn numbers_with_units_and_both_decimal_signs() {
    for (t, n) in [("3", 3.0), ("2.5", 2.5), ("2,5", 2.5), ("1,200", 1200.0), ("3 ngày", 3.0), ("3人日", 3.0), ("０．５", 0.5), ("4d", 4.0), ("0,125", 0.125), ("0,5", 0.5), ("-1,200", -1200.0), ("12,000", 12000.0), ("1,234,567.5", 1_234_567.5)] {
        assert_eq!(number(t), Some(n), "{t}");
    }
    for t in ["3人月", "8h", "2-3", "=SUM(A1:A3)", "1,2,3", "0,125,000", "nan", ""] {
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
    for t in [
        "Open", "In progress", "Mở", "Đang làm", "Chờ khách", "Chưa làm", "未完了", "対応中", "確認待ち", "完了予定", "60%", "Not done", "起票済", "一部完了",
        "一部対応済み", "未解決", "お客様回答待ち", "Đang chờ khách xác nhận", "partly done", "Chưa xong",
    ] {
        assert_eq!(state(t), State::Open, "{t}");
    }
    for t in [
        "Closed", "done", "Đóng", "Đã xong", "Hoàn thành", "完了", "対応済み", "クローズ", "解決済", "100%", "対応完了", "修正済み", "Done.", "ĐÃ  ĐÓNG",
        "Won’t fix", "完了済", "すべて完了", "đã khắc phục",
    ] {
        assert_eq!(state(t), State::Closed, "{t}");
    }
    // no word closes an item by the way it ends: told somebody, checked, reviewed, ordered, shared, understood
    for t in ["blue", "", "連絡済", "確認済み", "レビュー済", "手配済み", "共有済", "調査完了", "設計完了", "Understood", "中", "đã báo khách", "đã xong phần 1"] {
        assert_eq!(state(t), State::Unknown, "{t}");
    }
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

const HEAD: &str = "id,task,owner,effort,start,end,note\n";

/// The rows after the header, or why the file is refused.
fn rows(body: &str) -> Result<usize, String> {
    let all = |t: &str| table(t.as_bytes()).map(|t| t.rows.len()).map_err(|e| e.msg);
    let n = all(&format!("{HEAD}{body}"));
    // the line ends of Windows change nothing
    assert_eq!(n.as_ref().ok(), all(&format!("{HEAD}{body}").replace('\n', "\r\n")).as_ref().ok(), "{body}");
    n
}

#[test]
fn a_quote_that_swallows_rows_is_named() {
    let refused = |body: &str, part: &str| {
        let e = rows(body).err().unwrap_or_else(|| panic!("read: {body}"));
        assert!(e.contains(part), "{part:?} is not in {e}");
    };
    // never closed
    refused("1,a,An,4,2027-02-01,2027-02-04,\"15 inch\n2,b,Chi,2,2027-02-01,2027-02-02,\n", "line 2: a quote (\") opens here and is never closed");
    refused("1,a,An,4,2027-02-01,2027-02-04,\n2,\"b,Chi,2,2027-02-01,2027-02-02,\n", "line 3: a quote");
    // closed by the stray quote of a later cell, or by the next cell in quotes
    refused("1,a,An,4,2027-02-01,2027-02-04,\"x\n2,b,Chi,2,2027-02-01,2027-02-02,\n3,15\",Chi,2,2027-02-01,2027-02-02,\n", "line 2, cell 7");
    refused("1,\"màn 15,An,4,2027-02-01,2027-02-04,\n2,màn 15\",Chi,2,2027-02-01,2027-02-02,\n", "only in line 3");
    refused("1,a,An,4,2027-02-01,2027-02-04,\"x\n2,\"b, c\",Chi,2,2027-02-01,2027-02-02,\n", "line 2, cell 7");
    refused("A,a,An,4,2027-02-01,2027-02-04,\"x\nB,b,Chi,2,2027-02-01,2027-02-02,\"\n", "only in line 3");
    refused("1,\"màn 15,An,4,2027-02-01,2027-02-04,\"ghi chú\"\n", "only by the quote of another cell");
    // in the header, and with the other separators
    assert!(table(b"\"id,task\n1,a\n").err().unwrap().msg.contains("line 1: a quote"));
    assert!(table(b"id;task\n1;\"a\n2;b\n").err().unwrap().msg.contains("line 2: a quote"));
    assert!(table(b"id\ttask\n1\t\"a\n2\tb\n").err().unwrap().msg.contains("line 2: a quote"));
}

#[test]
fn quotes_that_are_right_or_harmless_are_read() {
    let end = "An,4,2027-02-01,2027-02-04,";
    for (body, n) in [
        (format!("1,\"a, b\",{end}\"c, d\"\n2,b,{end}\n"), 2),
        (format!("1,15\" screen,{end}12\"\n2,Nút \"Lưu\",{end}\n"), 2),
        (format!("1,\"Nút \"\"Lưu\"\", 15\"\"\",{end}\n2,b,{end}\"\"\n"), 2),
        (format!("1,\"Nút \"Lưu\" bị lỗi\",{end}\n"), 1),
        (format!("1,\"a\" ,{end}\"b\" \n2,b,{end}\n"), 2),
        // notes of several lines, with commas, dates and an empty line in them
        (format!("1,a,{end}\"Họp 2027-02-01, An và Chi:\n- sửa màn hình, font, nút, màu, chữ, cỡ\n\n- hạn 2027-02-05\"\n2,b,{end}\n"), 2),
        (format!("1,\"dòng 1\nA,B\",{end}\n2,b,{end}\n"), 2),
        (format!("1,a,{end}\"調査中,再現せず\n1,5 日\"\n2,b,{end}\n"), 2),
        (format!("1,a,{end}\"画面A,画面B,画面C,画面D,画面E,画面F,画面G\nx\"\n"), 1),
    ] {
        assert_eq!(rows(&body), Ok(n), "{body}");
    }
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
fn a_long_chain_keeps_both_ends() {
    let steps = |n: usize| (0..n).map(|i| if i == 0 { "T0".to_owned() } else { format!(" → T{i}") }).collect::<Vec<_>>();
    assert_eq!(chain(&steps(3), 25), "T0 → T1 → T2");
    assert_eq!(chain(&steps(2000), 7), "T0 → T1 → … 1993 more … → T1995 → T1996 → T1997 → T1998 → T1999");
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
