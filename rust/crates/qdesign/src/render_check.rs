//! Port of plugins/q-design/skills/web/scripts/render_check.py.
//!
//! Renders one local HTML file at 375 / 768 / 1280 px with a browser already installed (offline) and reports
//! horizontal overflow (R01), script and resource errors (R02) and a render that did not complete (R03).
//! In the same run: contrast of the shown text (R04) and controls without a name (R05). `--full` adds the keyboard (R06),
//! text at 150 % (R07), see `page_look.rs`, and the page in Firefox, see `firefox.rs`. They need an option because they are
//! hints a person has to look at, not verdicts, and because Firefox is one more start per width.
//!
//! Chromium lays no window out below its own minimum (500 px on Linux). Such a width is measured in a frame of exactly
//! that width. The same page in a frame as wide as the window has to look like the page itself; when it does not (a
//! script that tests `window.top`, a page that leaves its frame) the width counts as not measured.
//! Exit code: 0 = no FAIL, 1 = at least one FAIL, 2 = usage error, 3 = no browser found, or it prints nothing here.

use crate::deck_pdf::{URL, int, strings};
use crate::firefox;
use crate::html_to_pdf::{
    HEAD, base_tag, before_body_end, dump_dom, dump_dom_of, find_browser, insert_after, local_html, no_shares, probe_result, py_path,
    why_no_start,
};
use crate::page_look::{self, Seen};
use crate::theme;
use crate::report_check::{is_match, read_html};
use qlib::args::{self, Opt, Pos, Spec};
use qlib::err::QErr;
use qlib::pyjson::{self, Value};
use qlib::re::StaticRe;
use qlib::re::flags::I;
use qlib::{obj, out, re_static, text};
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
    "<script>(function(){",
    include_str!("data/deck-look.js"),
    include_str!("data/page-look.js"),
    r#"function run(){var d=document.documentElement,w=window.innerWidth,o=[];"#,
    r#"var all=document.body?document.body.getElementsByTagName('*'):[];for(var i=0;i<all.length&&o.length<3;"#,
    r#"i++){var r=all[i].getBoundingClientRect();if(r.width>0&&r.right>w+1){var n=all[i].tagName.toLowerCase();"#,
    r#"if(all[i].id){n+='#'+all[i].id;}else if(typeof all[i].className==='string'&&all[i].className){"#,
    r#"n+='.'+all[i].className.trim().split(/\s+/)[0];}o.push(n);}}var v={"#,
    r#"iw:w,sw:d.scrollWidth,sh:d.scrollHeight,slides:document.querySelectorAll('section.slide').length,off:o,n:all.length,tx:document.body?document.body.innerText.length:0,"#,
    r#"blank:blank(),err:window.__rcErr||[]};function send(deep){v.deep=deep;d.setAttribute('data-rc',JSON.stringify(v));"#,
    r#"if(ask.fox){dots(d.getAttribute('data-rc'));}"#,
    r#"if(window.name.indexOf('q-rc-')===0){window.parent.postMessage(window.name+' '+d.getAttribute('data-rc'),'*');}}"#,
    // only at the width that was asked for, not in the window that is too wide for it
    r#"var ask=window.__rcAsk||{};if(ask.w&&w<=ask.w+1&&window.name!=='q-rc-same'){"#,
    r#"d.setAttribute('data-rc',JSON.stringify(v));deep(ask,ask.fox,send);}else{send();}}"#,
    r#"window.addEventListener('load',function(){if((window.__rcAsk||{}).fox){run();}else{setTimeout(run,300);}});})();</script>"#,
);
/// Holds `page.html` twice: as wide as the window was, and as wide as asked. Keeps what the two frames send.
const FRAMES: &str = concat!(
    r#"<!doctype html><html><head><meta charset="utf-8"><title>frames</title><script>var got={};"#,
    r#"window.addEventListener('message',function(e){var m=/^q-rc-(same|asked) (.*)$/.exec(String(e.data));"#,
    r#"if(m){got[m[1]]=JSON.parse(m[2]);"#,
    r#"document.documentElement.setAttribute('data-rcf',JSON.stringify(got));}});</script></head><body>"#,
);
const PROBE_PAGE: &str = "<!doctype html><html><head><title>probe</title></head><body><p>probe</p></body></html>";

re_static!(HTML, r"<html\b[^>]*>", I);
re_static!(DOCTYPE, r"^\s*<!doctype[^>]*>", I);
// a page that is empty as a file may be filled by a script, or lead to another page.
re_static!(ACTS, r#"<script\b|\bhttp-equiv\s*=\s*["']?\s*refresh"#, I);

/// Every pattern of this module, for the `force_all` test (R-3).
pub fn statics() -> Vec<&'static StaticRe> {
    vec![&HTML, &DOCTYPE, &ACTS]
}

/// The page text with the probe scripts and a `<base>` added.
fn inject_probe(source: &Path, page: &str, ask: &str) -> String {
    let (head, page) = (base_tag(source, page) + HEAD_PROBE + ask, &no_shares(page));
    let whole = format!("<head>{head}</head>");
    let page = insert_after(&HEAD, page, &head)
        .or_else(|| insert_after(&HTML, page, &whole))
        .or_else(|| insert_after(&DOCTYPE, page, &whole))
        .unwrap_or_else(|| format!("{whole}{page}"));
    before_body_end(&page, TAIL_PROBE)
}

/// The probe result of the page at one width; `None` when the probe did not finish.
fn render(
    browser: &str, source: &Path, page: &str, width: i64, extra: &[&str], ask: &str, timeout: i64,
) -> Result<Option<Value>, QErr> {
    let dom = dump_dom(browser, &inject_probe(source, page, ask), (width, HEIGHT), extra, timeout)?;
    Ok(dom.and_then(|d| probe_result(&d, "data-rc")).filter(Value::is_object))
}

/// The two frames as a page: `window` px (what the browser did by itself) and `width` px (what was asked).
fn frames_page(window: i64, width: i64) -> String {
    let frame = |name: &str, w: i64| {
        format!("<iframe name=\"q-rc-{name}\" src=\"page.html\" width=\"{w}\" height=\"{HEIGHT}\" style=\"border:0\"></iframe>")
    };
    format!("{FRAMES}{}{}</body></html>", frame("same", window), frame("asked", width))
}

/// Does the page look the same in a frame as on its own? Clocks and counters may change a little text.
fn alike(alone: &Value, framed: &Value) -> bool {
    let near = |key: &str, slack: i64| (int(alone, key) - int(framed, key)).abs() <= slack;
    near("iw", TOLERANCE)
        && near("sw", TOLERANCE)
        && near("n", int(alone, "n") / 50)
        && near("tx", 2 + int(alone, "tx") / 50)
        && strings(alone, "err").len() == strings(framed, "err").len()
}

/// The probe result in a frame of `width` px; `None` when the page does not behave the same in a frame.
fn render_framed(
    browser: &str, source: &Path, page: &str, width: i64, ask: &str, alone: &Value, timeout: i64,
) -> Result<Option<Value>, QErr> {
    let window = int(alone, "iw");
    let files = [("page.html", inject_probe(source, page, ask)), ("frames.html", frames_page(window, width))];
    let dom = dump_dom_of(browser, &files, "frames.html", (window + width + 100, HEIGHT + 100), &[], timeout)?;
    let Some(got) = dom.and_then(|d| probe_result(&d, "data-rcf")) else { return Ok(None) };
    let same = got.get("same").is_some_and(|f| alike(alone, f));
    Ok(got.get("asked").filter(|f| same && (int(f, "iw") - width).abs() <= TOLERANCE).cloned())
}

/// The probe result at `width` px: of the page itself, or of the page in a frame when the browser has no window as
/// narrow as that. `iw` of the result differs from `width` when neither measured it.
pub(crate) fn measured(
    browser: &str, source: &Path, page: &str, width: i64, timeout: i64,
) -> Result<Option<Value>, QErr> {
    measured_with(browser, source, page, width, "", timeout)
}

/// `measured`, with what else the probe is asked for (`page_look::ask`).
pub(crate) fn measured_with(
    browser: &str, source: &Path, page: &str, width: i64, ask: &str, timeout: i64,
) -> Result<Option<Value>, QErr> {
    let Some(mut alone) = render(browser, source, page, width, &[], ask, timeout)? else { return Ok(None) };
    let border = width - int(&alone, "iw");
    if int(&alone, "iw") > 0 && border > TOLERANCE {
        // on Windows the size of the window counts its border: once more, wider by what was missing
        let again = render(browser, source, page, width + border, &[], ask, timeout)?;
        alone = again.filter(|a| (int(a, "iw") - width).abs() <= TOLERANCE).unwrap_or(alone);
    }
    if int(&alone, "iw") <= width + TOLERANCE {
        return Ok(Some(alone));
    }
    let framed = render_framed(browser, source, page, width, ask, &alone, timeout)?;
    Ok(Some(framed.unwrap_or(alone)))
}

/// The length of the page at `width` px, and whether it behaves the same in a frame.
pub(crate) fn page_height(
    browser: &str, source: &Path, page: &str, width: i64, timeout: i64,
) -> Result<Option<(i64, bool)>, QErr> {
    let Some(alone) = render(browser, source, page, width, &[], "", timeout)? else { return Ok(None) };
    if int(&alone, "sh") <= HEIGHT && (int(&alone, "iw") - width).abs() <= TOLERANCE {
        return Ok(Some((int(&alone, "sh"), true)));
    }
    let framed = render_framed(browser, source, page, width, "", &alone, timeout)?;
    Ok(Some(framed.map_or((int(&alone, "sh"), false), |f| (int(&f, "sh"), true))))
}

/// `(status, rule, message)` lines for one width from a probe result. `acts` = the page has a script or leads elsewhere.
fn judge(width: i64, data: Option<&Value>, acts: bool) -> Vec<(&'static str, &'static str, String)> {
    let Some(data) = data else {
        let m = format!("{width} px: the page did not finish rendering (no probe result)");
        return vec![("FAIL", "R03", m)];
    };
    let mut lines = Vec::new();
    let (iw, sw) = (int(data, "iw"), int(data, "sw"));
    if iw != 0 && (iw - width).abs() > TOLERANCE {
        let m = format!(
            "{width} px: not measured. The browser window is {iw} px wide (its own limit) and the page behaves \
             differently inside a frame (does a script test window.top?); look at a picture: q design shot PAGE.html \
             --width {width}"
        );
        lines.push(("CHECK", "R01", m));
    } else if sw > iw + TOLERANCE {
        let off = strings(data, "off").join(", ");
        let extra = if off.is_empty() { off } else { format!("; first elements past the edge: {off}") };
        let m = format!("{width} px: horizontal overflow, content {sw} px in a {iw} px window{extra}");
        lines.push(("FAIL", "R01", m));
    } else if is_blank(data) {
        let m = format!("{width} px: the page shows nothing: no text, picture, field or box");
        lines.push(if acts { ("CHECK", "R03", m + "; is it filled later, or does it lead to another page?") } else { ("FAIL", "R03", m) });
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

fn is_blank(data: &Value) -> bool {
    data.get("blank").and_then(Value::as_bool) == Some(true)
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
        Opt::flag("full").help("also: keyboard (R06), text at 150 % (R07), the same page in Firefox"),
        Opt::value("firefox").help("Firefox executable for --full (default: search)"),
        Opt::flag("json").help("machine-readable result with every item, same exit code"),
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
    let firefox = match firefox::find(a.value("firefox")) {
        Ok(found) => found.filter(|_| a.flag("full")),
        Err(why) => return say(2, &why),
    };
    let (full, themes) = (a.flag("full"), theme::themes(source, &page));
    let (least, most) = (widths.iter().min().copied().unwrap_or(0), widths.iter().max().copied().unwrap_or(0));
    let seen = each_width(&widths, |width| {
        let ask = page_look::ask(themes.mark.as_ref(), width, full && (width == least || width == most), false);
        measured_with(&browser, source, &page, width, &ask, timeout)
    })?;
    // some headless setups exit 0 and print nothing: probed once with a page that is known to be good
    if seen.first().is_none_or(|s| s.1.is_none()) && render(&browser, source, PROBE_PAGE, 800, &[], "", timeout)?.is_none() {
        if let Some(why) = why_no_start(&browser, timeout)? {
            return say(3, &format!("{browser}: {why}. The layout was not rendered."));
        }
        let m = "runs but prints nothing headless on this machine (a known setup problem); layout not rendered. \
                 Try another browser with --browser PATH.";
        return say(3, &format!("{browser} {m}"));
    }
    let acts = is_match(&ACTS, &page);
    let mut lines: Vec<page_look::Line> = seen.iter().flat_map(|(width, data)| judge(*width, data.as_ref(), acts)).collect();
    let mut deep = deep_parts(&seen, false);
    if themes.ask_browser {
        deep.extend(other_theme(&browser, source, &page, most, &deep, timeout)?);
    }
    lines.extend(page_look::lines(&deep));
    if let Some(fox) = &firefox {
        let got = each_width(&widths, |width| {
            let ask = page_look::ask(themes.mark.as_ref(), width, full && (width == least || width == most), true);
            firefox::render(fox, &inject_probe(source, &page, &ask), (width, HEIGHT), timeout)
        })?;
        lines.extend(firefox_lines(&got, &lines, acts));
        deep.extend(deep_parts(&got, true));
    }
    if seen.iter().all(|s| s.1.as_ref().is_some_and(is_blank)) {
        // nothing was looked at, so nothing is good
        lines.retain(|l| l.0 != "OK");
    }
    let failed = lines.iter().any(|l| l.0 == "FAIL");
    if a.flag("json") {
        let list = |l: &page_look::Line| obj! {"status" => l.0, "rule" => l.1, "message" => l.2.as_str()};
        let measured = |s: Seen| obj! {"width" => s.width, "browser" => if s.firefox { "firefox" } else { "chromium" }, "found" => s.data};
        let v = obj! {
            "result" => if failed { "FAIL" } else { "OK" }, "file" => path.as_str(),
            "lines" => lines.iter().map(list).collect::<Vec<_>>(), "measured" => deep.into_iter().map(measured).collect::<Vec<_>>(),
        };
        out::line(&pyjson::dumps(&v, pyjson::Opts::utf8()));
        return Ok(i32::from(failed));
    }
    for (status, rule, message) in &lines {
        out::line(&format!("{status} {rule} {path}: {message}"));
    }
    if full {
        let fox = if firefox.is_some() { "Firefox: see above." } else { "Firefox is not installed here (or pass --firefox PATH): not tested." };
        out::line(&format!("render_check: {fox} Safari runs on Apple devices only: open the page on a real iPhone."));
    }
    Ok(i32::from(failed))
}

/// `f` at every width, up to three at a time, in the order of `widths`.
fn each_width<F>(widths: &[i64], f: F) -> Result<Vec<(i64, Option<Value>)>, QErr>
where
    F: Fn(i64) -> Result<Option<Value>, QErr> + Sync,
{
    let mut all = Vec::new();
    for some in widths.chunks(3) {
        let got: Vec<_> = std::thread::scope(|s| {
            let running: Vec<_> = some.iter().map(|w| (*w, s.spawn(|| f(*w)))).collect();
            running.into_iter().map(|(w, h)| (w, h.join())).collect()
        });
        for (width, one) in got {
            all.push((width, one.map_err(|_| QErr::failed("a render stopped"))??));
        }
    }
    Ok(all)
}

fn deep_parts(seen: &[(i64, Option<Value>)], firefox: bool) -> Vec<Seen> {
    let part = |(width, data): &(i64, Option<Value>)| {
        let data = data.as_ref()?.get("deep").filter(|d| d.is_object())?.clone();
        Some(Seen { width: *width, firefox, data })
    };
    seen.iter().filter_map(part).collect()
}

/// The page in the theme that the first run did not show, for CSS that asks only the system. `None` = it has one theme.
fn other_theme(
    browser: &str, source: &Path, page: &str, width: i64, seen: &[Seen], timeout: i64,
) -> Result<Option<Seen>, QErr> {
    let dark = |v: &Value| v.get("themes").and_then(|t| t.get(0)).and_then(|t| t.get("dark")).and_then(Value::as_bool);
    let Some(first) = seen.first().and_then(|s| dark(&s.data)) else { return Ok(None) };
    let scheme = if first { "--blink-settings=preferredColorScheme=1" } else { "--blink-settings=preferredColorScheme=0" };
    // a window may be wider than asked
    let ask = page_look::ask(None, 9999, false, false);
    let got = render(browser, source, page, width, &[scheme], &ask, timeout)?;
    let part = got.and_then(|d| d.get("deep").cloned()).filter(|d| dark(d) == Some(!first));
    Ok(part.map(|data| Seen { width, firefox: false, data }))
}

/// The findings of a kind that Chrome or Edge does not show at that width: widths in px differ a little by engine, and
/// the lists of Firefox are cut to what fits in its picture.
fn firefox_lines(got: &[(i64, Option<Value>)], known: &[page_look::Line], acts: bool) -> Vec<page_look::Line> {
    let silent: Vec<String> = got.iter().filter(|g| g.1.is_none()).map(|g| g.0.to_string()).collect();
    let mut lines: Vec<page_look::Line> =
        got.iter().filter(|g| g.1.is_some()).flat_map(|(width, data)| judge(*width, data.as_ref(), acts)).collect();
    lines.extend(page_look::lines(&deep_parts(got, true)));
    let kind = |l: &page_look::Line| (l.0, l.1, l.2.split(": ").next().unwrap_or("").to_owned());
    lines.retain(|l| l.0 != "OK" && !known.iter().any(|k| kind(k) == kind(l)));
    let mut out: Vec<page_look::Line> = lines.into_iter().map(|(s, r, m)| (s, r, format!("Firefox, {m}"))).collect();
    if !silent.is_empty() {
        out.push(("CHECK", "R03", format!("Firefox gave no result at {} px: not tested there", silent.join(", "))));
    } else if out.is_empty() {
        out.push(("OK", "R03", "Firefox: no kind of finding that Chrome or Edge does not show".to_owned()));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probe_and_verdict() -> Result<(), QErr> {
        assert_eq!(qlib::re::force_all(&statics()), Vec::<String>::new());
        let head = |page: &str| inject_probe(Path::new("x.html"), page, "").find("<base").unwrap_or(0);
        assert_eq!(head("<!doctype html><p>"), 21);
        assert_eq!(head("<html lang=x><p>"), 19);
        assert_eq!(head("<html><head><p>"), 12);
        assert!(inject_probe(Path::new("x"), "<p></BODY>", "").ends_with("</script></BODY>"));
        let data = qlib::pyjson::loads(r#"{"iw":492,"sw":500,"off":["div.a"],"err":["x","y"]}"#)?;
        let got: Vec<_> = judge(375, Some(&data), false).into_iter().map(|l| (l.0, l.1)).collect();
        // a width that was not measured gets no verdict on overflow, neither OK nor FAIL
        assert_eq!(got, [("CHECK", "R01"), ("FAIL", "R02")]);
        Ok(())
    }

    #[test]
    fn a_frame_counts_only_when_the_page_is_the_same_in_it() -> Result<(), QErr> {
        let alone = qlib::pyjson::loads(r#"{"iw":500,"sw":500,"n":120,"tx":900,"err":[]}"#)?;
        for (framed, same) in [
            (r#"{"iw":500,"sw":500,"n":120,"tx":903,"err":[]}"#, true),
            (r#"{"iw":500,"sw":500,"n":120,"tx":0,"err":[]}"#, false),
            (r#"{"iw":500,"sw":620,"n":120,"tx":900,"err":[]}"#, false),
            (r#"{"iw":500,"sw":500,"n":120,"tx":900,"err":["blocked"]}"#, false),
        ] {
            assert_eq!(alike(&alone, &qlib::pyjson::loads(framed)?), same, "{framed}");
        }
        let page = frames_page(500, 375);
        assert!(page.contains("name=\"q-rc-same\" src=\"page.html\" width=\"500\""), "{page}");
        assert!(page.contains("name=\"q-rc-asked\" src=\"page.html\" width=\"375\""), "{page}");
        Ok(())
    }

    #[test]
    fn a_page_that_shows_nothing_is_not_ok() -> Result<(), QErr> {
        let Ok(browser) = find_browser(None) else { return Ok(()) };
        for (page, want) in [
            ("", Some("FAIL")),
            ("<!doctype html><title>t</title><style>body{background:#eee}</style><div><span hidden>một</span></div>", Some("FAIL")),
            ("<!doctype html><div id=root></div><script>window.x=1</script>", Some("CHECK")),
            ("<!doctype html><meta http-equiv=\"refresh\" content=\"900; url=b.html\">", Some("CHECK")),
            ("一", None),
            ("<img src=data:, width=9 height=9>", None),
            ("<svg width=20 height=20><rect width=9 height=9 /></svg>", None),
            ("<style>i::before{content:'Xin chào'}</style><i></i>", None),
            ("<style>div{height:90px;background:#024}</style><div></div>", None),
            ("<p style=opacity:0>Hiện khi cuộn</p>", None),
            ("<x-a></x-a><script>document.querySelector('x-a').attachShadow({mode:'open'}).innerHTML='Trong shadow'</script>", None),
        ] {
            let Some(seen) = measured(&browser, Path::new("x.html"), page, 800, 60)? else { return Ok(()) };
            let got = judge(800, Some(&seen), is_match(&ACTS, page)).into_iter().find(|l| l.1 == "R03").map(|l| l.0);
            assert_eq!(got, want, "{page}: {seen:?}");
        }
        Ok(())
    }

    /// A browser whose window is 16 px narrower inside than asked, as on Windows.
    #[cfg(unix)]
    #[test]
    fn the_border_of_a_window_is_not_the_page() -> Result<(), QErr> {
        use std::os::unix::fs::PermissionsExt;
        let Ok(browser) = find_browser(None) else { return Ok(()) };
        let dir = crate::html_to_pdf::TempDir::new("q-border-")?;
        let file = dir.file("browser");
        let script = format!(
            "#!/bin/sh\nfor a in \"$@\"; do shift; case $a in --window-size=*) s=${{a#*=}}; a=--window-size=$((${{s%,*}} - 16)),${{s#*,}};; esac; \
             set -- \"$@\" \"$a\"; done\nexec '{browser}' \"$@\"\n"
        );
        std::fs::write(&file, script)?;
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755))?;
        let page = "<!doctype html><title>t</title><p>một</p><div style=width:760px>x</div>";
        let Some(seen) = measured(&file.to_string_lossy(), Path::new("x.html"), page, 768, 60)? else { return Ok(()) };
        assert_eq!(int(&seen, "iw"), 768, "{seen:?}");
        assert_eq!(judge(768, Some(&seen), false).first().map(|l| (l.0, l.1)), Some(("OK", "R01")));
        Ok(())
    }

    /// What CI on Windows and Linux has to see with its own browser: the usual widths are measured exactly.
    #[test]
    fn the_usual_widths_are_measured() -> Result<(), QErr> {
        let Ok(browser) = find_browser(None) else { return Ok(()) };
        let page = "<!doctype html><title>t</title><p>một</p><div style=width:790px>x</div>";
        for (width, want) in [(768, "FAIL"), (1280, "OK")] {
            let Some(seen) = measured(&browser, Path::new("x.html"), page, width, 60)? else { return Ok(()) };
            assert_eq!(judge(width, Some(&seen), false).first().map(|l| l.0), Some(want), "{width}: {seen:?}");
        }
        Ok(())
    }

    /// The lines of one page at 375 px in the browser of this machine; `None` = no browser that renders here.
    fn at_375(body: &str) -> Result<Option<Vec<(&'static str, &'static str)>>, QErr> {
        let Ok(browser) = find_browser(None) else { return Ok(None) };
        let page = format!("<!doctype html><html><head><meta charset=utf-8><title>t</title></head><body>{body}</body></html>");
        let Some(seen) = measured(&browser, Path::new("x.html"), &page, 375, 60)? else { return Ok(None) };
        Ok(Some(judge(375, Some(&seen), false).into_iter().map(|l| (l.0, l.1)).collect()))
    }

    #[test]
    fn a_phone_width_is_measured_at_that_width() -> Result<(), QErr> {
        // 430 px of content, and a rule that only a phone sees
        let wide = "<style>@media(max-width:400px){p{width:460px}}</style><p>một, 一, one</p>";
        let good = "<style>p{max-width:100%}</style><p>một, 一, one</p>";
        for (body, want) in [(wide, "FAIL"), ("<div style=min-width:430px>x</div>", "FAIL"), (good, "OK")] {
            let Some(got) = at_375(body)? else { return Ok(()) };
            assert_eq!(got.first(), Some(&(want, "R01")), "{body}");
        }
        // these pages are not themselves in a frame: no verdict, above all no OK
        for body in [
            "<script>if(top!==self){document.documentElement.innerHTML='<body>no frames'}</script><div style=width:460px>a text</div>",
            "<script>if(top!==self){top.location=self.location}</script><div style=min-width:460px>x</div>",
            "<script>if(window.parent!==window){document.write('<style>div{display:none}</style>')}</script><div style=width:460px>a longer text</div>",
        ] {
            let got = at_375(body)?.unwrap_or_default();
            assert_eq!(got.iter().filter(|l| l.1 == "R01").collect::<Vec<_>>(), [&("CHECK", "R01")], "{body}");
        }
        Ok(())
    }
}
