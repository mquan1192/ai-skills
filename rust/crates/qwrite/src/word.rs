//! The text of a Word file (`.docx`) for the commands that compare two files: one line for each paragraph and each
//! table row, in the form the Markdown readers know (`# ` heading, `- ` list item, `| a | b |` table row). An empty
//! paragraph is an empty line, so line n is the n-th paragraph or row of the body. Footnotes and endnotes follow the
//! body; headers, footers, comments, deleted text and the old place of moved text are left out.

use qlib::err::QErr;
use qlib::office::Budget;
use qlib::xml::{self, roxmltree};
use qlib::zipx::Archive;
use roxmltree::Node;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;

const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";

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
    let left = RefCell::new(Budget::default());
    let mut part = |name: &str| -> Result<Option<String>, QErr> {
        if !names.iter().any(|n| n == name) {
            return Ok(None);
        }
        let data = left.borrow_mut().read(&mut zip, name)?;
        xml::decode(&data).map(Some)
    };
    let Some(body) = part("word/document.xml")? else {
        return Err(QErr::failed("no word/document.xml: not a Word file"));
    };
    // Word in Japanese or Vietnamese writes the style id "1" for the style named "heading 1"
    let mut styles = HashMap::new();
    if let Some(s) = part("word/styles.xml")? {
        let doc = left.borrow_mut().parse(&s)?;
        for style in doc.root_element().children().filter(|c| is(*c, "style")) {
            if let (Some(id), Some(n)) = (style.attribute((W, "styleId")), value(style, "name").and_then(level)) {
                styles.insert(id.to_owned(), n);
            }
        }
    }
    let mut out = Vec::new();
    blocks(left.borrow_mut().parse(&body)?.root_element(), &styles, &mut out);
    for name in ["word/footnotes.xml", "word/endnotes.xml"] {
        if let Some(s) = part(name)? {
            blocks(left.borrow_mut().parse(&s)?.root_element(), &styles, &mut out);
        }
    }
    Ok(out.join("\n"))
}
