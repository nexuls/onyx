//! Cases drawn by hand, and rules that hold for every history.

use std::collections::HashMap;
use std::time::SystemTime;

use proptest::prelude::*;

use super::*;

fn id(number: usize) -> CommitId {
    CommitId::parse(format!("{number:040x}")).unwrap()
}

fn commit(number: usize, parents: &[usize]) -> Commit {
    Commit {
        id: id(number),
        parents: parents.iter().map(|parent| id(*parent)).collect(),
        author: "Ada".into(),
        time: SystemTime::UNIX_EPOCH,
        subject: "Subject".into(),
        references: Vec::new(),
    }
}

/// `*` is the commit, `|` a line that passes and `^` one that ends there, followed by the columns of the lines
/// to its parents. Colours are the numbers in the second text.
fn draw(history: &[(usize, &[usize])]) -> Vec<(String, String)> {
    let mut lanes = Lanes::default();
    let rows = history
        .iter()
        .map(|(number, parents)| lanes.step(&commit(*number, parents)));
    rows.map(|row| {
        let (mut signs, mut hues) = (vec![' '; row.width()], vec![' '; row.width()]);
        let passing = row.passing.iter().map(|line| (line, '|'));
        let ending = row.from_above.iter().map(|line| (line, '^'));
        for (line, sign) in passing.chain(ending).chain([(&row.dot, '*')]) {
            signs[line.column] = sign;
            hues[line.column] = char::from(b'0' + line.hue.0);
        }
        let columns: Vec<_> = row
            .parents
            .iter()
            .map(|line| line.column.to_string())
            .collect();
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
fn a_line_stays_in_its_column_when_one_beside_it_ends() {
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
            ("*| ", "12"),
            ("*| 0", "32"),
            ("*^ ", "32"),
        ],
    );
}

#[test]
fn what_was_merged_before_is_joined() {
    // 1 merges 4, to which the branch of 2 leads already.
    check(
        &[(2, &[4]), (1, &[3, 4]), (3, &[4]), (4, &[])],
        &[
            ("* 0", "0"),
            ("|* 1,0", "01"),
            ("|* 1", "01"),
            ("*^ ", "01"),
        ],
    );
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
        // Where each line is, and to which commit it goes.
        let mut lines: HashMap<usize, (usize, Hue)> = HashMap::new();
        for (number, parents) in history.iter().enumerate() {
            let row = lanes.step(&commit(number, parents));
            let mut sorted: Vec<_> = lines.drain().collect();
            sorted.sort_by_key(|(column, _)| *column);
            let (ending, passing): (Vec<_>, Vec<_>) =
                sorted.into_iter().partition(|(_, (to, _))| *to == number);
            let places = |lines: &[(usize, (usize, Hue))]| -> Vec<_> {
                let lines = lines.iter();
                lines.map(|(column, (_, hue))| Line { column: *column, hue: *hue }).collect()
            };
            prop_assert_eq!(&row.from_above, &places(&ending));
            prop_assert_eq!(&row.passing, &places(&passing));
            if let Some(line) = row.from_above.first() {
                prop_assert_eq!(*line, row.dot);
            }
            prop_assert!(row.passing.iter().all(|line| line.column != row.dot.column));
            // A line below never seems to go on from one that ends here.
            for line in &row.parents {
                let mut ending = row.from_above.iter();
                prop_assert!(*line == row.dot || ending.all(|end| end.column != line.column));
            }
            lines.extend(passing);

            // A branch goes straight on.
            if !parents.is_empty() {
                prop_assert_eq!(row.parents[0], row.dot);
            }
            prop_assert_eq!(row.parents.len(), parents.len());
            for (line, parent) in row.parents.iter().zip(parents) {
                let (to, _) = lines.entry(line.column).or_insert((*parent, line.hue));
                prop_assert_eq!(to, parent);
            }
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
