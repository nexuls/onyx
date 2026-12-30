//! [`Account`] and [`About`]: somebody on a site, and what they tell about themselves.

use std::sync::Arc;

use crate::Site;
use crate::diff::{LineEnds, shown};

/// Somebody who has an account.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Account {
    /// Where.
    pub site: Site,
    /// Its name, which is made of plain letters.
    login: Arc<str>,
}

/// What a program calls itself on GitHub.
const PROGRAM: &str = "[bot]";

impl Account {
    pub(super) fn parse(site: Site, login: &str) -> Option<Self> {
        let plain = login.strip_suffix(PROGRAM).unwrap_or(login);
        let is_plain = |c: char| c.is_ascii_alphanumeric() || "-_.".contains(c);
        let is_login = !plain.is_empty()
            && plain.len() <= 255
            && !plain.starts_with(['.', '-'])
            && plain.chars().all(is_plain);
        is_login.then(|| Self {
            site,
            login: login.into(),
        })
    }

    /// Its name.
    #[must_use]
    pub fn login(&self) -> &str {
        &self.login
    }

    /// The address of its page.
    #[must_use]
    pub fn page(&self) -> String {
        let host = self.site.host();
        match self.login.strip_suffix(PROGRAM) {
            Some(program) => format!("https://{host}/apps/{program}"),
            None => format!("https://{host}/{}", self.login),
        }
    }
}

/// What people tell about themselves. Each can be missing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct About {
    /// Their name.
    pub name: Option<String>,
    /// A sentence about them.
    pub bio: Option<String>,
    /// Where they work.
    pub company: Option<String>,
    /// Where they live.
    pub place: Option<String>,
    /// How many people follow them.
    pub followers: Option<u64>,
    /// How many public repositories they have.
    pub repositories: Option<u64>,
}

impl About {
    pub(super) fn parse(answer: &serde_json::Value) -> Option<Self> {
        let answer = answer.as_object()?;
        let text = |key: &str| {
            let text = answer.get(key)?.as_str()?;
            // One line without anything that could turn the text around it.
            let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
            let line = shown(line.as_bytes(), LineEnds::Alike);
            let line: String = line.chars().take(300).collect();
            (!line.is_empty()).then_some(line)
        };
        let number = |key: &str| answer.get(key)?.as_u64();
        Some(Self {
            name: text("name"),
            bio: text("bio"),
            company: text("company"),
            place: text("location"),
            followers: number("followers"),
            repositories: number("public_repos"),
        })
    }
}
