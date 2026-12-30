# Git

If a folder is in a git repository, Onyx shows it by itself. If you do not use git, you will never notice this.

## In your folders

Changed files have a letter and a colour:

| Mark | Means |
| --- | --- |
| `M` | changed |
| `A` | added |
| `R` | renamed |
| `U` | new, git does not know it |
| `!` | conflict |
| a dot | a folder with changes inside |

The status bar has the branch, how many files changed, and buttons to fetch, pull and push.

## Changes

Press `Ctrl+Alt+G`, or click the branch.

![Changes in Geode with a diff](../images/geode-git.png)

1. **Choose a file** to see what changed, in one column or side by side.
2. **Stage** what belongs together: the plus on a file, "Stage" on a part, or single lines. Choose the lines with the mouse, or with `Shift` and the arrows, then press `S`.
3. **Write a message** and press `Ctrl+Enter`.

"Amend the last commit" corrects the one before.

**Discarding** a change moves your version to the trash first, so `Ctrl+Z` brings it back.

## History

![The history with its graph](../images/git-history-dark.png)

The lines show how branches split and met. Choose a commit to see what it changed, and rest on it to see its message in full. `Ctrl+F` searches by subject, author, branch or number.

For **the history of one file or folder**, choose "Show history" in its menu, or press `Ctrl+Shift+H`.

## Git insight

Who works on this, on what, and when? Choose **Git insight** in the menu of a file or folder, press the button with the chart at the bottom of the sidebar, or press `Ctrl+Alt+I`. It opens in a tab.

- **Overview:** the numbers, commits over time, who made most of them, and the languages.
- **Contributors:** choose somebody to see when they worked, on which files and in which languages.
- **Languages:** lines and files of each, and who changed them.
- **Activity:** a calendar, the hours of the week, lines added and removed, and the files that change most often. Click a file for its history.

At the top you choose the time. Insight only reads: it changes nothing in the repository.

**Pictures of authors** come from GitHub or GitLab if the repository is there. See [privacy](15-safety-and-privacy.md#privacy).

## Branches, and putting changes aside

- `Ctrl+Alt+B` lists branches. Type to search, or to name a new one.
- `Ctrl+Alt+S` puts changes aside (a *stash*) and brings them back.

## Fetch, pull and push

In the [settings](13-settings.md) Onyx can also fetch every few minutes. It never merges by itself.

- **Pull** only moves forward. If both sides have new commits, Onyx offers to merge.
- **Push** never forces anything. A new branch shows first where it will go.
- **Passwords:** Onyx uses the login you have set up for git. If git needs to ask, it offers a terminal.

## "Let … run its programs?"

A repository can contain programs that git runs, for example hooks. Before the first action, Onyx lists them and asks. **For your own projects, say yes. For something you downloaded, look first.** Only looking at a repository never runs them.

## What it leaves to others

Solving conflicts and rebasing. If a merge stops, Onyx counts the conflicts and opens a terminal. Solve them in an editor, then commit here, or abort.
