//! [`Category`]: the broad family a file belongs to.
//!
//! Icons, colours and grouping need a short list that people recognise at a
//! glance, not the thousands of MIME types. How a file gets its category (by
//! content or extension) is decided where files are read, not here.

/// What sort of thing an entry is, for showing it to people.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Category {
    /// A folder, or a link to one.
    Folder,
    /// Pictures, both bitmap and vector.
    Image,
    /// Music and recordings.
    Audio,
    /// Moving pictures.
    Video,
    /// Writing, tables and slides.
    Document,
    /// Source code and configuration.
    Code,
    /// Compressed files and disk images.
    Archive,
    /// Anything we do not recognise.
    Other,
}

impl Category {
    /// Every category, in display order.
    pub const ALL: [Self; 8] = [
        Self::Folder,
        Self::Image,
        Self::Audio,
        Self::Video,
        Self::Document,
        Self::Code,
        Self::Archive,
        Self::Other,
    ];
}
