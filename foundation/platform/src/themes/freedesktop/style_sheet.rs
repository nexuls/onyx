//! Loads GTK style sheets together with the sheets they import.

use std::path::Path;

use onyx_theme::Appearance;

use super::read;

/// How deep imports may nest. This also ends sheets that import themselves.
const MAX_IMPORTS: u8 = 4;

/// The sheets of an installed theme, the newest GTK version first.
///
/// Older themes keep their dark variant in a second file, which is used when
/// dark is wanted.
pub(super) fn of_theme(folder: &Path, appearance: Option<Appearance>) -> Vec<String> {
    let names: &[&str] = match appearance {
        Some(Appearance::Dark) => &["gtk-dark.css", "gtk.css"],
        Some(Appearance::Light) | None => &["gtk.css"],
    };
    ["gtk-4.0", "gtk-3.0"]
        .iter()
        .filter_map(|version| {
            names
                .iter()
                .find_map(|name| load(&folder.join(version).join(name)))
        })
        .collect()
}

/// Reads a sheet with its imports placed before it, as CSS orders them.
pub(super) fn load(path: &Path) -> Option<String> {
    load_nested(path, MAX_IMPORTS)
}

fn load_nested(path: &Path, depth: u8) -> Option<String> {
    let own = read(path)?;
    let mut sheet = String::new();
    if let (Some(depth), Some(folder)) = (depth.checked_sub(1), path.parent()) {
        for file in imports(&own) {
            // `resource://` points into GTK itself, where we cannot look.
            if !file.contains("://") {
                sheet.push_str(&load_nested(&folder.join(file), depth).unwrap_or_default());
            }
        }
    }
    sheet.push_str(&own);
    Some(sheet)
}

/// The files named by `@import url("a.css");` and `@import "a.css";`.
fn imports(css: &str) -> impl Iterator<Item = &str> {
    css.split("@import").skip(1).filter_map(|rest| {
        let target = rest.split_once(';')?.0.trim();
        let target = target
            .strip_prefix("url(")
            .and_then(|t| t.strip_suffix(')'))
            .unwrap_or(target);
        Some(target.trim().trim_matches(['"', '\'']))
    })
}

#[cfg(test)]
mod tests {
    use super::imports;

    #[test]
    fn every_way_to_import_is_understood() {
        let css = "@import url(\"a.css\"); @import 'b.css';\n@import url(c.css);\np { x: y; }";
        assert_eq!(
            imports(css).collect::<Vec<_>>(),
            ["a.css", "b.css", "c.css"]
        );
    }
}
