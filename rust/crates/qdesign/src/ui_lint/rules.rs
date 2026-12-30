//! The rules of ui-lint. Every check returns `(line, message)` pairs; the driver removes duplicates and ignored lines.

use super::css::{Decl, Kind, Rule, Vars, blank, float, font_size, pieces, resolve, split_selectors, split_top};
use super::{Ctx, Lang, a11y, line_of, theme};
use crate::html_to_pdf::basename;
use crate::report_check::is_match;
use qlib::num::{fmt_g, round_n};
use qlib::re::flags::{I, S};
use qlib::re::{Match, StaticRe};
use qlib::{re_static, text};
use std::collections::HashSet;

pub type Hit = (usize, String);
type Check = fn(&Ctx, &Vars) -> Vec<Hit>;

pub const CHECKS: &[(&str, Check)] = &[
    ("QL01", ql01), ("QL02", ql02), ("QL03", ql03), ("QL04", ql04), ("QL05", ql05), ("QL06", ql06), ("QL07", ql07),
    ("QL08", ql08), ("QL09", ql09), ("QL10", ql10), ("QL11", ql11), ("QL12", ql12), ("QL13", ql13), ("QL14", ql14),
    ("QL15", ql15), ("QL16", ql16), ("QL17", ql17), ("QL18", ql18), ("QL19", ql19), ("QL20", ql20), ("QL21", ql21),
    ("QL23", ql23), ("QL24", ql24), ("QL25", ql25), ("QL26", a11y::ql26), ("QL27", a11y::ql27), ("QL28", a11y::ql28),
    ("QL29", theme::ql29), ("QL30", theme::ql30), ("QL31", theme::ql31),
];

const MIN_FONT_PX: f64 = 12.0;
const MIN_INPUT_PX: f64 = 16.0;
const MAX_BLUR_PX: f64 = 30.0;
const MAX_BACKDROPS: usize = 3;
const FIELD_TAGS: &[&str] = &["input", "select", "textarea"];
const VOID_TAGS: &[&str] = &[
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source", "track", "wbr",
];
const TIMING_KW: &[&str] = &[
    "ease", "ease-in", "ease-out", "ease-in-out", "linear", "step-start", "step-end", "normal", "allow-discrete",
];
const TRANSITION: &[&str] = &["transition", "-webkit-transition"];
const TRANSITION_PROPERTY: &[&str] = &["transition-property", "-webkit-transition-property"];
const ANIMATION_COUNT: &[&str] = &["animation", "-webkit-animation", "animation-iteration-count"];
const FONT: &[&str] = &["font", "font-size"];

macro_rules! patterns {
    ($($name:ident = $pat:expr $(, $flags:expr)?;)+) => {
        $(re_static!($name, $pat $(, $flags)?);)+
        pub fn statics() -> Vec<&'static StaticRe> {
            vec![$(&$name),+]
        }
    };
}

patterns! {
    TIME = r"^[+-]?(\d*\.?\d+)(ms|s)$";
    LAYOUT = concat!(
        r"^(width|height|min-width|min-height|max-width|max-height|top|right|bottom|left|inset(-[a-z-]+)?|",
        r"margin(-[a-z-]+)?|padding(-[a-z-]+)?|border(-(top|right|bottom|left|inline|block)(-(start|end))?)?-width|",
        r"font-size|line-height|gap|row-gap|column-gap|flex-basis|(min-|max-)?(inline|block)-size)$"
    );
    ALL_PROPERTY = r"(^|,)\s*all\s*(,|$)", I;
    TW_TRANSITION_ALL = r"(?<![\w-])transition-all(?![\w-])";
    JS_TRANSITION_ALL = r#"\btransition\s*:\s*['"`]\s*all\b"#;
    TW_TRANSITION = r"(?<![\w-])transition-\[([a-z-]+)(?:,[a-z-]+)*\]";
    NONE_OUTLINE = r"^(none|0|0px|0 none|none 0|transparent)(\s|$)", I;
    STATE_PSEUDO = r":(focus-visible|focus-within|focus|active|hover)\b";
    EMPTY_NOT = r":not\(\s*\)";
    CLASS_LIST = r#"class(?:Name)?\s*=\s*(?:"([^"]*)"|'([^']*)'|\{\s*[`'"]([^`'"]*)[`'"]\s*\})"#;
    CLASS_LIST_I = r#"class(?:Name)?\s*=\s*(?:"([^"]*)"|'([^']*)'|\{\s*[`'"]([^`'"]*)[`'"]\s*\})"#, I;
    TW_OUTLINE_NONE = r"(?<![\w:-])outline-none(?![\w-])";
    JS_OUTLINE = r#"\boutline\s*:\s*(?:['"]none['"]|0\b)"#;
    COLOR_PROP = concat!(
        r"^(color|background|background-color|background-image|border|border-[a-z-]*|outline|outline-color|",
        r"fill|stroke|box-shadow|text-shadow|caret-color|accent-color|text-decoration|",
        r"text-decoration-color|column-rule|column-rule-color|scrollbar-color)$"
    );
    COLOR_LIT = concat!(
        r"(?<![\w&-])#(?:[0-9a-fA-F]{8}|[0-9a-fA-F]{6}|[0-9a-fA-F]{4}|[0-9a-fA-F]{3})(?![\w-])",
        r"|\b(?:rgba?|hsla?|hwb|lab|lch|oklab|oklch)\([^()]*\)"
    ), I;
    CSS_URL = r"url\([^)]*\)";
    VW = r"(?<![\w.])100[dsl]?vw\b";
    VW_PROP = concat!(
        r"^(width|min-width|max-width|inline-size|min-inline-size|max-inline-size|flex-basis|left|right|",
        r"inset(-inline)?)$"
    );
    CSS_MIN = r"\bmin\(";
    TW_SCREEN_W = r"(?<![\w:-])(?:min-|max-)?w-(?:screen|\[100vw\])(?![\w-])";
    JS_VW = r#"\b(?:width|minWidth|maxWidth)\s*:\s*['"`]100vw['"`]"#;
    INTERACTIVE = concat!(
        r"(?:^|[\s>+~,(])(?:a|button|input|select|textarea|summary)(?![\w-])",
        r#"|\[role=["']?button|\.[\w-]*(?:btn|button|link|tab|chip|menu-item)[\w-]*"#
    ), I;
    FOCUS = r":focus(?:-visible)?\b";
    SUPPORTS_BACKDROP = r"@supports[^{]*backdrop-filter", I;
    JS_BACKDROP = r"\bbackdropFilter\s*:";
    JS_WEBKIT_BACKDROP = r"WebkitBackdropFilter|-webkit-backdrop-filter";
    BLUR = r"blur\(\s*([\d.]+)(px|rem|em)\s*\)", I;
    TW_BLUR = r"(?<![\w-])backdrop-blur-(2xl|3xl)(?![\w-])";
    TW_BLUR_PX = r"(?<![\w-])backdrop-blur-\[([\d.]+)(px|rem)\]";
    JS_FILTER = r#"\b(?:backdropFilter|WebkitBackdropFilter|filter)\s*:\s*['"`]([^'"`]*)['"`]"#;
    TW_BACKDROP = r"(?<![\w-])backdrop-blur(?:-(?!none)[\w\[\].]+)?(?![\w-])";
    TW_ANIMATE = r"(?<![\w:-])animate-(?:spin|ping|pulse|bounce|\[)";
    JS_ANIMATION = r#"\banimation\s*:\s*['"`](?!none)"#;
    REDUCED_MOTION = r"prefers-reduced-motion|useReducedMotion|motion-reduce:|motion-safe:";
    STATE_SEL = concat!(
        r":(hover|focus|focus-visible|focus-within|active|checked|target)\b|\[aria-busy|",
        r"\[data-(loading|playing|active|state|animat|open)|",
        r"\.(is-)?(loading|playing|animating|active|open|busy|running)\b|\[open\]"
    ), I;
    TW_WILL_CHANGE = r"(?<![\w:-])will-change-(?!auto)(\w+)";
    JS_WILL_CHANGE = r#"\bwillChange\s*:\s*['"`](?!auto)"#;
    TW_TEXT_PX = r"(?<![\w-])text-\[(\d*\.?\d+)(px|rem)\]";
    JS_FONT_SIZE = r#"\bfontSize\s*:\s*(?:['"`]?(\d*\.?\d+)(px|rem)?['"`]?)(?=\s*[,}\n])"#;
    HERO = r"hero", I;
    VH_SKIP = r"^(animation-range|view-timeline|scroll-timeline|timeline-scope)", I;
    MARQUEE = r"marquee|ticker", I;
    VH = r"(?<![\w.])100vh\b";
    VH_TWIN = r"\b\d*\.?\d+[dsl]vh\b";
    VH_CONTEXT = r"[dsl]vh", I;
    TW_SCREEN_H = r"(?<![\w:-])(?:min-|max-)?h-screen(?![\w-])";
    TW_DVH = r"h-(?:dvh|svh|lvh)";
    JS_VH = r#"\b(?:height|minHeight|maxHeight)\s*:\s*['"`]100vh['"`]"#;
    FIELD_SEL = r"(?:^|[\s>+~,(])(?:input|textarea|select)(?![\w-])";
    NON_TEXT_TYPE = r#"\[type=["']?(checkbox|radio|range|color|file|image|button|submit|reset)"#, I;
    FIELD_TAG = r"<(input|textarea|select)\b([^>]*)>", S | I;
    TW_SMALL_TEXT = r"(?<![\w:-])text-(?:xs|sm)(?![\w-])";
    HOVER_MEDIA = r"\(\s*(any-)?hover\s*:\s*hover\s*\)", I;
    NO_SCALE = r"user-scalable\s*=\s*(?:no|0)\b", I;
    MAX_SCALE = r"maximum-scale\s*=\s*1(?:\.0+)?(?![\d.])", I;
    JS_NO_SCALE = r#"\buserScalable\s*:\s*(?:false|['"]no['"])"#;
    JS_MAX_SCALE = r"\bmaximumScale\s*:\s*1(?![\d.])";
    VISIBILITY = r"IntersectionObserver|visibilitychange|document\.hidden|animationPlayState";
    INFINITE = r"\binfinite\b", I;
    TAG = r#"<(/?)([A-Za-z][\w:-]*)((?:"[^"]*"|'[^']*'|\{(?:[^{}]|\{[^{}]*\})*\}|[^>"'{])*)>"#, S;
    HERO_ATTR = r#"(?:class(?:Name)?|id)\s*=\s*["'{`][^"'}`]*\bhero"#, I;
    CODE_BLOCK = r"(<(?:script|style)\b[^>]*>)(.*?)(</(?:script|style)\s*>)", S | I;
    LAZY = r#"(?<![\w-])loading\s*=\s*\{?\s*["'`]?lazy"#, I;
    HAS_RATIO = r"aspect-ratio|(?<![\w-])aspect-|(?<![\w-])fill(?![\w-])", I;
    WIDTH_ATTR = r"(?<![\w-])width\s*=", I;
    HEIGHT_ATTR = r"(?<![\w-])height\s*=", I;
    AUTOPLAY = r"(?<![\w-])autoplay(?![\w-])", I;
    AUTOPLAY_OFF = r#"autoplay\s*=\s*\{?\s*['"]?false"#, I;
    MUTED = r"(?<![\w-])muted(?![\w-])", I;
    PLAYSINLINE = r"(?<![\w-])playsinline(?![\w-])", I;
    GUARD = r"\.q-js|\.is-[\w-]+|\[data-|\[hidden|\[aria-|:hover|:focus|:active|:checked|:target|::|:disabled", I;
    NOT_PSEUDO = r":not\([^)]*\)", I;
    ZERO = r"^0(?:\.0+)?$";
    SCROLL = r#"addEventListener\s*\(\s*['"`]scroll['"`]|\.on\(\s*['"]scroll['"]|(?<![\w-])onscroll\s*="#;
    PAUSE_SEL = r"marquee|ticker|is-paused|\[data-paused", I;
    PAUSE_STATE = r":hover|:focus-within|\.is-paused|\[data-paused", I;
    COMPOUND_TAG = r"^[a-zA-Z][\w-]*";
    COMPOUND_REST = r"\[[^\]]*\]|:not\([^)]*\)|::?[\w-]+(?:\([^)]*\))?";
    COMPOUND_CLASS = r"\.(-?[_a-zA-Z][\w-]*)";
    SIZE16_FONT = r"(?<![\w./-])(\d*\.?\d+)(px|rem|em)(?![\w%])";
    SIZE16 = r"^(?:clamp\(\s*)?(\d*\.?\d+)(px|rem|em)\b";
}

// ---------------------------------------------------------------------------------------------- helpers
fn all<'a>(rx: &'static StaticRe, s: &'a str) -> Vec<Match<'a>> {
    rx.get().map(|r| r.find_iter(s)).unwrap_or_default()
}

fn first<'a>(rx: &'static StaticRe, s: &'a str) -> Option<Match<'a>> {
    rx.get()?.search(s)
}

fn sub(rx: &StaticRe, s: &str) -> String {
    rx.get().map_or_else(|| s.to_owned(), |r| r.sub_fn(s, 0, |_| String::new()))
}

/// The first capture group that took part in the match.
fn group<'a>(m: &Match<'a>) -> &'a str {
    m.groups().into_iter().flatten().next().unwrap_or("")
}

impl Ctx {
    /// Text rules on class lists and markup do not run on CSS files.
    fn markup(&self) -> bool {
        self.lang != Lang::Css
    }

    fn jsx(&self) -> bool {
        self.lang == Lang::Jsx
    }

    fn decls(&self) -> impl Iterator<Item = (&Rule, &Decl)> {
        self.rules.iter().flat_map(|r| r.decls.iter().map(move |d| (r, d)))
    }

    /// A finding for every match of `rx` in the text.
    fn each(&self, on: bool, rx: &'static StaticRe, message: &str, out: &mut Vec<Hit>) {
        if on {
            out.extend(all(rx, &self.text).iter().map(|m| (self.line(m.start()), message.to_owned())));
        }
    }

    /// `(line, class list)` of every class attribute.
    fn class_lists(&self) -> Vec<(usize, &str)> {
        let found = if self.markup() { all(&CLASS_LIST, &self.text) } else { Vec::new() };
        found.iter().map(|m| (self.line(m.start()), group(m))).collect()
    }
}

fn in_context(r: &Rule, rx: &StaticRe) -> bool {
    r.at_stack.iter().any(|p| is_match(rx, p))
}

fn cut(s: &str, n: isize) -> &str {
    text::slice(s, 0, Some(n))
}

/// The value as messages show it.
fn shown(d: &Decl, n: isize) -> &str {
    cut(text::strip(&d.value), n)
}

fn px_text(px: f64) -> String {
    fmt_g(round_n(px, 2))
}

fn px_of(m: &Match, number: usize, unit: usize) -> f64 {
    float(m.group_str(number)) * if m.group_str(unit) == "rem" { 16.0 } else { 1.0 }
}

fn too_small(px: f64, floor: f64) -> bool {
    0.0 < px && px < floor
}

fn is_layout(name: &str) -> bool {
    is_match(&LAYOUT, name)
}

/// The items of a transition value, each as its words.
fn transition_items(value: &str) -> Vec<Vec<String>> {
    let words = |part| pieces(part, &['('], &[')'], text::is_space);
    split_top(value, ',').into_iter().map(words).filter(|w| !w.is_empty()).collect()
}

/// The property names in one transition item; empty = none named, `None` = not known (`var()`).
fn transition_props(words: &[String]) -> Option<Vec<String>> {
    let (mut names, mut unknown) = (Vec::new(), false);
    for w in words {
        let low = w.to_lowercase();
        let starts = |list: &[&str]| list.iter().any(|p| low.starts_with(p));
        if is_match(&TIME, &low)
            || TIMING_KW.contains(&low.as_str())
            || starts(&["cubic-bezier(", "steps(", "linear("])
        {
            continue;
        }
        if starts(&["var(", "calc("]) {
            unknown = true;
        } else {
            names.push(low);
        }
    }
    (!names.is_empty() || !unknown).then_some(names)
}

// ---------------------------------------------------------------------------------------------- effects
fn ql01(c: &Ctx, vars: &Vars) -> Vec<Hit> {
    let mut out = Vec::new();
    for (r, d) in c.decls() {
        if d.is(TRANSITION) {
            let v = resolve(&d.value, vars);
            let v = text::strip(&v);
            if ["none", "inherit", "initial", "unset", "revert"].contains(&v.to_lowercase().as_str()) {
                continue;
            }
            for words in transition_items(v) {
                let Some(names) = transition_props(&words) else { continue };
                let timed = |w: &String| first(&TIME, &w.to_lowercase()).is_some_and(|m| float(m.group_str(1)) != 0.0);
                if names.iter().any(|n| n == "all") {
                    let m = format!("`transition: all` in {} animates every property; list the properties", r.label());
                    out.push((d.line, m));
                } else if names.is_empty() && words.iter().any(timed) {
                    let m = format!(
                        "transition without a property name defaults to `all` in {}; list the properties",
                        r.label()
                    );
                    out.push((d.line, m));
                }
            }
        } else if d.is(TRANSITION_PROPERTY) && is_match(&ALL_PROPERTY, &d.value) {
            out.push((d.line, format!("`transition-property: all` in {}; list the properties", r.label())));
        }
    }
    let m = "Tailwind `transition-all`; use transition-colors / transition-opacity / transition-transform";
    c.each(c.markup(), &TW_TRANSITION_ALL, m, &mut out);
    c.each(c.jsx(), &JS_TRANSITION_ALL, "style object `transition: 'all ...'`; list the properties", &mut out);
    out
}

fn ql02(c: &Ctx, vars: &Vars) -> Vec<Hit> {
    let mut out = Vec::new();
    for (r, d) in c.decls() {
        if d.is(TRANSITION) {
            for words in transition_items(&resolve(&d.value, vars)) {
                for name in transition_props(&words).unwrap_or_default().iter().filter(|n| is_layout(n)) {
                    let place = r.label();
                    let m = format!("transition on layout property `{name}` in {place}; animate transform / opacity");
                    out.push((d.line, m));
                }
            }
        } else if d.is(TRANSITION_PROPERTY) {
            for name in split_top(&d.value, ',').into_iter().map(text::strip) {
                if is_layout(&name.to_lowercase()) {
                    let m = format!("transition-property `{name}` in {} is a layout property", r.label());
                    out.push((d.line, m));
                }
            }
        } else if r.kind == Kind::Frame && is_layout(&d.prop) {
            let name = if r.parent.is_empty() { "?" } else { &r.parent };
            out.push((d.line, format!("@keyframes {name} animates layout property `{}`", d.prop)));
        }
    }
    if c.markup() {
        for m in all(&TW_TRANSITION, &c.text).iter().filter(|m| is_layout(m.group_str(1))) {
            let message = format!("Tailwind transition on layout property `{}`", m.group_str(1));
            out.push((c.line(m.start()), message));
        }
    }
    out
}

/// The selector without its state pseudo-classes.
fn focus_base(sel: &str) -> String {
    let s = sub(&EMPTY_NOT, &sub(&STATE_PSEUDO, sel));
    let s = text::split_ws(&s).join(" ");
    if s.is_empty() { "*".to_owned() } else { s }
}

fn no_outline(d: &Decl) -> bool {
    is_match(&NONE_OUTLINE, text::strip(&d.value))
}

fn ql03(c: &Ctx, _: &Vars) -> Vec<Hit> {
    const RING: &[&str] = &[
        "outline", "outline-width", "outline-color", "box-shadow", "border-color", "border", "background",
        "background-color",
    ];
    let mut out = Vec::new();
    let mut covered: HashSet<String> = HashSet::new();
    for r in c.rules.iter().filter(|r| r.decls.iter().any(|d| d.is(RING) && !no_outline(d))) {
        for sel in split_selectors(&r.selector) {
            if let Some((before, _)) = sel.split_once(":focus-visible")
                && !text::slice(before, -5, None).contains("not(")
            {
                covered.insert(focus_base(sel));
            }
        }
    }
    if !["*", "html", "body", ":root"].iter().any(|b| covered.contains(*b)) {
        for (r, d) in c.decls().filter(|(_, d)| d.is(&["outline", "outline-style", "outline-width"]) && no_outline(d)) {
            let mut sels = split_selectors(&r.selector);
            if sels.is_empty() {
                sels.push(&r.selector);
            }
            let open = sels.iter().find(|s| !s.contains(":focus-visible") && !covered.contains(&focus_base(s)));
            if let Some(s) = open {
                let s = cut(s, 60);
                let m = format!("outline removed on `{s}` and no `:focus-visible` style for it in this file");
                out.push((d.line, m));
            }
        }
    }
    for (line, cls) in c.class_lists() {
        if is_match(&TW_OUTLINE_NONE, cls) && !cls.contains("focus-visible:") {
            let m = "Tailwind `outline-none` with no `focus-visible:` ring in the same class list";
            out.push((line, m.to_owned()));
        }
    }
    let m = "style object removes outline and the file has no `focus-visible` style";
    c.each(c.jsx() && !c.text.contains("focus-visible"), &JS_OUTLINE, m, &mut out);
    out
}

fn backdrop(r: &Rule) -> Option<&Decl> {
    r.decls.iter().find(|d| d.prop == "backdrop-filter" && d.low() != "none")
}

fn ql04(c: &Ctx, _: &Vars) -> Vec<Hit> {
    let mut out = Vec::new();
    for r in &c.rules {
        let Some(d) = backdrop(r) else { continue };
        let mut problems = Vec::new();
        if !in_context(r, &SUPPORTS_BACKDROP) {
            problems.push(
                "not inside `@supports ((backdrop-filter: blur(1px)) or (-webkit-backdrop-filter: blur(1px)))`",
            );
        }
        if !r.decls.iter().any(|d| d.prop == "-webkit-backdrop-filter") {
            problems.push("no `-webkit-backdrop-filter` next to it (Safari before 18)");
        }
        if !problems.is_empty() {
            out.push((d.line, format!("backdrop-filter in {}: {}", r.label(), problems.join("; "))));
        }
    }
    if c.jsx()
        && !is_match(&JS_WEBKIT_BACKDROP, &c.text)
        && let Some(m) = first(&JS_BACKDROP, &c.text)
    {
        let message = "style object sets backdropFilter without WebkitBackdropFilter (Safari before 18)";
        out.push((c.line(m.start()), message.to_owned()));
    }
    out
}

fn blurs(s: &str) -> Vec<(String, f64)> {
    let px = |m: &Match| float(m.group_str(1)) * if m.group_str(2).eq_ignore_ascii_case("px") { 1.0 } else { 16.0 };
    let found = all(&BLUR, s);
    found.iter().map(|m| (format!("{}{}", m.group_str(1), m.group_str(2)), px(m))).filter(|b| b.1 > MAX_BLUR_PX).collect()
}

fn ql05(c: &Ctx, vars: &Vars) -> Vec<Hit> {
    let mut out = Vec::new();
    let filters = ["backdrop-filter", "-webkit-backdrop-filter", "filter", "-webkit-filter"];
    for (r, d) in c.decls().filter(|(_, d)| d.is(&filters)) {
        if let Some((size, _)) = blurs(&resolve(&d.value, vars)).first() {
            out.push((d.line, format!("blur({size}) in {} is above {MAX_BLUR_PX}px", r.label())));
        }
    }
    if c.markup() {
        for m in all(&TW_BLUR, &c.text) {
            let (name, px) = (m.group_str(1), if m.group_str(1) == "2xl" { 40 } else { 64 });
            let message = format!("Tailwind backdrop-blur-{name} is {px}px, above {MAX_BLUR_PX}px");
            out.push((c.line(m.start()), message));
        }
        for m in all(&TW_BLUR_PX, &c.text).iter().filter(|m| px_of(m, 1, 2) > MAX_BLUR_PX) {
            let size = format!("{}{}", m.group_str(1), m.group_str(2));
            out.push((c.line(m.start()), format!("Tailwind backdrop-blur-[{size}] is above {MAX_BLUR_PX}px")));
        }
    }
    if c.jsx() {
        for m in all(&JS_FILTER, &c.text) {
            for (size, _) in blurs(m.group_str(1)) {
                out.push((c.line(m.start()), format!("style object blur({size}) is above {MAX_BLUR_PX}px")));
            }
        }
    }
    out
}

fn ql06(c: &Ctx, _: &Vars) -> Vec<Hit> {
    let mut hits: Vec<Hit> = c.rules.iter().filter_map(backdrop).map(|d| (d.line, String::new())).collect();
    c.each(c.markup(), &TW_BACKDROP, "", &mut hits);
    c.each(c.jsx(), &JS_BACKDROP, "", &mut hits);
    hits.sort();
    let Some((line, _)) = hits.get(MAX_BACKDROPS) else { return Vec::new() };
    let m = format!(
        "{} backdrop-filter declarations in this file (limit {MAX_BACKDROPS} on one page); lower the glass level on some",
        hits.len()
    );
    vec![(*line, m)]
}

fn ql07(c: &Ctx, _: &Vars) -> Vec<Hit> {
    let moving = |d: &Decl| {
        let v = d.low();
        !v.is_empty() && !v.starts_with("none") && !["inherit", "initial", "unset", "revert"].contains(&v.as_str())
    };
    let animated = c.decls().filter(|(_, d)| d.is(&["animation", "-webkit-animation", "animation-name"]) && moving(d));
    let mut hits: Vec<Hit> = animated.map(|(_, d)| (d.line, String::new())).collect();
    c.each(c.markup(), &TW_ANIMATE, "", &mut hits);
    c.each(c.jsx(), &JS_ANIMATION, "", &mut hits);
    let line = hits.iter().map(|h| h.0).min().filter(|_| !is_match(&REDUCED_MOTION, &c.text));
    let m = "animation in this file but no `prefers-reduced-motion` handling (WCAG 2.3.3)";
    line.map(|l| (l, m.to_owned())).into_iter().collect()
}

fn ql08(c: &Ctx, _: &Vars) -> Vec<Hit> {
    let mut out = Vec::new();
    for (r, d) in c.decls().filter(|(r, d)| d.prop == "will-change" && !is_match(&STATE_SEL, &r.selector)) {
        if !["auto", "initial", "unset", "inherit"].contains(&d.low().as_str()) {
            let m = format!(
                "static `will-change: {}` in {}; set it just before the animation and remove it after",
                shown(d, 30),
                r.label()
            );
            out.push((d.line, m));
        }
    }
    if c.markup() {
        for m in all(&TW_WILL_CHANGE, &c.text) {
            out.push((c.line(m.start()), format!("Tailwind `will-change-{}` is static", m.group_str(1))));
        }
    }
    let m = "style object `willChange` is static; set it only around the animation";
    c.each(c.jsx(), &JS_WILL_CHANGE, m, &mut out);
    out
}

// ---------------------------------------------------------------------------------------------- sizes
fn ql09(c: &Ctx, vars: &Vars) -> Vec<Hit> {
    let mut out = Vec::new();
    for (r, d) in c.decls() {
        if let Some(px) = font_size(d, vars).filter(|px| too_small(*px, MIN_FONT_PX)) {
            out.push((d.line, format!("font size {}px in {} is below {MIN_FONT_PX}px", px_text(px), r.label())));
        }
    }
    if c.markup() {
        for m in all(&TW_TEXT_PX, &c.text) {
            let px = px_of(&m, 1, 2);
            if too_small(px, MIN_FONT_PX) {
                let (n, unit) = (m.group_str(1), m.group_str(2));
                let message = format!("Tailwind text-[{n}{unit}] = {}px is below {MIN_FONT_PX}px", px_text(px));
                out.push((c.line(m.start()), message));
            }
        }
    }
    if c.jsx() {
        for m in all(&JS_FONT_SIZE, &c.text) {
            let px = px_of(&m, 1, 2);
            if too_small(px, MIN_FONT_PX) {
                let message = format!("style object fontSize {}px is below {MIN_FONT_PX}px", px_text(px));
                out.push((c.line(m.start()), message));
            }
        }
    }
    out
}

/// The 100vh declarations with no dvh / svh / lvh twin, in hero rules (QL20) or in all others (QL10).
fn full_height(c: &Ctx, hero: bool) -> impl Iterator<Item = (&Rule, &Decl)> {
    c.decls().filter(move |(r, d)| {
        is_match(&HERO, &r.selector) == hero
            && is_match(&VH, &d.value)
            && !is_match(&VH_SKIP, &d.prop)
            && !r.decls.iter().any(|o| o.prop == d.prop && is_match(&VH_TWIN, &o.value))
            && !in_context(r, &VH_CONTEXT)
    })
}

fn ql10(c: &Ctx, _: &Vars) -> Vec<Hit> {
    let mut out = Vec::new();
    for (r, d) in full_height(c, false) {
        let m = format!(
            "`{prop}: {}` in {} has no dvh / svh twin (mobile browser bars); add `{prop}` with dvh after it",
            shown(d, 40),
            r.label(),
            prop = d.prop
        );
        out.push((d.line, m));
    }
    for (line, cls) in c.class_lists() {
        if is_match(&TW_SCREEN_H, cls) && !is_match(&TW_DVH, cls) {
            out.push((line, "Tailwind `h-screen` is 100vh; add `h-dvh` / `min-h-dvh`".to_owned()));
        }
    }
    if c.jsx() {
        for m in all(&JS_VH, &c.text) {
            let before = c.text.get(..m.start()).and_then(|s| s.rsplit('\n').next()).unwrap_or("");
            let after = c.text.get(m.end()..).and_then(|s| s.split('\n').next()).unwrap_or("");
            if ![before, m.as_str(), after].iter().any(|s| s.contains("dvh")) {
                out.push((c.line(m.start()), "style object 100vh with no dvh twin".to_owned()));
            }
        }
    }
    out
}

/// True for a form control that takes no text (`type="checkbox"` and the like).
fn no_text(attrs: &str) -> bool {
    is_match(&NON_TEXT_TYPE, &attrs.replace("type=", "[type="))
}

fn ql11(c: &Ctx, vars: &Vars) -> Vec<Hit> {
    let mut out = Vec::new();
    for r in &c.rules {
        let field = |s: &&str| is_match(&FIELD_SEL, &format!(" {s}")) && !is_match(&NON_TEXT_TYPE, s);
        let Some(sel) = split_selectors(&r.selector).into_iter().find(field) else { continue };
        for d in &r.decls {
            if let Some(px) = font_size(d, vars).filter(|px| too_small(*px, MIN_INPUT_PX)) {
                let m = format!(
                    "form field font size {}px in {} is below {MIN_INPUT_PX}px (iOS Safari zooms the page on focus)",
                    px_text(px),
                    cut(sel, 50)
                );
                out.push((d.line, m));
            }
        }
    }
    if c.markup() {
        for m in all(&FIELD_TAG, &c.text).iter().filter(|m| !no_text(m.group_str(2))) {
            let Some(cls) = first(&CLASS_LIST, m.group_str(2)).map(|m| group(&m)) else { continue };
            let small = |m: Match| px_of(&m, 1, 2) < MIN_INPUT_PX;
            if is_match(&TW_SMALL_TEXT, cls) || first(&TW_TEXT_PX, cls).is_some_and(small) {
                let tag = m.group_str(1).to_lowercase();
                let message =
                    format!("<{tag}> class sets a font size below {MIN_INPUT_PX}px (iOS Safari zooms on focus)");
                out.push((c.line(m.start()), message));
            }
        }
    }
    out
}

fn ql12(c: &Ctx, _: &Vars) -> Vec<Hit> {
    let moves = |d: &&Decl| {
        d.is(&["transform", "translate", "scale", "rotate", "zoom"])
            && !["none", "inherit", "initial", "unset"].contains(&d.low().as_str())
    };
    let hover = |r: &&Rule| r.kind != Kind::Frame && r.selector.contains(":hover") && !in_context(r, &HOVER_MEDIA);
    let hits = c.rules.iter().filter(hover).filter_map(|r| Some((r, r.decls.iter().find(moves)?)));
    hits.map(|(r, d)| {
        let place = r.label();
        let m = format!("`{}` on :hover in {place} is outside `@media (hover: hover)` (sticks after a touch)", d.prop);
        (d.line, m)
    })
    .collect()
}

fn ql13(c: &Ctx, _: &Vars) -> Vec<Hit> {
    let mut out = Vec::new();
    let (markup, jsx) = (c.markup(), c.jsx());
    c.each(markup, &NO_SCALE, "viewport `user-scalable=no` blocks pinch zoom (WCAG 1.4.4)", &mut out);
    c.each(markup, &MAX_SCALE, "viewport `maximum-scale=1` blocks pinch zoom (WCAG 1.4.4)", &mut out);
    c.each(jsx, &JS_NO_SCALE, "viewport `userScalable: false` blocks pinch zoom", &mut out);
    c.each(jsx, &JS_MAX_SCALE, "viewport `maximumScale: 1` blocks pinch zoom", &mut out);
    out
}

fn ql14(c: &Ctx, _: &Vars) -> Vec<Hit> {
    let paused = |(_, d): (&Rule, &Decl)| d.prop == "animation-play-state" && d.value.to_lowercase().contains("paused");
    if c.decls().any(paused) || is_match(&VISIBILITY, &c.text) {
        return Vec::new();
    }
    let endless = c.decls().filter(|(r, d)| {
        r.kind != Kind::Frame
            && !is_match(&MARQUEE, &r.selector)
            && !is_match(&STATE_SEL, &r.selector)
            && d.is(ANIMATION_COUNT)
            && is_match(&INFINITE, &d.value)
            && !d.low().starts_with("none")
    });
    let message = |r: &Rule| {
        format!(
            "`infinite` animation in {} has no stop condition (animation-play-state: paused rule, state selector, or \
             IntersectionObserver / visibilitychange)",
            r.label()
        )
    };
    endless.map(|(r, d)| (d.line, message(r))).collect()
}

// ---------------------------------------------------------------------------------------------- landing pages
struct Tag {
    line: usize,
    name: String,
    attrs: String,
    /// The open tags around it: `(name, attributes)`.
    stack: Vec<(String, String)>,
}

/// Every opening tag named in `wanted`; the bodies of `<script>` and `<style>` are not read.
fn tags(c: &Ctx, wanted: &[&str]) -> Vec<Tag> {
    let (mut out, mut stack): (Vec<Tag>, Vec<(String, String)>) = (Vec::new(), Vec::new());
    if !c.markup() {
        return out;
    }
    let hide = |m: &Match| format!("{}{}{}", m.group_str(1), blank(m.group_str(2)), m.group_str(3));
    let page = CODE_BLOCK.get().map_or_else(|| c.text.clone(), |r| r.sub_fn(&c.text, 0, hide));
    for m in all(&TAG, &page) {
        let (name, attrs) = (m.group_str(2).to_lowercase(), m.group_str(3));
        if !m.group_str(1).is_empty() {
            if let Some(at) = stack.iter().rposition(|(n, _)| *n == name) {
                stack.truncate(at);
            }
            continue;
        }
        if wanted.contains(&name.as_str()) {
            let line = line_of(&page, m.start());
            out.push(Tag { line, name: name.clone(), attrs: attrs.to_owned(), stack: stack.clone() });
        }
        if !VOID_TAGS.contains(&name.as_str()) && !text::rstrip(attrs).ends_with('/') {
            stack.push((name, attrs.to_owned()));
        }
    }
    out
}

fn ql15(c: &Ctx, _: &Vars) -> Vec<Hit> {
    let top = |t: &Tag| t.stack.iter().any(|(n, a)| n == "header" || is_match(&HERO_ATTR, a));
    let m = "loading=\"lazy\" on an image at the top of the page (first image, or inside <header> / a hero); the LCP \
             image must load eagerly";
    let images = tags(c, &["img"]).into_iter().enumerate();
    let late = images.filter(|(i, t)| is_match(&LAZY, &t.attrs) && (*i == 0 || top(t)));
    late.map(|(_, t)| (t.line, m.to_owned())).collect()
}

/// The names whose pattern is not found in `attrs`, joined with "and"; empty = all are there.
fn absent(attrs: &str, names: &[(&'static str, &'static StaticRe)]) -> String {
    names.iter().filter(|(_, rx)| !is_match(rx, attrs)).map(|n| n.0).collect::<Vec<_>>().join(" and ")
}

fn ql16(c: &Ctx, _: &Vars) -> Vec<Hit> {
    let mut out = Vec::new();
    for t in tags(c, &["img"]).iter().filter(|t| !is_match(&HAS_RATIO, &t.attrs)) {
        let missing = absent(&t.attrs, &[("width", &WIDTH_ATTR), ("height", &HEIGHT_ATTR)]);
        if !missing.is_empty() {
            let m = format!("<img> without {missing} (layout shift); set width and height or aspect-ratio");
            out.push((t.line, m));
        }
    }
    out
}

fn ql17(c: &Ctx, _: &Vars) -> Vec<Hit> {
    let mut out = Vec::new();
    for t in tags(c, &["video"]) {
        let plays = is_match(&AUTOPLAY, &t.attrs) && !is_match(&AUTOPLAY_OFF, &t.attrs);
        let missing = absent(&t.attrs, &[("muted", &MUTED), ("playsinline", &PLAYSINLINE)]);
        if plays && !missing.is_empty() {
            let m = format!("<video autoplay> without {missing} (browsers block it, iOS plays it fullscreen)");
            out.push((t.line, m));
        }
    }
    out
}

fn ql18(c: &Ctx, _: &Vars) -> Vec<Hit> {
    let mut out = Vec::new();
    let top_level = |r: &Rule| r.kind == Kind::Rule && r.at_stack.is_empty();
    for (r, d) in c.decls().filter(|(r, d)| top_level(r) && d.prop == "opacity") {
        let mut sels = split_selectors(&r.selector);
        if sels.is_empty() {
            sels.push(&r.selector);
        }
        let guarded = |s: &&str| is_match(&GUARD, &sub(&NOT_PSEUDO, s)) || s.contains(".q-js");
        if is_match(&ZERO, text::strip(&d.value)) && !sels.iter().all(guarded) {
            let m = format!(
                "`opacity: 0` in {} with no guard: content stays invisible if JS or the animation fails; scope it \
                 with `.q-js-*` / `[data-*]` or `@supports`",
                r.label()
            );
            out.push((d.line, m));
        }
    }
    out
}

fn ql19(c: &Ctx, _: &Vars) -> Vec<Hit> {
    let mut out = Vec::new();
    let m = "scroll listener runs on the main thread for every scroll tick; use IntersectionObserver or scroll-driven \
             CSS (inside @supports)";
    c.each(c.markup(), &SCROLL, m, &mut out);
    out
}

fn ql20(c: &Ctx, _: &Vars) -> Vec<Hit> {
    let message = |r: &Rule, d: &Decl| {
        format!(
            "hero rule {} uses `{}: {}`; use `100svh` (with a `100vh` line before it) and min-height",
            r.label(),
            d.prop,
            shown(d, 30)
        )
    };
    full_height(c, true).map(|(r, d)| (d.line, message(r, d))).collect()
}

fn ql21(c: &Ctx, _: &Vars) -> Vec<Hit> {
    let pauses = |r: &Rule| {
        is_match(&PAUSE_SEL, &r.selector)
            && (is_match(&PAUSE_STATE, &r.selector) || r.decls.iter().any(|d| d.prop == "animation-play-state"))
    };
    if c.rules.iter().any(pauses) {
        return Vec::new();
    }
    let endless = c.decls().filter(|(r, d)| {
        r.kind != Kind::Frame
            && is_match(&MARQUEE, &r.selector)
            && d.is(ANIMATION_COUNT)
            && is_match(&INFINITE, &d.value)
    });
    let message = |r: &Rule| {
        format!(
            "`infinite` animation on {} with no pause control (a :hover / .is-paused / animation-play-state rule and \
             a pause button; WCAG 2.2.2)",
            r.label()
        )
    };
    endless.map(|(r, d)| (d.line, message(r))).collect()
}

// ---------------------------------------------------------------------------------------------- tokens, overflow, focus
fn color_literal(value: &str) -> Option<String> {
    first(&COLOR_LIT, &sub(&CSS_URL, value)).map(|m| m.as_str().to_owned())
}

fn ql23(c: &Ctx, vars: &Vars) -> Vec<Hit> {
    // no colour token in this run: nothing to be "outside" of
    if c.jsx() || !vars.values().flatten().any(|v| color_literal(v).is_some()) {
        return Vec::new();
    }
    let styled = c.decls().filter(|(r, d)| matches!(r.kind, Kind::Rule | Kind::Frame) && is_match(&COLOR_PROP, &d.prop));
    let hits = styled.filter_map(|(r, d)| Some((r, d, color_literal(&d.value)?)));
    hits.map(|(r, d, lit)| {
        let m = format!(
            "`{}: {}` in {} uses the literal `{}` but the project has colour tokens; use a token (var(--...))",
            d.prop,
            shown(d, 40),
            r.label(),
            cut(&lit, 24)
        );
        (d.line, m)
    })
    .collect()
}

fn ql24(c: &Ctx, _: &Vars) -> Vec<Hit> {
    let mut out = Vec::new();
    for (r, d) in c.decls().filter(|(_, d)| is_match(&VW_PROP, &d.prop) && is_match(&VW, &d.value)) {
        if !(d.value.contains("100%") && is_match(&CSS_MIN, &d.value)) {
            let m = format!(
                "`{}: {}` in {}: 100vw includes the scrollbar and makes the page scroll sideways; use 100% or 100dvw \
                 only inside min(100%, ...)",
                d.prop,
                shown(d, 40),
                r.label()
            );
            out.push((d.line, m));
        }
    }
    for (line, _) in c.class_lists().iter().filter(|(_, cls)| is_match(&TW_SCREEN_W, cls)) {
        out.push((*line, "Tailwind `w-screen` / `w-[100vw]` is 100vw; use `w-full`".to_owned()));
    }
    c.each(c.jsx(), &JS_VW, "style object width 100vw; use 100%", &mut out);
    out
}

fn ql25(c: &Ctx, _: &Vars) -> Vec<Hit> {
    if c.rules.iter().any(|r| is_match(&FOCUS, &r.selector)) {
        return Vec::new();
    }
    let styled = |s: &&str| {
        s.split_once(":hover").is_some_and(|(before, _)| is_match(&INTERACTIVE, &format!("{before} ")))
    };
    let rules = c.rules.iter().filter(|r| r.kind == Kind::Rule);
    let hit = rules.flat_map(|r| split_selectors(&r.selector).into_iter().map(move |s| (r, s))).find(|(_, s)| styled(s));
    let message = |s: &str| {
        format!(
            "`{}` is styled on :hover but the file has no :focus-visible (or :focus) rule: keyboard users get no \
             state; add `{}:focus-visible{{outline:2px solid ...}}`",
            cut(s, 50),
            focus_base(s)
        )
    };
    hit.map(|(r, s)| (r.line, message(s))).into_iter().collect()
}

// ---------------------------------------------------------------------------------------------- QL22 (whole run)
/// The compound selectors of a selector (combinators dropped; brackets and parentheses stay whole).
fn compounds(sel: &str) -> Vec<String> {
    pieces(sel, &['(', '['], &[')', ']'], |c| text::is_space(c) || matches!(c, '>' | '+' | '~'))
}

fn compound_tag(comp: &str) -> String {
    first(&COMPOUND_TAG, comp).map(|m| m.as_str().to_lowercase()).unwrap_or_default()
}

fn compound_classes(comp: &str) -> Vec<String> {
    all(&COMPOUND_CLASS, &sub(&COMPOUND_REST, comp)).iter().map(|m| m.group_str(1).to_owned()).collect()
}

fn classes_of(comps: &[String]) -> HashSet<String> {
    comps.iter().flat_map(|c| compound_classes(c)).collect()
}

fn attr_classes(attrs: &str) -> Vec<String> {
    let list = first(&CLASS_LIST_I, attrs).map_or("", |m| group(&m));
    text::split_ws(list).into_iter().map(str::to_owned).collect()
}

/// The size of a font declaration in px with 1rem = 1em = 16px; `None` = not a px / rem / em size.
fn size16(d: &Decl, vars: &Vars) -> Option<f64> {
    let v = resolve(&d.value, vars);
    let v = text::strip(&v).to_lowercase();
    if d.prop != "font" && ["xx-small", "x-small", "small"].contains(&v.as_str()) {
        return Some(10.0);
    }
    let m = first(if d.prop == "font" { &SIZE16_FONT } else { &SIZE16 }, &v)?;
    let px = float(m.group_str(1)) * if m.group_str(2) == "px" { 1.0 } else { 16.0 };
    Some(px).filter(|px| *px != 0.0)
}

/// One selector of a plain rule, split up.
struct Sel<'a> {
    rule: &'a Rule,
    text: &'a str,
    comps: Vec<String>,
    /// The tag of the last compound.
    tag: String,
}

fn selectors(rules: &[Rule]) -> impl Iterator<Item = Sel<'_>> {
    let plain = rules.iter().filter(|r| r.kind == Kind::Rule);
    plain.flat_map(|rule| {
        split_selectors(&rule.selector).into_iter().filter_map(move |text| {
            let comps = compounds(text);
            let tag = compound_tag(comps.last()?);
            Some(Sel { rule, text, comps, tag })
        })
    })
}

/// Some rule gives this control (`tag`, with the classes `around` it) a size of 16px or more.
fn has_own_size(sels: &[Sel], vars: &Vars, tag: &str, around: &HashSet<String>) -> bool {
    let sized = |d: &Decl| d.is(FONT) && d.low() != "inherit" && size16(d, vars).is_none_or(|px| px >= 16.0);
    let fits = |s: &&Sel| s.tag == tag && classes_of(&s.comps).is_subset(around);
    sels.iter().filter(fits).any(|s| s.rule.decls.iter().any(sized))
}

/// A form control in the markup of the run.
struct Control {
    place: String,
    tag: String,
    ancestors: HashSet<String>,
    around: HashSet<String>,
}

fn controls(ctxs: &[Ctx]) -> Vec<Control> {
    let mut out = Vec::new();
    for c in ctxs {
        for t in tags(c, FIELD_TAGS).into_iter().filter(|t| !no_text(&t.attrs)) {
            let ancestors: HashSet<String> = t.stack.iter().flat_map(|(_, a)| attr_classes(a)).collect();
            let around = ancestors.iter().cloned().chain(attr_classes(&t.attrs)).collect();
            let place = format!("the <{}> at {}:{}", t.name, basename(&c.path), t.line);
            out.push(Control { place, tag: t.name, ancestors, around });
        }
    }
    out
}

/// QL22: a control with `font: inherit` inside a class whose font size is below 16px (R-TY3).
pub fn inherited_small_fonts<'a>(ctxs: &'a [Ctx], vars: &Vars) -> Vec<(&'a Ctx, Hit)> {
    let sels: Vec<Sel> = ctxs.iter().flat_map(|c| selectors(&c.rules)).collect();
    let inherits = |r: &Rule| r.decls.iter().any(|d| d.is(FONT) && d.low() == "inherit");
    let fields = sels.iter().filter(|s| FIELD_TAGS.contains(&s.tag.as_str()));
    let inherit: HashSet<&str> = fields.filter(|s| inherits(s.rule)).map(|s| s.tag.as_str()).collect();
    if inherit.is_empty() {
        return Vec::new();
    }
    // with no markup in the run, the descendant rules (`.cls select`) stand in for it
    let controls = if ctxs.iter().any(Ctx::markup) {
        controls(ctxs)
    } else {
        let below = |s: &Sel| {
            let (_, above) = s.comps.split_last().filter(|(_, above)| !above.is_empty())?;
            let place = format!("the descendant rule `{}`", text::split_ws(s.text).join(" "));
            let (ancestors, around) = (classes_of(above), classes_of(&s.comps));
            Some(Control { place, tag: s.tag.clone(), ancestors, around })
        };
        sels.iter().filter_map(below).collect()
    };
    let exposed: Vec<&Control> = controls
        .iter()
        .filter(|k| inherit.contains(k.tag.as_str()) && !has_own_size(&sels, vars, &k.tag, &k.around))
        .collect();
    let (mut out, mut seen) = (Vec::new(), HashSet::new());
    for c in ctxs {
        for s in selectors(&c.rules).filter(|s| !FIELD_TAGS.contains(&s.tag.as_str())) {
            let classes = s.comps.last().map(|l| compound_classes(l)).unwrap_or_default();
            for d in s.rule.decls.iter().filter(|d| d.is(FONT) && size16(d, vars).is_some_and(|px| px < 16.0)) {
                let hit = |k: &&Control| {
                    Some((classes.iter().find(|x| k.ancestors.contains(*x))?.clone(), k.place.clone(), k.tag.clone()))
                };
                let hits: Vec<_> = exposed.iter().filter_map(hit).collect();
                let Some((cls, place, tag)) = hits.first() else { continue };
                if !seen.insert((c.path.clone(), d.line, cls.clone())) {
                    continue;
                }
                let more = if hits.len() > 1 { format!(" (+{} more)", hits.len() - 1) } else { String::new() };
                let m = format!(
                    "`.{cls}` sets font-size {} and {place}{more} inherits it (font: inherit): controls under 16px \
                     make iOS Safari zoom on focus; give the control its own size, e.g. `.{cls} \
                     {tag}{{font-size:16px}}` (R-TY3)",
                    shown(d, 24)
                );
                out.push((c, (d.line, m)));
            }
        }
    }
    out
}
