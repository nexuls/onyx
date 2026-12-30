//! [`Settings`]: what the user wants to hear about new versions.

onyx_fs::stored! {
    /// The choices of the user about new versions.
    pub struct Settings in "updates.json", "The settings for updates" {
        /// Whether Onyx looks for them by itself.
        looks: bool = true, "look for updates";
        /// Whether versions for testing count as well.
        tests: bool = false, "test versions";
    }
}
