# Performance

All numbers come from release builds on one laptop: AMD Ryzen 5 5500H (8 threads), 13 GB of memory, ext4 on an SSD, Arch Linux. The processor was in its `powersave` mode. **Yours will differ.**

## Against the targets

The [targets](../../.agents/product/vision.md#performance-targets) were set before the code was written.

| Situation | Target | Measured on 2026-12-28 | |
| --- | --- | --- | --- |
| First rows of 100,000 files | under 100 ms | 58 to 64 ms | met |
| The same folder listed and sorted | under 1 s | 0.35 to 0.38 s | met |
| Start to a window | under 400 ms, cold | 0.27 to 0.31 s warm; 0.92 s for the first start | **open**, see below |
| Scrolling at 120 Hz, 8.3 ms for a frame | no dropped frames | rows: 5.8 ms at worst. Tiles: 9.7 ms at worst | **rows met, tiles not always** |
| Processor at rest | about 0 % | 0.3 % | met |

## Listing a folder

100,000 empty files, five runs, files cached. Times of the logic, without drawing.

| Step | Time |
| --- | --- |
| First rows (about 17,000) | 58 to 64 ms |
| All rows, sorted | 348 to 379 ms |
| Sorted again by size | 21 to 46 ms |
| A new file shows up | 53 to 59 ms |

`/usr/lib` with 5,600 entries took 69 ms the first time, then 23 to 28 ms.

## Drawing a frame

Time to prepare a frame in a folder with 100,000 files, without the work of the graphics card and without a real screen. Two runs of 600 frames each; the higher value of both is shown. At 120 Hz there are 8.3 ms, at 144 Hz 6.9 ms.

| | Half are below | 99 of 100 | Slowest |
| --- | --- | --- | --- |
| Rows, scrolling slowly | 0.9 ms | 3.4 ms | 3.9 ms |
| Rows, scrolling by pages | 1.8 ms | 5.0 ms | 5.3 ms |
| Rows with pictures, by pages | 2.0 ms | 5.0 ms | 5.4 ms |
| Tiles, scrolling slowly | 1.5 ms | 5.1 ms | 5.8 ms |
| Tiles, scrolling by pages | 2.1 ms | 5.8 ms | 6.1 ms |
| Tiles with marks of git, by pages | 3.1 ms | 8.0 ms | 8.8 ms |
| Tiles with pictures, scrolling slowly | 2.0 ms | 6.0 ms | 9.7 ms |
| Tiles with pictures, by pages | 3.1 ms | 7.6 ms | 9.0 ms |

**A usual frame is fast. The slow ones are slower than they were.** On 2026-12-25 the same example gave 1.6 ms for the slowest row while scrolling slowly. Now it is 3.5 to 3.9 ms, in both runs. Half of the frames take about as long as before. Whether the code or the state of the computer causes this was not looked into.

## Start, memory and rest

Release build with an empty home folder of its own, in a virtual screen where the processor draws.

| | |
| --- | --- |
| Six starts until the window is there | 917, 638, 297, 273, 311, 291 ms |
| Memory after 5 s | 240 MB, of which 46 MB are its own and not shared or from files |
| Threads | 42 |
| Work at rest, over 15 s | 0.04 s of processor time |

The target is about a cold start. The first start had parts of the program already in memory, so a real cold start was not measured and may be slower. Neither was a start with a real desktop and its themes.

## From the project log

Measured during development, **not repeated for this page**. Dates and conditions are in the [log](../../.agents/state/progress.md) and the [plans](../../.agents/plans/roadmap.md).

| What | Time |
| --- | --- |
| Git status with 100,000 files, 2,000 changed | 208 ms |
| History of git itself, 83,404 commits: first, all | 0.87 s, 1.16 s |
| Diff of 50,000 lines: slowest frame | 5.3 ms |
| A preview through the locked helper, photo of 12 megapixels | 55 ms |
| Starting a helper | 4 ms, 15 MB |
| Memory with a PDF of 1000 pages, and of 10 | 280 MB, 268 MB |
| A CSV with a million rows (development build) | within 5 s |
| Film at 1080p with 60 pictures a second, on a real screen | 1326 pictures, none dropped |
| Jump in a film at 1080p | 0.2 to 0.3 s |

## Known to be slow

- Word texts of 1,000 pages need 3 to 4 s.
- LibreOffice documents need a conversion before the first look.
- 4K films in full size take 14 ms for each picture, which is too much for a fast screen.
- AV1 films in 4K at 60 pictures a second cannot be decoded in time.

## Not measured

Frames on a real screen while scrolling, network drives, spinning disks, battery use, other computers.

## Repeat it

```sh
cargo run --release -p onyx-browse --example measure -- <folder> [<new file in it>]
cargo run --release -p onyx-browse-ui --example draw
cargo run --release -p onyx-git --example history -- <repository>
```

The first adds the file you name to the folder, so use a throwaway one.
