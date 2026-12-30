//! [`Kept`]: the profiles that were loaded lately, in the cache of the user. A site would
//! soon refuse to answer if each start asked again.

use std::fs;
use std::time::Duration;

use onyx_core::{AbsPath, EntryName};
use onyx_fs::own_file::{save_cached, tidy_cached};
use serde_json::{Value, json};

use super::web::encoded;
use super::{Account, Profile};
use crate::Site;

const DAY: Duration = Duration::from_hours(24);
/// People change their picture now and then.
const KNOWN: Duration = DAY.saturating_mul(7);
/// Somebody who is not known may be known tomorrow.
const UNKNOWN: Duration = DAY;
/// What nobody has asked for since then is removed.
const OLD: Duration = DAY.saturating_mul(60);
/// All pictures of a site together, which are some thousands.
const MOST: u64 = 64 * 1024 * 1024;

const PICTURE: &str = "picture";

/// A folder with profiles, or nothing if the user has no cache.
#[derive(Debug)]
pub(super) struct Kept(Option<AbsPath>);

impl Kept {
    pub(super) fn new(cache: Option<&AbsPath>) -> Self {
        Self(cache.and_then(|cache| below(cache, "profiles")))
    }

    fn folder(&self, site: Site) -> Option<AbsPath> {
        below(self.0.as_ref()?, site.host())
    }

    fn place(&self, site: Site, name: &str) -> Option<AbsPath> {
        below(&self.folder(site)?, name)
    }

    pub(super) fn profile(&self, site: Site, email: &str) -> Option<Profile> {
        let name = name(email);
        let place = self.place(site, &format!("{name}.json"))?;
        let age = age(&place)?;
        let kept: Value = serde_json::from_slice(&fs::read(place.as_path()).ok()?).ok()?;
        let account = kept.get("login").and_then(Value::as_str);
        let account = account.and_then(|login| Account::parse(site, login));
        let picture = if kept.get(PICTURE).and_then(Value::as_bool)? {
            let place = self.place(site, &format!("{name}.{PICTURE}"))?;
            Some(fs::read(place.as_path()).ok()?)
        } else {
            None
        };
        let is_known = account.is_some() && picture.is_some();
        let lasts = if is_known { KNOWN } else { UNKNOWN };
        (age < lasts).then(|| Profile {
            account,
            picture: picture.map(Into::into),
        })
    }

    pub(super) fn keep_profile(&self, site: Site, email: &str, profile: &Profile) {
        let name = name(email);
        if let Some(picture) = &profile.picture {
            self.keep(site, &format!("{name}.{PICTURE}"), picture);
        }
        let login = profile.account.as_ref().map(Account::login);
        let kept = json!({"login": login, PICTURE: profile.picture.is_some()});
        self.keep(site, &format!("{name}.json"), kept.to_string().as_bytes());
    }

    /// The answer of the site, as it was.
    pub(super) fn about(&self, account: &Account) -> Option<Vec<u8>> {
        let place = self.place(account.site, &about(account))?;
        (age(&place)? < KNOWN).then(|| fs::read(place.as_path()).ok())?
    }

    pub(super) fn keep_about(&self, account: &Account, answer: &[u8]) {
        self.keep(account.site, &about(account), answer);
    }

    fn keep(&self, site: Site, name: &str, content: &[u8]) {
        let Some(place) = self.place(site, name) else {
            return;
        };
        if let Err(error) = save_cached(&place, content) {
            log::debug!("could not keep a profile: {error}");
        }
    }

    /// Removes what is old.
    pub(super) fn tidy(&self) {
        for folder in [Site::GitHub, Site::GitLab].map(|site| self.folder(site)) {
            for ending in [PICTURE, "json"] {
                // There is none before the first profile.
                let _ = folder
                    .as_ref()
                    .map(|folder| tidy_cached(folder, ending, MOST, OLD));
            }
        }
    }
}

/// `None` for names that the system cannot have, such as very long ones.
fn below(folder: &AbsPath, name: &str) -> Option<AbsPath> {
    Some(folder.join(&EntryName::parse(name).ok()?))
}

/// Never one that means something else, such as `..` or `con`.
fn name(email: &str) -> String {
    format!("of-{}", encoded(&email.to_lowercase()))
}

fn about(account: &Account) -> String {
    format!("about-{}.json", encoded(account.login()))
}

/// How long ago a file was written. `None` if it is not there, or from the future.
fn age(place: &AbsPath) -> Option<Duration> {
    place
        .as_path()
        .metadata()
        .ok()?
        .modified()
        .ok()?
        .elapsed()
        .ok()
}
