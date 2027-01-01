//! How folders are shown. A change acts on every open folder, while the same command in a
//! folder acts on that one only.

use gpui_kit::App;
use onyx_browse::{Column, Direction, Habits, Layout, Opening, SortBy, TileSize, ViewSettings};
use onyx_geode::Settings as Geode;

use super::Section;
use crate::memory::Memory;
use crate::settings::SettingsView;
use crate::settings::asking::button;
use crate::settings::choices::{Choices, Field, Shared, at};
use crate::settings::inputs::field;
use crate::settings::setting::Setting;

const LAYOUTS: [(Layout, &str); 2] = [(Layout::List, "List"), (Layout::Grid, "Grid")];
const SIZES: [(TileSize, &str); 4] = [
    (TileSize::Small, "Small"),
    (TileSize::Medium, "Medium"),
    (TileSize::Large, "Large"),
    (TileSize::Huge, "Huge"),
];
const ORDERS: [(SortBy, &str); 4] = [
    (SortBy::Name, "Name"),
    (SortBy::Kind, "Type"),
    (SortBy::Size, "Size"),
    (SortBy::Modified, "Modified"),
];
const DIRECTIONS: [(Direction, &str); 2] = [
    (Direction::Ascending, "Ascending"),
    (Direction::Descending, "Descending"),
];

/// Whether a column is wanted.
macro_rules! column {
    ($column:expr) => {
        Field {
            get: |view: &ViewSettings| view.columns.is_wanted($column),
            set: |view, wanted| view.columns = view.columns.show($column, wanted),
        }
    };
}

pub(super) fn sections(view: &SettingsView, cx: &App) -> Vec<Section> {
    let all = Choices::<ViewSettings, _>::of(view.files.clone(), cx);
    let habits = Choices::<Habits, _>::of(Shared, cx);
    let openings = [
        (Opening::DoubleClick, "Double click"),
        (Opening::SingleClick, "Single click"),
    ];
    let mut own = vec![
        habits
            .switch("Remember the view of each folder", at!(remembers))
            .about("What you change in a folder then holds for that one only.")
            .words("layout sort"),
    ];
    let memory = view.memory.clone();
    if memory.read(cx).has_views() {
        own.push(Setting::new(
            "Folders with a view of their own",
            move || {
                button("Forget them", move |_, cx| {
                    memory.update(cx, Memory::forget_views);
                })
            },
        ));
    }
    vec![
        Section::new(
            "View",
            vec![
                all.one_of("Layout", LAYOUTS, at!(layout)).words("view"),
                all.one_of("Size of tiles", SIZES, at!(tile_size))
                    .words("grid icons zoom"),
                all.one_of("Sort by", ORDERS, at!(order.by)).words("order"),
                all.one_of("Order", DIRECTIONS, at!(order.direction))
                    .words("sort reverse"),
                all.switch("Folders first", at!(order.folders_first))
                    .words("sort directories"),
                all.switch("Show hidden files", at!(show_hidden))
                    .words("dotfiles invisible"),
            ],
        )
        .about("For every open folder, and for those opened later."),
        Section::new(
            "Columns of the list",
            vec![
                all.switch("Type", column!(Column::Kind)).words("kind"),
                all.switch("Size", column!(Column::Size)),
                all.switch("Modified", column!(Column::Modified))
                    .words("date time"),
            ],
        ),
        Section::new(
            "Files",
            vec![
                habits
                    .one_of("Open files and folders with a", openings, at!(opening))
                    .words("mouse"),
                habits
                    .switch("Show the endings of names", at!(extensions))
                    .about("Such as .txt. Renaming always shows them.")
                    .words("file extensions"),
                habits
                    .switch("Count what is in folders", at!(counts))
                    .words("items number"),
            ],
        ),
        Section::new("Each folder", own),
        hidden_in_geode(view, cx),
    ]
}

/// Whether the tree of Geode leaves out a name that many folders have.
macro_rules! hides {
    ($name:literal) => {
        Field {
            get: |geode: &Geode| geode.hidden.contains($name),
            set: |geode, hidden| geode.hidden.set($name, hidden),
        }
    };
}

/// What the tree of Geode leaves out. The switches are short ways to names in the field.
fn hidden_in_geode(view: &SettingsView, cx: &App) -> Section {
    const WORDS: &str = "geode hide hidden tree files exclude ignore filter";
    let geode = Choices::<Geode, _>::of(Shared, cx);
    let names = view.inputs.hidden.clone();
    Section::new(
        "Files in Geode",
        vec![
            geode.switch("Hide .git", hides!(".git")).words(WORDS),
            geode
                .switch("Hide node_modules", hides!("node_modules"))
                .words(WORDS),
            geode
                .custom("All hidden names", at!(hidden), move |_, _| {
                    field(&names, "All hidden names")
                })
                .about("With commas between them. A star stands for any letters, as in *.log.")
                .words(WORDS),
        ],
    )
    .about("The sidebar of Geode shows everything else, and dims what git ignores.")
}
