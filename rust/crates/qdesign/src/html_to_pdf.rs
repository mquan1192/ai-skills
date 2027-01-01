//! Port of plugins/q-design/skills/print/scripts/html_to_pdf.py.
//!
//! Prints one local HTML file to PDF with a browser already installed (Edge or Chrome, headless, offline).
//! Exit code: 0 = PDF written, 1 = conversion failed, 2 = usage error, 3 = no browser found, 4 = the HTML loads
//! from the network or holds code (H08 / H12): nothing written.

use crate::report_check::{arg_error, is_match, offline_problems, read_html};
use qlib::args::{self, Opt, Pos, Spec};
use qlib::err::QErr;
use qlib::pyjson::{self, Value};
use qlib::re::StaticRe;
use qlib::re::flags::I;
use qlib::{fs, html, out, proc, rand, re_static, text};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::time::Duration;

re_static!(BASE, r"<base\b", I);
re_static!(pub(crate) HEAD, r"<head\b[^>]*>", I);
// what a page or its style loads: `src=//host/x`, `url(\\host\x)`, `@import "file://host/x"`
re_static!(SHARE, r#"((?:\b(?:src|href|poster|data|background|action|url)\s*=|\b(?:url|fetch|import)\(|@import)\s*["'`]?\s*)(?:file:)?[/\\][\t\r\n]*[/\\](?:[/\\]{2,})?([^\s/\\"'`<>)][^/\\\s"'`<>)]*)"#, I);
re_static!(SRCSET, r#"\b(?:image)?srcset\s*=\s*(?:"[^"]*"|'[^']*')"#, I);
re_static!(IN_SET, r#"(["',\s])(?:file:)?[/\\]{2}([^/\\\s"',]+)"#, I);

/// Every pattern of this module, for the `force_all` test (R-3).
pub fn statics() -> Vec<&'static StaticRe> {
    vec![&BASE, &HEAD, &SHARE, &SRCSET, &IN_SET]
}

/// The browser cannot fetch anything: host lookup mapped to "not found", every request sent to an unusable proxy.
pub(crate) const OFFLINE_FLAGS: &[&str] = &[
    "--host-resolver-rules=MAP * ~NOTFOUND",
    "--proxy-server=http://0.0.0.0:0",
    "--proxy-bypass-list=<-loopback>",
    "--disable-background-networking",
    "--disable-component-update",
    "--disable-sync",
    "--disable-extensions",
    "--disable-default-apps",
    "--no-pings",
    "--dns-prefetch-disable",
];
pub(crate) const HEADLESS: &[&str] =
    &["--headless=new", "--disable-gpu", "--no-first-run", "--no-default-browser-check"];

/// `(environment variable, path below it)`; an empty variable name = an absolute path.
const CANDIDATES: &[(&str, &str)] = if cfg!(windows) {
    &[
        ("ProgramFiles(x86)", r"\Microsoft\Edge\Application\msedge.exe"),
        ("ProgramFiles", r"\Microsoft\Edge\Application\msedge.exe"),
        ("ProgramFiles", r"\Google\Chrome\Application\chrome.exe"),
        ("ProgramFiles(x86)", r"\Google\Chrome\Application\chrome.exe"),
        ("LocalAppData", r"\Google\Chrome\Application\chrome.exe"),
    ]
} else if cfg!(target_os = "macos") {
    &[
        ("", "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge"),
        ("", "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"),
        ("", "/Applications/Chromium.app/Contents/MacOS/Chromium"),
    ]
} else {
    &[]
};
const ON_PATH: &[&str] = &[
    "msedge", "microsoft-edge", "microsoft-edge-stable", "google-chrome", "google-chrome-stable", "chromium",
    "chromium-browser", "chrome",
];

/// What Chromium writes to stderr when its sandbox stops it on Linux, and what to tell the user. The kit never adds
/// `--no-sandbox` by itself: a browser that opens files should keep its sandbox.
const REFUSALS: &[(&str, &str)] = &[
    (
        "Running as root without --no-sandbox",
        "the browser refuses to run as root while its sandbox is on; run the command as a normal user, or pass --browser \
         PATH of a browser command that this environment already set up for root (the kit never adds --no-sandbox)",
    ),
    (
        "No usable sandbox",
        "the browser finds no usable sandbox here (a container or AppArmor limit) and stops; pass --browser PATH of a \
         browser command that this environment already set up, or ask its administrator (the kit never adds --no-sandbox)",
    ),
];

fn refusal(stderr: &[u8]) -> Option<&'static str> {
    let err = String::from_utf8_lossy(stderr);
    REFUSALS.iter().find(|(line, _)| err.contains(line)).map(|(_, advice)| *advice)
}

/// Why the browser does not even start here, when it says so itself. Asked only after a render or a print gave nothing.
pub(crate) fn why_no_start(browser: &str, timeout: i64) -> Result<Option<&'static str>, QErr> {
    let profile = TempDir::new("q-render-profile-")?;
    let mut cmd: Vec<String> = [HEADLESS, OFFLINE_FLAGS].concat().iter().map(|s| (*s).to_owned()).collect();
    cmd.extend([profile.profile_flag(), "--dump-dom".to_owned(), "about:blank".to_owned()]);
    let opts = proc::Opts { timeout: seconds(timeout), ..Default::default() };
    Ok(proc::run(Path::new(browser), &cmd, &opts).ok().and_then(|r| refusal(&r.stderr)))
}

/// The exit-3 text when the search found nothing. On Linux it names the two usual reasons.
fn no_browser(linux: bool) -> String {
    let mut m = "no Edge, Chrome or Chromium found. Install one, or pass --browser PATH (or set REPORT_BROWSER).".to_owned();
    if linux {
        m += " A browser that Playwright downloaded is not on PATH: pass its full path with --browser. Chromium refuses to \
              run as root while its sandbox is on: run as a normal user, or pass a browser command that this environment \
              already set up for root (the kit never adds --no-sandbox).";
    }
    m
}

/// Path of the first usable browser: `--browser`, `REPORT_BROWSER`, the usual install paths, then PATH.
/// `Err` = the reason there is none, for the exit-3 line.
pub(crate) fn find_browser(explicit: Option<&str>) -> Result<String, String> {
    let env = std::env::var("REPORT_BROWSER").ok();
    let given = [("--browser", explicit), ("REPORT_BROWSER", env.as_deref())];
    if let Some((from, value)) = given.into_iter().find_map(|(k, v)| Some((k, v.filter(|v| !v.is_empty())?))) {
        if Path::new(value).is_file() {
            return Ok(value.to_owned());
        }
        return Err(format!("{from} names no file: {value}. Give the full path of the browser's executable."));
    }
    search().ok_or_else(|| no_browser(cfg!(target_os = "linux")))
}

fn search() -> Option<String> {
    let installed = CANDIDATES.iter().find_map(|(var, rest)| {
        let base = if var.is_empty() { String::new() } else { std::env::var(var).ok()? };
        Some(format!("{base}{rest}")).filter(|p| Path::new(p).is_file())
    });
    installed.or_else(|| {
        let folder = |p: &Path| fs::normcase(&fs::abspath(p).to_string_lossy());
        let here = folder(Path::new("."));
        let found = ON_PATH.iter().filter_map(|n| proc::which(n));
        // a match in the current folder is ignored
        found.filter(|p| p.parent().is_none_or(|d| folder(d) != here)).map(|p| p.to_string_lossy().into_owned()).next()
    })
}

/// `str(pathlib.Path(s))`: native separators, no empty or `.` parts.
// TODO(qlib): move
pub(crate) fn py_path(s: &str) -> String {
    let sep = if cfg!(windows) { '\\' } else { '/' };
    let s = if cfg!(windows) { s.replace('/', "\\") } else { s.to_owned() };
    let (drive, rest) = match s.get(..2) {
        Some(d) if cfg!(windows) && d.ends_with(':') => s.split_at(2),
        // UNC, or exactly two leading slashes on POSIX: kept
        Some(d) if d.chars().all(|c| c == sep) && s.chars().nth(2) != Some(sep) => s.split_at(1),
        _ => ("", s.as_str()),
    };
    let root = if rest.starts_with(sep) { rest.get(..1).unwrap_or("") } else { "" };
    let parts: Vec<&str> = rest.split(sep).filter(|p| !p.is_empty() && *p != ".").collect();
    let joined = format!("{drive}{root}{}", parts.join(&sep.to_string()));
    if joined.is_empty() { ".".to_owned() } else { joined }
}

/// `pathlib.Path(p).resolve().as_uri()`.
// TODO(qlib): move
pub(crate) fn as_uri(p: &Path) -> String {
    let full = fs::as_posix(&fs::realpath(p));
    let (mut uri, path) = match full.split_at_checked(2) {
        Some((drive, rest)) if cfg!(windows) && drive.ends_with(':') => (format!("file:///{drive}"), rest),
        Some(("//", _)) if cfg!(windows) => ("file:".to_owned(), full.as_str()),
        _ => ("file://".to_owned(), full.as_str()),
    };
    for b in path.bytes() {
        if b.is_ascii_alphanumeric() || b"/_.-~".contains(&b) {
            uri.push(char::from(b));
        } else {
            let _ = write!(uri, "%{b:02X}");
        }
    }
    uri
}

/// `os.path.basename`.
pub(crate) fn basename(p: &str) -> &str {
    p.rsplit(|c| c == '/' || (cfg!(windows) && matches!(c, '\\' | ':'))).next().unwrap_or(p)
}

/// The path when it names an existing `.html` / `.htm` file.
pub(crate) fn local_html(arg: &str) -> Option<&Path> {
    let p = Path::new(arg);
    Some(p).filter(|p| has_ext(p, &["html", "htm"]) && p.is_file())
}

pub(crate) fn has_ext(p: &Path, exts: &[&str]) -> bool {
    p.extension().is_some_and(|e| exts.contains(&e.to_string_lossy().to_lowercase().as_str()))
}

pub(crate) fn seconds(timeout: i64) -> Option<Duration> {
    Some(Duration::from_secs(u64::try_from(timeout).unwrap_or(0)))
}

/// A folder of our own in the system temp folder, removed when it goes out of scope. Browser helper processes may
/// still hold a profile for a moment, so the removal is tried three times.
pub(crate) struct TempDir(PathBuf);

impl TempDir {
    pub(crate) fn new(prefix: &str) -> Result<TempDir, QErr> {
        fs::temp_dir(prefix).map(TempDir)
    }

    pub(crate) fn file(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    /// The flag that makes the browser use this folder as its throw-away profile.
    pub(crate) fn profile_flag(&self) -> String {
        format!("--user-data-dir={}", self.0.display())
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        for wait in [2, 2, 0] {
            let _ = std::fs::remove_dir_all(&self.0);
            if !self.0.exists() {
                return;
            }
            std::thread::sleep(Duration::from_secs(wait));
        }
    }
}

/// The temporary output next to the PDF: a failed run keeps an older file and leaves nothing behind.
struct TempFile(PathBuf);

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

/// Print into a temporary file next to `pdf`, then move it into place. `Ok(Err(message))` = the conversion failed.
pub(crate) fn convert(
    browser: &str, html: &Path, pdf: &Path, timeout: i64, net_log: Option<&str>,
) -> Result<Result<(), String>, QErr> {
    let profile = TempDir::new("report-pdf-")?;
    let stem = pdf.file_stem().unwrap_or_default().to_string_lossy();
    let temp = TempFile(pdf.with_file_name(format!("{stem}.{}.part.pdf", rand::token_hex(4)?)));
    std::fs::File::create_new(&temp.0)?;
    let mut cmd: Vec<String> = HEADLESS.iter().map(|s| (*s).to_owned()).collect();
    // The outline turns h1-h6 (the slide titles of a deck) into PDF bookmarks. A browser too old to know the switch
    // ignores it, as Chromium does with every unknown switch, and prints without bookmarks.
    cmd.extend(["--no-pdf-header-footer", "--generate-pdf-document-outline"].map(str::to_owned));
    cmd.push(profile.profile_flag());
    cmd.extend(OFFLINE_FLAGS.iter().map(|s| (*s).to_owned()));
    cmd.extend(net_log.filter(|n| !n.is_empty()).map(|n| format!("--log-net-log={n}")));
    cmd.extend([format!("--print-to-pdf={}", temp.0.display()), as_uri(html)]);
    let run = match proc::run(Path::new(browser), &cmd, &proc::Opts { timeout: seconds(timeout), ..Default::default() }) {
        Ok(run) if run.timed_out => return Ok(Err(format!("the browser did not finish within {timeout} s"))),
        Ok(run) => run,
        Err(e) => return Ok(Err(format!("the browser could not start: {}", e.msg))),
    };
    let data = std::fs::read(&temp.0).unwrap_or_default();
    if data.is_empty() {
        if let Some(advice) = refusal(&run.stderr) {
            return Ok(Err(advice.to_owned()));
        }
        let err = String::from_utf8_lossy(&run.stderr);
        let tail = text::splitlines(text::strip(&err), false).pop().unwrap_or("no message");
        let code = run.code.unwrap_or(-1);
        return Ok(Err(format!("no PDF was written (exit {code}: {})", text::slice(tail, 0, Some(200)))));
    }
    if !data.starts_with(b"%PDF-") {
        return Ok(Err("the output is not a PDF file".to_owned()));
    }
    std::fs::rename(&temp.0, pdf)?;
    Ok(Ok(()))
}

/// A PNG of `page` at `width` x `height` px, offline, written like a PDF: a failed run keeps an older file. Gives the
/// size of the picture. The browser lays a screenshot out at exactly this width, also below its smallest window.
pub(crate) fn screenshot(
    browser: &str, page: &Path, png: &Path, (width, height): (i64, i64), timeout: i64,
) -> Result<Result<(i64, i64), String>, QErr> {
    let profile = TempDir::new("q-shot-profile-")?;
    let stem = png.file_stem().unwrap_or_default().to_string_lossy();
    let temp = TempFile(png.with_file_name(format!("{stem}.{}.part.png", rand::token_hex(4)?)));
    let mut cmd: Vec<String> = [HEADLESS, OFFLINE_FLAGS].concat().iter().map(|s| (*s).to_owned()).collect();
    cmd.extend(["--hide-scrollbars", "--force-device-scale-factor=1", "--virtual-time-budget=4000"].map(str::to_owned));
    cmd.extend([format!("--window-size={width},{height}"), profile.profile_flag()]);
    cmd.extend([format!("--screenshot={}", temp.0.display()), as_uri(page)]);
    let run = match proc::run(Path::new(browser), &cmd, &proc::Opts { timeout: seconds(timeout), ..Default::default() }) {
        Ok(run) if run.timed_out => return Ok(Err(format!("the browser did not finish within {timeout} s"))),
        Ok(run) => run,
        Err(e) => return Ok(Err(format!("the browser could not start: {}", e.msg))),
    };
    let data = std::fs::read(&temp.0).unwrap_or_default();
    let side = |at: usize| data.get(at..at + 4).and_then(|b| b.try_into().ok()).map(u32::from_be_bytes).map(i64::from);
    let (Some(w), Some(h), true) = (side(16), side(20), data.starts_with(b"\x89PNG")) else {
        return Ok(Err(refusal(&run.stderr).unwrap_or("the browser wrote no PNG").to_owned()));
    };
    std::fs::rename(&temp.0, png)?;
    Ok(Ok((w, h)))
}

/// Load `page` in the browser (a temporary copy, offline, `width` x `height` px) and return the DOM text after its
/// scripts ran; `None` = the browser did not start or did not finish.
pub(crate) fn dump_dom(
    browser: &str, page: &str, size: (i64, i64), extra: &[&str], timeout: i64,
) -> Result<Option<String>, QErr> {
    dump_dom_of(browser, &[("page.html", page.to_owned())], "page.html", size, extra, timeout)
}

/// `dump_dom` of the page `open`, one of `files` in the same temporary folder.
pub(crate) fn dump_dom_of(
    browser: &str, files: &[(&str, String)], open: &str, (width, height): (i64, i64), extra: &[&str], timeout: i64,
) -> Result<Option<String>, QErr> {
    let (work, profile) = (TempDir::new("q-render-")?, TempDir::new("q-render-profile-")?);
    for (name, text) in files {
        fs::write_text_native(&work.file(name), text)?;
    }
    let file = work.file(open);
    let mut cmd: Vec<String> = [HEADLESS, extra, OFFLINE_FLAGS].concat().iter().map(|s| (*s).to_owned()).collect();
    cmd.extend(["--hide-scrollbars", "--virtual-time-budget=4000"].map(str::to_owned));
    cmd.extend([format!("--window-size={width},{height}"), profile.profile_flag(), "--dump-dom".into(), as_uri(&file)]);
    let opts = proc::Opts { timeout: seconds(timeout), ..Default::default() };
    let run = proc::run(Path::new(browser), &cmd, &opts).ok().filter(|r| !r.timed_out);
    Ok(run.map(|r| String::from_utf8_lossy(&r.stdout).into_owned()))
}

/// The JSON a probe script left in attribute `name` of the dumped DOM.
pub(crate) fn probe_result(dom: &str, name: &str) -> Option<Value> {
    let (_, rest) = dom.split_once(&format!("{name}=\""))?;
    pyjson::loads(&html::unesc(rest.split_once('"')?.0)).ok()
}

/// `<base>` for a temporary copy of `source`, unless the page has its own.
pub(crate) fn base_tag(source: &Path, page: &str) -> String {
    if is_match(&BASE, page) {
        return String::new();
    }
    let folder = fs::realpath(source).parent().map(as_uri).unwrap_or_default();
    format!("<base href=\"{}/\">", html::esc(&folder, true))
}

/// `page` for the browser with every `//host/…` as `https://host/…`, which is blocked. In a page that is opened as a file it
/// means `file://host/…`, and Windows opens a connection to that host for it, past every network switch of the browser.
/// An address that a script puts together, or that a linked style sheet holds, is not changed.
pub(crate) fn no_shares(page: &str) -> String {
    let web = |m: &qlib::re::Match<'_>| {
        let host = m.group_str(2);
        // `file:///C:/x`, `file://C:/x`: a file of this machine
        if host.ends_with([':', '|']) || host.eq_ignore_ascii_case("localhost") { m.as_str().to_owned() } else { format!("{}https://{host}", m.group_str(1)) }
    };
    let page = SHARE.get().map_or_else(|| page.to_owned(), |r| r.sub_fn(page, 0, web));
    let set = |m: &qlib::re::Match<'_>| IN_SET.get().map_or_else(|| m.as_str().to_owned(), |r| r.sub_fn(m.as_str(), 0, web));
    SRCSET.get().map_or_else(|| page.clone(), |r| r.sub_fn(&page, 0, set))
}

/// `page` with `script` put before the last `</body>` (at the end when there is none).
pub(crate) fn before_body_end(page: &str, script: &str) -> String {
    let (a, b) = page.split_at(page.to_ascii_lowercase().rfind("</body>").unwrap_or(page.len()));
    format!("{a}{script}{b}")
}

/// `page` with `text` put after the first match of `rx`; `None` when it does not match.
pub(crate) fn insert_after(rx: &StaticRe, page: &str, text: &str) -> Option<String> {
    let end = rx.get()?.search(page)?.end();
    let (a, b) = page.split_at_checked(end)?;
    Some(format!("{a}{text}{b}"))
}

/// The PDF path (`--out`, or the HTML name with `.pdf`); `Err(message)` when it cannot be used.
pub(crate) fn pdf_path(source: &Path, out: Option<&str>, may_exist: bool) -> Result<String, String> {
    let pdf = match out.filter(|o| !o.is_empty()) {
        Some(o) => py_path(o),
        None => py_path(&source.with_extension("pdf").to_string_lossy()),
    };
    if !has_ext(Path::new(&pdf), &["pdf"]) {
        return Err("--out must end with .pdf".to_owned());
    }
    if Path::new(&pdf).exists() && !may_exist {
        return Err(format!("{pdf} exists; use another name or --force"));
    }
    Ok(pdf)
}

/// Create the folder of `pdf`; return the full path to print to.
pub(crate) fn prepare(pdf: &str) -> Result<PathBuf, QErr> {
    let full = fs::abspath(Path::new(pdf));
    if let Some(folder) = full.parent() {
        std::fs::create_dir_all(folder)?;
    }
    Ok(fs::realpath(&full))
}

const USAGE: &str = "q design html-to-pdf [-h] [--out OUT] [--browser BROWSER] [--timeout TIMEOUT] [--force] \
                     [--net-log NET_LOG] REPORT.html";
const SPEC: Spec = Spec::new(
    "q design html-to-pdf",
    &[
        Opt::value("out").help("PDF path (default: same name, .pdf)"),
        Opt::value("browser").help("browser executable (default: search)"),
        Opt::value("timeout").int().help("seconds before giving up (default 120)"),
        Opt::flag("force").help("overwrite an existing PDF"),
        Opt::value("net-log").help("also write the browser's network log (JSON) to this file"),
    ],
    &[Pos::one("REPORT.html").help("the HTML file to print")],
)
.on_error(|m| arg_error(USAGE, m));

/// `q design html-to-pdf …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = args::parse(&SPEC, argv)? else {
        return Ok(0);
    };
    let say = |m: &str| out::line(&format!("html_to_pdf: {m}"));
    let name = py_path(a.pos("REPORT.html").unwrap_or(""));
    let Some(html) = local_html(&name) else {
        say(&format!("input must be an existing .html file: {name}"));
        return Ok(2);
    };
    let pdf = match pdf_path(html, a.value("out"), a.flag("force")) {
        Ok(pdf) => pdf,
        Err(m) => {
            say(&m);
            return Ok(2);
        }
    };
    let Some(page) = read_html(html)? else {
        say(&format!("{name} is not UTF-8 text"));
        return Ok(2);
    };
    let problems = offline_problems(&page)?;
    if !problems.is_empty() {
        for (rule, message) in &problems {
            out::line(&format!("FAIL {rule} {name}: {message}"));
        }
        say(&format!(
            "the HTML loads from the network or holds code ({} finding(s)); fix them, then print again. Nothing was \
             written.",
            problems.len()
        ));
        return Ok(4);
    }
    let browser = match find_browser(a.value("browser")) {
        Ok(browser) => browser,
        Err(why) => {
            say(&format!("{why} Nothing was written."));
            return Ok(3);
        }
    };
    let full = prepare(&pdf)?;
    if let Err(m) = convert(&browser, html, &full, a.int("timeout").unwrap_or(120), a.value("net-log"))? {
        say(&format!("FAILED - {m}"));
        return Ok(1);
    }
    say(&format!("wrote {pdf} ({} bytes) with {}", std::fs::metadata(&full)?.len(), basename(&browser)));
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_compile() {
        assert_eq!(qlib::re::force_all(&statics()), Vec::<String>::new());
    }

    #[test]
    fn python_paths_and_uris() {
        assert_eq!(py_path(""), ".");
        if cfg!(windows) {
            assert_eq!(py_path("C:/a//./b/../x.html"), "C:/a/b/../x.html".replace('/', "\\"));
            assert_eq!(py_path("//srv/s/x"), r"\\srv\s\x");
            assert_eq!(py_path("./a/"), "a");
            assert_eq!(as_uri(Path::new(&"C:/no such é/a#.html".replace('/', "\\"))), "file:///C:/no%20such%20%C3%A9/a%23.html");
        } else {
            assert_eq!(py_path("/a//./b/"), "/a/b");
            assert_eq!(as_uri(Path::new("/no such é/a#.html")), "file:///no%20such%20%C3%A9/a%23.html");
        }
    }

    #[test]
    fn a_page_asks_no_other_machine_for_a_file() {
        for (page, want) in [
            ("<link href=\"//cdn.example.com/a.css\">", "<link href=\"https://cdn.example.com/a.css\">"),
            (r"<img src=\\srv/a.png>", "<img src=https://srv/a.png>"),
            (r"<img src='/\srv/a.png'><base href=' //srv/'>", "<img src='https://srv/a.png'><base href=' https://srv/'>"),
            ("<script src=\"file://srv/a.js\"></script><iframe src=file:////srv/a>", "<script src=\"https://srv/a.js\"></script><iframe src=https://srv/a>"),
            ("p{background:url( '//srv/a.png' )}@import \"//srv/b.css\";", "p{background:url( 'https://srv/a.png' )}@import \"https://srv/b.css\";"),
            ("<img srcset=\"a.png 1x, //srv/b.png 2x\">", "<img srcset=\"a.png 1x, https://srv/b.png 2x\">"),
            ("i.src='//srv/a.png';fetch(\"//srv/x\")", "i.src='https://srv/a.png';fetch(\"https://srv/x\")"),
        ] {
            assert_eq!(no_shares(page), want);
        }
        for same in [
            "<img src=a//b.png><img src=\"https://x/y\"><img src='/a.png'><img src=\"\">", "<img src=file:///x/a.png><img src=file:///C:/a.png><img src=file://localhost/a.png><img src=file://C:/a.png>",
            "x = 1 // src and more\nvar u = 'a' //x", "<p>// một, 二, one</p>", "<img src=data:image/png;base64,//8A/w==>", "<img srcset=\"a.png 1x, b.png 2x\">",
        ] {
            assert_eq!(no_shares(same), same);
        }
    }

    #[test]
    fn why_there_is_no_browser() {
        let linux = no_browser(true);
        for part in ["Playwright", "--browser", "as root", "sandbox", "never adds --no-sandbox"] {
            assert!(linux.contains(part), "{part}");
        }
        assert!(!no_browser(false).contains("root"));
        let missing = "/no/such/browser";
        assert_eq!(
            find_browser(Some(missing)),
            Err(format!("--browser names no file: {missing}. Give the full path of the browser's executable."))
        );
        let err = b"[1:1:ERROR:zygote_host_impl_linux.cc(118)] Running as root without --no-sandbox is not supported.\n#0 0x55";
        assert!(refusal(err).is_some_and(|m| m.contains("normal user")));
        assert!(refusal(b"[1:1:FATAL:zygote_host_impl_linux.cc:128] No usable sandbox! If you").is_some());
        assert_eq!(refusal(b"dbus error"), None);
    }

    /// A stand-in browser: a script that keeps its arguments and does what `body` says.
    #[cfg(unix)]
    fn print_with(body: &str) -> Result<(Result<(), String>, String), QErr> {
        use std::os::unix::fs::PermissionsExt;
        let dir = TempDir::new("q-fake-browser-")?;
        let (browser, html, args) = (dir.file("browser"), dir.file("a.html"), dir.file("args"));
        let script = format!("#!/bin/sh\nprintf '%s\\n' \"$@\" > '{}'\n{body}\n", args.display());
        fs::write_text_lf(&browser, &script)?;
        std::fs::set_permissions(&browser, std::fs::Permissions::from_mode(0o755))?;
        fs::write_text_lf(&html, "<html></html>")?;
        let done = convert(&browser.to_string_lossy(), &html, &dir.file("a.pdf"), 20, None)?;
        Ok((done, std::fs::read_to_string(&args)?))
    }

    #[cfg(unix)]
    #[test]
    fn printing_asks_for_bookmarks_and_explains_a_refusal() -> Result<(), QErr> {
        let write = "for a; do case $a in --print-to-pdf=*) echo %PDF-1.4 > \"${a#*=}\";; esac; done";
        let (done, args) = print_with(write)?;
        assert_eq!(done, Ok(()));
        assert!(args.lines().any(|a| a == "--generate-pdf-document-outline"));
        assert!(!args.contains("--no-sandbox"));
        let (done, _) = print_with("echo 'Running as root without --no-sandbox is not supported.' >&2; exit 1")?;
        assert!(done.is_err_and(|m| m.starts_with("the browser refuses to run as root")));
        let (done, _) = print_with("echo no luck >&2; exit 7")?;
        assert_eq!(done, Err("no PDF was written (exit 7: no luck)".to_owned()));
        Ok(())
    }
}
