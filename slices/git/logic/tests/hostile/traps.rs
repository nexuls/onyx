//! The repository with the traps.

use std::collections::BTreeSet;

use onyx_git::{CommitId, Git, Repository};
use onyx_jobs::Control;
use onyx_testkit::Repo;

/// Where traps leave their names.
const SPRUNG: &str = ".git/sprung";

pub(crate) struct Hostile {
    pub(crate) repo: Repo,
    pub(crate) merge: CommitId,
}

impl Hostile {
    pub(crate) fn new() -> Self {
        let repo = Repo::new();
        let attributes = "*.txt filter=a.b=c diff=d merge=m\n*.md filter=long diff=e\n";
        repo.write(".gitattributes", attributes);
        repo.write("a.txt", "one\n");
        repo.write("a.md", "one\n");
        repo.commit("First");
        repo.git(&["switch", "--quiet", "--create", "side"]);
        repo.write("a.txt", "two\n");
        repo.commit("Second");
        repo.git(&["switch", "--quiet", "main"]);
        repo.write("a.txt", "six\n");
        repo.commit("Third");
        // Both sides changed the line.
        assert!(!repo.try_git(&["merge", "side"]).status.success());
        repo.write("a.txt", "ten\n");
        repo.commit("Merge");
        let signed = sign(&repo);
        repo.git(&["update-ref", "refs/heads/main", signed.as_str()]);

        // A repository inside it, with settings of its own.
        repo.git(&["init", "--quiet", "module"]);
        repo.write("module/.gitattributes", "* filter=inner\n");
        repo.write("module/b.txt", "one\n");
        repo.git(&["-C", "module", "add", "--all"]);
        repo.git(&["-C", "module", "commit", "--quiet", "-m", "Inner"]);
        repo.git(&["-c", "advice.addEmbeddedRepo=false", "add", "module"]);
        repo.git(&["commit", "--quiet", "-m", "Module"]);

        // Sending and getting commits, with a server that is a folder.
        repo.git(&["init", "--quiet", "--bare", ".git/server"]);
        let server = repo.at(".git/server");
        repo.git(&["remote", "add", "origin", server.to_str().unwrap()]);
        repo.git(&["push", "--quiet", "--set-upstream", "origin", "main"]);

        let hostile = Self {
            repo,
            merge: signed,
        };
        hostile.set_traps();
        hostile
    }

    /// Creates a program that notes its name, then goes on with `lines`.
    fn trap(&self, name: &str, lines: &str) -> String {
        let file = format!(".git/{name}");
        let sprung = self.repo.at(SPRUNG);
        let note = format!("echo {name} >> '{}'\n{lines}", sprung.display());
        self.repo.script(&file, &note);
        self.repo.at(&file).to_str().unwrap().to_owned()
    }

    fn set_traps(&self) {
        let set = |name: &str, value: &str| _ = self.repo.git(&["config", name, value]);
        self.trap("hooks/post-index-change", "");
        self.trap("hooks/pre-commit", "");
        self.trap("hooks/pre-push", "");
        set("remote.origin.uploadpack", &self.trap("get", "exit 1"));
        set("remote.origin.receivepack", &self.trap("send", "exit 1"));
        set("core.fsmonitor", &self.trap("monitor", "exit 1"));
        set("filter.a.b=c.clean", &self.trap("clean", "cat"));
        set("filter.a.b=c.smudge", &self.trap("smudge", "cat"));
        set("filter.a.b=c.required", "true");
        // Such a program stays for many files. This one leaves at once.
        set("filter.long.process", &self.trap("process", "exit 1"));
        set("diff.external", &self.trap("external-diff", ""));
        set("diff.d.command", &self.trap("diff-command", ""));
        set("diff.e.textconv", &self.trap("textconv", "cat \"$1\""));
        set("merge.m.driver", &self.trap("merge-driver", "exit 1"));
        set("log.diffMerges", "remerge");
        set("log.showSignature", "true");
        set("gpg.program", &self.trap("signature", "exit 1"));
        // Settings can also come from a file that the repository includes.
        let inner = self.trap("included", "cat");
        self.repo.write(
            ".git/more",
            &format!("[filter \"late\"]\n\tclean = {inner}\n"),
        );
        set("include.path", "more");
        self.repo
            .write(".git/info/attributes", "c.bin filter=late\n");
        self.repo.write("c.bin", "one\n");
        self.repo.git(&["add", "c.bin"]);
        self.repo.git(&[
            "-C",
            "module",
            "config",
            "filter.inner.clean",
            &self.trap("module", "cat"),
        ]);
    }

    /// Changes files so that git has to look into them.
    pub(crate) fn touch(&self) {
        for (name, content) in [
            ("a.txt", "abc\n"),
            ("a.md", "abc\n"),
            ("c.bin", "abc\n"),
            ("module/b.txt", "abc\n"),
            ("new.txt", "abc\n"),
        ] {
            self.repo.write(name, content);
        }
        self.repo.write(SPRUNG, "");
    }

    pub(crate) fn sprung(&self) -> BTreeSet<String> {
        let names = std::fs::read_to_string(self.repo.at(SPRUNG)).unwrap();
        names.lines().map(ToOwned::to_owned).collect()
    }
}

/// A copy of the last commit with a signature that nobody can check.
fn sign(repo: &Repo) -> CommitId {
    let commit = String::from_utf8(repo.git(&["cat-file", "commit", "HEAD"])).unwrap();
    let signature = "gpgsig -----BEGIN PGP SIGNATURE-----\n \n abc\n -----END PGP SIGNATURE-----";
    let signed = commit.replacen("\n\n", &format!("\n{signature}\n\n"), 1);
    repo.write(".git/signed", &signed);
    let file = repo.at(".git/signed");
    let id = repo.git(&["hash-object", "-t", "commit", "-w", file.to_str().unwrap()]);
    CommitId::parse(id.trim_ascii()).unwrap()
}

pub(crate) fn around(hostile: &Hostile) -> Repository {
    let git = Git::find().unwrap();
    let git = git.with_users_settings(hostile.repo.settings());
    let found = Repository::around(&hostile.repo.path(), &git, &Control::default());
    found.unwrap().unwrap()
}
