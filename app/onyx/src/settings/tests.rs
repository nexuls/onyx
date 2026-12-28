//! Tests of the list of shortcuts. How the dialog acts is tested with the
//! window around it, in `shell/tests/settings.rs`.

use std::collections::{HashMap, HashSet};

use gpui_kit::TestAppContext;
use onyx_ui::Shortcut;

use super::*;

fn bind_keys(cx: &mut TestAppContext) {
    cx.update(crate::keys::init);
}

#[gpui_kit::test]
fn every_command_with_a_key_is_in_the_list(cx: &mut TestAppContext) {
    bind_keys(cx);
    let groups = actions::all_shortcuts();
    let shortcuts = groups.iter().flat_map(|group| &group.shortcuts);
    let listed: HashSet<_> = shortcuts.flat_map(Shortcut::commands).collect();
    cx.update(|cx| {
        let bindings = cx.key_bindings();
        let bindings = bindings.borrow();
        let bound = bindings.bindings().map(|binding| binding.action().name());
        // Unbinds a key in one place, which is nothing to know about.
        let bound: HashSet<_> = bound.filter(|name| !name.ends_with("NoAction")).collect();
        let forgotten: Vec<_> = bound
            .difference(&listed)
            // One line stands for all nine.
            .filter(|name| **name != "tabs::SelectTab")
            .collect();
        assert!(bound.len() > 40, "{bound:?}");
        assert!(forgotten.is_empty(), "{forgotten:?}");
    });
}

#[gpui_kit::test]
fn every_line_of_the_list_has_a_key(cx: &mut TestAppContext) {
    // Has the keys of its text fields, which are in the list as well.
    cx.update(gpui_kit::init);
    bind_keys(cx);
    cx.update(|cx| {
        for shortcut in actions::all_shortcuts()
            .iter()
            .flat_map(|group| &group.shortcuts)
        {
            assert!(!shortcut.keys(cx).is_empty(), "{}", shortcut.title);
        }
    });
}

#[gpui_kit::test]
fn no_key_does_two_things_in_one_place(cx: &mut TestAppContext) {
    bind_keys(cx);
    cx.update(|cx| {
        let bindings = cx.key_bindings();
        let bindings = bindings.borrow();
        let mut meanings: HashMap<String, &str> = HashMap::new();
        for binding in bindings.bindings() {
            let place = binding.predicate().map(|place| place.to_string());
            let key = format!("{:?} in {place:?}", binding.keystrokes());
            let action = binding.action().name();
            let other = meanings.insert(key.clone(), action);
            assert!(
                other.is_none_or(|other| other == action),
                "{key}: {action} and {other:?}"
            );
        }
    });
}

#[test]
fn a_page_is_found_by_its_name_and_other_names() {
    assert!(Page::Files.is_about("folders") && Page::Files.is_about("view"));
    assert!(Page::Appearance.is_about("theme"));
    // Its lines are found one by one.
    assert!(!Page::Files.is_about("hidden"));
}
