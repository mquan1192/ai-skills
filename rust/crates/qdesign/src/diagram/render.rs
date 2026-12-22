//! Writers of `diagram.rs`: static SVG, draw.io and Mermaid. Port of the matching functions of diagram.py (RS-14).

use super::layout::group_boxes;
use super::*;

fn node_colors(n: &Node) -> (&'static str, &'static str, &'static str) {
    let (fill, stroke) = style(&n.shape);
    match n.tone.as_deref().and_then(tone_colors) {
        Some(t) => t,
        None => (fill, stroke, INK),
    }
}

fn node_box(m: &Model, i: usize) -> B {
    let (cx, cy, w, h) = m.geo.at(i);
    (cx - w / 2.0, cy - h / 2.0, w, h)
}

// ---------------------------------------------------------------------------------------------- SVG

fn svg_text(x: f64, y: f64, lines: &[String], size: f64, anchor: &str, weight: Option<&str>, fill: &str) -> Vec<String> {
    let mut out = Vec::new();
    for (k, l) in lines.iter().enumerate() {
        let mut attrs = format!(
            "x=\"{:.1}\" y=\"{:.1}\" font-size=\"{:.0}\" text-anchor=\"{anchor}\" fill=\"{fill}\"",
            x,
            y + k as f64 * size * LH,
            size
        );
        if let Some(w) = weight {
            attrs.push_str(&format!(" font-weight=\"{w}\""));
        }
        out.push(format!("<text {attrs}>{}</text>", esc(l)));
    }
    out
}

fn node_svg(n: &Node, geo: B) -> Vec<String> {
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
        "decision" | "choice" => out.push(format!(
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
                "<path d=\"M{x:.1},{:.1} a{:.1},8 0 0,0 {w:.1},0 v{:.1} a{:.1},8 0 0,1 {:.1},0 z\" {a}/>",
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
    let total = n.lines.len() as f64 * FONT * LH + if items.is_empty() { 0.0 } else { 8.0 + items.len() as f64 * FONT_ITEM * LH };
    let top = cy - total / 2.0 + if s == "store" { 8.0 } else { 0.0 };
    out.extend(svg_text(cx, top + FONT * 1.05, &n.lines, FONT, "middle", if items.is_empty() { None } else { Some("600") }, ink));
    if !items.is_empty() {
        let iy = top + n.lines.len() as f64 * FONT * LH + 8.0;
        out.push(format!(
            "<line x1=\"{:.1}\" y1=\"{:.1}\" x2=\"{:.1}\" y2=\"{:.1}\" stroke=\"{stroke}\" stroke-width=\"0.8\"/>",
            x + 10.0,
            iy - 4.0,
            x + w - 10.0,
            iy - 4.0
        ));
        out.extend(svg_text(x + PAD_X, iy + FONT_ITEM * 1.05, &items, FONT_ITEM, "start", None, ink));
    }
    out
}

pub(super) fn render_svg(m: &Model) -> String {
    let (w, h) = (m.w, m.h);
    let desc = format!("{} diagram: {} nodes, {} edges", m.ty, m.nodes.len(), m.edges.len());
    let mut out: Vec<String> = vec![
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>".to_owned(),
        format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\" role=\"img\" aria-labelledby=\"dt dd\" font-family=\"{}\" xml:lang=\"{}\">",
            fonts(&m.lang),
            m.lang
        ),
        format!("<title id=\"dt\">{}</title>", esc(if m.title.is_empty() { &desc } else { &m.title })),
        format!("<desc id=\"dd\">{}</desc>", esc(&desc)),
        format!(
            "<defs><marker id=\"ah\" viewBox=\"0 0 10 10\" refX=\"9.5\" refY=\"5\" markerWidth=\"9\" markerHeight=\"9\" orient=\"auto\"><path d=\"M0,0 L10,5 L0,10 z\" fill=\"{LINE}\"/></marker>"
        ),
        format!(
            "<marker id=\"ao\" viewBox=\"0 0 10 10\" refX=\"9.5\" refY=\"5\" markerWidth=\"9\" markerHeight=\"9\" orient=\"auto\"><path d=\"M0,0 L10,5 L0,10\" fill=\"none\" stroke=\"{LINE}\" stroke-width=\"1.5\"/></marker></defs>"
        ),
        "<rect width=\"100%\" height=\"100%\" fill=\"#FFFFFF\"/>".to_owned(),
    ];
    if !m.title.is_empty() {
        out.extend(svg_text(MARGIN, MARGIN + FONT_TITLE, std::slice::from_ref(&m.title), FONT_TITLE, "start", Some("600"), INK));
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
        let marker = if e.kind == "reply" { "ao" } else { "ah" };
        let pts: Vec<String> = e.points.iter().map(|(x, y)| format!("{x:.1},{y:.1}")).collect();
        out.push(format!(
            "<polyline points=\"{}\" fill=\"none\" stroke=\"{LINE}\" stroke-width=\"1.6\" stroke-linejoin=\"round\"{dash} marker-end=\"url(#{marker})\"/>",
            pts.join(" ")
        ));
    }
    for (i, n) in m.nodes.iter().enumerate() {
        out.extend(node_svg(n, m.geo.at(i)));
    }
    for e in &m.edges {
        if let Some((x, y, bw, bh)) = e.label_box.filter(|_| !e.lines.is_empty()) {
            out.push(format!(
                "<rect x=\"{x:.1}\" y=\"{y:.1}\" width=\"{bw:.1}\" height=\"{bh:.1}\" fill=\"#FFFFFF\" fill-opacity=\"0.92\"/>"
            ));
            out.extend(svg_text(x + bw / 2.0, y + 2.0 + FONT_EDGE, &e.lines, FONT_EDGE, "middle", None, INK));
        }
    }
    if !m.note.is_empty() {
        out.extend(svg_text(MARGIN, h as f64 - MARGIN, std::slice::from_ref(&m.note), FONT_EDGE, "start", None, MUTED));
    }
    out.push("</svg>".to_owned());
    out.join("\n") + "\n"
}

// ---------------------------------------------------------------------------------------------- draw.io

fn drawio_shape(shape: &str) -> &'static str {
    match shape {
        "state" => "rounded=1;arcSize=20;",
        "start" | "end" => "rounded=1;arcSize=50;",
        "decision" | "choice" => "rhombus;",
        "io" => "shape=parallelogram;perimeter=parallelogramPerimeter;size=0.1;",
        "store" => "shape=cylinder3;boundedLbl=1;size=8;",
        "external" => "rounded=1;arcSize=8;dashed=1;",
        "initial" => "ellipse;",
        "final" => "ellipse;shape=doubleEllipse;",
        _ => "rounded=1;arcSize=12;",
    }
}

fn drawio_label(n: &Node) -> String {
    if n.items.is_empty() {
        return esc(&n.label);
    }
    let inner = format!(
        "<b>{}</b><hr><div style=\"text-align:left\">{}</div>",
        esc(&n.label),
        n.items.iter().map(|i| format!("\u{2022} {}", esc(i))).collect::<Vec<_>>().join("<br>")
    );
    esc(&inner)
}

fn geom(x: f64, y: f64, w: f64, h: f64) -> String {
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
            geom(MARGIN, MARGIN, 200.0_f64.max(text_w(&m.title, FONT_TITLE) + 20.0), 28.0)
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
                FONT_EDGE,
                geom(x, y, w, h)
            ));
            continue;
        }
        let reply = e.kind == "reply";
        let mut st = format!(
            "edgeStyle=orthogonalEdgeStyle;rounded=0;html=1;strokeColor={LINE};strokeWidth=1.6;fontFamily={font};fontSize={:.0};labelBackgroundColor=#FFFFFF;endArrow={};endFill={};{}",
            FONT_EDGE,
            if reply { "open" } else { "block" },
            i32::from(!reply),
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
            FONT_EDGE,
            geom(MARGIN, m.h as f64 - MARGIN - 18.0, m.w as f64 - 2.0 * MARGIN, 22.0)
        ));
    }
    let name = esc(if m.title.is_empty() { &m.ty } else { &m.title });
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<mxfile host=\"ai-skills diagram.py\" type=\"device\">\n<diagram id=\"d1\" name=\"{name}\">\n<mxGraphModel grid=\"1\" gridSize=\"10\" guides=\"1\" tooltips=\"1\" connect=\"1\" arrows=\"1\" fold=\"1\" page=\"1\" pageScale=\"1\" pageWidth=\"{}\" pageHeight=\"{}\" math=\"0\" shadow=\"0\">\n<root>\n{}\n</root>\n</mxGraphModel>\n</diagram>\n</mxfile>\n",
        m.w,
        m.h,
        cells.join("\n")
    )
}

// ---------------------------------------------------------------------------------------------- Mermaid

/// One pass: an entity made here is never escaped again.
fn mm_text(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        match c {
            '&' => out.push_str("#amp;"),
            '"' => out.push_str("#quot;"),
            ';' => out.push_str("#59;"),
            '<' => out.push_str("#lt;"),
            '>' => out.push_str("#gt;"),
            '#' => out.push_str("#35;"),
            other => out.push(other),
        }
    }
    out
}

fn mm_node_label(n: &Node) -> String {
    let mut t = mm_text(&n.label);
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

fn render_mermaid_text(m: &Model) -> String {
    let mut out: Vec<String> = Vec::new();
    if !m.title.is_empty() {
        out.extend(["---".to_owned(), format!("title: \"{}\"", m.title.replace('"', "'")), "---".to_owned()]);
    }
    match m.ty.as_str() {
        "flow" | "block" => {
            out.push(format!("flowchart {}", if m.direction == "TB" { "TD" } else { "LR" }));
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
                let lab = if e.label.is_empty() { String::new() } else { format!("|\"{}\"|", mm_text(&e.label)) };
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
            for n in &m.nodes {
                if n.shape == "state" {
                    out.push(format!("    state \"{}\" as {}", mm_text(&n.label), n.id));
                    out.extend(n.items.iter().map(|i| format!("    {} : \u{2022} {}", n.id, mm_text(i))));
                } else if n.shape == "choice" {
                    out.push(format!("    state {} <<choice>>", n.id));
                }
            }
            out.extend(mm_tones(m));
            let shape_of = |i: usize| m.nodes.get(i).map_or("", |n| n.shape.as_str());
            for e in &m.edges {
                let a = if shape_of(e.from) == "initial" { "[*]" } else { m.id(e.from) };
                let b = if shape_of(e.to) == "final" { "[*]" } else { m.id(e.to) };
                let lab = if e.label.is_empty() { String::new() } else { format!(" : {}", mm_text(&e.label)) };
                out.push(format!("    {a} --> {b}{lab}"));
            }
        }
        _ => {
            out.push("sequenceDiagram".to_owned());
            for n in &m.nodes {
                out.push(format!("    participant {} as {}", n.id, mm_text(&n.label)));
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

pub(super) fn render_mermaid(m: &Model) -> String {
    render_mermaid_text(m)
}

pub(super) fn render_md(m: &Model, spec_name: &str) -> String {
    format!(
        "<!-- diagram made by diagram.py from {spec_name}: change the spec and build again, not this block -->\n```mermaid\n{}```\n",
        render_mermaid_text(m)
    )
}
