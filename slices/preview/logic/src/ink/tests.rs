//! Tests of drawing on slides.

use super::*;
use crate::Hue;

const PEN: Pen = Pen {
    hue: Hue::Red,
    width: 4.0,
};

const fn at(x: f32, y: f32) -> Spot {
    Spot { x, y }
}

fn stroke(points: &[Spot]) -> Mark {
    Mark::Stroke {
        points: points.to_vec(),
        pen: PEN,
    }
}

const fn shape(shape: Shape, to: Spot) -> Mark {
    Mark::Shape {
        shape,
        from: at(0.0, 0.0),
        to,
        pen: PEN,
    }
}

fn words(text: &str) -> Mark {
    Mark::Text {
        at: at(100.0, 100.0),
        words: text.into(),
        hue: Hue::Blue,
        height: 20.0,
        length: 60.0,
    }
}

#[test]
fn each_slide_keeps_what_was_drawn_on_it() {
    let mut ink = Ink::default();
    ink.add(2, stroke(&[at(0.0, 0.0), at(10.0, 0.0)]));
    assert_eq!((ink.on(2).len(), ink.on(3).len()), (1, 0));
    ink.add(3, words("here"));
    ink.clear(2);
    assert_eq!((ink.on(2).len(), ink.on(3).len()), (0, 1));
    ink.undo(2);
    assert_eq!(ink.on(2).len(), 1);
    ink.clear_all();
    assert!(ink.is_empty());
}

#[test]
fn steps_are_taken_back_and_done_again() {
    let mut ink = Ink::default();
    ink.add(0, stroke(&[at(0.0, 0.0)]));
    ink.add(0, words("one"));
    ink.undo(0);
    assert_eq!(ink.on(0).len(), 1);
    ink.redo(0);
    assert_eq!(ink.on(0).len(), 2);
    ink.undo(0);
    // Something new, and what was taken back is gone.
    ink.add(0, words("two"));
    ink.redo(0);
    assert_eq!(*ink.on(0)[1], words("two"));
    for _ in 0..5 {
        ink.undo(0);
    }
    assert!(ink.is_empty() && !ink.has_before(0));
}

#[test]
fn a_click_draws_a_dot_but_no_shape() {
    let mut ink = Ink::default();
    ink.add(0, shape(Shape::Rectangle, at(1.0, 1.0)));
    ink.add(0, words("  "));
    assert!(ink.is_empty() && !ink.has_before(0));
    ink.add(0, stroke(&[at(5.0, 5.0)]));
    assert_eq!(ink.on(0).len(), 1);
}

#[test]
fn the_eraser_takes_what_it_touches() {
    let line = [at(0.0, 0.0), at(100.0, 0.0)];
    let to = at(100.0, 50.0);
    for (mark, spot, is_hit) in [
        // Between two points, and at the edge of the line.
        (stroke(&line), at(50.0, 6.0), true),
        (stroke(&line), at(50.0, 8.0), false),
        (stroke(&line[..1]), at(3.0, 0.0), true),
        // A shape is only its line.
        (shape(Shape::Rectangle, to), at(100.0, 25.0), true),
        (shape(Shape::Rectangle, to), at(50.0, 25.0), false),
        (shape(Shape::Ellipse, to), at(50.0, 0.0), true),
        (shape(Shape::Ellipse, to), at(0.0, 0.0), false),
        (words("here"), at(150.0, 110.0), true),
        (words("here"), at(170.0, 110.0), false),
    ] {
        let mut ink = Ink::default();
        ink.add(0, mark.clone());
        assert_eq!(
            ink.erase(0, (spot, spot), 5.0),
            is_hit,
            "{mark:?} at {spot:?}"
        );
        assert_eq!(ink.is_empty(), is_hit);
    }
}

#[test]
fn even_shapes_are_square_or_level() {
    for (kind, to, even) in [
        (Shape::Rectangle, at(30.0, -10.0), at(30.0, -30.0)),
        (Shape::Ellipse, at(-5.0, 20.0), at(-20.0, 20.0)),
        (Shape::Line, at(50.0, 4.0), at(50.16, 0.0)),
        (Shape::Arrow, at(30.0, 30.0), at(30.0, 30.0)),
    ] {
        let mut mark = shape(kind, at(0.0, 0.0));
        mark.go_on(to, Form::Even);
        let Mark::Shape { to, .. } = mark else {
            unreachable!("it was a shape");
        };
        let off = (to.x - even.x).abs() + (to.y - even.y).abs();
        assert!(off < 0.1, "{kind:?}: {to:?}");
    }
}

#[test]
fn a_hand_that_rests_adds_no_points() {
    let mut mark = stroke(&[at(0.0, 0.0)]);
    for x in [0.1, 0.2, 0.3, 5.0, 5.1] {
        mark.go_on(at(x, 0.0), Form::Free);
    }
    assert_eq!(mark, stroke(&[at(0.0, 0.0), at(5.0, 0.0)]));
}

#[test]
fn an_endless_line_goes_on_as_another_one() {
    let mut mark = stroke(&[at(0.0, 0.0)]);
    for x in 1..2500_u16 {
        assert_eq!(mark.next_part(), None);
        mark.go_on(at(f32::from(x) * 2.0, 0.0), Form::Free);
    }
    assert_eq!(mark.next_part(), Some(stroke(&[at(4998.0, 0.0)])));
}

#[test]
fn words_are_found_where_they_begin() {
    let mut ink = Ink::default();
    ink.show(3, Arc::new(vec![Arc::new(words("here"))]));
    assert!(ink.words_from(3, at(100.004, 100.0)).is_some());
    assert!(ink.words_from(3, at(101.0, 100.0)).is_none());
    assert_eq!(ink.slides().count(), 1);
}

#[test]
fn words_are_changed_in_one_step() {
    let mut ink = Ink::default();
    ink.add(0, words("old"));
    let old = ink.words_at(0, at(110.0, 110.0)).unwrap();
    ink.replace(0, &old, words("new"));
    assert_eq!(*ink.on(0)[0], words("new"));
    ink.undo(0);
    assert_eq!(*ink.on(0)[0], words("old"));
    ink.replace(0, &old, words(""));
    assert!(ink.is_empty());
    assert!(ink.words_at(0, at(110.0, 110.0)).is_none());
}
