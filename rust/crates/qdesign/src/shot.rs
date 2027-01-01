//! `q design shot`: a PNG of a local HTML or SVG file, so that the work can be looked at before it is handed over.
//! The browser is the one that prints the PDFs, offline. A long page is taken in screens, a deck slide by slide.
//! Exit code: 0 = written (or dry run), 1 = no picture was made, 2 = usage error, 3 = no browser found.

use crate::deck_pdf::int;
use crate::html_to_pdf::{
    HEAD, TempDir, base_tag, before_body_end, find_browser, has_ext, insert_after, no_shares, prepare, py_path, screenshot,
    why_no_start,
};
use crate::{compare, png, render_check};
use crate::report_check::{is_match, read_html};
use qlib::args::{self, Opt, Pos, Spec};
use qlib::err::QErr;
use qlib::pyjson;
use qlib::{fs, html, num, obj, out, text};
use std::path::Path;

const SCREEN: (i64, i64) = (1280, 900);
const SLIDE: (i64, i64) = (1280, 720);
const SVG_WIDTH: i64 = 1000;
/// Pictures of one run.
const MAX_PAGES: i64 = 40;

const SPEC: Spec = Spec::new(
    "q design shot",
    &[
        Opt::value("width").int().help("px (default: 1280; an SVG 1000)"),
        Opt::value("height").int().help("px of one screen (default: 900; a slide 720; an SVG by its shape)"),
        Opt::value("page").help("slide or screen of a long page: a number, all, or full = the whole page in one picture (default 1)"),
        Opt::value("before").help("an earlier .html or .png: compare FILE (.html or .png) with it, at 375 and 1280 px or --width"),
        Opt::value("out").help("PNG path (default: next to the file)"),
        Opt::flag("force").help("overwrite an existing PNG"),
        Opt::flag("dry-run").help("say what would be written"),
        Opt::flag("json").help("machine-readable result, same exit code"),
        Opt::value("browser").help("browser executable (default: search)"),
        Opt::value("timeout").int().help("seconds per picture (default 60)"),
    ],
    &[Pos::one("file").help("the local .html or .svg file")],
);

/// Width and height of an SVG from its `viewBox`, else from `width` and `height`.
fn svg_shape(svg: &str) -> Option<(f64, f64)> {
    let doc = roxmltree::Document::parse(svg).ok()?;
    let root = Some(doc.root_element()).filter(|r| r.has_tag_name("svg"))?;
    let view: Vec<f64> =
        root.attribute("viewBox").unwrap_or("").split([' ', ',']).filter_map(text::py_float).collect();
    let side = |k: &str| {
        let digits = root.attribute(k)?.trim_end_matches(|c: char| c.is_ascii_alphabetic());
        text::py_float(digits)
    };
    let (w, h) = match view.as_slice() {
        [_, _, w, h] => (*w, *h),
        _ => (side("width")?, side("height")?),
    };
    (w > 0.0 && h > 0.0).then_some((w, h))
}

/// Puts screen `n` (from 1) of the page, or its slide `n`, into the window.
fn go_to(n: i64, height: i64, deck: bool) -> String {
    let act = if deck {
        format!(
            "var s=document.querySelectorAll('section.slide')[{}];s.style.cssText+=';position:fixed;left:0;top:0;margin:0;z-index:2147483647';",
            n - 1
        )
    } else {
        format!("window.scrollTo({{top:{},behavior:'instant'}});", (n - 1) * height)
    };
    format!("<script>(function(){{function go(){{{act}}}if(document.readyState==='complete'){{go();}}window.addEventListener('load',go);}})();</script>")
}

/// `NAME.png` next to the file, or `--out`; with a number when the file has several pages.
fn target(source: &Path, given: Option<&str>, page: i64, pages: i64, all: bool) -> String {
    let base = given.map_or_else(|| source.with_extension("png"), |g| Path::new(g).to_path_buf());
    if pages < 2 || (given.is_some() && !all) {
        return py_path(&base.to_string_lossy());
    }
    let stem = base.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    py_path(&base.with_file_name(format!("{stem}-{page}.png")).to_string_lossy())
}

/// `q design shot …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = args::parse(&SPEC, argv)? else {
        return Ok(0);
    };
    if a.value("before").is_some() {
        return compare::main(&a);
    }
    let say = |code: i32, m: &str| {
        out::line(&format!("shot: {m}"));
        Ok(code)
    };
    let (arg, timeout) = (a.pos("file").unwrap_or(""), a.int("timeout").unwrap_or(60));
    let path = py_path(arg);
    let source = Path::new(&path);
    let svg = has_ext(source, &["svg"]);
    if is_match(&crate::deck_pdf::URL, arg) || !(svg || has_ext(source, &["html", "htm"])) || !source.is_file() {
        return say(2, &format!("input must be an existing local .html or .svg file (URLs are refused): {arg}"));
    }
    let Some(page) = read_html(source)? else {
        return say(2, &format!("{path} is not UTF-8 text"));
    };
    let size = |name: &str| a.int(name).filter(|v| !(50..=5000).contains(v)).is_none();
    if !size("width") || !size("height") {
        return say(2, "--width and --height must be numbers between 50 and 5000");
    }
    if a.value("out").is_some_and(|o| !has_ext(Path::new(o), &["png"])) {
        return say(2, "--out must end with .png");
    }
    let browser = match find_browser(a.value("browser")) {
        Ok(browser) => browser,
        Err(why) => return say(3, &format!("{why} No picture was made.")),
    };
    let (width, height, pages, deck);
    if svg {
        let Some((w, h)) = svg_shape(&page) else {
            return say(1, &format!("{path} is no SVG with a viewBox, or with a width and a height"));
        };
        width = a.int("width").unwrap_or(SVG_WIDTH);
        height = a.int("height").unwrap_or_else(|| num::trunc((width as f64 * h / w).ceil().min(5000.0)));
        (pages, deck) = (1, false);
    } else {
        let wide = a.int("width").unwrap_or(SCREEN.0);
        let Some(seen) = render_check::measured(&browser, source, &page, wide, timeout)? else {
            let why = why_no_start(&browser, timeout)?.unwrap_or("the page did not finish rendering, or this browser prints nothing headless here");
            return say(1, &format!("{browser}: {why}. No picture was made."));
        };
        let slides = int(&seen, "slides");
        deck = slides > 0;
        let screen = if deck { SLIDE } else { SCREEN };
        width = a.int("width").unwrap_or(screen.0);
        height = a.int("height").unwrap_or(screen.1);
        pages = if deck { slides } else { (int(&seen, "sh") + height - 1).div_euclid(height).max(1) };
    }
    let wanted = a.value("page").unwrap_or("1");
    if wanted == "full" && !svg {
        let to = target(source, a.value("out").filter(|o| !o.is_empty()), 1, 1, false);
        if Path::new(&to).exists() && !a.flag("force") && !a.flag("dry-run") {
            return say(2, &format!("{to} exists; use another name or --force"));
        }
        let (img, note) = match compare::whole_page(&browser, source, &page, width, timeout)? {
            Ok(got) => got,
            Err(why) => return say(1, &format!("{to} was not made: {why}")),
        };
        if !a.flag("dry-run") {
            fs::write_bytes(&prepare(&to)?, &png::write(&img)?)?;
        }
        let word = if a.flag("dry-run") { "would write" } else { "wrote" };
        if a.flag("json") {
            let v = obj! {"result" => "OK", "dry_run" => a.flag("dry-run"), "files" => vec![to], "width" => width, "height" => img.height(), "note" => note};
            out::line(&pyjson::dumps(&v, pyjson::Opts::utf8()));
            return Ok(0);
        }
        out::line(&format!("shot: {word} {to} ({width} x {} px, the whole page)", img.height()));
        if let Some(n) = note {
            out::line(&format!("CHECK: {n}"));
        }
        return Ok(0);
    }
    let all = wanted == "all";
    let list: Vec<i64> = match text::py_int(wanted) {
        _ if all => (1..=pages.min(MAX_PAGES)).collect(),
        Some(n) if (1..=pages).contains(&n) => vec![n],
        _ => {
            let what = if deck { "slide(s)" } else { "screen(s)" };
            return say(2, &format!("--page {wanted}: the file has {pages} {what} at this size; give 1 to {pages}, or all"));
        }
    };
    let targets: Vec<(i64, String)> =
        list.into_iter().map(|n| (n, target(source, a.value("out").filter(|o| !o.is_empty()), n, pages, all))).collect();
    if let Some((_, old)) = targets.iter().find(|(_, t)| Path::new(t).exists() && !a.flag("force") && !a.flag("dry-run")) {
        return say(2, &format!("{old} exists; use another name or --force"));
    }
    let mut odd = Vec::new();
    for (n, png) in targets.iter().filter(|_| !a.flag("dry-run")) {
        let work = TempDir::new("q-shot-")?;
        let file = work.file("page.html");
        let body = if svg {
            // as an image: a script inside the SVG does not run
            fs::write_text_native(&work.file("figure.svg"), &page)?;
            format!(
                "<!doctype html><html><head><meta charset=\"utf-8\"><title>{}</title></head><body style=\"margin:0;background:#fff\"><img src=\"figure.svg\" alt=\"\" style=\"display:block;width:{width}px;height:{height}px\"></body></html>",
                html::esc(&path, true)
            )
        } else {
            let (head, page) = (base_tag(source, &page), no_shares(&page));
            let copy = insert_after(&HEAD, &page, &head).unwrap_or_else(|| format!("{head}{page}"));
            if deck {
                before_body_end(&copy, &go_to(*n, height, deck))
            } else if *n > 1 {
                // the browser takes the picture from the top of its page, so the page scrolls inside a frame
                fs::write_text_native(&work.file("screen.html"), &before_body_end(&copy, &go_to(*n, height, deck)))?;
                format!(
                    "<!doctype html><html><head><meta charset=\"utf-8\"><title>frame</title></head><body style=\"margin:0;overflow:hidden\"><iframe src=\"screen.html\" style=\"display:block;border:0;width:{width}px;height:{height}px\"></iframe></body></html>"
                )
            } else {
                copy
            }
        };
        fs::write_text_native(&file, &body)?;
        match screenshot(&browser, &file, &prepare(png)?, (width, height), timeout)? {
            Err(m) => return say(1, &format!("{png} was not made: {m}")),
            Ok(real) if real != (width, height) => odd.push(format!("{png} is {} x {} px, not {width} x {height}", real.0, real.1)),
            Ok(_) => {}
        }
    }
    let names: Vec<&str> = targets.iter().map(|t| t.1.as_str()).collect();
    let word = if a.flag("dry-run") { "would write" } else { "wrote" };
    if a.flag("json") {
        let files: Vec<pyjson::Value> = names.iter().map(|n| (*n).into()).collect();
        let v = obj! {
            "result" => "OK", "dry_run" => a.flag("dry-run"), "files" => files, "width" => width, "height" => height,
            "pages" => pages, "deck" => deck, "odd_sizes" => odd,
        };
        out::line(&pyjson::dumps(&v, pyjson::Opts::utf8()));
        return Ok(0);
    }
    for (n, t) in &targets {
        let of = if pages > 1 { format!(", {} {n} of {pages}", if deck { "slide" } else { "screen" }) } else { String::new() };
        out::line(&format!("shot: {word} {t} ({width} x {height} px{of})"));
    }
    for m in &odd {
        out::line(&format!("CHECK: {m}"));
    }
    let left = pages - targets.last().map_or(0, |t| t.0);
    if left > 0 {
        let next = pages - left + 1;
        // the same options: the number of screens depends on the size
        let mut cmd = format!("q design shot {} --page {next}", quoted(arg));
        for name in ["width", "height", "browser", "timeout"] {
            if let Some(v) = a.value(name) {
                cmd.push_str(&format!(" --{name} {}", quoted(v)));
            }
        }
        if let Some(o) = a.value("out").filter(|o| !o.is_empty()) {
            // a name of its own, or the first picture would stand in the way
            let first = o.strip_suffix(&format!("-{}.png", next - 1)).map_or_else(|| o.to_owned(), |s| format!("{s}.png"));
            let own = if all { o.to_owned() } else { target(source, Some(&first), next, pages, true) };
            cmd.push_str(&format!(" --out {}", quoted(&own)));
        }
        if a.flag("force") {
            cmd.push_str(" --force");
        }
        out::line(&format!("shot: {left} more; next: {cmd}"));
    }
    Ok(0)
}

/// An argument as it is typed in a shell.
fn quoted(arg: &str) -> String {
    if arg.contains(char::is_whitespace) { format!("\"{arg}\"") } else { arg.to_owned() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shapes_and_names() {
        let svg = |attrs: &str| svg_shape(&format!("<svg xmlns='http://www.w3.org/2000/svg' {attrs}/>"));
        assert_eq!(svg("viewBox='0 0 160 90' width='160mm'"), Some((160.0, 90.0)));
        assert_eq!(svg("width='320px' height='80'"), Some((320.0, 80.0)));
        assert_eq!((svg(""), svg("viewBox='0 0 0 0'"), svg_shape("<html/>")), (None, None, None));
        let name = |given, n, pages, all| target(Path::new("a/đồ thị.svg"), given, n, pages, all).replace('\\', "/");
        assert_eq!(name(None, 1, 1, false), "a/đồ thị.png");
        assert_eq!(name(None, 3, 8, false), "a/đồ thị-3.png");
        assert_eq!(name(Some("b/x.png"), 3, 8, false), "b/x.png");
        assert_eq!(name(Some("b/x.png"), 3, 8, true), "b/x-3.png");
    }

    fn run(args: &[&str]) -> (i32, String) {
        let argv: Vec<String> = args.iter().map(|s| (*s).to_owned()).collect();
        let (said, _, code) = out::capture(|| main(&argv).unwrap_or(9));
        (code, said)
    }

    #[test]
    fn before_and_after() -> Result<(), QErr> {
        let dir = TempDir::new("q-shot-test-")?;
        let path = |n: &str| dir.file(n).to_string_lossy().into_owned();
        // longer than a screen; a bar that stays in the window, and words that come when the reader scrolls
        let page = |add: &str, foot: &str| {
            format!(
                "<!doctype html><html><head><meta charset='utf-8'><title>t</title><style>*{{margin:0}}.late{{opacity:0;transition:opacity 2s}}header{{position:fixed;top:0;background:#fff}}</style></head><body><header>在庫</header><h1>Đơn hàng</h1>{add}<p>Một</p><div style='height:1200px'></div><p class='late'>{foot}</p><script>new IntersectionObserver(function(l){{l.forEach(function(i){{if(i.isIntersecting){{i.target.className='';}}}});}}).observe(document.querySelector('.late'))</script></body></html>"
            )
        };
        fs::write_text_lf(&dir.file("a.html"), &page("", "Cuối trang"))?;
        fs::write_text_lf(&dir.file("b.html"), &page("<div style='height:50px;background:#fd0'></div>", "Hết trang"))?;
        let (a, b) = (path("a.html"), path("b.html"));
        assert_eq!(run(&[&b, "--before", &path("none.html")]).0, 2);
        assert_eq!(run(&[&b, "--before", "https://example.com/a.html"]).0, 2);
        assert_eq!(run(&[&b, "--before", &a, "--page", "2"]).0, 2);
        if find_browser(None).is_err() {
            assert_eq!(run(&[&b, "--before", &a]).0, 3);
            return Ok(());
        }
        let (code, said) = run(&[&a, "--before", &a]);
        if code == 1 {
            return Ok(()); // a browser that makes nothing here
        }
        assert!(code == 0 && said.contains("375 px: no pixel changed") && said.contains("1280 px: no pixel changed"), "{said}");
        assert!(!dir.file("a-compare-375.png").exists(), "nothing to show");
        let (code, said) = run(&[&b, "--before", &a, "--width", "375"]);
        assert!(code == 0 && said.contains("2 region(s); the page is 50 px taller at y ") && said.contains("b-compare.png"), "{said}");
        assert_eq!(run(&[&b, "--before", &a, "--width", "375"]).0, 2, "never overwrites by itself");
        // an earlier picture: of the whole page, and of its first screen
        for (page, name) in [("full", "full.png"), ("1", "first.png")] {
            assert_eq!(run(&[&a, "--width", "375", "--page", page, "--out", &path(name)]).0, 0);
        }
        let (_, said) = run(&[&a, "--before", &path("full.png")]);
        assert!(said.contains("375 px: no pixel changed") && !said.contains("CHECK"), "{said}");
        let (_, said) = run(&[&b, "--before", &path("first.png"), "--force", "--json"]);
        let got = pyjson::loads(&said)?;
        let one = got.get("widths").and_then(|w| w.get(0)).cloned().unwrap_or_default();
        assert_eq!((int(&one, "height_before"), int(&one, "height_after")), (900, 900), "{said}");
        assert!(said.contains("shows the first 900 px only"), "{said}");
        Ok(())
    }

    #[test]
    fn pictures_of_a_deck_and_a_chart() -> Result<(), QErr> {
        assert_eq!(run(&["https://example.com/a.html"]).0, 2);
        let dir = TempDir::new("q-shot-test-")?;
        let path = |n: &str| dir.file(n).to_string_lossy().into_owned();
        let slide = "<section class=\"slide\" style=\"width:1280px;height:720px\"><h2>一, một</h2></section>";
        let deck = format!("<html><head><title>t</title></head><body>{slide}{slide}{slide}</body></html>");
        fs::write_text_lf(&dir.file("d.html"), &deck)?;
        fs::write_text_lf(&dir.file("c.svg"), "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 160 90'><rect width='9' height='9'/></svg>")?;
        if find_browser(None).is_err() {
            assert_eq!(run(&[&path("c.svg")]).0, 3);
            return Ok(());
        }
        let (code, said) = run(&[&path("c.svg"), "--width", "400"]);
        if code == 1 {
            return Ok(()); // a browser that makes nothing here
        }
        assert!(code == 0 && said.contains("400 x 225 px") && !said.contains("CHECK"), "{said}");
        assert_eq!(run(&[&path("c.svg")]).0, 2, "never overwrites by itself");
        let (code, said) = run(&[&path("d.html"), "--page", "2"]);
        assert!(code == 0 && said.contains("slide 2 of 3") && said.contains("1 more; next: "), "{said}");
        assert!(dir.file("d-2.png").is_file() && !dir.file("d-1.png").exists());
        assert_eq!(run(&[&path("d.html"), "--page", "4"]).0, 2);
        // a phone width is that width; the second screen shows the foot of the page, not white paper
        fs::write_text_lf(&dir.file("p.html"), "<html><head><title>t</title></head><body style='height:1500px'>x<p style='position:absolute;top:1400px'>第二 màn hình 2</p></body></html>")?;
        let (code, said) = run(&[&path("p.html"), "--width", "375", "--page", "all", "--json"]);
        assert!(code == 0 && said.contains("\"pages\": 2") && said.contains("\"odd_sizes\": []"), "{said}");
        // the next command carries the sizes: with others the page has another number of screens
        fs::write_text_lf(&dir.file("a b.html"), "<html><head><title>t</title></head><body style='margin:0'><div style='height:1300px'>x</div></body></html>")?;
        let (_, said) = run(&[&path("a b.html"), "--width", "375", "--height", "700", "--out", &path("s.png")]);
        let next = said.split("next: q design shot ").nth(1).unwrap_or("").trim().to_owned();
        assert!(next.starts_with('"') && next.ends_with("s-2.png") && next.contains("--page 2 --width 375 --height 700"), "{said}");
        let words: Vec<&str> = next.split('"').filter(|w| !w.trim().is_empty()).collect();
        let mut args = vec![words.first().copied().unwrap_or("")];
        args.extend(words.iter().skip(1).flat_map(|w| if w.contains("s-2.png") && !w.contains("--out") { vec![*w] } else { w.split_whitespace().collect() }));
        let (code, said) = run(&args);
        assert!(code == 0 && said.contains("375 x 700 px, screen 2 of 2") && !said.contains("next:"), "{said}");
        let bytes = |n: &str| std::fs::metadata(dir.file(n)).map(|m| m.len());
        fs::write_text_lf(&dir.file("w.html"), "<html><head><title>t</title></head><body></body></html>")?;
        assert_eq!(run(&[&path("w.html"), "--width", "375"]).0, 0);
        assert!(bytes("p-2.png")? > bytes("w.png")? + 200, "the second screen is empty");
        Ok(())
    }
}
