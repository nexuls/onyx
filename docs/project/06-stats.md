# Stats

A snapshot of commit `a065017`, taken on 2026-12-29. Numbers age, so the commands to repeat them are at the end.

## Size

| | |
| --- | --- |
| Rust | 173,977 lines in 1,280 files: 141,436 of code, 16,377 of comments and docs, the rest blank |
| Crates | 41 |
| Longest file, average | 300 lines, 136 lines |
| Files with at most 200 lines | 998 of 1,280 (78 %) |
| `unsafe` in our code | none |
| `TODO` and `FIXME` | none |
| Crates in the Linux program, ours included | 679 |
| Packages in `Cargo.lock`, for all systems | 1,041 |
| Program, release build | 103 MB |

## Where the code is

Lines include tests, comments and blank lines.

| Part | Files | Lines | Tests |
| --- | --- | --- | --- |
| `preview` | 195 | 29,588 | 219 |
| `git` | 197 | 28,983 | 272 |
| foundation (8 crates) | 225 | 26,963 | 341 |
| app | 179 | 24,907 | 225 |
| `guests` | 91 | 12,768 | 95 |
| `player` | 68 | 10,072 | 83 |
| `browse` | 64 | 8,489 | 79 |
| `transfer` | 50 | 6,286 | 81 |
| `workbench` | 34 | 4,922 | 44 |
| `properties` | 37 | 4,495 | 41 |
| `editor` | 34 | 4,164 | 42 |
| `terminal` | 26 | 3,236 | 22 |
| `geode` | 18 | 2,177 | 10 |
| `places` | 18 | 1,979 | 11 |
| `appearance` | 13 | 1,714 | 24 |
| `trash` | 9 | 1,063 | 4 |
| `apps` | 9 | 973 | 10 |
| `xtask` | 9 | 850 | 18 |
| `settings` | 4 | 348 | 5 |
| **Together** | **1,280** | **173,977** | **1,626** |

The page for guests in a browser comes on top, with 3,218 lines in `web/`.

## Features

Of 160 features in the [catalogue](../../.agents/product/features.md), 114 are done (one of them on Linux only), 4 are being built, 37 are planned and 5 are wanted without a date.

## History

693 commits in six days, all with a body.

| Day | Commits |
| --- | --- |
| 2026-12-24 | 74 |
| 2026-12-25 | 200 |
| 2026-12-26 | 204 |
| 2026-12-27 | 73 |
| 2026-12-28 | 67 |
| 2026-12-29 (until the snapshot) | 75 |

| Kind | Commits |
| --- | --- |
| `feat` | 423 |
| `docs` | 113 |
| `fix` | 66 |
| `test` | 33 |
| `refactor` | 29 |
| `style` | 9 |
| `perf` | 10 |
| `build`, `ci`, `chore` | 10 |

That pace comes from [working with AI agents](07-ai-development.md), and is a reason to look closely, not only to be impressed.

## Repeat it

```sh
tokei app foundation slices xtask -t Rust
git ls-files '*.rs' | xargs wc -l | sort -n | tail
cargo tree -p onyx -e normal --prefix none | sed 's/ (\*)//' | sort -u | wc -l
git log --format=%s | sed -E 's/[(:!].*//' | sort | uniq -c
```
