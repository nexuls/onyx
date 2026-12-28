# Built with AI agents

Onyx is written by AI coding agents, directed by a person. We say so openly, because it should affect how you judge the code.

## Who does what

| The person | The agents |
| --- | --- |
| Decides what is built, and in which order | Propose plans and point out risks |
| Sets the rules of the project | Write the code, the tests and the documents |
| Tries the app and says what feels wrong | Run the checks, look at screenshots, drive the running app |
| Decides on licenses, scope and look | Choose technical details, and write down why |

The [decision log](../../.agents/decisions/README.md) names who made each decision. "Agent" there marks a default that the person has not reviewed in detail. The setup in the repository is for Claude Code (`CLAUDE.md`, `.claude/`), but the guide is plain Markdown that any agent can read.

These human documents, this one included, were also written by an agent, from the code and from checks it ran.

## How agents keep their bearings

An agent starts each session without a memory. The folder [`.agents/`](../../.agents/README.md) takes its place:

| File | Purpose |
| --- | --- |
| [`AGENTS.md`](../../AGENTS.md) | the rules, read first in each session |
| [`state/progress.md`](../../.agents/state/progress.md) | what was done, how it was checked, **and what was not** |
| [`state/upcoming.md`](../../.agents/state/upcoming.md) | what comes next, and known bugs |
| [`state/memory.md`](../../.agents/state/memory.md) | surprises that cost time once |
| [`decisions/`](../../.agents/decisions/README.md) | why something is as it is |
| [`plans/`](../../.agents/plans/roadmap.md) | what "done" means for each milestone |

## One session

1. Read the state, the queue and the memory.
2. Take the next task, or what the person asks for.
3. Work in small steps, with tests.
4. Run `cargo xtask check`. Look at pictures of the interface and use the running app.
5. Write down what changed, what was checked and what was left open.
6. Commit when the person asks for it.

## Why the rules are so strict

Agents write quickly, and are sometimes wrong with great confidence. So the project relies on things that cannot be talked around:

- **The compiler:** dangerous actions need a token as an argument, slices cannot see each other, `unsafe` is denied.
- **Checks instead of promises:** layers, file size and headers are tested by a program.
- **Traps that prove themselves:** the hostile repository first has to fool an ordinary git, so a broken test cannot look like safety.
- **Small files:** 300 lines fit into the view of an agent, and of a person.
- **"Not checked" as a duty:** almost every entry in the log lists what nobody has tried.

## What to be careful about

- **The pace is high.** 573 commits in five days. That is far more than one person can read closely, so do not assume that every line had a human reader.
- **Tests and code come from the same author.** A wrong idea can be in both. Independent review is worth a lot here.
- **Checked mostly on one computer:** Arch Linux with Wayland. See [limitations](../guide/16-limitations.md).
- **Commits do not name the agents.** A project rule forbids co-author and "generated with" lines, so the git log shows only the person. This page is the disclosure.

If you want to help most, [read critical code with fresh eyes](../../CONTRIBUTING.md#where-help-is-most-useful).
