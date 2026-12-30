//! QL29-QL31: a page with a dark theme keeps its own colours, and shows the right theme first
//! (references/light-dark-themes.md, R-CO5).
//!
//! What is not reported, because it cannot be known or is no fault:
//! - a fragment, a component, a CSS file: only a whole page can lack the lock (QL29, QL31);
//! - a head that a template or a framework fills from elsewhere; JSX, unless its own head names a dark `color-scheme`;
//! - a page without a sign of a dark theme in the file itself: linked CSS is not opened;
//! - slides and print: their own dark colours alone are no theme. A media query, a switch or `color-scheme` is one;
//! - HTML mail, whose clients need `light dark`;
//! - `color-scheme` in `:where(…)`: the weakest rule, a default of a library that the page replaces.

use super::css::{Rule, Vars, resolve, split_selectors};
use super::markup::{Attr, Element};
use super::rules::Hit;
use super::{Ctx, Lang};
use crate::contrast_gate::ratio;
use crate::report_check::is_match;
use qlib::re::StaticRe;
use qlib::re::flags::{I, S};
use qlib::{re_static, text};

re_static!(MAIL, concat!(
    r"schemas-microsoft-com:(?:vml|office)|<!--\[if [^\]]*\bmso\b|x-apple-disable-message-reformatting|",
    r#"name\s*=\s*["']?supported-color-schemes"#
), I);
re_static!(SCHEME_MEDIA, r"\(\s*prefers-color-scheme\b", I);
re_static!(PRINT_MEDIA, r"^@media\s+(?:only\s+)?print\b", I);
re_static!(PAINTS, r"^(?:--.+|color|background(?:-color|-image)?)$");
// [data-theme="dark"], [data-bs-theme=dark]; :root.dark, html.dark-mode
re_static!(DARK_SEL, concat!(
    r#"\[data-(?:[\w-]+-)?(?:theme|mode|scheme)\s*[~|^$*]?=\s*["']?(?:[\w-]*-)?dark(?![\w])|"#,
    r"(?:^|[\s,])(?:html|:root|body)[^\s,>+~]*\.(?:is-|theme-)?dark(?:-mode|-theme)?(?![\w-])"
), I);
re_static!(DARK_CLASS, r"^\.(?:is-|theme-)?dark(?:-mode|-theme)?$", I);
re_static!(ROOT_SEL, concat!(
    r"^(?:(?:html|:root|:is\(\s*(?:html|:root)\b[^)]*\))(?:[.:#\[][^\s>+~]*)?|",
    r"\[data-(?:[\w-]+-)?(?:theme|mode|scheme)\b[^\]]*\]|\.(?:is-|theme-)?(?:dark|light)(?:-mode|-theme)?)$"
), I);
re_static!(THEME_ATTR, r"^data-(?:[\w-]+-)?(?:theme|mode|scheme)$");
// `theme-btn` is left out: in many site templates it is the plain button of the theme
re_static!(SWITCH, concat!(
    r"(?<![A-Za-z])(?:theme[-_]?(?:toggle|toggler|switch|switcher|picker)|",
    r"(?:dark-?mode|colou?r-?(?:mode|scheme))[-_]?(?:toggle|toggler|switch|switcher|picker|button|btn))(?![a-z])"
), I);
re_static!(SETS_THEME, concat!(
    r"\bdataset\.(?:theme|\w+Theme|colou?rScheme|colou?rMode)\s*=(?!=)|",
    r#"setAttribute\(\s*["'`]data-(?:[\w-]+-)?(?:theme|colou?r-(?:scheme|mode))["'`]|"#,
    r#"(?:documentElement|\bbody|\broot|\bhtml)\.classList\.(?:toggle|add)\(\s*["'`](?:is-|theme-)?dark"#
));
re_static!(READS_CHOICE, r"localStorage|matchMedia|document\.cookie");
re_static!(READS_STORE, r"localStorage\s*(?:\[|\.(?!setItem\b|removeItem\b|clear\b)\w+\b(?!\s*=[^=]))|document\.cookie");
// names that can only mean the colour theme; `theme.js` may also be the script of a shop or blog theme
re_static!(COLOR_SCRIPT, concat!(
    r"^(?:init-?|set-?)?(?:dark-?mode|colou?r-?(?:scheme|mode)|theme-?(?:init|boot|bootstrap|controller|loader|preload))",
    r"(?:[.-](?:min|init|[0-9a-f]{6,}))*\.m?js$"
), I);
re_static!(THEME_SCRIPT, r"^theme(?:[.-](?:min|[0-9a-f]{6,}))*\.m?js$", I);
re_static!(HEAD, r"<head\b[^>]*>(.*?)</head", S | I);
re_static!(HEAD_BLOCKS, r"<(title|script|style)\b[^>]*>.*?</\1\s*>", S | I);
re_static!(NEUTRAL_TAG, concat!(
    r"\{%-?\s*(?:load|if|elif|else|endif|for|endfor|block|endblock|comment|endcomment|set|assign|with|endwith|",
    r"trans|translate)\b.*?%\}"
), S);
re_static!(TAGS, r"<[^>]*>");
re_static!(HEAD_PART, r"<%|<\?|\bth:(?:replace|insert|include)\b|@include\b");
re_static!(TEXT_PART, r"\{\{|\{%|\$\{|%[\w.]+%");
re_static!(HEX, r"^#([0-9a-f]{3,8})$", I);
re_static!(RGB, r"^rgba?\(\s*(\d+)[\s,]+(\d+)[\s,]+(\d+)", I);

pub fn statics() -> Vec<&'static StaticRe> {
    vec![
        &MAIL, &SCHEME_MEDIA, &PRINT_MEDIA, &PAINTS, &DARK_SEL, &DARK_CLASS, &ROOT_SEL, &THEME_ATTR, &SWITCH, &SETS_THEME,
        &READS_CHOICE, &READS_STORE, &COLOR_SCRIPT, &THEME_SCRIPT, &HEAD, &HEAD_BLOCKS, &NEUTRAL_TAG, &TAGS, &HEAD_PART, &TEXT_PART, &HEX,
        &RGB,
    ]
}

pub fn is_mail(raw: &str) -> bool {
    is_match(&MAIL, raw)
}

// ---------------------------------------------------------------------------------------------- the page
fn low(e: &Element, name: &str) -> String {
    e.get(name).map_or_else(String::new, |a| text::strip(&a.value).to_lowercase())
}

/// The `<meta>` elements with this name.
fn metas<'a>(c: &'a Ctx, name: &'a str) -> impl Iterator<Item = &'a Element> {
    c.elements.iter().filter(move |e| e.name == "meta" && low(e, "name") == name)
}

/// The words of a `color-scheme` value.
fn scheme_words(value: &str) -> Vec<String> {
    text::split_ws(value).iter().map(|w| w.to_lowercase()).collect()
}

/// Every `color-scheme` of the root of the page, as `(line, value)`: the meta tag and CSS. A rule that also holds a value
/// with `only` gives that one: the other is the fallback for old browsers.
fn root_schemes(c: &Ctx, vars: &Vars) -> Vec<(usize, String)> {
    let known = |a: &&Attr| !a.dynamic;
    let mut out: Vec<(usize, String)> = metas(c, "color-scheme")
        .filter_map(|e| Some((e.line, e.get("content").filter(known)?.value.clone())))
        .collect();
    let on_root = |r: &&Rule| {
        split_selectors(&r.selector).iter().any(|s| is_match(&ROOT_SEL, s)) && !r.at_stack.iter().any(|p| is_match(&PRINT_MEDIA, p))
    };
    for r in c.rules.iter().filter(on_root) {
        let found = r.decls.iter().filter(|d| d.prop == "color-scheme").map(|d| (d.line, resolve(&d.value, vars)));
        let found: Vec<(usize, String)> = found.collect();
        let locked = found.iter().find(|(_, v)| scheme_words(v).iter().any(|w| w == "only"));
        out.extend(locked.or(found.last()).cloned());
    }
    out
}

/// A colour as RGB from 0 to 1; `None` = not opaque, or not written as hex, `rgb()`, `black` or `white`.
fn rgb(value: &str) -> Option<[f64; 3]> {
    let v = text::strip(value).to_lowercase();
    match v.as_str() {
        "black" => return Some([0.0; 3]),
        "white" => return Some([1.0; 3]),
        _ => {}
    }
    if let Some(m) = RGB.get()?.search(&v).filter(|_| !v.contains('/') && !v.starts_with("rgba")) {
        let part = |i: usize| m.group_str(i).parse::<f64>().ok().map(|n| n / 255.0);
        return Some([part(1)?, part(2)?, part(3)?]);
    }
    let m = HEX.get()?.search(&v)?;
    let hex = m.group_str(1);
    let part = |i: usize| -> Option<f64> {
        let two = match hex.len() {
            3 => hex.get(i..=i)?.repeat(2),
            6 => hex.get(i * 2..i * 2 + 2)?.to_owned(),
            _ => return None,
        };
        u8::from_str_radix(&two, 16).ok().map(|n| f64::from(n) / 255.0)
    };
    Some([part(0)?, part(1)?, part(2)?])
}

/// The page itself is dark: light text on a dark ground, both written on `html`, `:root` or `body`.
fn dark_ground(c: &Ctx, vars: &Vars) -> bool {
    let last = |props: &[&str]| {
        let on_page = |r: &&Rule| {
            r.at_stack.is_empty() && split_selectors(&r.selector).iter().any(|s| matches!(*s, "html" | ":root" | "body"))
        };
        let decls = c.rules.iter().filter(on_page).flat_map(|r| &r.decls).filter(|d| d.is(props));
        decls.filter_map(|d| rgb(&resolve(&d.value, vars))).next_back()
    };
    let white = [1.0; 3];
    matches!((last(&["background", "background-color"]), last(&["color"])),
        (Some(ground), Some(ink)) if ratio(ground, white) > 10.0 && ratio(ink, white) < 3.0)
}

/// A deck or a document for paper: its colours belong to the sheet.
fn sheet(c: &Ctx) -> bool {
    let mark = |e: &Element| {
        let name = low(e, "name");
        e.name == "meta" && (name.starts_with("deck-") || name.starts_with("report-"))
            || text::split_ws(&low(e, "class")).contains(&"reveal")
    };
    c.rules.iter().any(|r| r.selector.starts_with("@page")) || c.elements.iter().any(mark)
}

/// The script of the element is loaded or run after the page may have been painted.
fn late(e: &Element) -> bool {
    low(e, "type") == "module" || (e.get("src").is_some() && (e.get("defer").is_some() || e.get("async").is_some()))
}

/// What stands before the first content of the page: a script there runs before anything is painted.
fn before_content(c: &Ctx) -> &[Element] {
    let quiet = |e: &Element| {
        matches!(e.name.as_str(), "html" | "head" | "body" | "meta" | "title" | "base" | "link" | "style" | "script" | "noscript" | "template")
    };
    let end = c.elements.iter().position(|e| !quiet(e)).unwrap_or(c.elements.len());
    c.elements.get(..end).unwrap_or(&c.elements)
}

/// The file name of a script; empty when it is not known.
fn script_name(e: &Element) -> &str {
    let src = e.get("src").filter(|a| !a.dynamic).map_or("", |a| text::strip(&a.value));
    src.split(['?', '#']).next().and_then(|s| s.rsplit('/').next()).unwrap_or("")
}

/// `theme.js` of this site, not of a shop or blog theme on another host or below `/themes/`.
fn own_theme_script(e: &Element) -> bool {
    let src = low(e, "src");
    is_match(&THEME_SCRIPT, script_name(e)) && !src.contains("//") && !src.contains("/themes/")
}

/// What in this file shows that the page has a dark theme or a theme switch.
fn has_dark(c: &Ctx, vars: &Vars) -> bool {
    let paints = |r: &Rule| r.decls.iter().any(|d| is_match(&PAINTS, &d.prop));
    let by_rule = |r: &Rule| {
        (paints(r) && r.at_stack.iter().any(|p| is_match(&SCHEME_MEDIA, p)))
            || is_match(&DARK_SEL, &r.selector)
            || (r.decls.iter().any(|d| d.prop.starts_with("--"))
                && split_selectors(&r.selector).iter().any(|s| is_match(&DARK_CLASS, s)))
    };
    let by_element = |e: &Element| {
        let media = is_match(&SCHEME_MEDIA, &low(e, "media"));
        let on_root = |a: &Attr| {
            let words = text::split_ws(&a.value);
            let word = |w: &&str| matches!(w.to_lowercase().as_str(), "dark" | "auto" | "system") && is_match(&THEME_ATTR, &a.name);
            let class = |w: &&str| a.name == "class" && is_match(&DARK_CLASS, &format!(".{w}"));
            !a.dynamic && words.iter().any(|w| word(w) || class(w))
        };
        let names = |a: &Attr| {
            a.name == "data-q-theme-switch" || (matches!(a.name.as_str(), "id" | "class") && is_match(&SWITCH, &a.value))
        };
        match e.name.as_str() {
            "link" => media && low(e, "rel").contains("stylesheet"),
            "style" => media,
            "meta" => media && low(e, "name") == "theme-color",
            "script" => is_match(&SETS_THEME, &e.script) || is_match(&COLOR_SCRIPT, script_name(e)),
            "html" | "body" => e.attrs.iter().any(on_root),
            _ => e.attrs.iter().any(|a| names(a) || (a.name.starts_with("on") && is_match(&SETS_THEME, &a.value))),
        }
    };
    root_schemes(c, vars).iter().any(|(_, v)| scheme_words(v).iter().any(|w| w == "dark"))
        || c.rules.iter().any(by_rule)
        || (c.lang == Lang::Html && c.elements.iter().any(by_element))
        || (c.lang == Lang::Html && !sheet(c) && dark_ground(c, vars))
}

/// A template or an include adds elements to the head that this file does not show.
fn head_from_elsewhere(c: &Ctx) -> bool {
    let Some(m) = HEAD.get().and_then(|r| r.search(&c.text)) else { return false };
    let cut = |rx: &StaticRe, s: &str| rx.get().map_or_else(|| s.to_owned(), |r| r.sub_fn(s, 0, |_| " ".to_owned()));
    let head = cut(&HEAD_BLOCKS, m.group_str(1));
    is_match(&HEAD_PART, &head) || is_match(&TEXT_PART, &cut(&TAGS, &cut(&NEUTRAL_TAG, &head)))
}

/// `<html>` of a whole page.
fn page(c: &Ctx) -> Option<&Element> {
    c.elements.iter().find(|e| e.name == "html").filter(|_| !c.mail)
}

// ---------------------------------------------------------------------------------------------- the rules
pub fn ql29(c: &Ctx, vars: &Vars) -> Vec<Hit> {
    let Some(html) = page(c) else { return Vec::new() };
    let locked = match c.lang {
        // a script that adds the meta tag is too late for the extension
        Lang::Html => metas(c, "darkreader-lock").next().is_some() || head_from_elsewhere(c),
        // the head may also be an object (`metadata`)
        _ => c.text.contains("darkreader-lock") || metas(c, "color-scheme").next().is_none(),
    };
    if locked || !has_dark(c, vars) {
        return Vec::new();
    }
    let at = c.elements.iter().find(|e| e.name == "head").unwrap_or(html);
    let m = "the page has its own dark theme or theme switch but no colour lock, so Dark Reader recolours it; add a static \
             <meta name=\"darkreader-lock\"> to <head>, and a color-scheme meta tag with `only light` or `only dark` (R-CO5)";
    vec![(at.line, m.to_owned())]
}

pub fn ql30(c: &Ctx, vars: &Vars) -> Vec<Hit> {
    if c.mail {
        return Vec::new();
    }
    let mut out = Vec::new();
    for (line, value) in root_schemes(c, vars) {
        let words = scheme_words(&value);
        let has = |w: &str| words.iter().any(|x| x == w);
        // plain `light` on a page with one light theme promises nothing about dark
        if has("only") || !(has("dark") || (has("light") && has_dark(c, vars))) {
            continue;
        }
        let m = format!(
            "color-scheme `{}` lets an automatic dark mode of the browser recolour the page; use `only light` or `only \
             dark`, the theme that is shown, in the CSS of the root and in the meta tag (R-CO5)",
            words.join(" ")
        );
        out.push((line, m));
    }
    out
}

pub fn ql31(c: &Ctx, vars: &Vars) -> Vec<Hit> {
    let Some(html) = page(c).filter(|_| c.lang == Lang::Html) else { return Vec::new() };
    let early = before_content(c);
    let scripts = || c.elements.iter().enumerate().filter(|(_, e)| e.name == "script").map(|(i, e)| (e, i >= early.len()));
    let sets = |e: &Element| {
        is_match(&SETS_THEME, &e.script) || is_match(&COLOR_SCRIPT, script_name(e)) || is_match(&THEME_SCRIPT, script_name(e))
    };
    // another script sets the theme in time, or the server writes it into the page
    let in_time = scripts().any(|(e, after)| !after && !late(e) && sets(e));
    let from_server = html.spread || html.attrs.iter().any(|a| a.dynamic && (a.name == "class" || is_match(&THEME_ATTR, &a.name)));
    if in_time || from_server {
        return Vec::new();
    }
    let mut out = Vec::new();
    for (e, _) in scripts().filter(|(e, after)| *after || late(e)) {
        let by_name = is_match(&COLOR_SCRIPT, script_name(e)) || (own_theme_script(e) && has_dark(c, vars));
        // a plain script below the content may only serve the button: it must also read what was stored
        let reads = if late(e) { &READS_CHOICE } else { &READS_STORE };
        let by_code = e.get("src").is_none() && is_match(&SETS_THEME, &e.script) && is_match(reads, &e.script);
        if by_name || by_code {
            let how = ["defer", "async"].iter().find(|a| e.get(a).is_some() && e.get("src").is_some());
            let how = match how {
                Some(attr) => format!("is loaded with {attr}"),
                None if late(e) => "is loaded with type=\"module\"".to_owned(),
                None => "stands after the content".to_owned(),
            };
            let m = format!(
                "the theme script {how}, so the page first shows the wrong theme; make it a plain blocking <script> in \
                 <head>, before the stylesheets (R-CO5)"
            );
            out.push((e.line, m));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::tests::ids;
    use super::*;

    const LOCK: &str = "<meta name=\"darkreader-lock\">";

    fn hits(lang: Lang, src: &str) -> Vec<&'static str> {
        ids(&[(src, lang)]).into_iter().map(|h| h.0).filter(|r| ["QL29", "QL30", "QL31"].contains(r)).collect()
    }

    fn check(rule: Option<&str>, lang: Lang, list: &[&str]) {
        for src in list {
            assert_eq!(hits(lang, src), rule.into_iter().collect::<Vec<_>>(), "{src}");
        }
    }

    /// A whole page with this head.
    fn page(head: &str) -> String {
        format!("<!doctype html>\n<html lang=en>\n<head>\n{head}\n</head><body><p>a</p></body></html>")
    }

    const DARK_HEADS: &[&str] = &[
        "<style>@media (prefers-color-scheme: dark){:root{--bg:#000}}</style>",
        "<style>:root[data-theme=\"dark\"]{--bg:#000}</style>",
        "<style>[data-bs-theme=dark] p{color:#fff}</style>",
        "<style>.dark{--bg:#000}</style>",
        "<style>html.dark-mode p{color:#fff}</style>",
        "<style>body{background:#101923;color:#e6eef5}</style>",
        "<style>:root{--g:rgb(12 13 14);--i:#eee}body{background:var(--g);color:var(--i)}</style>",
        "<link rel=stylesheet href=dark.css media=\"(prefers-color-scheme: dark)\">",
        "<meta name=theme-color content=\"#000\" media=\"(prefers-color-scheme: dark)\">",
        "<meta name=color-scheme content=\"only dark\">",
        "<script>document.documentElement.dataset.theme = localStorage.t || 'light'</script>",
        "<script>const root = document.documentElement; root.classList.toggle('dark', x)</script>",
        "<script src=/js/dark-mode.min.js></script>",
        "{% load static %}{% if a %}<style>.dark{--bg:#000}</style>{% endif %}<title>{{ t }}</title>{% block head %}{% endblock %}",
    ];

    #[test]
    fn a_dark_page_without_the_lock() {
        for head in DARK_HEADS {
            check(Some("QL29"), Lang::Html, &[&page(head)]);
            check(None, Lang::Html, &[&page(&format!("{LOCK}{head}"))]);
        }
        check(Some("QL29"), Lang::Html, &[
            "<html lang=en data-theme=dark><p>a</p>", "<html lang=en class='no-js dark'><p>a</p>",
            "<html lang=en><button id=themeToggle>a</button>", "<html lang=en><div data-q-theme-switch></div>",
            "<html lang=en><button class='btn theme-toggle'>a</button>",
            "<html lang=en><button onclick=\"document.documentElement.dataset.theme='dark'\">a</button>",
            // added by a script: too late
            "<html lang=en data-theme=dark><script>document.head.innerHTML += '<meta name=\"darkreader-lock\">'</script>",
        ]);
        // the line of <head>, else of <html>
        assert_eq!(ids(&[(&page(DARK_HEADS[0]), Lang::Html)]), [("QL29", 3)]);
        assert_eq!(ids(&[("\n<html lang=en data-theme=dark>", Lang::Html)]), [("QL29", 2)]);
    }

    #[test]
    fn pages_that_need_no_lock() {
        for head in [
            // one light theme
            "", "<style>body{background:#fff;color:#111}</style>", "<style>.hero{background:#000;color:#fff}</style>",
            "<style>body{background:#111}main{background:#fff}</style>", "<meta name=color-scheme content=light>",
            "<style>.dark{background:#000;color:#fff}</style>", "<style>@media print{body{background:#000;color:#fff}}</style>",
            // an icon that follows the device, code shown as text
            "<link rel=icon href=d.svg media=\"(prefers-color-scheme: dark)\">",
            "<style>@media (prefers-color-scheme: dark){path{fill:#fff}}</style>", "<script src=/js/theme.js></script>",
            // the head comes from elsewhere
            "{% include 'head.html' %}<style>.dark{--a:#000}</style>", "{{ seo }}<style>.dark{--a:#000}</style>",
            "<%- include('head') %><style>.dark{--a:#000}</style>", "%app.head%<style>.dark{--a:#000}</style>",
            // slides and print
            "<style>@page{size:1280px 720px}body{background:#111;color:#fff}</style>",
            "<meta name=deck-date content=a><style>body{background:#111;color:#fff}</style>",
        ] {
            check(None, Lang::Html, &[&page(head)]);
        }
        check(None, Lang::Html, &[
            "<div data-theme=dark><style>.dark{--a:#000}</style></div>", "<style>@media (prefers-color-scheme: dark){a{color:#fff}}</style>",
            "<html lang=en data-theme=cupcake><nav data-bs-theme=dark>a</nav>",
            "<html lang=en><pre>document.documentElement.dataset.theme = 'dark'</pre>",
            "<html lang=en><a class='theme-btn btn-style-one'>a</a><button class=theme-button>b</button>",
            "<html lang=en><picture><source media=\"(prefers-color-scheme: dark)\" srcset=a.png></picture>",
            "<!-- ui-lint-ignore QL29 -->\n<html lang=en data-theme=dark>",
        ]);
        // a theme of a deck is a theme
        check(Some("QL29"), Lang::Html, &[&page(&format!("<style>@page{{size:A4}}</style>{}", DARK_HEADS[0]))]);
        check(None, Lang::Css, &["@media (prefers-color-scheme: dark){:root{--bg:#000}}"]);
    }

    #[test]
    fn heads_in_jsx() {
        let layout = |head: &str| format!("export default () => <html lang='en'><head>{head}</head><body/></html>");
        let dark = "<meta name='color-scheme' content='only dark'/>";
        check(Some("QL29"), Lang::Jsx, &[&layout(dark)]);
        check(None, Lang::Jsx, &[
            &layout(&format!("{dark}<meta name='darkreader-lock'/>")), &layout("<Meta/>"),
            &format!("export const metadata = {{other: {{'darkreader-lock': ''}}}};\n{}", layout(dark)),
            "x = <ThemeProvider attribute='class' defaultTheme='dark'><App/></ThemeProvider>",
            "export default () => <html lang='en' className='dark'><body>{children}</body></html>",
        ]);
        check(Some("QL30"), Lang::Jsx, &["x = <Head><meta name='color-scheme' content='light dark'/></Head>"]);
        check(None, Lang::Jsx, &["x = <meta name='color-scheme' content={scheme}/>", "x = <iframe style={{colorScheme: 'dark'}}/>"]);
    }

    #[test]
    fn color_scheme_without_only() {
        check(Some("QL30"), Lang::Css, &[
            ":root{color-scheme:light dark}", ":root{color-scheme:dark}", "html{color-scheme:dark light!important}",
            "[data-theme=dark]{color-scheme:dark}", ":root:not([data-theme=light]){color-scheme:dark}", ".dark{color-scheme:dark}",
            "@media (prefers-color-scheme: dark){:root{color-scheme:dark}}", ":root{--s:light dark;color-scheme:var(--s)}",
            "@layer base{html[data-theme=\"dark\"], .x{color-scheme:dark}}", ":root{color-scheme:light}.dark{--bg:#000}",
        ]);
        check(None, Lang::Css, &[
            ":root{color-scheme:only light}[data-theme=dark]{color-scheme:only dark}", ":root{color-scheme:dark only}",
            // the fallback for an old browser, in either order
            ":root{color-scheme:dark;color-scheme:only dark}",
            // one light theme; not the root; the default of a library; not a scheme
            ":root{color-scheme:light}", ".card{color-scheme:dark}", ":root .card{color-scheme:dark}", "iframe{color-scheme:dark}",
            ":where(:root){color-scheme:light dark}", ":host{color-scheme:light dark}", ":root{color-scheme:normal}",
            ":root{color-scheme:var(--s)}", "@media print{:root{color-scheme:light}.dark{--a:#000}}",
            "/* ui-lint-ignore QL30 */\n:root{color-scheme:light dark}",
        ]);
        let meta = |value: &str| page(&format!("{LOCK}<meta name=\"color-scheme\" content=\"{value}\">"));
        for value in ["light dark", "dark light", "dark", "Dark"] {
            check(Some("QL30"), Lang::Html, &[&meta(value)]);
        }
        for value in ["only light", "only dark", "light", "normal", "{{ scheme }}"] {
            check(None, Lang::Html, &[&meta(value)]);
        }
        check(Some("QL30"), Lang::Html, &[
            &page(&format!("{LOCK}<meta name=color-scheme content=light><style>.dark{{--a:#000}}</style>")),
            "<html lang=en style='color-scheme: dark'><meta name=darkreader-lock>",
        ]);
        // mail clients need both values
        check(None, Lang::Html, &[
            "<html lang=en xmlns:v=\"urn:schemas-microsoft-com:vml\"><meta name=color-scheme content='light dark'>",
            "<html lang=en><meta name=supported-color-schemes content='light dark'><style>:root{color-scheme:light dark}</style>",
        ]);
    }

    #[test]
    fn a_theme_script_that_comes_late() {
        let dark = format!("{LOCK}<style>.dark{{--a:#000}}</style>");
        let with = |script: &str| page(&format!("{dark}{script}"));
        for script in [
            "<script src=theme.js defer></script>", "<script async src=\"/js/theme.min.js?v=2\"></script>",
            "<script type=module src=\"./theme.3fa9c1d2.js\"></script>", "<script src=dark-mode.js defer></script>",
            "<script defer src=theme-init.js></script>",
            "<script type=module>document.documentElement.dataset.theme = localStorage.getItem('t') ?? 'light'</script>",
        ] {
            check(Some("QL31"), Lang::Html, &[&with(script)]);
        }
        for script in [
            "<script src=theme.js></script>", "<script src=app.js defer></script>", "<script type=module src=/src/main.tsx></script>",
            // a blocking script has set the theme before
            "<script>document.documentElement.dataset.theme = localStorage.t</script><script src=theme.js defer></script>",
            "<script src=theme-init.js></script><script src=theme.js defer></script>",
            // the script of the button; a shop or blog theme; a module that only reacts to a click
            "<script src=theme-toggle.js defer></script>", "<script src=theme-reveal.js defer></script>",
            "<script src=\"{{ 'theme.js' | asset_url }}\" defer></script>", "<script src=/wp-content/themes/a/theme.js defer></script>",
            "<script src=https://cdn.example.com/s/theme.js defer></script>",
            "<script type=module>b.onclick = () => { document.documentElement.dataset.theme = 'dark' }</script>",
            "<!-- ui-lint-ignore QL31 --><script src=theme.js defer></script>",
        ] {
            check(None, Lang::Html, &[&with(script)]);
        }
        // below the content: too late as well, also when a click handler there sets the theme
        let below = |head: &str, body: &str| format!("<html lang=en><head>{dark}{head}</head><body><p>a</p>{body}</body></html>");
        let click = "<script>b.onclick = () => { document.documentElement.dataset.theme = 'dark'; localStorage.setItem('t', 'dark') }</script>";
        for (head, body) in [
            ("", "<script src=theme.js></script>"),
            ("", "<script>document.documentElement.dataset.theme = localStorage.getItem('t') || 'light'</script>"),
            ("<script src=theme-init.js defer></script>", click),
        ] {
            check(Some("QL31"), Lang::Html, &[&below(head, body)]);
        }
        check(None, Lang::Html, &[
            &below("", click), &below("<script src=theme-init.js></script>", "<script src=theme.js></script>"),
            &format!("<html lang=en><head>{dark}</head><body><script src=theme.js></script><p>a</p></body></html>"),
            &page("<script src=theme.js defer></script>"), "<script src=dark-mode.js defer></script>",
            "<html lang=en data-theme=\"{{ theme }}\"><meta name=darkreader-lock><script src=dark-mode.js defer></script>",
        ]);
    }
}
