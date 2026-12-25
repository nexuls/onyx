# M4: Git

**Goal:** everyday work with git, as good as in a git client, without leaving the window.
**Features:** GIT-01 to GIT-14

**Status:** started on 2026-12-26. Rests on [0011](../decisions/0011-installed-git.md).

## Exit criteria

- [ ] In a real repository with merges, the graph shows the same parents and branches as `git log --graph`
- [ ] A commit is opened in Onyx and in Geode, each in its own layout
- [ ] Part of a file is staged and committed, with the hooks and signing of the user
- [ ] That commit is pushed, and a change of someone else is pulled
- [ ] A branch is made, switched to, and switched back from
- [ ] Walking through a hostile repository runs none of its programs
- [ ] A listing appears as fast inside a large repository as outside of one

## How it looks

The two modes share all logic and the parts that draw a diff and the graph. Only the arrangement differs.

### Onyx, the explorer

- Changed files carry a mark, and the status line names the branch. Pressing the branch opens the **git tab** of the repository: changes and the commit box above, the graph below.
- Current changes, or a commit, open in **one tab with all files below each other**, as on GitHub. Each file has a heading that folds it and stays in view while its diff scrolls. A commit has its message, author and numbers at the top.

```text
┌ src ┬ a1b2c3 Sort names ┐
│ Sort names naturally    │
│ Ada, 2 days ago   +31 −4│
│ ▾ src/name.rs     +28 −4│
│   12  - old line        │
│   12  + new line        │
│ ▾ src/lib.rs       +3 −0│
│   40  + new line        │
└─────────────────────────┘
```

### Geode, the workspace

- The sidebar gets two tabs, **Files** and **Git**. Git has the current changes with the commit box, and below it the history with its graph. The edge between them can be dragged.
- Opening a commit opens **a new tab with a list of its files on the left**. Choosing a file shows its diff beside the list, and the next one takes its place. A commit that is already open is shown, not opened twice.
- A file of the current changes opens in the same kind of tab, which lists the current changes.

```text
┌ Files │ Git ─┐┌ main.rs ┬ a1b2c3 Sort names ────┐
│ Message…     ││ name.rs │ src/name.rs   +28 −4  │
│ [Commit]     ││ lib.rs  │ 12  - old line        │
│ Changes    2 ││         │ 12  + new line        │
│  M name.rs   ││         │                       │
│ History      ││         │                       │
│ ●   Sort nam…││         │                       │
│ ├─● Fix tabs ││         │                       │
│ ●─╯ Merge    ││         │                       │
└──────────────┘└─────────┴───────────────────────┘
```

In both, a diff is shown in one column or with old and new side by side. The choice is remembered.

## Tasks

In order. Each one ends with the project building and tests passing. After task 6 it is useful for reading, after task 8 for committing.

### 1. Running git safely (done on 2026-12-26)

- New slice `git`. Its logic starts git as [0011](../decisions/0011-installed-git.md) describes, can be cancelled, and turns failures into errors with the words of git.
- Domain types: `Repository`, `CommitId`, `BranchName`, `RepoPath`. A `CommitId` comes only from git, so user text can never become an option.
- A maker of repositories in `onyx-testkit`, which ignores the settings of the developer.
- **Done when:** the hostile repository of 0011 is a test in which nothing runs.

### 2. State of a repository, kept current (done on 2026-12-26)

- One thread per open repository, similar to [a folder's feed](../decisions/0007-one-thread-per-open-folder.md). It publishes snapshots: branch, ahead and behind, changes, conflicts, and an unfinished merge or rebase.
- It watches the folder and the data of git, gathers events, and never runs two reads of the status at once. Worktrees, whose data lies elsewhere, work too.
- **Done when:** changes made in a terminal show up by themselves, and Onyx reading never disturbs a git command running beside it.

### 3. Marks in listings (done on 2026-12-26)

- One feed for each repository, shared by all tabs that show it and closed with the last one.
- A type for the mark in `onyx-core`, since `browse` and `geode` both draw it. The app hands the marks over; neither slice knows `git`.
- A folder shows that something inside it changed. The branch is in the status line. Marks differ in letter as well as colour.
- **Done when:** listing a folder never waits for git, checked with a git that takes ten seconds.

### 4. Diffs

- Logic: read a diff into files, hunks and lines. Renames, new and deleted files, changed permissions, binary files, submodules, files without a last line break, and text that is not UTF-8.
- Interface: the part that draws one file, in one column or two, with changed words marked and the colours of the language. Only visible lines are drawn. Very large files are folded and say why.
- **Done when:** a diff of 50,000 lines scrolls without dropped frames in a release build.

### 5. Graph and history

- Logic: from commits and their parents to lanes, as a pure function that continues from one batch to the next. Merges with more than two parents, several roots, and branches that end.
- Interface: the graph beside subject, branches, tags, author and age. Lines keep their colour as long as they run. It is one list for the narrow sidebar and the wide tab; the narrow one leaves out columns.
- History of all branches or the current one, of a folder, and of a file. Search by message, author or start of an id.
- **Done when:** lanes match hand-drawn cases and random histories keep the rules (every parent connected, no two lines in one place), and the first rows of 100,000 commits appear in under a second.

### 6. The tabs

- `TabContent` learns the git tab, and a diff of a commit or of the current changes. All return at the next start. A commit that no longer exists says so.
- Onyx: the git tab and all files in one tab. Geode: Files and Git in the sidebar, and the tab with the list of files.
- Keys for everything: next and previous file, next and previous hunk, fold, open the file in the editor.
- **Done when:** both layouts were used in the running app, with pictures on dark and light.

### 7. Stage and unstage

- Whole files, hunks and chosen lines. Part of a file goes through `git apply --cached`, with the bytes git gave us, and is refused if the file changed since.
- **Done when:** staging parts, then unstaging them, gives back the same index, also with Windows line endings and no last line break.

### 8. Commit and discard

- Commit with a message, and amend the last commit. Amending one that was pushed asks first. Output of hooks is shown, and a failed commit keeps the message. An unsent message survives a restart.
- Discard whole files. What is lost goes to the trash first, so it can be put back. Without a trash it needs a confirmation like deleting for good. New files simply go to the trash.
- The question about programs of a repository, from 0011.
- **Done when:** the [data safety list](../architecture/data-safety.md#tests-required-for-any-new-write-path) passes for discarding.

### 9. Branches and stash

- List, make, switch and rename branches, and delete merged ones. Deleting one that is not merged needs a confirmation that names the commits. Check out a remote branch. Show tags.
- Stash with a message, look at it as a diff, apply, and drop after a confirmation.
- Git decides whether switching is safe, and we never force it. Unsaved text in an open editor asks first.
- **Done when:** switching with changes in the way loses nothing and says which files are in the way.

### 10. Fetch, pull and push

- Jobs with progress and cancel, on `onyx-jobs`.
- Pull only moves forward. If both sides have commits, it says so and offers a merge. If that leads to conflicts, the state is shown, with "abort" and "open a terminal".
- Push sets the upstream of a new branch after saying where it goes. A refused push offers to fetch. There is no force push.
- **Done when:** all of it works between local repositories in tests, and once each by hand over SSH and HTTPS.

### 11. Together

- Work on Onyx itself for a day with nothing else. Measure listings, status and drawing. Update the documents.

## Measured beforehand

On 2026-12-26 with git 2.56.1, files cached, in a made-up repository with short messages. Real ones will be slower.

| What | Time |
| --- | --- |
| Status with 30,000 files | 110 ms |
| 100,000 commits in graph order: first 200, all | 380 ms, 540 ms |
| The same with git's commit-graph file: first 200 | 5 ms |
| History of one file through 100,000 commits | 2.4 s |

So the history is read once as a stream and shown as it arrives, not page by page. The history of a file needs a sign that it is still running. We do not write a commit-graph file into the repository on our own.

## Risks

| Risk | Plan |
| --- | --- |
| Large repositories slow down listings | Marks arrive later and are never waited for. One status at a time, and a longer pause after a slow one |
| A repository runs programs | [0011](../decisions/0011-installed-git.md), with a test that has every trap we know |
| The colours of the Kit cannot be used outside its editor: the function is private (seen in `gpui-component` 1.1.0) | Prototype first in task 4: use `syntect` directly, off the UI thread. Without it, diffs show only added and removed |
| Headings that stay in view, over a list with rows of different heights | Prototype early in task 4, before the tab is built around it |
| Staging lines is easy to get subtly wrong | Compare the index with that of `git add -p` in tests |

## Not included

- Solving merge conflicts and rebasing. The state is shown, with a way to the terminal. Agreed with the user.
- Force push, cherry-pick, revert, and changing tags. Worth adding if someone misses them.
- Discarding single hunks. It would write into a file of the user in a new way.
- Who wrote which line (blame), pull requests, and issues.
- Cloning, making a repository, and changing settings of git.
- Working inside submodules. They are listed as one entry, and can be opened as a repository of their own.
