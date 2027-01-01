//! Tests that ask as the portal does.

use onyx_core::{AbsPath, NonEmpty};
use zbus::Variant;

use super::super::Chosen;
use super::super::{Choice, Count, FileFilter, FilterRule};
use super::*;
use crate::private_bus::PrivateBus;

fn options(options: Vec<(&str, Variant<'_>)>) -> Options {
    let options = options
        .into_iter()
        .map(|(name, value)| (name.to_owned(), value.try_into().unwrap()));
    Options::new(options.collect())
}

fn images() -> read::Filter {
    let rules = vec![(0, "*.png".to_owned()), (1, "image/jpeg".to_owned())];
    ("Images".into(), rules)
}

#[test]
fn a_question_is_read_as_programs_write_it() {
    let all: read::Filter = ("All".into(), vec![(0, "*".into())]);
    let options = options(vec![
        ("multiple", true.into()),
        ("accept_label", "_Take it".into()),
        ("current_folder", b"/a b\0".to_vec().into()),
        ("filters", Variant::new(vec![all, images()])),
        ("current_filter", Variant::new(images())),
        (
            "choices",
            Variant::new(vec![
                ("raw", "Raw", Vec::<(&str, &str)>::new(), ""),
                ("to", "Encoding", vec![("u", "UTF-8"), ("l", "Latin")], "x"),
            ]),
        ),
    ]);
    let question = options.question(options.to_open(), String::new());
    assert_eq!(question.wanted, Wanted::Files(Count::Many));
    assert_eq!(question.title, None);
    assert_eq!(question.accept.as_deref(), Some("Take it"));
    assert_eq!(question.folder, AbsPath::parse("/a b").ok());
    let rules = vec![
        FilterRule::Name("*.png".into()),
        FilterRule::Type("image/jpeg".into()),
    ];
    let title = "Images".to_owned();
    assert_eq!(question.filters[1], FileFilter { title, rules });
    assert_eq!(question.filter, 1);
    let chosen: Vec<_> = question.choices.iter().map(|it| it.now.as_str()).collect();
    assert_eq!(chosen, ["false", "u"], "what is unknown becomes the first");
}

#[test]
fn what_makes_no_sense_is_left_out() {
    let options = options(vec![
        ("multiple", "yes".into()),
        ("current_folder", b"not/absolute\0".to_vec().into()),
        ("filters", 7_u32.into()),
    ]);
    let question = options.question(options.to_open(), "Open".into());
    assert_eq!(question.wanted, Wanted::Files(Count::One));
    assert_eq!((question.folder, question.filters), (None, Vec::new()));
}

#[test]
fn a_file_that_is_saved_again_brings_its_name_and_place() {
    let file = ("current_file", b"/a/b.txt\0".to_vec().into());
    let options = options(vec![file]);
    let wanted = options.to_save();
    assert_eq!(wanted, Wanted::NewFile("b.txt".into()));
    let question = options.question(wanted, String::new());
    assert_eq!(question.folder, AbsPath::parse("/a").ok());
}

#[test]
fn names_that_lead_elsewhere_are_refused() {
    let names = |names: &[&[u8]]| {
        let names: Vec<Vec<u8>> = names.iter().map(|name| name.to_vec()).collect();
        options(vec![("files", Variant::new(names))]).names()
    };
    assert_eq!(names(&[b"a\0", b"b"]).unwrap().count(), 2);
    assert!(names(&[b"a\0", b"../b\0"]).is_none());
    assert!(names(&[]).is_none());
}

#[test]
#[ignore = "needs dbus-daemon"]
fn a_dialog_is_answered_cancelled_or_closed_by_the_program() {
    let bus = PrivateBus::start();
    let chooser = start(bus.door()).unwrap();
    let program = zbus::block_on(bus.door()().build()).unwrap();
    let ask = |handle: &'static str| {
        let program = program.clone();
        std::thread::spawn(move || {
            let handle = zbus::ObjectPath::try_from(handle).unwrap();
            let choice = ("raw", "Raw", Vec::<(&str, &str)>::new(), "");
            let options = HashMap::from([
                ("filters", Variant::new(vec![images()])),
                ("choices", Variant::new(vec![choice])),
            ]);
            let body = (handle, "app", "", "Open", options);
            let portal = Some("org.freedesktop.impl.portal.FileChooser");
            let call = program.call_method(Some(NAME), PATH, portal, "OpenFile", &body);
            let reply = zbus::block_on(call).unwrap();
            reply.body().deserialize::<(u32, Results)>().unwrap()
        })
    };
    let questions = chooser.questions();

    let asking = ask("/request/one");
    let asked = questions.recv_blocking().unwrap();
    let choice: &Choice = &asked.question.choices[0];
    assert_eq!(choice.id, "raw");
    asked.answer(Chosen {
        paths: NonEmpty::one(AbsPath::parse("/a b").unwrap()),
        filter: Some(0),
        choices: vec!["true".into()],
    });
    let (code, mut results) = asking.join().unwrap();
    assert_eq!(code, DONE);
    let uris: Vec<String> = results.remove("uris").unwrap().try_into().unwrap();
    assert_eq!(uris, ["file:///a%20b"]);
    let choices = results.remove("choices").unwrap();
    let choices: Vec<(String, String)> = choices.try_into().unwrap();
    assert_eq!(choices, [("raw".to_owned(), "true".to_owned())]);
    let filter: read::Filter = results
        .remove("current_filter")
        .unwrap()
        .try_into()
        .unwrap();
    assert_eq!(filter, images());

    let asking = ask("/request/two");
    drop(questions.recv_blocking().unwrap());
    assert_eq!(asking.join().unwrap().0, CANCELLED);

    let asking = ask("/request/three");
    let asked = questions.recv_blocking().unwrap();
    let request = Some("org.freedesktop.impl.portal.Request");
    let close = program.call_method(Some(NAME), "/request/three", request, "Close", &());
    zbus::block_on(close).unwrap();
    assert!(asked.closed().recv_blocking().is_err(), "the window closes");
    drop(asked);
    assert_eq!(asking.join().unwrap().0, CANCELLED);
}
