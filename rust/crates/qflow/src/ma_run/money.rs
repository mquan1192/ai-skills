//! Exact amounts for the cost table: a whole number and how many of its digits stand behind the point.

use std::cmp::Ordering;

/// `n / 10^scale`. Every operation gives `None` instead of a rounded or a wrapped number.
#[derive(Debug, Clone, Copy)]
pub struct Usd {
    n: i128,
    scale: u32,
}

impl Usd {
    pub const ZERO: Usd = Usd { n: 0, scale: 0 };

    pub fn whole(n: i64) -> Usd {
        Usd { n: n.into(), scale: 0 }
    }

    /// `4.50`, `-3`, `1e-05`: at most 30 digits.
    pub fn parse(t: &str) -> Option<Usd> {
        let (t, exponent) = match t.split_once(['e', 'E']) {
            Some((t, e)) => (t, e.parse::<i32>().ok()?),
            None => (t, 0),
        };
        let (minus, t) = t.strip_prefix('-').map_or((false, t), |t| (true, t));
        let (whole, part) = t.split_once('.').unwrap_or((t, ""));
        let digits = [whole, part].concat();
        if digits.is_empty() || digits.len() > 30 || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let n: i128 = digits.parse().ok()?;
        let scale = i32::try_from(part.len()).ok()?.checked_sub(exponent)?;
        let n = if minus { -n } else { n };
        match u32::try_from(scale) {
            Ok(scale) => (scale <= 60).then_some(Usd { n, scale }),
            Err(_) => Some(Usd { n: n.checked_mul(ten(scale.unsigned_abs())?)?, scale: 0 }),
        }
    }

    pub fn times(self, other: Usd) -> Option<Usd> {
        Some(Usd { n: self.n.checked_mul(other.n)?, scale: self.scale + other.scale })
    }

    pub fn plus(self, other: Usd) -> Option<Usd> {
        let (a, b, scale) = same_scale(self, other)?;
        Some(Usd { n: a.checked_add(b)?, scale })
    }

    /// One millionth of the amount: prices are per million tokens.
    pub fn millionth(self) -> Option<Usd> {
        Some(Usd { n: self.n, scale: self.scale.checked_add(6)? })
    }

    /// Rounded UP to the cent, as `12.30` (for amounts of 0 and more).
    pub fn up_to_cent(self) -> Option<String> {
        let cents = self.floor_cents() + i128::from(self.cents().is_some_and(|(_, rest)| rest));
        (self.n >= 0).then(|| format!("{}.{:02}", cents / 100, cents % 100))
    }

    /// The cents of the amount and whether something is left.
    fn cents(self) -> Option<(i128, bool)> {
        match self.scale.checked_sub(2) {
            Some(extra) => ten(extra).map(|unit| (self.n.div_euclid(unit), self.n.rem_euclid(unit) != 0)),
            None => Some((self.n.checked_mul(ten(2 - self.scale)?)?, false)),
        }
    }

    /// Whole cents, rounded down.
    pub fn floor_cents(self) -> i128 {
        self.cents().map_or(0, |(cents, _)| cents)
    }
}

fn ten(power: u32) -> Option<i128> {
    10_i128.checked_pow(power)
}

fn same_scale(a: Usd, b: Usd) -> Option<(i128, i128, u32)> {
    let scale = a.scale.max(b.scale);
    let up = |x: Usd| x.n.checked_mul(ten(scale - x.scale)?);
    Some((up(a)?, up(b)?, scale))
}

impl PartialEq for Usd {
    fn eq(&self, other: &Usd) -> bool {
        self.partial_cmp(other) == Some(Ordering::Equal)
    }
}

impl PartialOrd for Usd {
    fn partial_cmp(&self, other: &Usd) -> Option<Ordering> {
        same_scale(*self, *other).map(|(a, b, _)| a.cmp(&b))
    }
}
