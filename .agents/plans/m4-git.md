# M4: Git

**Goal:** everyday work with git, as good as in a git client, without leaving the window.
**Features:** GIT-01 to GIT-14

**Status:** started on 2026-12-26. Rests on [0011](../decisions/0011-installed-git.md).

## Exit criteria

- [x] In a real repository with merges, the graph shows the same parents and branches as `git log --graph`
- [x] A commit is opened in Onyx and in Geode, each in its own layout
- [x] Part of a file is staged and committed, with the hooks and signing of the user
- [x] That commit is pushed, and a change of someone else is pulled
- [x] A branch is made, switched to, and switched back from
- [x] Walking through a hostile repository runs none of its programs
- [x] A listing appears as fast inside a large repository as outside of one

## How it looks

The two modes share all logic and the parts that draw a diff and the graph. Only the arrangement differs.

### Onyx, the explorer

- Changed files carry a mark, and the status bar of the pane names the branch. Pressing the branch, "Open Git view" beside the path, or the same in the menu opens the **page of the repository**, laid out like GitHub Desktop, as the user asked on 2026-12-26: Changes and History as two tabs at the left, what is chosen beside them, and the commit box below the changes. New files are listed one by one, also those in new folders. No lines separate the commits, so that those of the graph run on.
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

- The sidebar has three parts, **Files**, **Changes** and **History**, in small rows. Changes has the commit box at the bottom. History says above the graph how many commits there are.
- One click on a commit shows it in a **passing tab** that the next click replaces, two clicks keep it. It has a list of its files on the left, and the diff of the chosen one beside it. A commit that is already open is shown, not opened twice.
- A click on a changed file does the same with a tab that has only its diff.

```text
┌ Files│Changes│History ┐┌ main.rs ┬ a1b2c3 Sort names ────┐
│ 12 commits            ││ name.rs │ src/name.rs   +28 −4  │
│───────────────────────││ lib.rs  │ 12  - old line        │
│ ●   Sort names nat…   ││         │ 12  + new line        │
│ ├─● Fix tabs          ││         │                       │
│ ●─╯ Merge             ││         │                       │
└───────────────────────┘└─────────┴───────────────────────┘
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

### 4. Diffs (done on 2026-12-26)

- Logic: read a diff into files, hunks and lines. Renames, new and deleted files, changed permissions, binary files, submodules, files without a last line break, and text that is not UTF-8.
- Interface: the part that draws one file, in one column or two, with changed words marked and the colours of the language. Only visible lines are drawn. Very large files are folded and say why.
- **Done when:** a diff of 50,000 lines scrolls without dropped frames in a release build.
- Left for task 6: files that git does not know yet, which are in no diff of git, and choosing text to copy it.

### 5. Graph and history (done on 2026-12-26)

- Logic: from commits and their parents to lanes, as a pure function that continues from one batch to the next. Merges with more than two parents, several roots, and branches that end.
- Interface: the graph beside subject, branches, tags, author and age. Lines keep their colour as long as they run. It is one list for the narrow sidebar and the wide tab; the narrow one leaves out columns.
- History of all branches or the current one, of a folder, and of a file. Search by message, author or start of an id.
- **Done when:** lanes match hand-drawn cases and random histories keep the rules (every parent connected, no two lines in one place), and the first rows of 100,000 commits appear in under a second.
- Left for task 6: reading a history again when a branch has moved, and the keys in the app. The search looks at subjects, not at the rest of a message.

### 6. The tabs (done on 2026-12-26)

- `TabContent` learns the git tab, and a diff of a commit or of the current changes. All return at the next start. A commit that no longer exists says so.
- Onyx: the git tab and all files in one tab. Geode: Files and Git in the sidebar, and the tab with the list of files.
- Keys for everything: next and previous file, next and previous hunk, fold, open the file in the editor.
- **Done when:** both layouts were used in the running app, with pictures on dark and light.

### 7. Stage and unstage (done)

- Whole files, hunks and chosen lines. Part of a file goes through `git apply --cached`, with the bytes git gave us, and is refused if the file changed since.
- The change is read again right before, with the filters of the repository, and each hunk has to be there as it was seen. Another hunk of the same file may have been staged meanwhile.
- Links, binary files, and files that were renamed but not staged go only as a whole.
- **Done when:** staging parts, then unstaging them, gives back the same index, also with Windows line endings and no last line break.

### 8. Commit and discard (done)

- Commit with a message, and amend the last commit. Amending one that was pushed asks first. Output of hooks is shown, and a failed commit keeps the message. An unsent message survives a restart.
- Discard whole files. What is lost goes to the trash first, so it can be put back. Without a trash it needs a confirmation like deleting for good. New files simply go to the trash. What is staged stays, and is what the file has afterwards.
- The question about programs of a repository, from 0011.
- **Done when:** the [data safety list](../architecture/data-safety.md#tests-required-for-any-new-write-path) passes for discarding.

### 9. Branches and stash (done)

- List, make, switch and rename branches, and delete merged ones. Deleting one that is not merged needs a confirmation that names the commits. Check out a remote branch. Show tags.
- Stash with a message, look at it as a diff, apply, and drop after a confirmation.
- Git decides whether switching is safe, and we never force it. Commits in no branch are not left behind either.
- Unsaved text in an open editor asks first, before switching, putting aside, getting back and pulling.
- A button with the branch and one for the stash stand above the changes and the history, in Onyx and Geode. Each shows its list in place of them.
- **Done when:** switching with changes in the way loses nothing and says which files are in the way.

### 10. Fetch, pull and push (done)

- Jobs with progress and cancel, on `onyx-jobs`.
- Pull only moves forward. If both sides have commits, it says so and offers a merge. If that leads to conflicts, the state is shown, with "abort" and "open a terminal".
- Push sets the upstream of a new branch after saying where it goes. A refused push offers to fetch. There is no force push.
- **Done when:** all of it works between local repositories in tests, and once each by hand over SSH and HTTPS.

### 11. Together (done on 2026-12-26)

- Every action was tried in 64 odd repositories and in random walks, and the running app in about 40 of them, with hooks, signing and a server. What was found is in [progress](../state/progress.md).
- Listings, status and drawing were measured, see [below](#measured).
- Working on Onyx for a day with nothing else is left to the user, see [still open](#still-open).

**The history of a file or folder** came after that: "Show history" in the menu, or Ctrl+Shift+H, opens it in a tab of its own, with the chosen commit beside it. A file is followed through its older names.

## Measured

On 2026-12-26 with git 2.56.1, in release builds, files cached.

| What | Time |
| --- | --- |
| Listing 20,900 files inside a repository of 100,000, and outside of one | 52 to 60 ms, 49 to 57 ms |
| The same listing while that repository is being read | 53 to 55 ms |
| Status with 100,000 files, 2,000 of them changed | 208 ms |
| History of git itself, 83,404 commits: first, all | 866 ms, 1.16 s |
| Its graph, and a search in it | 233 ms, 14 ms |

| Drawing a frame | Half are below | 99 of 100 | Slowest |
| --- | --- | --- | --- |
| Diff of 50,000 lines | 3.1 ms | 3.9 ms | 5.3 ms |
| History with its graph | 3.9 ms | 5.5 ms | 6.7 ms |
| Folder of 100,000 files with marks | 2.9 ms | 4.7 ms | 7.0 ms |

The graph of those 83,404 commits has the same parents as git names, with up to 280 columns.

## Still open

- Using it for a day of real work, and with a real hosting service.
- With a git older than 2.38, and for a stash with some later ones, the [guard](../architecture/data-safety.md#branches-and-stash) does not know where git puts files in a folder that was renamed. An ignored file there can then be replaced.
- A repository without a working tree, or with a damaged `HEAD`, looks like no repository.
- With a folder that may not be read, changes do not show up by themselves.
- A locked signing key is explained, but no terminal is offered to unlock it.
- Staging a repository that lies inside of another one, by its own button, stores only a link to its commit, as git does.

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
| Staging lines is easy to get subtly wrong | Compare the index with that of `git add -p` in tests |

## Not included

- Solving merge conflicts and rebasing. The state is shown, with a way to the terminal. Agreed with the user.
- Force push, cherry-pick, revert, and changing tags. Worth adding if someone misses them.
- Discarding single hunks. It would write into a file of the user in a new way.
- Who wrote which line (blame), pull requests, and issues.
- Cloning, making a repository, and changing settings of git.
- Working inside submodules. They are listed as one entry, and can be opened as a repository of their own.
