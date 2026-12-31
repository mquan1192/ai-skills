//! Pie and donut. Every slice is named beside it (label, value, share), so the colour never has to be
//! matched with a legend. Slices follow the order of the file, clockwise from the top.

use super::number::{localize, marks, percent};
use super::{Frame, InputError, Loaded, Paint, Params, Tokens, note_text, wrap_mm, xml_escape};
use std::f64::consts::TAU;

/// One label block beside the pie.
struct Tag {
    lines: Vec<String>,
    /// Where the leader line leaves the slice (angle, clockwise from the top).
    angle: f64,
    y: f64,
    h: f64,
}

/// A text block that may move up or down: top edge and height.
pub(super) trait Block {
    fn y(&self) -> f64;
    fn h(&self) -> f64;
    fn move_to(&mut self, y: f64);
}

impl Block for Tag {
    fn y(&self) -> f64 {
        self.y
    }
    fn h(&self) -> f64 {
        self.h
    }
    fn move_to(&mut self, y: f64) {
        self.y = y;
    }
}

pub(super) fn build(p: &Params, d: &Loaded, tokens: &Tokens, paint: &Paint) -> Result<String, InputError> {
    let f = Frame::new(p, tokens, &note_text(p, d, false))?;
    let (size, lh) = (f.size, f.size * 1.25);
    let m = marks(&p.lang);
    let values: Vec<Option<f64>> = d.series.first().cloned().unwrap_or_default();
    let texts = d.texts.first().cloned().unwrap_or_default();
    let total: f64 = values.iter().flatten().sum();
    if total <= 0.0 {
        return Err("a pie needs a total above 0".into());
    }
    let (top, bottom) = (f.top + size * 0.6, f.height - f.note_h - size * 0.8);
    let area = bottom - top;
    let (cx, cy) = (f.width / 2.0, top + area / 2.0);
    let r = (area / 2.0 - size * 0.4).min(f.width * 0.25);
    if r < 10.0 {
        return Err("the chart is too small for its labels: use a larger --size".into());
    }
    let text_x = r + size * 2.4;
    let col_w = f.width / 2.0 - text_x;

    let label = |k: usize| d.labels.get(k).map_or("", String::as_str);
    let raw = |k: usize| texts.get(k).map_or("", String::as_str);
    let mut slices = String::new();
    let mut desc: Vec<String> = Vec::new();
    let mut tags: [Vec<Tag>; 2] = [Vec::new(), Vec::new()]; // right, left
    let drawn: Vec<(usize, f64)> = values.iter().enumerate().filter_map(|(k, v)| v.map(|v| (k, v))).collect();
    let shares: Vec<(f64, f64)> = drawn
        .iter()
        .map(|(k, v)| (v / total, (wrap_mm(label(*k), size, col_w).len() + 1) as f64 * lh))
        .collect();
    let mut from = first_angle(&shares, r, top - cy, bottom - cy, size * 0.5);
    for (pos, (k, v)) in drawn.iter().copied().enumerate() {
        let share = v / total;
        let to = from + share;
        let mut c = pos % f.palette.len();
        if c == 0 && pos > 0 && pos + 1 == drawn.len() {
            c = 1; // the last slice touches the first one
        }
        let fill = if paint.highlights() { paint.fill(0, k) } else { f.palette.get(c).map_or("", String::as_str) };
        let shown = format!("{} · {}", localize(raw(k), m), percent(share, m));
        let tip = format!("<title>{}: {}</title>", xml_escape(label(k)), xml_escape(&shown));
        let inner = if p.donut { r * 0.58 } else { 0.0 };
        if share >= 1.0 - 1e-12 {
            let (mid, w) = if p.donut { ((r + inner) / 2.0, r - inner) } else { (r / 2.0, r) };
            slices.push_str(&format!(
                "<circle cx=\"{cx:.2}\" cy=\"{cy:.2}\" r=\"{mid:.2}\" fill=\"none\" stroke=\"{fill}\" stroke-width=\"{w:.2}\">{tip}</circle>\n"
            ));
        } else if share > 0.0 {
            let at = |radius: f64, turn: f64| (cx + radius * (turn * TAU).sin(), cy - radius * (turn * TAU).cos());
            let (a, b) = (at(r, from), at(r, to));
            let large = i32::from(share > 0.5);
            let back = if p.donut {
                let (ib, ia) = (at(inner, to), at(inner, from));
                format!("L{:.2},{:.2} A{inner:.2},{inner:.2} 0 {large},0 {:.2},{:.2}", ib.0, ib.1, ia.0, ia.1)
            } else {
                format!("L{cx:.2},{cy:.2}")
            };
            slices.push_str(&format!(
                "<path d=\"M{:.2},{:.2} A{r:.2},{r:.2} 0 {large},1 {:.2},{:.2} {back} z\" fill=\"{fill}\" stroke=\"{}\" stroke-width=\"0.5\">{tip}</path>\n",
                a.0, a.1, b.0, b.1, f.paper
            ));
        }
        desc.push(format!("{} {} ({})", label(k), raw(k), percent(share, m)));
        let angle = (from + share / 2.0) * TAU;
        let mut lines = wrap_mm(label(k), size, col_w);
        lines.push(shown);
        let h = lines.len() as f64 * lh;
        let side = usize::from(angle.sin() < 0.0);
        if let Some(t) = tags.get_mut(side) {
            t.push(Tag { lines, angle, y: cy - r * angle.cos() - h / 2.0, h });
        }
        from = to;
    }
    let mut labels = String::new();
    for (side, list) in tags.iter_mut().enumerate() {
        if !spread(list, top, bottom, size * 0.5) {
            return Err("too many slices or too long names for the labels: use --type bar, or a larger --size".into());
        }
        let (dir, anchor) = if side == 0 { (1.0, "start") } else { (-1.0, "end") };
        for t in list.iter() {
            let (s, c) = (t.angle.sin(), t.angle.cos());
            let mid = t.y + t.h / 2.0;
            // from the rim out along the slice, then straight to the text
            let bend = r + size * 0.8;
            labels.push_str(&format!(
                "<polyline fill=\"none\" stroke=\"{}\" stroke-width=\"0.25\" points=\"{:.2},{:.2} {:.2},{:.2} {:.2},{mid:.2}\"/>\n",
                f.muted,
                cx + r * s,
                cy - r * c,
                cx + bend * s,
                cy - bend * c,
                cx + dir * (text_x - size * 0.4),
            ));
            let last = t.lines.len().saturating_sub(1);
            for (i, line) in t.lines.iter().enumerate() {
                let weight = if i == last { "" } else { " font-weight=\"600\"" };
                labels.push_str(&format!(
                    "<text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"{anchor}\"{weight} fill=\"{}\">{}</text>\n",
                    cx + dir * text_x,
                    t.y + lh * i as f64 + size * 0.95,
                    f.ink,
                    xml_escape(line)
                ));
            }
        }
    }
    if p.donut {
        let places = texts.iter().filter_map(|t| t.split_once(['.', ','])).map(|(_, f)| f.len()).max().unwrap_or(0);
        let word = match p.lang.as_str() {
            "vi" => "Tổng",
            "ja" => "合計",
            _ => "Total",
        };
        let sum = localize(&format!("{total:.places$}"), m);
        labels.push_str(&format!(
            "<text x=\"{cx:.2}\" y=\"{:.2}\" text-anchor=\"middle\" fill=\"{}\">{word}</text>\n<text x=\"{cx:.2}\" y=\"{:.2}\" text-anchor=\"middle\" font-weight=\"600\" fill=\"{}\">{}</text>\n",
            cy - size * 0.3,
            f.muted,
            cy + size * 1.05,
            f.ink,
            xml_escape(&sum)
        ));
    }
    let name = d.ys.first().map_or("", String::as_str);
    Ok(f.finish(&format!("{name}: {}", desc.join(", ")), &format!("{slices}{labels}")))
}

/// Move label blocks apart, top to bottom, inside `top..bottom`; `false` = they do not fit.
pub(super) fn spread<T: Block>(tags: &mut [T], top: f64, bottom: f64, gap: f64) -> bool {
    let need: f64 = tags.iter().map(Block::h).sum::<f64>() + gap * tags.len().saturating_sub(1) as f64;
    if need > bottom - top {
        return false;
    }
    tags.sort_by(|a, b| (a.y() + a.h() / 2.0).total_cmp(&(b.y() + b.h() / 2.0)));
    let mut free = top;
    for t in tags.iter_mut() {
        t.move_to(t.y().max(free));
        free = t.y() + t.h() + gap;
    }
    let mut limit = bottom;
    for t in tags.iter_mut().rev() {
        t.move_to(t.y().min(limit - t.h()));
        limit = t.y() - gap;
    }
    true
}

/// Where the first slice begins, as a part of a turn. The top (0) when the labels then stand near their slices. A
/// row of thin slices near the top or the foot would push its labels far away, so the pie turns until they sit at
/// the side. `shares` = part of the whole and label height of each slice; `top`, `bottom` from the centre.
fn first_angle(shares: &[(f64, f64)], r: f64, top: f64, bottom: f64, gap: f64) -> f64 {
    let push = |turn: f64| {
        let mut sides: [Vec<Tag>; 2] = [Vec::new(), Vec::new()];
        let mut from = turn;
        for (share, h) in shares {
            let angle = (from + share / 2.0) * TAU;
            from += share;
            if let Some(side) = sides.get_mut(usize::from(angle.sin() < 0.0)) {
                side.push(Tag { lines: Vec::new(), angle, y: -r * angle.cos() - h / 2.0, h: *h });
            }
        }
        let mut sum = 0.0;
        for side in &mut sides {
            if !spread(side, top, bottom, gap) {
                return f64::INFINITY;
            }
            sum += side.iter().map(|t| (t.y + t.h / 2.0 + r * t.angle.cos()).abs()).sum::<f64>();
        }
        sum
    };
    let still = push(0.0);
    if still <= r * 0.5 {
        return 0.0;
    }
    let mut best = (still, 0.0);
    for step in 1..72 {
        let turn = f64::from(step) / 72.0;
        let p = push(turn);
        // a clear gain only, so that small differences do not turn the pie
        if p < best.0 * 0.95 {
            best = (p, turn);
        }
    }
    best.1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thin_slices_turn_to_the_side() {
        // two even halves stay at the top
        assert_eq!(first_angle(&[(0.5, 8.0), (0.5, 8.0)], 30.0, -32.0, 32.0, 1.5), 0.0);
        // four thin slices at the end, all near the top: the pie turns
        let thin = [(0.53, 8.0), (0.43, 8.0), (0.01, 8.0), (0.01, 8.0), (0.01, 8.0), (0.01, 8.0)];
        assert!(first_angle(&thin, 30.0, -32.0, 32.0, 1.5) > 0.0);
    }
}
