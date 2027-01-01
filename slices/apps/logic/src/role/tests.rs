//! Tests with a desktop that has only folders.

use onyx_testkit::Tree;

use super::*;

const PORTALS: &str = "config/xdg-desktop-portal/niri-portals.conf";
const SERVICE: &str = "data/dbus-1/services/org.freedesktop.FileManager1.service";
const ICON: &str = "data/icons/hicolor/scalable/apps/onyx.svg";

fn path(tree: &Tree, name: &str) -> AbsPath {
    AbsPath::parse(tree.at(name)).unwrap()
}

fn desktop(tree: &Tree, program: &str) -> Desktop {
    let program = path(tree, program);
    let (data, config) = (path(tree, "data"), path(tree, "config"));
    Desktop::new(&program, data, config, "niri", vec![tree.at("system")]).unwrap()
}

fn text(tree: &Tree, name: &str) -> String {
    std::fs::read_to_string(tree.at(name)).unwrap()
}

#[test]
fn the_file_manager_before_comes_back() {
    let tree = Tree::new(&[]);
    let before = "[Default Applications]\ninode/directory=other.desktop;\n";
    tree.write("config/mimeapps.list", before);
    let here = desktop(&tree, "onyx");
    assert!(!has_role(&here, Role::FileManager));

    take_role(&here, Role::FileManager).unwrap();
    assert!(has_role(&here, Role::FileManager));
    let list = text(&tree, "config/mimeapps.list");
    assert!(list.contains("inode/directory=onyx-open.desktop;other.desktop;"));
    // Another Onyx does not have it, but can take it over.
    let there = desktop(&tree, "newer onyx");
    assert!(!has_role(&there, Role::FileManager));
    take_role(&there, Role::FileManager).unwrap();
    assert!(has_role(&there, Role::FileManager) && !has_role(&here, Role::FileManager));

    leave_role(&there, Role::FileManager).unwrap();
    let list = text(&tree, "config/mimeapps.list");
    assert!(list.starts_with(before) && !list.contains("onyx"), "{list}");
    assert!(!tree.at(SERVICE).exists());
}

#[test]
fn the_file_of_somebody_else_is_never_replaced() {
    let tree = Tree::new(&[]);
    tree.write(SERVICE, "mine");
    let here = desktop(&tree, "onyx");
    let taken = take_role(&here, Role::FileManager);
    assert!(matches!(taken, Err(RoleError::Taken(_))));
    assert!(
        !tree.at("config/mimeapps.list").exists(),
        "nothing was begun"
    );
    leave_role(&here, Role::FileManager).unwrap();
    assert_eq!(text(&tree, SERVICE), "mine");
}

#[test]
fn the_icon_comes_and_goes_with_the_file_manager() {
    let tree = Tree::new(&[]);
    let here = desktop(&tree, "onyx");
    take_role(&here, Role::FileManager).unwrap();
    assert!(text(&tree, ICON).starts_with("<svg"));
    // Versions before this one wrote none, so the switch has to offer it.
    own_file::remove(&path(&tree, ICON)).unwrap();
    assert!(!has_role(&here, Role::FileManager));
    // The icon of an older Onyx makes room for the new one.
    tree.write(ICON, &format!("<svg/>\n{ICON_MARK}\n"));
    take_role(&here, Role::FileManager).unwrap();
    assert!(text(&tree, ICON).contains("<title>Onyx</title>"));
    assert!(has_role(&here, Role::FileManager));
    leave_role(&here, Role::FileManager).unwrap();
    assert!(!tree.at(ICON).exists());
}

#[test]
fn an_icon_that_is_there_already_stays() {
    let tree = Tree::new(&[]);
    tree.write(ICON, "<svg>mine</svg>");
    let here = desktop(&tree, "onyx");
    take_role(&here, Role::FileManager).unwrap();
    assert!(has_role(&here, Role::FileManager));
    leave_role(&here, Role::FileManager).unwrap();
    assert_eq!(text(&tree, ICON), "<svg>mine</svg>");
}

#[test]
fn the_dialogs_of_the_system_are_hidden_and_come_back() {
    let tree = Tree::new(&[]);
    let systems = "[preferred]\ndefault=gtk\nscreen=gnome\n";
    tree.write("system/xdg-desktop-portal/niri-portals.conf", systems);
    let here = desktop(&tree, "onyx");
    take_role(&here, Role::FileDialogs).unwrap();
    assert!(has_role(&here, Role::FileDialogs));
    // The others have to be in there, since only one file counts.
    assert!(text(&tree, PORTALS).contains("default=gtk\nscreen=gnome\n"));
    leave_role(&here, Role::FileDialogs).unwrap();
    assert!(!has_role(&here, Role::FileDialogs));
    assert!(!tree.at(PORTALS).exists());

    // What the user has changed in it meanwhile stays.
    take_role(&here, Role::FileDialogs).unwrap();
    let changed = text(&tree, PORTALS).replace("screen=gnome", "screen=wlr");
    tree.write(PORTALS, &changed);
    leave_role(&here, Role::FileDialogs).unwrap();
    let left = "[preferred]\ndefault=gtk\nscreen=wlr\n";
    assert_eq!(text(&tree, PORTALS), left);
}

#[test]
fn dialogs_that_the_user_has_chosen_come_next() {
    let tree = Tree::new(&[]);
    let before = "[preferred]\ndefault=gtk\n";
    tree.write(PORTALS, before);
    let here = desktop(&tree, "onyx");
    take_role(&here, Role::FileDialogs).unwrap();
    assert!(has_role(&here, Role::FileDialogs));
    assert!(text(&tree, PORTALS).contains("FileChooser=onyx;gtk;\n"));
    leave_role(&here, Role::FileDialogs).unwrap();
    assert_eq!(text(&tree, PORTALS), before);
}
