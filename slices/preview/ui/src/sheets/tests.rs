//! Tests of what is asked for, without drawing anything.

use super::*;

const A4: PageSize = PageSize {
    width: 600.0,
    height: 800.0,
};

fn drawn(part: PagePart) -> Drawn {
    let (image, is_old) = (Arc::new(RenderImage::new(Vec::new())), false);
    Drawn {
        image,
        part,
        is_old,
    }
}

#[test]
fn a_page_is_drawn_as_a_whole_until_that_is_too_much() {
    let mut sheet = Sheet::default();
    let first = whole(A4, 2.0);
    assert_eq!(sheet.missing(A4, 2.0, None), Some(Wanted::Whole(first)));
    sheet.whole = Some(drawn(first));
    assert_eq!(sheet.missing(A4, 2.0, None), None);

    // Now a sixth of the page is as large as the window.
    let seen = Area {
        left: 100.0,
        top: 100.0,
        right: 300.0,
        bottom: 200.0,
    };
    let part = around(A4, 8.0, seen);
    assert_eq!(
        sheet.missing(A4, 8.0, Some(seen)),
        Some(Wanted::Close(part))
    );
    sheet.close = Some(drawn(part));
    assert_eq!(sheet.missing(A4, 8.0, Some(seen)), None);
}

#[test]
fn a_part_is_read_again_only_when_it_is_left() {
    let seen = |top: f32| Area {
        left: 100.0,
        top,
        right: 300.0,
        bottom: top + 100.0,
    };
    let part = around(A4, 8.0, seen(100.0));
    assert_eq!(
        (part.left, part.top, part.width, part.height),
        (0, 400, 3200, 1600)
    );
    assert!(covers(part, 8.0, seen(140.0)) && !covers(part, 8.0, seen(160.0)));
    assert!(!covers(part, 4.0, seen(100.0)));
    // As on a very large screen.
    for (scale, height) in [(24.0, 150.0), (40.0, 200.0)] {
        let seen = Area {
            bottom: height,
            ..seen(0.0)
        };
        let part = around(A4, scale, seen);
        assert!(part.width.max(part.height) <= 4096 && covers(part, scale, seen));
    }
    let edge = around(A4, 8.0, seen(700.0));
    assert_eq!(edge.top + u32::from(edge.height), 6400);
}
