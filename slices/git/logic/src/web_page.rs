//! [`WebPage`]: where a commit can be seen in a browser.

use onyx_jobs::Control;

use crate::os_bytes::os_string;
use crate::{CommitId, GitError, Read, Repository};

/// The page of a commit on a site that is known here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WebPage {
    /// The site.
    pub site: Site,
    /// The address, which never has a name or password in it.
    pub address: String,
}

/// Sites whose addresses are known.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Site {
    /// github.com
    GitHub,
    /// gitlab.com
    GitLab,
}

impl Site {
    /// How it calls itself.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::GitHub => "GitHub",
            Self::GitLab => "GitLab",
        }
    }
}

impl Repository {
    /// The page of a commit. `None` if no server has it as far as is known here, since the
    /// page would not exist, or if the site is not known. Blocks.
    ///
    /// # Errors
    ///
    /// As for [`status`](Self::status).
    pub fn web_page(&self, id: &CommitId, control: &Control) -> Result<Option<WebPage>, GitError> {
        let branch = self.read(&Read::ServersWith(id.clone()), control)?;
        let Some(branch) = branch.trim_ascii_end().strip_prefix(b"refs/remotes/") else {
            return Ok(None);
        };
        let servers = self.read(&Read::Servers, control)?;
        // The names of servers can have slashes too, so the longest one is right.
        let servers = servers.split(|byte| *byte == b'\n').filter(|server| {
            let rest = branch.strip_prefix(*server);
            !server.is_empty() && rest.is_some_and(|rest| rest.starts_with(b"/"))
        });
        let server = servers.max_by_key(|server| server.len());
        let Some(server) = server.and_then(os_string) else {
            return Ok(None);
        };
        let addresses = self.read(&Read::AddressOf(server), control)?;
        let addresses = String::from_utf8_lossy(&addresses);
        Ok(addresses.lines().find_map(|address| page(address, id)))
    }
}

/// Understands `https://github.com/a/b.git`, `ssh://git@github.com/a/b` and
/// `git@github.com:a/b.git`.
fn page(address: &str, id: &CommitId) -> Option<WebPage> {
    let (host, path) = match address.split_once("://") {
        Some(("https" | "http" | "ssh" | "git", rest)) => rest.split_once('/')?,
        Some(_) => return None,
        None => address.split_once(':')?,
    };
    // What stands before it can be a password.
    let host = host.rsplit_once('@').map_or(host, |(_, host)| host);
    let host = host.split_once(':').map_or(host, |(host, _)| host);
    let (site, between) = match host.to_ascii_lowercase().as_str() {
        "github.com" => (Site::GitHub, "commit"),
        "gitlab.com" => (Site::GitLab, "-/commit"),
        _ => return None,
    };
    let path = path.trim_matches('/');
    let path = path.strip_suffix(".git").unwrap_or(path);
    let is_plain = |part: &str| {
        let is_plain = |c: char| c.is_ascii_alphanumeric() || "-_.".contains(c);
        !part.is_empty() && part != "." && part != ".." && part.chars().all(is_plain)
    };
    if !path.contains('/') || !path.split('/').all(is_plain) {
        return None;
    }
    let host = host.to_ascii_lowercase();
    let address = format!("https://{host}/{path}/{between}/{}", id.as_str());
    Some(WebPage { site, address })
}

#[cfg(test)]
mod tests {
    use onyx_testkit::Repo;

    use super::*;
    use crate::Git;

    const ID: &str = "1111111111111111111111111111111111111111";

    #[test]
    fn addresses_of_known_sites_lead_to_a_page() {
        let id = CommitId::parse(ID.as_bytes()).unwrap();
        let found = |address| page(address, &id).map(|page| page.address);
        let wanted = Some(format!("https://github.com/ada/sums/commit/{ID}"));
        for address in [
            "https://github.com/ada/sums.git",
            "https://ada:secret@github.com/ada/sums",
            "git@github.com:ada/sums.git",
            "ssh://git@github.com:22/ada/sums.git/",
        ] {
            assert_eq!(found(address), wanted, "{address}");
        }
        let lab = Some(format!("https://gitlab.com/a/b/c/-/commit/{ID}"));
        assert_eq!(found("git@gitlab.com:a/b/c.git"), lab);
        for address in [
            "https://example.com/ada/sums",
            "https://github.com.example.com/ada/sums",
            "https://github.com/ada",
            "https://github.com/ada/../x",
            "https://github.com/ada/sums?x=1",
            "file:///github.com/ada/sums",
            "/home/ada/sums",
        ] {
            assert_eq!(found(address), None, "{address}");
        }
    }

    #[test]
    fn only_commits_on_a_server_have_a_page() {
        let repo = Repo::new();
        repo.write("a", "one\n");
        repo.commit("First");
        let address = "https://github.com/ada/sums";
        repo.git(&["remote", "add", "far/away", address]);
        repo.git(&["update-ref", "refs/remotes/far/away/main", "HEAD"]);
        repo.write("a", "two\n");
        repo.commit("Second");
        let git = Git::find().unwrap().with_users_settings(repo.settings());
        let control = Control::default();
        let repository = Repository::around(&repo.path(), &git, &control);
        let repository = repository.unwrap().unwrap();
        let page = |name| {
            let id = CommitId::parse(repo.git(&["rev-parse", name]).trim_ascii()).unwrap();
            repository.web_page(&id, &control).unwrap()
        };
        assert_eq!(page("HEAD~1").unwrap().site, Site::GitHub);
        assert_eq!(page("HEAD"), None);
    }
}
