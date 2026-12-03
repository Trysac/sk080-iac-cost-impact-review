//! Money amounts as integer ticks of one ten-thousandth of a dollar.

const SCALE: i64 = 10_000;

/// Parses a non-negative decimal such as `12.5`; decimals beyond the fourth are dropped.
pub(crate) fn parse_money(text: &str) -> Option<i64> {
    let (whole, frac) = text.split_once('.').unwrap_or((text, ""));
    let digits = |part: &str| part.bytes().all(|b| b.is_ascii_digit());
    if whole.is_empty() || whole.len() > 12 || !digits(whole) || !digits(frac) {
        return None;
    }
    let mut ticks: i64 = whole.parse().ok()?;
    ticks *= SCALE;
    let mut unit = SCALE / 10;
    for byte in frac.bytes().take(4) {
        ticks += i64::from(byte - b'0') * unit;
        unit /= 10;
    }
    Some(ticks)
}

/// Formats ticks as dollars with two decimals, rounding half up; never prints `-0.00`.
pub(crate) fn format_money(ticks: i64) -> String {
    let cents = (ticks.unsigned_abs() + 50) / 100;
    let sign = if ticks < 0 && cents > 0 { "-" } else { "" };
    format!("{sign}{}.{:02}", cents / 100, cents % 100)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_decimals() {
        assert_eq!(parse_money("12.5"), Some(125_000));
        assert_eq!(parse_money("0.08"), Some(800));
        assert_eq!(parse_money("7"), Some(70_000));
        assert_eq!(parse_money("1.23456"), Some(12_345));
    }

    #[test]
    fn rejects_bad_numbers() {
        for text in ["", ".5", "-1", "1e3", "a", "1.x", "1234567890123"] {
            assert_eq!(parse_money(text), None, "case {text:?}");
        }
    }

    #[test]
    fn formats_with_rounding_and_sign() {
        assert_eq!(format_money(605_000), "60.50");
        assert_eq!(format_money(-75_900), "-7.59");
        assert_eq!(format_money(0), "0.00");
        assert_eq!(format_money(-10), "0.00");
        assert_eq!(format_money(50), "0.01");
    }
}
