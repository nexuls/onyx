# Tests and proofs

What was tested, how, and with which result. What is under a date was run on that day: on 2026-12-28 on commit `094296b`, and on 2026-12-29 on `a065017`. The computer: Arch Linux (kernel 7.3.9), AMD Ryzen 5 5500H, 13 GB of memory, NVIDIA graphics, Rust 1.100.1.

## Run on 2026-12-29

| What | Result |
| --- | --- |
| `cargo xtask check` | **passed**, 1565 tests, 0 failed, 63 left out. Those were not run again as a whole |
| `npm test` in `web/meeting`: the page of a guest | **passed**, 17 of 17 |
| A talk with 20 guests, with the real app and a meeting point on the same computer | **passed**. A 21st was told that it is full |
| Nonsense, floods and endless drawing from a guest | **passed**, after a limit for drawing was added. The slides went on |
| The network of the speaker cut during a talk | **passed**. Slides took the same 200 ms, and the guest was back 0.6 s after it returned |

Guests in Safari or Firefox, and in the network of a college or company, were not tried.

## Run on 2026-12-28

| What | Result |
| --- | --- |
| `cargo xtask check`: rules, format, Clippy, tests | **passed**, 1304 tests, 0 failed, 52 left out |
| Tests on a full 1 MB drive | **passed**, 5 of 5 |
| Pictures of the app | **passed**, 38 of 38, 117 pictures |
| Logic crates compiled for Windows and macOS | **passed**, 19 crates. Compiled only, not run |
| Release build started in an empty home folder | **passed**, 6 starts, see [performance](05-performance.md#start-memory-and-rest) |
| `cargo deny`: bans, sources | **passed** |
| `cargo deny`: advisories, licenses | **failed**, see [security](03-security.md#dependencies) |

### The full check

```text
$ cargo xtask check
==> rules
==> format
==> clippy
==> tests
…
all checks passed
```

It took 62 seconds, with most of the workspace compiled before. The 1304 are the sum of the 74 `test result` lines.

### The 52 tests that are left out

They need something special, so `cargo test` skips them. All of them were run by hand for this page, and passed.

| Tests | Why | Run for this page |
| --- | --- | --- |
| 38 | draw pictures of the app, need a graphics driver | yes |
| 1 | the same for the cards of file jobs | yes |
| 5 | need a small drive | yes |
| 4 | not tests, but the helper process that other tests start | yes, by those tests |
| 3 | show what is installed on this computer | yes |
| 1 | measures the conversion of HDR | yes |

## Kinds of tests

| Kind | Covers |
| --- | --- |
| Unit | rules, parsers, state changes, beside the code |
| Property (`proptest`), in 34 files | thousands of random inputs: paths, sorting, permissions, tabs, diffs, the graph of commits |
| File system | real files, links and errors in temporary folders |
| Interface | real views without a window: clicks, keys, focus |
| Hostile input | a repository full of traps, broken files, a server that redirects, guests who send anything |
| Pictures | every state in light and dark, looked at by eye |

## Data safety

Each promise has tests that try to break it. Some of the names, which say what they prove:

| Promise | Tests |
| --- | --- |
| Nothing is replaced silently | `nothing_is_ever_replaced`, `a_name_that_is_taken_while_copying_is_left_alone`, `a_new_file_never_replaces_one` |
| No half files | `stopping_leaves_no_part`, `a_full_drive_leaves_no_part`, `a_cancelled_copy_keeps_what_is_finished_and_no_part` |
| A failed move keeps the source | `a_failed_move_to_another_volume_leaves_the_source_whole`, `a_source_that_changes_is_not_ready_to_be_removed` |
| Links are not followed | `links_go_but_not_what_they_lead_to`, `undoing_takes_the_link_and_not_its_target` |
| A folder cannot go into itself | `a_folder_never_goes_into_itself`, `a_link_cannot_hide_that_a_folder_goes_into_itself` |
| Saving respects others | `the_change_of_somebody_else_stays`, `saving_on_a_full_drive_keeps_the_old_content` |
| Undo is careful | `everything_but_deleting_can_be_undone_and_redone`, `a_copy_that_was_written_to_stays` |

The five on a real, full drive:

```text
test a_full_drive_leaves_no_part ... ok
test files_can_be_copied_but_not_renamed_to_another_volume ... ok
test names_are_never_taken_twice ... ok
test saving_on_a_full_drive_keeps_the_old_content ... ok
test the_volume_has_its_own_trash ... ok
```

## The hostile repository

A test makes a git repository with a trap at each place where git is known to start a program: filters, hooks, diff and merge tools, the monitor, signatures, a submodule.

1. **First, an ordinary git walks in.** All 12 kinds of traps have to spring, or the test fails. So a trap that is set wrongly cannot look like safety.
2. **Then Onyx reads the same repository** in 28 different ways. No trap may spring.
3. **Then it tries to change something** without the user's consent. Nothing may run.

```text
test reading_a_hostile_repository_runs_nothing_of_it ... ok
```

The code is in [`tests/hostile`](../../slices/git/logic/tests/hostile/main.rs).

## Files that do harm

```text
test confined::tests::a_file_that_ends_the_helper_does_not_hurt_the_next ... ok
test confined::tests::nobody_waits_for_ever ... ok
test confined::tests::a_helper_reaches_nothing_outside ... ok
test web::tests::nothing_leads_from_the_web_to_a_file ... ok
```

The first lets the helper overflow its stack, take 3 GB, panic, and send too much. The third tries to get out of the lock.

## Earlier trials

From the [project log](../../.agents/state/progress.md), not repeated for this page:

- 18,280 pictures and drawings of one computer were read without a crash of the app.
- 28 damaged and odd films were played: noise, holes, cut off, leaps in time.
- PipeWire was killed and started again while a film played.
- A copy of 3 GB was stopped by closing the window. No part was left.

## What is not covered

- **No coverage is measured,** and there is no fuzzing beyond the property tests.
- **CI is paused,** so nothing runs by itself after a push.
- **Three tests are known to fail now and then** on a busy computer, and two fail on other systems. They are [listed below](#tests-that-fail-now-and-then).
- **Much was never tried with real things.** See [never tried](../guide/16-limitations.md#never-tried).

## Tests that fail now and then

| Test | How often |
| --- | --- |
| One for "Discard all changes", right after a `git reset`. This is a [real bug](../guide/16-limitations.md#known-bugs) | about 1 of 20, busy computer |
| `every_area_is_named_for_screen_readers` looks too early | about 1 of 100, busy computer |
| `files_travel_between_folders`, cause unknown | 1 of 91 |
| `ids_survive_a_round_trip` | on Windows, seen in CI |
| `names_that_are_not_text_are_listed` | on macOS, seen in CI |

## Run them yourself

```sh
cargo xtask check                 # everything
cargo xtask check --fast          # without the interface
cargo test -p onyx-git            # one crate
```

A small drive, without root:

```sh
mkdir -p /tmp/small
unshare -Urm sh -c 'mount -t tmpfs -o size=1m none /tmp/small &&
    ONYX_SMALL_VOLUME=/tmp/small cargo test -p onyx-fs --test volume -- --ignored --test-threads 1'
```

### Pictures

```sh
mkdir -p .screenshots
cargo test -p onyx -- --ignored save_screenshots --test-threads 4
```
