# Stats

A snapshot of commit `094296b`, taken on 2026-12-28. Numbers age, so the commands to repeat them are at the end.

## Size

| | |
| --- | --- |
| Rust | 143,905 lines in 1,056 files: 117,127 of code, 13,475 of comments and docs, the rest blank |
| Crates | 37 |
| Longest file, average | 300 lines, 136 lines |
| Files with at most 200 lines | 826 of 1,056 (78 %) |
| `unsafe` in our code | none |
| `TODO` and `FIXME` | none |
| Crates in the Linux program, ours included | 629 |
| Packages in `Cargo.lock`, for all systems | 995 |
| Program, release build | 85 MB |

## Where the code is

Lines include tests, comments and blank lines.

| Part | Files | Lines | Tests |
| --- | --- | --- | --- |
| `git` | 196 | 28,737 | 270 |
| `preview` | 167 | 25,801 | 188 |
| foundation (7 crates) | 198 | 23,820 | 306 |
| app | 128 | 18,053 | 164 |
| `player` | 67 | 9,937 | 81 |
| `browse` | 61 | 7,942 | 69 |
| `transfer` | 45 | 5,949 | 77 |
| `properties` | 37 | 4,495 | 41 |
| `workbench` | 32 | 4,480 | 38 |
| `editor` | 28 | 3,505 | 33 |
| `terminal` | 23 | 3,045 | 21 |
| `geode` | 18 | 2,177 | 10 |
| `places` | 17 | 1,866 | 11 |
| `appearance` | 12 | 1,235 | 16 |
| `trash` | 9 | 1,063 | 4 |
| `apps` | 9 | 963 | 10 |
| `xtask` | 9 | 837 | 17 |
| **Together** | **1,056** | **143,905** | **1,356** |

## Features

Of 139 features in the [catalogue](../../.agents/product/features.md), 101 are done (one of them on Linux only), 5 are being built, 29 are planned and 4 are wanted without a date.

## History

573 commits in five days, all with a body.

| Day | Commits |
| --- | --- |
| 2026-12-24 | 74 |
| 2026-12-25 | 200 |
| 2026-12-26 | 204 |
| 2026-12-27 | 73 |
| 2026-12-28 (until the snapshot) | 22 |

| Kind | Commits |
| --- | --- |
| `feat` | 356 |
| `docs` | 78 |
| `fix` | 56 |
| `test` | 32 |
| `refactor` | 25 |
| `style` | 9 |
| `perf` | 8 |
| `build`, `ci`, `chore` | 9 |

That pace comes from [working with AI agents](07-ai-development.md), and is a reason to look closely, not only to be impressed.

## Repeat it

```sh
tokei app foundation slices xtask -t Rust
git ls-files '*.rs' | xargs wc -l | sort -n | tail
cargo tree -p onyx -e normal --prefix none | sed 's/ (\*)//' | sort -u | wc -l
git log --format=%s | sed -E 's/[(:!].*//' | sort | uniq -c
```
