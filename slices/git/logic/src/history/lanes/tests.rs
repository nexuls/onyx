//! Cases drawn by hand, and rules that hold for every history.

use std::collections::BTreeMap;
use std::time::SystemTime;

use proptest::prelude::*;

use super::*;
use crate::{BranchName, Reference};

fn id(number: usize) -> CommitId {
    CommitId::parse(format!("{number:040x}")).unwrap()
}

fn commit(number: usize, parents: &[usize]) -> Commit {
    Commit {
        id: id(number),
        parents: parents.iter().map(|parent| id(*parent)).collect(),
        author: "Ada".into(),
        email: "ada@example.invalid".into(),
        time: SystemTime::UNIX_EPOCH,
        subject: "Subject".into(),
        references: Vec::new(),
        path: None,
    }
}

/// `*` is the commit, `|` a line that passes, `/` one that moves over and `^` one that ends
/// there, followed by the columns of the lines to its parents. Colours are the numbers in
/// the second text.
fn draw(history: &[(usize, &[usize])]) -> Vec<(String, String)> {
    let mut lanes = Lanes::default();
    let rows = history
        .iter()
        .map(|(number, parents)| lanes.step(&commit(*number, parents)));
    rows.map(|row| {
        let (mut signs, mut hues) = (vec![' '; row.width()], vec![' '; row.width()]);
        let passing = row.passing.iter().map(|&Passing { from, to, hue }| {
            let line = Line { column: from, hue };
            (line, if from == to { '|' } else { '/' })
        });
        let ending = row.from_above.iter().map(|line| (*line, '^'));
        for (line, sign) in passing.chain(ending).chain([(row.dot, '*')]) {
            signs[line.column] = sign;
            hues[line.column] = char::from(b'0' + line.hue.shade);
        }
        let columns = row.parents.iter().map(|line| line.column.to_string());
        let columns: Vec<_> = columns.collect();
        let signs = String::from_iter(signs);
        let hues = String::from_iter(hues);
        (
            format!("{} {}", signs.trim_end(), columns.join(",")),
            hues.trim_end().to_owned(),
        )
    })
    .collect()
}

fn check(history: &[(usize, &[usize])], wanted: &[(&str, &str)]) {
    let drawn = draw(history);
    let drawn: Vec<_> = drawn
        .iter()
        .map(|(row, hues)| (row.as_str(), hues.as_str()))
        .collect();
    assert_eq!(drawn, wanted);
}

#[test]
fn a_line_without_branches() {
    check(
        &[(1, &[2]), (2, &[3]), (3, &[])],
        &[("* 0", "0"), ("* 0", "0"), ("* ", "0")],
    );
}

#[test]
fn a_branch_that_was_merged() {
    // 1 merges 3 into 2, and both were made from 4.
    check(
        &[(1, &[2, 3]), (2, &[4]), (3, &[4]), (4, &[])],
        &[
            ("* 0,1", "0"),
            ("*| 0", "01"),
            ("|* 1", "01"),
            ("*^ ", "01"),
        ],
    );
}

#[test]
fn branches_that_go_on_beside_each_other() {
    // 1 and 2 are the ends of two branches from 3.
    check(
        &[(1, &[3]), (2, &[3]), (3, &[4]), (4, &[])],
        &[("* 0", "0"), ("|* 1", "01"), ("*^ 0", "01"), ("* ", "0")],
    );
}

#[test]
fn a_merge_of_many() {
    check(
        &[(1, &[2, 3, 4]), (3, &[5]), (2, &[5]), (4, &[5]), (5, &[])],
        &[
            ("* 0,1,2", "0"),
            ("|*| 1", "012"),
            ("*|| 0", "012"),
            ("||* 2", "012"),
            ("*^^ ", "012"),
        ],
    );
}

#[test]
fn histories_that_have_nothing_to_do_with_each_other() {
    // The column of the first is free again, and takes the next.
    check(
        &[(1, &[4]), (2, &[]), (3, &[]), (4, &[]), (5, &[])],
        &[
            ("* 0", "0"),
            ("|* ", "01"),
            ("|* ", "02"),
            ("* ", "0"),
            ("* ", "3"),
        ],
    );
}

#[test]
fn a_line_moves_over_when_one_beside_it_ends() {
    check(
        &[
            (1, &[]),
            (2, &[5]),
            (3, &[6]),
            (5, &[]),
            (4, &[6]),
            (6, &[]),
        ],
        &[
            ("* ", "0"),
            ("* 0", "1"),
            ("|* 1", "12"),
            ("*/ ", "12"),
            ("|* 1", "23"),
            ("*^ ", "23"),
        ],
    );
}

#[test]
fn a_line_to_the_same_commit_has_the_same_colour() {
    // 1 merges 4, to which the branch of 2 leads already.
    check(
        &[(2, &[4]), (1, &[3, 4]), (3, &[4]), (4, &[])],
        &[
            ("* 0", "0"),
            ("|* 1,2", "01"),
            ("|*| 1", "010"),
            ("*^^ ", "010"),
        ],
    );
}

/// The owner of each dot, where commits have names. Each is followed by its first parent
/// and maybe others.
fn owners(history: &[(usize, &[usize], &[Reference])]) -> Vec<Owner> {
    let mut lanes = Lanes::default();
    let rows = history.iter().map(|(number, parents, names)| {
        let mut commit = commit(*number, parents);
        commit.references = names.to_vec();
        lanes.step(&commit)
    });
    rows.map(|row| row.dot.hue.owner).collect()
}

fn name(name: &str) -> BranchName {
    BranchName::parse(name).unwrap()
}

#[test]
fn a_line_is_of_the_server_until_a_branch_here_has_it_too() {
    let server = [Reference::Remote(name("origin/main"))];
    let here = [Reference::Current(name("main"))];
    // Something to pull, and then something to push.
    let pull: &[(_, &[_], &[_])] = &[(1, &[2], &server), (2, &[3], &here), (3, &[], &[])];
    assert_eq!(
        owners(pull),
        [Owner::Origin, Owner::Current, Owner::Current]
    );
    let push: &[(_, &[_], &[_])] = &[(1, &[2], &here), (2, &[3], &server), (3, &[], &[])];
    assert_eq!(owners(push), [Owner::Current; 3]);
}

#[test]
fn where_lines_meet_the_most_important_goes_on() {
    let side = [Reference::Branch(name("side"))];
    let here = [Reference::Current(name("main"))];
    let tag = [Reference::Tag(name("v1"))];
    let history: &[(_, &[_], &[_])] = &[
        (1, &[4], &side),
        (2, &[3, 4], &here),
        (3, &[4], &[]),
        (4, &[5], &tag),
        (5, &[], &[]),
    ];
    let current = Owner::Current;
    assert_eq!(
        owners(history),
        [Owner::Branch, current, current, current, current]
    );
}

#[test]
fn branches_beside_each_other_have_other_shades() {
    let names = ["a", "b"].map(|branch| [Reference::Branch(name(branch))]);
    let mut lanes = Lanes::default();
    let shades = [1, 2].map(|number| {
        let mut commit = commit(number, &[3]);
        commit.references = names[number - 1].to_vec();
        lanes.step(&commit).dot.hue.shade
    });
    assert_eq!(shades, [0, 1]);
}

/// Parents of each commit, as numbers of later ones. Some name the same twice.
fn histories() -> impl Strategy<Value = Vec<Vec<usize>>> {
    let parents = prop::collection::vec(1_usize..12, 0..4);
    prop::collection::vec(parents, 1..60).prop_map(|mut all| {
        let count = all.len();
        for (number, parents) in all.iter_mut().enumerate() {
            for parent in &mut *parents {
                *parent += number;
            }
            parents.retain(|parent| *parent < count);
        }
        all
    })
}

proptest! {
    #[test]
    fn every_line_leads_from_a_commit_to_its_parents(history in histories()) {
        let mut lanes = Lanes::default();
        // To which commit the line in each column goes.
        let mut lines: Vec<(usize, Hue)> = Vec::new();
        for (number, parents) in history.iter().enumerate() {
            let row = lanes.step(&commit(number, parents));
            let mut below = BTreeMap::new();
            let (mut ending, mut passing) = (row.from_above.iter(), row.passing.iter());
            for (column, (to, hue)) in lines.drain(..).enumerate() {
                if to == number {
                    prop_assert_eq!(ending.next(), Some(&Line { column, hue }));
                } else {
                    let line = passing.next().unwrap();
                    prop_assert_eq!((line.from, line.hue), (column, hue));
                    prop_assert!(line.to <= line.from);
                    prop_assert_eq!(below.insert(line.to, (to, hue)), None);
                }
            }
            prop_assert_eq!((ending.next(), passing.next()), (None, None));
            if let Some(line) = row.from_above.first() {
                prop_assert_eq!(*line, row.dot);
            }

            // A branch goes straight on, and what was merged comes from the right.
            if !parents.is_empty() {
                prop_assert_eq!(row.parents[0], row.dot);
            }
            prop_assert!(row.parents.iter().skip(1).all(|line| line.column > row.dot.column));
            prop_assert_eq!(row.parents.len(), parents.len());
            for (line, parent) in row.parents.iter().zip(parents) {
                prop_assert_eq!(below.insert(line.column, (*parent, line.hue)), None);
            }
            // No column is empty.
            prop_assert!(below.keys().copied().eq(0..below.len()));
            prop_assert!(below.len() <= row.width());
            lines.extend(below.into_values());
        }
        prop_assert!(lines.is_empty());
        prop_assert!(lanes.columns.is_empty());
    }

    #[test]
    fn a_graph_goes_on_from_any_place(history in histories(), cut in 0_usize..60) {
        let step = |lanes: &mut Lanes, (number, parents): (usize, &Vec<usize>)| {
            lanes.step(&commit(number, parents))
        };
        let mut lanes = Lanes::default();
        let whole: Vec<_> = history.iter().enumerate().map(|at| step(&mut lanes, at)).collect();
        let mut lanes = Lanes::default();
        for at in history.iter().enumerate().take(cut) {
            step(&mut lanes, at);
        }
        let mut kept = lanes.clone();
        drop(lanes);
        let rest: Vec<_> = history.iter().enumerate().skip(cut).map(|at| step(&mut kept, at)).collect();
        prop_assert_eq!(&rest[..], &whole[cut.min(whole.len())..]);
    }
}
