//! Turns files into pictures that can be shown (PRV-01, PRV-09), large ones and small ones.
//!
//! Files may come from anywhere, and a folder shows them without being asked to. So the
//! work is done by helpers, which are processes of their own: [`Previews`] is the app's
//! side with the queue, [`serve`] is theirs. What needs no decoding is told by [`glance`].
//! This crate does not decide what is
//! shown where. Small pictures are kept on the disk as the desktop wants it. [`Sight`] says
//! which part of a picture is seen, and how large. `LibreOffice` makes the pages of
//! office documents. A [`Table`] has the cells of spreadsheets and of texts with values, and
//! [`Prose`] the text of Word and Writer. [`opens`] tells which files have a view of their
//! own.

mod beginning;
mod bytes;
mod cache;
mod deck;
mod decode;
mod desk;
mod document;
mod glance;
mod helper;
mod ink;
mod limits;
mod nearby;
mod office;
mod panel;
mod pdf;
mod picture;
mod program;
mod prose;
mod queue;
mod recognise;
mod settings;
mod show;
mod sight;
mod summary;
mod table;
#[cfg(feature = "test-support")]
pub mod testing;
mod turn;
mod web;
mod wire;

pub use beginning::Beginning;
pub use bytes::{BytesPart, letter};
pub use deck::{Deck, Received, Sharpness, Shot};
pub use desk::{Desk, Dock, Hue, Strip, Tool, Width};
pub use document::{
    Area, Contents, Document, Heading, Layout, Nearer, PageLink, PageSize, Place, Shelf, Target,
    Words, Zoom, find_in,
};
pub use glance::{Glance, GlanceJob, glance};
pub use helper::{is_helper, serve};
pub use ink::{Form, Ink, LINE, Mark, Marks, Pen, Shape, Spot};
pub use nearby::{Nearby, Way};
pub use office::{Pages, forget_documents};
/// Tells when it is time to read [`Nearby`] again.
pub use onyx_fs::FolderWatch;
/// The ends of a [`GlanceJob`].
pub use onyx_jobs::{Control, Event};
pub use onyx_platform::awake::{Awake, keep_awake};
pub use panel::Panel;
pub use picture::{Decoded, Picture, Side, Size, Unreadable};
pub use prose::Prose;
pub use queue::{Answer, Origin, PreviewError, Previews, Urgency};
pub use recognise::{Look, has_icon, has_thumbnail, look_of, opens, seems};
pub use settings::{Reach, Settings};
pub use show::{Leaving, Move, Scene, Shade, Show, Stopwatch, TalkCommand};
pub use sight::{Frame, Sight};
pub use summary::Summary;
pub use table::{Cell, Direction, Sheet, Table, TableSource, find_cells, letters, number, order};
pub use turn::Turn;
pub use wire::PagePart;
