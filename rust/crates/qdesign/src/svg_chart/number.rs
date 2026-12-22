//! Numbers and dates as the reader of the chart writes them (`--lang`), DE-L10.
//! Only the look changes: the digits are those of the file, never rounded here. `<desc>` keeps the file's text.

/// Marks of one language.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Marks {
    pub group: char,
    pub decimal: char,
}

/// Vietnamese: `1.234,5`; Japanese and English: `1,234.5`. `--decimal-comma` keeps the comma of the file.
pub fn marks(lang: &str, decimal_comma: bool) -> Marks {
    if lang == "vi" || decimal_comma { Marks { group: '.', decimal: ',' } } else { Marks { group: ',', decimal: '.' } }
}

/// `text` is a plain number (`-1234.50`, or `1234,50` with a decimal comma). Text in exponent form stays as it is.
pub fn localize(text: &str, m: Marks) -> String {
    let body = text.trim_start_matches(['-', '+', '−']);
    let sign = text.strip_suffix(body).unwrap_or("");
    if body.contains(['e', 'E']) {
        return text.to_owned();
    }
    let (int, frac) = match body.split_once(['.', ',']) {
        Some((i, f)) => (i, Some(f)),
        None => (body, None),
    };
    let mut out = String::from(sign);
    let n = int.chars().count();
    for (i, c) in int.chars().enumerate() {
        if i > 0 && (n - i) % 3 == 0 {
            out.push(m.group);
        }
        out.push(c);
    }
    if let Some(f) = frac {
        out.push(m.decimal);
        out.push_str(f);
    }
    out
}

/// A share in percent with one decimal.
pub fn percent(share: f64, m: Marks) -> String {
    format!("{}%", localize(&format!("{:.1}", share * 100.0), m))
}

/// Days since 1970-01-01 of a calendar date (proleptic Gregorian).
pub fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// `(year, month, day)` of a day number, the reverse of `days_from_civil`.
pub fn civil(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, doy - (153 * mp + 2) / 5 + 1)
}

pub fn iso(days: i64) -> String {
    let (y, m, d) = civil(days);
    format!("{y:04}-{m:02}-{d:02}")
}

fn month_en(m: i64) -> &'static str {
    const NAMES: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    usize::try_from(m - 1).ok().and_then(|i| NAMES.get(i)).copied().unwrap_or("")
}

/// Day and month, without the year.
pub fn day_label(days: i64, lang: &str) -> String {
    let (_, m, d) = civil(days);
    match lang {
        "vi" => format!("{d:02}/{m:02}"),
        "ja" => format!("{m}/{d}"),
        _ => format!("{d} {}", month_en(m)),
    }
}

/// Day, month and year.
pub fn full_label(days: i64, lang: &str) -> String {
    let (y, m, d) = civil(days);
    match lang {
        "vi" => format!("{d:02}/{m:02}/{y}"),
        "ja" => format!("{y}/{m}/{d}"),
        _ => format!("{d} {} {y}", month_en(m)),
    }
}

/// Month and year.
pub fn month_label(days: i64, lang: &str) -> String {
    let (y, m, _) = civil(days);
    match lang {
        "vi" => format!("{m:02}/{y}"),
        "ja" => format!("{y}年{m}月"),
        _ => format!("{} {y}", month_en(m)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_follow_the_language() {
        let vi = marks("vi", false);
        for (raw, want) in [
            ("1234567", "1.234.567"),
            ("2500000", "2.500.000"),
            ("120.5", "120,5"),
            ("-1234.50", "-1.234,50"),
            ("−1234", "−1.234"),
            ("999", "999"),
            ("0", "0"),
            ("1.5e6", "1.5e6"),
        ] {
            assert_eq!(localize(raw, vi), want);
        }
        assert_eq!(localize("1234567.8", marks("ja", false)), "1,234,567.8");
        assert_eq!(localize("1234,5", marks("en", true)), "1.234,5");
        assert_eq!(percent(0.2346, vi), "23,5%");
        assert_eq!(percent(1.0, marks("en", false)), "100.0%");
    }

    #[test]
    fn calendar_round_trip() {
        for (d, text) in [(0, "1970-01-01"), (20_605, "2026-06-01"), (11_016, "2000-02-29"), (-1, "1969-12-31")] {
            assert_eq!(iso(d), text);
            let (y, m, dd) = civil(d);
            assert_eq!(days_from_civil(y, m, dd), d);
        }
        assert_eq!(day_label(20_605, "vi"), "01/06");
        assert_eq!(day_label(20_605, "ja"), "6/1");
        assert_eq!(day_label(20_605, "en"), "1 Jun");
        assert_eq!(month_label(20_605, "ja"), "2026年6月");
        assert_eq!(full_label(20_605, "en"), "1 Jun 2026");
    }
}
