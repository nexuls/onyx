//! [`site_for`]: which files a page on this computer may use.
//!
//! A page needs its styles, scripts and data, which are often beside its folder and not in
//! it. So it may use the project around it, if there is one, and otherwise its own folder.
//! Folders where everything lies, such as Downloads, are no project: a page from there gets
//! only what pages are made of.

use std::path::Path;

use onyx_core::AbsPath;
use onyx_platform::browsing::Site;

/// Whether a file is a page, by its name.
#[must_use]
pub fn is_page(file: &AbsPath) -> bool {
    let ending = file.as_path().extension().and_then(|it| it.to_str());
    ending.is_some_and(|ending| {
        let pages = ["html", "htm", "xhtml"];
        pages.iter().any(|it| ending.eq_ignore_ascii_case(it))
    })
}

/// Whether a page looks another way once this file has changed. Scripts may read anything,
/// so this goes by what pages are usually made of.
#[must_use]
pub fn is_part(site: &Site, file: &AbsPath) -> bool {
    let file = file.as_path();
    if site.file().is_some_and(|page| page == file) {
        return true;
    }
    let parts = ["css", "js", "mjs", "json", "svg", "html", "htm", "xhtml"];
    let ending = file.extension();
    let is_kind = parts
        .iter()
        .any(|part| ending.is_some_and(|ending| ending.eq_ignore_ascii_case(part)));
    is_kind && site.holds(file)
}

/// The page with what it may use. `around` is the folder in which the user works, if it is
/// known. Blocks. `None` if there is no folder around it.
#[must_use]
pub fn site_for(page: &AbsPath, around: Option<&AbsPath>) -> Option<Site> {
    let mut shared: Vec<_> = onyx_platform::user_folders()
        .into_iter()
        .map(|(_, folder)| folder)
        .collect();
    shared.extend(onyx_platform::home_folder());
    shared.extend(AbsPath::parse(std::env::temp_dir()).ok());
    site_among(page, around, &shared)
}

fn site_among(page: &AbsPath, around: Option<&AbsPath>, shared: &[AbsPath]) -> Option<Site> {
    // What is around a shared folder, as `/home`, is shared as well.
    let is_shared = |folder: &Path| shared.iter().any(|it| it.as_path().starts_with(folder));
    let page = page.as_path();
    let around = around.map(AbsPath::as_path);
    if let Some(folder) = around.filter(|it| page.starts_with(it) && !is_shared(it)) {
        return Site::in_folder(page, folder);
    }
    let parent = page.parent()?;
    if is_shared(parent) {
        return Site::among_others(page);
    }
    let mut folders = parent.ancestors().take_while(|it| !is_shared(it));
    let project = folders.find(|folder| folder.join(".git").exists());
    Site::in_folder(page, project.unwrap_or(parent))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_may_use_its_project_but_not_all_downloads() {
        let place = tempfile::tempdir().unwrap();
        let path = |way: &str| AbsPath::parse(place.path().join(way)).unwrap();
        for folder in [
            "home/Downloads/site",
            "home/work/app/.git",
            "home/work/app/dist",
        ] {
            let mut make = std::fs::DirBuilder::new();
            make.recursive(true).create(path(folder).as_path()).unwrap();
        }
        let shared = [path("home"), path("home/Downloads")];
        let site = |page: &str, around: Option<&str>| {
            let around = around.map(path);
            site_among(&path(page), around.as_ref(), &shared)
        };
        let inside = |page: &str, folder: &str| {
            Site::in_folder(path(page).as_path(), path(folder).as_path())
        };
        let alone = |page: &str| Site::among_others(path(page).as_path());

        let built = "home/work/app/dist/index.html";
        assert_eq!(site(built, None), inside(built, "home/work/app"));
        assert_eq!(site(built, Some("home/work")), inside(built, "home/work"));
        // The user works in all of the home folder, which is no project.
        assert_eq!(site(built, Some("home")), inside(built, "home/work/app"));
        assert_eq!(
            site("home/work/a.html", None),
            inside("home/work/a.html", "home/work")
        );
        for page in ["home/Downloads/a.html", "home/a.html", "a.html"] {
            assert_eq!(site(page, None), alone(page), "{page}");
        }
        let page = "home/Downloads/site/a.html";
        assert_eq!(site(page, None), inside(page, "home/Downloads/site"));
    }

    #[test]
    fn a_page_is_made_of_what_is_in_its_folder() {
        let path = |way: &str| AbsPath::parse(std::env::temp_dir().join(way)).unwrap();
        let site = Site::in_folder(path("a/b.html").as_path(), path("a").as_path()).unwrap();
        for (file, is) in [
            ("a/b.html", true),
            ("a/css/c.CSS", true),
            ("a/notes.md", false),
            ("c.css", false),
        ] {
            assert_eq!(is_part(&site, &path(file)), is, "{file}");
        }
    }

    #[test]
    fn pages_are_known_by_their_name() {
        for (name, is) in [
            ("/a.html", true),
            ("/a.HTM", true),
            ("/html", false),
            ("/a.css", false),
        ] {
            let file = AbsPath::parse(std::env::temp_dir().join(&name[1..])).unwrap();
            assert_eq!(is_page(&file), is, "{name}");
        }
    }
}
