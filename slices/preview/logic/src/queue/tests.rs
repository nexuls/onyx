//! With real helpers: the test program is started again as one, see [`helper`].

use std::fmt::Write as _;
use std::io::Write as _;

use onyx_testkit::Tree;

use super::*;

mod thumbnails;

const SIDE: Side = Side::LARGEST;
const DRAWING: &str = "<svg xmlns='http://www.w3.org/2000/svg' width='8' height='4'/>";

fn previews() -> Previews {
    previews_with(None, |_, _| Place::Passing)
}

fn previews_with(folder: Option<AbsPath>, place: fn(&AbsPath, &AbsPath) -> Place) -> Previews {
    let name = "queue::tests::helper";
    let arguments = [
        "--exact",
        name,
        "--ignored",
        "--nocapture",
        "--test-threads=1",
    ];
    let store = Store { folder, place };
    Previews::with(&Program::this(&arguments).unwrap(), store)
}

#[test]
#[ignore = "this is the helper of the other tests"]
fn helper() {
    helper::serve();
}

fn tree(files: &[(&str, &[u8])]) -> Tree {
    let names: Vec<_> = files.iter().map(|(name, _)| *name).collect();
    let tree = Tree::new(&names);
    for (name, content) in files {
        let file = std::fs::OpenOptions::new().write(true).open(tree.at(name));
        file.unwrap().write_all(content).unwrap();
    }
    tree
}

fn read(previews: &Previews, tree: &Tree, name: &str, urgency: Urgency) -> Answer {
    let path = AbsPath::parse(tree.at(name)).unwrap();
    previews
        .read(path, Side::new(64), urgency)
        .recv_blocking()
        .unwrap()
}

fn work(name: &str, urgency: Urgency) -> (Work, Receiver<Answer>) {
    let (answer, receiver) = async_channel::bounded(1);
    let path = AbsPath::parse(std::env::temp_dir().join(name)).unwrap();
    (
        Work {
            path,
            side: SIDE,
            urgency,
            wish: Wish::Full(answer),
        },
        receiver,
    )
}

/// The start of a PNG that says how large it is, and has nothing else.
fn huge_png() -> Vec<u8> {
    let mut chunk = b"IHDR".to_vec();
    chunk.extend(60_000_u32.to_be_bytes());
    chunk.extend(60_000_u32.to_be_bytes());
    chunk.extend([8, 6, 0, 0, 0]);
    let sum = chunk.iter().fold(u32::MAX, |sum, byte| {
        (0..8).fold(sum ^ u32::from(*byte), |sum, _| {
            (sum >> 1) ^ (0xedb8_8320 & (sum & 1).wrapping_neg())
        })
    });
    let mut bytes = b"\x89PNG\r\n\x1a\n\0\0\0\x0d".to_vec();
    bytes.extend(chunk);
    bytes.extend((!sum).to_be_bytes());
    bytes.extend(b"\0\0\0\0IDAT\x35\xaf\x06\x1e");
    bytes
}

/// Each group shows the one before ten times, 10^30 shapes in the end.
fn growing_svg() -> String {
    let mut svg = "<svg xmlns='http://www.w3.org/2000/svg'><rect id='a0' width='9'/>".to_owned();
    for step in 1..=30 {
        write!(svg, "<g id='a{step}'>").unwrap();
        for _ in 0..10 {
            write!(svg, "<use href='#a{}'/>", step - 1).unwrap();
        }
        svg.push_str("</g>");
    }
    svg + "</svg>"
}

#[test]
fn hostile_files_give_reasons_and_no_harm() {
    let itself = "<svg xmlns='http://www.w3.org/2000/svg' width='8' height='4' id='a'>\
        <use href='#a'/><image href='itself.svg' width='8' height='4'/></svg>";
    let growing = growing_svg();
    let deep = format!(
        "<svg xmlns='http://www.w3.org/2000/svg'>{}",
        "<g>".repeat(1 << 20)
    );
    let huge = huge_png();
    let tree = tree(&[
        ("huge.png", &huge),
        ("itself.svg", itself.as_bytes()),
        ("growing.svg", growing.as_bytes()),
        ("deep.svg", deep.as_bytes()),
        ("good.svg", DRAWING.as_bytes()),
    ]);
    let previews = previews();
    let result = read(&previews, &tree, "huge.png", Urgency::Visible);
    let too_large = PreviewError::Unreadable(Unreadable::TooLarge);
    assert_eq!(result.unwrap_err().to_string(), too_large.to_string());
    // Only that it comes back matters.
    let _ = read(&previews, &tree, "itself.svg", Urgency::Visible);
    for name in ["growing.svg", "deep.svg"] {
        let result = read(&previews, &tree, name, Urgency::Visible);
        assert!(
            matches!(result, Err(PreviewError::Unreadable(_))),
            "{name}: {result:?}"
        );
    }
    let good = read(&previews, &tree, "good.svg", Urgency::Visible).unwrap();
    assert_eq!((good.original.width, good.picture.size().width), (8, 64));
}

#[test]
fn what_is_no_file_is_not_opened() {
    let tree = Tree::new(&["folder/"]);
    let previews = previews();
    let mut names = vec!["folder", "missing"];
    if cfg!(unix) {
        let made = std::process::Command::new("mkfifo")
            .arg(tree.at("pipe"))
            .status();
        assert!(made.unwrap().success());
        names.push("pipe");
    }
    for name in names {
        let result = read(&previews, &tree, name, Urgency::Opened);
        assert!(
            matches!(result, Err(PreviewError::NotOpened(_))),
            "{name}: {result:?}"
        );
    }
}

#[test]
fn a_bad_file_is_tried_again_only_when_it_changes_or_is_opened() {
    let tree = tree(&[("a.svg", b"<svg")]);
    let previews = previews();
    let path = AbsPath::parse(tree.at("a.svg")).unwrap();
    assert!(read(&previews, &tree, "a.svg", Urgency::Visible).is_err());

    // As if it had ended the helper, so that the answer tells whether it was read.
    let remember = || {
        let mut state = previews.shared.lock();
        state.failed.get_mut(&path).unwrap().1 = Unreadable::Harmful;
    };
    let reason = |urgency| {
        read(&previews, &tree, "a.svg", urgency)
            .unwrap_err()
            .to_string()
    };
    remember();
    assert_eq!(reason(Urgency::Ahead), Unreadable::Harmful.to_string());
    assert_eq!(reason(Urgency::Opened), Unreadable::Broken.to_string());

    remember();
    tree.write("a.svg", DRAWING);
    assert!(read(&previews, &tree, "a.svg", Urgency::Visible).is_ok());
    assert!(previews.shared.lock().failed.is_empty());
}

#[test]
fn opened_files_come_first_and_cancelled_ones_not_at_all() {
    let mut state = State::default();
    let (ahead, _ahead) = work("ahead", Urgency::Ahead);
    let (visible, _visible) = work("visible", Urgency::Visible);
    let (gone, receiver) = work("gone", Urgency::Visible);
    let (opened, _opened) = work("opened", Urgency::Opened);
    drop(receiver);
    state.ahead.push_back(ahead);
    state.visible.extend([gone, visible]);
    state.opened.push_back(opened);

    assert_eq!(
        state.next(Duty::OnlyOpened).unwrap().urgency,
        Urgency::Opened
    );
    assert!(state.next(Duty::OnlyOpened).is_none());
    for expected in ["visible", "ahead"] {
        let work = state.next(Duty::Everything).unwrap();
        assert!(work.path.as_path().ends_with(expected));
    }
    assert!(state.next(Duty::Everything).is_none());
}

#[test]
fn many_files_all_get_their_answer() {
    let tree = tree(&[("good.svg", DRAWING.as_bytes()), ("bad.svg", b"<svg")]);
    let previews = previews();
    let ask = |name| {
        let path = AbsPath::parse(tree.at(name)).unwrap();
        previews.read(path, Side::new(16), Urgency::Visible)
    };
    let answers: Vec<_> = (0..200)
        .map(|it| ask(["good.svg", "bad.svg"][it % 2]))
        .collect();
    // Some of them are not wanted after all.
    for (index, answer) in answers.into_iter().enumerate().filter(|(it, _)| it % 3 > 0) {
        assert_eq!(answer.recv_blocking().unwrap().is_ok(), index % 2 == 0);
    }
}

#[test]
fn pictures_of_a_text_need_no_file() {
    let tree = tree(&[]);
    tree.write(
        "a.svg",
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20"/>"#,
    );
    let previews = previews();
    let bytes = std::fs::read(tree.at("a.svg")).unwrap();
    let file = AbsPath::parse(tree.at("a.svg")).unwrap();
    for origin in [Origin::Bytes(bytes), Origin::File(file)] {
        let answer = previews.read_from(origin, Side::new(400));
        let picture = answer.recv_blocking().unwrap().unwrap().in_own_size();
        assert_eq!((picture.size().width, picture.size().height), (40, 20));
    }
    let nothing = previews.read_from(Origin::Bytes(b"no".to_vec()), Side::new(400));
    let nothing = nothing.recv_blocking().unwrap();
    assert!(matches!(nothing, Err(PreviewError::Unreadable(_))));
}
