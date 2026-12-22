//! Port of plugins/q-motion/skills/gsap/scripts/gsap_lint.py @a75a22bf85ff (RS-15).
//!
//! Machine checks for GSAP animation code. Rules G01 to G08 (see the Python docstring). Comments are skipped;
//! a finding is suppressed by `gsap-lint: ignore G07` on the same line or the line before.
//! Exit 0 = no FAIL (CHECK lines may exist), 1 = at least one FAIL, 2 = usage error.

use qlib::args::{self, Opt, Pos, Spec};
use qlib::err::QErr;
use qlib::pyjson::{self, Opts, Value};
use qlib::re::flags::I;
use qlib::re::{Re, StaticRe};
use qlib::{fs, obj, out, re_static, text};
use std::collections::BTreeSet;
use std::path::Path;

const EXTS: &[&str] = &[".js", ".jsx", ".ts", ".tsx", ".mjs", ".html", ".htm", ".vue", ".svelte"];
const SKIP_DIRS: &[&str] = &["node_modules", "dist", "build", ".git", "__pycache__"];

re_static!(
    LAYOUT,
    r#"(?<![\w.$])["']?(width|height|minWidth|minHeight|maxWidth|maxHeight|top|left|right|bottom|margin\w*|padding\w*)["']?\s*:"#
);
re_static!(ANIMATES, r"\.(to|from|fromTo)\s*[(]|gsap\.timeline\s*[(]|scrollTrigger\s*:|ScrollTrigger\.create");
re_static!(TIMELINE_VAR, r"\b(\w+)\s*=\s*(?:gsap\.)?timeline\s*\(");
re_static!(
    SCROLL_USE,
    r"\bscrollTrigger\s*:|ScrollTrigger\s*\.\s*(?:create|batch|refresh|getAll)|new\s+ScrollTrigger"
);
re_static!(REGISTER, r"registerPlugin\s*\([^)]*ScrollTrigger");
re_static!(REDUCED, r"prefers-reduced-motion|matchMedia", I);
// a URL that loads code: src=, import, from, importScripts(, or an import map entry; a link to the documentation is none
re_static!(
    CDN,
    r#"(?:\bsrc\s*=\s*[{]?\s*|\bfrom\s*|\bimport\s*[(]?\s*|\bimportScripts\s*[(]\s*|["'](?:gsap|ScrollTrigger)[^"'\n]*["']\s*:\s*)["'`]?(https?://[^\s"'<>)`]*(?:gsap|ScrollTrigger)[^\s"'<>)`]*)"#,
    I
);
// `import { gsap, ScrollTrigger as ST } from "X"`, `import ScrollTrigger from "X"`
re_static!(IMPORT, r#"\bimport\s+([^;"'`]*?)\s*\bfrom\s*["']([^"'\n]+)["']"#);
re_static!(IMPORTS_GSAP, r"\b(?:gsap|ScrollTrigger)\b");
re_static!(GSAP_MODULE, r"^(?:gsap(?:-trial)?(?:/|$)|https?:|//)");
re_static!(SCRUB, r"\bscrub\s*:(?!\s*false\b)");
re_static!(TIMELINE_CALL, r"\bgsap\.timeline\s*\(");
re_static!(CHAIN, r"\s*\.\s*\w+\s*\(");
re_static!(LATEST, r"gsap@latest", I);
re_static!(REPEAT_INF, r"\brepeat\s*:\s*-1\b");
re_static!(
    STOPPERS,
    r"\.kill\s*[(]|\.pause\s*[(]|\.revert\s*[(]|\bpaused\s*:|killTweensOf|\.context\s*[(]|matchMedia|useGSAP\s*\("
);
re_static!(DURATION, r"\bduration\s*:\s*(\d+(?:\.\d+)?)");
re_static!(MARKERS, r"\bmarkers\s*:\s*true\b");
re_static!(HOOK, r"\b(useEffect|useLayoutEffect|useGSAP)\s*\(");
re_static!(CLEANUP, r"\.revert\s*[(]|\.kill\s*[(]|gsap\.context\s*[(]|matchMedia|killTweensOf");
re_static!(SIDE_EFFECT, r"addEventListener\s*[(]|setTimeout\s*[(]|setInterval\s*\(");
re_static!(IGNORE, r"gsap-lint:\s*ignore\s+((?:G\d\d[\s,]*)+)");
re_static!(RULE_ID, r"G\d\d");
re_static!(HOOK_BODY_ANIMATES, r"\bgsap\b|\.(?:to|from|fromTo)\s*[(]|ScrollTrigger");

/// Every pattern of this module, for the `force_all` test (R-3).
pub fn statics() -> Vec<&'static StaticRe> {
    vec![
        &LAYOUT,
        &ANIMATES,
        &TIMELINE_VAR,
        &SCROLL_USE,
        &REGISTER,
        &REDUCED,
        &CDN,
        &LATEST,
        &REPEAT_INF,
        &STOPPERS,
        &DURATION,
        &MARKERS,
        &HOOK,
        &CLEANUP,
        &SIDE_EFFECT,
        &IGNORE,
        &RULE_ID,
        &HOOK_BODY_ANIMATES,
        &IMPORT,
        &IMPORTS_GSAP,
        &GSAP_MODULE,
        &SCRUB,
        &TIMELINE_CALL,
        &CHAIN,
    ]
}

const SPEC: Spec = Spec::new(
    "q motion gsap-lint",
    &[Opt::flag("json"), Opt::value("max").int().help("most finding lines to print (default 30)")],
    &[Pos::one_or_more("paths")],
);

fn re(s: &'static StaticRe) -> Result<&'static Re, QErr> {
    s.try_get().map_err(|e| QErr::failed(e.msg.clone()))
}

/// `text.find(needle, from)` over code points.
fn find_chars(hay: &[char], needle: &[char], from: usize) -> Option<usize> {
    if needle.is_empty() {
        return Some(from.min(hay.len()));
    }
    (from..hay.len()).find(|&i| hay.get(i..i + needle.len()) == Some(needle))
}

fn starts_with_at(hay: &[char], i: usize, s: &str) -> bool {
    let n: Vec<char> = s.chars().collect();
    hay.get(i..i + n.len()) == Some(n.as_slice())
}

/// The text with comments replaced by spaces (newlines kept), so offsets and line numbers stay the same.
fn blank_comments(text: &str) -> String {
    let t: Vec<char> = text.chars().collect();
    let n = t.len();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    let mut quote: Option<char> = None;
    while let Some(&c) = t.get(i) {
        if let Some(q) = quote {
            out.push(c);
            if c == '\\' && i + 1 < n {
                out.extend(t.get(i + 1));
                i += 2;
                continue;
            }
            if c == q || (c == '\n' && q != '`') {
                quote = None;
            }
            i += 1;
            continue;
        }
        if matches!(c, '"' | '\'' | '`') {
            quote = Some(c);
            out.push(c);
            i += 1;
        } else if starts_with_at(&t, i, "//") {
            let j = find_chars(&t, &['\n'], i).unwrap_or(n);
            out.extend(std::iter::repeat_n(' ', j - i));
            i = j;
        } else if starts_with_at(&t, i, "/*") || starts_with_at(&t, i, "<!--") {
            let end: &[char] = if starts_with_at(&t, i, "/*") { &['*', '/'] } else { &['-', '-', '>'] };
            let j = find_chars(&t, end, i + 2).map_or(n, |j| j + end.len());
            for ch in t.get(i..j).unwrap_or(&[]) {
                out.push(if *ch == '\n' { '\n' } else { ' ' });
            }
            i = j;
        } else {
            out.push(c);
            i += 1;
        }
    }
    out
}

/// Byte index just after the parenthesis that closes the one at `start`; the end of the text when unbalanced.
/// Only ASCII characters matter, so bytes are enough.
fn matching_paren(text: &str, start: usize) -> usize {
    let b = text.as_bytes();
    let n = b.len();
    let mut depth = 0i64;
    let mut i = start;
    let mut quote: Option<u8> = None;
    while let Some(&c) = b.get(i) {
        if let Some(q) = quote {
            if c == b'\\' {
                i += 2;
                continue;
            }
            if c == q {
                quote = None;
            }
        } else if matches!(c, b'"' | b'\'' | b'`') {
            quote = Some(c);
        } else if c == b'(' {
            depth += 1;
        } else if c == b')' {
            depth -= 1;
            if depth == 0 {
                return i + 1;
            }
        }
        i += 1;
    }
    n
}

fn line_of(text: &str, pos: usize) -> usize {
    text.as_bytes().get(..pos.min(text.len())).map_or(0, |h| h.iter().filter(|b| **b == b'\n').count()) + 1
}

/// Byte index after the calls chained to the one that ends at `end`: `.to(…).to(…)`.
fn chain_end(text: &str, mut end: usize) -> Result<usize, QErr> {
    while let Some(m) = re(&CHAIN)?.match_start(text.get(end..).unwrap_or("")) {
        end = matching_paren(text, end + m.end() - 1);
    }
    Ok(end)
}

/// The byte ranges of tweens tied to the scroll position (`scrub`): there `duration` is a share of the scroll, not
/// seconds. A scrubbed timeline takes its chained tweens and those added later through its variable along.
fn scrubbed(text: &str, receivers: &Re) -> Result<Vec<(usize, usize)>, QErr> {
    let has_scrub = |from: usize, to: usize| Ok::<bool, QErr>(re(&SCRUB)?.is_match(text.get(from..to).unwrap_or("")));
    let mut out: Vec<(usize, usize)> = Vec::new();
    for m in receivers.find_iter(text) {
        let end = matching_paren(text, m.end() - 1);
        if has_scrub(m.end() - 1, end)? {
            out.push((m.start(), end));
        }
    }
    let vars = re(&TIMELINE_VAR)?.find_iter(text);
    for m in re(&TIMELINE_CALL)?.find_iter(text) {
        let end = matching_paren(text, m.end() - 1);
        if !has_scrub(m.end() - 1, end)? {
            continue;
        }
        out.push((m.start(), chain_end(text, end)?));
        let Some(name) = vars.iter().find(|v| v.end() == m.end()).map(|v| v.group_str(1)) else {
            continue;
        };
        for t in Re::new(&format!(r"\b{}\s*\.\s*\w+\s*\(", qlib::re::escape(name)), 0)?.find_iter(text) {
            if t.start() > m.start() {
                out.push((t.start(), chain_end(text, matching_paren(text, t.end() - 1))?));
            }
        }
    }
    Ok(out)
}

/// The project module this file takes `gsap` or `ScrollTrigger` from, when there is one.
fn shared_module(text: &str) -> Result<Option<String>, QErr> {
    for m in re(&IMPORT)?.find_iter(text) {
        if re(&IMPORTS_GSAP)?.is_match(m.group_str(1)) && !re(&GSAP_MODULE)?.is_match(m.group_str(2)) {
            return Ok(Some(m.group_str(2).to_owned()));
        }
    }
    Ok(None)
}

type Found = (&'static str, &'static str, usize, String);

/// The findings of one source text: `(level, rule, line, message)`.
fn scan(raw: &str) -> Result<Vec<Found>, QErr> {
    let text = blank_comments(raw);
    let text = text.as_str();
    let mut found: Vec<Found> = Vec::new();
    let mut add = |level: &'static str, rule: &'static str, pos: usize, message: String| {
        found.push((level, rule, line_of(text, pos), message));
    };
    let mut timelines: BTreeSet<String> = ["tl", "timeline"].iter().map(|s| (*s).to_owned()).collect();
    for m in re(&TIMELINE_VAR)?.find_iter(text) {
        timelines.insert(m.group_str(1).to_owned());
    }
    let names: Vec<String> = timelines.iter().map(|n| qlib::re::escape(n)).collect();
    let receivers = Re::new(&format!(r"(?:\bgsap|\b(?:{})|\))\s*\.(?:to|from|fromTo|set)\s*\(", names.join("|")), 0)?;
    // G01 layout properties: inside tween calls
    for m in receivers.find_iter(text) {
        let open_at = m.end() - 1;
        let block = text.get(open_at..matching_paren(text, open_at)).unwrap_or("");
        for lm in re(&LAYOUT)?.find_iter(block) {
            add(
                "CHECK",
                "G01",
                open_at + lm.start(),
                format!(
                    "animates the layout property '{}'; use x / y / scale / opacity, or measure and use a transform (Flip) so the page does not reflow every frame",
                    lm.group_str(1)
                ),
            );
        }
    }
    // G07 durations
    let by_scroll = scrubbed(text, &receivers)?;
    for m in re(&DURATION)?.find_iter(text) {
        if by_scroll.iter().any(|(a, b)| (*a..*b).contains(&m.start())) {
            continue;
        }
        if text::py_float(m.group_str(1)).is_some_and(|d| d > 2.0) {
            add(
                "CHECK",
                "G07",
                m.start(),
                format!(
                    "duration {} s is long for a UI element; 0.2 to 0.8 s is usual, longer only for a deliberate scene (then add a gsap-lint ignore comment)",
                    m.group_str(1)
                ),
            );
        }
    }
    // G02 reduced motion
    if let Some(first) = re(&ANIMATES)?.search(text)
        && !re(&REDUCED)?.is_match(text)
    {
        add(
            "CHECK",
            "G02",
            first.start(),
            "animation without prefers-reduced-motion or gsap.matchMedia; give reduced-motion users no movement (opacity only, or the end state at once)".to_owned(),
        );
    }
    // G03 ScrollTrigger not registered
    if let Some(u) = re(&SCROLL_USE)?.search(text)
        && !re(&REGISTER)?.is_match(text)
    {
        match shared_module(text)? {
            Some(module) => add(
                "CHECK",
                "G03",
                u.start(),
                format!(
                    "ScrollTrigger is not registered in this file, but gsap comes from {}; is it registered in that module?",
                    text::repr(&module)
                ),
            ),
            None => add(
                "FAIL",
                "G03",
                u.start(),
                "ScrollTrigger is used but never passed to gsap.registerPlugin(ScrollTrigger)"
                    .to_owned(),
            ),
        }
    }
    // G05 CDN / latest
    for m in re(&CDN)?.find_iter(text) {
        add(
            "FAIL",
            "G05",
            m.group_span(1).map_or(m.start(), |s| s.0),
            "gsap loaded from a URL; install the package in the project (or use the offline copy) and import it"
                .to_owned(),
        );
    }
    for m in re(&LATEST)?.find_iter(text) {
        add("FAIL", "G05", m.start(), "gsap@latest is not a fixed version; pin the version in the lock file".to_owned());
    }
    // G06 infinite repeat
    if !re(&STOPPERS)?.is_match(text) {
        for m in re(&REPEAT_INF)?.find_iter(text) {
            add(
                "CHECK",
                "G06",
                m.start(),
                "repeat: -1 and nothing in this file stops it; keep a handle and kill / pause it (on unmount, on hidden tab, or on reduced motion)".to_owned(),
            );
        }
    }
    // G08 markers
    for m in re(&MARKERS)?.find_iter(text) {
        add("CHECK", "G08", m.start(), "ScrollTrigger markers: true left in the code; remove it before hand-over".to_owned());
    }
    // G04 React hooks
    for m in re(&HOOK)?.find_iter(text) {
        let open_at = m.end() - 1;
        let block = text.get(open_at..matching_paren(text, open_at)).unwrap_or("");
        let which = m.group_str(1);
        if which == "useGSAP" {
            if re(&SIDE_EFFECT)?.is_match(block) && !block.contains("contextSafe") {
                add(
                    "CHECK",
                    "G04",
                    m.start(),
                    "useGSAP adds a listener or a timer without contextSafe; animations made inside it are not reverted".to_owned(),
                );
            }
        } else if re(&HOOK_BODY_ANIMATES)?.is_match(block) && !re(&CLEANUP)?.is_match(block) {
            add(
                "CHECK",
                "G04",
                m.start(),
                format!("{which} animates without cleanup; return () => ctx.revert() from a gsap.context (or use useGSAP)"),
            );
        }
    }
    // suppression comments (read from the original text)
    let raw_lines = text::splitlines(raw, false);
    let mut kept: Vec<Found> = Vec::new();
    for (level, rule, line, message) in found {
        let mut ignored: Vec<&str> = Vec::new();
        for no in [line, line.wrapping_sub(1)] {
            if (1..=raw_lines.len()).contains(&no)
                && let Some(l) = raw_lines.get(no - 1)
            {
                for im in re(&IGNORE)?.find_iter(l) {
                    for id in re(&RULE_ID)?.findall(im.group_str(1)) {
                        ignored.push(id);
                    }
                }
            }
        }
        if !ignored.contains(&rule) {
            kept.push((level, rule, line, message));
        }
    }
    kept.sort_by_key(|f| (f.2, f.1));
    Ok(kept)
}

fn collect(paths: &[String]) -> Result<Vec<String>, String> {
    let mut files: Vec<String> = Vec::new();
    for path in paths {
        let p = Path::new(path);
        if p.is_dir() {
            fs::walk(p, &mut |w: fs::WalkDir<'_>| {
                w.dirs.retain(|d| !SKIP_DIRS.contains(&d.as_str()));
                w.dirs.sort();
                let mut names: Vec<&String> = w.files.iter().collect();
                names.sort();
                for n in names {
                    let low = n.to_lowercase();
                    if EXTS.iter().any(|e| low.ends_with(e)) {
                        files.push(w.dir.join(n).to_string_lossy().into_owned());
                    }
                }
            });
        } else if p.is_file() {
            files.push(path.clone());
        } else {
            return Err(path.clone());
        }
    }
    Ok(files)
}

/// `open(path, encoding="utf-8-sig", errors="replace").read()`.
fn read_lossy(path: &str) -> Result<String, std::io::Error> {
    let b = std::fs::read(path)?;
    let body = b.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&b);
    Ok(fs::universal_newlines(&String::from_utf8_lossy(body)))
}

struct Hit {
    file: String,
    level: &'static str,
    rule: &'static str,
    line: usize,
    message: String,
}

/// `q motion gsap-lint …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = args::parse(&SPEC, argv)? else {
        return Ok(0);
    };
    let max = a.int("max").unwrap_or(30);
    let files = match collect(a.pos_all("paths")) {
        Ok(f) => f,
        Err(bad) => {
            out::line(&format!(
                "gsap_lint: path not found: {bad} (give a .js .jsx .ts .tsx .html .vue .svelte file or a folder)"
            ));
            return Ok(2);
        }
    };
    if files.is_empty() {
        out::line("gsap_lint: no .js .jsx .ts .tsx .html .vue .svelte file found in the given paths");
        return Ok(2);
    }
    let mut results: Vec<Hit> = Vec::new();
    for path in &files {
        let raw = match read_lossy(path) {
            Ok(r) => r,
            Err(e) => {
                out::line(&format!("gsap_lint: cannot read {path}: {}", crate::video::os_error_text(&e, path)));
                return Ok(2);
            }
        };
        for (level, rule, line, message) in scan(&raw)? {
            results.push(Hit { file: path.clone(), level, rule, line, message });
        }
    }
    let fails = results.iter().filter(|r| r.level == "FAIL").count();
    let checks = results.len() - fails;
    let status = if fails > 0 { "FAIL" } else { "OK" };
    if a.flag("json") {
        let list: Vec<Value> = results
            .iter()
            .map(|r| {
                obj! {
                    "file" => r.file.as_str(), "level" => r.level, "rule" => r.rule, "line" => r.line,
                    "message" => r.message.as_str()
                }
            })
            .collect();
        let v = obj! {
            "status" => status, "fail" => fails, "check" => checks, "files" => files.len(),
            "findings" => Value::Array(list)
        };
        out::line(&pyjson::dumps(&v, Opts::utf8().indent(2)));
        return Ok(i32::from(fails > 0));
    }
    out::line(&format!("gsap_lint: {status} ({fails} FAIL, {checks} CHECK in {} file(s))", files.len()));
    let several = files.len() > 1;
    for r in crate::video::py_prefix(&results, max) {
        let at = if several { format!("{} ", r.file) } else { String::new() };
        out::line(&format!("{} {} {at}line {}: {}", r.level, r.rule, r.line, r.message));
    }
    if i64::try_from(results.len()).unwrap_or(i64::MAX) > max {
        let total = results.len();
        let diff = i64::try_from(total).unwrap_or(0) - max;
        out::line(&format!("... {diff} more finding(s); run again with --max {total} or --json"));
    }
    Ok(i32::from(fails > 0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules(src: &str) -> Vec<String> {
        scan(src).unwrap_or_default().iter().map(|f| format!("{}@{}", f.1, f.2)).collect()
    }

    #[test]
    fn patterns_compile() {
        assert_eq!(qlib::re::force_all(&statics()), Vec::<String>::new());
    }

    #[test]
    fn comments_are_blanked_and_lines_kept() {
        let b = blank_comments("a // x\n/* y\nz */ b\n");
        assert_eq!(b.lines().count(), 3);
        assert!(!b.contains('x') && !b.contains('y'));
        assert_eq!(line_of("a\nb\nc", 4), 3);
    }

    #[test]
    fn layout_duration_and_cdn() {
        let src = "gsap.to('.a', { width: 100, duration: 3 });\n<script src=\"https://cdn.x/gsap.min.js\"></script>\n";
        let r = rules(src);
        assert!(r.contains(&"G01@1".to_owned()));
        assert!(r.contains(&"G07@1".to_owned()));
        assert!(r.contains(&"G05@2".to_owned()));
        assert!(r.contains(&"G02@1".to_owned()));
    }

    fn levels(src: &str, rule: &str) -> Vec<String> {
        scan(src).unwrap().iter().filter(|f| f.1 == rule).map(|f| format!("{}@{}", f.0, f.2)).collect()
    }

    #[test]
    fn a_shared_module_may_register_the_plugin() {
        let use_it = "gsap.to('.a', { scrollTrigger: '.a' });\n";
        for from in
            ["import { gsap, ScrollTrigger } from \"@/lib/gsap\";\n", "import {\n  gsap,\n} from '../motion';\n"]
        {
            assert_eq!(levels(&format!("{from}{use_it}"), "G03").len(), 1);
            assert!(levels(&format!("{from}{use_it}"), "G03").iter().all(|l| l.starts_with("CHECK")), "{from}");
        }
        for from in [
            "import { gsap } from \"gsap\";\nimport { ScrollTrigger } from 'gsap/ScrollTrigger';\n",
            "import React from 'react';\nimport gsap from 'gsap';\n",
            "",
        ] {
            assert!(levels(&format!("{from}{use_it}"), "G03").iter().all(|l| l.starts_with("FAIL")), "{from}");
            assert_eq!(levels(&format!("{from}{use_it}"), "G03").len(), 1);
        }
    }

    #[test]
    fn only_a_url_that_loads_code_is_a_cdn() {
        let loads = [
            "<script src=\"https://cdn.x/gsap.min.js\"></script>",
            "import gsap from \"https://esm.x/gsap\";",
            "import 'https://esm.x/gsap';",
            "const g = await import(\"https://esm.x/gsap\");",
            "s.src = 'https://cdn.x/gsap.min.js';",
            "<script type=\"importmap\">{\"imports\": {\"gsap\": \"https://esm.x/gsap@3\"}}</script>",
        ];
        for s in loads {
            assert_eq!(levels(s, "G05"), vec!["FAIL@1"], "{s}");
        }
        for s in ["<a href=\"https://gsap.com/docs/\">docs</a>", "const docs = \"https://gsap.com/docs/\";"] {
            assert_eq!(levels(s, "G05"), Vec::<String>::new(), "{s}");
        }
    }

    #[test]
    fn duration_under_scrub_is_no_time() {
        let quiet = [
            "gsap.to('.a', { x: 1, duration: 9, scrollTrigger: { scrub: true } });",
            "gsap.timeline({ scrollTrigger: { scrub: 1 } }).to('.a', { x: 1, duration: 9 }).to('.b', { x: 1, duration: 9 });",
            "const s = gsap.timeline({ scrollTrigger: { scrub: 1 } });\ns.to('.a', { x: 1, duration: 9 })\n .to('.b', { x: 1, duration: 9 });",
        ];
        for s in quiet {
            assert_eq!(levels(s, "G07"), Vec::<String>::new(), "{s}");
        }
        let loud = [
            "gsap.to('.a', { x: 1, duration: 9, scrollTrigger: { scrub: false } });",
            "gsap.to('.a', { x: 1, scrollTrigger: { scrub: true } });gsap.to('.b', { x: 1, duration: 9 });",
            "const s = gsap.timeline({ scrollTrigger: { scrub: 1 } }); const t = gsap.timeline(); t.to('.a', { duration: 9 });",
        ];
        for s in loud {
            assert_eq!(levels(s, "G07"), vec!["CHECK@1"], "{s}");
        }
    }

    #[test]
    fn ignore_comment_suppresses() {
        let src = "// gsap-lint: ignore G07\ngsap.to('.a', { x: 1, duration: 3 }); // prefers-reduced-motion\n";
        assert!(!rules(src).iter().any(|r| r.starts_with("G07")));
    }

    #[test]
    fn scroll_trigger_must_be_registered() {
        assert!(rules("gsap.to('.a', { scrollTrigger: '.a' }); // matchMedia\n").iter().any(|r| r.starts_with("G03")));
        assert!(!rules("gsap.registerPlugin(ScrollTrigger); gsap.to('.a', { scrollTrigger: '.a' });\n").iter().any(|r| r.starts_with("G03")));
    }
}
