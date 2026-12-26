//! Tests with a few made-up apps. The programs they start only write files.

#![allow(
    clippy::disallowed_methods,
    reason = "writes only below a temporary folder"
)]

use std::os::unix::fs::PermissionsExt as _;
use std::time::{Duration, Instant};

use super::*;
use crate::themes::freedesktop::AppIcons;

struct Home(tempfile::TempDir);

impl Home {
    fn new(files: &[(&str, &str)]) -> Self {
        let home = Self(tempfile::tempdir().unwrap());
        for (path, text) in files {
            home.write(path, text);
        }
        home
    }

    fn write(&self, path: &str, text: &str) -> AbsPath {
        let path = self.0.path().join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, text).unwrap();
        AbsPath::parse(path).unwrap()
    }

    /// A program that exists, as any file in the folder of programs does.
    fn app(&self, id: &str, title: &str, types: &str, more: &str) {
        self.write("bin/run", "");
        let text = format!(
            "[Desktop Entry]\nType=Application\nName={title}\nExec=run %F\n\
             MimeType={types}\n{more}\n"
        );
        self.write(&format!("data/applications/{id}.desktop"), &text);
    }

    fn installed(&self) -> (Installed, AppIcons) {
        let home = self.0.path();
        let folders = Folders {
            config: Some(home.join("config")),
            home: None,
            data: vec![home.join("own"), home.join("data")],
        };
        let surroundings = Surroundings {
            languages: Vec::new(),
            desktops: vec!["niri".into()],
            programs: vec![home.join("bin")],
            config: Vec::new(),
        };
        let icons = AppIcons::new(&folders, None);
        (Installed::read(&folders, &surroundings), icons)
    }

    /// The titles of the usual app, the fitting ones and the others.
    fn offer(&self, names: &[&str]) -> String {
        let files = names.iter().map(|name| self.write(name, "text"));
        let files = NonEmpty::from_items(files).unwrap();
        let (installed, icons) = self.installed();
        let offer = installed.offer(&files, &icons);
        let titles = |apps: &[App]| {
            let titles: Vec<_> = apps.iter().map(|app| app.title.clone()).collect();
            titles.join(" ")
        };
        let usual: Vec<_> = offer.usual.into_iter().collect();
        [&usual, &offer.fitting, &offer.others]
            .map(|apps| titles(apps))
            .join(" | ")
    }
}

const TYPES: [(&str, &str); 3] = [
    (
        "data/mime/globs2",
        "50:text/x-python:*.py\n50:image/png:*.png\n50:text/plain:*.txt\n",
    ),
    (
        "data/mime/subclasses",
        "text/x-python application/x-script\n",
    ),
    ("data/mime/aliases", "image/x-png image/png\n"),
];

#[test]
fn the_nearest_type_comes_first() {
    let home = Home::new(&TYPES);
    home.app("ide", "Ide", "text/x-python;", "");
    home.app("notes", "Alpha", "text/plain;", "");
    home.app("shell", "Beta", "application/x-script;", "NoDisplay=true");
    home.app("view", "View", "image/x-png;", "");
    home.app("org.example.view", "View", "image/png;", "");
    home.app("gone", "Gone", "text/plain;", "TryExec=missing");
    home.app("quiet", "Quiet", "audio/mpeg;", "NoDisplay=true");
    assert_eq!(home.offer(&["a.py"]), " | Ide Beta Alpha | View");
    // By an old name of the type.
    assert_eq!(home.offer(&["a.png"]), " | View | Alpha Ide");
    // The name says nothing, but the content is text.
    assert_eq!(home.offer(&["README"]), " | Alpha | Ide View");
    // All of them must fit.
    assert_eq!(home.offer(&["a.py", "a.txt"]), " | Alpha | Ide View");
    assert_eq!(home.offer(&["a.py", "a.png"]), " |  | Alpha Ide View");
}

#[test]
fn the_choices_of_the_user_count() {
    let home = Home::new(&TYPES);
    home.app("a", "A", "text/plain;", "");
    home.app("b", "B", "text/plain;", "");
    home.app("c", "C", "", "");
    home.app("d", "D", "text/plain;", "");
    home.app("e", "E", "text/plain;", "");
    home.write(
        "config/mimeapps.list",
        "[Default Applications]\ntext/plain=missing.desktop;b.desktop\n\
         [Added Associations]\ntext/plain=c.desktop\n\
         [Removed Associations]\ntext/plain=d.desktop\n",
    );
    home.write(
        "own/applications/e.desktop",
        "[Desktop Entry]\nHidden=true\n",
    );
    assert_eq!(home.offer(&["x.txt"]), "B | A C | D");
    // A list for this desktop goes before the general one.
    let list = "[Default Applications]\ntext/plain=a.desktop\n";
    home.write("config/niri-mimeapps.list", list);
    assert_eq!(home.offer(&["x.txt"]), "A | B C | D");
}

#[test]
fn the_type_has_a_name_if_all_files_share_it() {
    let home = Home::new(&TYPES);
    let text = "<mime-type type=\"text/plain\"><comment xml:lang=\"de\">Text</comment>\n\
                <comment>plain &amp; text</comment></mime-type>";
    home.write("data/mime/text/plain.xml", text);
    let kind = |names: &[&str]| {
        let files = names.iter().map(|name| home.write(name, "text"));
        let (installed, icons) = home.installed();
        let offer = installed.offer(&NonEmpty::from_items(files).unwrap(), &icons);
        offer.kind.map(|kind| (kind.name, kind.title))
    };
    let plain = Some(("text/plain".into(), Some("Plain & text".into())));
    assert_eq!(kind(&["a.txt", "b.txt"]), plain);
    assert_eq!(kind(&["a.py"]), Some(("text/x-python".into(), None)));
    assert_eq!(kind(&["a.txt", "a.py"]), None);
}

#[test]
fn an_icon_is_found_by_name_or_path() {
    let home = Home::new(&[
        (
            "data/icons/hicolor/index.theme",
            "[Icon Theme]\nName=H\nDirectories=48/a\n[48/a]\nSize=48\nContext=Applications\n",
        ),
        ("data/icons/hicolor/48/a/pen.png", ""),
        ("data/pixmaps/old.svg", ""),
    ]);
    let (_, icons) = home.installed();
    let old = home.0.path().join("data/pixmaps/old.svg");
    assert!(icons.find("pen").unwrap().ends_with("48/a/pen.png"));
    assert_eq!(icons.find("old").as_ref(), Some(&old));
    assert_eq!(icons.find(old.to_str().unwrap()).as_ref(), Some(&old));
    assert_eq!(icons.find("../pixmaps/old"), None);
}

#[test]
fn an_app_gets_the_files() {
    let home = Home::new(&[]);
    let program = home.write("bin/tell", "#!/bin/sh\necho \"$1\" > part\nmv part told\n");
    std::fs::set_permissions(program.as_path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    let text = format!(
        "[Desktop Entry]\nType=Application\nName=T\nExec={} %f\n",
        program.as_path().display()
    );
    home.write("data/applications/tell.desktop", &text);
    let file = home.write("docs/a b.txt", "");
    let (installed, _) = home.installed();
    start(
        &installed.entries["tell.desktop"],
        &NonEmpty::one(file.clone()),
    )
    .unwrap();
    // It starts where the file is.
    let told = home.0.path().join("docs/told");
    let begun = Instant::now();
    while !told.exists() {
        assert!(begun.elapsed() < Duration::from_secs(10));
        std::thread::sleep(Duration::from_millis(5));
    }
    let told = std::fs::read_to_string(told).unwrap();
    assert_eq!(told.trim_end(), file.as_path().to_str().unwrap());
}

/// Prints what this computer offers. Run by hand to check real apps.
#[test]
#[ignore = "depends on the computer it runs on"]
fn show_what_is_installed() {
    let home = Home::new(&[]);
    for name in ["a.rs", "a.png", "a.pdf", "README", "a.zip"] {
        let files = NonEmpty::one(home.write(name, "x"));
        let begun = Instant::now();
        let offer = Apps.offer(&files).unwrap();
        let took = begun.elapsed();
        let title =
            |app: &App| format!("{}{}", app.title, if app.icon.is_some() { "" } else { "?" });
        let fitting: Vec<_> = offer.fitting.iter().map(title).collect();
        let others = offer.others.iter().map(title);
        println!(
            "{name}: {:?} {took:?}\n  {fitting:?}",
            offer.usual.as_ref().map(title)
        );
        println!("  {:?}", others.collect::<Vec<_>>());
    }
}
