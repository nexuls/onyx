//! Tests on a small made-up home folder.

#![allow(
    clippy::disallowed_methods,
    reason = "writes only below a temporary folder"
)]

use onyx_core::Category;
use onyx_theme::Color;

use super::*;

const LIGHT: &str = "@define-color window_bg_color #eeeeee; @define-color view_bg_color #ffffff;
@define-color view_fg_color #111111;";
const DARK: &str = "@define-color window_bg_color #202020; @define-color view_bg_color #181818;
@define-color view_fg_color #eeeeee;";
const SCHEME: &str = "[General]\nName=Dusk\n[Colors:Window]\nBackgroundNormal=1,2,3\n\
[Colors:View]\nBackgroundNormal=4,5,6\nForegroundNormal=250,250,250\n";

struct Home(tempfile::TempDir);

impl Home {
    fn new(files: &[(&str, &str)]) -> Self {
        let home = Self(tempfile::tempdir().unwrap());
        for (path, text) in files {
            let path = home.0.path().join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        home
    }

    fn themes(&self, gsettings: fn(&str) -> Option<String>, plasma: bool) -> Themes {
        let home = self.0.path();
        let folders = Folders {
            config: Some(home.join("config")),
            home: Some(home.to_path_buf()),
            data: vec![home.join("data"), home.join("system")],
        };
        Themes {
            folders,
            desktop: Desktop { plasma, gsettings },
        }
    }
}

fn nothing(_: &str) -> Option<String> {
    None
}

fn id(text: &str) -> ThemeId {
    text.parse().unwrap()
}

#[test]
fn themes_of_every_toolkit_are_listed_and_empty_ones_left_out() {
    let home = Home::new(&[
        ("system/themes/Paper/gtk-3.0/gtk.css", LIGHT),
        ("system/themes/Emacs/gtk-3.0/gtk.css", "p { color: red; }"),
        ("data/color-schemes/Dusk.colors", SCHEME),
        ("config/qt6ct/colors/broken.conf", "[ColorScheme]\n"),
    ]);
    let themes = home.themes(nothing, false).themes();
    let ids: Vec<_> = themes.iter().map(|theme| theme.id.to_string()).collect();
    assert_eq!(ids, ["kde:Dusk", "gtk:Paper"]);
}

#[test]
fn imports_are_followed_and_loops_end() {
    let home = Home::new(&[
        (".themes/A/gtk-4.0/gtk.css", "@import url('colors.css');"),
        (
            ".themes/A/gtk-4.0/colors.css",
            &format!("@import 'gtk.css'; {DARK}"),
        ),
    ]);
    let colors = home.themes(nothing, false).theme(&id("gtk:A")).unwrap();
    assert_eq!(colors.view, Color::hex(0x18_1818));
}

#[test]
fn missing_and_useless_themes_are_told_apart() {
    let home = Home::new(&[("data/color-schemes/Bad.colors", "[General]\n")]);
    let themes = home.themes(nothing, false);
    assert_eq!(themes.theme(&id("kde:None")), Err(ThemeError::NotFound));
    assert_eq!(themes.theme(&id("gtk:None")), Err(ThemeError::NotFound));
    assert_eq!(themes.theme(&id("kde:Bad")), Err(ThemeError::Unusable));
}

#[test]
fn the_desktop_theme_prefers_its_dark_sibling_and_the_users_colours() {
    let home = Home::new(&[
        ("system/themes/Paper/gtk-3.0/gtk.css", LIGHT),
        ("system/themes/Paper-dark/gtk-3.0/gtk.css", DARK),
        (
            "config/gtk-4.0/gtk.css",
            "@define-color accent_bg_color #123456;",
        ),
    ]);
    let paper = |key: &str| (key == "gtk-theme").then(|| "Paper".to_owned());
    let themes = home.themes(paper, false);
    let dark = themes.system_theme(Appearance::Dark).unwrap();
    assert_eq!(
        (dark.view, dark.accent),
        (Color::hex(0x18_1818), Some(Color::hex(0x12_3456)))
    );
    assert_eq!(
        themes.system_theme(Appearance::Light).unwrap().view,
        Color::WHITE
    );
}

#[test]
fn plasma_uses_the_applied_scheme() {
    let home = Home::new(&[
        ("config/kdeglobals", "[UiSettings]\nColorScheme=Dusk\n"),
        ("data/color-schemes/Dusk.colors", SCHEME),
    ]);
    let colors = home
        .themes(nothing, true)
        .system_theme(Appearance::Dark)
        .unwrap();
    assert_eq!(colors.window, Color::rgb(1, 2, 3));
}

#[test]
fn icons_come_from_the_pack_or_the_ones_it_inherits() {
    let index = |name, inherits| {
        format!(
            "[Icon Theme]\nName={name}\nInherits={inherits}\nDirectories=48/x\n[48/x]\nSize=48\n"
        )
    };
    // The two packs inherit from each other, which must not loop.
    let home = Home::new(&[
        ("data/icons/a/index.theme", &index("A", "b,hicolor")),
        ("data/icons/a/48/x/folder.svg", ""),
        ("data/icons/b/index.theme", &index("B", "a")),
        ("data/icons/b/48/x/folder.png", ""),
        ("data/icons/b/48/x/image-x-generic.png", ""),
        (
            "data/icons/pointer/index.theme",
            "[Icon Theme]\nName=Pointer\n",
        ),
        (
            "config/gtk-3.0/settings.ini",
            "[Settings]\ngtk-icon-theme-name=a\n",
        ),
    ]);
    let themes = home.themes(nothing, false);
    let icons = themes.system_icons().unwrap();
    assert!(
        icons
            .get(Category::Folder)
            .unwrap()
            .ends_with("a/48/x/folder.svg")
    );
    assert!(
        icons
            .get(Category::Image)
            .unwrap()
            .ends_with("b/48/x/image-x-generic.png")
    );
    assert_eq!(icons.get(Category::Audio), None);

    let titles: Vec<_> = themes
        .icon_packs()
        .into_iter()
        .map(|pack| pack.title)
        .collect();
    assert_eq!(titles, ["A", "B"], "cursor themes are not offered");
}

#[test]
fn file_types_have_icons_of_their_own() {
    let index = |inherits| {
        format!(
            "[Icon Theme]\nName=P\nInherits={inherits}\nDirectories=48/m,16/m,48/p\n\
             [48/m]\nSize=48\nContext=MimeTypes\n[16/m]\nSize=16\nContext=MimeTypes\n\
             [48/p]\nSize=48\nContext=Places\n"
        )
    };
    let home = Home::new(&[
        ("data/icons/a/index.theme", &index("b")),
        ("data/icons/a/48/p/folder.svg", ""),
        ("data/icons/a/16/m/text-csv.svg", ""),
        ("data/icons/a/48/m/text-csv.png", ""),
        ("data/icons/a/48/m/x-office-spreadsheet.png", ""),
        ("data/icons/a/48/m/text-x-script.svg", ""),
        ("data/icons/b/index.theme", &index("a")),
        ("data/icons/b/48/m/application-ods.svg", ""),
        ("data/icons/b/48/m/application-pdf.svg", ""),
        (
            "system/mime/globs2",
            "50:text/csv:*.csv\n50:application/ods:*.ods\n50:application/pdf:*.pdf\n\
             50:text/x-own:*.own\n50:text/rust:*.rs\n",
        ),
        (
            "system/mime/generic-icons",
            "text/csv:x-office-spreadsheet\napplication/ods:x-office-spreadsheet\n\
             text/rust:text-x-generic\n",
        ),
        ("data/mime/icons", "text/x-own:text-csv\n"),
    ]);
    let icons = home.themes(nothing, false).icons(&"a".parse().unwrap());
    let icons = icons.unwrap();
    for (category, name, wanted) in [
        (Category::Document, "t.csv", "a/48/m/text-csv.png"),
        (
            Category::Document,
            "t.ods",
            "a/48/m/x-office-spreadsheet.png",
        ),
        (Category::Document, "t.pdf", "b/48/m/application-pdf.svg"),
        (Category::Other, "t.own", "a/48/m/text-csv.png"),
        (Category::Code, "t.rs", "a/48/m/text-x-script.svg"),
    ] {
        let icon = icons.of_file(category, name).unwrap();
        assert!(icon.ends_with(wanted), "{name}: {}", icon.display());
    }
}

/// Prints what this computer offers. Run by hand to check real themes.
#[test]
#[ignore = "depends on the computer it runs on"]
fn show_what_is_installed() {
    let start = std::time::Instant::now();
    let themes = Themes::from_env();
    println!("system: {:?}", themes.system_theme(Appearance::Dark));
    let icons = themes.system_icons().unwrap_or_default();
    for name in ["a.rs", "a.csv", "a.pdf", "a.png", "a.ts", "a.zip", "a.docx"] {
        println!("{name}: {:?}", icons.of_file(Category::Other, name));
    }
    println!("current look took {:?}", start.elapsed());
    for theme in themes.themes() {
        println!("{} = {}", theme.id, theme.title);
    }
    for pack in themes.icon_packs() {
        println!("icons {} = {}", pack.name.as_str(), pack.title);
    }
    println!("everything took {:?}", start.elapsed());
}
