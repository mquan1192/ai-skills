//! Which other theme a page can really show, for `q design render-check` (R04). A rule for a dark theme is no theme: a
//! library that the page links has one that the page never uses, and `.dark` is also the name of an ordinary section. So a
//! theme counts when a script of the page sets its mark on <html> or <body>. A mark that only the page's own style names is
//! `idle`: a site around the page may set it, and what is found there is a hint, not a fault.
//!
//! Style sheets and scripts are read only from the folder of the page and below it, see `local_file`.

use crate::report_check::{clean_url, read_html};
use qlib::html::{self, Token};
#[cfg(test)]
use qlib::re::StaticRe;
use qlib::re::flags::{I, M};
use qlib::{re_static, text};
use std::path::{Path, PathBuf};

re_static!(COMMENT, r"/\*[\s\S]*?\*/");
re_static!(JS_LINE, r"^[ \t]*//.*$", M);
// :root[data-theme="dark"], [data-bs-theme=dark], html[theme="dark"]; not .card[data-theme=dark]
re_static!(DARK_ATTR, r#"(?:^|[\s,}(>])(?:(?::root|html|body)[\w.#:-]*)?\[((?:data-)?[\w-]*(?:theme|mode|scheme)[\w-]*)\s*[~^*|]?=\s*["']?([\w-]*dark[\w-]*)["']?\s*\]"#, I);
re_static!(DARK_CLASS, r"(?:^|[\s,}(>])(:root|html|body)?\.(dark(?:-mode|-theme)?|theme-dark|is-dark|mode-dark)(?=[\s,{:.)])");
re_static!(DARK_MEDIA, r#"prefers-color-scheme\s*:\s*(?:dark|light)|light-dark\(|color-scheme(?:\s*:|"\s+content=")\s*(?:light dark|dark light)"#, I);
// <html> or <body> in a script, and the names that a script gives them
re_static!(ROOT, r#"(?:([\w$]+)\s*=\s*)?(?:document\.documentElement|document\.body|(?:document\.querySelector|\$|jQuery)\(\s*(?:["'](?:html|body|:root)["']|document\.(?:documentElement|body))\s*\))"#);
re_static!(SETS, r#"^\??\.(?:(?:setAttribute|attr)\(\s*(["'`]?)([\w-]+)["'`]?\s*,|dataset\.(\w+)\s*=[^=]|dataset\[\s*["']([\w-]+)["']\s*\]\s*=[^=]|(?:classList\.(?:add|toggle|replace|remove)|addClass|toggleClass|removeClass)\(([^)]*)\)|className\s*\+?=([^=][^;\n]*))"#);
re_static!(QUOTED_DARK, r#"["'`]([\w-]*dark[\w-]*)["'`]"#, I);
re_static!(THEME_NAME, r"theme|mode|scheme|appearance", I);

/// Every pattern of this module, for the `force_all` test (R-3).
#[cfg(test)]
fn statics() -> Vec<&'static StaticRe> {
    vec![&COMMENT, &JS_LINE, &DARK_ATTR, &DARK_CLASS, &DARK_MEDIA, &ROOT, &SETS, &QUOTED_DARK, &THEME_NAME]
}

/// How the page names its dark theme: attribute and value, or `class` and the class.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Mark {
    pub name: String,
    pub dark: String,
    /// Nothing in the page sets it.
    pub idle: bool,
}

/// What render-check knows about the themes of a page.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Themes {
    pub mark: Option<Mark>,
    /// The other theme can only be had from the browser: the page follows the system, or a style sheet that was not read may.
    pub ask_browser: bool,
}

/// The file that `href` of a page in `folder` names, when it is an ordinary file with one of `exts` in that folder or below
/// it. Every other address is refused before the disk is asked: on Windows `//server/x` opens a connection to that server.
/// So are `..` out of the folder, an encoded slash, and a link on the disk, which may lead anywhere.
pub(crate) fn local_file(folder: &Path, href: &str, exts: &[&str]) -> Option<PathBuf> {
    let url = clean_url(href);
    let path = decoded(url.split(['?', '#']).next().unwrap_or(""))?;
    if path.starts_with('/') || path.contains(|c: char| matches!(c, '\\' | ':') || c.is_control()) {
        return None;
    }
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => _ = parts.pop()?,
            // Windows leaves out dots and spaces at the end of a name: `.. ` would be `..`
            p if p.ends_with(['.', ' ']) => return None,
            p => parts.push(p),
        }
    }
    let ext = parts.last()?.rsplit_once('.')?.1.to_lowercase();
    if !exts.contains(&ext.as_str()) {
        return None;
    }
    let mut file = folder.to_path_buf();
    for part in parts {
        file.push(part);
        if std::fs::symlink_metadata(&file).ok()?.file_type().is_symlink() {
            return None;
        }
    }
    file.is_file().then_some(file)
}

/// Percent signs taken out once, as a browser does; `None` for a slash or a byte that only the encoding hid.
fn decoded(url: &str) -> Option<String> {
    let mut bytes = Vec::new();
    let mut rest = url.bytes();
    while let Some(b) = rest.next() {
        if b != b'%' {
            bytes.push(b);
            continue;
        }
        let digit = |d: Option<u8>| char::from(d?).to_digit(16);
        let (high, low) = (digit(rest.next())?, digit(rest.next())?);
        let b = u8::try_from(high * 16 + low).ok()?;
        if matches!(b, b'/' | b'\\') {
            return None;
        }
        bytes.push(b);
    }
    String::from_utf8(bytes).ok()
}

/// The parts of a page that say something about its themes.
#[derive(Default)]
struct Parts {
    /// The page's own style, and all that was read.
    own: String,
    css: String,
    script: String,
    tags: Vec<(String, Vec<(String, String)>)>,
    /// A linked style sheet that was not read.
    unread: bool,
}

fn parts(source: &Path, page: &str) -> Parts {
    let (mut all, mut inside) = (Parts::default(), "");
    let folder = source.parent().filter(|f| !f.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let mut moved = false;
    for token in html::tokens(page).unwrap_or_default() {
        match token {
            Token::Start { tag, attrs, self_closing } => {
                let attrs: Vec<(String, String)> = attrs.into_iter().map(|(k, v)| (k, v.unwrap_or_default())).collect();
                let get = |name: &str| attrs.iter().find(|a| a.0 == name).map(|a| a.1.as_str());
                for (_, code) in attrs.iter().filter(|a| a.0.starts_with("on")) {
                    all.script = format!("{}\n{code}\n", all.script);
                }
                // the button or the option that a script reads the name of the theme from
                for (_, v) in attrs.iter().filter(|(k, v)| (k == "value" || k.starts_with("data-")) && v.to_lowercase().contains("dark")) {
                    all.script += &format!("\n\"{v}\"\n");
                }
                moved = moved || (tag == "base" && get("href").is_some());
                let read = |href: &str, exts: &[&str]| {
                    local_file(folder, href, exts).filter(|_| !moved).and_then(|f| read_html(&f).ok().flatten())
                };
                inside = "";
                match tag.as_str() {
                    "style" if !self_closing => inside = "style",
                    "script" => {
                        let kind = get("type").unwrap_or("").to_lowercase();
                        if matches!(kind.as_str(), "" | "module" | "text/javascript" | "application/javascript") {
                            inside = "script";
                            if let Some(code) = get("src").and_then(|s| read(s, &["js", "mjs"])) {
                                all.script += &format!("\n{code}\n");
                            }
                        }
                    }
                    "link" if get("rel").is_none_or(|r| r.to_lowercase().contains("stylesheet")) => {
                        if let Some(href) = get("href") {
                            match read(href, &["css"]) {
                                Some(css) => all.css += &format!("\n{css}\n"),
                                None => all.unread = true,
                            }
                        }
                    }
                    _ => {}
                }
                all.tags.push((tag, attrs));
            }
            Token::Text(s) if inside == "style" => all.own += &s,
            Token::Text(s) if inside == "script" => all.script += &s,
            Token::End(_) => inside = "",
            _ => {}
        }
    }
    let plain = |css: &str| COMMENT.get().map_or_else(|| css.to_owned(), |r| r.sub_fn(css, 0, |_| " ".to_owned()));
    all.own = plain(&all.own);
    all.css = plain(&all.css) + "\n" + &all.own;
    all.script = plain(&all.script);
    all.script = JS_LINE.get().map_or_else(|| all.script.clone(), |r| r.sub_fn(&all.script, 0, |_| String::new()));
    all
}

/// The marks that a style names: attributes, and classes with "is it bound to <html> or <body>".
fn attrs_of(css: &str) -> Vec<(String, String)> {
    let found = DARK_ATTR.get().map(|r| r.find_iter(css)).unwrap_or_default();
    found.iter().map(|m| (m.group_str(1).to_owned(), m.group_str(2).to_owned())).collect()
}

fn classes_of(css: &str) -> Vec<(bool, String)> {
    let found = DARK_CLASS.get().map(|r| r.find_iter(css)).unwrap_or_default();
    found.iter().map(|m| (m.group(1).is_some(), m.group_str(2).to_owned())).collect()
}

/// `themeName` of `dataset` is `data-theme-name`.
fn dashed(name: &str) -> String {
    let mut out = "data-".to_owned();
    for c in name.chars() {
        if c.is_ascii_uppercase() {
            out.push('-');
        }
        out.push(c.to_ascii_lowercase());
    }
    out
}

/// What a script sets on <html> or <body>, and whether a style that was read asks for it.
fn set_by_script(script: &str, css: &str) -> Option<(Mark, bool)> {
    let quoted: Vec<&str> = QUOTED_DARK.get().map(|r| r.find_iter(script)).unwrap_or_default().iter().map(|m| m.group_str(1)).collect();
    let (attrs, classes) = (attrs_of(css), classes_of(css));
    let mark = |name: &str, dark: &str| Some(Mark { name: name.to_owned(), dark: dark.to_owned(), idle: false });
    // the value may stand in another place: `root.dataset.theme = next`
    let value = |name: &str| {
        let known = attrs.iter().find(|a| a.0.eq_ignore_ascii_case(name)).map(|a| a.1.as_str());
        known.or_else(|| quoted.iter().find(|q| **q == "dark").or(quoted.first()).copied()).filter(|_| !quoted.is_empty())
    };
    let judge = |rest: &str| -> Option<Mark> {
        let m = SETS.get()?.search(rest)?;
        if let Some(attr) = m.group(2) {
            // a name in a variable: the one that the style asks for and the script writes
            let literal = m.group(1).is_some_and(|q| !q.is_empty());
            let name = if literal { attr } else { attrs.iter().map(|a| a.0.as_str()).find(|n| script.contains(n))? };
            if literal && name == "class" {
                return quoted.first().and_then(|q| mark("class", q));
            }
            return value(name).filter(|_| is_theme(name)).and_then(|v| mark(name, v));
        }
        if let Some(key) = m.group(3) {
            return value(&dashed(key)).filter(|_| is_theme(key)).and_then(|v| mark(&dashed(key), v));
        }
        if let Some(key) = m.group(4) {
            return value(&dashed(key)).filter(|_| is_theme(key)).and_then(|v| mark(&dashed(key), v));
        }
        let given = m.group(5).or_else(|| m.group(6)).unwrap_or("");
        let own = QUOTED_DARK.get()?.search(given).map(|q| q.group_str(1).to_owned());
        // `classList.toggle(name)`: the class of the style, when the script writes it somewhere
        let other = || classes.iter().map(|c| c.1.clone()).find(|c| quoted.contains(&c.as_str()));
        let open = !given.contains(['"', '\'', '`']);
        own.or_else(|| if open { other() } else { None }).and_then(|c| mark("class", &c))
    };
    let mut found: Vec<Mark> = Vec::new();
    for m in ROOT.get().map(|r| r.find_iter(script)).unwrap_or_default() {
        let rest = script.get(m.end()..).unwrap_or("");
        found.extend(judge(rest));
        let Some(name) = m.group(1).filter(|_| !rest.trim_start().starts_with('.')) else { continue };
        // a name of one letter is used again for something else further on
        let scope = if name.len() < 3 { text::slice(rest, 0, Some(600)) } else { rest };
        for (at, _) in scope.match_indices(name) {
            let before = scope.get(..at).and_then(|s| s.chars().next_back());
            if before.is_none_or(|c| !(c.is_alphanumeric() || matches!(c, '_' | '$' | '.'))) {
                found.extend(judge(scope.get(at + name.len()..).unwrap_or("")));
            }
        }
    }
    // one that a style names comes first
    let known = |m: &&Mark| if m.name == "class" { classes.iter().any(|c| c.1 == m.dark) } else { attrs.iter().any(|a| a.0.eq_ignore_ascii_case(&m.name)) };
    let first = found.iter().find(known).or(found.first())?;
    Some((first.clone(), known(&first)))
}

fn is_theme(name: &str) -> bool {
    THEME_NAME.get().is_some_and(|r| r.is_match(name))
}

/// A mark that nothing sets, but that the page itself prepares: its own style asks <html> or <body> for it.
fn idle(all: &Parts) -> Option<Mark> {
    let is_root = |tag: &str| matches!(tag, "html" | "body");
    let has = |attrs: &[(String, String)], name: &str, value: Option<&str>| {
        attrs.iter().any(|(k, v)| k.eq_ignore_ascii_case(name) && value.is_none_or(|want| v.split_whitespace().any(|w| w == want)))
    };
    // a part of the page that carries the mark: it is the look of that part
    let on_part = |name: &str, dark: &str| all.tags.iter().any(|(tag, attrs)| !is_root(tag) && has(attrs, name, Some(dark)));
    let prepared = |name: &str| all.tags.iter().any(|(tag, attrs)| is_root(tag) && has(attrs, name, None));
    let new = |name: String, dark: String| Mark { name, dark, idle: true };
    let own = attrs_of(&all.own).into_iter().chain(attrs_of(&all.css).into_iter().filter(|a| prepared(&a.0)));
    // the attribute of Bootstrap comes with the library, also when that is pasted into the page
    let attr = own.into_iter().find(|(name, dark)| !name.eq_ignore_ascii_case("data-bs-theme") && !on_part(name, dark));
    attr.map(|(name, dark)| new(name, dark)).or_else(|| {
        let class = classes_of(&all.own).into_iter().find(|(bound, dark)| *bound && !on_part("class", dark));
        class.map(|(_, dark)| new("class".to_owned(), dark))
    })
}

/// The themes of the page `page` that was read from `source`.
pub(crate) fn themes(source: &Path, page: &str) -> Themes {
    let all = parts(source, page);
    let system = DARK_MEDIA.get().is_some_and(|r| r.is_match(&all.css) || r.is_match(page));
    if let Some((mark, known)) = set_by_script(&all.script, &all.css) {
        return Themes { mark: Some(mark), ask_browser: !known && (system || all.unread) };
    }
    if system {
        return Themes { mark: None, ask_browser: true };
    }
    let mark = idle(&all);
    Themes { ask_browser: all.unread && mark.is_none(), mark }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::html_to_pdf::TempDir;
    use qlib::err::QErr;
    use qlib::fs;

    fn of(page: &str) -> String {
        let t = themes(Path::new("/no/such/folder/x.html"), page);
        let mark = t.mark.map(|m| format!("{}={}{}", m.name, m.dark, if m.idle { " idle" } else { "" }));
        mark.unwrap_or_else(|| if t.ask_browser { "browser".to_owned() } else { "-".to_owned() })
    }

    #[test]
    fn a_theme_counts_when_the_page_can_show_it() {
        assert_eq!(qlib::re::force_all(&statics()), Vec::<String>::new());
        const CSS: &str = "<style>body{background:#fff}[data-theme=dark]{--b:#111}html.dark body{background:#111}</style>";
        let cases = [
            // a script sets the mark on <html> or <body>
            (format!("{CSS}<script>document.documentElement.setAttribute('data-theme', on ? 'dark' : 'light')</script>"), "data-theme=dark"),
            (format!("{CSS}<script>const r = document.documentElement; b.onclick = () => {{ r.dataset.theme = r.dataset.theme === 'dark' ? 'light' : 'dark' }}</script>"), "data-theme=dark"),
            (format!("{CSS}<button onclick=\"document.body.classList.toggle('dark')\">切替</button>"), "class=dark"),
            (format!("{CSS}<script>$('html').toggleClass('dark')</script>"), "class=dark"),
            ("<style>[data-mode=dark]{}</style><script>let e=document.documentElement;e.setAttribute(k,\"dark\");var k='data-mode'</script>".into(), "data-mode=dark"),
            ("<style>[data-theme=dark]{}</style><button data-pick=dark>Tối</button><script>document.documentElement.dataset.theme = this.dataset.pick</script>".into(), "data-theme=dark"),
            // the style is out of reach, the script is not
            ("<link rel=stylesheet href=../a.css><script>document.body.classList.add('theme-dark')</script>".into(), "class=theme-dark"),
            // the system, or a style sheet that nobody read
            ("<style>@media (prefers-color-scheme: dark){:root{--b:#111}}:root[data-theme=dark]{--b:#111}</style>".into(), "browser"),
            ("<meta name=\"color-scheme\" content=\"light dark\">".into(), "browser"),
            ("<link rel=stylesheet href=../a.css>".into(), "browser"),
            // prepared by the page, set by nobody
            ("<style>:root[data-theme=\"dark\"]{--b:#111}</style>".into(), "data-theme=dark idle"),
            ("<style>html.dark{--b:#111}</style>".into(), "class=dark idle"),
            // no theme: a part of the page, a pasted library, a comment, another word
            ("<style>.dark{background:#111;color:#fff}</style><section class=\"dark wide\">Chân trang</section>".into(), "-"),
            ("<style>.dark{background:#111}</style><script>const nav=document.querySelector('nav');nav.classList.add('dark');document.body.classList.add('loaded')</script>".into(), "-"),
            ("<style>[data-theme=dark]{background:#111;color:#fff}</style><section data-theme=dark>Phần tối</section>".into(), "-"),
            ("<style>.card[data-theme=dark]{color:#fff}.darken{}.btn-dark{}a.darkblue{}</style>".into(), "-"),
            ("<style>[data-bs-theme=dark]{color:#fff}</style><html data-bs-theme=light>".into(), "-"),
            ("<style>/* html.dark{} [data-theme=dark] */p{color:#111}</style><!-- <style>html.dark{}</style> -->".into(), "-"),
            ("<style>.dark{}</style><script>// document.body.classList.add('dark')\n/* document.body.classList.add('dark') */</script>".into(), "-"),
            ("<style>.dark{}</style><script type=\"text/template\">document.body.classList.add('dark')</script>".into(), "-"),
            ("<p>document.body.classList.add('dark')</p>".into(), "-"),
            ("<style>p{color:#111}</style>".into(), "-"),
        ];
        for (page, want) in cases {
            assert_eq!(of(&page), want, "{page}");
        }
    }

    #[test]
    fn a_page_reads_files_of_its_own_folder_only() -> Result<(), QErr> {
        let dir = TempDir::new("q-theme-")?;
        let site = dir.file("site");
        std::fs::create_dir_all(site.join("css/sâu"))?;
        for name in ["site/a.css", "site/css/b c.css", "site/css/sâu/d.css", "out.css", "site/a.txt"] {
            fs::write_text_lf(&dir.file(name), "[data-bs-theme=dark]{--b:#111}")?;
        }
        fs::write_text_lf(&site.join("app.js"), "document.documentElement.setAttribute('data-bs-theme','dark')")?;
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(dir.file("out.css"), site.join("link.css"))?;
            std::os::unix::fs::symlink(dir.file(""), site.join("up"))?;
        }
        let get = |href: &str| local_file(&site, href, &["css"]);
        for good in ["a.css", "./a.css?v=3#x", " a.css\n", "css/b%20c.css", "css/b c.css", "css/../a.css", "css/s%C3%A2u/d.css", "css//sâu/d.css"] {
            assert!(get(good).is_some(), "{good}");
        }
        let root = fs::as_posix(&dir.file("out.css"));
        let file = format!("file://{root}");
        for bad in [
            "//server/a.css", r"\\server/a.css", r"/\server/a.css", "/\t/server/a.css", "%2F%2Fserver/a.css", "%5C%5Cserver%5Ca.css", "https://x/a.css", "file:a.css", "C:a.css",
            "C:/a.css", "../out.css", "css/../../out.css", "%2e%2e/out.css", "..%2Fout.css", r"..\out.css", r"css\b.css", ".. /out.css", "../site/a.css", "a.css%00", "a%.css", "a.css.", "a.txt",
            "css", "", "..", "link.css", "up/out.css", "up/site/a.css", root.as_str(), file.as_str(),
        ] {
            assert_eq!(get(bad), None, "{bad}");
        }
        // the style and the script of the page together make the theme
        let page = |rest: &str| themes(&site.join("x.html"), &format!("<link rel=stylesheet href=a.css>{rest}"));
        assert_eq!(page(""), Themes::default());
        assert_eq!(page("<script src=app.js></script>").mark, Some(Mark { name: "data-bs-theme".into(), dark: "dark".into(), idle: false }));
        assert_eq!(page("<script src=../site/app.js></script>"), Themes::default());
        Ok(())
    }
}
