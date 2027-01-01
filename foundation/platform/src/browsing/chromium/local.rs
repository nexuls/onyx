//! Gives pages of this computer their files.
//!
//! Chromium knows no address of our own, but it asks us before it loads anything from one
//! below `onyx.localhost`. That name leads nowhere else, whatever happens. The first part of
//! an address is the name of a folder, which nobody can guess.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};

use super::pilot::Pilot;
use crate::browsing::{Denied, News, Piece, Site, TabId, Target};

/// All such addresses.
pub(super) const ALL: &str = "http://*.onyx.localhost/*";

const END: &str = ".onyx.localhost";

fn split(address: &str) -> Option<(&str, &str)> {
    let rest = address.strip_prefix("http://")?;
    let (host, way) = rest.split_at(rest.find('/')?);
    Some((host.strip_suffix(END)?, way))
}

/// Whether this is such an address.
pub(super) fn is_local(address: &str) -> bool {
    split(address).is_some()
}

impl Pilot {
    pub(super) fn local_address(&mut self, site: &Site) -> String {
        let known = self.sites.iter().find(|(_, other)| other.is_beside(site));
        let name = known.map_or_else(random_name, |(name, _)| name.clone());
        let address = format!("http://{name}{END}{}", site.way());
        if self.sites.iter().all(|(other, _)| *other != name) {
            self.sites.push((name, site.clone()));
        }
        address
    }

    pub(super) fn target_at(&self, address: &str) -> Target {
        let page = split(address).and_then(|(name, way)| {
            let (_, site) = self.sites.iter().find(|(other, _)| other == name)?;
            Some(Target::Page(site.at(way)))
        });
        page.unwrap_or_else(|| Target::Web(address.to_owned()))
    }

    /// A page asks for a file, and waits.
    pub(super) fn answer_request(&mut self, id: TabId, session: &str, asked: &Value) {
        let request = &asked["requestId"];
        let address = asked["request"]["url"].as_str().unwrap_or_default();
        let (name, way) = split(address).unwrap_or_default();
        let headers = asked["request"]["headers"].as_object();
        let range = headers.and_then(|all| {
            let mut all = all.iter();
            let range = all.find(|(name, _)| name.eq_ignore_ascii_case("range"));
            range.and_then(|(_, value)| value.as_str())
        });
        let read = if self.may_ask(id, asked, address) {
            let site = self.sites.iter().find(|(other, _)| other == name);
            let site = site.ok_or(Denied::Missing);
            site.and_then(|(_, site)| site.read(way, range))
        } else {
            Err(Denied::Forbidden)
        };
        match read {
            Ok(piece) => {
                self.send(
                    Some(session),
                    "Fetch.fulfillRequest",
                    answer(request, &piece),
                );
            }
            Err(denied) => {
                if denied == Denied::Forbidden {
                    self.tell(id, News::Kept(way.to_owned()));
                }
                let why = match denied {
                    Denied::Missing => "AddressUnreachable",
                    // The page stays where it is, without an error in its place.
                    Denied::Forbidden => "Aborted",
                };
                let with = json!({ "requestId": request, "errorReason": why });
                self.send(Some(session), "Fetch.failRequest", with);
            }
        }
    }

    /// Only pages of the user have such files, and only the user leads from a website to
    /// such a page.
    fn may_ask(&mut self, id: TabId, asked: &Value, address: &str) -> bool {
        let Some(tab) = self.tabs.get_mut(&id) else {
            return false;
        };
        let is_page = asked["resourceType"] == "Document" && asked["frameId"] == tab.page.as_str();
        if !is_page {
            return is_local(&tab.address);
        }
        let allowed = tab.ours || is_local(&tab.address);
        if allowed {
            address.clone_into(&mut tab.address);
        }
        allowed
    }
}

fn answer(request: &Value, piece: &Piece) -> Value {
    let header = |name: &str, value: &str| json!({ "name": name, "value": value });
    let mut headers = vec![
        header("Content-Type", piece.kind),
        header("Accept-Ranges", "bytes"),
        // A page that was changed shall be new after loading it again.
        header("Cache-Control", "no-store"),
    ];
    if let Some((first, whole)) = piece.part {
        let last = first + piece.bytes.len().saturating_sub(1) as u64;
        headers.push(header(
            "Content-Range",
            &format!("bytes {first}-{last}/{whole}"),
        ));
    }
    json!({
        "requestId": request,
        "responseCode": if piece.part.is_some() { 206 } else { 200 },
        "responseHeaders": headers,
        "body": STANDARD.encode(&piece.bytes),
    })
}

fn random_name() -> String {
    use std::hash::{BuildHasher as _, RandomState};
    // Each has new keys from the system.
    let part = || RandomState::new().hash_one(std::process::id());
    format!("{:016x}{:016x}", part(), part())
}
