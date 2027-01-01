//! [`Address`]: what the user means by a text in the address field.

use std::net::IpAddr;
use std::path::Path;

use onyx_core::{AbsPath, percent_decode};
use onyx_platform::browsing::Target;

use crate::Search;

/// Where a text leads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Address {
    /// To the web. Always with `http` or `https`.
    Web(String),
    /// To a file of this computer, if it is there.
    File(AbsPath),
}

impl Address {
    /// Reads what somebody has typed. What is no address is searched for. `None` if there is
    /// nothing. `home` stands for `~`.
    #[must_use]
    pub fn parse(typed: &str, search: Search, home: Option<&AbsPath>) -> Option<Self> {
        let typed = typed.trim();
        if typed.is_empty() {
            return None;
        }
        Some(
            Self::parse_exact(typed)
                .or_else(|| file(typed, home))
                .or_else(|| website(typed))
                .unwrap_or_else(|| Self::Web(search.address(typed))),
        )
    }

    /// Reads an address that is complete, as links are.
    #[must_use]
    pub fn parse_exact(text: &str) -> Option<Self> {
        let (scheme, rest) = text.split_once("://")?;
        match scheme.to_ascii_lowercase().as_str() {
            "http" | "https" => {
                let is_whole = !host_of(rest).is_empty() && !text.contains(char::is_whitespace);
                is_whole.then(|| Self::Web(text.to_owned()))
            }
            "file" => {
                let way = rest.split(['?', '#']).next()?;
                let way = way.strip_prefix("localhost").unwrap_or(way);
                // `/C:/a` on Windows.
                let way = if cfg!(windows) {
                    way.trim_start_matches('/')
                } else {
                    way
                };
                AbsPath::parse(percent_decode(way)?).ok().map(Self::File)
            }
            _ => None,
        }
    }
}

/// A target in words that lead back to it.
#[must_use]
pub fn readable(target: &Target) -> String {
    match target {
        Target::Web(address) => address.clone(),
        Target::Page(site) => {
            let file = site.file();
            file.map_or_else(String::new, |file| file.display().to_string())
        }
    }
}

fn file(typed: &str, home: Option<&AbsPath>) -> Option<Address> {
    let path = match (typed.strip_prefix("~/"), home) {
        (Some(rest), Some(home)) => home.as_path().join(rest),
        _ => Path::new(typed).to_owned(),
    };
    AbsPath::parse(path).ok().map(Address::File)
}

/// `example.com/page`, `localhost:3000` and the like.
fn website(typed: &str) -> Option<Address> {
    if typed.contains(char::is_whitespace) {
        return None;
    }
    let whole = host_of(typed);
    let (host, port) = split_port(whole)?;
    let plain = host.trim_matches(['[', ']']);
    let is_number = plain.parse::<IpAddr>().is_ok();
    let is_near = is_number || host == "localhost" || host.ends_with(".localhost");
    let is_name = host.rsplit_once('.').is_some_and(|(rest, last)| {
        let letters = last.chars().count() >= 2 && last.chars().all(char::is_alphabetic);
        (letters || last.starts_with("xn--")) && rest.split('.').all(is_label)
    });
    // Servers at home have neither a dot nor a certificate.
    let is_server = port.is_some() && is_label(host);
    if is_near || (is_server && !is_name) {
        Some(Address::Web(format!("http://{typed}")))
    } else if is_name {
        Some(Address::Web(format!("https://{typed}")))
    } else {
        None
    }
}

/// Up to where the way on the server begins.
fn host_of(rest: &str) -> &str {
    rest.split(['/', '?', '#']).next().unwrap_or_default()
}

/// `None` if what looks like a port is none.
fn split_port(whole: &str) -> Option<(&str, Option<u16>)> {
    if whole.ends_with(']') {
        return Some((whole, None));
    }
    match whole.rsplit_once(':') {
        Some((host, port)) => Some((host, Some(port.parse().ok()?))),
        None => Some((whole, None)),
    }
}

fn is_label(text: &str) -> bool {
    let is_fine = |it: char| it.is_alphanumeric() || it == '-' || it == '_';
    !text.is_empty() && text.chars().all(is_fine)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(typed: &str) -> Option<String> {
        // Without a drive, no path of Windows is absolute.
        let home = if cfg!(windows) {
            "C:/home/me"
        } else {
            "/home/me"
        };
        let home = AbsPath::parse(home).unwrap();
        Address::parse(typed, Search::DuckDuckGo, Some(&home)).map(|address| match address {
            Address::Web(address) => address,
            Address::File(file) => format!("file {}", file.as_path().display()),
        })
    }

    #[test]
    fn addresses_are_completed() {
        for (typed, address) in [
            (
                "https://a.org/b c",
                "https://duckduckgo.com/?q=https%3A%2F%2Fa.org%2Fb%20c",
            ),
            ("https://a.org/b?c#d", "https://a.org/b?c#d"),
            (" example.com ", "https://example.com"),
            ("nexul.in/work", "https://nexul.in/work"),
            ("münchen.de", "https://münchen.de"),
            ("localhost:3000/a", "http://localhost:3000/a"),
            ("127.0.0.1", "http://127.0.0.1"),
            ("[::1]:8080", "http://[::1]:8080"),
            ("server:8080", "http://server:8080"),
            ("a.b.org:444", "https://a.b.org:444"),
        ] {
            assert_eq!(read(typed).as_deref(), Some(address), "{typed:?}");
        }
    }

    #[test]
    fn what_is_no_address_is_searched_for() {
        for (typed, query) in [
            ("rust", "rust"),
            ("what is a.b", "what%20is%20a.b"),
            ("1+1", "1%2B1"),
            ("3.14", "3.14"),
            ("note: x", "note%3A%20x"),
            ("javascript:alert(1)", "javascript%3Aalert%281%29"),
            ("https://", "https%3A%2F%2F"),
            ("a..com", "a..com"),
            ("ftp://a.org", "ftp%3A%2F%2Fa.org"),
        ] {
            let address = format!("https://duckduckgo.com/?q={query}");
            assert_eq!(read(typed), Some(address), "{typed:?}");
        }
        assert_eq!(read("  "), None);
    }

    #[cfg(unix)]
    #[test]
    fn files_are_found_however_they_are_written() {
        for typed in [
            "/home/me/a b.html",
            "~/a b.html",
            "file:///home/me/a%20b.html#x",
        ] {
            assert_eq!(read(typed).as_deref(), Some("file /home/me/a b.html"));
        }
    }
}
