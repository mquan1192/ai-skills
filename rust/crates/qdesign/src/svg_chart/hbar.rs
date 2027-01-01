//! Bars that run to the right, one row per category in the order of the file: the form for long names.

use super::number::{Marks, localize};
use super::{Frame, InputError, Loaded, Paint, Params, fmt, legend, nice_ticks, words, wrap::wrap_name, xml_escape};
use crate::diagram::text_w;

/// Taller than this does not fit the text area of an A4 page together with a caption.
const MAX_HEIGHT_MM: f64 = 240.0;

pub(super) fn build(p: &Params, d: &Loaded, mut f: Frame, paint: &Paint, m: Marks, desc: &str) -> Result<(String, f64), InputError> {
    let (size, lh, n, nys) = (f.size, f.size * 1.25, d.labels.len(), d.ys.len());
    let stacked = p.ty == "stacked";
    let val = |k: usize, i: usize| d.series.get(k).and_then(|s| s.get(i)).copied().flatten().unwrap_or(0.0);
    let shown = |k: usize, i: usize| localize(d.texts.get(k).and_then(|t| t.get(i)).map_or("", String::as_str), m);
    let widest = |it: &mut dyn Iterator<Item = String>| it.map(|s| text_w(&s, size)).fold(0.0, f64::max);
    // names on one line each if half of the width is enough for that
    let longest = d.labels.iter().map(|l| text_w(l, size)).fold(0.0, f64::max);
    let share = if longest <= f.width * 0.5 { 0.5 } else { 0.45 };
    let names: Vec<Vec<String>> = d.labels.iter().map(|l| wrap_name(l, size, f.width * share)).collect();
    let left = widest(&mut names.iter().flatten().cloned()) + size;
    let sum = |i: usize| (0..nys).map(|k| val(k, i)).sum::<f64>();
    let top_value = |i: usize| if stacked { sum(i) } else { (0..nys).map(|k| val(k, i)).fold(0.0, f64::max) };
    let hi = (0..n).map(top_value).fold(0.0, f64::max);
    // a chart whose bars all carry their value needs no scale
    let scale = stacked || nys > 1;
    // room for the value beside the longest bar, or for half of the last number of the scale
    let last_mark = if scale { widest(&mut nice_ticks(0.0, hi, 5.0).iter().map(|v| fmt(*v, m))) / 2.0 } else { 0.0 };
    let beside = if scale { 0.0 } else { widest(&mut (0..n).map(|i| shown(0, i))) };
    let right = beside.max(last_mark) + size;
    let plot_w = f.width - left - right;
    if plot_w < 20.0 {
        return Err("the chart is too small for its labels: raise --width-mm".into());
    }
    // fewer marks when their numbers would touch
    let ticks = [5.0, 4.0, 3.0, 2.0, 1.0]
        .into_iter()
        .map(|c| nice_ticks(0.0, hi, c))
        .find(|t| widest(&mut t.iter().map(|v| fmt(*v, m))) + size * 0.8 <= plot_w / (t.len().max(2) - 1) as f64)
        .unwrap_or_else(|| nice_ticks(0.0, hi, 1.0));
    let vmax = if scale || hi <= 0.0 { ticks.last().copied().unwrap_or(1.0) } else { hi };
    let (keys, keys_h) = legend(&f, &d.ys, paint, f.title_h);
    let top = f.title_h + keys_h + if p.unit.is_empty() { size * 0.6 } else { size * 2.0 };
    f.unit_y = top - size * 0.9;
    let bar_h = if stacked || nys == 1 { size * 1.3 } else { nys as f64 * size * 0.9 };
    let mut rows: Vec<f64> = names.iter().map(|l| (l.len() as f64 * lh).max(bar_h) + size * 0.7).collect();
    let bottom = size * if scale { 2.9 } else { 1.5 } + f.note_h;
    let need = rows.iter().sum::<f64>();
    let spare = f.height - top - bottom - need;
    if spare < 0.0 {
        f.height = top + need + bottom;
        if f.height > MAX_HEIGHT_MM {
            return Err(format!(
                "{n} rows need {:.0} mm of height and a page holds {MAX_HEIGHT_MM:.0} mm: keep the rows that matter in a copy of the file, or split it",
                f.height
            ));
        }
    } else {
        // rows of one height when the highest fits, else the room is shared out
        let (even, high) = ((need + spare) / n as f64, rows.iter().copied().fold(0.0, f64::max));
        rows.iter_mut().for_each(|h| *h = if high <= even { even } else { *h + spare / n as f64 });
    }
    let plot_h: f64 = rows.iter().sum();
    // bars fill the room of a chart with few rows, up to twice their height; all are as thick as the lowest row allows
    let low = rows.iter().copied().fold(f64::INFINITY, f64::min);
    let group = bar_h.max((low * 0.62).min(bar_h * 2.0));
    let x_of = |v: f64| left + v / vmax * plot_w;
    let mut o = keys;
    for t in &ticks {
        let x = x_of(*t);
        let (stroke, w) = if *t == 0.0 { (&f.rule_strong, "0.3") } else { (&f.rule, "0.2") };
        o.push_str(&format!(
            "<line x1=\"{x:.2}\" x2=\"{x:.2}\" y1=\"{top:.2}\" y2=\"{:.2}\" stroke=\"{stroke}\" stroke-width=\"{w}\"/>\n",
            top + plot_h
        ));
        if !scale {
            break;
        }
        o.push_str(&format!(
            "<text x=\"{x:.2}\" y=\"{:.2}\" text-anchor=\"middle\" fill=\"{}\">{}</text>\n",
            top + plot_h + size * 1.4,
            f.muted,
            fmt(*t, m)
        ));
    }
    let mut y = top;
    for (i, (name, h)) in names.iter().zip(&rows).enumerate() {
        let mid = y + h / 2.0;
        for (l, line) in name.iter().enumerate() {
            o.push_str(&format!(
                "<text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"end\" fill=\"{}\">{}</text>\n",
                left - size * 0.5,
                mid - name.len() as f64 * lh / 2.0 + lh * l as f64 + size * 0.95,
                f.ink,
                xml_escape(line)
            ));
        }
        let missing = |k: usize| d.series.get(k).and_then(|s| s.get(i)).copied().flatten().is_none();
        let empty = (0..nys).all(missing);
        let no_data = |y: f64| {
            let text = words(&p.lang).no_data;
            format!("<text x=\"{:.2}\" y=\"{:.2}\" fill=\"{}\">{text}</text>\n", left + size * 0.4, y + size * 0.33, f.muted)
        };
        if empty {
            o.push_str(&no_data(mid));
            y += h;
            continue;
        }
        let mut from = 0.0;
        for (k, c) in d.ys.iter().enumerate() {
            let v = val(k, i);
            if missing(k) && !stacked {
                o.push_str(&no_data(mid - group / 2.0 + group / nys as f64 * (k as f64 + 0.46)));
                continue;
            }
            if stacked && v == 0.0 {
                continue;
            }
            let (by, bh, edge) = if stacked {
                (mid - group / 2.0, group, format!(" stroke=\"{}\" stroke-width=\"0.3\"", f.paper))
            } else {
                let one = group / nys as f64;
                (mid - group / 2.0 + one * k as f64, one * 0.92, String::new())
            };
            o.push_str(&format!(
                "<rect x=\"{:.2}\" y=\"{by:.2}\" width=\"{:.2}\" height=\"{bh:.2}\" fill=\"{}\"{edge}><title>{} {}: {}</title></rect>\n",
                x_of(from),
                x_of(from + v) - x_of(from),
                paint.fill(k, i),
                xml_escape(c),
                xml_escape(d.labels.get(i).map_or("", String::as_str)),
                xml_escape(&shown(k, i))
            ));
            if stacked {
                from += v;
            } else if nys == 1 {
                o.push_str(&format!(
                    "<text x=\"{:.2}\" y=\"{:.2}\" fill=\"{}\">{}</text>\n",
                    x_of(v) + size * 0.4,
                    mid + size * 0.33,
                    f.ink,
                    xml_escape(&shown(k, i))
                ));
            }
        }
        y += h;
    }
    Ok((f.finish(desc, &o), f.height))
}
