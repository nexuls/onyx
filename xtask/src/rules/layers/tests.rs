//! Tests for the layer rule, on a made-up workspace.

use super::*;

fn crate_at<'a>(folder: &'a str, name: &str, dependencies: &[&str]) -> Member<'a> {
    Member {
        name: name.to_owned(),
        layer: Layer::parse(Path::new(folder)),
        dependencies: dependencies
            .iter()
            .map(|name| Dependency {
                name: (*name).to_owned(),
                for_tests: false,
            })
            .collect(),
    }
}

/// How many problems one crate has inside a typical workspace.
fn problems(folder: &str, dependencies: &[&str]) -> usize {
    check(&[
        crate_at("foundation/core", "core", &[]),
        crate_at("foundation/fs", "fs", &["core"]),
        crate_at("foundation/ui", "ui", &["core", "gpui-kit"]),
        crate_at("foundation/talk", "talk", &["serde"]),
        crate_at("foundation/testkit", "testkit", &["core"]),
        crate_at("slices/browse/logic", "browse", &["core", "fs"]),
        crate_at("slices/browse/ui", "browse-ui", &["core", "ui", "browse"]),
        crate_at(folder, "subject", dependencies),
    ])
    .len()
}

#[test]
fn dependencies_that_point_down_are_fine() {
    assert_eq!(
        problems(
            "app/onyx",
            &["core", "fs", "ui", "browse", "browse-ui", "gpui-kit"]
        ),
        0
    );
    assert_eq!(
        problems("slices/search/logic", &["core", "fs", "thiserror"]),
        0
    );
}

#[test]
fn logic_must_not_use_gpui() {
    for folder in ["slices/search/logic", "foundation/core", "foundation/jobs"] {
        assert_eq!(problems(folder, &["gpui-kit"]), 1, "{folder}");
        assert_eq!(problems(folder, &["ui"]), 1, "{folder}");
    }
}

#[test]
fn slices_must_not_know_each_other() {
    assert_eq!(problems("slices/search/logic", &["browse"]), 1);
    assert_eq!(problems("slices/search/ui", &["browse"]), 1);
    assert_eq!(problems("slices/search/ui", &["browse-ui"]), 1);
}

#[test]
fn views_must_not_reach_the_file_system() {
    assert_eq!(problems("slices/search/ui", &["fs"]), 1);
}

#[test]
fn the_protocol_of_talks_stands_alone() {
    assert_eq!(problems("slices/guests/logic", &["core", "talk"]), 0);
    assert_eq!(problems("slices/guests/ui", &["ui", "talk"]), 0);
    assert_eq!(problems("foundation/talk", &["core"]), 1);
    assert_eq!(problems("foundation/fs", &["talk"]), 1);
}

#[test]
fn test_helpers_are_for_tests_only() {
    let mut member = crate_at("foundation/jobs", "jobs", &["testkit"]);
    let testkit = || crate_at("foundation/testkit", "testkit", &[]);
    assert_eq!(
        check(&[testkit(), crate_at("foundation/jobs", "jobs", &["testkit"])]).len(),
        1
    );
    member.dependencies[0].for_tests = true;
    assert_eq!(check(&[testkit(), member]).len(), 0);
}

#[test]
fn a_crate_in_an_unknown_folder_is_reported() {
    assert_eq!(problems("misc/helpers", &[]), 1);
}
