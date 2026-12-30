//! How GitLab is asked. It does not say which account belongs to a commit, but it has a
//! picture for an address.

use serde_json::Value;

use super::web::{Miss, encoded, optional};
use super::{Account, Profile, Who};
use crate::Site;

const SITE: &str = "https://gitlab.com/";
/// GitLab takes the pictures from there of people who have none with it.
const GRAVATAR: &str = "https://secure.gravatar.com/avatar/";

pub(super) fn about(account: &Account) -> String {
    format!("{SITE}api/v4/users?username={}", encoded(account.login()))
}

pub(super) fn profile(
    who: &Who,
    load: impl Fn(&str) -> Result<Vec<u8>, Miss>,
) -> Result<Profile, Miss> {
    let email = who.email.to_lowercase();
    let account = hidden(&email);
    let address = match &account {
        Some(account) => about(account),
        None => format!("{SITE}api/v4/avatar?email={}&size=160", encoded(&email)),
    };
    let answer = optional(load(&address))?;
    let answer = answer.and_then(|answer| serde_json::from_slice::<Value>(&answer).ok());
    let picture = answer.as_ref().and_then(|answer| {
        let one = answer.get(0).unwrap_or(answer);
        picture(one.get("avatar_url")?.as_str()?)
    });
    let picture = match picture {
        Some(address) => optional(load(&address))?,
        None => None,
    };
    Ok(Profile {
        account,
        picture: picture.map(Into::into),
    })
}

/// People who hide their address have `123-ada@users.noreply.gitlab.com`.
fn hidden(email: &str) -> Option<Account> {
    let name = email.strip_suffix("@users.noreply.gitlab.com")?;
    let (_, login) = name.split_once('-')?;
    Account::parse(Site::GitLab, login)
}

/// Only addresses where pictures are expected. No patterns that stand for nobody.
fn picture(address: &str) -> Option<String> {
    if let Some(rest) = address.strip_prefix(GRAVATAR) {
        let hash = rest.split('?').next()?;
        let is_hash = hash.bytes().all(|byte| byte.is_ascii_hexdigit());
        return (is_hash && !hash.is_empty()).then(|| format!("{GRAVATAR}{hash}?s=160&d=404"));
    }
    let is_upload = address.starts_with(&format!("{SITE}uploads/"));
    is_upload.then(|| address.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_come_from_known_places() {
        let hash = "0123abcd";
        let gravatar = format!("{GRAVATAR}{hash}?s=160&d=identicon");
        let wanted = format!("{GRAVATAR}{hash}?s=160&d=404");
        assert_eq!(picture(&gravatar), Some(wanted));
        let upload = "https://gitlab.com/uploads/-/system/user/avatar/1/a.png";
        assert_eq!(picture(upload).as_deref(), Some(upload));
        for address in ["https://example.com/a.png", "file:///etc/passwd", GRAVATAR] {
            assert_eq!(picture(address), None, "{address}");
        }
        assert_eq!(
            hidden("1-ada@users.noreply.gitlab.com").unwrap().login(),
            "ada"
        );
    }
}
