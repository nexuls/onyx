//! A merge in the hostile repository, and the way back out of it.

use std::collections::BTreeSet;

use onyx_git::{Action, ActionError, ConfirmedAbort, Files, Merging, Programs, Read};
use onyx_jobs::Control;

use super::around;
use super::traps::Hostile;

#[test]
fn a_merge_asks_first_and_stays_out_of_submodules() {
    let control = Control::default();
    for action in [
        Action::Merge,
        Action::ConcludeMerge,
        Action::AbortMerge(ConfirmedAbort::by_the_user()),
    ] {
        let hostile = Hostile::new();
        let git = |words: &[&str]| hostile.repo.git(words);
        git(&["config", "branch.main.remote", "."]);
        git(&["config", "branch.main.merge", "refs/heads/side"]);
        // Aborting would go into submodules with this.
        git(&["config", "submodule.recurse", "true"]);
        if action != Action::Merge {
            // As if one had stopped, which the traps would not let happen.
            let side = git(&["rev-parse", "side"]);
            let side = String::from_utf8(side).unwrap();
            hostile.repo.write(".git/MERGE_HEAD", &side);
        }
        hostile.touch();
        let repository = around(&hostile);
        // Trying a merge runs none of its programs either. Without a conflict there would be
        // nothing to merge with one.
        let merging = if action == Action::Merge {
            Merging::Upstream
        } else {
            Merging::UnderWay
        };
        let _ = repository.read(&Read::Merged(merging), &control);
        if action != Action::Merge {
            repository
                .read(&Read::Files(Files::OfMerge), &control)
                .unwrap();
        }
        let act = |accepted| repository.act(&action, &accepted, |_| {}, &control);
        let Err(ActionError::Unknown(programs)) = act(Programs::default()) else {
            panic!("{action:?} did not ask");
        };
        assert_eq!(hostile.sprung(), BTreeSet::new(), "{action:?}");
        // Some of the traps make git fail.
        let _ = act(programs);
        let sprung = hostile.sprung();
        assert!(!sprung.is_empty(), "{action:?} did nothing");
        assert!(!sprung.contains("module"), "{action:?}");
    }
}
