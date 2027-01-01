//! What a page gets, and what it does not.

#![allow(
    clippy::disallowed_methods,
    reason = "it writes only into a temporary folder"
)]

use std::fs;

use super::*;

/// A project with a secret beside it.
fn project() -> (tempfile::TempDir, PathBuf) {
    let place = tempfile::tempdir().unwrap();
    let root = place.path().join("project");
    fs::create_dir_all(root.join("css")).unwrap();
    fs::create_dir_all(root.join(".git")).unwrap();
    for (name, text) in [
        ("index.html", "<p>"),
        ("css/a b.css", "p {}"),
        ("css/index.html", "css"),
        ("main.js", "0123456789"),
        ("data.json", "{}"),
        (".env", "secret"),
        (".git/config", "secret"),
        ("../secret.txt", "secret"),
    ] {
        fs::write(root.join(name), text).unwrap();
    }
    (place, root)
}

#[test]
fn a_page_gets_what_is_in_its_folder() {
    let (_place, root) = project();
    let site = Site::in_folder(&root.join("index.html"), &root).unwrap();
    assert_eq!(site.way(), "/index.html");
    assert_eq!(site.file(), Some(root.join("index.html")));
    for (way, kind, text) in [
        ("/index.html", "text/html", "<p>"),
        ("/css/a%20b.css?v=1", "text/css", "p {}"),
        ("/css/../main.js", "text/javascript", "0123456789"),
        ("/data.json#x", "application/json", "{}"),
        ("/css", "text/html", "css"),
        ("/", "text/html", "<p>"),
    ] {
        let piece = site.read(way, None).unwrap();
        assert_eq!((piece.kind, piece.bytes), (kind, text.into()), "{way}");
        assert_eq!(piece.part, None);
    }
}

#[test]
fn a_page_gets_nothing_else() {
    let (_place, root) = project();
    #[cfg(unix)]
    std::os::unix::fs::symlink(root.join("../secret.txt"), root.join("link.txt")).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(root.join(".env"), root.join("env.txt")).unwrap();
    let site = Site::in_folder(&root.join("index.html"), &root).unwrap();
    let mut ways = vec![
        "/../secret.txt",
        "/%2e%2e/secret.txt",
        "/..%2fsecret.txt",
        "/css/../../secret.txt",
        "/.env",
        "/.git/config",
        "//%2e%2e/secret.txt",
    ];
    if cfg!(unix) {
        ways.extend(["/link.txt", "/env.txt"]);
    }
    for way in ways {
        assert_eq!(site.read(way, None), Err(Denied::Forbidden), "{way}");
    }
    for way in ["/%2fetc%2fhostname", "/nothing.css", "/%zz"] {
        assert!(site.read(way, None).is_err(), "{way}");
    }
    assert_eq!(
        Site::in_folder(Path::new("/a/b.html"), Path::new("/c")),
        None
    );
}

#[test]
fn among_unrelated_files_a_page_gets_only_its_parts() {
    let (_place, root) = project();
    let site = Site::among_others(&root.join("index.html")).unwrap();
    assert!(site.read("/main.js", None).is_ok());
    assert_eq!(site.read("/data.json", None), Err(Denied::Forbidden));
}

#[test]
fn films_come_in_pieces() {
    let (_place, root) = project();
    let site = Site::in_folder(&root.join("index.html"), &root).unwrap();
    for (range, text, part) in [
        ("bytes=2-4", "234", Some((2, 10))),
        ("bytes=7-", "789", Some((7, 10))),
        ("bytes=-2", "89", Some((8, 10))),
        ("bytes=0-99", "0123456789", Some((0, 10))),
        ("bytes=10-", "0123456789", None),
        ("lines=1-2", "0123456789", None),
    ] {
        let piece = site.read("/main.js", Some(range)).unwrap();
        assert_eq!((piece.bytes, piece.part), (text.into(), part), "{range}");
    }
}

#[test]
fn what_a_build_makes_finds_its_files() {
    let (_place, root) = project();
    fs::create_dir_all(root.join("dist/assets")).unwrap();
    fs::write(root.join("dist/index.html"), "built").unwrap();
    fs::write(root.join("dist/assets/app.js"), "app").unwrap();
    let site = Site::in_folder(&root.join("dist/index.html"), &root).unwrap();
    for (way, text) in [("/assets/app.js", "app"), ("/dist/assets/app.js", "app")] {
        assert_eq!(site.read(way, None).unwrap().bytes, text.as_bytes());
    }
    assert_eq!(site.read("/.env", None), Err(Denied::Forbidden));
    assert_eq!(site.read("/assets/other.js", None), Err(Denied::Missing));
}
