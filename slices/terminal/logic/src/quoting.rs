//! Writes paths so that a shell takes each of them as one word.

use onyx_core::AbsPath;

/// The path as a word, and a space after it.
#[cfg(unix)]
pub(crate) fn quoted(path: &AbsPath) -> Vec<u8> {
    use std::os::unix::ffi::OsStrExt as _;

    let bytes = path.as_path().as_os_str().as_bytes();
    let plain = |byte: &u8| byte.is_ascii_alphanumeric() || b"/._-+:@%,".contains(byte);
    let mut word = Vec::with_capacity(bytes.len() + 3);
    if bytes.iter().all(plain) {
        word.extend(bytes);
    } else if bytes.iter().any(u8::is_ascii_control) {
        // The terminal itself would act on such a character, wherever it stands.
        // Bash, zsh and ksh know this form.
        word.extend(b"$'");
        for byte in bytes {
            match byte {
                b'\'' | b'\\' => word.extend([b'\\', *byte]),
                byte if byte.is_ascii_control() => word.extend(format!("\\x{byte:02x}").bytes()),
                byte => word.push(*byte),
            }
        }
        word.push(b'\'');
    } else {
        word.push(b'\'');
        for byte in bytes {
            match byte {
                b'\'' => word.extend(br"'\''"),
                byte => word.push(*byte),
            }
        }
        word.push(b'\'');
    }
    word.push(b' ');
    word
}

/// The path as a word, and a space after it. Names have no quotes on Windows.
#[cfg(not(unix))]
pub(crate) fn quoted(path: &AbsPath) -> Vec<u8> {
    format!("\"{}\" ", path.as_path().display()).into_bytes()
}

#[cfg(test)]
#[cfg(unix)]
mod tests {
    use super::*;

    #[test]
    fn a_shell_reads_the_name_that_was_meant() {
        for (path, wanted) in [
            ("/a/b-1.txt", "/a/b-1.txt "),
            ("/a b", "'/a b' "),
            ("/it's $HOME", r"'/it'\''s $HOME' "),
            ("/a\u{3}'b", r"$'/a\x03\'b' "),
        ] {
            let path = AbsPath::parse(path).unwrap();
            assert_eq!(String::from_utf8(quoted(&path)).unwrap(), wanted);
            let echo = format!("printf %s {wanted}");
            let read = std::process::Command::new("bash")
                .args(["-c", &echo])
                .output();
            // Not every system has it.
            if let Ok(read) = read {
                assert_eq!(read.stdout, path.as_path().as_os_str().as_encoded_bytes());
            }
        }
    }
}
