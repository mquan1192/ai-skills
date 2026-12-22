use std::num::ParseIntError;

// A comment that says .unwrap() is not a finding.
pub fn port(text: &str) -> Result<u16, ParseIntError> {
    text.trim().parse()
}

pub fn port_or_default(text: &str) -> u16 {
    text.trim().parse().unwrap_or(80)
}

pub fn help() -> &'static str {
    "call .unwrap() only in tests"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses() {
        assert_eq!(port("8080").unwrap(), 8080, "plain number");
    }
}
