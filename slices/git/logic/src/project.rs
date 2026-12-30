//! [`Project`]: where a repository is at home on the web.
//!
//! Only sites that are named here are known. A repository can name any server, and one from
//! an unpacked archive could name one that wants to hear who opens it.

use onyx_jobs::Control;

use crate::os_bytes::os_string;
use crate::{GitError, Read, Repository};

/// Sites whose addresses are known.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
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

    pub(crate) const fn host(self) -> &'static str {
        match self {
            Self::GitHub => "github.com",
            Self::GitLab => "gitlab.com",
        }
    }
}

/// A repository on such a site.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Project {
    /// The site.
    pub site: Site,
    /// At least two parts, each of plain letters.
    path: String,
}

impl Project {
    /// Understands `https://github.com/a/b.git`, `ssh://git@github.com/a/b` and
    /// `git@github.com:a/b.git`. `None` for everything that is not known here.
    pub(crate) fn parse(address: &str) -> Option<Self> {
        let (host, path) = match address.split_once("://") {
            Some(("https" | "http" | "ssh" | "git", rest)) => rest.split_once('/')?,
            Some(_) => return None,
            None => address.split_once(':')?,
        };
        // What stands before it can be a password.
        let host = host.rsplit_once('@').map_or(host, |(_, host)| host);
        let host = host.split_once(':').map_or(host, |(host, _)| host);
        let sites = [Site::GitHub, Site::GitLab];
        let site = sites
            .into_iter()
            .find(|site| host.eq_ignore_ascii_case(site.host()))?;
        let path = path.trim_matches('/');
        let path = path.strip_suffix(".git").unwrap_or(path);
        let is_plain = |part: &str| {
            let is_plain = |c: char| c.is_ascii_alphanumeric() || "-_.".contains(c);
            !part.is_empty() && part != "." && part != ".." && part.chars().all(is_plain)
        };
        let is_project = path.contains('/') && path.split('/').all(is_plain);
        is_project.then(|| Self {
            site,
            path: path.to_owned(),
        })
    }

    /// Who has it, and its name: `ada/sums`.
    #[must_use]
    pub fn path(&self) -> &str {
        &self.path
    }

    /// Its page, without a name or password.
    #[must_use]
    pub fn address(&self) -> String {
        format!("https://{}/{}", self.site.host(), self.path)
    }
}

impl Repository {
    /// Where it is at home: at `origin`, or else at any server that is known here. Blocks.
    ///
    /// # Errors
    ///
    /// As for [`status`](Self::status).
    pub fn project(&self, control: &Control) -> Result<Option<Project>, GitError> {
        let servers = self.read(&Read::Servers, control)?;
        let mut servers: Vec<_> = servers
            .split(|byte| *byte == b'\n')
            .filter(|server| !server.is_empty())
            .collect();
        servers.sort_by_key(|server| *server != b"origin");
        for server in servers.into_iter().filter_map(os_string) {
            let addresses = self.read(&Read::AddressOf(server), control)?;
            let addresses = String::from_utf8_lossy(&addresses);
            if let Some(project) = addresses.lines().find_map(Project::parse) {
                return Ok(Some(project));
            }
        }
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use onyx_testkit::Repo;

    use super::*;
    use crate::Git;

    #[test]
    fn origin_comes_before_other_servers() {
        let repo = Repo::new();
        let control = Control::default();
        let git = Git::find().unwrap().with_users_settings(repo.settings());
        let repository = Repository::around(&repo.path(), &git, &control);
        let repository = repository.unwrap().unwrap();
        let path = || {
            let project = repository.project(&control).unwrap();
            project.map(|project| project.address())
        };
        assert_eq!(path(), None);
        repo.git(&["remote", "add", "a", "git@gitlab.com:ada/copy.git"]);
        assert_eq!(path().unwrap(), "https://gitlab.com/ada/copy");
        repo.git(&["remote", "add", "origin", "https://x:y@GitHub.com/ada/sums"]);
        assert_eq!(path().unwrap(), "https://github.com/ada/sums");
    }
}
