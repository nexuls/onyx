//! Tests of finding letters and places, on letters of a known size.

use super::*;

/// Letters of 10 by 10 on lines of 20.
fn words(text: &str) -> Words {
    let mut words = Words::default();
    let (mut across, mut down) = (0.0, 0.0);
    for letter in text.chars() {
        if letter == '\n' {
            words.push(letter, Area::between((across, down), (across, down)));
            (across, down) = (0.0, down + 20.0);
        } else {
            words.push(
                letter,
                Area::between((across, down), (across + 10.0, down + 10.0)),
            );
            across += 10.0;
        }
    }
    words
}

#[test]
fn a_point_finds_the_nearest_place_between_letters() {
    let words = words("black\nonyx");
    assert_eq!(words.between_letters_at((12.0, 5.0)), 1);
    assert_eq!(words.between_letters_at((18.0, 5.0)), 2);
    assert_eq!(words.between_letters_at((-9.0, 25.0)), 6);
    assert_eq!(words.between_letters_at((900.0, 24.0)), 10);
    assert!(words.is_text_at((12.0, 5.0)) && !words.is_text_at((90.0, 5.0)));
    assert_eq!(Words::default().between_letters_at((1.0, 1.0)), 0);
}

#[test]
fn chosen_letters_have_a_rectangle_for_each_line() {
    let words = words("black\nonyx");
    assert_eq!(words.text(3..8), "ck\non");
    let lines = words.lines(3..8);
    assert_eq!(
        lines,
        [
            Area::between((30.0, 0.0), (50.0, 10.0)),
            Area::between((0.0, 20.0), (20.0, 30.0)),
        ]
    );
    assert_eq!(words.lines(8..99), []);
}

#[test]
fn words_end_where_letters_do() {
    let words = words("it is black, all");
    assert_eq!(words.word_at(8), 6..11);
    assert_eq!(words.word_at(6), 6..11);
    assert_eq!(words.word_at(99), 13..16);
    assert_eq!(Words::default().word_at(3), 0..0);
}

#[test]
fn a_line_is_all_that_stands_beside_a_letter() {
    let words = words("black\nonyx");
    assert_eq!(words.line_at(2), 0..5);
    assert_eq!(words.line_at(99), 6..10);
    assert_eq!(Words::default().line_at(3), 0..0);
}

#[test]
fn words_are_found_across_lines() {
    let words = words("Black onyx,\nBLACK\nOnyx");
    assert_eq!(find_in(words.all(), "black  ONYX"), [0..10, 12..22]);
    assert_eq!(find_in(words.all(), " "), Vec::<Range<usize>>::new());
}

#[test]
fn an_answer_without_sense_is_refused() {
    let mut short = words("ab");
    short.areas.pop();
    assert_eq!(short.checked(1), None);
    let mut strange = words("a");
    strange.areas[0].left = f32::NAN;
    assert_eq!(strange.checked(1), None);
    let mut linked = words("a");
    for page in [0, 7] {
        linked.links.push(PageLink {
            area: Area::default(),
            target: Target::Place(Place { page, top: 0.0 }),
        });
    }
    assert_eq!(linked.checked(3).unwrap().links.len(), 1);
}

#[test]
fn letters_of_a_squeezed_table_are_tiny() {
    let words = |height: f32| {
        let mut words = Words::default();
        for letter in "abc".chars() {
            words.push(letter, Area::between((0.0, 0.0), (1.0, height)));
        }
        words
    };
    assert!(words(1.5).are_tiny() && !words(4.0).are_tiny());
    assert!(!Words::default().are_tiny());
}
