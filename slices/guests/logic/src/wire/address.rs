//! [`Address`]: where the meeting point is.

use std::fmt;
use std::net::IpAddr;

use onyx_talk::Code;
use thiserror::Error;
use tungstenite::http::Uri;

use super::dial::Caller;
use crate::secret::Keys;

/// The address of a meeting point, which also serves the page for browsers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Address {
    /// Without a slash at the end.
    base: String,
    host: String,
    port: u16,
    is_secure: bool,
}

/// Why an address is none.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum NoAddress {
    /// It cannot be read.
    #[error("this is not an address, such as https://talk.example.workers.dev")]
    Nonsense,
    /// Browsers give no page that is not secure what it needs, and others could change it.
    #[error("the address has to begin with https://")]
    NotSecure,
}

impl Address {
    /// Reads what stands in the settings. Without `https://` it works only for this computer,
    /// to try things out.
    ///
    /// # Errors
    ///
    /// Tells if it is no address, or not a secure one.
    pub fn parse(typed: &str) -> Result<Self, NoAddress> {
        let base = typed.trim().trim_end_matches('/');
        let uri: Uri = base.parse().map_err(|_| NoAddress::Nonsense)?;
        let host = uri.host().ok_or(NoAddress::Nonsense)?;
        // The slash is all that may follow, so that the link can be made of it.
        let is_bare = matches!(uri.path(), "" | "/") && uri.query().is_none();
        let is_plain = uri.authority().is_some_and(|it| !it.as_str().contains('@'));
        if !is_bare || !is_plain {
            return Err(NoAddress::Nonsense);
        }
        let name = host.trim_matches(['[', ']']);
        let is_here = name == "localhost" || name.parse().is_ok_and(|ip: IpAddr| ip.is_loopback());
        let is_secure = match uri.scheme_str() {
            Some("https") => true,
            Some("http") if is_here => false,
            Some("http") => return Err(NoAddress::NotSecure),
            Some(_) | None => return Err(NoAddress::Nonsense),
        };
        Ok(Self {
            base: base.to_owned(),
            host: name.to_owned(),
            port: uri.port_u16().unwrap_or(if is_secure { 443 } else { 80 }),
            is_secure,
        })
    }

    /// What a guest opens in a browser. Browsers do not send what is behind the `#`.
    #[must_use]
    pub fn link(&self, code: &Code) -> String {
        format!("{}/#{}", self.base, code.letters())
    }

    /// Where host and guests connect to.
    pub(super) fn socket(&self, keys: &Keys, caller: &Caller) -> String {
        let base = self.base.replacen("http", "ws", 1);
        format!("{base}/{}?room={}", caller.path(), keys.room())
    }

    pub(super) const fn is_secure(&self) -> bool {
        self.is_secure
    }

    pub(super) fn endpoint(&self) -> (&str, u16) {
        (&self.host, self.port)
    }
}

impl fmt::Display for Address {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.base)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_link_has_the_code_behind_the_hash() {
        let address = Address::parse(" https://talk.example/ ").unwrap();
        let code = Code::parse("7K4M-Q2XP-9TRD").unwrap();
        assert_eq!(address.link(&code), "https://talk.example/#7K4MQ2XP9TRD");
        assert_eq!(address.endpoint(), ("talk.example", 443));
    }

    #[test]
    fn only_this_computer_works_without_encryption() {
        assert_eq!(
            Address::parse("http://localhost:8787").unwrap().endpoint(),
            ("localhost", 8787)
        );
        assert_eq!(
            Address::parse("http://[::1]:80").unwrap().endpoint(),
            ("::1", 80)
        );
        assert_eq!(
            Address::parse("http://talk.example"),
            Err(NoAddress::NotSecure)
        );
    }

    #[test]
    fn what_is_no_address_is_refused() {
        for typed in [
            "",
            "talk.example",
            "ftp://talk.example",
            "https://talk.example/a",
            "https://talk.example/?a=b",
            "https://me@talk.example",
            "https://",
        ] {
            assert_eq!(Address::parse(typed), Err(NoAddress::Nonsense), "{typed}");
        }
    }
}
