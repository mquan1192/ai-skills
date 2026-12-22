//! Clean file of the axis L review eval: a review must report nothing here.

use std::num::ParseIntError;

/// A counter line that failed to parse.
#[derive(Debug)]
pub enum LineError {
    /// The line has no `=`.
    MissingSeparator,
    /// The value is not an unsigned number.
    BadValue(ParseIntError),
}

impl std::fmt::Display for LineError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::MissingSeparator => f.write_str("the line has no `=`"),
            Self::BadValue(_) => f.write_str("the value is not an unsigned number"),
        }
    }
}

impl std::error::Error for LineError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::MissingSeparator => None,
            Self::BadValue(cause) => Some(cause),
        }
    }
}

/// Splits a line `name=value` into its name and its number.
///
/// # Errors
///
/// Returns [`LineError`] when the separator is missing or the value is not a number.
pub fn parse_line(line: &str) -> Result<(&str, u64), LineError> {
    let (name, value) = line.split_once('=').ok_or(LineError::MissingSeparator)?;
    let parsed = value.trim().parse().map_err(LineError::BadValue)?;
    Ok((name.trim(), parsed))
}

/// Converts a counter to the 16-bit wire value; a counter above `u16::MAX` saturates.
#[must_use]
pub fn to_wire(value: u64) -> u16 {
    u16::try_from(value).unwrap_or(u16::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_a_line() {
        assert_eq!(parse_line("a = 3").unwrap(), ("a", 3));
    }

    #[test]
    fn saturates() {
        assert_eq!(to_wire(70_000), u16::MAX, "70000 does not fit in 16 bits");
    }
}
