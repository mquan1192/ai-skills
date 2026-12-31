//! Port of plugins/q-design/skills/deck/scripts/deck_pdf.py.
//!
//! Measures every slide of a 16:9 HTML deck in a browser already installed (rule D20) and looks at it as a viewer does
//! (rules D24-D27, `data/deck-look.js`), prints the deck to PDF and checks the PDF. Exit code: 0 = PDF written (or dry run) and no FAIL, 1 = at least one FAIL or printing failed,
//! 2 = usage error, 3 = no browser found or it renders nothing here, 4 = network load or code (D04): nothing written.

use crate::deck_check::{self, Finding, MAX_CHARS, fails, ordered};
use crate::html_to_pdf::{
    HEAD, TempDir, base_tag, basename, before_body_end, convert, dump_dom, find_browser, insert_after, local_html,
    pdf_path, prepare, probe_result, py_path, why_no_start,
};
use crate::report_check::{arg_error, is_match, read_html};
use qlib::args::{self, Opt, Pos, Spec};
use qlib::err::QErr;
use qlib::pyjson::{self, Value};
use qlib::re::StaticRe;
use qlib::{fs, obj, out, re_static, text};
use std::path::Path;

const WIDTH: i64 = 1280;
const HEIGHT: i64 = 720;
const TOLERANCE: i64 = 1;
/// Rule of the skill: no text below 15 px. The probe counts from 14.5, since a chart scales to 14.8.
const MIN_PX: i64 = 15;
/// Below this size and this contrast nobody in the room reads the text.
const FAIL_PX: f64 = 10.0;
const FAIL_CONTRAST: f64 = 3.0;
/// The part of a slide that text and figures cover. One line of body text is about 0.02.
const MIN_FILL: f64 = 0.01;
const PROBE: &str = concat!(
    "<script>(function(){",
    include_str!("data/deck-look.js"),
    r#"function name(e){var n=e.tagName.toLowerCase();if(e.id){n+='#'+e.id;}"#,
    r#"else if(typeof e.className==='string'&&e.className.trim()){n+='.'+e.className.trim().split(/\s+/)[0];}"#,
    r#"return n;}function run(){var out=[],s=document.querySelectorAll('section.slide');for(var i=0;i<s.length;"#,
    r#"i++){var r=s[i].getBoundingClientRect(),o=[],dy=s[i].scrollHeight-s[i].clientHeight,dx=s[i].scrollWidth-s"#,
    r#"[i].clientWidth,all=s[i].getElementsByTagName('*');for(var k=0;k<all.length&&o.length<3;k++){"#,
    r#"if(all[k].closest('.notes')){continue;}var b=all[k].getBoundingClientRect();"#,
    r#"if(b.width===0&&b.height===0){continue;}"#,
    r#"if(b.right>r.right+1||b.bottom>r.bottom+1||b.left<r.left-1||b.top<r.top-1){o.push(name(all[k]));}}"#,
    // the browser says what lies at a point only inside its window
    r#"s[i].scrollIntoView({behavior:'instant',block:'start'});var l=null,bad='';try{l=look(s[i]);}catch(x){bad=String(x);}"#,
    r#"out.push({w:Math.round(r.width),h:Math.round(r.height),dx:dx,dy:dy,off:o,kind:s[i].dataset.kind||'',look:l,bad:bad});}"#,
    r#"document.documentElement.setAttribute('data-deck',JSON.stringify(out));}"#,
    r#"window.addEventListener('load',function(){setTimeout(run,300);});})();</script>"#,
);
const PROBE_PAGE: &str = concat!(
    r#"<!doctype html><html lang="en"><head><meta charset="utf-8"><title>probe</title><style>@page{"#,
    r#"size:1280px 720px;margin:0}"#,
    r#"</style></head><body><section class="slide"><h2>probe</h2></section></body></html>"#,
);

re_static!(pub(crate) URL, r"^[A-Za-z][A-Za-z0-9+.-]+://");

/// Every pattern of this module, for the `force_all` test (R-3).
pub fn statics() -> Vec<&'static StaticRe> {
    vec![&URL]
}

/// The probe result, one object `{w, h, dx, dy, off, kind, look, bad}` per slide; `None` when the page did not render here.
fn measure(browser: &str, source: &Path, page: &str, timeout: i64) -> Result<Option<Vec<Value>>, QErr> {
    let head = base_tag(source, page);
    let page = insert_after(&HEAD, page, &head).unwrap_or_else(|| format!("{head}{page}"));
    let page = before_body_end(&page, PROBE);
    let dom = dump_dom(browser, &page, (WIDTH, HEIGHT), &["--force-device-scale-factor=1"], timeout)?;
    Ok(match dom.and_then(|d| probe_result(&d, "data-deck")) {
        Some(Value::Array(slides)) => Some(slides),
        _ => None,
    })
}

/// `int(data.get(key, 0))`.
pub(crate) fn int(data: &Value, key: &str) -> i64 {
    data.get(key).and_then(|v| v.as_i64().or_else(|| v.as_f64().map(qlib::num::trunc))).unwrap_or(0)
}

/// The texts of a list value.
pub(crate) fn strings(data: &Value, key: &str) -> Vec<String> {
    let text = |v: &Value| v.as_str().map_or_else(|| pyjson::repr(v), str::to_owned);
    data.get(key).and_then(Value::as_array).map(|a| a.iter().map(text).collect()).unwrap_or_default()
}

fn overflow_findings(name: &str, slides: &[Value], found: &mut Vec<Finding>) {
    for (i, s) in slides.iter().enumerate() {
        let place = format!("{name} slide {}", i + 1);
        let (w, h, dx, dy) = (int(s, "w"), int(s, "h"), int(s, "dx"), int(s, "dy"));
        if (w - WIDTH).abs() > TOLERANCE || (h - HEIGHT).abs() > TOLERANCE {
            let m = format!("slide box is {w} x {h} px, not {WIDTH} x {HEIGHT}");
            let fix = "keep the template's .slide size (1280 x 720 px)";
            found.push(Finding::new(true, "D20", &place, m, fix));
        }
        let mut parts = Vec::new();
        if dy > TOLERANCE {
            parts.push(format!("{dy} px too tall"));
        }
        if dx > TOLERANCE {
            parts.push(format!("{dx} px too wide"));
        }
        let off = strings(s, "off");
        if !off.is_empty() {
            parts.push(format!("outside the slide: {}", off.join(", ")));
        }
        if !parts.is_empty() {
            let m = format!("content does not fit the slide ({})", parts.join("; "));
            let fix = "cut words, split the slide or use a roomier layout; do not shrink text below 15 px";
            found.push(Finding::new(true, "D20", &place, m, fix));
        }
    }
}

/// The findings of `data/deck-look.js`. FAIL only for what no viewer can read; the rest is a CHECK.
fn look_findings(name: &str, slides: &[Value], found: &mut Vec<Finding>) {
    for (i, s) in slides.iter().enumerate() {
        let place = format!("{name} slide {}", i + 1);
        let mut add = |fail, rule, m: String, fix| found.push(Finding::new(fail, rule, &place, m, fix));
        let Some(l) = s.get("look").filter(|l| l.is_object()) else {
            if let Some(why) = s.get("bad").and_then(Value::as_str) {
                add(false, "D24", format!("text size, contrast and overlap were not measured ({why})"), "look at the slide: q design shot");
            }
            continue;
        };
        let num = |v: &Value, k: &str| v.get(k).and_then(Value::as_f64).unwrap_or(0.0);
        let word = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
        let list = |k: &str| l.get(k).and_then(Value::as_array).cloned().unwrap_or_default();
        let count = |k: usize| l.get("counts").and_then(|c| c.get(k)).and_then(Value::as_i64).unwrap_or(0);
        let more = |k: usize, shown: usize| match count(k) - i64::try_from(shown).unwrap_or(0) {
            n if n > 0 => format!("; {n} more"),
            _ => String::new(),
        };
        let (tiny, px) = (int(l, "tiny"), num(l, "px"));
        if tiny > 0 {
            let m = format!("{tiny} text(s) smaller than {MIN_PX} px as shown, the smallest {px:.1} px (\"{}\")", word(l, "tinyText"));
            let fix = "a figure shrinks with its drawing: fewer boxes, direction TB, a chart in the default size, or two slides";
            add(px < FAIL_PX, "D24", m, fix);
        }
        let low = list("contrast");
        if let Some(worst) = low.first() {
            let items: Vec<String> =
                low.iter().map(|c| format!("\"{}\" {:.2}:1 (needs {}:1)", word(c, "t"), num(c, "r"), num(c, "need"))).collect();
            let m = format!("low contrast: {}{}", items.join(", "), more(0, low.len()));
            add(num(worst, "r") < FAIL_CONTRAST, "D25", m, "make the text darker or its background lighter");
        }
        let covered = list("cover");
        if let Some(worst) = covered.first() {
            let items: Vec<String> = covered.iter().map(|c| format!("\"{}\" under {}", word(c, "t"), word(c, "by"))).collect();
            let m = format!("a block lies over text: {}{}", items.join(", "), more(1, covered.len()));
            add(num(worst, "part") >= 0.5, "D26", m, "move the block, or give both a place in the layout");
        }
        let texts = list("over");
        if !texts.is_empty() {
            let items: Vec<String> = texts.iter().map(|c| format!("\"{}\" and \"{}\"", word(c, "a"), word(c, "b"))).collect();
            let m = format!("text over text: {}{}", items.join(", "), more(2, texts.len()));
            add(false, "D26", m, "shorten the words, make the figure again, or give both a place in the layout");
        }
        let kind = word(s, "kind");
        if num(l, "fill") < MIN_FILL && !deck_check::FRAME_KINDS.contains(&kind.as_str()) {
            let m = "next to nothing below the title".to_owned();
            add(false, "D27", m, "merge it with a neighbour, add the evidence, or mark it data-kind=\"section\"");
        }
    }
}

/// True when the browser really prints a PDF here (some headless setups exit 0 and write nothing).
fn browser_prints(browser: &str, timeout: i64) -> Result<bool, QErr> {
    let folder = TempDir::new("deck-pdf-probe-")?;
    let page = folder.file("probe.html");
    fs::write_text_native(&page, PROBE_PAGE)?;
    Ok(convert(browser, &page, &folder.file("probe.pdf"), timeout, None)?.is_ok())
}

fn emit(json: bool, html: &str, headline: &str, findings: &[Finding], extra: Value) {
    let all = if json {
        let word = if fails(findings) > 0 { "FAIL" } else { "OK" };
        let list: Vec<Value> = findings.iter().map(Finding::json).collect();
        let mut v = obj! {"result" => word, "headline" => headline, "findings" => list};
        if let (Some(m), Value::Object(extra)) = (v.as_object_mut(), extra) {
            m.extend(extra);
        }
        pyjson::dumps(&v, pyjson::Opts::utf8())
    } else {
        let mut lines = vec![headline.to_owned()];
        lines.extend(ordered(findings).into_iter().take(38).map(Finding::line));
        if findings.len() > 38 {
            let more = findings.len() - 38;
            lines.push(format!("{more} more finding(s); next: q design deck-check {html} --out <file>"));
        }
        lines.join("\n")
    };
    out::line(text::slice(&all, 0, isize::try_from(MAX_CHARS).ok()));
}

const USAGE: &str = "q design deck-pdf [-h] [--out OUT] [--force] [--dry-run] [--browser BROWSER] [--timeout TIMEOUT] \
                     [--json] DECK.html";
const SPEC: Spec = Spec::new(
    "q design deck-pdf",
    &[
        Opt::value("out").help("PDF path (default: same name, .pdf)"),
        Opt::flag("force").help("overwrite an existing PDF"),
        Opt::flag("dry-run").help("run the checks and the overflow measure only; write nothing"),
        Opt::value("browser").help("Edge, Chrome or Chromium executable (default: search)"),
        Opt::value("timeout").int().help("seconds before giving up (default 120)"),
        Opt::flag("json").help("machine-readable result, same exit code"),
    ],
    &[Pos::one("DECK.html")],
)
.on_error(|m| arg_error(USAGE, m));

/// `q design deck-pdf …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = args::parse(&SPEC, argv)? else {
        return Ok(0);
    };
    let say = |code: i32, m: &str| {
        out::line(&format!("deck_pdf: {m}"));
        Ok(code)
    };
    let (arg, timeout, json) = (a.pos("DECK.html").unwrap_or(""), a.int("timeout").unwrap_or(120), a.flag("json"));
    let path = py_path(arg);
    let Some(source) = local_html(&path).filter(|_| !is_match(&URL, arg)) else {
        return say(2, &format!("input must be an existing local .html file (URLs are refused): {arg}"));
    };
    let pdf = match pdf_path(source, a.value("out"), a.flag("force") || a.flag("dry-run")) {
        Ok(pdf) => pdf,
        Err(m) => return say(2, &m),
    };
    let Some(page) = read_html(source)? else {
        return say(2, &format!("{path} is not UTF-8 text; save it as UTF-8"));
    };
    let (name, mut found) = (basename(&path), Vec::new());
    let slides = match deck_check::check_html(name, &page, 0.0, false, &mut found) {
        Ok(n) => n,
        Err(e) => return say(2, &e.msg),
    };
    if found.iter().any(|f| f.rule == "D04") {
        found.retain(|f| f.rule == "D04");
        let head = "deck_pdf: STOPPED - the deck loads from the network or holds code; nothing was written";
        emit(json, arg, head, &found, obj! {});
        return Ok(4);
    }
    let browser = match find_browser(a.value("browser")) {
        Ok(browser) => browser,
        Err(why) => {
            return say(3, &format!("{why} Nothing was written; hand over the HTML and say the PDF was not made."));
        }
    };
    let (program, d20) = (basename(&browser), |fail, m, fix| Finding::new(fail, "D20", name, m, fix));
    match measure(&browser, source, &page, timeout)? {
        None if !browser_prints(&browser, timeout)? => {
            if let Some(why) = why_no_start(&browser, timeout)? {
                return say(3, &format!("{browser}: {why}. Nothing was written."));
            }
            let m = "renders or prints nothing headless on this machine (a known setup problem); nothing was written. \
                     Try another browser with --browser PATH, or hand over the HTML.";
            return say(3, &format!("{browser} {m}"));
        }
        None => {
            let fix = "open the HTML in the browser and look for a broken tag; run q design deck-check";
            found.push(d20(true, "the deck did not finish rendering (no probe result)".into(), fix));
        }
        Some(measured) => {
            overflow_findings(name, &measured, &mut found);
            look_findings(name, &measured, &mut found);
            if measured.len() != slides {
                let m = format!("the browser counted {} slide(s), the HTML check {slides}", measured.len());
                found.push(d20(false, m, "look for a <section class=\"slide\"> inside another one"));
            }
        }
    }
    let extra = obj! {"slides" => slides, "browser" => program};
    if a.flag("dry-run") {
        let n = fails(&found);
        let word = if n > 0 { "FAIL" } else { "OK" };
        let m = format!(
            "deck_pdf: DRY RUN {word} ({n} FAIL) - {slides} slide(s) measured with {program}; nothing written"
        );
        emit(json, arg, &m, &found, extra);
        return Ok(i32::from(n > 0));
    }
    let full = prepare(&pdf)?;
    if let Err(m) = convert(&browser, source, &full, timeout, None)? {
        if !browser_prints(&browser, timeout)? {
            let hint = "nothing was written. Try another browser with --browser PATH, or hand over the HTML.";
            return say(3, &format!("{browser} prints nothing headless on this machine ({m}); {hint}"));
        }
        let fix = "run again with a longer --timeout, or split the deck";
        found.push(d20(true, format!("printing failed: {m}"), fix));
        emit(json, arg, "deck_pdf: FAILED - no PDF written", &found, extra);
        return Ok(1);
    }
    deck_check::check_pdf(&pdf, i64::try_from(slides).unwrap_or(0), &mut found)?;
    let (n, bytes) = (fails(&found), std::fs::metadata(&full)?.len());
    let word = if n > 0 { "FAIL" } else { "OK" };
    let m = format!(
        "deck_pdf: {word} - wrote {pdf} ({bytes} bytes, {slides} slide(s)) with {program}; {n} FAIL, {} CHECK",
        found.len() - n
    );
    let extra = obj! {"slides" => slides, "browser" => program, "pdf" => pdf};
    emit(json, arg, &m, &found, extra);
    Ok(i32::from(n > 0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overflow_lines() -> Result<(), QErr> {
        assert_eq!(qlib::re::force_all(&statics()), Vec::<String>::new());
        let Value::Array(slides) = pyjson::loads(
            r#"[{"w":1280,"h":721,"dx":0,"dy":1,"off":[]},{"w":1280,"h":1000,"dx":3,"dy":2,"off":["p.a","li"]}]"#,
        )?
        else {
            return Err(QErr::failed("not a list"));
        };
        let mut found = Vec::new();
        overflow_findings("d.html", &slides, &mut found);
        let got: Vec<_> = found.iter().map(|f| f.message.as_str()).collect();
        let fit = "content does not fit the slide (2 px too tall; 3 px too wide; outside the slide: p.a, li)";
        assert_eq!(got, ["slide box is 1280 x 1000 px, not 1280 x 720", fit]);
        Ok(())
    }

    const TEMPLATE: &str = include_str!("../../../../plugins/q-design/skills/deck/templates/deck.html");

    /// `FAIL|CHECK rule slide` of rules D24-D27 for a deck in this machine's browser; `None` = no browser that renders.
    fn looked(page: &str) -> Result<Option<Vec<String>>, QErr> {
        let Ok(browser) = find_browser(None) else { return Ok(None) };
        let Some(slides) = measure(&browser, Path::new("d.html"), page, 60)? else { return Ok(None) };
        assert!(slides.iter().all(|s| s.get("look").is_some_and(Value::is_object)), "{slides:?}");
        let mut found = Vec::new();
        overflow_findings("d", &slides, &mut found);
        look_findings("d", &slides, &mut found);
        let word = |f: &Finding| format!("{} {} {}", if f.fail { "FAIL" } else { "CHECK" }, f.rule, f.place);
        Ok(Some(found.iter().map(|f| if f.rule == "D20" { f.line() } else { word(f) }).collect()))
    }

    fn deck(slides: &[&str]) -> String {
        let head = TEMPLATE.split("<body>").next().unwrap_or("");
        let slides: String = slides.iter().map(|s| format!("<section class=\"slide\" data-kind=\"content\"><h2>Lỗi giảm</h2>{s}</section>\n")).collect();
        format!("{head}<body>{slides}</body></html>")
    }

    #[test]
    fn a_good_deck_stays_clean() -> Result<(), QErr> {
        let vi = [("First finding", "88 % lỗi đến từ nhập tay"), ("One line of evidence with its source.", "327 trên 371 lỗi, từ tháng 7.")];
        let ja = [("First finding", "入力ミスが全体の八割を占める"), ("One line of evidence with its source.", "七月から十二月までの三百件。"),
            ("The numbers that carry the message", "数字で見る効果"), ("hours per order", "時間／件")];
        for (lang, words) in [("en", &[][..]), ("vi", &vi[..]), ("ja", &ja[..])] {
            let mut page = TEMPLATE.replacen("lang=\"en\"", &format!("lang=\"{lang}\""), 1);
            for (a, b) in words {
                page = page.replace(a, b);
            }
            let Some(found) = looked(&page)? else { return Ok(()) };
            assert_eq!(found, Vec::<String>::new(), "{lang}");
        }
        // words on a picture and behind an ornament for the eye only, a table, a power, a figure in its own size
        let page = deck(&[
            "<p style=\"background:linear-gradient(#000,#fff);color:#777;padding:9px\">Chữ trên nền chuyển màu, không đo được</p><p>một hai</p>",
            "<div style=\"position:relative\"><span aria-hidden=\"true\" style=\"position:absolute;font-size:90px;color:#eee\">01</span><p style=\"position:relative\">Nội dung chính của trang này, đủ dài để không trống</p></div>",
            "<table><tr><th>Kho</th><th class=\"num\">m<sup>2</sup></th></tr><tr><td>Kho A</td><td class=\"num\">1.250</td></tr></table>",
            "<figure><svg viewBox=\"0 0 400 100\" style=\"width:800px\"><rect width=\"400\" height=\"100\" fill=\"#1f3a4d\"/><text x=\"9\" y=\"40\" font-size=\"12\" fill=\"#fff\">在庫</text></svg></figure>",
            // a veil, a highlighter behind the words, a card whose text stands above its own ::before, a zoom that keeps 15 px
            "<style>.v{position:relative}.v::before{content:'';position:absolute;inset:0;background:#fff}.v p{position:relative}.m::after{content:'';position:absolute;inset:0;background:#fe0;z-index:-1}.u::after{content:'';position:absolute;left:0;bottom:0;width:100%;height:3px;background:#c00}</style><div style=\"position:absolute;inset:0;pointer-events:none;background:linear-gradient(#0000,#0003)\"></div><div class=\"v\"><p>Thẻ có nền riêng</p></div><p class=\"m\" style=\"position:relative;z-index:0\">Chữ được tô nền phía sau</p><p class=\"u\" style=\"position:relative\">Chữ gạch chân bằng một vạch</p><p style=\"zoom:.8\">二十二ピクセルの文字</p>",
        ]);
        assert_eq!(looked(&page)?.unwrap_or_default(), Vec::<String>::new());
        Ok(())
    }

    /// A table with these attributes for the row, its parts or the table; the colours are dark blue under white or dark text.
    fn table(before: &str, row: &str) -> String {
        format!("<table {before}<tr {row}><td>Phương án</td><td>20.000.000</td></tr></table>")
    }

    #[test]
    fn a_colour_behind_the_cells_counts() -> Result<(), QErr> {
        let (white, dark) = ("background:#1f3a4d;color:#fff", "background:#1f3a4d;color:#222");
        let filler = "<p>Một dòng nội dung đủ dài để trang này không bị coi là gần như trống.</p>";
        let both = |colours: &str| {
            let (back, fore) = colours.split_once(';').unwrap_or_default();
            [
                table(">", &format!("style=\"{colours}\"")),
                table(&format!("><tbody style=\"{colours}\">"), ""),
                // a column; a cell over two columns has the colour of the first one
                table(&format!("style=\"{fore}\"><col style=\"{back}\"><col style=\"{back}\">"), ""),
                format!("<table><col style=\"{back}\"><col><tr><td colspan=\"2\" style=\"{fore}\">一二三四</td></tr></table>"),
                // a cell over two rows has the colour of its own row
                format!("<table><tr style=\"{colours}\"><td rowspan=\"2\">一<br>二<br>三</td></tr><tr style=\"background:#888\"></tr></table>"),
                table("style=\"border-collapse:separate;border-spacing:12px\">", &format!("style=\"{colours}\"")),
                format!("<table><tr style=\"{colours}\"><td>{}</td></tr></table>", table(">", "")),
                format!("<div style=\"display:table\"><div style=\"display:table-row;{colours}\"><div style=\"display:table-cell\">一二三四</div></div></div>"),
            ]
            .map(|t| t + filler)
        };
        let clean = [
            // a light row or cell on a dark one, a row that lets the dark table through, a picture on the row
            table(&format!("style=\"{white}\">"), "style=\"background:#eee;color:#222\""),
            format!("<table><tr style=\"{white}\"><td>一</td><td style=\"background:#fff;color:#222\">二</td></tr></table>"),
            table("style=\"background:#000;color:#fff\">", "style=\"background:#ffffff33\""),
            table(">", "style=\"background:linear-gradient(#1f3a4d,#000);color:#fff\""),
            // a table paints nothing behind its caption
            table(&format!("style=\"{white}\"><caption style=\"color:#222\">Bảng 1</caption>"), ""),
            // a band made of a ::before, also a turned one; a shape that <use> draws
            format!("<style>.q{{position:relative;z-index:0;color:#fff}}.q::before{{content:'';position:absolute;inset:0;z-index:-1;background:#1f3a4d}}</style><p class=\"q\">Chữ trắng trên dải tối</p>{filler}"),
            format!("<style>.w{{position:relative;color:#fff}}.w p{{position:relative}}.w::before{{content:'';position:absolute;inset:0;transform:skewX(-9deg);background:#1f3a4d}}</style><div class=\"w\"><p>Chữ trắng trên dải tối</p></div>{filler}"),
            "<figure><svg viewBox=\"0 0 400 100\" style=\"width:800px\"><defs><g id=\"b\"><rect width=\"400\" height=\"100\" fill=\"#1f3a4d\"/></g></defs><use href=\"#b\"/><text x=\"9\" y=\"40\" font-size=\"12\" fill=\"#fff\">在庫</text></svg></figure>".to_owned(),
        ];
        let good: Vec<String> = both(white).into_iter().chain(clean).collect();
        let Some(found) = looked(&deck(&good.iter().map(String::as_str).collect::<Vec<_>>()))? else { return Ok(()) };
        assert_eq!(found, Vec::<String>::new());
        let low = [
            table(&format!("style=\"{white}\">"), "style=\"background:#eee\""),
            table("style=\"color:#fff\">", "style=\"background:#1f3a4d33\""),
            table(&format!("style=\"{white}\"><caption>Bảng 1</caption>"), ""),
            format!("<style>.k{{position:relative;color:#ccc}}.k::after{{content:'';position:absolute;right:0;top:0;width:20px;height:20px;background:#1f3a4d}}</style><p class=\"k\">Chữ quá nhạt trên nền trắng</p>{filler}"),
        ];
        let bad: Vec<String> = both(dark).into_iter().chain(low).collect();
        let found = looked(&deck(&bad.iter().map(String::as_str).collect::<Vec<_>>()))?.unwrap_or_default();
        let want: Vec<String> = (1..=bad.len()).map(|i| format!("FAIL D25 d slide {i}")).collect();
        assert_eq!(found, want);
        Ok(())
    }

    #[test]
    fn what_a_viewer_cannot_read_is_named() -> Result<(), QErr> {
        let filler = "<p>Một dòng nội dung đủ dài để trang này không bị coi là gần như trống.</p>";
        let page = deck(&[
            // 12 px in a drawing shown at half its size; the CSS holds no small size
            "<figure><svg viewBox=\"0 0 2240 400\"><text x=\"9\" y=\"40\" font-size=\"12\">nhãn</text></svg></figure>",
            "<figure><svg viewBox=\"0 0 1120 400\"><text x=\"9\" y=\"40\" font-size=\"12\">nhãn</text></svg></figure>",
            "<p style=\"color:#ccc\">Chữ quá nhạt trên nền trắng, không ai trong phòng đọc được</p>",
            "<p style=\"color:#808080;font-size:20px\">Chữ hơi nhạt trên nền trắng, cần người nhìn lại một lần</p>",
            &format!("{filler}<div style=\"position:absolute;left:60px;top:100px;width:900px;height:90px;background:#c56f1a\"></div>"),
            "<figure><svg viewBox=\"0 0 1120 400\"><text x=\"9\" y=\"40\" font-size=\"20\">Sai số liệu</text><text x=\"60\" y=\"42\" font-size=\"20\">在庫引当</text></svg></figure>",
            "<div class=\"body\"><h3>Một ý</h3></div>",
            &format!("<div style=\"zoom:.4\">{filler}</div>{filler}"),
            "<figure style=\"zoom:.5\"><svg viewBox=\"0 0 1120 400\" style=\"width:1120px\"><text x=\"9\" y=\"40\" font-size=\"24\">nhãn</text></svg></figure>",
            &format!("<div style=\"position:absolute;left:60px;top:100px;width:900px;height:90px;background:#c56f1a;pointer-events:none\"></div>{filler}"),
            &format!("<style>.c::after{{content:'';position:absolute;left:0;top:0;width:900px;height:60px;background:#c56f1a}}</style><div class=\"c\" style=\"position:relative\">{filler}</div>"),
        ]);
        let Some(found) = looked(&page)? else { return Ok(()) };
        let want = [
            "FAIL D24 d slide 1", "CHECK D24 d slide 2", "FAIL D25 d slide 3", "CHECK D25 d slide 4", "FAIL D26 d slide 5",
            "CHECK D26 d slide 6", "CHECK D27 d slide 7",
            "FAIL D24 d slide 8", "CHECK D24 d slide 9", "FAIL D26 d slide 10", "FAIL D26 d slide 11",
        ];
        assert_eq!(found, want);
        Ok(())
    }
}
