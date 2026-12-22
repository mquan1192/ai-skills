//! Gantt chart (DE-12): one row per task in the order of the file, a calendar axis that begins at the first start.
//! A bar covers its end date (start = end is one day). The dates stand beside each bar.

use super::number::{civil, day_label, days_from_civil, full_label, iso, month_label};
use super::{Frame, InputError, Params, Tokens, wrap_mm, xml_escape};
use crate::diagram::text_w;

/// One task, dates as days since 1970-01-01.
#[derive(Debug, Clone)]
pub struct Task {
    pub name: String,
    pub start: i64,
    pub end: i64,
}

/// Taller than this does not fit the text area of an A4 page together with a caption.
const MAX_HEIGHT_MM: f64 = 240.0;

/// The SVG and its height in mm (the height follows the number of rows).
pub(super) fn build(p: &Params, tasks: &[Task], tokens: &Tokens) -> Result<(String, f64), InputError> {
    let mut f = Frame::new(p, tokens, &p.source)?;
    let (size, lh) = (f.size, f.size * 1.25);
    let (Some(t0), Some(t1)) = (tasks.iter().map(|t| t.start).min(), tasks.iter().map(|t| t.end).max()) else {
        return Err("no tasks to draw".into());
    };
    let span = (t1 + 1 - t0) as f64;
    let dates = |t: &Task| {
        // over New Year the day and month alone could be read as a task of a few weeks
        let label = if civil(t.start).0 == civil(t.end).0 { day_label } else { full_label };
        if t.start == t.end {
            label(t.start, &p.lang)
        } else {
            format!("{} – {}", label(t.start, &p.lang), label(t.end, &p.lang))
        }
    };
    let widest = |it: &mut dyn Iterator<Item = String>| it.map(|s| text_w(&s, size)).fold(0.0, f64::max);
    let names: Vec<Vec<String>> = tasks.iter().map(|t| wrap_mm(&t.name, size, f.width * 0.36)).collect();
    let left = widest(&mut names.iter().flatten().cloned()) + size;
    let right = widest(&mut tasks.iter().map(dates)) + size * 1.2;
    let plot_w = f.width - left - right;
    if plot_w < 30.0 {
        return Err("the chart is too small for its labels: use a larger --size".into());
    }
    let row_h = |lines: usize| lines as f64 * lh + size * 0.8;
    let rows: f64 = names.iter().map(|n| row_h(n.len())).sum();
    let top = f.top + lh + size * 0.4;
    let height = top + rows + size * 0.9 + f.note_h;
    if height > MAX_HEIGHT_MM {
        return Err(format!(
            "{} tasks need {height:.0} mm of height and a page holds {MAX_HEIGHT_MM:.0} mm: split the plan by phase into several files",
            tasks.len()
        ));
    }
    f.height = height;
    let x_of = |day: i64| left + (day - t0) as f64 / span * plot_w;
    let mut o = String::new();
    for (day, text) in ticks(t0, t1, plot_w / span, size, &p.lang) {
        let x = x_of(day);
        o.push_str(&format!(
            "<line x1=\"{x:.2}\" x2=\"{x:.2}\" y1=\"{top:.2}\" y2=\"{:.2}\" stroke=\"{}\" stroke-width=\"0.2\"/>\n<text x=\"{x:.2}\" y=\"{:.2}\" fill=\"{}\">{}</text>\n",
            top + rows,
            f.rule,
            top - size * 0.5,
            f.muted,
            xml_escape(&text)
        ));
    }
    let bar = f.palette.first().cloned().unwrap_or_default();
    let mut y = top;
    let mut desc = Vec::new();
    for (t, name) in tasks.iter().zip(&names) {
        let h = row_h(name.len());
        o.push_str(&format!(
            "<line x1=\"0\" x2=\"{:.2}\" y1=\"{y:.2}\" y2=\"{y:.2}\" stroke=\"{}\" stroke-width=\"0.2\"/>\n",
            f.width, f.rule
        ));
        for (i, line) in name.iter().enumerate() {
            o.push_str(&format!(
                "<text x=\"0\" y=\"{:.2}\" fill=\"{}\">{}</text>\n",
                y + size * 0.4 + lh * i as f64 + size * 0.95,
                f.ink,
                xml_escape(line)
            ));
        }
        let (x, x2, mid) = (x_of(t.start), x_of(t.end + 1), y + h / 2.0);
        // a one-day task on a long axis still needs a visible mark
        let w = (x2 - x).max(0.8);
        o.push_str(&format!(
            "<rect x=\"{x:.2}\" y=\"{:.2}\" width=\"{w:.2}\" height=\"{:.2}\" rx=\"0.6\" fill=\"{bar}\"><title>{}: {} – {}</title></rect>\n",
            mid - size * 0.55,
            size * 1.1,
            xml_escape(&t.name),
            iso(t.start),
            iso(t.end)
        ));
        o.push_str(&format!(
            "<text x=\"{:.2}\" y=\"{:.2}\" fill=\"{}\" stroke=\"{}\" stroke-width=\"0.8\" paint-order=\"stroke\">{}</text>\n",
            x + w + size * 0.5,
            mid + size * 0.35,
            f.ink,
            f.paper,
            xml_escape(&dates(t))
        ));
        desc.push(format!("{}: {} – {}", t.name, iso(t.start), iso(t.end)));
        y += h;
    }
    o.push_str(&format!(
        "<line x1=\"0\" x2=\"{:.2}\" y1=\"{y:.2}\" y2=\"{y:.2}\" stroke=\"{}\" stroke-width=\"0.3\"/>\n",
        f.width, f.rule_strong
    ));
    Ok((f.finish(&desc.join("; "), &o), height))
}

/// Axis marks: the smallest calendar step whose labels do not touch. Weeks begin on Monday, months on day 1.
fn ticks(t0: i64, t1: i64, mm_per_day: f64, size: f64, lang: &str) -> Vec<(i64, String)> {
    let fits = |step_days: f64, sample: &str| step_days * mm_per_day >= text_w(sample, size) + size * 0.8;
    let sample = day_label(days_from_civil(2026, 12, 28), lang);
    for step in [1, 2, 7, 14, 28] {
        if fits(step as f64, &sample) {
            // 1970-01-01 was a Thursday, so day 4 is a Monday
            let first = if step < 7 { t0 } else { t0 + (4 - t0).rem_euclid(7) };
            let marks: Vec<_> = (first..=t1).step_by(step).map(|d| (d, day_label(d, lang))).collect();
            // a plan shorter than one step still gets its first day
            return if marks.is_empty() { vec![(t0, day_label(t0, lang))] } else { marks };
        }
    }
    let (y, m, _) = civil(t0);
    let sample = month_label(days_from_civil(2026, 12, 1), lang);
    let step = [1, 2, 3, 6, 12, 24, 60, 120].into_iter().find(|s| fits(*s as f64 * 30.4, &sample)).unwrap_or(120);
    let first = y * 12 + m - 1;
    // the first full step at or after the first start; long steps begin in January
    let mut at = first.div_euclid(step) * step;
    let mut out = Vec::new();
    loop {
        let day = days_from_civil(at.div_euclid(12), at.rem_euclid(12) + 1, 1);
        if day > t1 {
            return out;
        }
        if day >= t0 {
            out.push((day, month_label(day, lang)));
        }
        at += step;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(m: i64, d: i64) -> i64 {
        days_from_civil(2026, m, d)
    }

    #[test]
    fn axis_steps() {
        let texts = |v: Vec<(i64, String)>| v.into_iter().map(|t| t.1).collect::<Vec<_>>();
        // 10 days on 120 mm: every day from the first start
        assert_eq!(ticks(day(6, 3), day(6, 12), 12.0, 3.175, "vi").len(), 10);
        // 10 weeks on 100 mm: every second Monday (2026-06-08 is one)
        let weeks = texts(ticks(day(6, 3), day(8, 11), 100.0 / 70.0, 3.175, "vi"));
        assert_eq!(weeks, ["08/06", "22/06", "06/07", "20/07", "03/08"]);
        // two years on 100 mm: months
        let months = texts(ticks(day(6, 3), day(6, 3) + 730, 100.0 / 730.0, 3.175, "en"));
        assert!(months.iter().all(|t| t.len() == 8), "{months:?}");
        assert!(months.len() >= 3, "{months:?}");
    }
}
