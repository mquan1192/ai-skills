//! XML. Source: `xml` (5 files). Read-only parsing is `roxmltree`, re-exported here.
//! A Python `ET.fromstring(bytes)` is `let s = xml::decode(&bytes)?; let doc = xml::parse(&s)?;` (the document
//! borrows the text). The text of a parse error is that of `roxmltree`, not of expat.

use crate::err::QErr;
pub use roxmltree;

/// The text of an XML file: UTF-8 (with or without BOM), or UTF-16 with a BOM.
pub fn decode(bytes: &[u8]) -> Result<String, QErr> {
    let utf16 = |rest: &[u8], unit: fn([u8; 2]) -> u16| {
        let (pairs, odd) = rest.as_chunks::<2>();
        let units: Vec<u16> = pairs.iter().map(|p| unit(*p)).collect();
        if odd.is_empty() { String::from_utf16(&units).ok() } else { None }
    };
    let s = if let Some(rest) = bytes.strip_prefix(b"\xff\xfe") {
        utf16(rest, u16::from_le_bytes)
    } else if let Some(rest) = bytes.strip_prefix(b"\xfe\xff") {
        utf16(rest, u16::from_be_bytes)
    } else {
        std::str::from_utf8(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes)).ok().map(str::to_owned)
    };
    s.ok_or_else(|| QErr::failed("not well-formed (invalid token)"))
}

/// Parse `text` into a document (`ElementTree.fromstring`). A DTD is accepted, as in Python.
pub fn parse(text: &str) -> Result<roxmltree::Document<'_>, QErr> {
    let o = roxmltree::ParsingOptions { allow_dtd: true, ..roxmltree::ParsingOptions::default() };
    roxmltree::Document::parse_with_options(text, o).map_err(|e| QErr::failed(e.to_string()))
}

/// `parse` of a part of an Office file, which never has a DTD: a short one can hold entities that expand for minutes.
/// `None` when the document has more than `nodes` tags, pieces of text and comments.
pub(crate) fn parse_max(text: &str, nodes: u32) -> Result<Option<roxmltree::Document<'_>>, QErr> {
    let o = roxmltree::ParsingOptions { nodes_limit: nodes, ..roxmltree::ParsingOptions::default() };
    match roxmltree::Document::parse_with_options(text, o) {
        Ok(doc) => Ok(Some(doc)),
        Err(roxmltree::Error::NodesLimitReached) => Ok(None),
        Err(roxmltree::Error::DtdDetected) => Err(QErr::usage("it has a DTD (<!DOCTYPE), which no Office program writes: not read")),
        Err(e) => Err(QErr::failed(e.to_string())),
    }
}

/// `xml.sax.saxutils.escape(s)`.
pub fn escape(s: &str) -> Result<String, QErr> {
    Ok(esc(s))
}

/// `escape` without the `Result`.
pub fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('>', "&gt;").replace('<', "&lt;")
}

/// Attribute text as `ElementTree` writes it (`_escape_attrib`), without the quotes.
pub fn esc_attr(s: &str) -> String {
    esc(s).replace('"', "&quot;").replace('\r', "&#13;").replace('\n', "&#10;").replace('\t', "&#09;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_and_escape() {
        let bytes = b"\xef\xbb\xbf<!DOCTYPE a><a x=\"1&amp;2\"><b>t</b></a>";
        let s = decode(bytes).unwrap();
        let d = parse(&s).unwrap();
        assert_eq!(d.root_element().attribute("x"), Some("1&2"));
        assert!(parse("<a>").is_err());
        assert!(decode(b"\xff").is_err());
        assert_eq!(decode(b"\xff\xfe<\x00a\x00").unwrap(), "<a");
        // ET.tostring(ET.Element("a", {"k": 'a"b\n\t<&>\r'})) → k="a&quot;b&#10;&#09;&lt;&amp;&gt;&#13;"
        assert_eq!(esc_attr("a\"b\n\t<&>\r"), "a&quot;b&#10;&#09;&lt;&amp;&gt;&#13;");
        assert_eq!(escape("a<b&\"c\">").unwrap(), "a&lt;b&amp;\"c\"&gt;");
    }
}
