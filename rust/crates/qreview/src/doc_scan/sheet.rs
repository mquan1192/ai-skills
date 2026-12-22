//! The Excel reader of `doc-scan`: cells with their formula, comments, text in shapes, hidden sheets, struck-out text.
//! New in 4.0.0, no Python source. Elements are matched by their local name: a "strict" workbook has other namespaces.

use super::office::{Zip, core_meta, member_from, own_text, parse};
use super::{Extra, Grid, Item, Row};
use qlib::text;
use qlib::xml::roxmltree::Node;
use std::collections::{HashMap, HashSet};

/// Mark of a cell whose number was turned into a date here.
pub(super) const DATE_CELL: &str = "date cell";

type N<'a, 'i> = Node<'a, 'i>;

fn kids<'a, 'i>(n: N<'a, 'i>, name: &'static str) -> impl Iterator<Item = N<'a, 'i>> {
    n.children().filter(move |c| c.is_element() && c.tag_name().name() == name)
}

fn below<'a, 'i>(n: N<'a, 'i>, name: &'static str) -> impl Iterator<Item = N<'a, 'i>> {
    n.descendants().filter(move |c| c.is_element() && c.tag_name().name() == name)
}

fn on(n: N<'_, '_>, key: &str) -> bool {
    matches!(n.attribute(key), Some("1" | "true"))
}

/// `<strike/>` in a font or in the properties of a run.
fn struck(n: N<'_, '_>) -> bool {
    kids(n, "strike").any(|s| !matches!(s.attribute("val"), Some("0" | "false")))
}

/// A string item: its text and the part that is struck out. The reading aid of Japanese (`rPh`) is no text.
fn rich(n: N<'_, '_>) -> (String, String) {
    let (mut all, mut out) = (String::new(), String::new());
    for part in n.children() {
        match part.tag_name().name() {
            "t" => all.push_str(own_text(&part)),
            "r" => {
                let s: String = kids(part, "t").map(|t| own_text(&t)).collect();
                if kids(part, "rPr").any(struck) {
                    out.push_str(&s);
                }
                all.push_str(&s);
            }
            _ => {}
        }
    }
    (all, out)
}

/// Relationship id -> (last word of the type, member name) of one part.
fn relations(zip: &mut Zip, part: &str) -> Result<HashMap<String, (String, String)>, String> {
    let (folder, file) = part.rsplit_once('/').unwrap_or(("", part));
    let name = format!("{folder}/_rels/{file}.rels");
    let Some(body) = zip.xml(&name)? else { return Ok(HashMap::new()) };
    let doc = parse(&name, &body)?;
    let one = |r: N<'_, '_>| {
        let kind = r.attribute("Type")?.rsplit('/').next()?.to_owned();
        let target = member_from(folder, r.attribute("Target")?);
        Some((r.attribute("Id")?.to_owned(), (kind, target.trim_start_matches('/').to_owned())))
    };
    Ok(kids(doc.root_element(), "Relationship").filter_map(one).collect())
}

/// The members of one type, in the order of their names.
fn of_type(rels: &HashMap<String, (String, String)>, kind: &str) -> Vec<String> {
    let mut out: Vec<String> = rels.values().filter(|(k, _)| k == kind).map(|(_, m)| m.clone()).collect();
    out.sort();
    out
}

/// Is this number format one of dates or times?
fn is_date(id: u32, code: Option<&str>) -> bool {
    let Some(code) = code else { return matches!(id, 14..=22 | 27..=36 | 45..=47 | 50..=58) };
    let (mut quoted, mut bracket, mut skip) = (false, false, false);
    for c in code.chars() {
        match c {
            _ if std::mem::take(&mut skip) => {}
            '"' => quoted = !quoted,
            _ if quoted => {}
            '\\' | '_' | '*' => skip = true,
            '[' => bracket = true,
            ']' => bracket = false,
            'y' | 'Y' | 'd' | 'D' | 'h' | 'H' | 'm' | 'M' | 's' if !bracket => return true,
            _ => {}
        }
    }
    false
}

/// A serial number as `yyyy-mm-dd`, with the time when it has one; below 1 only the time.
fn date(serial: f64, from_1904: bool) -> Option<String> {
    if !(0.0..2_958_466.0).contains(&serial) {
        return None;
    }
    let seconds = (serial.fract() * 86_400.0).round() as i64;
    let days = serial.trunc() as i64 + seconds / 86_400;
    let seconds = seconds % 86_400;
    let time = match (seconds / 3600, seconds / 60 % 60, seconds % 60) {
        (h, m, 0) => format!("{h:02}:{m:02}"),
        (h, m, s) => format!("{h:02}:{m:02}:{s:02}"),
    };
    if days == 0 && !from_1904 {
        return Some(time);
    }
    // The serial number of 1970-01-01; before March 1900 Excel is one day off, it counts a 29 February 1900.
    let epoch = if from_1904 { 24_107 } else { 25_569 - i64::from(days < 61) };
    // days since 1970-01-01 -> civil date (H. Hinnant, public domain)
    let z = days - epoch + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    let y = yoe + era * 400 + i64::from(m <= 2);
    let day = format!("{y:04}-{m:02}-{d:02}");
    Some(if seconds == 0 { day } else { format!("{day} {time}") })
}

/// What a cell style says: (a date format, struck out).
fn styles(zip: &mut Zip) -> Result<Vec<(bool, bool)>, String> {
    const PART: &str = "xl/styles.xml";
    let Some(body) = zip.xml(PART)? else { return Ok(vec![]) };
    let doc = parse(PART, &body)?;
    let root = doc.root_element();
    let int = |n: N<'_, '_>, key: &str| n.attribute(key).and_then(|v| v.parse::<u32>().ok()).unwrap_or(0);
    let formats: HashMap<u32, &str> = kids(root, "numFmts")
        .flat_map(|l| kids(l, "numFmt"))
        .map(|f| (int(f, "numFmtId"), f.attribute("formatCode").unwrap_or_default()))
        .collect();
    let fonts: Vec<bool> = kids(root, "fonts").flat_map(|l| kids(l, "font")).map(struck).collect();
    let one = |x: N<'_, '_>| {
        let id = int(x, "numFmtId");
        let font = fonts.get(usize::try_from(int(x, "fontId")).unwrap_or(usize::MAX)).copied().unwrap_or(false);
        (is_date(id, formats.get(&id).copied()), font)
    };
    Ok(kids(root, "cellXfs").flat_map(|l| kids(l, "xf")).map(one).collect())
}

/// `BC12` -> (55, 12), both from 1.
fn place(cell: &str) -> (usize, usize) {
    let at = cell.find(|c: char| c.is_ascii_digit()).unwrap_or(cell.len());
    let (letters, digits) = cell.split_at(at);
    let col = letters.bytes().fold(0usize, |n, b| {
        n.saturating_mul(26).saturating_add(usize::from(b.to_ascii_uppercase().saturating_sub(b'A')) + 1)
    });
    (col, digits.parse().unwrap_or(0))
}

fn column(mut n: usize) -> String {
    let mut out = Vec::new();
    while n > 0 {
        n -= 1;
        out.push(char::from(b'A' + u8::try_from(n % 26).unwrap_or(0)));
        n /= 26;
    }
    out.iter().rev().collect()
}

struct Book {
    strings: Vec<(String, String)>,
    styles: Vec<(bool, bool)>,
    from_1904: bool,
}

/// The cells of a sheet as items, and its blocks of rows as tables.
fn cells(root: N<'_, '_>, sheet: &str, book: &Book, items: &mut Vec<Item>, tables: &mut Vec<Grid>) {
    let mut hidden_cols: Vec<(usize, usize)> = Vec::new();
    for c in kids(root, "cols").flat_map(|l| kids(l, "col")).filter(|c| on(*c, "hidden")) {
        let int = |k: &str| c.attribute(k).and_then(|v| v.parse().ok()).unwrap_or(0);
        hidden_cols.push((int("min"), int("max")));
    }
    let mut shared: HashMap<&str, String> = HashMap::new();
    let mut last_row = 0;
    for row in kids(root, "sheetData").flat_map(|d| kids(d, "row")) {
        let number = row.attribute("r").and_then(|r| r.parse().ok()).unwrap_or(last_row + 1);
        let mut line: Vec<String> = Vec::new();
        let mut last_col = 0;
        for c in kids(row, "c") {
            let (col, _) = c.attribute("r").map_or((last_col + 1, number), place);
            last_col = col;
            let cell = format!("{}{number}", column(col));
            let raw = kids(c, "v").next().map(|v| own_text(&v)).unwrap_or_default();
            let style = c.attribute("s").and_then(|s| s.parse::<usize>().ok()).and_then(|s| book.styles.get(s));
            let (is_date, font_struck) = style.copied().unwrap_or((false, false));
            let (value, part) = match c.attribute("t") {
                Some("s") => raw.trim().parse::<usize>().ok().and_then(|i| book.strings.get(i)).cloned().unwrap_or_default(),
                Some("inlineStr") => kids(c, "is").next().map(rich).unwrap_or_default(),
                Some("b") => (if raw == "1" { "TRUE" } else { "FALSE" }.to_owned(), String::new()),
                None | Some("n") if is_date => {
                    let shown = raw.trim().parse::<f64>().ok().and_then(|n| date(n, book.from_1904));
                    (shown.unwrap_or_else(|| raw.to_owned()), String::new())
                }
                _ => (raw.to_owned(), String::new()),
            };
            let mut marks: Vec<String> = Vec::new();
            if is_date && value.contains(['-', ':']) && value != raw {
                marks.push(DATE_CELL.to_owned());
            }
            if let Some(f) = kids(c, "f").next() {
                let own = own_text(&f);
                let id = f.attribute("si").filter(|_| f.attribute("t") == Some("shared"));
                match (own.is_empty(), id) {
                    (false, id) => {
                        if let Some(id) = id {
                            shared.insert(id, cell.clone());
                        }
                        marks.push(format!("={own}"));
                    }
                    (true, Some(id)) => {
                        marks.push(format!("formula as in {}", shared.get(id).map_or("another cell", String::as_str)));
                    }
                    _ => {}
                }
            }
            let value = text::strip(&value).to_owned();
            if font_struck && !value.is_empty() || !part.is_empty() && text::strip(&part) == value {
                marks.push("strikethrough".to_owned());
            } else if !part.is_empty() {
                marks.push(format!("strikethrough: {}", text::strip(&part)));
            }
            if on(row, "hidden") {
                marks.push("hidden row".to_owned());
            }
            if hidden_cols.iter().any(|(a, b)| (*a..=*b).contains(&col)) {
                marks.push("hidden column".to_owned());
            }
            if value.is_empty() {
                if !marks.iter().any(|m| m.starts_with('=')) {
                    continue;
                }
                marks.push("no stored result".to_owned());
            }
            // Excel stops at column XFD
            if (1..=16_384).contains(&col) {
                line.resize(line.len().max(col), String::new());
                if let Some(slot) = line.get_mut(col - 1) {
                    slot.clone_from(&value);
                }
            }
            items.push(Item { text: value, loc: format!("{sheet}!{cell}"), table: true, mark: marks.join("; "), ..Item::default() });
        }
        if line.is_empty() {
            continue;
        }
        let grid_row = Row { loc: format!("{sheet} row {number}"), cells: line };
        match tables.last_mut() {
            Some(t) if last_row > 0 && number == last_row + 1 => t.push(grid_row),
            _ => tables.push(vec![grid_row]),
        }
        last_row = number;
    }
}

/// Text of the shapes of a drawing part; the place is the cell under the top left corner.
fn shapes(root: N<'_, '_>, sheet: &str, items: &mut Vec<Item>) {
    for anchor in root.children().filter(|n| n.is_element()) {
        let from = kids(anchor, "from").next();
        let int = |name: &'static str| {
            from.and_then(|f| kids(f, name).next()).and_then(|n| own_text(&n).trim().parse::<usize>().ok())
        };
        let near = int("col").zip(int("row")).map(|(c, r)| format!("{}{}", column(c + 1), r + 1)).unwrap_or_default();
        // a drawing for a newer Excel holds its shapes twice: the choice and its fallback
        let inside_fallback = |n: N<'_, '_>| n.ancestors().any(|a| a.tag_name().name() == "Fallback");
        for shape in below(anchor, "sp").filter(|s| !inside_fallback(*s)) {
            let paragraphs = below(shape, "p").map(|p| below(p, "t").map(|t| own_text(&t)).collect::<String>());
            let body = paragraphs.filter(|p| !text::strip(p).is_empty()).collect::<Vec<_>>().join("\n");
            if body.is_empty() {
                continue;
            }
            let name = below(shape, "cNvPr").next().and_then(|n| n.attribute("name")).unwrap_or("?");
            let all: Vec<_> = below(shape, "r").collect();
            let cut = |r: &N<'_, '_>| {
                kids(*r, "rPr").any(|p| matches!(p.attribute("strike"), Some("sngStrike" | "dblStrike")))
            };
            let mark = if !all.is_empty() && all.iter().all(cut) { "strikethrough" } else { "" };
            items.push(Item { text: body, loc: format!("{sheet}!{near} shape {name}"), mark: mark.to_owned(), ..Item::default() });
        }
    }
}

pub(super) fn xlsx(path: &str) -> Result<(Vec<Item>, Extra), String> {
    const BOOK: &str = "xl/workbook.xml";
    let mut zip = Zip::open(path)?;
    let Some(body) = zip.xml(BOOK)? else { return Err(format!("{path}: no {BOOK}")) };
    let doc = parse(BOOK, &body)?;
    let root = doc.root_element();
    let rels = relations(&mut zip, BOOK)?;
    let mut strings = Vec::new();
    if let Some(name) = of_type(&rels, "sharedStrings").first()
        && let Some(body) = zip.xml(name)?
    {
        strings = kids(parse(name, &body)?.root_element(), "si").map(rich).collect();
    }
    let from_1904 = kids(root, "workbookPr").any(|p| on(p, "date1904"));
    let book = Book { strings, styles: styles(&mut zip)?, from_1904 };
    let mut items = Vec::new();
    let mut extra = Extra { deck: true, ..Extra::default() };
    let mut noted: HashSet<String> = HashSet::new();
    for sheet in kids(root, "sheets").flat_map(|l| kids(l, "sheet")) {
        let title = sheet.attribute("name").unwrap_or("?");
        let hidden = matches!(sheet.attribute("state"), Some("hidden" | "veryHidden"));
        extra.hidden_sheets += usize::from(hidden);
        let mark = if hidden { "hidden sheet" } else { "" }.to_owned();
        items.push(Item { heading: true, level: 1, text: title.to_owned(), loc: format!("sheet {title}"), mark, ..Item::default() });
        let id = sheet.attributes().find(|a| a.name() == "id" && a.namespace().is_some()).map_or("", |a| a.value());
        let Some((_, part)) = rels.get(id) else { continue };
        let Some(body) = zip.xml(part)? else { continue };
        cells(parse(part, &body)?.root_element(), title, &book, &mut items, &mut extra.tables);
        let parts = relations(&mut zip, part)?;
        for name in of_type(&parts, "comments") {
            let Some(body) = zip.xml(&name)? else { continue };
            for c in below(parse(&name, &body)?.root_element(), "comment") {
                let said = kids(c, "text").next().map(|t| rich(t).0).unwrap_or_default();
                let at = c.attribute("ref").unwrap_or("?");
                if text::strip(&said).is_empty() || !noted.insert(format!("{title}!{at}")) {
                    continue;
                }
                extra.comments += 1;
                items.push(Item { text: text::strip(&said).to_owned(), loc: format!("{title}!{at} comment"), ..Item::default() });
            }
        }
        for name in of_type(&parts, "drawing") {
            if let Some(body) = zip.xml(&name)? {
                shapes(parse(&name, &body)?.root_element(), title, &mut items);
            }
        }
    }
    core_meta(&mut zip, &mut extra)?;
    Ok((items, extra))
}

#[cfg(test)]
mod tests {
    use super::super::{Hints, checks, text_line};
    use super::*;
    use qlib::zipx::{Member, write};

    #[test]
    fn dates_and_places() {
        assert_eq!(date(46_378.0, false).as_deref(), Some("2026-12-22"));
        assert_eq!(date(46_378.5, false).as_deref(), Some("2026-12-22 12:00"));
        assert_eq!(date(1.0, false).as_deref(), Some("1900-01-01"));
        assert_eq!(date(61.0, false).as_deref(), Some("1900-03-01"));
        assert_eq!(date(0.25, false).as_deref(), Some("06:00"));
        assert_eq!(date(44_916.0, true).as_deref(), Some("2026-12-22"));
        assert_eq!(date(-1.0, false), None);
        assert!(is_date(14, None) && !is_date(4, None));
        assert!(is_date(170, Some("yyyy/m/d")) && !is_date(171, Some("#,##0\"days\"")) && !is_date(172, Some("[Red]0.00")));
        assert_eq!((place("BC12"), column(55), column(26)), ((55, 12), "BC".to_owned(), "Z".to_owned()));
    }

    const NS: &str = r#"xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships""#;

    /// The rows are `(id, last word of the type, target)`.
    fn rels(rows: &[(&str, &str, &str)]) -> String {
        let one = |(id, kind, target): &(&str, &str, &str)| {
            format!(r#"<Relationship Id="{id}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/{kind}" Target="{target}"/>"#)
        };
        let all: String = rows.iter().map(one).collect();
        format!(r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{all}</Relationships>"#)
    }

    #[test]
    fn the_six_kinds_of_content() {
        let parts = [
            ("xl/workbook.xml", format!(
                r#"<workbook {NS}><sheets><sheet name="計画" sheetId="1" r:id="rId1"/><sheet name="old" sheetId="2" state="hidden" r:id="rId2"/></sheets></workbook>"#
            )),
            ("xl/_rels/workbook.xml.rels", rels(&[
                ("rId1", "worksheet", "worksheets/sheet1.xml"),
                ("rId2", "worksheet", "/xl/worksheets/sheet2.xml"),
                ("rId3", "sharedStrings", "sharedStrings.xml"),
            ])),
            ("xl/sharedStrings.xml", format!(
                r#"<sst {NS}><si><t>工程</t><rPh sb="0" eb="2"><t>コウテイ</t></rPh></si><si><r><t>keep </t></r><r><rPr><strike/></rPr><t>gone</t></r></si><si><t>Total</t></si></sst>"#
            )),
            ("xl/styles.xml", format!(
                r#"<styleSheet {NS}><fonts><font/><font><strike/></font></fonts><cellXfs><xf numFmtId="0" fontId="0"/><xf numFmtId="14" fontId="0"/><xf numFmtId="0" fontId="1"/></cellXfs></styleSheet>"#
            )),
            ("xl/worksheets/sheet1.xml", format!(
                r#"<worksheet {NS}><cols><col min="4" max="4" hidden="1"/></cols><sheetData>
<row r="1"><c r="A1" t="s"><v>0</v></c><c r="B1" t="s"><v>1</v></c><c r="C1" s="1"><v>46378</v></c></row>
<row r="2"><c r="A2" t="inlineStr"><is><t>a</t></is></c><c r="B2"><v>40</v></c><c r="D2" t="b"><v>1</v></c></row>
<row r="3" hidden="1"><c r="A3" s="2" t="inlineStr"><is><t>b</t></is></c><c r="B3"><f t="shared" si="0" ref="B3:B4">5*9</f><v>45</v></c></row>
<row r="4"><c r="A4" t="s"><v>2</v></c><c r="B4"><f t="shared" si="0"/><v>90</v></c></row></sheetData></worksheet>"#
            )),
            ("xl/worksheets/_rels/sheet1.xml.rels", rels(&[
                ("rId1", "comments", "../comments1.xml"),
                ("rId2", "drawing", "../drawings/drawing1.xml"),
            ])),
            ("xl/comments1.xml", format!(
                r#"<comments {NS}><commentList><comment ref="B2"><text><r><t>why 40?</t></r></text></comment></commentList></comments>"#
            )),
            ("xl/drawings/drawing1.xml",
                r#"<d:wsDr xmlns:d="urn:d" xmlns:a="urn:a"><d:twoCellAnchor><d:from><d:col>1</d:col><d:row>5</d:row></d:from><d:sp><d:nvSpPr><d:cNvPr id="2" name="Box 1"/></d:nvSpPr><d:txBody><a:p><a:r><a:t>in a </a:t></a:r><a:r><a:t>shape</a:t></a:r></a:p></d:txBody></d:sp></d:twoCellAnchor></d:wsDr>"#.to_owned()),
            ("xl/worksheets/sheet2.xml", format!(r#"<worksheet {NS}><sheetData/></worksheet>"#)),
        ];
        let folder = qlib::fs::temp_dir("qreview-xlsx-").unwrap();
        let path = folder.join("a.xlsx");
        let members: Vec<Member> = parts
            .iter()
            .map(|(n, s)| Member { name: (*n).to_owned(), data: s.clone().into_bytes(), deflate: true, mode: None })
            .collect();
        write(&path, &members).unwrap();
        let (items, extra) = xlsx(&path.to_string_lossy()).unwrap();
        std::fs::remove_dir_all(&folder).unwrap();
        let lines: Vec<String> = items.iter().map(text_line).collect();
        assert_eq!(lines, [
            "[sheet 計画] # 計画",
            "[計画!A1] 工程",
            "[計画!B1] keep gone {strikethrough: gone}",
            "[計画!C1] 2026-12-22 {date cell}",
            "[計画!A2] a",
            "[計画!B2] 40",
            "[計画!D2] TRUE {hidden column}",
            "[計画!A3] b {strikethrough; hidden row}",
            "[計画!B3] 45 {=5*9; hidden row}",
            "[計画!A4] Total",
            "[計画!B4] 90 {formula as in B3}",
            "[計画!B2 comment] why 40?",
            "[計画!B6 shape Box 1] in a shape",
            "[sheet old] # old {hidden sheet}",
        ]);
        assert_eq!((extra.hidden_sheets, extra.comments), (1, 1));
        let mut hints = Hints::default();
        checks::totals(&extra.tables, &mut hints).unwrap();
        assert_eq!(hints.0.len(), 1, "40 + 45 is not 90");
        assert_eq!(hints.0[0].loc, "計画 row 4");
    }
}
