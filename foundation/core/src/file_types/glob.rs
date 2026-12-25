//! Patterns such as `*.anim[1-9j]`, as a shell understands them.

/// Whether the pattern describes the whole text.
///
/// A pattern has two or three stars at most and a name is short, so trying every
/// place for a star is quick enough.
pub(super) fn matches(pattern: &str, text: &str) -> bool {
    let mut rest = pattern.chars();
    let mut letters = text.chars();
    match rest.next() {
        None => text.is_empty(),
        Some('*') => {
            let pattern = rest.as_str();
            let mut places = text.char_indices().map(|(at, _)| at).chain([text.len()]);
            places.any(|at| matches(pattern, &text[at..]))
        }
        Some('?') => letters.next().is_some() && matches(rest.as_str(), letters.as_str()),
        Some('[') => {
            let Some((set, after)) = rest.as_str().split_once(']') else {
                return false;
            };
            let letter = letters.next();
            letter.is_some_and(|letter| is_in(set, letter)) && matches(after, letters.as_str())
        }
        Some(wanted) => letters.next() == Some(wanted) && matches(rest.as_str(), letters.as_str()),
    }
}

/// Whether a set such as `1-9j` has the letter.
fn is_in(set: &str, letter: char) -> bool {
    let set: Vec<char> = set.chars().collect();
    let mut at = 0;
    while let Some(&first) = set.get(at) {
        if let (Some('-'), Some(&last)) = (set.get(at + 1), set.get(at + 2)) {
            if (first..=last).contains(&letter) {
                return true;
            }
            at += 3;
        } else {
            if first == letter {
                return true;
            }
            at += 1;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::matches;

    #[test]
    fn patterns_describe_whole_names() {
        for (pattern, name, wanted) in [
            ("readme*", "readme.txt", true),
            ("readme*", "my readme", false),
            ("*.so.[0-9]*", "libc.so.6", true),
            ("*.so.[0-9]*", "libc.so.x", false),
            ("*.anim[1-9j]", "a.animj", true),
            ("[0-9][0-9][0-9].vdr", "001.vdr", true),
            ("[0-9][0-9][0-9].vdr", "01.vdr", false),
            ("?.ü", "ä.ü", true),
            ("a[", "a[", false),
        ] {
            assert_eq!(matches(pattern, name), wanted, "{pattern} {name}");
        }
    }
}
