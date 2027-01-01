//! Limits for the Office files (`.docx`, `.pptx`, `.xlsx`) the checks read: a file of a few hundred KB can unpack to
//! gigabytes, or nest its tags until a reader that calls itself for each of them has no stack left.

use crate::err::QErr;
use crate::xml::{self, roxmltree};
use crate::zipx::Archive;
use roxmltree::Document;
use std::collections::HashSet;

/// Most bytes of XML one file may unpack to; a report of a thousand pages has a fifth of it.
pub const MAX_XML: u64 = 50 << 20;
/// Most bytes of text: the commands hold every number, word and line of it.
const MAX_TEXT: usize = 8 << 20;
/// Most tags and pieces of text.
const MAX_NODES: usize = 4_000_000;
/// Most tags inside each other; Office files have a few dozen.
const MAX_DEPTH: usize = 256;
/// Most names for namespaces (`xmlns:w`) in one part; Office files have 20 to 40. The parser looks through all that
/// hold at a tag, for the tag and each attribute.
const MAX_PREFIXES: usize = 128;
/// Most `declarations * names` of one part: each tag that declares one copies all that hold there.
const MAX_COPIES: usize = 64 << 20;
const SMALLER: &str = "split the file and check the parts";

/// What one file may still use, over all its parts.
pub struct Budget {
    xml: u64,
    text: usize,
    nodes: usize,
    /// Count attributes as tags.
    attributes: bool,
}

impl Default for Budget {
    fn default() -> Self {
        Self { xml: MAX_XML, text: MAX_TEXT, nodes: MAX_NODES, attributes: false }
    }
}

fn many_nodes() -> QErr {
    QErr::usage(format!("more than {} million tags; {SMALLER}", MAX_NODES / 1_000_000))
}

/// Refuse a part with so many namespaces that the parser needs minutes. The text is searched as it stands, before it is
/// parsed; a declaration that is only written about counts too.
fn few_namespaces(s: &str) -> Result<(), QErr> {
    let (mut names, mut all) = (HashSet::new(), 0usize);
    for (at, word) in s.match_indices("xmlns") {
        let rest = s.get(at + word.len()..).unwrap_or("");
        let end = |c: char| c.is_ascii_whitespace() || matches!(c, '=' | ':' | '<' | '>');
        let name = match rest.strip_prefix(':') {
            Some(name) => name.split(end).next().unwrap_or(""),
            None if rest.starts_with(end) => "",
            None => continue, // the start of another word
        };
        names.insert(name);
        all += 1;
        if names.len() > MAX_PREFIXES || all.saturating_mul(names.len()) > MAX_COPIES {
            return Err(QErr::usage(format!("more than {MAX_PREFIXES} namespaces, or millions of declarations: not a file Office writes")));
        }
    }
    Ok(())
}

impl Budget {
    /// For a reader that copies every tag with its attributes.
    pub fn of_copies() -> Self {
        Self { attributes: true, ..Self::default() }
    }

    /// The bytes of one part. An error of the kind `Usage` is a limit.
    pub fn read(&mut self, zip: &mut Archive, name: &str) -> Result<Vec<u8>, QErr> {
        let data = zip.read_max(name, self.xml).map_err(|e| {
            if e.msg.contains("larger than") { QErr::usage(format!("more than {} MB of XML; {SMALLER}", MAX_XML >> 20)) } else { e }
        })?;
        self.xml = self.xml.saturating_sub(data.len() as u64);
        Ok(data)
    }

    /// The parsed part; its tags and text are taken off the budget. Without recursion: that is what it guards.
    pub fn parse<'a>(&mut self, s: &'a str) -> Result<Document<'a>, QErr> {
        few_namespaces(s)?;
        let doc = xml::parse_max(s, u32::try_from(self.nodes).unwrap_or(u32::MAX))?.ok_or_else(many_nodes)?;
        let (mut n, mut depth) = (doc.root(), 0usize);
        'nodes: loop {
            let size = 1 + if self.attributes { n.attributes().len() } else { 0 };
            self.nodes = self.nodes.checked_sub(size).ok_or_else(many_nodes)?;
            if n.is_text() {
                let size = n.text().map_or(0, str::len);
                self.text = self
                    .text
                    .checked_sub(size)
                    .ok_or_else(|| QErr::usage(format!("more than {} MB of text; {SMALLER}", MAX_TEXT >> 20)))?;
            }
            if let Some(c) = n.first_child() {
                (n, depth) = (c, depth + 1);
                if depth > MAX_DEPTH {
                    return Err(QErr::usage(format!("more than {MAX_DEPTH} tags inside each other: not a file Office writes")));
                }
                continue;
            }
            loop {
                if let Some(next) = n.next_sibling() {
                    n = next;
                    break;
                }
                let Some(p) = n.parent() else { break 'nodes };
                (n, depth) = (p, depth.saturating_sub(1));
            }
        }
        Ok(doc)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::zipx::{Member, to_bytes};

    fn why(r: Result<Document<'_>, QErr>) -> String {
        r.err().map_or(String::new(), |e| e.msg)
    }

    #[test]
    fn a_file_shares_one_budget() {
        let part = |name: &str| Member { name: name.to_owned(), data: vec![b' '; 26 << 20], deflate: true, mode: None };
        let data = to_bytes(&[part("a"), part("b")]).unwrap();
        assert!(data.len() < 1 << 20);
        let mut zip = Archive::from_bytes(data).unwrap();
        let mut left = Budget::default();
        assert!(left.read(&mut zip, "a").is_ok());
        assert_eq!(left.read(&mut zip, "b").unwrap_err().msg, "more than 50 MB of XML; split the file and check the parts");
        assert!(left.read(&mut zip, "no").unwrap_err().msg.contains("no item named"));
        // the text of two parts
        let text = format!("<a>{}</a>", "x".repeat(5 << 20));
        assert!(left.parse(&text).is_ok());
        assert!(why(left.parse(&text)).starts_with("more than 8 MB of text"));
    }

    #[test]
    fn a_dtd_or_too_many_namespaces_are_refused_at_once() {
        let start = std::time::Instant::now();
        let entity = format!("<!DOCTYPE a [<!ENTITY x \"{}\">]><a>{}</a>", "y".repeat(1 << 20), "<b>&x;</b>".repeat(100_000));
        assert!(why(Budget::default().parse(&entity)).contains("DTD"));
        assert!(why(Budget::default().parse("<?xml version='1.0'?>\n<!DOCTYPE a><a/>")).contains("DTD"));
        let declared = |n: usize| (0..n).map(|i| format!(" xmlns:n{i} = 'u{i}'")).collect::<String>();
        let many = format!("<a{}>{}</a>", declared(60_000), "<n59999:b/>".repeat(100_000));
        assert!(why(Budget::default().parse(&many)).contains("namespaces"));
        // one more on each level, or on tags beside each other
        let deep: String = (0..60_000).map(|i| format!("<a xmlns:n{i}='u'>")).collect();
        assert!(why(Budget::default().parse(&deep)).contains("namespaces"));
        let wide = format!("<a{}>{}</a>", declared(120), "<b xmlns='u'/>".repeat(1_000_000));
        assert!(why(Budget::default().parse(&wide)).contains("namespaces"));
        assert!(start.elapsed().as_secs() < 10, "{:?}", start.elapsed());
        // Word declares some 40 at the root and two more in every picture; other programs repeat one on every cell
        let word = format!("<a{}>{}</a>", declared(40), "<p xmlns:a='x'><q xmlns:pic='y'/></p>".repeat(20_000));
        assert_eq!(why(Budget::default().parse(&word)), "");
        let cells = format!("<a{}>{}</a>", declared(10), "<c xmlns='x'/>".repeat(500_000));
        assert_eq!(why(Budget::default().parse(&cells)), "");
        assert_eq!(why(Budget::default().parse("<a>&lt;!DOCTYPE html&gt; &amp; xmlns:a=\"x\"</a>")), "");
    }

    #[test]
    fn tags_are_counted_and_not_nested_too_deep() {
        let nested = |n: usize| "<a>".repeat(n) + &"</a>".repeat(n);
        assert!(Budget::default().parse(&nested(250)).is_ok());
        assert!(why(Budget::default().parse(&nested(200_000))).contains("256 tags inside each other"));
        let mut small = Budget { nodes: 10, ..Budget::default() };
        assert!(small.parse("<a><b/><b/><b/></a>").is_ok());
        assert_eq!(small.nodes, 5);
        assert!(why(small.parse("<a><b/><b/><b/><b/></a>")).contains("million tags"));
        assert!(!why(small.parse("<a><b></a>")).contains("million tags"));
        let tags = "<a><b c='' d='' e=''/></a>";
        assert!(Budget { nodes: 5, ..Budget::default() }.parse(tags).is_ok());
        assert!(Budget { nodes: 6, ..Budget::of_copies() }.parse(tags).is_ok());
        assert!(why(Budget { nodes: 5, ..Budget::of_copies() }.parse(tags)).contains("million tags"));
    }
}
