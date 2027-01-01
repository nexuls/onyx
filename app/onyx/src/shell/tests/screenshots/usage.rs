//! Pictures of the disk usage page, with files that are made up.

use onyx_usage_ui::UsageView;

use super::*;

/// In hundreds of kilobytes.
const FILES: [(&str, usize); 19] = [
    ("Videos/Holidays/beach.mp4", 190),
    ("Videos/Holidays/mountains.mp4", 120),
    ("Videos/Talks/keynote.webm", 74),
    ("Videos/clip.mp4", 31),
    ("Pictures/2025/album.zip", 62),
    ("Pictures/2025/raw/one.dng", 28),
    ("Pictures/2025/raw/two.dng", 26),
    ("Pictures/2026/panorama.tiff", 44),
    ("Projects/onyx/target/debug.rlib", 88),
    ("Projects/onyx/target/build/big.o", 37),
    ("Projects/site/assets.tar", 21),
    ("Downloads/linux.iso", 110),
    ("Downloads/fonts.zip", 17),
    ("Music/live.flac", 46),
    ("Music/Quartet/first.flac", 24),
    ("Documents/thesis.pdf", 14),
    ("Documents/scan.pdf", 12),
    ("Mail/archive.mbox", 20),
    ("notes.sqlite", 16),
];

fn sample() -> Tree {
    let small = ["Documents/a = 1", "Documents/b = 2", "Documents/c = 3"];
    let empty = FILES.map(|(name, _)| format!("{name} = 1"));
    let all = small.into_iter().chain(empty.iter().map(String::as_str));
    let all: Vec<_> = all.collect();
    let tree = Tree::new(&all);
    for (name, size) in FILES {
        tree.write_bytes(name, &vec![7; size * 100_000]);
    }
    tree
}

fn page(shell: &Shell, cx: &App) -> Option<Entity<UsageView>> {
    shell.files.read(cx).current(cx).read(cx).usage().cloned()
}

/// What is on the page.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    Places,
    Rings,
    Tiles,
}

fn save(name: &str, look: Appearance, width: f32, part: Part, keys: &'static str) {
    let tree = sample();
    let prepare = |shell: &mut Shell, window: &mut Window, cx: &mut Context<Shell>| {
        shell.with_files(window, cx, Files::open_usage);
        let page = page(shell, cx).unwrap();
        page.update(cx, |page, cx| {
            if part != Part::Places {
                page.analyse(&tree.path(), cx);
            }
            if part == Part::Tiles {
                page.show_tiles(cx);
            }
        });
    };
    let is_ready =
        |shell: &Shell, cx: &App| page(shell, cx).is_some_and(|page| page.read(cx).is_settled());
    let act = move |window: &mut Window, cx: &mut App| {
        bind_keys(cx);
        window.draw(cx).clear(cx);
        for key in keys.split_whitespace() {
            window.dispatch_keystroke(Keystroke::parse(key).unwrap(), cx);
            window.draw(cx).clear(cx);
        }
    };
    let size = size(px(width), px(800.0));
    save_when(name, size, look, &tree.path(), prepare, is_ready, act);
}

#[test]
#[ignore = "needs a GPU, and writes pictures"]
fn save_screenshots_of_the_disk_usage() {
    let dark = Appearance::Dark;
    save("usage-places-dark", dark, 1200.0, Part::Places, "down");
    save("usage-rings-dark", dark, 1280.0, Part::Rings, "");
    save(
        "usage-open-dark",
        dark,
        1280.0,
        Part::Rings,
        "down right down right",
    );
    let inside = "down enter down enter";
    save("usage-inside-dark", dark, 1280.0, Part::Rings, inside);
    save("usage-tiles-dark", dark, 1280.0, Part::Tiles, "");
    save("usage-narrow-dark", dark, 860.0, Part::Rings, "");
}

#[test]
#[ignore = "needs a GPU, and writes pictures"]
fn save_light_screenshots_of_the_disk_usage() {
    let light = Appearance::Light;
    save("usage-places-light", light, 1200.0, Part::Places, "");
    save("usage-rings-light", light, 1280.0, Part::Rings, "");
    save(
        "usage-inside-light",
        light,
        1280.0,
        Part::Rings,
        "down enter",
    );
    save("usage-tiles-light", light, 1280.0, Part::Tiles, "");
}
