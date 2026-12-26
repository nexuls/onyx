//! [`Line`]: what stands in the list, for what was typed.

use onyx_git::{Branch, BranchName, Branches, RemoteBranch, Tag};

/// A line of the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Line {
    /// Above so many of a kind.
    Heading(&'static str, usize),
    /// A branch that can be made.
    New(BranchName),
    Branch(Branch),
    Remote(RemoteBranch),
    Tag(Tag),
}

/// Everything whose name has all the words in it, in any case. What was typed is offered as
/// a new branch if it can be the name of one, and is not.
pub(super) fn lines(branches: &Branches, typed: &str) -> Vec<Line> {
    let typed = typed.trim();
    let search = typed.to_lowercase();
    let fits = |name: &BranchName| {
        let name = name.to_string().to_lowercase();
        search.split_whitespace().all(|word| name.contains(word))
    };
    let mut lines = Vec::new();
    let new = BranchName::parse(typed).ok();
    let new = new.filter(|new| branches.local.iter().all(|branch| branch.name != *new));

    let local = branches.local.iter().filter(|branch| fits(&branch.name));
    let local: Vec<_> = local.cloned().map(Line::Branch).collect();
    let remote = branches.remote.iter().filter(|remote| fits(&remote.whole));
    let remote: Vec<_> = remote.cloned().map(Line::Remote).collect();
    let tags = branches.tags.iter().filter(|tag| fits(&tag.name));
    let tags: Vec<_> = tags.cloned().map(Line::Tag).collect();

    // Whoever types a part of a name wants that branch, and it is at the top.
    let nothing_else = local.is_empty() && remote.is_empty();
    let new = new.map(Line::New);
    if nothing_else {
        lines.extend(new.clone());
    }
    let kinds = [("Branches", local), ("On servers", remote), ("Tags", tags)];
    for (title, kind) in kinds {
        if !kind.is_empty() {
            lines.push(Line::Heading(title, kind.len()));
            lines.extend(kind);
        }
    }
    if !nothing_else {
        lines.extend(new);
    }
    lines
}

#[cfg(test)]
mod tests {
    use std::time::SystemTime;

    use onyx_git::{CommitId, Place};

    use super::*;

    fn name(text: &str) -> BranchName {
        BranchName::parse(text).unwrap()
    }

    fn branches() -> Branches {
        let time = SystemTime::UNIX_EPOCH;
        let branch = |text| Branch {
            name: name(text),
            tip: CommitId::parse([b'1'; 40]).unwrap(),
            time,
            upstream: None,
            place: Place::Free,
        };
        let remote = RemoteBranch {
            whole: name("origin/feat/c"),
            name: name("feat/c"),
            time,
        };
        let tag = Tag {
            name: name("v1"),
            time,
        };
        Branches {
            local: ["main", "feat/a", "feat/b"].map(branch).into(),
            remote: vec![remote],
            tags: vec![tag],
        }
    }

    fn shown(typed: &str) -> Vec<String> {
        let line = |line: &Line| match line {
            Line::Heading(title, count) => format!("{title} {count}"),
            Line::New(name) => format!("+{name}"),
            Line::Branch(branch) => branch.name.to_string(),
            Line::Remote(remote) => remote.whole.to_string(),
            Line::Tag(tag) => tag.name.to_string(),
        };
        lines(&branches(), typed).iter().map(line).collect()
    }

    #[test]
    fn a_search_narrows_every_kind() {
        let all = [
            "Branches 3",
            "main",
            "feat/a",
            "feat/b",
            "On servers 1",
            "origin/feat/c",
            "Tags 1",
            "v1",
        ];
        assert_eq!(shown(""), all);
        // What is there comes first, but it can be made as well.
        assert_eq!(shown("MAI"), ["Branches 1", "main", "+MAI"]);
        assert_eq!(shown("main"), ["Branches 1", "main"]);
        let two_words = ["Branches 1", "feat/b"];
        assert_eq!(shown("b feat"), two_words);
    }

    #[test]
    fn a_new_name_is_offered_first_if_nothing_fits() {
        assert_eq!(shown("fix/words"), ["+fix/words"]);
        // Tags are no reason against a branch.
        assert_eq!(shown("v1"), ["+v1", "Tags 1", "v1"]);
        assert_eq!(shown("not a name"), [] as [&str; 0]);
    }
}
