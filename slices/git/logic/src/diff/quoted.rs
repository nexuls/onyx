//! Paths as git writes them into a diff.
//!
//! A path with a quote, a backslash or a control character stands in quotes, as in the
//! language C. So does one with other letters than those of English, unless the
//! user wants to see them.

use std::borrow::Cow;

/// Reads the path at the start of a text, and returns what follows it. Without quotes
/// everything belongs to the path.
pub(super) fn path(text: &[u8]) -> Option<(Cow<'_, [u8]>, &[u8])> {
    let Some(quoted) = text.strip_prefix(b"\"") else {
        return Some((text.into(), b""));
    };
    let mut path = Vec::new();
    let mut bytes = quoted.iter();
    loop {
        path.push(match bytes.next()? {
            b'"' => return Some((path.into(), bytes.as_slice())),
            b'\\' => match bytes.next()? {
                b'a' => 7,
                b'b' => 8,
                b't' => b'\t',
                b'n' => b'\n',
                b'v' => 11,
                b'f' => 12,
                b'r' => b'\r',
                same @ (b'"' | b'\\') => *same,
                first @ b'0'..=b'3' => {
                    let mut digit = || bytes.next().filter(|byte| matches!(byte, b'0'..=b'7'));
                    let (second, third) = (digit()?, digit()?);
                    (first - b'0') * 64 + (second - b'0') * 8 + (third - b'0')
                }
                _ => return None,
            },
            byte => *byte,
        });
    }
}

/// Writes a path in quotes, which are always allowed.
pub(super) fn write(path: &[u8]) -> Vec<u8> {
    let mut quoted = vec![b'"'];
    for byte in path {
        match byte {
            b'"' | b'\\' => quoted.extend([b'\\', *byte]),
            b' '..=b'~' => quoted.push(*byte),
            _ => quoted.extend(format!("\\{byte:03o}").into_bytes()),
        }
    }
    quoted.push(b'"');
    quoted
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_are_undone() {
        let read = |text: &'static str| {
            path(text.as_bytes()).map(|(path, rest)| (path.into_owned(), rest))
        };
        assert_eq!(read("a b\t"), Some((b"a b\t".to_vec(), &b""[..])));
        assert_eq!(
            read(r#""\303\274\"\\\n" "b""#),
            Some(("ü\"\\\n".as_bytes().to_vec(), &b" \"b\""[..]))
        );
        for broken in [r#"""#, r#""a"#, r#""\"#, r#""\z""#, r#""\400""#, r#""\08""#] {
            assert_eq!(read(broken), None, "{broken}");
        }
        let all: Vec<_> = (0..=255).collect();
        assert_eq!(path(&write(&all)), Some((all.into(), &b""[..])));
    }
}
