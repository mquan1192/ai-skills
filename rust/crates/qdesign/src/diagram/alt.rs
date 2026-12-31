//! The diagram in words: `<title>` / `<desc>` of the SVG, `accTitle` / `accDescr` of Mermaid. Written in the
//! language of the diagram, for a reader who does not see the drawing.

use super::er::Card;
use super::*;

/// The fixed words of one language.
struct Words {
    flow: &'static str,
    block: &'static str,
    state: &'static str,
    sequence: &'static str,
    er: &'static str,
    initial: &'static str,
    fin: &'static str,
    choice: &'static str,
    reply: &'static str,
    note_over: &'static str,
    unlinked: &'static str,
    groups: &'static str,
    details: &'static str,
    dashed_er: &'static str,
    /// exactly one, zero or one, one or more, zero or more
    cards: [&'static str; 4],
}

const EN: Words = Words {
    flow: "Flowchart",
    block: "Block diagram",
    state: "State diagram",
    sequence: "Sequence diagram",
    er: "Entity-relationship diagram",
    initial: "start",
    fin: "end",
    choice: "choice",
    reply: "reply",
    note_over: "note on",
    unlinked: "No connection",
    groups: "Groups",
    details: "Details",
    dashed_er: "non-identifying",
    cards: ["exactly one", "zero or one", "one or more", "zero or more"],
};

const VI: Words = Words {
    flow: "Lưu đồ",
    block: "Sơ đồ khối",
    state: "Sơ đồ trạng thái",
    sequence: "Sơ đồ tuần tự",
    er: "Sơ đồ thực thể - quan hệ",
    initial: "bắt đầu",
    fin: "kết thúc",
    choice: "rẽ nhánh",
    reply: "trả lời",
    note_over: "ghi chú tại",
    unlinked: "Không có liên kết",
    groups: "Nhóm",
    details: "Chi tiết",
    dashed_er: "không định danh",
    cards: ["đúng một", "không hoặc một", "một hoặc nhiều", "không hoặc nhiều"],
};

const JA: Words = Words {
    flow: "フローチャート",
    block: "ブロック図",
    state: "状態遷移図",
    sequence: "シーケンス図",
    er: "ER図",
    initial: "開始",
    fin: "終了",
    choice: "分岐",
    reply: "応答",
    note_over: "注記",
    unlinked: "接続なし",
    groups: "グループ",
    details: "詳細",
    dashed_er: "非依存",
    cards: ["必ず1", "0または1", "1以上", "0以上"],
};

fn words(m: &Model) -> &'static Words {
    match m.lang.as_str() {
        "vi" => &VI,
        "ja" => &JA,
        _ => &EN,
    }
}

fn type_name(m: &Model) -> &'static str {
    let w = words(m);
    match m.ty.as_str() {
        "flow" => w.flow,
        "block" => w.block,
        "state" => w.state,
        "sequence" => w.sequence,
        _ => w.er,
    }
}

/// One line: line breaks and runs of spaces become one space.
pub(super) fn one_line(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// What each node is called. Dots and diamonds without text get a word in brackets; a name used twice gets a number.
fn names(m: &Model) -> Vec<String> {
    let w = words(m);
    let base: Vec<String> = m
        .nodes
        .iter()
        .map(|n| match n.shape.as_str() {
            "initial" => format!("({})", w.initial),
            "final" => format!("({})", w.fin),
            "choice" => format!("({})", w.choice),
            _ => one_line(&n.label),
        })
        .collect();
    let count = |s: &String| base.iter().filter(|b| *b == s).count();
    base.iter()
        .enumerate()
        .map(|(i, b)| {
            if count(b) < 2 {
                return b.clone();
            }
            let k = base.iter().take(i + 1).filter(|x| *x == b).count();
            match b.strip_suffix(')').filter(|_| b.starts_with('(')) {
                Some(open) => format!("{open} {k})"),
                None => format!("{b} [{k}]"),
            }
        })
        .collect()
}

/// The given title, or the type and the first names: "Flowchart: Order received, Check the order, …".
pub(super) fn title(m: &Model) -> String {
    if !m.title.trim().is_empty() {
        return one_line(&m.title);
    }
    let all: Vec<String> = m.nodes.iter().map(|n| one_line(&n.label)).filter(|l| !l.is_empty()).collect();
    let more = if all.len() > 3 { ", …" } else { "" };
    let first = all.into_iter().take(3).collect::<Vec<_>>().join(", ");
    if first.is_empty() { type_name(m).to_owned() } else { format!("{}: {first}{more}", type_name(m)) }
}

fn paren(parts: &[&str]) -> String {
    let set: Vec<&str> = parts.iter().copied().filter(|p| !p.is_empty()).collect();
    if set.is_empty() { String::new() } else { format!(" ({})", set.join(", ")) }
}

/// Every edge in words, then the nodes no edge touches and the groups. `details` adds the roles, items and fields: they are in
/// the drawing, but too long for one line of Mermaid source.
pub(super) fn describe(m: &Model, details: bool) -> String {
    let w = words(m);
    let names = names(m);
    let name = |i: usize| names.get(i).map_or("", String::as_str);
    let mut parts: Vec<String> = Vec::new();
    for (k, e) in m.edges.iter().enumerate() {
        let (a, b, label) = (name(e.from), name(e.to), one_line(&e.label));
        parts.push(match (m.ty.as_str(), e.card) {
            // a sequence is read in time order, so the lines are numbered
            ("sequence", _) if e.kind == "note" => {
                let over = if e.from == e.to { a.to_owned() } else { format!("{a}, {b}") };
                format!("{}. ({} {over}) {label}", k + 1, w.note_over)
            }
            ("sequence", _) => {
                let reply = if e.kind == "reply" { paren(&[w.reply]) } else { String::new() };
                let label = if label.is_empty() { label } else { format!(": {label}") };
                format!("{}. {a} → {b}{reply}{label}", k + 1)
            }
            (_, Some((ca, cb))) => {
                let word = |c: Card| w.cards.get(c as usize).copied().unwrap_or("");
                let dashed = if e.style == "dashed" { w.dashed_er } else { "" };
                format!("{a} ({}) → {b} ({}){}", word(ca), word(cb), paren_text(&label, dashed))
            }
            _ => format!("{a} → {b}{}", paren(&[&label])),
        });
    }
    let mut out = format!("{}: {}.", type_name(m), parts.join("; "));
    if parts.is_empty() {
        out = format!("{}.", type_name(m));
    }
    let alone: Vec<&str> =
        (0..m.nodes.len()).filter(|i| !m.edges.iter().any(|e| e.from == *i || e.to == *i)).map(name).collect();
    if !alone.is_empty() {
        out.push_str(&format!(" {}: {}.", w.unlinked, alone.join(", ")));
    }
    let groups: Vec<String> = m
        .groups
        .iter()
        .map(|g| {
            let inside: Vec<&str> =
                m.nodes.iter().enumerate().filter(|(_, n)| n.group.as_deref() == Some(g.id.as_str())).map(|(i, _)| name(i)).collect();
            format!("{} = {}", one_line(&g.label), inside.join(", "))
        })
        .collect();
    if !groups.is_empty() {
        out.push_str(&format!(" {}: {}.", w.groups, groups.join("; ")));
    }
    if details {
        let rows: Vec<String> = m
            .nodes
            .iter()
            .enumerate()
            .filter_map(|(i, n)| {
                let mut lines: Vec<String> = n.role.iter().chain(&n.items).map(|x| one_line(x)).collect();
                lines.extend(n.fields.iter().map(er::field_words));
                (!lines.is_empty()).then(|| format!("{} = {}", name(i), lines.join(", ")))
            })
            .collect();
        if !rows.is_empty() {
            out.push_str(&format!(" {}: {}.", w.details, rows.join("; ")));
        }
    }
    out
}

fn paren_text(label: &str, extra: &str) -> String {
    let extra = paren(&[extra]);
    if label.is_empty() { extra } else { format!(": {label}{extra}") }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model(src: &str) -> Model {
        let (m, p, _) = build(&pyjson::loads(src).expect("json"));
        m.unwrap_or_else(|| panic!("{:?}", p.iter().map(Problem::line).collect::<Vec<_>>()))
    }

    #[test]
    fn flow_lists_every_edge_and_the_lonely_node() {
        let m = model(
            r#"{"type":"flow","nodes":[{"id":"a","label":"Check the order"},{"id":"b","label":"All valid?","shape":"decision"},
            {"id":"c","label":"Save","items":["one row"]},{"id":"d","label":"Archive"}],
            "edges":[{"from":"a","to":"b"},{"from":"b","to":"c","label":"yes"}]}"#,
        );
        assert_eq!(describe(&m, false), "Flowchart: Check the order → All valid?; All valid? → Save (yes). No connection: Archive.");
        assert!(describe(&m, true).ends_with(" Details: Save = one row."));
        assert_eq!(title(&m), "Flowchart: Check the order, All valid?, Save, …");
    }

    #[test]
    fn nodes_without_text_have_a_word_in_the_language() {
        let src = |lang: &str| {
            format!(
                r#"{{"type":"state","lang":"{lang}","nodes":[{{"id":"i","shape":"initial"}},{{"id":"c","shape":"choice"}},
                {{"id":"d","shape":"choice"}},{{"id":"f","shape":"final"}}],
                "edges":[{{"from":"i","to":"c"}},{{"from":"c","to":"d"}},{{"from":"d","to":"f"}}]}}"#
            )
        };
        assert_eq!(describe(&model(&src("en")), false), "State diagram: (start) → (choice 1); (choice 1) → (choice 2); (choice 2) → (end).");
        assert!(describe(&model(&src("vi")), false).contains("(bắt đầu) → (rẽ nhánh 1)"));
        assert!(describe(&model(&src("ja")), false).contains("(分岐 2) → (終了)"));
    }

    #[test]
    fn sequence_keeps_time_order_replies_and_notes() {
        let m = model(
            r#"{"type":"sequence","title":"Login","nodes":[{"id":"u","label":"User"},{"id":"a","label":"App"}],
            "edges":[{"from":"u","to":"a","label":"log in"},{"from":"a","to":"u","label":"token","kind":"reply"},
            {"from":"u","to":"a","label":"30 minutes","kind":"note"},{"from":"a"}]}"#,
        );
        assert_eq!(
            describe(&m, false),
            "Sequence diagram: 1. User → App: log in; 2. App → User (reply): token; 3. (note on User, App) 30 minutes; 4. App → App."
        );
        assert_eq!(title(&m), "Login");
    }

    #[test]
    fn same_label_twice_is_numbered_and_groups_are_named() {
        let m = model(
            r#"{"type":"block","groups":[{"id":"g","label":"Server"}],"nodes":[{"id":"a","label":"API","group":"g"},{"id":"b","label":"API","group":"g"}],
            "edges":[{"from":"a","to":"b"}]}"#,
        );
        assert_eq!(describe(&m, false), "Block diagram: API [1] → API [2]. Groups: Server = API [1], API [2].");
    }
}
