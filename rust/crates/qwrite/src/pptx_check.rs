//! Port of plugins/q-write/skills/edit/scripts/pptx_check.py @8ee4aaa299e4.
//!
//! Check a translated PowerPoint file against its source, or (`--text`) the text of one deck on its own. Read only:
//! writes a file only with `--full`. Only what is written on each run is read in the first form: a font or language
//! inherited from the layout or master counts as "not set". Exit code: 0 = no ERROR (no CHECK either with
//! `--strict`), 1 = findings, 2 = usage error or unreadable file.

use qlib::args::{self, Args, Opt, Pos, Spec};
use qlib::err::{Kind, QErr};
use qlib::office::Budget;
use qlib::pyjson::{self, Opts, Value, f64_value};
use qlib::re::StaticRe;
use qlib::re::flags::I;
use qlib::xml::{self, roxmltree};
use qlib::zipx::Archive;
use qlib::{num, obj, out, re_static, text};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::io::ErrorKind;
use std::path::Path;
use std::rc::Rc;

const A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const P: &str = "http://schemas.openxmlformats.org/presentationml/2006/main";
const R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const REL: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const CP: &str = "http://schemas.openxmlformats.org/package/2006/metadata/core-properties";
const DC: &str = "http://purl.org/dc/elements/1.1/";
const EP: &str = "http://schemas.openxmlformats.org/officeDocument/2006/extended-properties";
const NOTES_TYPE: &str = "/notesSlide";
const OUTPUT_CAP: usize = 30000;
const OVERFLOW_LINE: &str = "OVERFLOW: not checked - text overflow is not visible in the XML; look at rendered slides (PowerPoint, or an exported PNG of each slide)";

re_static!(VI_MARKS, "[ăâđêôơưàáảãạằắẳẵặầấẩẫậèéẻẽẹềếểễệìíỉĩịòóỏõọồốổỗộờớởỡợùúủũụừứửữựỳýỷỹỵ]", I);
re_static!(JA_CHARS, "[぀-ヿ㐀-䶿一-鿿ｦ-ﾟ]");
re_static!(JA_SPACE_LATIN, "[぀-ヿ㐀-䶿一-鿿] +[A-Za-z0-9]|[A-Za-z0-9] +[぀-ヿ㐀-䶿一-鿿]");
re_static!(JA_NOSPACE_LATIN, "[぀-ヿ㐀-䶿一-鿿][A-Za-z0-9]|[A-Za-z0-9][぀-ヿ㐀-䶿一-鿿]");
re_static!(NUMBER, r"\d+(?:[.,]\d+)*");
re_static!(WORD, r"[A-Za-z]{2,}");

re_static!(E_LOREM, r"lorem\s+ipsum", I);
re_static!(E_DOLOR, r"dolor\s+sit\s+amet", I);
re_static!(E_CLICK, r"click\s+to\s+(?:edit|add)", I);
re_static!(E_CLICK_HERE, r"click\s+here\s+to\s", I);
re_static!(E_YOUR, r"(?:your|insert|add|enter|type)\s+(?:text|title|subtitle|content|heading)\s+here", I);
re_static!(E_HERE, r"(?:text|title|subtitle|content)\s+(?:goes\s+)?here\b", I);
re_static!(E_SAMPLE, r"\bsample\s+(?:text|title)\b", I);
re_static!(E_VI_CLICK, r"nh[ấa]p\s+(?:v[àa]o\s+)?(?:đ|d)[ểe]\s+(?:th[êe]m|ch[ỉi]nh)", I);
re_static!(E_VI_INSERT, r"(?:chèn|nhập|thêm)\s+(?:tiêu đề|nội dung|văn bản)\s+(?:vào\s+)?(?:ở|tại)\s+đây", I);
re_static!(E_VI_HERE, r"(?:nội dung|tiêu đề|văn bản)\s+(?:ở|tại)\s+đây", I);
re_static!(E_JA_CLICK, "(?:クリック|タップ)して(?:タイトル|テキスト|サブタイトル|マスター)", I);
re_static!(E_JA_HERE, "ここに(?:テキスト|タイトル|内容|文章)を?(?:入力|記入)", I);
re_static!(E_JA_ENTER, "(?:テキスト|タイトル)を入力", I);
re_static!(E_JA_DUMMY, "ダミー(?:テキスト|文)?", I);
re_static!(E_JA_SAMPLE, "サンプル(?:テキスト|文)", I);
static PLACEHOLDER_ERROR: [&StaticRe; 15] = [
    &E_LOREM, &E_DOLOR, &E_CLICK, &E_CLICK_HERE, &E_YOUR, &E_HERE, &E_SAMPLE, &E_VI_CLICK, &E_VI_INSERT, &E_VI_HERE,
    &E_JA_CLICK, &E_JA_HERE, &E_JA_ENTER, &E_JA_DUMMY, &E_JA_SAMPLE,
];
re_static!(C_TBD, r"\bTBD\b", I);
re_static!(C_TODO, r"\bTODO\b", I);
re_static!(C_FIXME, r"\bFIXME\b", I);
re_static!(C_XXX, r"\bX{3,}\b", I);
re_static!(C_SHAPES, "[○△□●]{2,}", I);
re_static!(C_BRACES, r"\{\{[^}]*\}\}", I);
re_static!(C_ANGLES, r"<<[^>]+>>", I);
re_static!(C_BRACKETS, r"\[(?:insert|your|tên|name|ここに)[^\]]*\]", I);
static PLACEHOLDER_CHECK: [&StaticRe; 8] =
    [&C_TBD, &C_TODO, &C_FIXME, &C_XXX, &C_SHAPES, &C_BRACES, &C_ANGLES, &C_BRACKETS];

const LABEL_ONLY: &[&str] = &[
    "title", "subtitle", "text", "heading", "content", "tiêu đề", "tiêu đề slide", "nội dung", "văn bản", "タイトル",
    "サブタイトル", "テキスト", "見出し", "本文",
];
const DEFAULT_TITLES: &[&str] = &[
    "presentation1", "powerpoint presentation", "bản trình bày powerpoint", "プレゼンテーション1",
    "powerpoint プレゼンテーション",
];

/// Every pattern of this module, for the `force_all` test (R-3).
pub fn statics() -> Vec<&'static StaticRe> {
    let mut v = vec![&VI_MARKS, &JA_CHARS, &JA_SPACE_LATIN, &JA_NOSPACE_LATIN, &NUMBER, &WORD];
    v.extend(PLACEHOLDER_ERROR);
    v.extend(PLACEHOLDER_CHECK);
    v
}

const SPEC: Spec = Spec::new(
    "q write pptx-check",
    &[
        Opt::value("from").choices(&["en", "ja", "vi"]).help("language of the source"),
        Opt::value("to").choices(&["en", "ja", "vi"]).help("language of the translation"),
        Opt::value("ea-font").help("required East Asian typeface for Japanese runs"),
        Opt::value("lang-tag").help("required run language tag prefix (default ja-JP / vi-VN / en-)"),
        Opt::value("jp-space").choices(&["consistent", "none", "space"]).help("spaces between Japanese and Latin (default consistent)"),
        Opt::value("text").help("text mode: check the text of this one deck (size, line length, density, sample text)"),
        Opt::value("mode").choices(&["balanced", "present", "read"]).help("text mode: reading distance, sets the body size minimum"),
        Opt::value("max-line").int().help("text mode: longest paragraph, in width units (default 110)"),
        Opt::value("max-title").int().help("text mode: longest title, in width units (default 70)"),
        Opt::value("max-slide").int().help("text mode: most body text on one slide, in width units (default 600)"),
        Opt::value("min-chars").int().help("text mode: shapes with fewer width units are not judged for size (default 40)"),
        Opt::flag("strict").help("CHECK findings fail too"),
        Opt::flag("json").help("machine-readable output"),
        Opt::value("limit").int().help("finding lines printed (default 40; 0 = all, still capped)"),
        Opt::value("full").help("also write the complete report as JSON to a new FILE"),
    ],
    &[Pos::many("files").help("<source.pptx> <translation.pptx> (not with --text)")],
);

// ---------------------------------------------------------------------------------------------------------------
// XML: an owned tree with the few ElementTree calls the checks need
// ---------------------------------------------------------------------------------------------------------------
type Tag = (&'static str, &'static str);

struct El {
    ns: String,
    name: String,
    /// `(namespace or "", name, value)`
    attrs: Vec<(String, String, String)>,
    /// The text before the first child element (`Element.text`).
    text: String,
    kids: Vec<El>,
}

impl El {
    fn from_node(n: roxmltree::Node<'_, '_>) -> El {
        let mut el = El {
            ns: n.tag_name().namespace().unwrap_or("").to_owned(),
            name: n.tag_name().name().to_owned(),
            attrs: n
                .attributes()
                .map(|a| (a.namespace().unwrap_or("").to_owned(), a.name().to_owned(), a.value().to_owned()))
                .collect(),
            text: String::new(),
            kids: Vec::new(),
        };
        for c in n.children() {
            if c.is_element() {
                el.kids.push(El::from_node(c));
            } else if c.is_text() && el.kids.is_empty() {
                el.text.push_str(c.text().unwrap_or(""));
            }
        }
        el
    }

    fn is(&self, t: Tag) -> bool {
        self.ns == t.0 && self.name == t.1
    }

    fn attr_ns(&self, ns: &str, name: &str) -> Option<&str> {
        self.attrs.iter().find(|(n, k, _)| n == ns && k == name).map(|(_, _, v)| v.as_str())
    }

    /// `el.get(name)`.
    fn get(&self, name: &str) -> Option<&str> {
        self.attr_ns("", name)
    }

    /// `int(el.get(name))`; `None` for a missing or bad value.
    fn int(&self, name: &str) -> Option<i64> {
        self.get(name).and_then(text::py_int)
    }

    /// `int(el.get(name, default))`; `None` for a bad value.
    fn int_or(&self, name: &str, default: i64) -> Option<i64> {
        self.get(name).map_or(Some(default), text::py_int)
    }

    /// `el.find("a/b")`: the first match below any of the matching parents.
    fn find(&self, path: &[Tag]) -> Option<&El> {
        match path {
            [] => Some(self),
            [t, rest @ ..] => self.kids.iter().filter(|k| k.is(*t)).find_map(|k| k.find(rest)),
        }
    }

    /// `el.findall("a/b")`.
    fn find_all<'a>(&'a self, path: &[Tag], out: &mut Vec<&'a El>) {
        match path {
            [] => out.push(self),
            [t, rest @ ..] => self.kids.iter().filter(|k| k.is(*t)).for_each(|k| k.find_all(rest, out)),
        }
    }

    /// `el.iter(tag)`: the element itself and everything below, in document order.
    fn iter<'a>(&'a self, t: Tag, out: &mut Vec<&'a El>) {
        if self.is(t) {
            out.push(self);
        }
        self.kids.iter().for_each(|k| k.iter(t, out));
    }

    fn all(&self, t: Tag) -> Vec<&El> {
        let mut v = Vec::new();
        self.iter(t, &mut v);
        v
    }

    fn child_text(&self, t: Tag) -> String {
        self.find(&[t]).map_or(String::new(), |e| text::strip(&e.text).to_owned())
    }
}

/// `Unreadable`: the text after `cannot read - `.
struct Unreadable(String);

struct Package {
    zip: Archive,
    names: Vec<String>,
    left: Budget,
}

type Rels = Vec<(Option<String>, String, String)>;

impl Package {
    fn open(path: &str) -> Result<Package, Unreadable> {
        let bad = |why: &str| Unreadable(format!("{path}: not a pptx file ({why})"));
        let data = std::fs::read(path).map_err(|e| {
            // the words of Python's OSError
            let no = |n: i32, what: &str| format!("[Errno {n}] {what}: {}", text::repr(path));
            bad(&match e.kind() {
                ErrorKind::NotFound => no(2, "No such file or directory"),
                ErrorKind::PermissionDenied => no(13, "Permission denied"),
                ErrorKind::IsADirectory => no(21, "Is a directory"),
                _ => e.to_string(),
            })
        })?;
        let zip = Archive::from_bytes(data).map_err(|e| bad(&e.msg))?;
        let names = zip.names();
        Ok(Package { zip, names, left: Budget::of_copies() })
    }

    /// The parsed part; `None` when the archive does not have it.
    fn xml(&mut self, name: &str) -> Result<Option<El>, Unreadable> {
        if !self.names.iter().any(|n| n == name) {
            return Ok(None);
        }
        let data = self.left.read(&mut self.zip, name).map_err(|e| Unreadable(format!("{name}: {}", e.msg)))?;
        let bad = |e: QErr| match e.kind {
            Kind::Usage => Unreadable(format!("{name}: {}", e.msg)),
            _ => Unreadable(format!("{name}: not valid XML ({})", e.msg)),
        };
        let s = xml::decode(&data).map_err(bad)?;
        let doc = self.left.parse(&s).map_err(bad)?;
        Ok(Some(El::from_node(doc.root_element())))
    }

    /// `[(id, type, target part)]` of a part; an id given twice keeps its place and takes the last value.
    fn rels(&mut self, part: &str) -> Result<Rels, Unreadable> {
        let (folder, base) = part.rsplit_once('/').unwrap_or(("", part));
        let mut out: Rels = Vec::new();
        let Some(root) = self.xml(&posix_join(&posix_join(folder, "_rels"), &format!("{base}.rels")))? else {
            return Ok(out);
        };
        let mut list = Vec::new();
        root.find_all(&[(REL, "Relationship")], &mut list);
        for rel in list {
            if rel.get("TargetMode") == Some("External") {
                continue;
            }
            let id = rel.get("Id").map(str::to_owned);
            let kind = rel.get("Type").unwrap_or("").to_owned();
            let target = posix_norm(&posix_join(folder, rel.get("Target").unwrap_or("")));
            match out.iter_mut().find(|(i, _, _)| *i == id) {
                Some(slot) => *slot = (id, kind, target),
                None => out.push((id, kind, target)),
            }
        }
        Ok(out)
    }

    /// The presentation part and the part names of its slides, in order.
    fn presentation(&mut self, path: &str) -> Result<(El, Vec<String>), Unreadable> {
        let main = "ppt/presentation.xml";
        let pres = self.xml(main)?.ok_or_else(|| Unreadable(format!("{path}: no {main}")))?;
        let rels = self.rels(main)?;
        let mut ids = Vec::new();
        pres.find_all(&[(P, "sldIdLst"), (P, "sldId")], &mut ids);
        let parts = ids
            .iter()
            .filter_map(|s| {
                let id = s.attr_ns(R, "id");
                rels.iter().find(|(i, _, _)| i.as_deref() == id).map(|(_, _, target)| target.clone())
            })
            .collect();
        Ok((pres, parts))
    }
}

/// `posixpath.join(a, b)`.
fn posix_join(a: &str, b: &str) -> String {
    if b.starts_with('/') || a.is_empty() {
        b.to_owned()
    } else if a.ends_with('/') {
        format!("{a}{b}")
    } else {
        format!("{a}/{b}")
    }
}

/// `posixpath.normpath(p)`.
fn posix_norm(p: &str) -> String {
    let root = match p.bytes().take_while(|b| *b == b'/').count() {
        0 => "",
        2 => "//",
        _ => "/",
    };
    let mut parts: Vec<&str> = Vec::new();
    for c in p.split('/').filter(|c| !matches!(*c, "" | ".")) {
        if c != ".." || (root.is_empty() && parts.last().is_none_or(|l| *l == "..")) {
            parts.push(c);
        } else {
            parts.pop();
        }
    }
    let s = format!("{root}{}", parts.join("/"));
    if s.is_empty() { ".".to_owned() } else { s }
}

// ---------------------------------------------------------------------------------------------------------------
// Translation against source
// ---------------------------------------------------------------------------------------------------------------
/// `(shape id, paragraph number)`; a missing id attribute is `None`, as Python prints it.
type Key = (String, usize);

struct Run {
    text: String,
    lang: Option<String>,
    /// `typeface` of `a:ea`.
    ea: Option<String>,
}

struct Para {
    key: Key,
    text: String,
    runs: Vec<Run>,
}

/// The runs of a paragraph and their properties; fields are skipped.
fn paragraph_runs(par: &El) -> Vec<(&str, Option<&El>)> {
    let runs = par.kids.iter().filter(|r| r.is((A, "r")));
    runs.map(|r| (r.find(&[(A, "t")]).map_or("", |t| t.text.as_str()), r.find(&[(A, "rPr")]))).collect()
}

fn joined(par: &El) -> String {
    paragraph_runs(par).iter().map(|(t, _)| *t).collect()
}

fn id_of(c: Option<&El>) -> String {
    c.map_or("?", |c| c.get("id").unwrap_or("None")).to_owned()
}

/// Every paragraph under a slide or notes root; a paragraph inside two shapes counts for the first.
fn paragraphs(root: &El) -> Vec<Para> {
    let mut out = Vec::new();
    let mut seen: HashSet<*const El> = HashSet::new();
    for tag in [(P, "sp"), (P, "graphicFrame")] {
        for shape in root.all(tag) {
            let sid = id_of(shape.all((P, "cNvPr")).first().copied());
            for (i, par) in shape.all((A, "p")).into_iter().enumerate() {
                if !seen.insert(std::ptr::from_ref(par)) {
                    continue;
                }
                let runs = paragraph_runs(par)
                    .into_iter()
                    .map(|(t, rpr)| Run {
                        text: t.to_owned(),
                        lang: rpr.and_then(|r| r.get("lang")).map(str::to_owned),
                        ea: rpr.and_then(|r| r.find(&[(A, "ea")])).and_then(|e| e.get("typeface")).map(str::to_owned),
                    })
                    .collect();
                out.push(Para { key: (sid.clone(), i + 1), text: joined(par), runs });
            }
        }
    }
    out
}

fn notes_of(root: &El) -> Vec<Para> {
    paragraphs(root).into_iter().filter(|p| !blank(&p.text)).collect()
}

fn blank(s: &str) -> bool {
    text::strip(s).is_empty()
}

struct Slide {
    hidden: bool,
    paras: Vec<Para>,
    notes: Vec<Para>,
}

struct Deck {
    slides: Vec<Slide>,
    title: String,
    /// author, last modified by, company
    people: [(&'static str, String); 3],
    comments: usize,
}

fn read_deck(path: &str) -> Result<Deck, Unreadable> {
    let mut pkg = Package::open(path)?;
    let (_, parts) = pkg.presentation(path)?;
    let mut slides = Vec::new();
    for part in parts {
        let Some(root) = pkg.xml(&part)? else { continue };
        let mut notes = Vec::new();
        for (_, kind, target) in pkg.rels(&part)? {
            if kind.ends_with(NOTES_TYPE)
                && let Some(n) = pkg.xml(&target)?
            {
                notes = notes_of(&n);
            }
        }
        slides.push(Slide { hidden: root.get("show") == Some("0"), paras: paragraphs(&root), notes });
    }
    let core = pkg.xml("docProps/core.xml")?;
    let app = pkg.xml("docProps/app.xml")?;
    let of = |part: &Option<El>, tag: Tag| part.as_ref().map_or(String::new(), |c| c.child_text(tag));
    Ok(Deck {
        slides,
        title: of(&core, (DC, "title")),
        people: [
            ("author", of(&core, (DC, "creator"))),
            ("last modified by", of(&core, (CP, "lastModifiedBy"))),
            ("company", of(&app, (EP, "Company"))),
        ],
        comments: pkg.names.iter().filter(|n| n.starts_with("ppt/comments/") && n.ends_with(".xml")).count(),
    })
}

fn is_match(rx: &StaticRe, s: &str) -> bool {
    rx.get().is_some_and(|r| r.is_match(s))
}

fn count(rx: &StaticRe, s: &str) -> usize {
    rx.get().map_or(0, |r| r.find_iter(s).len())
}

fn has_source_script(s: &str, src: &str) -> bool {
    match src {
        "vi" => is_match(&VI_MARKS, s),
        "ja" => is_match(&JA_CHARS, s),
        _ => false,
    }
}

/// Multiset of numbers in a text, separators normalised for the language (vi: 1.234,5; en / ja: 1,234.5).
fn numbers(s: &str, lang: &str) -> Vec<String> {
    let (thousands, decimal) = if lang == "vi" { ('.', ',') } else { (',', '.') };
    let norm = text::nfkc(s);
    let three = |g: &str| text::len(g) == 3;
    let mut out = Vec::new();
    for tok in NUMBER.get().map(|r| r.findall(&norm)).unwrap_or_default() {
        let groups: Vec<&str> = tok.split(['.', ',']).collect();
        if groups.len() > 2 && !groups.iter().skip(1).all(|g| three(g)) {
            out.push(tok.to_owned()); // a version, an ID or a date such as 1.2.0: compared as written
            continue;
        }
        let (whole, tail) = tok.rsplit_once(decimal).unwrap_or((tok, ""));
        let mut value = whole.to_owned();
        if whole.contains(thousands) && whole.split(thousands).skip(1).all(three) {
            value = whole.replace(thousands, "");
        }
        if !tail.is_empty() {
            value = format!("{value}.{tail}");
        }
        out.push(match text::py_float(&value) {
            Some(v) if v.abs() < 1e12 => format!("{v:.6}").trim_end_matches('0').trim_end_matches('.').to_owned(),
            _ => tok.to_owned(),
        });
    }
    out.sort();
    out
}

struct Item {
    error: bool,
    code: &'static str,
    at: String,
    message: String,
}

impl Item {
    fn level(&self) -> &'static str {
        if self.error { "ERROR" } else { "CHECK" }
    }
}

#[derive(Default)]
struct Report {
    items: Vec<Item>,
}

impl Report {
    fn error(&mut self, code: &'static str, at: &str, message: String) {
        self.items.push(Item { error: true, code, at: at.to_owned(), message });
    }
    fn check(&mut self, code: &'static str, at: &str, message: String) {
        self.items.push(Item { error: false, code, at: at.to_owned(), message });
    }
}

struct Pair<'a> {
    src: &'a str,
    to: &'a str,
    ea_font: Option<&'a str>,
    tag: &'a str,
    jp_space: &'a str,
}

fn place(slide: usize, key: &Key, notes: bool) -> String {
    format!("slide {slide}{} shape {} para {}", if notes { " notes" } else { "" }, key.0, key.1)
}

/// `text.strip()[:n]`.
fn head(s: &str, n: isize) -> &str {
    text::slice(text::strip(s), 0, Some(n))
}

fn check_text_pairs(rep: &mut Report, slide: usize, src: &[Para], tgt: &[Para], a: &Pair, notes: bool) {
    let by_key = |list: &[Para]| -> BTreeMap<Key, String> {
        list.iter().map(|p| (p.key.clone(), p.text.clone())).collect()
    };
    let (src_by_key, tgt_by_key) = (by_key(src), by_key(tgt));
    let translated = a.src != a.to;
    for p in tgt {
        let loc = place(slide, &p.key, notes);
        let own_script = has_source_script(&p.text, a.src);
        if translated && own_script {
            rep.error("LEFTOVER", &loc, format!("source-language text left: {}", head(&p.text, 80)));
        }
        if let Some(s) = src_by_key.get(&p.key) {
            let t = text::strip(&p.text);
            if translated && !t.is_empty() && text::casefold(t) == text::casefold(text::strip(s)) {
                let words = count(&WORD, &p.text);
                if a.src == "en" && words >= 3 {
                    rep.error("LEFTOVER", &loc, format!("paragraph identical to the source: {}", head(t, 80)));
                } else if words + count(&JA_CHARS, &p.text) >= 1 && !own_script {
                    let m = format!("identical to the source (a name or term may stay): {}", head(t, 80));
                    rep.check("SAME", &loc, m);
                }
            }
            let (x, y) = (numbers(s, a.src), numbers(&p.text, a.to));
            // "1.240 triệu" and "12億4,000万" have other digits and the same value
            let amounts = |t: &str, lang: &str| crate::fact_check::amounts(t, lang).ok();
            if x != y && amounts(s, a.src).is_none_or(|v| amounts(&p.text, a.to) != Some(v)) {
                let m = format!("numbers differ: missing {}, extra {}", surplus(&x, &y), surplus(&y, &x));
                rep.check("NUMBERS", &loc, m);
            }
        }
        if !notes {
            check_runs(rep, &loc, &p.runs, a);
        }
    }
    if !notes {
        let sides = [
            (&src_by_key, &tgt_by_key, "source paragraph has no partner in the translation"),
            (&tgt_by_key, &src_by_key, "paragraph not in the source"),
        ];
        for (have, other, message) in sides {
            for (key, t) in have {
                if !other.contains_key(key) && !blank(t) {
                    rep.check("STRUCTURE", &place(slide, key, false), message.to_owned());
                }
            }
        }
    }
}

/// The numbers `a` has more often than `b`, or `-`.
fn surplus(a: &[String], b: &[String]) -> String {
    let n = |list: &[String], x: &String| list.iter().filter(|y| *y == x).count();
    let more: BTreeSet<&str> = a.iter().filter(|x| n(a, x) > n(b, x)).map(String::as_str).collect();
    if more.is_empty() { "-".to_owned() } else { more.into_iter().collect::<Vec<_>>().join(", ") }
}

fn check_runs(rep: &mut Report, loc: &str, runs: &[Run], a: &Pair) {
    for r in runs.iter().filter(|r| !blank(&r.text)) {
        let lang = r.lang.as_deref().filter(|l| !l.is_empty());
        let good = lang.is_some_and(|l| l.starts_with(a.tag));
        let wrong_lang =
            || format!("run language {}, expected {}: {}", lang.unwrap_or("not set"), a.tag, head(&r.text, 40));
        if a.to == "ja" && is_match(&JA_CHARS, &r.text) {
            match (r.ea.as_deref().filter(|f| !f.is_empty()), a.ea_font) {
                (None, _) => {
                    let m = format!("Japanese run without an East Asian font (a:ea): {}", head(&r.text, 40));
                    rep.error("FONT", loc, m);
                }
                (Some(face), Some(want)) if face != want => {
                    rep.error("FONT", loc, format!("East Asian font {face}, expected {want}: {}", head(&r.text, 40)));
                }
                _ => {}
            }
            if !good {
                rep.error("LANG", loc, wrong_lang());
            }
        } else if a.to != "ja" && r.text.contains(|c: char| c.is_ascii_alphabetic()) && lang.is_some() && !good {
            rep.check("LANG", loc, wrong_lang());
        }
    }
}

fn check_spaces(rep: &mut Report, deck: &Deck, a: &Pair) {
    if a.to != "ja" {
        return;
    }
    let find = |rx: &StaticRe| -> Vec<(String, String)> {
        let mut out = Vec::new();
        for (n, slide) in deck.slides.iter().enumerate() {
            for p in &slide.paras {
                for m in rx.get().map(|r| r.findall(&p.text)).unwrap_or_default() {
                    out.push((place(n + 1, &p.key, false), m.to_owned()));
                }
            }
        }
        out
    };
    let (space, none) = (find(&JA_SPACE_LATIN), find(&JA_NOSPACE_LATIN));
    let (bad, why) = match a.jp_space {
        "none" => (space, "space between Japanese and Latin / digit".to_owned()),
        "space" => (none, "no space between Japanese and Latin / digit".to_owned()),
        _ if !space.is_empty() && !none.is_empty() => {
            let why = format!(
                "mixed spacing between Japanese and Latin / digit ({} with a space, {} without); less used style",
                space.len(),
                none.len()
            );
            (if space.len() <= none.len() { space } else { none }, why)
        }
        _ => return,
    };
    for (loc, sample) in bad {
        rep.check("SPACE", &loc, format!("{why}: \"{sample}\""));
    }
}

fn check(src_path: &str, tgt_path: &str, a: &Pair) -> Result<Report, Unreadable> {
    let (src, tgt) = (read_deck(src_path)?, read_deck(tgt_path)?);
    let mut rep = Report::default();
    let (ns, nt) = (src.slides.len(), tgt.slides.len());
    if ns != nt {
        rep.error("SLIDES", "deck", format!("slide count {ns} in the source, {nt} in the translation"));
    }
    for (i, _) in tgt.slides.iter().enumerate().filter(|(_, t)| t.hidden) {
        rep.check("SLIDES", &format!("slide {}", i + 1), "hidden slide".to_owned());
    }
    for (i, (s, t)) in src.slides.iter().zip(&tgt.slides).enumerate() {
        check_text_pairs(&mut rep, i + 1, &s.paras, &t.paras, a, false);
        if !s.notes.is_empty() && t.notes.is_empty() {
            let m = "the source has speaker notes, the translation has none".to_owned();
            rep.error("NOTES", &format!("slide {} notes", i + 1), m);
        }
        check_text_pairs(&mut rep, i + 1, &s.notes, &t.notes, a, true);
    }
    check_spaces(&mut rep, &tgt, a);
    let title = &tgt.title;
    if !title.is_empty() && a.src != a.to && (has_source_script(title, a.src) || *title == src.title) {
        let m = format!("title still in the source language: {}", text::slice(title, 0, Some(80)));
        rep.check("METADATA", "docProps", m);
    }
    for (key, v) in tgt.people.iter().filter(|(_, v)| !v.is_empty()) {
        let m = format!("{key} is set ({}): check before the file goes out", text::slice(v, 0, Some(60)));
        rep.check("METADATA", "docProps", m);
    }
    if tgt.comments > 0 {
        rep.check("COMMENTS", "ppt/comments", format!("{} comment file(s) in the translation", tgt.comments));
    }
    Ok(rep)
}

// ---------------------------------------------------------------------------------------------------------------
// Text mode: the text of one deck on its own (size, line length, density, fit, sample text left)
// ---------------------------------------------------------------------------------------------------------------
const EMU_PT: f64 = 12700.0;
const HARD_FLOOR_PT: f64 = 12.0; // slide 7.5 in (540 pt) high, as the minimum of each mode
const REF_HEIGHT_PT: f64 = 540.0;
const PH_NEEDS_CONTENT: &[&str] =
    &["title", "ctrTitle", "subTitle", "body", "obj", "pic", "chart", "tbl", "media", "dgm", "clipArt"];

fn emu(v: i64) -> f64 {
    v as f64 / EMU_PT
}

/// Width units: a wide (Japanese / Chinese) character counts 2, any other 1.
fn units(s: &str) -> i64 {
    s.chars().map(|c| if text::east_asian_wide(c) { 2 } else { 1 }).sum()
}

/// Estimated width in em: wide characters 1.0, others 0.5, a space 0.3. Compensated, as `sum` of Python 3.12.
fn text_em(s: &str) -> f64 {
    let (mut sum, mut lost) = (0.0_f64, 0.0_f64);
    for c in s.chars() {
        let x = if text::east_asian_wide(c) {
            1.0
        } else if c == ' ' {
            0.3
        } else {
            0.5
        };
        let t = sum + x;
        lost += if sum.abs() >= x { (sum - t) + x } else { (x - t) + sum };
        sum = t;
    }
    sum + lost
}

fn ph_kind(ph: &El) -> &'static str {
    match ph.get("type") {
        Some("title" | "ctrTitle") => "title",
        Some("ftr") => "ftr",
        Some("dt") => "dt",
        Some("sldNum") => "sldNum",
        Some("hdr") => "hdr",
        _ => "body",
    }
}

/// `sz` in points; `None` for a missing, empty or bad value.
fn size_attr(el: &El) -> Option<f64> {
    el.int("sz").map(|v| v as f64 / 100.0)
}

fn lvl_size(style: Option<&El>, lvl: i64) -> Option<f64> {
    let name = format!("lvl{}pPr", lvl + 1);
    let of_level = style?.kids.iter().filter(|k| k.ns == A && k.name == name);
    of_level.flat_map(|k| k.find(&[(A, "defRPr")])).next().and_then(size_attr)
}

fn sp_tree(root: &El) -> Option<&El> {
    root.find(&[(P, "cSld"), (P, "spTree")])
}

/// The placeholder of a layout / master that a slide placeholder inherits from (idx first, then type).
fn find_placeholder<'a>(root: Option<&'a El>, ph: Option<&El>) -> Option<&'a El> {
    let (root, ph) = (root?, ph?);
    let idx = ph.get("idx");
    let by_type = idx.is_none() || root.name.ends_with("sldMaster");
    let mut best = None;
    for sp in sp_tree(root)?.all((P, "sp")) {
        let Some(cand) = sp.find(&[(P, "nvSpPr"), (P, "nvPr"), (P, "ph")]) else { continue };
        if idx.is_some() && cand.get("idx") == idx {
            return Some(sp);
        }
        if best.is_none() && by_type && ph_kind(cand) == ph_kind(ph) {
            best = Some(sp);
        }
    }
    best
}

/// Width and height of the box of a shape, in points.
fn box_pt(sp: &El) -> Option<(f64, f64)> {
    let x = sp.find(&[(P, "spPr"), (A, "xfrm")]).or_else(|| sp.find(&[(P, "xfrm")]))?;
    let (off, ext) = (x.find(&[(A, "off")])?, x.find(&[(A, "ext")])?);
    off.int("x")?;
    off.int("y")?;
    Some((emu(ext.int("cx")?), emu(ext.int("cy")?)))
}

struct TextSlide {
    root: Rc<El>,
    layout: Option<Rc<El>>,
    master: Option<Rc<El>>,
    notes: Vec<Para>,
}

struct TextDeck {
    /// width and height in points
    frame: (f64, f64),
    slides: Vec<TextSlide>,
    title: String,
    pres: El,
}

fn read_text_deck(path: &str) -> Result<TextDeck, Unreadable> {
    let mut pkg = Package::open(path)?;
    let (pres, parts) = pkg.presentation(path)?;
    let size = pres.find(&[(P, "sldSz")]);
    let frame = size.and_then(|s| Some((emu(s.int("cx")?), emu(s.int("cy")?)))).unwrap_or((960.0, 540.0));
    // layouts and masters are shared by many slides
    let mut cache: HashMap<String, Option<Rc<El>>> = HashMap::new();
    let mut part_root = |pkg: &mut Package, name: &str| -> Result<Option<Rc<El>>, Unreadable> {
        if let Some(hit) = cache.get(name) {
            return Ok(hit.clone());
        }
        let el = pkg.xml(name)?.map(Rc::new);
        cache.insert(name.to_owned(), el.clone());
        Ok(el)
    };
    let mut slides = Vec::new();
    for part in parts {
        let Some(root) = part_root(&mut pkg, &part)? else { continue };
        let mut slide = TextSlide { root, layout: None, master: None, notes: Vec::new() };
        for (_, kind, target) in pkg.rels(&part)? {
            if kind.ends_with("/slideLayout") {
                slide.layout = part_root(&mut pkg, &target)?;
                for (_, lkind, ltarget) in pkg.rels(&target)? {
                    if lkind.ends_with("/slideMaster") {
                        slide.master = part_root(&mut pkg, &ltarget)?;
                    }
                }
            } else if kind.ends_with(NOTES_TYPE)
                && let Some(n) = part_root(&mut pkg, &target)?
            {
                slide.notes = notes_of(&n);
            }
        }
        slides.push(slide);
    }
    let title = pkg.xml("docProps/core.xml")?.map_or(String::new(), |c| c.child_text((DC, "title")));
    Ok(TextDeck { frame, slides, title, pres })
}

struct TextPara<'a> {
    text: String,
    /// `(characters, size PowerPoint would show)` of the runs with text
    runs: Vec<(usize, Option<f64>)>,
    ppr: Option<&'a El>,
}

struct Shape<'a> {
    id: String,
    role: &'static str,
    /// `type` of the placeholder
    kind: Option<&'a str>,
    frame: Option<(f64, f64)>,
    /// The fit of the text can be estimated: not grouped, not a table, wraps, does not grow.
    judged: bool,
    /// left, top, right, bottom
    insets: [f64; 4],
    paras: Vec<TextPara<'a>>,
}

/// The text shapes of a slide, groups included.
fn shapes<'a>(parent: &'a El, grouped: bool, slide: &'a TextSlide, default: Option<&El>, out: &mut Vec<Shape<'a>>) {
    for el in &parent.kids {
        if el.is((P, "sp")) || el.is((P, "graphicFrame")) {
            out.push(build_shape(el, slide, default, grouped));
        } else if el.is((P, "grpSp")) {
            shapes(el, true, slide, default, out);
        }
    }
}

fn build_shape<'a>(el: &'a El, slide: &'a TextSlide, default: Option<&El>, grouped: bool) -> Shape<'a> {
    let is_sp = el.is((P, "sp"));
    let nv = el.find(&[(P, if is_sp { "nvSpPr" } else { "nvGraphicFramePr" })]);
    let ph = nv.and_then(|n| n.find(&[(P, "nvPr"), (P, "ph")]));
    let kind = ph.and_then(|p| p.get("type"));
    let role = if kind == Some("subTitle") { "subtitle" } else { ph.map_or("body", ph_kind) };
    let body = if is_sp { el.find(&[(P, "txBody")]) } else { None };
    let (layout, master) = (slide.layout.as_deref(), slide.master.as_deref());
    let (lay, mas) = (find_placeholder(layout, ph), find_placeholder(master, ph));
    let list_style = |sp: Option<&'a El>| sp.and_then(|s| s.find(&[(P, "txBody"), (A, "lstStyle")]));
    let style_name = match (role, ph) {
        ("title", _) => "titleStyle",
        (_, Some(_)) => "bodyStyle",
        _ => "otherStyle",
    };
    // the size: the run, else the shape, layout and master text styles, else the deck default
    let styles = [
        body.and_then(|b| b.find(&[(A, "lstStyle")])),
        list_style(lay),
        list_style(mas),
        master.and_then(|m| m.find(&[(P, "txStyles")])).and_then(|t| t.find(&[(P, style_name)])),
        default,
    ];
    let bpr = body.and_then(|b| b.find(&[(A, "bodyPr")]));
    let norm = bpr.and_then(|b| b.find(&[(A, "normAutofit")]));
    let scale = norm.and_then(|n| n.int_or("fontScale", 100_000)).map_or(1.0, |v| v as f64 / 100_000.0);
    let grows = norm.is_none() && bpr.is_some_and(|b| b.find(&[(A, "spAutoFit")]).is_some());
    let no_wrap = bpr.and_then(|b| b.get("wrap")) == Some("none");
    let insets = bpr.and_then(|b| {
        let side = |name: &str, default: i64| b.int_or(name, default).map(emu);
        Some([side("lIns", 91_440)?, side("tIns", 45_720)?, side("rIns", 91_440)?, side("bIns", 45_720)?])
    });
    let paras = el.all((A, "p")).into_iter().map(|par| {
        let ppr = par.find(&[(A, "pPr")]);
        let lvl = ppr.and_then(|p| p.int_or("lvl", 0)).unwrap_or(0).min(8);
        let size = |rpr: Option<&El>| {
            rpr.and_then(size_attr).or_else(|| styles.iter().find_map(|s| lvl_size(*s, lvl))).map(|s| s * scale)
        };
        let runs = paragraph_runs(par);
        let runs = runs.into_iter().filter(|(t, _)| !blank(t)).map(|(t, rpr)| (text::len(t), size(rpr))).collect();
        TextPara { text: joined(par), runs, ppr }
    });
    Shape {
        id: id_of(nv.and_then(|n| n.find(&[(P, "cNvPr")]))),
        role,
        kind,
        frame: box_pt(el).or_else(|| lay.and_then(box_pt)).or_else(|| mas.and_then(box_pt)),
        judged: is_sp && !grouped && !no_wrap && !grows,
        insets: insets.unwrap_or([7.2, 3.6, 7.2, 3.6]),
        paras: paras.collect(),
    }
}

/// Median size of the characters of a shape (pt), or `None` when no run has a resolved size.
fn median_size(s: &Shape) -> Option<f64> {
    let mut pairs: Vec<(f64, usize)> =
        s.paras.iter().flat_map(|p| &p.runs).filter_map(|(n, size)| size.map(|x| (x, *n))).collect();
    pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
    let total: usize = pairs.iter().map(|(_, n)| n).sum();
    let mut acc = 0;
    pairs.into_iter().find(|(_, n)| {
        acc += n;
        acc * 2 >= total
    }).map(|(size, _)| size)
}

/// `(indent, line spacing, space before)` of a paragraph; a bad value stops the reading there.
fn spacing(ppr: Option<&El>) -> (f64, f64, f64) {
    let (mut indent, mut pct, mut before) = (0.0, 1.0, 0.0);
    let mut read = || {
        let ppr = ppr?;
        indent = emu(ppr.int_or("marL", 0)?);
        if let Some(e) = ppr.find(&[(A, "lnSpc"), (A, "spcPct")]) {
            pct = e.int("val")? as f64 / 100_000.0;
        }
        if let Some(e) = ppr.find(&[(A, "spcBef"), (A, "spcPts")]) {
            before = e.int("val")? as f64 / 100.0;
        }
        Some(())
    };
    read();
    (indent, pct, before)
}

/// `(needed pt, available pt)` for the text of a shape, or `None` when the box cannot be judged.
fn estimate_height(s: &Shape) -> Option<(f64, f64)> {
    let (w, h) = s.frame.filter(|_| s.judged)?;
    let [left, top, right, bottom] = s.insets;
    let (width, height) = (w - left - right, h - top - bottom);
    if width <= 0.0 || height <= 0.0 {
        return None;
    }
    let mut need = 0.0;
    for p in &s.paras {
        let size = p.runs.iter().filter_map(|r| r.1).reduce(f64::max).unwrap_or(18.0);
        let (indent, pct, before) = spacing(p.ppr);
        let mut lines = 1;
        if !blank(&p.text) {
            let avail = num::trunc((width - indent).max(size) * 100.0).max(1);
            let wanted = num::trunc(text_em(&p.text) * size * 100.0);
            lines = num::floor_div(-wanted, avail).map_or(1, |q| -q).max(1);
        }
        need += lines as f64 * size * 1.2 * pct + before;
    }
    Some((need, height))
}

struct TextArgs<'a> {
    mode: &'a str,
    max_line: i64,
    max_title: i64,
    max_slide: i64,
    min_chars: i64,
}

struct Info<'a> {
    width_in: f64,
    height_in: f64,
    mode: &'a str,
    min_pt: f64,
    floor_pt: f64,
    unresolved: usize,
}

fn any(list: &[&StaticRe], s: &str) -> bool {
    list.iter().any(|r| is_match(r, s))
}

fn check_text_deck<'a>(path: &str, a: &TextArgs<'a>) -> Result<(Report, Info<'a>), Unreadable> {
    let deck = read_text_deck(path)?;
    let mut rep = Report::default();
    let scale = deck.frame.1 / REF_HEIGHT_PT;
    let least = match a.mode {
        "read" => 13.5,
        "present" => 21.0,
        _ => 16.5,
    };
    let (floor, mode_min) = (HARD_FLOOR_PT * scale, least * scale);
    let default = deck.pres.find(&[(P, "defaultTextStyle")]);
    let mut unresolved = 0;
    for (i, slide) in deck.slides.iter().enumerate() {
        let n = i + 1;
        let mut body_units = 0;
        let mut list = Vec::new();
        if let Some(tree) = sp_tree(&slide.root) {
            shapes(tree, false, slide, default, &mut list);
        }
        for s in &list {
            check_shape(&mut rep, n, s, a, (floor, mode_min), &mut body_units, &mut unresolved);
        }
        if body_units > a.max_slide {
            let m = format!("body text {body_units} width units, limit {}", a.max_slide);
            rep.check("DENSE", &format!("slide {n}"), m);
        }
        for p in &slide.notes {
            if any(&PLACEHOLDER_ERROR, text::strip(&p.text)) {
                rep.error("PLACEHOLDER", &place(n, &p.key, true), format!("sample text left: {}", head(&p.text, 80)));
            } else if any(&PLACEHOLDER_CHECK, text::strip(&p.text)) {
                rep.check("PLACEHOLDER", &place(n, &p.key, true), format!("unfinished text: {}", head(&p.text, 80)));
            }
        }
    }
    if DEFAULT_TITLES.contains(&text::casefold(&deck.title).as_str()) {
        rep.check("METADATA", "docProps", format!("title is the PowerPoint default: {}", deck.title));
    }
    let info = Info {
        width_in: num::round_n(deck.frame.0 / 72.0, 2),
        height_in: num::round_n(deck.frame.1 / 72.0, 2),
        mode: a.mode,
        min_pt: num::round_n(mode_min, 1),
        floor_pt: num::round_n(floor, 1),
        unresolved,
    };
    Ok((rep, info))
}

/// One text shape. Footer, date and slide-number placeholders are judged like any shape, as the Python code does
/// (its `role == "footer"` never holds).
fn check_shape(
    rep: &mut Report,
    n: usize,
    s: &Shape,
    a: &TextArgs,
    (floor, mode_min): (f64, f64),
    body_units: &mut i64,
    unresolved: &mut usize,
) {
    let loc = format!("slide {n} shape {}", s.id);
    let texts: Vec<&str> = s.paras.iter().map(|p| text::strip(&p.text)).collect();
    let full = texts.iter().filter(|t| !t.is_empty()).copied().collect::<Vec<_>>().join(" ");
    if full.is_empty() {
        if let Some(kind) = s.kind.filter(|k| PH_NEEDS_CONTENT.contains(k)) {
            let m = format!("empty {kind} placeholder (a prompt shows in edit view, nothing when shown)");
            rep.check("EMPTY", &loc, m);
        }
        return;
    }
    let title = s.role == "title";
    let (limit, what) = if title { (a.max_title, "title") } else { (a.max_line, "paragraph") };
    for (i, t) in texts.iter().enumerate().filter(|(_, t)| !t.is_empty()) {
        let at = format!("{loc} para {}", i + 1);
        if any(&PLACEHOLDER_ERROR, t) {
            rep.error("PLACEHOLDER", &at, format!("sample text left: {}", head(t, 80)));
        } else if any(&PLACEHOLDER_CHECK, t)
            || LABEL_ONLY.contains(&text::casefold(t).trim_end_matches([' ', ':', '：']))
        {
            rep.check("PLACEHOLDER", &at, format!("unfinished or label-only text: {}", head(t, 80)));
        }
        let u = units(t);
        if u > limit {
            rep.check("LINELEN", &at, format!("{u} width units, limit {limit} ({what}): {}", head(t, 60)));
        }
    }
    if matches!(s.role, "body" | "subtitle") {
        *body_units += texts.iter().map(|t| units(t)).sum::<i64>();
    }
    if s.role == "body" && units(&full) >= a.min_chars {
        let start = head(&full, 50);
        match median_size(s) {
            None => *unresolved += 1,
            Some(size) if size < floor => {
                rep.error("SIZE", &loc, format!("body text {size:.1} pt, hard floor {floor:.1} pt: {start}"));
            }
            Some(size) if size < mode_min => {
                let m = format!("body text {size:.1} pt, minimum for mode {} is {mode_min:.1} pt: {start}", a.mode);
                rep.check("SIZE", &loc, m);
            }
            Some(_) => {}
        }
    }
    if let Some((need, height)) = estimate_height(s).filter(|(need, height)| *need > height * 1.15) {
        let (need, height) = (num::trunc(need), num::trunc(height));
        let m = format!("estimate: the text needs about {need} pt of height, the box has {height} pt");
        rep.check("FIT", &loc, m);
    }
}

fn frame_name(width: f64, height: f64) -> String {
    let ratio = if height == 0.0 { 0.0 } else { width / height };
    let known = [("16:9", 16.0 / 9.0), ("16:10", 1.6), ("4:3", 4.0 / 3.0)];
    match known.iter().find(|(_, v)| (ratio - v).abs() < 0.02) {
        Some((label, _)) => (*label).to_owned(),
        None => format!("ratio {ratio:.2}"),
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Output
// ---------------------------------------------------------------------------------------------------------------
/// `next`: `None` = no `truncated` / `next` fields (the `--full` file); `Some(v)` = the printed form.
fn json(items: &[Item], counts: (usize, usize), info: Option<&Info>, next: Option<Option<&str>>) -> String {
    let list = items.iter().map(|i| {
        obj! {
            "level" => i.level(), "code" => i.code, "where" => i.at.as_str(), "message" => i.message.as_str()
        }
    });
    let mut v = obj! {
        "findings" => Value::Array(list.collect()), "errors" => counts.0, "checks" => counts.1,
        "overflow" => if info.is_some() { "estimated" } else { "not checked" }
    };
    if let Value::Object(m) = &mut v {
        if let Some(i) = info {
            let frame = obj! {
                "width_in" => f64_value(i.width_in), "height_in" => f64_value(i.height_in), "mode" => i.mode,
                "min_pt" => f64_value(i.min_pt), "floor_pt" => f64_value(i.floor_pt), "unresolved" => i.unresolved
            };
            m.insert("frame".to_owned(), frame);
        }
        if let Some(next) = next {
            m.insert("truncated".to_owned(), Value::from(next.is_some()));
            m.insert("next".to_owned(), next.map_or(Value::Null, Value::from));
        }
    }
    pyjson::dumps(&v, Opts::utf8().indent(1))
}

/// Print the report (text or JSON) under the output contract; the exit code.
fn emit(rep: &Report, a: &Args, rest: &str, header: &[String], info: Option<&Info>) -> Result<i32, QErr> {
    let items = &rep.items;
    let errors = items.iter().filter(|i| i.error).count();
    let checks = items.len() - errors;
    let counts = (errors, checks);
    let full = a.value("full").filter(|f| !f.is_empty());
    if let Some(f) = full {
        qlib::fs::write_text_native(Path::new(f), &json(items, counts, info, None))?;
    }
    let rest = full.unwrap_or(rest);
    if a.flag("json") {
        let mut shown: &[Item] = items;
        let mut s = json(shown, counts, info, Some(None));
        while text::len(&s) > OUTPUT_CAP && !shown.is_empty() {
            shown = shown.get(..shown.len() / 2).unwrap_or(&[]);
            s = json(shown, counts, info, Some(Some(rest)));
        }
        out::line(&s);
    } else {
        out::line(&format!("pptx_check: {errors} error(s), {checks} check(s)"));
        header.iter().for_each(|l| out::line(l));
        let limit = usize::try_from(a.int("limit").unwrap_or(40)).ok().filter(|&l| l > 0).unwrap_or(usize::MAX);
        let mut size = 200 + header.iter().map(|l| text::len(l) + 1).sum::<usize>();
        let mut shown = 0;
        for i in items.iter().take(limit) {
            let line = format!("{:<5} {:<11} {}: {}", i.level(), i.code, i.at, i.message);
            let len = text::len(&line);
            if size + len + 200 > OUTPUT_CAP {
                break;
            }
            out::line(&line);
            size += len + 1;
            shown += 1;
        }
        if shown < items.len() {
            out::line(&format!("... {} more line(s). All of them: {rest}", items.len() - shown));
        }
    }
    Ok(i32::from(errors > 0 || (a.flag("strict") && checks > 0)))
}

/// `q write pptx-check …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = args::parse(&SPEC, argv)? else {
        return Ok(0);
    };
    let bad_use = |m: &str| Err(QErr::usage(format!("q write pptx-check: {m}")));
    let value = |name: &str| a.value(name).filter(|v| !v.is_empty());
    let (from, to, files) = (value("from"), value("to"), a.pos_all("files"));
    let full = value("full").filter(|f| Path::new(f).exists());
    let exists = |f: &str| {
        out::line(&format!("pptx_check: --full {f} already exists; nothing was written. Fix: give a new file name"));
        Ok(2)
    };
    let unreadable = |e: Unreadable| {
        out::line(&format!("pptx_check: cannot read - {}", e.0));
        Ok(2)
    };
    if let Some(deck) = value("text") {
        if !files.is_empty() || from.is_some() || to.is_some() {
            return bad_use("--text takes one deck and no source / --from / --to");
        }
        if let Some(f) = full {
            return exists(f);
        }
        let int = |name: &str, default: i64| a.int(name).unwrap_or(default);
        let t = TextArgs {
            mode: a.value("mode").unwrap_or("balanced"),
            max_line: int("max-line", 110),
            max_title: int("max-title", 70),
            max_slide: int("max-slide", 600),
            min_chars: int("min-chars", 40),
        };
        let (rep, i) = match check_text_deck(deck, &t) {
            Ok(x) => x,
            Err(e) => return unreadable(e),
        };
        let mut header = vec![
            format!(
                "frame: {:.2} x {:.2} in ({}), mode {}: body text at least {:.1} pt, hard floor {:.1} pt",
                i.width_in, i.height_in, frame_name(i.width_in, i.height_in), i.mode, i.min_pt, i.floor_pt
            ),
            "FIT: estimate only (box size, font size, average character width); look at rendered slides for real overflow"
                .to_owned(),
        ];
        if i.unresolved > 0 {
            header.push(format!("SIZE: {} shape(s) with no resolvable font size were not judged", i.unresolved));
        }
        let rest = format!("q write pptx-check --text {deck} --full pptx.json");
        return emit(&rep, &a, &rest, &header, Some(&i));
    }
    let ([source, translation], Some(src), Some(to)) = (files, from, to) else {
        return bad_use("give <source.pptx> <translation.pptx> --from .. --to .., or --text <deck.pptx>");
    };
    if let Some(f) = full {
        return exists(f);
    }
    let pair = Pair {
        src,
        to,
        ea_font: value("ea-font"),
        tag: value("lang-tag").unwrap_or(match to {
            "vi" => "vi-VN",
            "ja" => "ja-JP",
            _ => "en-",
        }),
        jp_space: a.value("jp-space").unwrap_or("consistent"),
    };
    let rep = match check(source, translation, &pair) {
        Ok(r) => r,
        Err(e) => return unreadable(e),
    };
    let rest = format!("q write pptx-check {source} {translation} --from {src} --to {to} --full pptx.json");
    emit(&rep, &a, &rest, &[OVERFLOW_LINE.to_owned()], None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_compile() {
        assert_eq!(qlib::re::force_all(&statics()), Vec::<String>::new());
    }

    #[test]
    fn numbers_follow_the_language() {
        assert_eq!(numbers("1.234 và 98,50", "vi"), numbers("1,234 and 98.5", "en"));
        // three groups that are not all of three digits stay as written, as in Python
        assert_eq!(numbers("1.234,5 1.2.0", "vi"), vec!["1.2.0", "1.234,5"]);
        assert_ne!(numbers("1.234", "vi"), numbers("1.234", "en"));
    }

    #[test]
    fn part_paths() {
        // posixpath.normpath
        for (p, want) in [("ppt/slides/../a.xml", "ppt/a.xml"), ("", "."), ("/ppt//b", "/ppt/b"), ("../a", "../a"), ("/..", "/")] {
            assert_eq!(posix_norm(p), want);
        }
    }

    #[test]
    fn leftover_and_font_of_a_translated_paragraph() {
        let run = |t: &str| Run { text: t.into(), lang: Some("ja-JP".into()), ea: None };
        let para = |t: &str| Para { key: ("2".into(), 1), text: t.into(), runs: vec![run(t)] };
        let a = Pair { src: "vi", to: "ja", ea_font: None, tag: "ja-JP", jp_space: "consistent" };
        let mut rep = Report::default();
        check_text_pairs(&mut rep, 1, &[para("Báo cáo 3")], &[para("報告 Báo cáo 4")], &a, false);
        assert_eq!(rep.items.iter().map(|i| i.code).collect::<Vec<_>>(), vec!["LEFTOVER", "NUMBERS", "FONT"]);
    }
}
