//! Python number rounding (C-NUM-1…5). Source: `round`, `%`-formats.
//! `%.Nf` needs no helper: `format!("{:.N$}")` rounds like Python (C-NUM-1, Measured). `thousands` is added only
//! when a ported site needs it (01-qlib.md § 2).

/// `round(x)`: half to even (C-NUM-2), as an `f64` with an integral value.
pub fn round0(x: f64) -> f64 {
    x.round_ties_even()
}

/// `round(x)` as an integer (Python returns `int`); `None` for NaN or out of range.
pub fn round_int(x: f64) -> Option<i64> {
    let r = x.round_ties_even();
    if r.is_finite() && r >= i64::MIN as f64 && r <= i64::MAX as f64 { Some(r as i64) } else { None }
}

/// `round(x, n)` (C-NUM-2): the value of `format!("{:.n$}", x)`.
pub fn round_n(x: f64, n: usize) -> f64 {
    if !x.is_finite() {
        return x;
    }
    format!("{x:.n$}").parse().unwrap_or(x)
}

/// `int(x)` of a float, `%d` of a float (C-NUM-3): toward zero.
pub fn trunc(x: f64) -> i64 {
    x as i64
}

/// Python `a // b` for integers (C-NUM-5); `None` when `b` is 0.
pub fn floor_div(a: i64, b: i64) -> Option<i64> {
    if b == 0 {
        return None;
    }
    let q = a.checked_div(b)?;
    Some(if (a % b != 0) && ((a < 0) != (b < 0)) { q - 1 } else { q })
}

/// Python `a % b` for integers (C-NUM-5): the sign of `b`; `None` when `b` is 0.
pub fn py_mod(a: i64, b: i64) -> Option<i64> {
    if b == 0 {
        return None;
    }
    let r = a.checked_rem(b)?;
    Some(if r != 0 && ((r < 0) != (b < 0)) { r + b } else { r })
}

/// Python `"%g" % x` (6 significant digits, no trailing zeros).
pub fn fmt_g(x: f64) -> String {
    if x.is_nan() {
        return "nan".into();
    }
    if x.is_infinite() {
        return if x > 0.0 { "inf".into() } else { "-inf".into() };
    }
    if x == 0.0 {
        return if x.is_sign_negative() { "-0".into() } else { "0".into() };
    }
    let trim = |s: &str| {
        if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_owned() } else { s.to_owned() }
    };
    let sci = format!("{x:.5e}");
    let (mant, exp) = sci.split_once('e').unwrap_or((&sci, "0"));
    let exp: i32 = exp.parse().unwrap_or(0);
    if (-4..6).contains(&exp) {
        let decimals = usize::try_from(5 - exp).unwrap_or(0);
        trim(&format!("{x:.decimals$}"))
    } else {
        format!("{}e{}{:02}", trim(mant), if exp < 0 { '-' } else { '+' }, exp.abs())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn python_rounding() {
        // probe: fixed .2 0.125=0.12 0.375=0.38 2.675=2.67 1.005=1.00; fixed .0 0.5=0 1.5=2 2.5=2 3.5=4
        assert_eq!(format!("{:.2}", 0.125), "0.12");
        assert_eq!(format!("{:.2}", 2.675), "2.67");
        assert_eq!(format!("{:.0}", 2.5), "2");
        // probe: round 0 2 2 0 2.67 0.12 = round(0.5) round(1.5) round(2.5) round(-0.5) round(2.675,2) round(0.125,2)
        assert_eq!(round_int(0.5), Some(0));
        assert_eq!(round_int(1.5), Some(2));
        assert_eq!(round_int(2.5), Some(2));
        assert_eq!(round_int(-0.5), Some(0));
        assert_eq!(round_n(2.675, 2), 2.67);
        assert_eq!(round_n(0.125, 2), 0.12);
        assert_eq!(trunc(-2.7), -2);
        assert_eq!(floor_div(-7, 2), Some(-4));
        assert_eq!(py_mod(-7, 2), Some(1));
        assert_eq!(py_mod(7, -2), Some(-1));
    }

    #[test]
    fn percent_g() {
        // Python 3.12.6: "%g" % x
        for (x, s) in [
            (0.0, "0"), (-0.0, "-0"), (1.5, "1.5"), (100_000.0, "100000"), (999_999.5, "1e+06"), (1_234_567.0, "1.23457e+06"),
            (0.0001, "0.0001"), (0.000_099_999_99, "0.0001"), (1e-5, "1e-05"), (-2.50, "-2.5"), (1e100, "1e+100"), (0.1 + 0.2, "0.3"),
        ] {
            assert_eq!(fmt_g(x), s, "{x}");
        }
    }
}
