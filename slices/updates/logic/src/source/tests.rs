//! Tests of whole updates, with a small server on this computer.

use std::fs;
use std::io::Write as _;
use std::sync::Arc;

use onyx_core::AbsPath;
use onyx_testkit::Tree;

use super::*;
use crate::Restart;
use crate::testing::{NEW, Signer, release, serve};

fn image(tree: &Tree) -> Installed {
    Installed::AppImage(AbsPath::parse(tree.at("Onyx.AppImage")).unwrap())
}

fn offered(source: &Source, installed: &Installed) -> Offer {
    let own = "0.1.0".parse().unwrap();
    source.look(own, installed, false).unwrap().unwrap()
}

#[test]
fn a_new_version_takes_the_place_of_the_old_one() {
    let tree = Tree::new(&["Onyx.AppImage = the old version"]);
    let installed = image(&tree);
    let source = release(&Signer::new(), &installed, NEW);
    let offer = offered(&source, &installed);
    assert_eq!(offer.version.to_string(), "9.0.0");
    let download = Arc::new(source.load(&offer, &installed, |_| true).unwrap());
    let old = || fs::read(tree.at("Onyx.AppImage")).unwrap();
    assert_eq!(
        old(),
        b"the old version",
        "nothing happens before the user says so"
    );

    let restart = download.install().unwrap();
    assert_eq!(old(), NEW);
    assert!(
        matches!(restart, Restart::Start(image) if image.as_path() == tree.at("Onyx.AppImage"))
    );
    let folder = download.folder().to_path_buf();
    drop(download);
    assert!(!folder.exists());
}

#[test]
fn what_is_not_ours_is_never_used() {
    let tree = Tree::new(&["Onyx.AppImage = the old version"]);
    let installed = image(&tree);
    let signer = Signer::new();
    // Another file of the same length, and a release that somebody else has signed.
    let changed = release(&signer, &installed, b"the bad version");
    let mut foreign = release(&Signer::new(), &installed, NEW);
    foreign.key = Some(signer.key());
    for source in [changed, foreign] {
        let offer = offered(&source, &installed);
        let loaded = source.load(&offer, &installed, |_| true);
        assert!(matches!(loaded, Err(Trouble::NotSigned)));
    }
    let source = release(&signer, &installed, NEW);
    let download = source.load(&offered(&source, &installed), &installed, |_| true);
    let download = Arc::new(download.unwrap());
    // Changed while it waited.
    let file = fs::read_dir(download.folder()).unwrap().next().unwrap();
    let mut file = fs::File::options()
        .append(true)
        .open(file.unwrap().path())
        .unwrap();
    file.write_all(b"!").unwrap();
    assert!(matches!(download.install(), Err(Trouble::NotSigned)));
    let old = fs::read(tree.at("Onyx.AppImage")).unwrap();
    assert_eq!(old, b"the old version");
}

#[test]
fn a_server_that_sends_too_much_or_nothing_is_no_harm() {
    let tree = Tree::new(&["Onyx.AppImage = 1"]);
    let installed = image(&tree);
    let endless = vec![b'x'; 1 << 20];
    let source = release(&Signer::new(), &installed, &endless);
    let offer = offered(&source, &installed);
    let loaded = source.load(&offer, &installed, |_| true);
    assert!(matches!(loaded, Err(Trouble::NoSense)));

    let own = "0.1.0".parse().unwrap();
    let nobody = Source::at(&serve(Vec::new()), Signer::new().key());
    let found = nobody.look(own, &installed, false);
    assert!(matches!(found, Err(Trouble::NoAnswer)));
}

#[test]
fn without_a_key_there_is_only_a_page() {
    let tree = Tree::new(&["Onyx.AppImage = 1"]);
    let installed = image(&tree);
    let mut source = release(&Signer::new(), &installed, NEW);
    source.key = None;
    assert_eq!(offered(&source, &installed).package, None);
}
