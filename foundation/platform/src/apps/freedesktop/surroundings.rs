//! What the variables of the session say about the desktop and its user.

use std::path::PathBuf;

use super::entry::languages;

/// What the variables of the session say.
pub(super) struct Surroundings {
    pub(super) languages: Vec<String>,
    /// The names of the desktop in small letters, best first.
    pub(super) desktops: Vec<String>,
    /// Where programs are.
    pub(super) programs: Vec<PathBuf>,
    /// The folders for the settings of the system.
    pub(super) config: Vec<PathBuf>,
}

impl Surroundings {
    pub(super) fn from_env() -> Self {
        let locale = ["LC_ALL", "LC_MESSAGES", "LANG"].into_iter();
        let mut locale = locale.filter_map(|name| std::env::var(name).ok());
        let locale = locale.find(|value| !value.is_empty()).unwrap_or_default();
        let desktops = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
        let config = std::env::var_os("XDG_CONFIG_DIRS").filter(|dirs| !dirs.is_empty());
        let config = config.unwrap_or_else(|| "/etc/xdg".into());
        let programs = std::env::var_os("PATH").unwrap_or_default();
        Self {
            languages: languages(&locale),
            desktops: desktops.split(':').map(str::to_lowercase).collect(),
            programs: std::env::split_paths(&programs).collect(),
            config: std::env::split_paths(&config).collect(),
        }
    }

    pub(super) fn has(&self, program: &str) -> bool {
        // An absolute path replaces the folder it is joined to.
        let mut places = self.programs.iter().map(|folder| folder.join(program));
        places.any(|file| file.is_file())
    }
}
