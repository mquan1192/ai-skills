//! The text of a Word file (`.docx`) for the commands that compare two files: one line for each paragraph and each
//! table row, in the form the Markdown readers know (`# ` heading, `- ` list item, `| a | b |` table row). An empty
//! paragraph is an empty line, so line n is the n-th paragraph or row of the body. Footnotes and endnotes follow the
//! body; headers, footers, comments, deleted text and the old place of moved text are left out.

use qlib::err::QErr;
use qlib::xml::{self, roxmltree};
use qlib::zipx::Archive;
use roxmltree::Node;
use std::collections::HashMap;
use std::path::Path;

const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";

/// Most bytes of XML one file may unpack to; a report of a thousand pages has a fifth of it.
const MAX_XML: u64 = 50 << 20;
/// Most bytes of text: the commands hold every number, word and line of it.
const MAX_TEXT: usize = 8 << 20;
const SMALLER: &str = "split the file and compare the parts";
/// Most tags inside each other. Word files have a few dozen; the readers below call themselves for each.
const MAX_DEPTH: usize = 256;

fn is(n: Node<'_, '_>, name: &str) -> bool {
    n.is_element() && n.tag_name().name() == name && n.tag_name().namespace() == Some(W)
}

fn child<'a, 'i>(n: Node<'a, 'i>, name: &str) -> Option<Node<'a, 'i>> {
    n.children().find(|c| is(*c, name))
}

fn value<'a>(n: Node<'a, '_>, name: &str) -> Option<&'a str> {
    child(n, name).and_then(|c| c.attribute((W, "val")))
}

/// "heading 2" -> 2, "Title" -> 1.
fn level(name: &str) -> Option<usize> {
    let name = name.to_lowercase();
    if name == "title" {
        return Some(1);
    }
    name.strip_prefix("heading").and_then(|r| r.trim().parse().ok()).filter(|n| (1..=9).contains(n))
}

/// The document, when its tags are not nested deeper than `MAX_DEPTH`. Without recursion: that is what it guards.
fn parse(s: &str) -> Result<xml::roxmltree::Document<'_>, QErr> {
    let doc = xml::parse(s)?;
    let (mut n, mut depth) = (doc.root(), 0usize);
    'nodes: loop {
        if let Some(c) = n.first_child() {
            (n, depth) = (c, depth + 1);
            if depth > MAX_DEPTH {
                return Err(QErr::usage(format!("more than {MAX_DEPTH} tags inside each other: not a file Word writes")));
            }
            continue;
        }
        while n.next_sibling().is_none() {
            let Some(p) = n.parent() else { break 'nodes };
            (n, depth) = (p, depth.saturating_sub(1));
        }
        if let Some(next) = n.next_sibling() {
            n = next;
        }
    }
    Ok(doc)
}

/// The text below a node on one line. A text box is written twice (`mc:Choice`, `mc:Fallback`): the copy is skipped.
fn text_of(n: Node<'_, '_>, out: &mut String) {
    for c in n.children().filter(|c| c.is_element() && c.tag_name().name() != "Fallback" && !is(*c, "moveFrom")) {
        if is(c, "t") {
            out.push_str(c.text().unwrap_or(""));
        } else if is(c, "tab") || is(c, "br") || is(c, "cr") {
            out.push(' ');
        } else {
            text_of(c, out);
            // paragraphs of one cell or text box
            if is(c, "p") {
                out.push(' ');
            }
        }
    }
}

fn flat(n: Node<'_, '_>) -> String {
    let mut s = String::new();
    text_of(n, &mut s);
    s.trim().to_owned()
}

fn paragraph(p: Node<'_, '_>, styles: &HashMap<String, usize>) -> String {
    let text = flat(p);
    let props = child(p, "pPr");
    if text.is_empty() {
        return text;
    }
    let style = props.and_then(|x| value(x, "pStyle")).unwrap_or("");
    let outline = props.and_then(|x| value(x, "outlineLvl")).and_then(|v| v.parse::<usize>().ok());
    let head = styles.get(style).copied().or_else(|| level(style)).or(outline.filter(|n| *n < 9).map(|n| n + 1));
    if let Some(n) = head {
        return format!("{} {text}", "#".repeat(n.min(6)));
    }
    if props.is_some_and(|x| child(x, "numPr").is_some()) { format!("- {text}") } else { text }
}

fn blocks(n: Node<'_, '_>, styles: &HashMap<String, usize>, out: &mut Vec<String>) {
    for c in n.children().filter(|c| c.is_element() && !is(*c, "moveFrom")) {
        if is(c, "p") {
            out.push(paragraph(c, styles));
        } else if is(c, "tr") {
            let cells = c.descendants().filter(|x| is(*x, "tc") && x.ancestors().skip(1).find(|a| is(*a, "tr")) == Some(c));
            let cells: Vec<String> = cells.map(|x| flat(x).replace('|', "｜")).collect();
            out.push(format!("| {} |", cells.join(" | ")));
        } else {
            blocks(c, styles, out);
        }
    }
}

/// Is this a file `read` opens? By its name.
pub fn is_word(path: &str) -> bool {
    Path::new(path).extension().is_some_and(|e| e.eq_ignore_ascii_case("docx"))
}

/// The text of a `.docx` file; the error does not name the file.
pub fn read(path: &str) -> Result<String, QErr> {
    let mut zip = Archive::open(Path::new(path))?;
    let names = zip.names();
    let mut left = MAX_XML;
    let mut part = |name: &str| -> Result<Option<String>, QErr> {
        if !names.iter().any(|n| n == name) {
            return Ok(None);
        }
        let data = zip.read_max(name, left).map_err(|e| {
            if e.msg.contains("larger than") { QErr::usage(format!("more than {} MB of XML; {SMALLER}", MAX_XML >> 20)) } else { e }
        })?;
        left = left.saturating_sub(u64::try_from(data.len()).unwrap_or(u64::MAX));
        xml::decode(&data).map(Some)
    };
    let Some(body) = part("word/document.xml")? else {
        return Err(QErr::failed("no word/document.xml: not a Word file"));
    };
    // Word in Japanese or Vietnamese writes the style id "1" for the style named "heading 1"
    let mut styles = HashMap::new();
    if let Some(s) = part("word/styles.xml")? {
        let doc = parse(&s)?;
        for style in doc.root_element().children().filter(|c| is(*c, "style")) {
            if let (Some(id), Some(n)) = (style.attribute((W, "styleId")), value(style, "name").and_then(level)) {
                styles.insert(id.to_owned(), n);
            }
        }
    }
    let mut out = Vec::new();
    blocks(parse(&body)?.root_element(), &styles, &mut out);
    for name in ["word/footnotes.xml", "word/endnotes.xml"] {
        if let Some(s) = part(name)? {
            blocks(parse(&s)?.root_element(), &styles, &mut out);
        }
    }
    let text = out.join("\n");
    if text.len() > MAX_TEXT {
        return Err(QErr::usage(format!("more than {} MB of text; {SMALLER}", MAX_TEXT >> 20)));
    }
    Ok(text)
}
