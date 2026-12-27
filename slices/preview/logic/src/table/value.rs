//! What is written in a cell, as a number.

/// Currencies that are often written with letters.
const CURRENCIES: [&str; 8] = ["EUR", "USD", "GBP", "INR", "JPY", "CHF", "CNY", "kr"];

/// The number that a value means, if it is one: also with a currency, a percent sign, or
/// signs between the thousands.
#[must_use]
pub fn number(value: &str) -> Option<f64> {
    let is_around = |letter: char| letter.is_whitespace() || "€$£¥₹%".contains(letter);
    let value = value.trim_matches(is_around);
    let currency = CURRENCIES.iter().find_map(|name| {
        let rest = value.strip_suffix(name);
        rest.or_else(|| value.strip_prefix(name))
    });
    let value = currency.map_or(value, |rest| rest.trim_matches(is_around));
    let (is_below, digits) = match value.strip_prefix(['-', '−']) {
        Some(rest) => (true, rest.trim_start_matches(is_around)),
        None => (false, value.strip_prefix('+').unwrap_or(value)),
    };
    // Otherwise `inf` and `nan` would be numbers, and also `e5`.
    if !digits.starts_with(|first: char| first.is_ascii_digit() || first == '.') {
        return None;
    }
    let number: f64 = match digits.split_once(',') {
        None => digits.parse().ok()?,
        Some((before, after)) if are_thousands(before, after) => {
            digits.replace(',', "").parse().ok()?
        }
        // The comma of most of Europe, where dots may stand between the thousands.
        Some((before, after)) if after.bytes().all(|it| it.is_ascii_digit()) => {
            let before = before.replace('.', "");
            format!("{before}.{after}").parse().ok()?
        }
        Some(_) => return None,
    };
    Some(if is_below { -number } else { number })
}

fn are_thousands(before: &str, after: &str) -> bool {
    let whole = after.split('.').next().unwrap_or_default();
    let is_group = |group: &str| group.len() == 3 && group.bytes().all(|it| it.is_ascii_digit());
    (1..=3).contains(&before.len()) && whole.split(',').all(is_group)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[allow(clippy::float_cmp, reason = "the same digits give the same number")]
    fn numbers_are_known_in_many_forms() {
        for (value, wanted) in [
            ("12", 12.0),
            (" -1.5 ", -1.5),
            ("+3", 3.0),
            ("1,234,567.5", 1_234_567.5),
            ("1.234,5", 1234.5),
            ("0,25", 0.25),
            ("12 %", 12.0),
            ("-€ 5", -5.0),
            ("12,90 EUR", 12.9),
            ("1e3", 1000.0),
        ] {
            assert_eq!(number(value), Some(wanted), "{value}");
        }
        for value in [
            "",
            "inf",
            "nan",
            "e5",
            "2026-12-27",
            "1,2,3",
            "12 apples",
            "10:30",
            "-",
            "EUR",
        ] {
            assert_eq!(number(value), None, "{value}");
        }
    }
}
