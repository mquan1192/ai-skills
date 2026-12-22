//! Port of plugins/q-design/skills/deck/scripts/deck_pdf.py (RS-13).
//!
//! Measures every slide of a 16:9 HTML deck in a browser already installed (rule D20), prints the deck to PDF and
//! checks the PDF. Exit code: 0 = PDF written (or dry run) and no FAIL, 1 = at least one FAIL or printing failed,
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
const PROBE: &str = concat!(
    r#"<script>(function(){function name(e){var n=e.tagName.toLowerCase();if(e.id){n+='#'+e.id;}"#,
    r#"else if(typeof e.className==='string'&&e.className.trim()){n+='.'+e.className.trim().split(/\s+/)[0];}"#,
    r#"return n;}function run(){var out=[],s=document.querySelectorAll('section.slide');for(var i=0;i<s.length;"#,
    r#"i++){var r=s[i].getBoundingClientRect(),o=[],dy=s[i].scrollHeight-s[i].clientHeight,dx=s[i].scrollWidth-s"#,
    r#"[i].clientWidth,all=s[i].getElementsByTagName('*');for(var k=0;k<all.length&&o.length<3;k++){"#,
    r#"if(all[k].closest('.notes')){continue;}var b=all[k].getBoundingClientRect();"#,
    r#"if(b.width===0&&b.height===0){continue;}"#,
    r#"if(b.right>r.right+1||b.bottom>r.bottom+1||b.left<r.left-1||b.top<r.top-1){o.push(name(all[k]));}}"#,
    r#"out.push({w:Math.round(r.width),h:Math.round(r.height),dx:dx,dy:dy,off:o});}"#,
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

/// The probe result, one object `{w, h, dx, dy, off}` per slide; `None` when the page did not render here.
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
}
