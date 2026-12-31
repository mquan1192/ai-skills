//! The Word and PowerPoint readers of `doc_scan.py` (`zipfile` + `ElementTree`).

use super::{Extra, Item, Row};
use qlib::err::Kind;
use qlib::office::Budget;
use qlib::xml::{self, roxmltree};
use qlib::{text, zipx};
use roxmltree::{Document, Node};
use std::collections::{HashMap, HashSet};
use std::path::Path;

const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const P: &str = "http://schemas.openxmlformats.org/presentationml/2006/main";
const R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const REL: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const CP: &str = "http://schemas.openxmlformats.org/package/2006/metadata/core-properties";
const DC: &str = "http://purl.org/dc/elements/1.1/";
const EP: &str = "http://schemas.openxmlformats.org/officeDocument/2006/extended-properties";

pub(super) struct Zip {
    archive: zipx::Archive,
    left: Budget,
    pub names: Vec<String>,
}

impl Zip {
    pub fn open(path: &str) -> Result<Zip, String> {
        let archive = zipx::Archive::open(Path::new(path)).map_err(|e| {
            let why = if Path::new(path).exists() { e.msg } else { format!("[Errno 2] No such file or directory: {}", text::repr(path)) };
            format!("{path}: not an Office file ({why})")
        })?;
        let names = archive.names();
        Ok(Zip { archive, left: Budget::default(), names })
    }

    /// The XML text of a member; `None` when the archive has no such member.
    pub fn xml(&mut self, name: &str) -> Result<Option<String>, String> {
        if !self.names.iter().any(|n| n == name) {
            return Ok(None);
        }
        let bytes = self.left.read(&mut self.archive, name).map_err(|e| format!("{name}: {}", e.msg))?;
        let body = xml::decode(&bytes).map_err(|e| format!("{name}: not valid XML ({})", e.msg))?;
        self.left.parse(&body).map_err(|e| match e.kind {
            Kind::Usage => format!("{name}: {}", e.msg),
            _ => format!("{name}: not valid XML ({})", e.msg),
        })?;
        Ok(Some(body))
    }
}

pub(super) fn parse<'a>(name: &str, body: &'a str) -> Result<Document<'a>, String> {
    xml::parse(body).map_err(|e| format!("{name}: not valid XML ({})", e.msg))
}

fn is(n: &Node<'_, '_>, ns: &str, name: &str) -> bool {
    n.is_element() && n.tag_name().name() == name && n.tag_name().namespace() == Some(ns)
}

/// `element.iter(tag)`: the element and everything below it, in document order.
fn iter<'a, 'i>(n: Node<'a, 'i>, ns: &'static str, name: &'static str) -> impl Iterator<Item = Node<'a, 'i>> {
    n.descendants().filter(move |c| is(c, ns, name))
}

fn children<'a, 'i>(n: Node<'a, 'i>, ns: &'static str, name: &'static str) -> impl Iterator<Item = Node<'a, 'i>> {
    n.children().filter(move |c| is(c, ns, name))
}

pub(super) fn own_text<'a>(n: &Node<'a, '_>) -> &'a str {
    n.text().unwrap_or_default()
}

pub(super) fn core_meta(zip: &mut Zip, extra: &mut Extra) -> Result<(), String> {
    let found = |doc: &Document<'_>, ns: &'static str, name: &'static str| {
        children(doc.root_element(), ns, name).next().map(|n| text::strip(own_text(&n)).to_owned()).unwrap_or_default()
    };
    if let Some(body) = zip.xml("docProps/core.xml")? {
        let doc = parse("docProps/core.xml", &body)?;
        extra.title = found(&doc, DC, "title");
        extra.meta.push(("author", found(&doc, DC, "creator")));
        extra.meta.push(("last modified by", found(&doc, CP, "lastModifiedBy")));
    }
    if let Some(body) = zip.xml("docProps/app.xml")? {
        let doc = parse("docProps/app.xml", &body)?;
        extra.meta.push(("company", found(&doc, EP, "Company")));
    }
    Ok(())
}

/// `par.find("w:pPr/<name>")`.
fn property<'a, 'i>(par: Node<'a, 'i>, name: &'static str) -> Option<Node<'a, 'i>> {
    children(par, W, "pPr").find_map(|p| children(p, W, name).next())
}

/// The digit of a style called "heading N" (any case).
fn heading_style(style: &str) -> Option<i64> {
    let rest = style.get(..7).filter(|h| h.eq_ignore_ascii_case("heading")).and_then(|_| style.get(7..))?;
    let rest = text::lstrip(rest.strip_suffix('\n').unwrap_or(rest));
    let mut chars = rest.chars();
    let digit = chars.next()?.to_digit(10)?;
    chars.next().is_none().then_some(i64::from(digit))
}

pub(super) fn docx(path: &str) -> Result<(Vec<Item>, Extra), String> {
    let mut zip = Zip::open(path)?;
    let Some(body) = zip.xml("word/document.xml")? else {
        return Err(format!("{path}: no word/document.xml"));
    };
    let doc = parse("word/document.xml", &body)?;
    let root = doc.root_element();
    let in_table: HashSet<_> = iter(root, W, "tbl").flat_map(|t| iter(t, W, "p")).map(|p| p.id()).collect();
    let mut items = Vec::new();
    for (i, par) in iter(root, W, "p").enumerate() {
        let joined: String = par
            .descendants()
            .filter_map(|t| if is(&t, W, "t") { Some(own_text(&t)) } else { is(&t, W, "tab").then_some("\t") })
            .collect();
        let style = property(par, "pStyle").and_then(|s| s.attribute((W, "val"))).unwrap_or_default();
        let level = if let Some(n) = heading_style(style) {
            n
        } else if style.to_lowercase() == "title" {
            1
        } else {
            let outline = property(par, "outlineLvl").and_then(|o| o.attribute((W, "val"))).unwrap_or_default();
            if !outline.is_empty() && outline.chars().all(|c| c.is_ascii_digit()) {
                outline.parse::<i64>().unwrap_or(0).saturating_add(1)
            } else {
                0
            }
        };
        let content = text::strip(&joined).to_owned();
        if content.is_empty() && level == 0 {
            continue;
        }
        items.push(Item { heading: level != 0, level, text: content, loc: format!("para {}", i + 1), table: in_table.contains(&par.id()), ..Item::default() });
    }
    let number: HashMap<_, _> = iter(root, W, "p").enumerate().map(|(i, p)| (p.id(), i + 1)).collect();
    let cell = |c: Node<'_, '_>| iter(c, W, "t").map(|t| own_text(&t)).collect::<String>();
    let row = |r: Node<'_, '_>| {
        let at = iter(r, W, "p").next().and_then(|p| number.get(&p.id())).copied().unwrap_or(0);
        Row { loc: format!("para {at}"), cells: children(r, W, "tc").map(cell).collect() }
    };
    let tables = iter(root, W, "tbl").map(|t| children(t, W, "tr").map(row).collect()).collect();
    let mut extra = Extra {
        tables,
        inserted: iter(root, W, "ins").count(),
        deleted: iter(root, W, "del").count(),
        hidden_runs: iter(root, W, "vanish").count(),
        ..Extra::default()
    };
    core_meta(&mut zip, &mut extra)?;
    if let Some(body) = zip.xml("word/comments.xml")? {
        extra.comments = children(parse("word/comments.xml", &body)?.root_element(), W, "comment").count();
    }
    Ok((items, extra))
}

/// `posixpath.normpath(posixpath.join("ppt", target))`.
fn member(target: &str) -> String {
    member_from("ppt", target)
}

/// The member a relationship names, seen from the folder of its part.
pub(super) fn member_from(folder: &str, target: &str) -> String {
    let joined = if target.starts_with('/') { target.to_owned() } else { format!("{folder}/{target}") };
    let absolute = joined.starts_with('/');
    let mut parts: Vec<&str> = Vec::new();
    for part in joined.split('/') {
        match part {
            "" | "." => {}
            ".." if parts.last().is_some_and(|p| *p != "..") => {
                parts.pop();
            }
            ".." if absolute => {}
            _ => parts.push(part),
        }
    }
    let s = parts.join("/");
    if absolute { format!("/{s}") } else if s.is_empty() { ".".to_owned() } else { s }
}

pub(super) fn pptx(path: &str) -> Result<(Vec<Item>, Extra), String> {
    let mut zip = Zip::open(path)?;
    let Some(body) = zip.xml("ppt/presentation.xml")? else {
        return Err(format!("{path}: no ppt/presentation.xml"));
    };
    let pres = parse("ppt/presentation.xml", &body)?;
    let mut target: HashMap<String, String> = HashMap::new();
    if let Some(rels) = zip.xml("ppt/_rels/presentation.xml.rels")? {
        let doc = parse("ppt/_rels/presentation.xml.rels", &rels)?;
        for rel in children(doc.root_element(), REL, "Relationship") {
            if let Some(id) = rel.attribute("Id") {
                target.insert(id.to_owned(), member(rel.attribute("Target").unwrap_or_default()));
            }
        }
    }
    let mut items = Vec::new();
    let mut extra = Extra { deck: true, ..Extra::default() };
    let slides = children(pres.root_element(), P, "sldIdLst").flat_map(|l| children(l, P, "sldId"));
    for (n, slide) in slides.enumerate() {
        let name = slide.attribute((R, "id")).and_then(|id| target.get(id)).map_or("", String::as_str);
        let Some(body) = zip.xml(name)? else { continue };
        let doc = parse(name, &body)?;
        let root = doc.root_element();
        if root.attribute("show") == Some("0") {
            extra.hidden_slides += 1;
        }
        for shape in iter(root, P, "sp") {
            let below = |name: &'static str| iter(shape, P, name).filter(move |c| *c != shape);
            let id = below("cNvPr").next().map(|c| c.attribute("id").unwrap_or("None").to_owned());
            let title = below("nvPr")
                .find_map(|p| children(p, P, "ph").next())
                .is_some_and(|ph| matches!(ph.attribute("type"), Some("title" | "ctrTitle")));
            for (k, par) in iter(shape, A, "p").enumerate() {
                let joined: String = iter(par, A, "t").map(|t| own_text(&t)).collect();
                let content = text::strip(&joined);
                if content.is_empty() {
                    continue;
                }
                let heading = title && k == 0;
                items.push(Item {
                    heading,
                    level: i64::from(heading),
                    text: content.to_owned(),
                    loc: format!("slide {} shape {} para {}", n + 1, id.as_deref().unwrap_or("?"), k + 1),
                    ..Item::default()
                });
            }
        }
    }
    extra.comments = zip.names.iter().filter(|n| n.starts_with("ppt/comments/") && n.ends_with(".xml")).count();
    core_meta(&mut zip, &mut extra)?;
    Ok((items, extra))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_beyond_the_limits_are_refused() {
        let path = std::env::temp_dir().join(format!("q-doc-scan-limits-{}.docx", std::process::id()));
        let shown = path.to_string_lossy().into_owned();
        let why = |body: String| {
            let xml = format!("<w:document xmlns:w=\"{W}\"><w:body>{body}</w:body></w:document>");
            let part = zipx::Member { name: "word/document.xml".to_owned(), data: xml.into_bytes(), deflate: true, mode: None };
            zipx::write(&path, &[part]).unwrap();
            docx(&shown).err().unwrap_or_default()
        };
        let nested = |n: usize| "<w:sdt>".repeat(n) + &"</w:sdt>".repeat(n);
        let text = |n: usize| format!("<w:p><w:r><w:t>{}</w:t></w:r></w:p>", "kho ".repeat(n));
        assert!(why(nested(200_000)).starts_with("word/document.xml: more than 256 tags inside each other"));
        assert!(why(text(13 << 20)).starts_with("word/document.xml: more than 50 MB of XML; split the file"));
        assert!(why(text(9 << 18)).starts_with("word/document.xml: more than 8 MB of text; split the file"));
        assert!(why("<w:p>".to_owned()).contains("not valid XML"));
        assert_eq!(why(nested(200) + &text(1000)), "");
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn styles_and_members() {
        assert_eq!(heading_style("Heading 2"), Some(2));
        assert_eq!(heading_style("heading3"), Some(3));
        assert_eq!(heading_style("Heading 12"), None);
        assert_eq!(member("slides/slide1.xml"), "ppt/slides/slide1.xml");
        assert_eq!(member("../docProps/x.xml"), "docProps/x.xml");
    }
}
