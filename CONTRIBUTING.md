# Contributing to Onyx

Thank you for looking. You can write code by hand or with an AI agent. The same rules and checks hold for both.

## Where help is most useful

Most of the code was [written by AI agents](docs/project/07-ai-development.md) and tried on one computer. So these help more than new features:

1. **Read critical code.** Start with [`foundation/fs`](foundation/fs/src/lib.rs), which writes files, [`confined`](foundation/platform/src/confined.rs), which locks in helpers, and [`git.rs`](slices/git/logic/src/git.rs), which starts git.
2. **Close a [loophole](docs/project/03-security.md#loopholes).**
3. **Try what [nobody has tried](docs/guide/16-limitations.md#never-tried):** GNOME and KDE, USB sticks, screen readers, input methods.
4. **Find out why a [known bug](docs/guide/16-limitations.md#known-bugs) happens,** or why a [test sometimes fails](docs/project/04-testing.md#tests-that-fail-now-and-then).

For something larger, please open an issue first, so that nobody works in vain.

## Report a bug

Say what you did, what you expected and what happened. Add your distribution, desktop, Wayland or X11, and the output of `ONYX_LOG=debug cargo run -p onyx`. The output can contain names of your files, so read it before you post it.

**If Onyx lost or damaged a file,** put "data loss" in the title. That comes before everything else. For security problems, see [how to report them](docs/project/03-security.md#reporting-a-problem).

## Set up

Install the [libraries](docs/guide/01-install.md#what-you-need), then:

```sh
git clone https://github.com/nexuls/onyx.git
cd onyx
git config core.hooksPath .githooks   # checks your commit messages
cargo xtask check
```

The first build takes several minutes. While writing, these are quicker:

```sh
cargo test -p onyx-browse     # one crate
cargo xtask rules             # our own rules, about a second
cargo xtask check --fast      # everything except the interface
```

## Find your way

| You want to | Read |
| --- | --- |
| understand the whole | [architecture](docs/project/01-architecture.md) |
| find a file | [project map](.agents/state/project-map.md) |
| change a feature | [slices](.agents/architecture/slices.md) |
| write any code | [coding standards](.agents/guides/coding-standards.md) |
| touch copying, moving, deleting or saving | [data safety](.agents/architecture/data-safety.md), **required** |
| avoid known traps | [memory](.agents/state/memory.md) |

## Rules

1. **Never lose user data.** Nothing is replaced silently, and deleting means the trash.
2. **Logic and interface are separate crates,** and a feature never depends on another.
3. **The interface never waits** for a disk, a program or a network.
4. **Files stay below 300 lines** and open with a `//!` comment on what they own and why.
5. **Tests come with the change.** A bug fix starts with a test that fails. Tests touch only temporary folders.
6. **New dependencies** need a permissive license and a good reason. Ask before adding any other.

Most of this is [checked automatically](docs/project/02-quality.md#rules).

## Commits

One logical change for each commit, in the form of [Conventional Commits](https://www.conventionalcommits.org), always with a body:

```text
feat(browse): sort names naturally (BRW-07)

Plain ordering put photo10 before photo2. Compare runs of digits as
numbers, with keys cached per entry so large folders stay fast.
```

Co-author and "Generated with" lines are not allowed, and the hook rejects them. Please do not skip it with `--no-verify`.

## Pull requests

Before you open one:

- [ ] `cargo xtask check` passes. **CI is paused**, so this is the only check there is
- [ ] New behaviour has tests, and any new way of writing files covers [the required cases](.agents/architecture/data-safety.md#tests-required-for-any-new-write-path)
- [ ] Changes to the interface were tried in the app, with pictures in light and dark
- [ ] Documents that the change makes wrong are corrected, also in `docs/`: `guide/` when users notice the change, `project/` for the rest
- [ ] The description says what you did **not** check

## Using AI agents

You are welcome to. We do it too.

- **Say so in the pull request,** and which parts. Not in the commits, see above.
- **You answer for the change.** Read it, and be able to explain it.
- **Let the agent read [`AGENTS.md`](AGENTS.md) first.** It has the rules and leads to everything else. `CLAUDE.md` is a link to it.
- **Never let it try file operations on real folders.** Use a temporary folder and a [separate home](.agents/state/memory.md#tooling).
- **Do not believe "all tests pass".** Run the check yourself.

## License

What you contribute is under the [MIT license](LICENSE), like the rest.
