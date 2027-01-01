//! Writers of `diagram.rs`: static SVG, draw.io and Mermaid. Port of the matching functions of diagram.py.

use super::layout::group_boxes;
use super::*;

pub(super) fn node_colors(n: &Node) -> (&'static str, &'static str, &'static str) {
    let (fill, stroke) = style(&n.shape);
    match n.tone.as_deref().and_then(tone_colors) {
        Some(t) => t,
        None => (fill, stroke, INK),
    }
}

pub(super) fn node_box(m: &Model, i: usize) -> B {
    let (cx, cy, w, h) = m.geo.at(i);
    (cx - w / 2.0, cy - h / 2.0, w, h)
}

// ---------------------------------------------------------------------------------------------- SVG

pub(super) fn svg_text(x: f64, y: f64, lines: &[String], size: f64, anchor: &str, weight: Option<&str>, fill: &str) -> Vec<String> {
    svg_lines(x, y, lines, (size, LH), anchor, weight, fill)
}

/// `font`: size and line height.
fn svg_lines(x: f64, y: f64, lines: &[String], font: (f64, f64), anchor: &str, weight: Option<&str>, fill: &str) -> Vec<String> {
    let (size, lh) = font;
    let mut out = Vec::new();
    for (k, l) in lines.iter().enumerate() {
        let mut attrs = format!(
            "x=\"{:.1}\" y=\"{:.1}\" font-size=\"{:.0}\" text-anchor=\"{anchor}\" fill=\"{fill}\"",
            x,
            y + k as f64 * size * lh,
            size
        );
        if let Some(w) = weight {
            attrs.push_str(&format!(" font-weight=\"{w}\""));
        }
        out.push(format!("<text {attrs}>{}</text>", esc(l)));
    }
    out
}

fn node_svg(m: &Model, n: &Node, geo: B) -> Vec<String> {
    if n.shape == "entity" {
        return er::entity_svg(n, geo);
    }
    let (cx, cy, w, h) = geo;
    let (x, y) = (cx - w / 2.0, cy - h / 2.0);
    let (fill, stroke, ink) = node_colors(n);
    let s = n.shape.as_str();
    let a = format!("fill=\"{fill}\" stroke=\"{stroke}\" stroke-width=\"1.4\"");
    let mut out: Vec<String> = Vec::new();
    match s {
        "initial" => return vec![format!("<circle cx=\"{cx:.1}\" cy=\"{cy:.1}\" r=\"{:.1}\" {a}/>", w / 2.0)],
        "final" => {
            return vec![
                format!("<circle cx=\"{cx:.1}\" cy=\"{cy:.1}\" r=\"{:.1}\" {a}/>", w / 2.0),
                format!("<circle cx=\"{cx:.1}\" cy=\"{cy:.1}\" r=\"{:.1}\" fill=\"{INK}\"/>", w / 2.0 - 5.0),
            ];
        }
        // flat, with pointed ends: the question has the whole width of the box
        "decision" => {
            let k = spine::TIP.min(w / 4.0);
            out.push(format!(
                "<polygon points=\"{x:.1},{cy:.1} {:.1},{y:.1} {:.1},{y:.1} {:.1},{cy:.1} {:.1},{:.1} {:.1},{:.1}\" {a}/>",
                x + k,
                x + w - k,
                x + w,
                x + w - k,
                y + h,
                x + k,
                y + h
            ));
        }
        "choice" => out.push(format!(
            "<polygon points=\"{cx:.1},{y:.1} {:.1},{cy:.1} {cx:.1},{:.1} {x:.1},{cy:.1}\" {a}/>",
            x + w,
            y + h
        )),
        "start" | "end" => out.push(format!(
            "<rect x=\"{x:.1}\" y=\"{y:.1}\" width=\"{w:.1}\" height=\"{h:.1}\" rx=\"{:.1}\" {a}/>",
            h / 2.0
        )),
        "io" => {
            let k = 14.0;
            out.push(format!(
                "<polygon points=\"{:.1},{y:.1} {:.1},{y:.1} {:.1},{:.1} {x:.1},{:.1}\" {a}/>",
                x + k,
                x + w,
                x + w - k,
                y + h,
                y + h
            ));
        }
        "store" => {
            let ry = 8.0;
            out.push(format!(
                "<path d=\"M{x:.1},{:.1} a{:.1},8 0 0,1 {w:.1},0 v{:.1} a{:.1},8 0 0,1 {:.1},0 z\" {a}/>",
                y + ry,
                w / 2.0,
                h - 2.0 * ry,
                w / 2.0,
                -w
            ));
            out.push(format!(
                "<path d=\"M{x:.1},{:.1} a{:.1},8 0 0,0 {w:.1},0\" fill=\"none\" stroke=\"{stroke}\" stroke-width=\"1.4\"/>",
                y + ry,
                w / 2.0
            ));
        }
        "external" => out.push(format!(
            "<rect x=\"{x:.1}\" y=\"{y:.1}\" width=\"{w:.1}\" height=\"{h:.1}\" rx=\"6\" {a} stroke-dasharray=\"6 4\"/>"
        )),
        _ => out.push(format!("<rect x=\"{x:.1}\" y=\"{y:.1}\" width=\"{w:.1}\" height=\"{h:.1}\" rx=\"8\" {a}/>")),
    }
    if s == "choice" {
        return out;
    }
    let items: Vec<String> = n.items.iter().map(|i| format!("\u{2022} {i}")).collect();
    let lh = m.line_h();
    let base = lh / 2.0 + 0.35;
    let mut top = cy - body_height(n, lh) / 2.0 + if s == "store" { 8.0 } else { 0.0 };
    out.extend(svg_lines(cx, top + FONT * base, &n.lines, (FONT, lh), "middle", if items.is_empty() { None } else { Some("600") }, ink));
    top += n.lines.len() as f64 * FONT * lh;
    if let Some(role) = &n.role {
        out.extend(svg_text(cx, top + spine::FONT_ROLE * base, std::slice::from_ref(role), spine::FONT_ROLE, "middle", None, ink));
        top += spine::FONT_ROLE * lh;
    }
    if !items.is_empty() {
        let iy = top + 8.0;
        out.push(format!(
            "<line x1=\"{:.1}\" y1=\"{:.1}\" x2=\"{:.1}\" y2=\"{:.1}\" stroke=\"{stroke}\" stroke-width=\"0.8\"/>",
            x + 10.0,
            iy - 4.0,
            x + w - 10.0,
            iy - 4.0
        ));
        out.extend(svg_lines(x + PAD_X, iy + FONT_ITEM * base, &items, (FONT_ITEM, lh), "start", None, ink));
    }
    out
}

/// Two diagrams in one HTML page must share no id (DE-L04): every id ends with a hash of the drawing.
pub(super) fn render_svg(m: &Model) -> String {
    svg_with(m, &crate::svg_id::suffix(&svg_with(m, "")))
}

fn svg_with(m: &Model, sfx: &str) -> String {
    let (w, h) = (m.w, m.h);
    let mut out: Vec<String> = vec![
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>".to_owned(),
        format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\" role=\"img\" aria-labelledby=\"dt-{sfx} dd-{sfx}\" font-family=\"{}\" xml:lang=\"{}\">",
            fonts(&m.lang),
            m.lang
        ),
        format!("<title id=\"dt-{sfx}\">{}</title>", esc(&alt::title(m))),
        format!("<desc id=\"dd-{sfx}\">{}</desc>", esc(&alt::describe(m, true))),
    ];
    if m.ty != "er" {
        let head = if m.compact { 6 } else { 9 };
        out.push(format!(
            "<defs><marker id=\"ah-{sfx}\" viewBox=\"0 0 10 10\" refX=\"9.5\" refY=\"5\" markerWidth=\"{head}\" markerHeight=\"{head}\" orient=\"auto\"><path d=\"M0,0 L10,5 L0,10 z\" fill=\"{LINE}\"/></marker>"
        ));
        out.push(format!(
            "<marker id=\"ao-{sfx}\" viewBox=\"0 0 10 10\" refX=\"9.5\" refY=\"5\" markerWidth=\"{head}\" markerHeight=\"{head}\" orient=\"auto\"><path d=\"M0,0 L10,5 L0,10\" fill=\"none\" stroke=\"{LINE}\" stroke-width=\"1.5\"/></marker></defs>"
        ));
    }
    out.push("<rect width=\"100%\" height=\"100%\" fill=\"#FFFFFF\"/>".to_owned());
    if !m.title.is_empty() {
        out.extend(svg_text(m.margin(), m.margin() + FONT_TITLE, std::slice::from_ref(&m.title), FONT_TITLE, "start", Some("600"), INK));
    }
    for (gid, (x, y, gw, gh)) in group_boxes(m) {
        let label = m.groups.iter().find(|g| g.id == gid).map_or("", |g| g.label.as_str());
        out.push(format!(
            "<rect x=\"{x:.1}\" y=\"{y:.1}\" width=\"{gw:.1}\" height=\"{gh:.1}\" rx=\"10\" fill=\"#F7F8FA\" stroke=\"#A0AEC0\" stroke-width=\"1.2\" stroke-dasharray=\"5 4\"/>"
        ));
        out.extend(svg_text(x + 12.0, y + 18.0, &[label.to_owned()], FONT_EDGE + 1.0, "start", Some("600"), MUTED));
    }
    if m.ty == "sequence" {
        for i in 0..m.nodes.len() {
            let (cx, cy, _, nh) = m.geo.at(i);
            out.push(format!(
                "<line x1=\"{cx:.1}\" y1=\"{:.1}\" x2=\"{cx:.1}\" y2=\"{:.1}\" stroke=\"{MUTED}\" stroke-width=\"1\" stroke-dasharray=\"4 4\"/>",
                cy + nh / 2.0,
                m.seq_bottom
            ));
        }
    }
    let note_style = style("note");
    for e in &m.edges {
        if let Some((x, y, bw, bh)) = e.note_box {
            out.push(format!(
                "<rect x=\"{x:.1}\" y=\"{y:.1}\" width=\"{bw:.1}\" height=\"{bh:.1}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"1\"/>",
                note_style.0, note_style.1
            ));
            out.extend(svg_text(x + bw / 2.0, y + 6.0 + FONT_EDGE, &e.lines, FONT_EDGE, "middle", None, INK));
            continue;
        }
        let dash = if e.style == "dashed" { " stroke-dasharray=\"6 4\"" } else { "" };
        let marker = match (e.card, e.kind.as_str()) {
            (Some(_), _) => String::new(),
            (_, "reply") => format!(" marker-end=\"url(#ao-{sfx})\""),
            _ => format!(" marker-end=\"url(#ah-{sfx})\""),
        };
        let pts: Vec<String> = e.points.iter().map(|(x, y)| format!("{x:.1},{y:.1}")).collect();
        out.push(format!(
            "<polyline points=\"{}\" fill=\"none\" stroke=\"{LINE}\" stroke-width=\"1.6\" stroke-linejoin=\"round\"{dash}{marker}/>",
            pts.join(" ")
        ));
        out.extend(er::ends_svg(e));
    }
    if m.compact {
        out.extend(spine::joints(m).iter().map(|(x, y)| format!("<circle cx=\"{x:.1}\" cy=\"{y:.1}\" r=\"3\" fill=\"{LINE}\"/>")));
    }
    for (i, n) in m.nodes.iter().enumerate() {
        out.extend(node_svg(m, n, m.geo.at(i)));
    }
    for e in &m.edges {
        if let Some((x, y, bw, bh)) = e.label_box.filter(|_| !e.lines.is_empty()) {
            out.push(format!(
                "<rect x=\"{x:.1}\" y=\"{y:.1}\" width=\"{bw:.1}\" height=\"{bh:.1}\" fill=\"#FFFFFF\" fill-opacity=\"0.92\"/>"
            ));
            let (size, lh) = (m.edge_font(), m.line_h());
            let first = if m.compact { size * (lh / 2.0 + 0.35) } else { 2.0 + size };
            out.extend(svg_lines(x + bw / 2.0, y + first, &e.lines, (size, lh), "middle", None, INK));
        }
    }
    if !m.note.is_empty() {
        out.extend(svg_text(m.margin(), h as f64 - m.margin(), std::slice::from_ref(&m.note), m.edge_font(), "start", None, MUTED));
    }
    out.push("</svg>".to_owned());
    out.join("\n") + "\n"
}

// ---------------------------------------------------------------------------------------------- draw.io

fn drawio_shape(shape: &str) -> &'static str {
    match shape {
        "state" => "rounded=1;arcSize=20;",
        "start" | "end" => "rounded=1;arcSize=50;",
        "decision" => "shape=hexagon;perimeter=hexagonPerimeter2;fixedSize=1;size=16;",
        "choice" => "rhombus;",
        "io" => "shape=parallelogram;perimeter=parallelogramPerimeter;size=0.1;",
        "store" => "shape=cylinder3;boundedLbl=1;size=8;",
        "external" => "rounded=1;arcSize=8;dashed=1;",
        "initial" => "ellipse;",
        "final" => "ellipse;shape=doubleEllipse;",
        _ => "rounded=1;arcSize=12;",
    }
}

fn drawio_label(n: &Node) -> String {
    let role = n.role.as_ref().map_or_else(String::new, |r| format!("<br><font style=\"font-size:{:.0}px\">{}</font>", spine::FONT_ROLE, esc(r)));
    if n.items.is_empty() {
        return if role.is_empty() { esc(&n.label) } else { esc(&format!("{}{role}", esc(&n.label))) };
    }
    let inner = format!(
        "<b>{}</b>{role}<hr><div style=\"text-align:left\">{}</div>",
        esc(&n.label),
        n.items.iter().map(|i| format!("\u{2022} {}", esc(i))).collect::<Vec<_>>().join("<br>")
    );
    esc(&inner)
}

pub(super) fn geom(x: f64, y: f64, w: f64, h: f64) -> String {
    format!("<mxGeometry x=\"{x:.1}\" y=\"{y:.1}\" width=\"{w:.1}\" height=\"{h:.1}\" as=\"geometry\"/>")
}

fn clamp01(v: f64) -> f64 {
    v.clamp(0.0, 1.0)
}

fn mx_points(pts: &[P]) -> String {
    pts.iter().map(|(x, y)| format!("<mxPoint x=\"{x:.1}\" y=\"{y:.1}\"/>")).collect()
}

pub(super) fn render_drawio(m: &Model) -> String {
    let font = fonts(&m.lang).split(',').next().unwrap_or("");
    let mut cells: Vec<String> = vec!["<mxCell id=\"0\"/>".to_owned(), "<mxCell id=\"1\" parent=\"0\"/>".to_owned()];
    if !m.title.is_empty() {
        cells.push(format!(
            "<mxCell id=\"title\" value=\"{}\" style=\"text;html=1;align=left;verticalAlign=middle;fontStyle=1;fontSize={:.0};fontFamily={font};\" vertex=\"1\" parent=\"1\">{}</mxCell>",
            esc(&m.title),
            FONT_TITLE,
            geom(m.margin(), m.margin(), 200.0_f64.max(text_w(&m.title, FONT_TITLE) + 20.0), 28.0)
        ));
    }
    for (gid, (x, y, w, h)) in group_boxes(m) {
        let label = m.groups.iter().find(|g| g.id == gid).map_or("", |g| g.label.as_str());
        cells.push(format!(
            "<mxCell id=\"g_{gid}\" value=\"{}\" style=\"rounded=1;arcSize=4;dashed=1;fillColor=#F7F8FA;strokeColor=#A0AEC0;verticalAlign=top;align=left;spacingLeft=10;fontStyle=1;fontColor=#718096;fontSize=13;fontFamily={font};html=1;\" vertex=\"1\" parent=\"1\">{}</mxCell>",
            esc(label),
            geom(x, y, w, h)
        ));
    }
    for (i, n) in m.nodes.iter().enumerate() {
        if n.shape == "entity" {
            cells.extend(er::entity_drawio(m, i, n, font));
            continue;
        }
        let (cx, cy, w, h) = m.geo.at(i);
        let (fill, stroke, ink) = node_colors(n);
        let st = format!(
            "{}whiteSpace=wrap;html=1;fillColor={fill};strokeColor={stroke};fontFamily={font};fontSize={:.0};fontColor={ink};",
            drawio_shape(&n.shape),
            FONT
        );
        cells.push(format!(
            "<mxCell id=\"n_{}\" value=\"{}\" style=\"{st}\" vertex=\"1\" parent=\"1\">{}</mxCell>",
            n.id,
            drawio_label(n),
            geom(cx - w / 2.0, cy - h / 2.0, w, h)
        ));
    }
    if m.ty == "sequence" {
        for (i, n) in m.nodes.iter().enumerate() {
            let (cx, cy, _, h) = m.geo.at(i);
            cells.push(format!(
                "<mxCell id=\"life_{}\" style=\"endArrow=none;dashed=1;html=1;strokeColor={MUTED};\" edge=\"1\" parent=\"1\"><mxGeometry relative=\"1\" as=\"geometry\"><mxPoint x=\"{cx:.1}\" y=\"{:.1}\" as=\"sourcePoint\"/><mxPoint x=\"{cx:.1}\" y=\"{:.1}\" as=\"targetPoint\"/></mxGeometry></mxCell>",
                n.id,
                cy + h / 2.0,
                m.seq_bottom
            ));
        }
    }
    let note_style = style("note");
    for (k, e) in m.edges.iter().enumerate() {
        if let Some((x, y, w, h)) = e.note_box {
            cells.push(format!(
                "<mxCell id=\"note_{k}\" value=\"{}\" style=\"shape=note;size=10;whiteSpace=wrap;html=1;fillColor={};strokeColor={};fontFamily={font};fontSize={:.0};\" vertex=\"1\" parent=\"1\">{}</mxCell>",
                esc(&e.label),
                note_style.0,
                note_style.1,
                m.edge_font(),
                geom(x, y, w, h)
            ));
            continue;
        }
        let ends = match e.card {
            Some(card) => er::drawio_ends(card),
            None if e.kind == "reply" => "endArrow=open;endFill=0;".to_owned(),
            None => "endArrow=block;endFill=1;".to_owned(),
        };
        let mut st = format!(
            "edgeStyle=orthogonalEdgeStyle;rounded=0;html=1;strokeColor={LINE};strokeWidth=1.6;fontFamily={font};fontSize={:.0};labelBackgroundColor=#FFFFFF;{ends}{}",
            m.edge_font(),
            if e.style == "dashed" { "dashed=1;" } else { "" }
        );
        let (first, last) = (e.points.first().copied().unwrap_or((0.0, 0.0)), e.points.last().copied().unwrap_or((0.0, 0.0)));
        let inner_pts: &[P] = if e.points.len() >= 2 { e.points.get(1..e.points.len() - 1).unwrap_or(&[]) } else { &[] };
        let inner = mx_points(inner_pts);
        if m.ty == "sequence" {
            st = st.replace("edgeStyle=orthogonalEdgeStyle;", "") + "verticalAlign=bottom;";
            let arr = if inner.is_empty() { String::new() } else { format!("<Array as=\"points\">{inner}</Array>") };
            cells.push(format!(
                "<mxCell id=\"e{k}\" value=\"{}\" style=\"{st}\" edge=\"1\" parent=\"1\"><mxGeometry relative=\"1\" as=\"geometry\"><mxPoint x=\"{:.1}\" y=\"{:.1}\" as=\"sourcePoint\"/><mxPoint x=\"{:.1}\" y=\"{:.1}\" as=\"targetPoint\"/>{arr}</mxGeometry></mxCell>",
                esc(&e.label),
                first.0,
                first.1,
                last.0,
                last.1
            ));
            continue;
        }
        let (sx, sy, sw, sh) = node_box(m, e.from);
        let (tx, ty, tw, th) = node_box(m, e.to);
        st.push_str(&format!(
            "exitX={:.3};exitY={:.3};exitDx=0;exitDy=0;entryX={:.3};entryY={:.3};entryDx=0;entryDy=0;",
            clamp01((first.0 - sx) / sw),
            clamp01((first.1 - sy) / sh),
            clamp01((last.0 - tx) / tw),
            clamp01((last.1 - ty) / th)
        ));
        let arr = if inner.is_empty() { String::new() } else { format!("<Array as=\"points\">{inner}</Array>") };
        cells.push(format!(
            "<mxCell id=\"e{k}\" value=\"{}\" style=\"{st}\" edge=\"1\" parent=\"1\" source=\"n_{}\" target=\"n_{}\"><mxGeometry relative=\"1\" as=\"geometry\">{arr}</mxGeometry></mxCell>",
            esc(&e.label),
            m.id(e.from),
            m.id(e.to)
        ));
    }
    if !m.note.is_empty() {
        cells.push(format!(
            "<mxCell id=\"note\" value=\"{}\" style=\"text;html=1;align=left;fontSize={:.0};fontColor={MUTED};fontFamily={font};\" vertex=\"1\" parent=\"1\">{}</mxCell>",
            esc(&m.note),
            m.edge_font(),
            geom(m.margin(), m.h as f64 - m.margin() - 18.0, m.w as f64 - 2.0 * m.margin(), 22.0)
        ));
    }
    let name = esc(if m.title.is_empty() { &m.ty } else { &m.title });
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<mxfile host=\"q design diagram\" type=\"device\">\n<diagram id=\"d1\" name=\"{name}\">\n<mxGraphModel grid=\"1\" gridSize=\"10\" guides=\"1\" tooltips=\"1\" connect=\"1\" arrows=\"1\" fold=\"1\" page=\"1\" pageScale=\"1\" pageWidth=\"{}\" pageHeight=\"{}\" math=\"0\" shadow=\"0\">\n<root>\n{}\n</root>\n</mxGraphModel>\n</diagram>\n</mxfile>\n",
        m.w,
        m.h,
        cells.join("\n")
    )
}

// ---------------------------------------------------------------------------------------------- Mermaid

/// One pass: an entity made here is never escaped again. A line break inside a label would end the statement.
pub(super) fn mm_text(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        match c {
            '&' => out.push_str("#amp;"),
            '"' => out.push_str("#quot;"),
            ';' => out.push_str("#59;"),
            '<' => out.push_str("#lt;"),
            '>' => out.push_str("#gt;"),
            '#' => out.push_str("#35;"),
            '`' => out.push_str("#96;"),
            c if c.is_control() => out.push(' '),
            other => out.push(other),
        }
    }
    out
}

/// A flowchart label is Markdown: "1. Check" or "- Check" at its start would be a list, which viewers refuse to draw.
fn mm_md_text(s: &str) -> String {
    let t = mm_text(s);
    let digits = t.chars().take_while(char::is_ascii_digit).count();
    let mut rest = t.chars().skip(digits);
    let (mark, after) = (rest.next(), rest.next());
    if after != Some(' ') {
        return t;
    }
    let code = match (digits, mark) {
        (1.., Some('.')) => "#46;",
        (1.., Some(')')) => "#41;",
        (0, Some('-')) => "#45;",
        (0, Some('*')) => "#42;",
        (0, Some('+')) => "#43;",
        _ => return t,
    };
    let (head, tail): (String, String) = (t.chars().take(digits).collect(), t.chars().skip(digits + 1).collect());
    format!("{head}{code}{tail}")
}

/// Text after a `:` in a state diagram: older viewers stop at a second colon.
fn mm_state_text(s: &str) -> String {
    mm_text(s).replace(':', "#58;")
}

/// `accTitle` / `accDescr` take the rest of the line as plain text: no entity is decoded there. `<`, `>` and `&` are
/// shown as HTML code by older viewers, so they become the full-width signs; `#x;` would be read as an entity.
fn mm_acc(s: &str) -> String {
    let mut out = String::new();
    let mut word_after_hash = false;
    for c in alt::one_line(s).chars() {
        if c == ';' && word_after_hash {
            out.push(' ');
        }
        word_after_hash = c == '#' || (word_after_hash && (c.is_alphanumeric() || c == '_'));
        out.push(match c {
            '<' => '＜',
            '>' => '＞',
            '&' => '＆',
            other => other,
        });
    }
    out.replace("%%", "%")
}

fn mm_node_label(n: &Node) -> String {
    let mut t = mm_md_text(&n.label);
    if let Some(role) = &n.role {
        t.push_str(&format!("<br/>{}", mm_text(role)));
    }
    if !n.items.is_empty() {
        t.push_str("<br/>");
        t.push_str(&n.items.iter().map(|i| format!("\u{2022} {}", mm_text(i))).collect::<Vec<_>>().join("<br/>"));
    }
    format!("\"{t}\"")
}

fn mm_shape(shape: &str) -> (&'static str, &'static str) {
    match shape {
        "start" | "end" => ("([", "])"),
        "decision" => ("{", "}"),
        "io" => ("[/", "/]"),
        "store" => ("[(", ")]"),
        _ => ("[", "]"),
    }
}

/// classDef / class lines for the nodes that carry a tone.
fn mm_tones(m: &Model) -> Vec<String> {
    let mut out = Vec::new();
    for (tone, fill, stroke, text) in TONES {
        let ids: Vec<&str> = m.nodes.iter().filter(|n| n.tone.as_deref() == Some(tone)).map(|n| n.id.as_str()).collect();
        if !ids.is_empty() {
            out.push(format!("    classDef tone_{tone} fill:{fill},stroke:{stroke},color:{text}"));
            out.push(format!("    class {} tone_{tone}", ids.join(",")));
        }
    }
    out
}

fn render_mermaid_text(m: &Model, typed: bool) -> String {
    let acc = [format!("    accTitle: {}", mm_acc(&alt::title(m))), format!("    accDescr: {}", mm_acc(&alt::describe(m, false)))];
    let mut out: Vec<String> = Vec::new();
    if !m.title.is_empty() {
        out.extend(["---".to_owned(), format!("title: \"{}\"", alt::one_line(&m.title).replace('"', "'").replace('\\', "\\\\")), "---".to_owned()]);
    }
    match m.ty.as_str() {
        "flow" | "block" => {
            out.push(format!("flowchart {}", if m.direction == "TB" { "TD" } else { "LR" }));
            out.extend(acc);
            let node_line = |n: &Node, indent: &str| {
                let (o, c) = mm_shape(&n.shape);
                format!("{indent}{}{o}{}{c}", n.id, mm_node_label(n))
            };
            for g in &m.groups {
                out.push(format!("    subgraph {} [\"{}\"]", g.id, mm_text(&g.label)));
                out.extend(m.nodes.iter().filter(|n| n.group.as_deref() == Some(g.id.as_str())).map(|n| node_line(n, "        ")));
                out.push("    end".to_owned());
            }
            out.extend(m.nodes.iter().filter(|n| n.group.is_none()).map(|n| node_line(n, "    ")));
            for e in &m.edges {
                let arrow = if e.style == "dashed" { "-.->" } else { "-->" };
                let lab = if e.label.is_empty() { String::new() } else { format!("|\"{}\"|", mm_md_text(&e.label)) };
                out.push(format!("    {} {arrow}{lab} {}", m.id(e.from), m.id(e.to)));
            }
            let ext: Vec<&str> = m.nodes.iter().filter(|n| n.shape == "external").map(|n| n.id.as_str()).collect();
            if !ext.is_empty() {
                out.push("    classDef external stroke-dasharray: 5 4".to_owned());
                out.push(format!("    class {} external", ext.join(",")));
            }
            out.extend(mm_tones(m));
        }
        "state" => {
            out.push("stateDiagram-v2".to_owned());
            if m.direction == "LR" {
                out.push("    direction LR".to_owned());
            }
            out.extend(acc);
            for n in &m.nodes {
                if n.shape == "state" {
                    out.push(format!("    state \"{}\" as {}", mm_text(&n.label), n.id));
                    out.extend(n.items.iter().map(|i| format!("    {} : \u{2022} {}", n.id, mm_state_text(i))));
                } else if n.shape == "choice" {
                    out.push(format!("    state {} <<choice>>", n.id));
                }
            }
            out.extend(mm_tones(m));
            let shape_of = |i: usize| m.nodes.get(i).map_or("", |n| n.shape.as_str());
            for e in &m.edges {
                let a = if shape_of(e.from) == "initial" { "[*]" } else { m.id(e.from) };
                let b = if shape_of(e.to) == "final" { "[*]" } else { m.id(e.to) };
                let lab = if e.label.is_empty() { String::new() } else { format!(" : {}", mm_state_text(&e.label)) };
                out.push(format!("    {a} --> {b}{lab}"));
            }
        }
        "er" => {
            // no `direction` line: viewers before 11.5 draw it as two more entities
            out.push("erDiagram".to_owned());
            out.extend(acc);
            out.extend(er::mermaid_lines(m));
        }
        _ => {
            out.push("sequenceDiagram".to_owned());
            out.extend(acc);
            for n in &m.nodes {
                // typed participants stop the whole diagram in an older viewer, so they are written only on request
                let kind = if typed && n.shape == "store" { "@{ \"type\" : \"database\" }" } else { "" };
                out.push(format!("    participant {}{kind} as {}", n.id, mm_text(&n.label)));
            }
            for e in &m.edges {
                if e.kind == "note" {
                    let over = if e.from == e.to { m.id(e.from).to_owned() } else { format!("{},{}", m.id(e.from), m.id(e.to)) };
                    out.push(format!("    Note over {over}: {}", mm_text(&e.label)));
                } else {
                    let arrow = if e.kind == "reply" || e.style == "dashed" { "-->>" } else { "->>" };
                    let lab = mm_text(&e.label);
                    out.push(format!("    {}{arrow}{}: {}", m.id(e.from), m.id(e.to), if lab.is_empty() { " " } else { &lab }));
                }
            }
        }
    }
    out.join("\n") + "\n"
}

/// `typed`: write the `store` of a sequence as a database participant (`--mermaid-shapes`).
pub(super) fn render_mermaid(m: &Model, typed: bool) -> String {
    render_mermaid_text(m, typed)
}

pub(super) fn render_md(m: &Model, spec_name: &str, typed: bool) -> String {
    format!(
        "<!-- diagram made by q design diagram from {spec_name}: change the spec and build again, not this block -->\n```mermaid\n{}```\n",
        render_mermaid_text(m, typed)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model(src: &str) -> Model {
        let (m, p, _) = build(&pyjson::loads(src).expect("json"));
        m.unwrap_or_else(|| panic!("{:?}", p.iter().map(Problem::line).collect::<Vec<_>>()))
    }

    /// Every `id="…"` and every id a reference uses.
    fn ids(svg: &str) -> (Vec<String>, Vec<String>) {
        let after = |mark: &str, end: char| -> Vec<String> {
            svg.split(mark).skip(1).filter_map(|s| s.split(end).next()).flat_map(str::split_whitespace).map(str::to_owned).collect()
        };
        let mut used = after("aria-labelledby=\"", '"');
        used.extend(after("url(#", ')'));
        (after(" id=\"", '"'), used)
    }

    #[test]
    fn ids_of_two_diagrams_differ_and_references_hold() {
        let svgs: Vec<String> =
            ["flow", "block", "sequence", "state", "er"].iter().map(|k| render_svg(&model(&example(k).map(|v| pyjson::dumps(&v, Opts::utf8())).expect("example")))).collect();
        let mut all: Vec<String> = Vec::new();
        for svg in &svgs {
            let (own, used) = ids(svg);
            assert!(own.len() >= 2 && used.iter().all(|u| own.contains(u)), "{own:?} {used:?}");
            assert!(own.iter().all(|i| !all.contains(i)));
            all.extend(own);
        }
        let again = render_svg(&model(EXAMPLE_FLOW));
        assert_eq!(svgs.first(), Some(&again));
    }

    #[test]
    fn mermaid_names_and_describes_itself() {
        let t = render_mermaid(&model(EXAMPLE_FLOW), false);
        assert!(t.contains("flowchart TD\n    accTitle: Order check\n    accDescr: Flowchart: Order received → Check the order;"), "{t}");
        let t = render_mermaid(&model(EXAMPLE_STATE), false);
        assert!(t.contains("stateDiagram-v2\n    accTitle: Ticket states\n    accDescr: State diagram: (start) → Open;"), "{t}");
    }

    #[test]
    fn a_label_cannot_break_the_block() {
        assert_eq!(mm_acc("a\nb <i> & #12; #x"), "a b ＜i＞ ＆ #12 ; #x");
        assert_eq!(mm_text("a\nb `c` #1;"), "a b #96;c#96; #35;1#59;");
        assert_eq!(mm_md_text("1. Check"), "1#46; Check");
        assert_eq!(mm_md_text("- Check"), "#45; Check");
        assert_eq!(mm_md_text("1.5 kg - net"), "1.5 kg - net");
        assert_eq!(mm_state_text("go: now"), "go#58; now");
    }

    #[test]
    fn typed_store_only_on_request() {
        let m = model(r#"{"type":"sequence","nodes":[{"id":"a","label":"App"},{"id":"db","label":"Orders: DB","shape":"store"}],"edges":[{"from":"a","to":"db"}]}"#);
        assert!(render_mermaid(&m, false).contains("    participant db as Orders: DB\n"));
        assert!(render_mermaid(&m, true).contains("    participant db@{ \"type\" : \"database\" } as Orders: DB\n"));
        assert!(render_mermaid(&m, true).contains("    participant a as App\n"));
    }

    #[test]
    fn a_store_has_a_lid() {
        // the outline starts with an arc that curves up; the arc drawn over it curves down
        let svg = render_svg(&model(EXAMPLE_FLOW));
        let arcs: Vec<&str> = svg.split(",8 0 0,").skip(1).map(|p| p.get(..1).unwrap_or("")).collect();
        assert_eq!(arcs, ["1", "1", "0"]);
    }

    #[test]
    fn japanese_fonts_as_in_the_report_tokens() {
        let ja: Value = pyjson::loads(include_str!("../data/report-tokens.json")).expect("tokens");
        let list = |k: &str| ja.get("font").and_then(|f| f.get(k)).and_then(Value::as_str).unwrap_or("").replace('"', "");
        let bare = |k: &str| list(k).trim_end_matches(", sans-serif").to_owned();
        assert!(fonts("ja").starts_with(&bare("ja")));
        // the reports put Liberation Sans first for the digits in a PDF; the boxes of a drawing are measured for Segoe UI
        let latin = bare("latin").replace("Liberation Sans, ", "");
        assert_eq!(fonts("en"), format!("{latin}, {}", list("ja")));
        assert_eq!(fonts("vi"), fonts("en"));
        // the draw.io file names one font: one that Windows has
        assert!(render_drawio(&model(EXAMPLE_FLOW)).contains("fontFamily=Segoe UI;"));
    }
}
