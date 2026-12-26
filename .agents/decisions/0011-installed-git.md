# 0011: Run the installed `git`, and never let a repository run programs unasked

- **Status:** Accepted
- **Date:** 2026-12-26

## Context

M4 reads and changes repositories. Hooks, signing, logins and Git LFS must work as they do in the user's terminal. Onyx also differs from other git clients in one way: it looks at a folder because the user walked past it, not because they chose to open a repository.

That matters, because the settings inside a repository can name programs, and git runs them even for reading. A repository from an unpacked archive belongs to the user, so git's own check of the owner does not help. Tried on 2026-12-26 with git 2.56.1 and a repository made for it:

| Command | Programs of the repository that ran |
| --- | --- |
| `git status` | file system monitor, a hook |
| `git status` without monitor and optional locks | content filters, also those of a submodule |
| `git log -p` | monitor, `gpg.program`, text conversion |
| `git diff` without monitor and optional locks | external diff, content filters |
| `status` and `diff` with everything below | none |
| `git config --list --show-scope` | none |

## Decision

**We run the `git` the user has installed.** One module of `onyx-git` starts it, always with a list of arguments and never through a shell. Paths go after `--` or through standard input, and are taken literally. Output is read only from formats made for programs, separated by NUL, so names that are not UTF-8 survive.

**Reading is safe without a question.** Every read:

- turns off the file system monitor, optional locks, external diffs, text conversion, showing signatures, and fetching of missing objects;
- does not look inside submodules;
- first lists the settings with their scope, and blanks every content filter that comes from the repository itself, and every program of it that merges files, which only trying a merge would run. Filters from the user's own settings, where Git LFS normally is, stay on;
- does not accept a bare repository that merely lies in a folder (`safe.bareRepository=explicit`), nor one that claims a folder without a `.git` in it. With `core.worktree=/` a repository can claim the whole disk.

Three details matter, each tried:

- Our settings go through the environment (`GIT_CONFIG_COUNT`), not through `-c`. That splits at the first `=`, so a filter named `a=b` would still run.
- A filter marked as `required` has to lose that mark together with its program, or git refuses to read the file.
- `GIT_ALLOW_PROTOCOL` allows no way of transport at all. It stops fetching of missing objects also in versions before 2.45, which do not know `GIT_NO_LAZY_FETCH`.

**Actions run what git would run.** Commit, switch, fetch, pull and push use hooks, signing and login helpers as usual. If the repository itself brings active hooks or names programs, Onyx shows them and asks once before the first action. The answer is remembered for that repository, and asked again when the list changes. After a yes, its filters also work for reading.

**Kinds of commands are types.** A read, an action, and an action that loses something are different types in `onyx-git`. The last one can only be built from a confirmation, like `ConfirmedDelete`. There is no way to pass free arguments from outside.

**Nothing waits for a terminal.** `GIT_TERMINAL_PROMPT=0`, and no standard input. Login helpers, the SSH agent and a graphical askpass set up by the user work. If git still needs a password, the action fails, says so, and offers a terminal in that folder. Onyx does not ask for or store passwords.

## Consequences

- What works in a terminal works here, and messages of git and its hooks can be shown word for word.
- Git has to be installed. Without it, everything about git is hidden, and a line in the settings says why.
- Each question starts a process. Reads are therefore grouped, and one thread per repository serves all views.
- A file with a blanked filter can look changed although it is not. The view says that filters are off and offers to trust the repository.
- The list of settings that can run a program may grow with new versions of git. The hostile repository above becomes a test, so a new one is added in one place.
- We do not compare versions. The list of settings also shows our own, so if git did not take them, the read is refused. **Unverified:** how versions other than 2.56.1 behave. By its release notes, git 2.31 has what reading needs.
- Getting out: only the module that starts git knows about processes. Reads could move to a library without changing any view.

## Alternatives

- **`gix` (gitoxide)** for reading: no processes, and written in Rust. It would be a second opinion on what a repository contains, next to the `git` that writes. Worth measuring if starting processes proves too slow.
- **`git2` (libgit2):** does not run hooks for a commit, and logins and signing would be ours to build. Two ways in which a commit differs from the terminal.
- **Asking before looking at any repository,** as code editors do: simple, but a question on every walk through a folder teaches people to say yes.
