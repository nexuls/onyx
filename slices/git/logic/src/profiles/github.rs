//! How GitHub is asked.
//!
//! Without a login it answers sixty questions an hour, so each has to bring much: a page of
//! commits tells the accounts of everybody in it. Pictures are not counted.

use std::collections::HashMap;
use std::sync::MutexGuard;

use serde_json::Value;

use super::web::{Miss, encoded, optional};
use super::{Account, Profile, Who};
use crate::{Project, Site};

/// The pictures of all accounts are there.
const PICTURES: &str = "https://avatars.githubusercontent.com/";
/// Wide enough for the largest place, on a screen with two pixels for each.
const WIDTH: &str = "160";
/// So many people are looked for by a commit of theirs. The rest of the hour is for others.
const MOST: usize = 25;

/// What GitHub has told about the people of a repository.
#[derive(Debug, Default)]
pub(super) struct Known {
    /// By address. With where the picture is.
    accounts: HashMap<String, (Account, String)>,
    has_page: bool,
    /// How many single commits were asked for.
    asked: usize,
    /// What it answers for addresses that nobody has.
    nobody: Option<Vec<u8>>,
}

pub(super) fn about(account: &Account) -> String {
    format!("https://api.github.com/users/{}", encoded(account.login()))
}

pub(super) fn profile(
    project: &Project,
    who: &Who,
    mut known: MutexGuard<Known>,
    load: impl Fn(&str) -> Result<Vec<u8>, Miss>,
) -> Result<Profile, Miss> {
    let email = who.email.to_lowercase();
    let mut found = hidden(&email).or_else(|| known.accounts.get(&email).cloned());
    let commits = format!("https://api.github.com/repos/{}/commits", project.path());
    if found.is_none() && !known.has_page {
        let page = optional(load(&format!("{commits}?per_page=100")))?;
        known.has_page = true;
        match page {
            Some(page) => known.learn(&page),
            // It is private, or this hour is used up.
            None => known.asked = MOST,
        }
        found = known.accounts.get(&email).cloned();
    }
    if found.is_none()
        && known.asked < MOST
        && let Some(id) = &who.commit
    {
        known.asked += 1;
        if let Some(commit) = optional(load(&format!("{commits}/{}", id.as_str())))? {
            known.learn(&commit);
            found = known.accounts.get(&email).cloned();
        }
    }
    let (account, picture) = found.map_or((None, None), |(account, picture)| {
        (Some(account), Some(picture))
    });
    if let Some(address) = picture {
        // Pictures can be loaded at the same time.
        drop(known);
        let picture = optional(load(&address))?.map(Into::into);
        return Ok(Profile { account, picture });
    }
    let by_email = |email: &str| format!("{PICTURES}u/e?email={}&s={WIDTH}", encoded(email));
    if known.nobody.is_none() {
        known.nobody = optional(load(&by_email("nobody@example.invalid")))?;
    }
    let nobody = known.nobody.clone();
    drop(known);
    // Without it, everybody without an account would get the same picture.
    let picture = match nobody {
        Some(nobody) => optional(load(&by_email(&email)))?.filter(|picture| *picture != nobody),
        None => None,
    };
    Ok(Profile {
        account,
        picture: picture.map(Into::into),
    })
}

/// People who hide their address have one with their account in it:
/// `123+ada@users.noreply.github.com`, or without the number if it is old.
fn hidden(email: &str) -> Option<(Account, String)> {
    let name = email.strip_suffix("@users.noreply.github.com")?;
    let (id, login) = name.split_once('+').unwrap_or(("", name));
    let account = Account::parse(Site::GitHub, login)?;
    let is_id = !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_digit());
    let picture = if is_id {
        format!("{PICTURES}u/{id}?s={WIDTH}")
    } else {
        format!("https://github.com/{}.png?size={WIDTH}", encoded(login))
    };
    Some((account, picture))
}

impl Known {
    /// Takes the accounts from a commit, or from a list of them.
    fn learn(&mut self, answer: &[u8]) {
        let Ok(answer) = serde_json::from_slice::<Value>(answer) else {
            return;
        };
        let one = std::slice::from_ref(&answer);
        for commit in answer.as_array().map_or(one, Vec::as_slice) {
            for role in ["author", "committer"] {
                let text = |path: &str| commit.pointer(path).and_then(Value::as_str);
                let account = text(&format!("/{role}/login"));
                let account = account.and_then(|login| Account::parse(Site::GitHub, login));
                let picture = text(&format!("/{role}/avatar_url"));
                let picture = picture.filter(|address| address.starts_with(PICTURES));
                let email = text(&format!("/commit/{role}/email"));
                if let (Some(account), Some(picture), Some(email)) = (account, picture, email) {
                    let and = if picture.contains('?') { '&' } else { '?' };
                    let picture = format!("{picture}{and}s={WIDTH}");
                    self.accounts
                        .entry(email.to_lowercase())
                        .or_insert((account, picture));
                }
            }
        }
    }
}
