//! Port of plugins/q-design/skills/web/scripts/render_check.py (RS-13).
//!
//! Renders one local HTML file at 375 / 768 / 1280 px with a browser already installed (offline) and reports
//! horizontal overflow (R01), script and resource errors (R02) and a render that did not complete (R03).
//! Exit code: 0 = no FAIL, 1 = at least one FAIL, 2 = usage error, 3 = no browser found, or it prints nothing here.

use crate::deck_pdf::{URL, int, strings};
use crate::html_to_pdf::{
    HEAD, base_tag, before_body_end, dump_dom, find_browser, insert_after, local_html, probe_result, py_path,
    why_no_start,
};
use crate::report_check::{is_match, read_html};
use qlib::args::{self, Opt, Pos, Spec};
use qlib::err::QErr;
use qlib::pyjson::Value;
use qlib::re::StaticRe;
use qlib::re::flags::I;
use qlib::{out, re_static, text};
use std::path::Path;

const DEFAULT_WIDTHS: &str = "375,768,1280";
const HEIGHT: i64 = 900;
const TOLERANCE: i64 = 1;
const HEAD_PROBE: &str = concat!(
    r#"<script>window.__rcErr=[];window.addEventListener('error',function(e){var t=e.target;"#,
    r#"if(t&&t!==window&&(t.src||t.href)){window.__rcErr.push('resource failed: '+(t.src||t.href));}else{"#,
    r#"window.__rcErr.push(String(e.message||'error'));}},true);"#,
    r#"window.addEventListener('unhandledrejection',function(e){window.__rcErr.push('unhandled rejection');});"#,
    r#"</script>"#,
);
const TAIL_PROBE: &str = concat!(
    r#"<script>(function(){function run(){var d=document.documentElement,w=window.innerWidth,o=[];"#,
    r#"var all=document.body?document.body.getElementsByTagName('*'):[];for(var i=0;i<all.length&&o.length<3;"#,
    r#"i++){var r=all[i].getBoundingClientRect();if(r.width>0&&r.right>w+1){var n=all[i].tagName.toLowerCase();"#,
    r#"if(all[i].id){n+='#'+all[i].id;}else if(typeof all[i].className==='string'&&all[i].className){"#,
    r#"n+='.'+all[i].className.trim().split(/\s+/)[0];}o.push(n);}}d.setAttribute('data-rc',JSON.stringify({"#,
    r#"iw:w,sw:d.scrollWidth,off:o,err:window.__rcErr||[]}));}window.addEventListener('load',function(){"#,
    r#"setTimeout(run,300);});})();</script>"#,
);
const PROBE_PAGE: &str = "<!doctype html><html><head><title>probe</title></head><body><p>probe</p></body></html>";

re_static!(HTML, r"<html\b[^>]*>", I);
re_static!(DOCTYPE, r"^\s*<!doctype[^>]*>", I);

/// Every pattern of this module, for the `force_all` test (R-3).
pub fn statics() -> Vec<&'static StaticRe> {
    vec![&HTML, &DOCTYPE]
}

/// The page text with the probe scripts and a `<base>` added.
fn inject_probe(source: &Path, page: &str) -> String {
    let head = base_tag(source, page) + HEAD_PROBE;
    let whole = format!("<head>{head}</head>");
    let page = insert_after(&HEAD, page, &head)
        .or_else(|| insert_after(&HTML, page, &whole))
        .or_else(|| insert_after(&DOCTYPE, page, &whole))
        .unwrap_or_else(|| format!("{whole}{page}"));
    before_body_end(&page, TAIL_PROBE)
}

/// The probe result of the page at one width; `None` when the probe did not finish.
fn render(browser: &str, source: &Path, page: &str, width: i64, timeout: i64) -> Result<Option<Value>, QErr> {
    let dom = dump_dom(browser, &inject_probe(source, page), (width, HEIGHT), &[], timeout)?;
    Ok(dom.and_then(|d| probe_result(&d, "data-rc")).filter(Value::is_object))
}

/// `(status, rule, message)` lines for one width from a probe result.
fn judge(width: i64, data: Option<&Value>) -> Vec<(&'static str, &'static str, String)> {
    let Some(data) = data else {
        let m = format!("{width} px: the page did not finish rendering (no probe result)");
        return vec![("FAIL", "R03", m)];
    };
    let mut lines = Vec::new();
    let (iw, sw) = (int(data, "iw"), int(data, "sw"));
    if iw != 0 && (iw - width).abs() > TOLERANCE {
        let m = format!(
            "{width} px: the browser window is {iw} px wide (its own minimum); the overflow test used that width"
        );
        lines.push(("CHECK", "R01", m));
    }
    if sw > iw + TOLERANCE {
        let off = strings(data, "off").join(", ");
        let extra = if off.is_empty() { off } else { format!("; first elements past the edge: {off}") };
        let m = format!("{width} px: horizontal overflow, content {sw} px in a {iw} px window{extra}");
        lines.push(("FAIL", "R01", m));
    } else {
        lines.push(("OK", "R01", format!("{width} px: no horizontal overflow")));
    }
    let errors = strings(data, "err");
    if errors.is_empty() {
        lines.push(("OK", "R02", format!("{width} px: no script or resource errors")));
    } else {
        let first = errors.iter().take(3).map(String::as_str).collect::<Vec<_>>().join("; ");
        let shown = text::slice(&first, 0, Some(300));
        lines.push(("FAIL", "R02", format!("{width} px: {} script or resource error(s): {shown}", errors.len())));
    }
    lines
}

fn is_url(arg: &str) -> bool {
    let low = arg.to_lowercase();
    is_match(&URL, arg) || low.starts_with("data:") || low.starts_with("javascript:")
}

const SPEC: Spec = Spec::new(
    "q design render-check",
    &[
        Opt::value("widths").help("comma-separated widths in px (default 375,768,1280)"),
        Opt::value("browser").help("browser executable (default: search)"),
        Opt::value("timeout").int().help("seconds per width (default 60)"),
    ],
    &[Pos::one("html").help("the local HTML file")],
);

/// `q design render-check …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = args::parse(&SPEC, argv)? else {
        return Ok(0);
    };
    let say = |code: i32, m: &str| {
        out::line(&format!("render_check: {m}"));
        Ok(code)
    };
    let (arg, timeout) = (a.pos("html").unwrap_or(""), a.int("timeout").unwrap_or(60));
    let path = py_path(arg);
    let Some(source) = local_html(&path).filter(|_| !is_url(arg)) else {
        return say(2, &format!("input must be an existing local .html file (URLs are refused): {arg}"));
    };
    let widths = a.value("widths").unwrap_or(DEFAULT_WIDTHS).split(',').filter(|w| !text::strip(w).is_empty());
    let widths: Vec<i64> = widths.map(text::py_int).collect::<Option<_>>().unwrap_or_default();
    if widths.is_empty() || widths.iter().any(|w| !(200..=4000).contains(w)) {
        return say(2, "--widths must be numbers between 200 and 4000");
    }
    let Some(page) = read_html(source)? else {
        return say(2, &format!("{path} is not UTF-8 text"));
    };
    let browser = match find_browser(a.value("browser")) {
        Ok(browser) => browser,
        Err(why) => return say(3, &why),
    };
    let mut failed = false;
    for (i, width) in widths.into_iter().enumerate() {
        let data = render(&browser, source, &page, width, timeout)?;
        // some headless setups exit 0 and print nothing: probed once with a page that is known to be good
        if data.is_none() && i == 0 && render(&browser, source, PROBE_PAGE, 800, timeout)?.is_none() {
            if let Some(why) = why_no_start(&browser, timeout)? {
                return say(3, &format!("{browser}: {why}. The layout was not rendered."));
            }
            let m = "runs but prints nothing headless on this machine (a known setup problem); layout not rendered. \
                     Try another browser with --browser PATH.";
            return say(3, &format!("{browser} {m}"));
        }
        for (status, rule, message) in judge(width, data.as_ref()) {
            out::line(&format!("{status} {rule} {path}: {message}"));
            failed |= status == "FAIL";
        }
    }
    Ok(i32::from(failed))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probe_and_verdict() -> Result<(), QErr> {
        assert_eq!(qlib::re::force_all(&statics()), Vec::<String>::new());
        let head = |page: &str| inject_probe(Path::new("x.html"), page).find("<base").unwrap_or(0);
        assert_eq!(head("<!doctype html><p>"), 21);
        assert_eq!(head("<html lang=x><p>"), 19);
        assert_eq!(head("<html><head><p>"), 12);
        assert!(inject_probe(Path::new("x"), "<p></BODY>").ends_with("</script></BODY>"));
        let data = qlib::pyjson::loads(r#"{"iw":492,"sw":500,"off":["div.a"],"err":["x","y"]}"#)?;
        let got: Vec<_> = judge(375, Some(&data)).into_iter().map(|l| (l.0, l.1)).collect();
        assert_eq!(got, [("CHECK", "R01"), ("FAIL", "R01"), ("FAIL", "R02")]);
        Ok(())
    }
}
