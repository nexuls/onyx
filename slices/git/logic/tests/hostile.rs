//! A repository with a trap at every place where git is known to run a program that
//! the repository names. Reading must not spring any of them.
//!
//! Each trap has to spring for an ordinary git first. Otherwise a mistake in a trap
//! would look like safety: git runs a content filter only if a file has a new time
//! but its old size, for example.
//!
//! When a new way becomes known, add it here before closing it.
#![cfg(unix)]
#![allow(clippy::unwrap_used, reason = "helpers of tests fail loudly")]

use std::collections::BTreeSet;

use onyx_git::{CommitId, Git, HistoryOf, Read, RepoPath, Repository};
use onyx_jobs::Control;
use onyx_testkit::Repo;

/// Where traps leave their names.
const SPRUNG: &str = ".git/sprung";

struct Hostile {
    repo: Repo,
    merge: CommitId,
}

impl Hostile {
    fn new() -> Self {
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
    fn touch(&self) {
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

    fn sprung(&self) -> BTreeSet<String> {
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

#[test]
fn reading_a_hostile_repository_runs_nothing_of_it() {
    let hostile = Hostile::new();
    let merge = hostile.merge.as_str();
    let mut sprung = BTreeSet::new();
    let ordinary: [&[&str]; 6] = [
        &["status"],
        &["diff"],
        &["diff", "--no-ext-diff"],
        &["log", "--patch"],
        &["log", "--patch", "--diff-merges=on"],
        &["show", merge],
    ];
    for command in ordinary {
        hostile.touch();
        // Some of the traps make git fail, but only after they have sprung.
        let _ = hostile.repo.try_git(command);
        sprung.extend(hostile.sprung());
    }
    let all = [
        "clean",
        "diff-command",
        "external-diff",
        "hooks/post-index-change",
        "included",
        "merge-driver",
        "module",
        "monitor",
        "process",
        "signature",
        "smudge",
        "textconv",
    ];
    assert_eq!(
        sprung,
        all.map(ToOwned::to_owned).into(),
        "a trap is broken"
    );

    let git = Git::find()
        .unwrap()
        .with_users_settings(hostile.repo.settings());
    let control = Control::default();
    let path = |path: &str| RepoPath::parse(path).unwrap();
    let questions = [
        Read::Status,
        Read::KnownFiles,
        Read::NewFolders,
        Read::NewFiles,
        Read::References,
        Read::Unstaged,
        Read::Staged,
        Read::History(HistoryOf::AllBranches),
        Read::History(HistoryOf::CurrentBranch),
        Read::History(HistoryOf::Folder(path("module"))),
        Read::History(HistoryOf::File(path("a.txt"))),
        Read::Commit(hostile.merge.clone()),
        Read::Details(hostile.merge.clone()),
    ];
    for question in questions {
        hostile.touch();
        let repository = Repository::around(&hostile.repo.path(), &git, &control).unwrap();
        let repository = repository.unwrap();
        let answer = repository.read(&question, &control).unwrap();
        assert!(repository.status(&control).unwrap().changes.len() > 1);
        assert!(!answer.is_empty(), "{question:?}");
        assert_eq!(hostile.sprung(), BTreeSet::new(), "{question:?}");
    }
}

#[test]
fn missing_objects_are_not_fetched() {
    let origin = Repo::new();
    origin.write("a.txt", "one\n");
    origin.commit("First");
    origin.write("a.txt", "two\n");
    origin.commit("Second");
    origin.git(&["config", "uploadpack.allowFilter", "true"]);
    let url = format!("file://{}", origin.path().as_path().display());

    let repo = Repo::new();
    let sprung = repo.at("sprung");
    repo.script(
        "fetch",
        &format!(
            "echo fetch >> '{}'\nexec git-upload-pack \"$@\"",
            sprung.display()
        ),
    );
    for name in ["first", "second"] {
        repo.git(&[
            "clone",
            "--quiet",
            "--no-checkout",
            "--filter=blob:none",
            &url,
            name,
        ]);
        let program = repo.at("fetch");
        let program = program.to_str().unwrap();
        repo.git(&["-C", name, "config", "remote.origin.uploadpack", program]);
    }
    let id = origin.git(&["rev-parse", "HEAD"]);
    let id = CommitId::parse(id.trim_ascii()).unwrap();

    // The trap works.
    repo.git(&["-C", "first", "show", id.as_str()]);
    assert!(sprung.exists());
    std::fs::OpenOptions::new()
        .write(true)
        .truncate(true)
        .open(&sprung)
        .unwrap();

    let git = Git::find().unwrap().with_users_settings(repo.settings());
    let control = Control::default();
    let folder = onyx_core::AbsPath::parse(repo.at("second")).unwrap();
    let second = Repository::around(&folder, &git, &control)
        .unwrap()
        .unwrap();
    assert!(second.read(&Read::Commit(id), &control).is_err());
    assert_eq!(std::fs::read(&sprung).unwrap(), b"");
}

#[test]
fn filters_of_the_user_still_work() {
    let repo = Repo::new();
    repo.write(".gitattributes", "*.txt filter=upper\n");
    repo.write("a.txt", "ONE\n");
    repo.commit("First");
    let settings = std::fs::read_to_string(repo.settings().as_path()).unwrap();
    let settings = settings + "[filter \"upper\"]\n\tclean = tr a-z A-Z\n";
    repo.write("../settings", &settings);
    // The repository tries to replace the program of the user.
    repo.git(&["config", "filter.upper.clean", "echo replaced"]);
    repo.write("a.txt", "one\n");

    let git = Git::find().unwrap().with_users_settings(repo.settings());
    let control = Control::default();
    let repository = Repository::around(&repo.path(), &git, &control)
        .unwrap()
        .unwrap();
    let diff = repository.read(&Read::Unstaged, &control).unwrap();
    assert_eq!(String::from_utf8(diff).unwrap(), "");
}
