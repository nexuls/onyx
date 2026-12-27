//! [`Format`]: how Excel writes a number, such as `#,##0.00 "€"`.
//!
//! Dates are told apart before. Of the rest, only what is common is known here. For anything
//! else the plain number is shown, which is never wrong.

/// The parts for numbers above zero, below zero, and zero itself.
pub(super) struct Format(Vec<Part>);

#[derive(Clone, Default)]
struct Part {
    before: String,
    after: String,
    /// The fewest digits before the point.
    whole: usize,
    /// Digits behind the point: those that are always there, and the most.
    least: usize,
    most: usize,
    has_thousands: bool,
    /// Each makes the number a thousand times smaller.
    commas: i32,
    is_percent: bool,
    has_digits: bool,
}

impl Format {
    /// `None` if the format says nothing, or something that is not known here.
    pub(super) fn parse(code: &str) -> Option<Self> {
        let mut parts = vec![Part::default()];
        let mut letters = code.chars();
        let mut is_behind = false;
        while let Some(letter) = letters.next() {
            let part = parts.last_mut()?;
            let is_after = part.has_digits;
            let words = if is_after {
                &mut part.after
            } else {
                &mut part.before
            };
            match letter {
                ';' => {
                    parts.push(Part::default());
                    is_behind = false;
                }
                '"' => words.extend(letters.by_ref().take_while(|letter| *letter != '"')),
                '\\' => words.extend(letters.next()),
                // As much space as the next letter takes.
                '_' => {
                    letters.next()?;
                    words.push(' ');
                }
                // Fills the cell with the next letter.
                '*' => drop(letters.next()?),
                '[' => {
                    let inner: String = letters.by_ref().take_while(|it| *it != ']').collect();
                    let currency = inner.strip_prefix('$');
                    // Otherwise it is a colour, or a condition.
                    if let Some(currency) = currency {
                        words.push_str(currency.split('-').next().unwrap_or_default());
                    } else if inner.starts_with(['<', '>', '=']) {
                        return None;
                    }
                }
                '%' => {
                    part.is_percent = true;
                    words.push('%');
                }
                '0' | '#' | '?' if words.is_empty() || !is_after => {
                    part.has_digits = true;
                    if is_behind {
                        part.most += 1;
                        if letter != '#' {
                            part.least = part.most;
                        }
                    } else {
                        part.whole += usize::from(letter == '0');
                        part.has_thousands |= part.commas > 0;
                        part.commas = 0;
                    }
                }
                '.' if !is_behind => {
                    part.has_digits = true;
                    is_behind = true;
                }
                ',' if part.has_digits => part.commas += 1,
                ' ' | '-' | '+' | '(' | ')' | ':' | '$' | '€' | '£' | '¥' | '₹' => {
                    words.push(letter);
                }
                // `General`, fractions, powers of ten, and what is only for words.
                _ => return None,
            }
        }
        parts[0].has_digits.then_some(Self(parts))
    }

    pub(super) fn write(&self, number: f64) -> String {
        let (first, second, third) = (&self.0[0], self.0.get(1), self.0.get(2));
        let (part, has_sign) = match (second, third) {
            (_, Some(zero)) if number == 0.0 => (zero, false),
            // It brings a sign along, or stands for one.
            (Some(below), _) if number < 0.0 => (below, false),
            _ => (first, number < 0.0),
        };
        let digits = if part.has_digits {
            part.digits(number.abs())
        } else {
            String::new()
        };
        // What was rounded to nothing has no sign.
        let has_sign = has_sign && digits.contains(|digit: char| ('1'..='9').contains(&digit));
        let sign = if has_sign { "-" } else { "" };
        let written = format!("{sign}{}{digits}{}", part.before, part.after);
        written.trim().to_owned()
    }
}

impl Part {
    fn digits(&self, number: f64) -> String {
        let number = if self.is_percent {
            number * 100.0
        } else {
            number
        };
        let number = number / 1000_f64.powi(self.commas);
        // Half a cent goes up, also where the computer has it a little below.
        let number = number * (1.0 + f64::EPSILON);
        let written = format!("{number:.*}", self.most);
        let (whole, rest) = written.split_once('.').unwrap_or((&written, ""));
        let more = rest.len() - rest.trim_end_matches('0').len();
        let rest = &rest[..(rest.len() - more).max(self.least)];
        let mut whole = format!("{:0>1$}", whole.trim_start_matches('0'), self.whole);
        if self.has_thousands {
            whole = with_thousands(&whole);
        }
        if rest.is_empty() {
            whole
        } else {
            format!("{whole}.{rest}")
        }
    }
}

fn with_thousands(whole: &str) -> String {
    let mut written = String::new();
    for (position, digit) in whole.chars().enumerate() {
        if position > 0 && (whole.len() - position).is_multiple_of(3) {
            written.push(',');
        }
        written.push(digit);
    }
    written
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_look_as_in_excel() {
        for (code, number, wanted) in [
            ("0", 2.5, "3"),
            ("0.00", 1.005, "1.01"),
            ("0.00", -0.001, "0.00"),
            ("#,##0", 1_234_567.0, "1,234,567"),
            ("#,##0.00", 999.5, "999.50"),
            ("0%", 0.15, "15%"),
            ("0.0#%", 0.1234, "12.34%"),
            ("0.0#%", 0.5, "50.0%"),
            ("#,##0.00\\ \"€\"", -12.5, "-12.50 €"),
            ("[$$-409]#,##0.00", 3.0, "$3.00"),
            ("$#,##0_);[Red]($#,##0)", -1200.0, "($1,200)"),
            ("0.0;-0.0;\"none\"", 0.0, "none"),
            ("000", 7.0, "007"),
            ("0.0,,\" M\"", 2_500_000.0, "2.5 M"),
        ] {
            let format = Format::parse(code).unwrap();
            assert_eq!(format.write(number), wanted, "{code}");
        }
    }

    #[test]
    fn what_is_not_known_is_left_alone() {
        for code in ["General", "@", "0.00E+00", "# ?/?", "[>5]0;0", ""] {
            assert!(Format::parse(code).is_none(), "{code}");
        }
    }
}
