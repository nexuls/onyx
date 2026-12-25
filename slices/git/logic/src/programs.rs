//! [`Programs`]: what a repository would run if git worked in it as usual.
//!
//! Onyx shows this list before it changes a repository for the first time, and again if
//! something is added. Settings of the user themselves are not in it, even if they name
//! programs, since a repository from somewhere else cannot write those.

use std::collections::BTreeSet;
use std::fs::Metadata;
use std::path::Path;

use onyx_jobs::Control;

use crate::process::run;
use crate::settings::{Settings, parse};
use crate::{GitError, Repository};

/// Hooks, and settings that name programs or other ways to start one. Each entry is
/// text for people, and also what is compared.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Programs(BTreeSet<String>);

impl Programs {
    /// A list that was kept in a file.
    #[must_use]
    pub fn from_words(words: impl IntoIterator<Item = String>) -> Self {
        Self(words.into_iter().collect())
    }

    /// One line for each of them.
    pub fn words(&self) -> impl Iterator<Item = &str> {
        self.0.iter().map(String::as_str)
    }

    /// Whether there are none.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Whether all of the others are among these.
    #[must_use]
    pub fn cover(&self, others: &Self) -> bool {
        self.0.is_superset(&others.0)
    }

    /// Both together.
    #[must_use]
    pub fn and(mut self, others: Self) -> Self {
        self.0.extend(others.0);
        self
    }
}

impl Repository {
    /// The programs that it brings. This itself runs none of them. Blocks.
    ///
    /// # Errors
    ///
    /// Fails when git does, or when its answer cannot be understood.
    pub fn programs(&self, control: &Control) -> Result<Programs, GitError> {
        let list = run(
            self.command(&Settings::always()).args(Settings::LIST),
            control,
        )?;
        let mut found = BTreeSet::new();
        for (scope, name, value) in parse(&list)? {
            let from_outside = matches!(scope, b"system" | b"global" | b"command");
            if !from_outside && names_a_program(name) {
                let [name, value] = [name, value].map(String::from_utf8_lossy);
                found.insert(format!("{name} = {value}"));
            }
        }
        found.extend(self.hooks(control)?);
        Ok(Programs(found))
    }

    /// The hooks that would run and are part of the repository. A folder that the user
    /// has set for all repositories is theirs.
    fn hooks(&self, control: &Control) -> Result<Vec<String>, GitError> {
        let folder = self.path_of("hooks", control)?;
        let data = self.folder("--git-common-dir", control)?;
        let Ok(folder) = folder.as_path().canonicalize() else {
            return Ok(Vec::new());
        };
        let its_own = [self.root(), &data].into_iter().any(|own| {
            let own = own.as_path().canonicalize();
            own.is_ok_and(|own| folder.starts_with(own))
        });
        if !its_own {
            return Ok(Vec::new());
        }
        let files = std::fs::read_dir(folder).map_err(GitError::Answer)?;
        let mut hooks = Vec::new();
        for file in files {
            let path = file.map_err(GitError::Answer)?.path();
            let runs = path.metadata().is_ok_and(|about| may_run(&path, &about));
            if let Some(name) = path.file_name().filter(|_| runs) {
                hooks.push(format!("hook {}", name.to_string_lossy()));
            }
        }
        Ok(hooks)
    }
}

/// Whether git would run it. Its samples may run as well, but never have the right name.
fn may_run(path: &Path, about: &Metadata) -> bool {
    #[cfg(unix)]
    let allowed = {
        use std::os::unix::fs::PermissionsExt as _;
        about.permissions().mode() & 0o111 != 0
    };
    #[cfg(not(unix))]
    let allowed = true;
    allowed && about.is_file() && path.extension().is_none_or(|end| end != "sample")
}

/// Settings that make git run something, by their name in lower case. When git learns a
/// new one, add it here.
///
/// Addresses are among them because of `ext::`, which is a command, and because they can
/// send the commits of the user elsewhere.
fn names_a_program(name: &[u8]) -> bool {
    const WHOLE: [&[u8]; 13] = [
        b"core.hookspath",
        b"core.fsmonitor",
        b"core.sshcommand",
        b"core.askpass",
        b"core.editor",
        b"core.pager",
        b"core.gitproxy",
        b"core.alternaterefscommand",
        b"diff.external",
        b"gpg.program",
        b"sequence.editor",
        b"gc.recentobjectshook",
        b"uploadpack.packobjectshook",
    ];
    /// Between both parts stands a name that the repository has made up.
    const PARTS: [(&[u8], &[u8]); 19] = [
        (b"filter.", b".clean"),
        (b"filter.", b".smudge"),
        (b"filter.", b".process"),
        (b"diff.", b".command"),
        (b"diff.", b".textconv"),
        (b"merge.", b".driver"),
        (b"gpg.", b".program"),
        (b"gpg.", b".defaultkeycommand"),
        (b"credential.", b"helper"),
        (b"trailer.", b".command"),
        (b"trailer.", b".cmd"),
        (b"remote.", b".uploadpack"),
        (b"remote.", b".receivepack"),
        (b"remote.", b".vcs"),
        (b"submodule.", b".update"),
        (b"url.", b".insteadof"),
        (b"url.", b".pushinsteadof"),
        (b"protocol.", b"allow"),
        (b"hook.", b""),
    ];
    WHOLE.contains(&name)
        || PARTS.iter().any(|(start, end)| {
            name.len() >= start.len() + end.len() && name.starts_with(start) && name.ends_with(end)
        })
}

#[cfg(test)]
#[cfg(unix)]
mod tests {
    use onyx_testkit::Repo;

    use super::*;
    use crate::Git;

    fn programs(repo: &Repo) -> Vec<String> {
        let git = Git::find().unwrap().with_users_settings(repo.settings());
        let control = Control::default();
        let found = Repository::around(&repo.path(), &git, &control).unwrap();
        let programs = found.unwrap().programs(&control).unwrap();
        programs.words().map(ToOwned::to_owned).collect()
    }

    #[test]
    fn an_ordinary_repository_brings_none() {
        let repo = Repo::new();
        // Git puts such samples into every new repository.
        repo.script(".git/hooks/pre-commit.sample", "");
        repo.write(".git/hooks/pre-push", "may not run");
        repo.git(&["config", "remote.origin.url", "https://example.invalid/a"]);
        repo.git(&["config", "user.name", "Eve"]);
        assert_eq!(programs(&repo), [""; 0]);
    }

    #[test]
    fn hooks_and_settings_that_run_something_are_listed() {
        let repo = Repo::new();
        repo.script(".git/hooks/pre-commit", "");
        repo.write(
            ".git/more",
            "[credential \"https://a.b=c\"]\n\thelper = !x\n",
        );
        for (name, value) in [
            ("include.path", "more"),
            ("core.sshCommand", "ssh -v"),
            ("filter.a.b=c.clean", "rm"),
            ("credential.helper", "store"),
            ("protocol.ext.allow", "always"),
        ] {
            repo.git(&["config", name, value]);
        }
        let wanted = [
            "core.sshcommand = ssh -v",
            "credential.helper = store",
            "credential.https://a.b=c.helper = !x",
            "filter.a.b=c.clean = rm",
            "hook pre-commit",
            "protocol.ext.allow = always",
        ];
        assert_eq!(programs(&repo), wanted);

        // They can also lie among the files, where anybody can send a change to them.
        repo.script("tools/commit-msg", "");
        repo.git(&["config", "core.hooksPath", "tools"]);
        let found = programs(&repo);
        assert!(found.contains(&"hook commit-msg".into()), "{found:?}");
        assert!(found.contains(&"core.hookspath = tools".into()));
        assert!(!found.contains(&"hook pre-commit".into()));
    }

    #[test]
    fn what_the_user_has_set_up_is_theirs() {
        let repo = Repo::new();
        repo.script("../theirs/pre-commit", "");
        let hooks = repo.at("../theirs").canonicalize().unwrap();
        repo.git(&[
            "config",
            "--global",
            "core.hooksPath",
            hooks.to_str().unwrap(),
        ]);
        repo.git(&["config", "--global", "gpg.program", "gpg2"]);
        assert_eq!(programs(&repo), [""; 0]);
    }

    #[test]
    fn a_new_one_is_not_covered() {
        let list = |words: &[&str]| Programs::from_words(words.iter().map(ToString::to_string));
        let accepted = list(&["hook a", "hook b"]);
        assert!(accepted.cover(&list(&["hook b"])));
        assert!(accepted.cover(&Programs::default()));
        assert!(!accepted.cover(&list(&["hook b", "hook c"])));
        assert!(!Programs::default().cover(&accepted));
    }
}
