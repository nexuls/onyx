//! Every address on the internet that Onyx knows by itself. **Change them here,** and build
//! again. Everybody can read them in the program, so there must be no secrets.
//!
//! Two other files name the same places and cannot read this one: the meeting point is
//! deployed by `web/meeting/wrangler.jsonc`, and the installer for Windows shows the page of
//! the project, see `packaging/windows/onyx.iss`.

/// Where the guests of a talk meet, and get their page. `web/meeting` runs there. Users can
/// choose another one in the settings. If it is empty, they have to.
///
/// The variable `ONYX_MEETING_POINT` replaces it while building, which the bug hunt does.
pub const MEETING_POINT: &str = match option_env!("ONYX_MEETING_POINT") {
    Some(other) => other,
    None => "https://onyx.nexul.in",
};

/// They tell a computer its own address, so that host and guest find a direct way (STUN).
/// One is enough; the others are asked as well in case it is down.
pub const DIRECT_WAY: [&str; 2] = ["stun.cloudflare.com:3478", "stun.l.google.com:19302"];

/// The page with all releases. New versions are loaded from below it.
pub const RELEASES: &str = "https://github.com/nexuls/onyx/releases";

/// The same releases as a list for programs, the last first. The number says how many: with
/// more tests than that in a row, nobody would hear of the last finished version.
pub const RELEASE_LIST: &str = "https://api.github.com/repos/nexuls/onyx/releases?per_page=50";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_goes_over_the_network_unencrypted() {
        for link in [RELEASES, RELEASE_LIST] {
            assert!(
                link.starts_with("https://") && !link.ends_with('/'),
                "{link}"
            );
        }
        assert!(MEETING_POINT.is_empty() || MEETING_POINT.starts_with("https://"));
        assert!(DIRECT_WAY.iter().all(|server| server.contains(':')));
    }
}
