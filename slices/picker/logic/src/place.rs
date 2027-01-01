//! What is at a place where another program wants to write.

use std::io::ErrorKind;

use onyx_core::{AbsPath, EntryName, NewName, NonEmpty};
use onyx_fs::{ChangeError, create_folder};

/// What is at a path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spot {
    /// Nothing, so nothing can be lost.
    Free,
    /// A file, which the program would replace.
    Taken,
    /// A folder. Nobody can write a file over it, so the user wants to go there.
    Folder,
}

/// Looks at a path. Blocks.
///
/// # Errors
///
/// Fails when the system does not say. The user has to choose another place then.
pub fn look_at(path: &AbsPath) -> std::io::Result<Spot> {
    if path.as_path().metadata().is_ok_and(|it| it.is_dir()) {
        return Ok(Spot::Folder);
    }
    // A link that leads to nothing is something as well.
    match path.as_path().symlink_metadata() {
        Ok(_) => Ok(Spot::Taken),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(Spot::Free),
        Err(error) => Err(error),
    }
}

/// Paths in a folder for files with these names, in the same order. Where a name is taken,
/// it gets a number, so that the program replaces nothing. Blocks.
///
/// # Errors
///
/// Fails when the system does not say what is there.
pub fn free_places(
    folder: &AbsPath,
    names: &NonEmpty<EntryName>,
) -> std::io::Result<NonEmpty<AbsPath>> {
    let mut places: Vec<AbsPath> = Vec::new();
    for name in names.iter() {
        let mut place = folder.join(name);
        let mut number = 1;
        while places.contains(&place) || look_at(&place)? != Spot::Free {
            place = folder.join(&numbered(name, number)?);
            number += 1;
        }
        places.push(place);
    }
    NonEmpty::from_items(places).ok_or_else(|| ErrorKind::InvalidInput.into())
}

/// `report.tar` becomes `report (1).tar`.
fn numbered(name: &EntryName, number: u32) -> std::io::Result<EntryName> {
    let path = std::path::Path::new(name.as_os_str());
    let mut new = path.file_stem().unwrap_or_default().to_owned();
    new.push(format!(" ({number})"));
    if let Some(ending) = path.extension() {
        new.push(".");
        new.push(ending);
    }
    EntryName::parse(new).map_err(|_| ErrorKind::InvalidInput.into())
}

/// Makes a folder, and says where it is. Blocks.
///
/// # Errors
///
/// Fails when the name is taken, or the system refuses.
pub fn make_folder(around: &AbsPath, name: &NewName) -> Result<AbsPath, ChangeError> {
    let path = around.join(name.as_entry_name());
    create_folder(&path)?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use onyx_core::NameRules;
    use onyx_testkit::Tree;

    use super::*;

    fn name(name: &str) -> EntryName {
        EntryName::parse(name).unwrap()
    }

    #[test]
    fn a_path_is_free_taken_or_a_folder() {
        let tree = Tree::new(&["docs/", "a.txt = 1"]);
        let at = |it| look_at(&tree.path().join(&name(it))).unwrap();
        assert_eq!(at("docs"), Spot::Folder);
        assert_eq!(at("a.txt"), Spot::Taken);
        assert_eq!(at("b.txt"), Spot::Free);
    }

    #[cfg(unix)]
    #[test]
    fn a_link_to_nothing_is_taken() {
        let tree = Tree::new(&[]);
        std::os::unix::fs::symlink("gone", tree.at("link")).unwrap();
        let link = tree.path().join(&name("link"));
        assert_eq!(look_at(&link).unwrap(), Spot::Taken);
    }

    #[test]
    fn many_files_never_replace_any_nor_each_other() {
        let tree = Tree::new(&["a.txt = 1", "a (1).txt = 1"]);
        let names = NonEmpty::from_items(["a.txt", "b", "b"].map(name)).unwrap();
        let places = free_places(&tree.path(), &names).unwrap();
        let places: Vec<_> = places.iter().filter_map(AbsPath::name).collect();
        assert_eq!(places, ["a (2).txt", "b", "b (1)"].map(name));
    }

    #[test]
    fn a_new_folder_never_takes_the_place_of_another() {
        let tree = Tree::new(&["docs/"]);
        let new = |name| NewName::parse(name, NameRules::of_this_system()).unwrap();
        assert!(make_folder(&tree.path(), &new("docs")).is_err());
        let made = make_folder(&tree.path(), &new("new")).unwrap();
        assert!(made.as_path().is_dir());
    }
}
