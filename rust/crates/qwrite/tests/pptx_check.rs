//! Ported from `plugins/q-write/tests/test_pptx_check.py`: small pptx files built here, then `q write pptx-check`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

mod common;

use common::{Tmp, Value, json};
use std::io::Write;

const NS_DECL: &str = "xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" \
    xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\" \
    xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"";
const REL_NS: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const DOC_REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const CONTENT_TYPES: &str =
    "<?xml version=\"1.0\"?><Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"/>";
const CORE_OPEN: &str = "<?xml version=\"1.0\"?><cp:coreProperties \
    xmlns:cp=\"http://schemas.openxmlformats.org/package/2006/metadata/core-properties\" \
    xmlns:dc=\"http://purl.org/dc/elements/1.1/\">";

/// `xml.sax.saxutils.escape`.
fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// (text, lang, East Asian typeface)
type Run = (String, Option<&'static str>, Option<&'static str>);
type Para = Vec<Run>;
type Shape = Vec<Para>;

fn run_of(text: &str, lang: Option<&'static str>, ea: Option<&'static str>) -> Run {
    (text.to_owned(), lang, ea)
}

fn vi(text: &str) -> Para {
    vec![run_of(text, Some("vi-VN"), None)]
}

fn ja(text: &str) -> Para {
    vec![run_of(text, Some("ja-JP"), Some("Meiryo UI"))]
}

fn run_xml((text, lang, ea): &Run) -> String {
    let attrs = lang.map_or(String::new(), |l| format!(" lang=\"{l}\""));
    let inner = ea.map_or(String::new(), |e| format!("<a:ea typeface=\"{e}\"/>"));
    format!("<a:r><a:rPr{attrs}>{inner}</a:rPr><a:t>{}</a:t></a:r>", escape(text))
}

/// A shape is a list of paragraphs; a paragraph is a list of runs.
fn shape_xml(sid: usize, paras: &Shape) -> String {
    let body: String =
        paras.iter().map(|par| format!("<a:p>{}</a:p>", par.iter().map(run_xml).collect::<String>())).collect();
    format!(
        "<p:sp><p:nvSpPr><p:cNvPr id=\"{sid}\" name=\"Text {sid}\"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr>\
         <p:spPr/><p:txBody><a:bodyPr/>{body}</p:txBody></p:sp>"
    )
}

fn slide_xml(shapes: &[Shape], hidden: bool, root: &str) -> String {
    let show = if hidden { " show=\"0\"" } else { "" };
    let body: String = shapes.iter().enumerate().map(|(i, paras)| shape_xml(i + 2, paras)).collect();
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><{root} {NS_DECL}{show}><p:cSld><p:spTree>\
         <p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>\
         {body}</p:spTree></p:cSld></{root}>"
    )
}

fn rels_xml(items: &[(String, &str, String)]) -> String {
    let body: String = items
        .iter()
        .map(|(i, t, target)| format!("<Relationship Id=\"{i}\" Type=\"{DOC_REL}/{t}\" Target=\"{target}\"/>"))
        .collect();
    format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?><Relationships xmlns=\"{REL_NS}\">{body}</Relationships>")
}

fn write_zip(path: &str, members: &[(String, String)]) {
    let mut z = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
    let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for (name, data) in members {
        z.start_file(name.as_str(), options).unwrap();
        z.write_all(data.as_bytes()).unwrap();
    }
    z.finish().unwrap();
}

fn member(name: impl Into<String>, data: impl Into<String>) -> (String, String) {
    (name.into(), data.into())
}

/// The members common to both builders: content types, presentation.xml and its relationships.
fn package(count: usize, size: Option<(u32, u32)>) -> Vec<(String, String)> {
    let ids: String = (1..=count).map(|n| format!("<p:sldId id=\"{}\" r:id=\"rId{n}\"/>", 256 + n)).collect();
    let size = size.map_or(String::new(), |(cx, cy)| format!("<p:sldSz cx=\"{cx}\" cy=\"{cy}\"/>"));
    let presentation = format!(
        "<?xml version=\"1.0\"?><p:presentation {NS_DECL}><p:sldIdLst>{ids}</p:sldIdLst>{size}</p:presentation>"
    );
    let rels: Vec<(String, &str, String)> =
        (1..=count).map(|n| (format!("rId{n}"), "slide", format!("slides/slide{n}.xml"))).collect();
    vec![
        member("[Content_Types].xml", CONTENT_TYPES),
        member("ppt/presentation.xml", presentation),
        member("ppt/_rels/presentation.xml.rels", rels_xml(&rels)),
    ]
}

#[derive(Clone, Default)]
struct Slide {
    shapes: Vec<Shape>,
    notes: Option<Vec<Shape>>,
    hidden: bool,
}

#[derive(Default)]
struct Meta {
    title: &'static str,
    author: &'static str,
    comments: bool,
}

const TITLE: Meta = Meta { title: "テスト報告", author: "", comments: false };

fn build(path: &str, slides: &[Slide], meta: &Meta) {
    let mut z = package(slides.len(), None);
    for (n, s) in slides.iter().enumerate().map(|(i, s)| (i + 1, s)) {
        z.push(member(format!("ppt/slides/slide{n}.xml"), slide_xml(&s.shapes, s.hidden, "p:sld")));
        if let Some(notes) = s.notes.as_ref().filter(|x| !x.is_empty()) {
            let rel = [("rId1".to_owned(), "notesSlide", format!("../notesSlides/notesSlide{n}.xml"))];
            z.push(member(format!("ppt/slides/_rels/slide{n}.xml.rels"), rels_xml(&rel)));
            z.push(member(format!("ppt/notesSlides/notesSlide{n}.xml"), slide_xml(notes, false, "p:notes")));
        }
    }
    let (title, author) = (escape(meta.title), escape(meta.author));
    let core = format!("{CORE_OPEN}<dc:title>{title}</dc:title><dc:creator>{author}</dc:creator></cp:coreProperties>");
    z.push(member("docProps/core.xml", core));
    if meta.comments {
        let comments = format!("<?xml version=\"1.0\"?><p:cmLst {NS_DECL}/>");
        z.push(member("ppt/comments/comment1.xml", comments));
    }
    write_zip(path, &z);
}

fn vi_deck() -> Vec<Slide> {
    vec![Slide {
        shapes: vec![vec![vi("Kết quả kiểm thử")], vec![vi("Tổng 1.314 ca, đạt 98,5 %"), vi("Phiên bản v1.2.0")]],
        notes: Some(vec![vec![vi("Ghi chú cho người trình bày: 3 điểm")]]),
        hidden: false,
    }]
}

fn ja_title() -> Para {
    ja("テスト結果")
}

fn ja_body() -> Shape {
    vec![ja("合計1,314件、合格98.5%"), ja("バージョンv1.2.0")]
}

fn ja_notes() -> Option<Vec<Shape>> {
    Some(vec![vec![ja("発表者メモ:3点")]])
}

fn ja_slide(title: Para, body: Shape, notes: Option<Vec<Shape>>, hidden: bool) -> Vec<Slide> {
    vec![Slide { shapes: vec![vec![title], body], notes, hidden }]
}

fn ja_deck() -> Vec<Slide> {
    ja_slide(ja_title(), ja_body(), ja_notes(), false)
}

fn with_title(title: Para) -> Vec<Slide> {
    ja_slide(title, ja_body(), ja_notes(), false)
}

fn with_body(body: Shape) -> Vec<Slide> {
    ja_slide(ja_title(), body, ja_notes(), false)
}

/// The findings of a `--json` report as (level, code).
fn findings(data: &Value) -> Vec<(&str, &str)> {
    let list = data["findings"].as_array().unwrap();
    list.iter().map(|f| (f["level"].as_str().unwrap(), f["code"].as_str().unwrap())).collect()
}

struct Checked {
    code: i32,
    data: Value,
}

impl Checked {
    fn found(&self) -> Vec<(&str, &str)> {
        findings(&self.data)
    }
}

fn check_pair(src: &str, tgt: &str, from: &str, to: &str, extra: &[&str]) -> Checked {
    let mut argv = vec!["pptx-check", src, tgt, "--from", from, "--to", to, "--json"];
    argv.extend_from_slice(extra);
    let (out, _, code) = common::run(&argv);
    Checked { code, data: json(&out) }
}

/// The Python `setUp` + `run_check`: the vi source deck against `slides`.
fn run_check(slides: &[Slide], extra: &[&str], meta: &Meta) -> Checked {
    let tmp = Tmp::new();
    let src = tmp.path("VN_deck.pptx");
    build(&src, &vi_deck(), &Meta { title: "Báo cáo kiểm thử", ..Meta::default() });
    let tgt = tmp.path("JP_deck.pptx");
    build(&tgt, slides, meta);
    check_pair(&src, &tgt, "vi", "ja", extra)
}

#[test]
fn test_clean_translation_passes() {
    let r = run_check(&ja_deck(), &[], &TITLE);
    assert_eq!(r.code, 0, "{}", r.data);
    assert!(r.found().is_empty(), "{}", r.data);
    assert_eq!(r.data["overflow"], "not checked");
}

#[test]
fn test_leftover_source_text_fails() {
    let r = run_check(&with_title(ja("Kết quả テスト")), &[], &TITLE);
    assert_eq!(r.code, 1);
    assert!(r.found().contains(&("ERROR", "LEFTOVER")), "{}", r.data);
}

#[test]
fn test_leftover_in_notes_fails() {
    let slides = ja_slide(ja_title(), ja_body(), Some(vec![vec![ja("Ghi chú 3点")]]), false);
    let r = run_check(&slides, &[], &TITLE);
    assert_eq!(r.code, 1);
    assert!(r.found().contains(&("ERROR", "LEFTOVER")), "{}", r.data);
}

#[test]
fn test_missing_notes_fails() {
    let r = run_check(&ja_slide(ja_title(), ja_body(), None, false), &[], &TITLE);
    assert_eq!(r.code, 1);
    assert!(r.found().contains(&("ERROR", "NOTES")), "{}", r.data);
}

#[test]
fn test_japanese_run_without_east_asian_font_or_lang_fails() {
    let r = run_check(&with_title(vec![run_of("テスト結果", None, None)]), &[], &TITLE);
    assert_eq!(r.code, 1);
    assert!(r.found().contains(&("ERROR", "FONT")), "{}", r.data);
    assert!(r.found().contains(&("ERROR", "LANG")), "{}", r.data);
}

#[test]
fn test_required_typeface() {
    let r = run_check(&ja_deck(), &["--ea-font", "Yu Gothic"], &TITLE);
    assert_eq!(r.code, 1);
    assert!(r.found().contains(&("ERROR", "FONT")), "{}", r.data);
}

#[test]
fn test_changed_number_is_reported() {
    let body = vec![ja("合計1,341件、合格98.5%"), ja("バージョンv1.2.0")];
    let r = run_check(&with_body(body.clone()), &[], &TITLE);
    assert_eq!(r.code, 0);
    assert!(r.found().contains(&("CHECK", "NUMBERS")), "{}", r.data);
    assert!(r.data.to_string().contains("missing 1314, extra 1341"), "{}", r.data);
    assert_eq!(run_check(&with_body(body), &["--strict"], &TITLE).code, 1);
}

/// One paragraph per deck: the NUMBERS messages of the pair.
fn number_findings(source: &str, from: &str, target: &str, to: &str) -> Vec<String> {
    let tmp = Tmp::new();
    let (src, tgt) = (tmp.path("a.pptx"), tmp.path("b.pptx"));
    for (path, text) in [(&src, source), (&tgt, target)] {
        let slide = Slide { shapes: vec![vec![vec![run_of(text, None, None)]]], ..Slide::default() };
        build(path, &[slide], &Meta::default());
    }
    let r = check_pair(&src, &tgt, from, to, &[]);
    let list = r.data["findings"].as_array().unwrap();
    list.iter().filter(|f| f["code"] == "NUMBERS").map(|f| f["message"].as_str().unwrap().to_owned()).collect()
}

#[test]
fn test_number_formats_per_language() {
    assert!(number_findings("1.314 ca, 98,5 %, 0,02", "vi", "1,314件、98.5%、0.02", "ja").is_empty());
    assert!(number_findings("v1.2.0", "vi", "v1.2.0", "en").is_empty());
    assert!(number_findings("１２３", "ja", "123", "en").is_empty());
    let changed = number_findings("１２３", "ja", "124", "en");
    assert!(changed.len() == 1 && changed[0].contains("missing 123, extra 124"), "{changed:?}");
    // the same amount with other scale words
    for (source, from, target, to) in [
        ("Doanh thu 1.240 triệu đồng, 3 chi nhánh", "vi", "3支店の売上は12億4,000万ドン", "ja"),
        ("売上は12億4,000万ドン", "ja", "Doanh thu 1,24 tỷ đồng", "vi"),
        ("Doanh thu 1.240 triệu đồng", "vi", "Revenue of 1.24 billion dong", "en"),
        ("5k orders", "en", "5.000 đơn", "vi"),
    ] {
        assert!(number_findings(source, from, target, to).is_empty(), "{source} / {target}");
    }
    for (source, from, target, to) in [
        ("Doanh thu 1.240 triệu đồng", "vi", "売上は1億2,400万ドン", "ja"),
        ("Doanh thu 1.240 triệu đồng, 3 chi nhánh", "vi", "売上は12億4,000万ドン", "ja"),
        ("5k orders", "en", "50.000 đơn", "vi"),
    ] {
        assert_eq!(number_findings(source, from, target, to).len(), 1, "{source} / {target}");
    }
}

#[test]
fn test_mixed_japanese_latin_spacing_is_reported() {
    let body = vec![ja("合計 1,314件、合格98.5%"), ja("バージョンv1.2.0")];
    let r = run_check(&with_body(body), &[], &TITLE);
    assert!(r.found().contains(&("CHECK", "SPACE")), "{}", r.data);
    let r = run_check(&ja_deck(), &["--jp-space", "space"], &TITLE);
    assert!(r.found().contains(&("CHECK", "SPACE")), "{}", r.data);
}

#[test]
fn test_metadata_title_author_and_comments() {
    let meta = Meta { title: "Báo cáo kiểm thử", author: "Sample Author", comments: true };
    let r = run_check(&ja_deck(), &[], &meta);
    assert_eq!(r.found().iter().filter(|f| **f == ("CHECK", "METADATA")).count(), 2, "{}", r.data);
    assert!(r.found().contains(&("CHECK", "COMMENTS")), "{}", r.data);
}

#[test]
fn test_slide_count_and_hidden_slide() {
    let mut slides = ja_deck();
    slides.extend(ja_slide(ja_title(), ja_body(), ja_notes(), true));
    let r = run_check(&slides, &[], &TITLE);
    assert_eq!(r.code, 1);
    assert!(r.found().contains(&("ERROR", "SLIDES")), "{}", r.data);
    assert!(r.found().contains(&("CHECK", "SLIDES")), "{}", r.data);
}

#[test]
fn test_untranslated_english_paragraph() {
    let tmp = Tmp::new();
    let (en, tgt) = (tmp.path("EN_deck.pptx"), tmp.path("VN_out.pptx"));
    for (path, lang) in [(&en, "en-US"), (&tgt, "vi-VN")] {
        let para = vec![run_of("Results of the test run", Some(lang), None)];
        build(path, &[Slide { shapes: vec![vec![para]], ..Slide::default() }], &Meta::default());
    }
    assert_eq!(common::run(&["pptx-check", &en, &tgt, "--from", "en", "--to", "vi"]).2, 1);
}

#[test]
fn test_text_output_always_says_overflow_is_not_checked() {
    let tmp = Tmp::new();
    let (src, tgt) = (tmp.path("VN_deck.pptx"), tmp.path("JP_deck.pptx"));
    build(&src, &vi_deck(), &Meta { title: "Báo cáo kiểm thử", ..Meta::default() });
    build(&tgt, &ja_deck(), &TITLE);
    let (out, _, _) = common::run(&["pptx-check", &src, &tgt, "--from", "vi", "--to", "ja"]);
    assert!(out.contains("OVERFLOW: not checked"), "{out}");
    assert!(out.contains("pptx_check: 0 error(s), 0 check(s)"), "{out}");
}

#[test]
fn test_not_a_pptx_is_a_usage_error() {
    let tmp = Tmp::new();
    let bad = tmp.write("bad.pptx", "not a zip");
    assert_eq!(common::run(&["pptx-check", &bad, &bad, "--from", "vi", "--to", "ja"]).2, 2);
}

#[test]
fn a_deck_beyond_the_limits_is_refused() {
    let tmp = Tmp::new();
    let write = |name: &str, body: &str| {
        let path = tmp.path(name);
        let mut z = package(1, None);
        z.push(member("ppt/slides/slide1.xml", format!("<?xml version=\"1.0\"?><p:sld {NS_DECL}>{body}</p:sld>")));
        write_zip(&path, &z);
        path
    };
    let text = |t: &str| format!("<a:p><a:r><a:t>{t}</a:t></a:r></a:p>");
    let nested = |n: usize| "<a:x>".repeat(n) + &"</a:x>".repeat(n);
    let ok = write("ok.pptx", &text("kho"));
    for (name, body, want) in [
        ("deep.pptx", nested(200_000), "slide1.xml: more than 256 tags inside each other"),
        ("xml.pptx", text(&"kho ".repeat(13 << 20)), "slide1.xml: more than 50 MB of XML; split the file"),
        ("text.pptx", text(&"kho ".repeat(9 << 18)), "slide1.xml: more than 8 MB of text; split the file"),
    ] {
        let bad = write(name, &body);
        for args in [vec!["pptx-check", &bad, &ok, "--from", "vi", "--to", "ja"], vec!["pptx-check", "--text", &bad]] {
            let (out, err, code) = common::run(&args);
            assert!(code == 2 && (out.contains(want) || err.contains(want)), "{name}: {code} {out}{err}");
        }
    }
    let deep = write("deep-ok.pptx", &nested(200));
    let (out, err, code) = common::run(&["pptx-check", "--text", &deep]);
    assert!(code < 2, "{out}{err}");
}

// ---------------------------------------------------------------------------------------------------------------
// Text mode (--text): one deck on its own
// ---------------------------------------------------------------------------------------------------------------
/// `ph`: (type, idx); `sz`: font size in pt written on every run; `box_pt`: x, y, width, height.
#[derive(Default)]
struct T<'a> {
    ph: Option<(&'a str, Option<&'a str>)>,
    sz: Option<f64>,
    box_pt: Option<[i64; 4]>,
    empty_ph: bool,
}

fn tshape(sid: usize, paras: &[&str], t: T<'_>) -> String {
    let nvpr = t.ph.map_or("<p:nvPr/>".to_owned(), |(kind, idx)| {
        let kind = if kind.is_empty() { String::new() } else { format!(" type=\"{kind}\"") };
        let idx = idx.map_or(String::new(), |i| format!(" idx=\"{i}\""));
        format!("<p:nvPr><p:ph{kind}{idx}/></p:nvPr>")
    });
    let xfrm = t.box_pt.map_or(String::new(), |b| {
        let [x, y, cx, cy] = b.map(|v| v * 12700);
        format!("<a:xfrm><a:off x=\"{x}\" y=\"{y}\"/><a:ext cx=\"{cx}\" cy=\"{cy}\"/></a:xfrm>")
    });
    #[allow(clippy::cast_possible_truncation)]
    let attr = t.sz.map_or(String::new(), |s| format!(" sz=\"{}\"", (s * 100.0).round() as i64));
    let mut runs: String = paras
        .iter()
        .map(|p| format!("<a:p><a:r><a:rPr lang=\"en-US\"{attr}/><a:t>{}</a:t></a:r></a:p>", escape(p)))
        .collect();
    if t.empty_ph {
        "<a:p/>".clone_into(&mut runs);
    }
    format!(
        "<p:sp><p:nvSpPr><p:cNvPr id=\"{sid}\" name=\"S{sid}\"/><p:cNvSpPr/>{nvpr}</p:nvSpPr><p:spPr>{xfrm}</p:spPr>\
         <p:txBody><a:bodyPr/><a:lstStyle/>{runs}</p:txBody></p:sp>"
    )
}

struct Deck<'a> {
    size: (u32, u32),
    master_body_sz: Option<u32>,
    layout_body_sz: Option<u32>,
    title: &'a str,
    notes: &'a [(usize, &'a str)],
    styles: bool,
}

impl Default for Deck<'_> {
    fn default() -> Self {
        Self {
            size: (12_192_000, 6_858_000),
            master_body_sz: None,
            layout_body_sz: None,
            title: "Test deck",
            notes: &[],
            styles: true,
        }
    }
}

fn lst(sz: Option<u32>) -> String {
    sz.map_or("<a:lstStyle/>".to_owned(), |sz| {
        format!("<a:lstStyle><a:lvl1pPr><a:defRPr sz=\"{}\"/></a:lvl1pPr></a:lstStyle>", sz * 100)
    })
}

fn ph_body(list: &str) -> String {
    format!(
        "<p:sp><p:nvSpPr><p:cNvPr id=\"2\" name=\"B\"/><p:cNvSpPr/><p:nvPr><p:ph type=\"body\" idx=\"1\"/></p:nvPr></p:nvSpPr>\
         <p:spPr/><p:txBody><a:bodyPr/>{list}<a:p/></p:txBody></p:sp>"
    )
}

fn tree(body: &str) -> String {
    format!(
        "<p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>{body}\
         </p:spTree></p:cSld>"
    )
}

/// `slides`: lists of shape xml strings. Writes a master, a layout and the slides.
fn build_text(path: &str, slides: &[Vec<String>], deck: &Deck<'_>) {
    let master_tree = tree(&ph_body(&lst(deck.master_body_sz)));
    let mut master = format!("<?xml version=\"1.0\"?><p:sldMaster {NS_DECL}>{master_tree}");
    if deck.styles {
        let body_sz = deck.master_body_sz.unwrap_or(20) * 100;
        master += &format!(
            "<p:txStyles><p:titleStyle><a:lvl1pPr><a:defRPr sz=\"4400\"/></a:lvl1pPr></p:titleStyle>\
             <p:bodyStyle><a:lvl1pPr><a:defRPr sz=\"{body_sz}\"/></a:lvl1pPr></p:bodyStyle><p:otherStyle><a:lvl1pPr>\
             <a:defRPr sz=\"1800\"/></a:lvl1pPr></p:otherStyle></p:txStyles>"
        );
    }
    master += "</p:sldMaster>";
    let layout_tree = tree(&ph_body(&lst(deck.layout_body_sz)));
    let layout = format!("<?xml version=\"1.0\"?><p:sldLayout {NS_DECL}>{layout_tree}</p:sldLayout>");
    let mut z = package(slides.len(), Some(deck.size));
    z.push(member("ppt/slideMasters/slideMaster1.xml", master));
    z.push(member("ppt/slideLayouts/slideLayout1.xml", layout));
    let up = [("rId1".to_owned(), "slideMaster", "../slideMasters/slideMaster1.xml".to_owned())];
    z.push(member("ppt/slideLayouts/_rels/slideLayout1.xml.rels", rels_xml(&up)));
    for (n, shapes) in slides.iter().enumerate().map(|(i, s)| (i + 1, s)) {
        let slide = format!("<?xml version=\"1.0\"?><p:sld {NS_DECL}>{}</p:sld>", tree(&shapes.concat()));
        z.push(member(format!("ppt/slides/slide{n}.xml"), slide));
        let mut items = vec![("rId1".to_owned(), "slideLayout", "../slideLayouts/slideLayout1.xml".to_owned())];
        let notes: Vec<Shape> =
            deck.notes.iter().filter(|(at, _)| *at == n).map(|(_, t)| vec![vec![run_of(t, None, None)]]).collect();
        if !notes.is_empty() {
            items.push(("rId2".to_owned(), "notesSlide", format!("../notesSlides/notesSlide{n}.xml")));
            z.push(member(format!("ppt/notesSlides/notesSlide{n}.xml"), slide_xml(&notes, false, "p:notes")));
        }
        z.push(member(format!("ppt/slides/_rels/slide{n}.xml.rels"), rels_xml(&items)));
    }
    let core = format!("{CORE_OPEN}<dc:title>{}</dc:title></cp:coreProperties>", escape(deck.title));
    z.push(member("docProps/core.xml", core));
    write_zip(path, &z);
}

/// 100+ chars
const LONG: &str =
    "The quarterly review covers the schedule, the open defects and the plan for the next release in detail.";

fn run_deck(shapes: Vec<String>, extra: &[&str], deck: &Deck<'_>) -> Checked {
    let tmp = Tmp::new();
    let path = tmp.path("deck.pptx");
    build_text(&path, &[shapes], deck);
    let mut argv = vec!["pptx-check", "--text", path.as_str(), "--json"];
    argv.extend_from_slice(extra);
    let (out, _, code) = common::run(&argv);
    Checked { code, data: json(&out) }
}

fn run_text(shapes: Vec<String>) -> Checked {
    run_deck(shapes, &[], &Deck::default())
}

/// A shape with a size and a box, no placeholder.
fn sized(paras: &[&str], sz: u32, box_pt: [i64; 4]) -> String {
    tshape(2, paras, T { sz: Some(sz.into()), box_pt: Some(box_pt), ..T::default() })
}

fn title_shape(text: &str, box_pt: [i64; 4]) -> String {
    tshape(2, &[text], T { ph: Some(("title", None)), sz: Some(32.0), box_pt: Some(box_pt), ..T::default() })
}

const BODY_BOX: [i64; 4] = [50, 100, 860, 300];
const LINE_BOX: [i64; 4] = [50, 100, 860, 100];

#[test]
fn test_clean_deck_passes() {
    let slide = vec![
        title_shape("Review", [50, 20, 800, 60]),
        tshape(3, &[LONG], T { ph: Some(("body", Some("1"))), sz: Some(20.0), box_pt: Some(BODY_BOX), ..T::default() }),
    ];
    let r = run_text(slide);
    assert_eq!(r.code, 0, "{}", r.data);
    assert!(r.found().is_empty(), "{}", r.data);
    assert_eq!(r.data["overflow"], "estimated");
    assert_eq!(r.data["frame"]["floor_pt"].as_f64(), Some(12.0));
}

#[test]
fn test_small_body_text_is_an_error_under_the_floor_and_a_check_under_the_mode_minimum() {
    let r = run_text(vec![sized(&[LONG], 10, BODY_BOX)]);
    assert_eq!(r.code, 1);
    assert!(r.found().contains(&("ERROR", "SIZE")), "{}", r.data);
    let r = run_text(vec![sized(&[LONG], 14, BODY_BOX)]);
    assert_eq!((r.code, r.found()), (0, vec![("CHECK", "SIZE")]));
    let r = run_deck(vec![sized(&[LONG], 14, BODY_BOX)], &["--mode", "read"], &Deck::default());
    assert!(r.found().is_empty(), "{}", r.data);
    let r = run_deck(vec![sized(&[LONG], 20, BODY_BOX)], &["--mode", "present"], &Deck::default());
    assert_eq!(r.found(), vec![("CHECK", "SIZE")]);
}

#[test]
fn test_short_label_is_not_judged_for_size() {
    let r = run_text(vec![sized(&["Source: test report"], 9, [50, 500, 400, 20])]);
    assert!(r.found().is_empty(), "{}", r.data);
}

#[test]
fn test_size_comes_from_layout_then_master_then_autofit() {
    let shape = || tshape(2, &[LONG], T { ph: Some(("body", Some("1"))), box_pt: Some(BODY_BOX), ..T::default() });
    // no size on the run: the layout says 11 pt -> ERROR; the layout silent, the master says 20 pt -> clean
    let deck = Deck { layout_body_sz: Some(11), master_body_sz: Some(24), ..Deck::default() };
    let r = run_deck(vec![shape()], &[], &deck);
    assert!(r.found().contains(&("ERROR", "SIZE")), "{}", r.data);
    let master = Deck { master_body_sz: Some(24), ..Deck::default() };
    let r = run_deck(vec![shape()], &[], &master);
    assert!(r.found().is_empty(), "{}", r.data);
    // autofit scales 24 pt down to 10.8 pt
    let fit = shape().replace("<a:bodyPr/>", "<a:bodyPr><a:normAutofit fontScale=\"45000\"/></a:bodyPr>");
    let r = run_deck(vec![fit], &[], &master);
    assert!(r.found().contains(&("ERROR", "SIZE")), "{}", r.data);
}

#[test]
fn test_size_scales_with_slide_height() {
    let small = Deck { size: (9_144_000, 5_143_500), ..Deck::default() }; // 10 x 5.625 in: 0.75 of the reference height
    let r = run_deck(vec![sized(&[LONG], 13, [40, 80, 600, 250])], &[], &small);
    assert!(r.found().is_empty(), "{}", r.data); // 13 pt >= 16.5 * 0.75 = 12.4
    assert_eq!(r.data["frame"]["floor_pt"].as_f64(), Some(9.0));
}

#[test]
fn test_paragraph_and_title_length() {
    let long_par = "word ".repeat(30);
    let r = run_text(vec![sized(&[&long_par], 20, BODY_BOX)]);
    assert!(r.found().contains(&("CHECK", "LINELEN")), "{}", r.data);
    let long_title = "A very long title that runs on and on and does not stop for any reader at all";
    let r = run_text(vec![title_shape(long_title, [50, 20, 860, 100])]);
    assert!(r.found().contains(&("CHECK", "LINELEN")), "{}", r.data);
    // Japanese characters count 2 units: 40 characters = 80 units > 70
    let r = run_text(vec![title_shape(&"テ".repeat(40), [50, 20, 860, 100])]);
    assert!(r.found().contains(&("CHECK", "LINELEN")), "{}", r.data);
}

#[test]
fn test_dense_slide() {
    let paras: Vec<String> = (0..9).map(|i| format!("Point {i}: {}", "x".repeat(70))).collect();
    let paras: Vec<&str> = paras.iter().map(String::as_str).collect();
    let r = run_text(vec![sized(&paras, 20, [50, 20, 860, 500])]);
    assert!(r.found().contains(&("CHECK", "DENSE")), "{}", r.data);
}

#[test]
fn test_text_taller_than_its_box_is_estimated() {
    let tall = sized(&[LONG; 6], 20, [50, 100, 400, 80]);
    let r = run_text(vec![tall.clone()]);
    assert!(r.found().contains(&("CHECK", "FIT")), "{}", r.data);
    let grow = tall.replace("<a:bodyPr/>", "<a:bodyPr><a:spAutoFit/></a:bodyPr>");
    let r = run_text(vec![grow]);
    assert!(!r.found().contains(&("CHECK", "FIT")), "{}", r.data);
}

#[test]
fn test_table_is_not_estimated_for_fit() {
    let cell = format!(
        "<a:tc><a:txBody><a:bodyPr/><a:p><a:r><a:rPr sz=\"2000\"/><a:t>{LONG}</a:t></a:r></a:p></a:txBody></a:tc>"
    );
    let table = format!(
        "<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id=\"7\" name=\"Table\"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr>\
         <p:xfrm><a:off x=\"635000\" y=\"1270000\"/><a:ext cx=\"5080000\" cy=\"1016000\"/></p:xfrm><a:graphic><a:graphicData>\
         <a:tbl><a:tr h=\"300000\">{}</a:tr></a:tbl></a:graphicData></a:graphic></p:graphicFrame>",
        cell.repeat(6)
    );
    let r = run_text(vec![table]);
    assert!(!r.found().contains(&("CHECK", "FIT")), "{}", r.data);
}

#[test]
fn test_sample_text_left() {
    for text in [
        "Click to add title",
        "Lorem ipsum dolor sit amet",
        "Your text here",
        "Nhấp để thêm tiêu đề",
        "ここにテキストを入力",
        "クリックしてタイトルを入力",
    ] {
        let r = run_text(vec![sized(&[text], 20, LINE_BOX)]);
        assert!(r.found().contains(&("ERROR", "PLACEHOLDER")), "{text}");
        assert_eq!(r.code, 1);
    }
}

#[test]
fn test_unfinished_text_is_a_check() {
    for text in ["Schedule: TBD", "Owner: XXX", "{{customer}}", "Title", "○○部"] {
        let r = run_text(vec![sized(&[text], 20, LINE_BOX)]);
        assert_eq!(r.found(), vec![("CHECK", "PLACEHOLDER")], "{text}");
        assert_eq!(r.code, 0);
    }
}

#[test]
fn test_sample_text_in_notes_and_default_title() {
    let deck = Deck { notes: &[(1, "Lorem ipsum notes")], title: "PowerPoint Presentation", ..Deck::default() };
    let r = run_deck(vec![sized(&["Result"], 20, LINE_BOX)], &[], &deck);
    assert!(r.found().contains(&("ERROR", "PLACEHOLDER")), "{}", r.data);
    assert!(r.found().contains(&("CHECK", "METADATA")), "{}", r.data);
}

#[test]
fn test_empty_placeholders() {
    let empty = |sid, ph| tshape(sid, &[], T { ph: Some(ph), empty_ph: true, ..T::default() });
    let slide = vec![
        empty(2, ("title", None)),
        empty(3, ("pic", Some("13"))),
        empty(4, ("sldNum", Some("12"))),
        tshape(5, &["Done"], T { sz: Some(20.0), box_pt: Some([50, 100, 300, 40]), ..T::default() }),
    ];
    let r = run_text(slide);
    assert_eq!(r.found().iter().filter(|f| **f == ("CHECK", "EMPTY")).count(), 2, "{}", r.data);
}

#[test]
fn test_footer_text_is_not_judged() {
    let text = "Confidential ".repeat(5);
    let footer = T { ph: Some(("ftr", Some("11"))), sz: Some(8.0), box_pt: Some([50, 500, 800, 30]), ..T::default() };
    let r = run_text(vec![tshape(2, &[&text], footer)]);
    assert!(r.found().is_empty(), "{}", r.data);
}

#[test]
fn test_unresolvable_size_is_reported_not_guessed() {
    let tmp = Tmp::new();
    let path = tmp.path("deck.pptx");
    let shape = tshape(2, &[LONG], T { box_pt: Some(BODY_BOX), ..T::default() });
    build_text(&path, &[vec![shape]], &Deck { styles: false, ..Deck::default() }); // no size anywhere
    let (out, _, code) = common::run(&["pptx-check", "--text", &path]);
    assert_eq!(code, 0);
    assert!(out.contains("pptx_check: 0 error(s), 0 check(s)"), "{out}");
    assert!(out.contains("SIZE: 1 shape(s) with no resolvable font size were not judged"), "{out}");
    assert!(out.contains("FIT: estimate only"), "{out}");
}

#[test]
fn test_usage_errors() {
    let tmp = Tmp::new();
    let path = tmp.path("deck.pptx");
    let shape = tshape(2, &["x"], T { sz: Some(20.0), ..T::default() });
    build_text(&path, &[vec![shape]], &Deck::default());
    let p = path.as_str();
    for argv in [&["--text", p, p][..], &["--text", p, "--from", "vi"], &[p], &[]] {
        let mut all = vec!["pptx-check"];
        all.extend_from_slice(argv);
        assert_eq!(common::run(&all).2, 2, "{argv:?}");
    }
    let bad = tmp.write("bad.pptx", "not a zip");
    assert_eq!(common::run(&["pptx-check", "--text", &bad]).2, 2);
}
