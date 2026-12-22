//! Dates and times (C-TIME-1…3). Source: `datetime`, `time`. One `Clock` is passed down so that the hidden
//! `--now` test option works (C-TIME-2).

use crate::err::QErr;
use chrono::{DateTime, Datelike, FixedOffset, Local, NaiveDate, NaiveDateTime, NaiveTime, Offset, TimeZone, Timelike, Utc};
use std::fmt::Write;

/// A Python `datetime`: naive, or aware with a fixed offset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PyDt {
    pub naive: NaiveDateTime,
    pub offset: Option<FixedOffset>,
}

impl PyDt {
    /// `dt.isoformat()` (C-TIME-1): microseconds only when not zero; `+HH:MM` for an aware time (never `Z`).
    pub fn isoformat(&self) -> String {
        isoformat_sep(&self.naive, self.offset, 'T')
    }

    /// `dt.replace(microsecond=0)`; then `isoformat()` is `isoformat(timespec="seconds")`.
    pub fn whole_seconds(self) -> PyDt {
        PyDt { naive: self.naive.with_nanosecond(0).unwrap_or(self.naive), ..self }
    }

    /// `dt.timestamp()`: an aware time as is; a naive time read as local time (Python's rule).
    pub fn timestamp(&self) -> f64 {
        let secs = match self.offset {
            Some(o) => self.naive.and_utc().timestamp() - i64::from(o.local_minus_utc()),
            None => Local
                .from_local_datetime(&self.naive)
                .earliest()
                .map_or_else(|| self.naive.and_utc().timestamp(), |d| d.timestamp()),
        };
        secs as f64 + f64::from(self.naive.and_utc().timestamp_subsec_micros()) / 1e6
    }

    /// `dt.strftime(fmt)`; `%z` / `%Z` print nothing on a naive time, as in Python.
    pub fn strftime(&self, fmt: &str) -> Result<String, QErr> {
        let f = py_fmt(fmt, self.offset.is_none());
        let mut s = String::new();
        let r = match self.offset {
            Some(o) => match o.from_local_datetime(&self.naive).single() {
                Some(d) => write!(s, "{}", d.format(&f)),
                None => return Err(QErr::failed("invalid local time")),
            },
            None => write!(s, "{}", self.naive.format(&f)),
        };
        r.map_err(|_| QErr::failed(format!("Invalid format string: {fmt}")))?;
        Ok(s)
    }
}

/// `datetime.fromtimestamp(ts).astimezone()`: local time at `ts` with the offset valid then (summer time included).
/// Rounded to microseconds, half to even, as in Python. Out of range (or NaN): 1970-01-01 UTC in local time.
pub fn from_timestamp(ts: f64) -> PyDt {
    let whole = ts.floor();
    let us = ((ts - whole) * 1e6).round_ties_even();
    let at = DateTime::<Utc>::from_timestamp(whole as i64, 0)
        .and_then(|d| d.checked_add_signed(chrono::Duration::microseconds(us as i64)))
        .unwrap_or_default();
    let local = at.with_timezone(&Local);
    PyDt { naive: local.naive_local(), offset: Some(local.offset().fix()) }
}

/// `isoformat(sep=…)` of a naive time and optional offset.
pub fn isoformat_sep(n: &NaiveDateTime, offset: Option<FixedOffset>, sep: char) -> String {
    let mut s = format!(
        "{:04}-{:02}-{:02}{sep}{:02}:{:02}:{:02}",
        n.year(),
        n.month(),
        n.day(),
        n.hour(),
        n.minute(),
        n.second()
    );
    let us = n.nanosecond() / 1000;
    if us != 0 {
        let _ = write!(s, ".{us:06}");
    }
    if let Some(o) = offset {
        let t = o.local_minus_utc();
        let sign = if t < 0 { '-' } else { '+' };
        let a = t.abs();
        let _ = write!(s, "{sign}{:02}:{:02}", a / 3600, (a % 3600) / 60);
        if a % 60 != 0 {
            let _ = write!(s, ":{:02}", a % 60);
        }
    }
    s
}

/// Python format codes → chrono: `%f` = 6 digits; `%z` / `%Z` empty on a naive time.
fn py_fmt(fmt: &str, naive: bool) -> String {
    let mut out = String::with_capacity(fmt.len() + 4);
    let mut it = fmt.chars();
    while let Some(c) = it.next() {
        if c != '%' {
            out.push(c);
            continue;
        }
        match it.next() {
            Some('f') => out.push_str("%6f"),
            Some('z' | 'Z') if naive => {}
            Some(d) => {
                out.push('%');
                out.push(d);
            }
            None => out.push('%'),
        }
    }
    out
}

/// The clock of one command run.
#[derive(Debug, Clone, Copy, Default)]
pub struct Clock {
    fixed: Option<PyDt>,
}

impl Clock {
    /// The system clock.
    pub fn system() -> Clock {
        Clock { fixed: None }
    }

    /// A fixed time (tests, `--now`).
    pub fn fixed(at: PyDt) -> Clock {
        Clock { fixed: Some(at) }
    }

    /// The value of a `--now` option (`datetime.fromisoformat`); no option → system clock.
    pub fn from_arg(now: Option<&str>) -> Result<Clock, QErr> {
        match now {
            None => Ok(Clock::system()),
            Some(s) => parse_at(s).map(Clock::fixed).ok_or_else(|| QErr::usage(format!("bad --now value: {s}"))),
        }
    }

    /// `datetime.now()`: naive local time.
    pub fn now_local(&self) -> NaiveDateTime {
        match self.fixed {
            Some(PyDt { naive, offset: None }) => naive,
            Some(PyDt { naive, offset: Some(o) }) => {
                let utc = naive - chrono::Duration::seconds(i64::from(o.local_minus_utc()));
                Local.from_utc_datetime(&utc).naive_local()
            }
            None => Local::now().naive_local(),
        }
    }

    /// `datetime.now().astimezone()`: local time with its offset.
    pub fn now_aware(&self) -> PyDt {
        let naive = self.now_local();
        let offset = Local.from_local_datetime(&naive).earliest().map(|d| d.offset().fix());
        PyDt { naive, offset }
    }

    /// `datetime.now(timezone.utc)`.
    pub fn now_utc(&self) -> DateTime<Utc> {
        match self.fixed {
            Some(p) => {
                let secs = p.timestamp();
                DateTime::<Utc>::from_timestamp_micros((secs * 1e6).round() as i64).unwrap_or_default()
            }
            None => Utc::now(),
        }
    }

    /// `time.time()` (C-TIME-3: write it through `pyjson::f64_value`).
    pub fn time(&self) -> f64 {
        match self.fixed {
            Some(p) => p.timestamp(),
            None => {
                let n = Utc::now();
                n.timestamp() as f64 + f64::from(n.timestamp_subsec_micros()) / 1e6
            }
        }
    }

    /// `datetime.date.today().isoformat()`.
    pub fn today_iso(&self) -> String {
        self.now_local().date().format("%Y-%m-%d").to_string()
    }
}

/// `datetime.fromisoformat(s)` (Python 3.11+ forms in use): `YYYY-MM-DD` or `YYYYMMDD`, then optionally `T` or
/// a space and `HH[:MM[:SS[.f…]]]`, then optionally `Z` or `±HH[:MM]`. `None` = ValueError.
pub fn parse_at(s: &str) -> Option<PyDt> {
    let s = s.trim_end_matches(['\r', '\n']);
    let (date_s, rest) = if s.len() >= 10 && s.get(4..5) == Some("-") {
        (s.get(..10)?, s.get(10..)?)
    } else {
        (s.get(..8)?, s.get(8..)?)
    };
    let fmt = if date_s.contains('-') { "%Y-%m-%d" } else { "%Y%m%d" };
    let date = NaiveDate::parse_from_str(date_s, fmt).ok()?;
    if rest.is_empty() {
        return Some(PyDt { naive: date.and_time(NaiveTime::MIN), offset: None });
    }
    let mut chars = rest.chars();
    let sep = chars.next()?;
    if sep != 'T' && sep != ' ' {
        return None;
    }
    let t = chars.as_str();
    // split off the zone
    let (time_s, zone) = match t.find(['Z', '+', '-']) {
        Some(i) => (t.get(..i)?, Some(t.get(i..)?)),
        None => (t, None),
    };
    let (hms, frac) = match time_s.split_once('.') {
        Some((a, b)) => (a, Some(b)),
        None => (time_s, None),
    };
    let nums: Vec<&str> = hms.split(':').collect();
    if nums.is_empty() || nums.len() > 3 || nums.iter().any(|n| n.len() != 2 || !n.bytes().all(|b| b.is_ascii_digit())) {
        return None;
    }
    let g = |i: usize| nums.get(i).and_then(|n| n.parse::<u32>().ok()).unwrap_or(0);
    let mut us = 0;
    if let Some(f) = frac {
        if f.is_empty() || !f.bytes().all(|b| b.is_ascii_digit()) || nums.len() != 3 {
            return None;
        }
        let six: String = f.chars().chain(std::iter::repeat('0')).take(6).collect();
        us = six.parse().ok()?;
    }
    let time = NaiveTime::from_hms_micro_opt(g(0), g(1), g(2), us)?;
    let offset = match zone {
        None => None,
        Some("Z") => FixedOffset::east_opt(0),
        Some(z) => {
            let sign = if z.starts_with('-') { -1 } else { 1 };
            let body: String = z.get(1..)?.chars().filter(|c| *c != ':').collect();
            if body.len() != 4 && body.len() != 2 && body.len() != 6 {
                return None;
            }
            let h: i32 = body.get(0..2)?.parse().ok()?;
            let m: i32 = body.get(2..4).map_or(Some(0), |x| x.parse().ok())?;
            let sec: i32 = body.get(4..6).map_or(Some(0), |x| x.parse().ok())?;
            Some(FixedOffset::east_opt(sign * (h * 3600 + m * 60 + sec))?)
        }
    };
    if zone.is_some() && offset.is_none() {
        return None;
    }
    Some(PyDt { naive: date.and_time(time), offset })
}

/// `datetime.strptime(s, fmt)`; a format without time fields gives midnight; `%z` gives an aware time.
pub fn strptime(s: &str, fmt: &str) -> Option<PyDt> {
    if fmt.contains("%z") {
        let d = DateTime::parse_from_str(s, fmt).ok()?;
        return Some(PyDt { naive: d.naive_local(), offset: Some(*d.offset()) });
    }
    if let Ok(n) = NaiveDateTime::parse_from_str(s, fmt) {
        return Some(PyDt { naive: n, offset: None });
    }
    NaiveDate::parse_from_str(s, fmt).ok().map(|d| PyDt { naive: d.and_time(NaiveTime::MIN), offset: None })
}

/// `time.strftime(fmt, time.localtime())` of the clock.
pub fn strftime_local(clock: &Clock, fmt: &str) -> Result<String, QErr> {
    PyDt { naive: clock.now_local(), offset: None }.strftime(fmt)
}

#[cfg(test)]
mod tests {
    use super::*;

    // `chrono::Local` crashes in a Windows binary linked the way A of RS-01 (plain `cargo test`); run this one with
    // way B: `cargo zigbuild --tests --target x86_64-pc-windows-gnu`, then the test file with `--include-ignored`.
    #[test]
    #[cfg_attr(windows, ignore = "chrono::Local crashes with link way A (RS-01-NOTES § 6)")]
    fn from_timestamp_like_python() {
        // independent of the zone of the machine: the instant is kept, and the offset is that of the moment
        for ts in [0.0, 1_766_368_800.25, 1_782_900_000.5, 951_782_400.0] {
            let d = from_timestamp(ts);
            assert!((d.timestamp() - ts).abs() < 1e-6, "{ts}");
            assert!(d.offset.is_some());
            assert!(!d.whole_seconds().isoformat().contains('.'));
        }
        // Python 3.12.6: datetime.fromtimestamp(1766368800.0000005).microsecond == 0; (…800.9999999) rolls over
        assert_eq!(from_timestamp(1_766_368_800.999_999_9).timestamp(), 1_766_368_801.0);
    }

    #[test]
    fn iso_forms() {
        let a = parse_at("2026-12-21T09:05:07").unwrap();
        assert_eq!(a.isoformat(), "2026-12-21T09:05:07");
        let b = parse_at("2026-12-21 09:05:07.5+07:00").unwrap();
        assert_eq!(b.isoformat(), "2026-12-21T09:05:07.500000+07:00");
        assert_eq!(parse_at("2026-12-21").unwrap().isoformat(), "2026-12-21T00:00:00");
        assert_eq!(parse_at("2026-12-21T00:00:00Z").unwrap().isoformat(), "2026-12-21T00:00:00+00:00");
        assert!(parse_at("2026-13-01").is_none());
        assert!(parse_at("21/12/2026").is_none());
        assert_eq!(a.strftime("%Y-%m-%dT%H:%M:%S%z").unwrap(), "2026-12-21T09:05:07");
        assert_eq!(b.strftime("%H%M %f %z").unwrap(), "0905 500000 +0700");
        assert!(a.strftime("%Q").is_err());
        assert_eq!(strptime("2026-12-21", "%Y-%m-%d").unwrap().isoformat(), "2026-12-21T00:00:00");
        // an aware fixed clock: UTC view is exact
        let c = Clock::fixed(parse_at("2026-12-21T07:00:00+07:00").unwrap());
        assert_eq!(c.now_utc().format("%Y-%m-%dT%H:%M:%S").to_string(), "2026-12-21T00:00:00");
        assert_eq!(c.time(), 1_797_811_200.0); // Python: fromisoformat(...).timestamp()
    }
}
