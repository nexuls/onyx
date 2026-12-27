//! Guesses the category of a file from its name.
//!
//! Looking at names costs nothing, while looking at content means opening every
//! file of a folder. The guess decides only the icon, so a wrong one is
//! harmless. Viewers must check the content themselves.

use std::path::Path;

use onyx_core::{Category, EntryName};

/// The category that the name of a file promises.
#[must_use]
pub fn category_by_name(name: &EntryName) -> Category {
    let extension = Path::new(name.as_os_str()).extension();
    let extension = extension.map(|text| text.to_string_lossy().to_ascii_lowercase());
    match extension.as_deref().unwrap_or_default() {
        "jpg" | "jpeg" | "png" | "gif" | "webp" | "svg" | "avif" | "heic" | "heif" | "jxl"
        | "bmp" | "tif" | "tiff" | "ico" | "xcf" | "psd" | "kra" | "raw" | "cr2" | "nef"
        | "dng" => Category::Image,
        "mp3" | "flac" | "ogg" | "oga" | "opus" | "wav" | "m4a" | "aac" | "wma" | "aiff"
        | "aif" | "mid" | "midi" | "m4b" | "ape" | "wv" | "mka" | "ac3" | "eac3" | "dts"
        | "amr" | "au" | "tta" | "mpc" | "caf" | "weba" | "dsf" | "dff" | "spx" => Category::Audio,
        "mp4" | "mkv" | "webm" | "mov" | "avi" | "m4v" | "mpg" | "mpeg" | "ogv" | "wmv" | "flv"
        | "3gp" | "3g2" | "m2ts" | "vob" | "asf" | "divx" | "f4v" | "mxf" | "rm" | "rmvb"
        | "ogm" | "m2v" | "mpe" => Category::Video,
        "pdf" | "txt" | "md" | "doc" | "docx" | "docm" | "dotx" | "odt" | "ott" | "rtf"
        | "epub" | "xls" | "xlsx" | "xlsm" | "xlsb" | "xltx" | "ods" | "ots" | "csv" | "tsv"
        | "psv" | "ppt" | "pptx" | "pptm" | "pps" | "ppsx" | "potx" | "odp" | "otp" | "tex"
        | "djvu" | "mobi" | "org" | "rst" | "log" => Category::Document,
        "rs" | "c" | "h" | "cc" | "cpp" | "hpp" | "cs" | "go" | "java" | "kt" | "swift" | "py"
        | "rb" | "php" | "js" | "mjs" | "jsx" | "ts" | "tsx" | "vue" | "svelte" | "html"
        | "css" | "scss" | "json" | "toml" | "yaml" | "yml" | "xml" | "ini" | "conf" | "sh"
        | "bash" | "zsh" | "fish" | "lua" | "sql" | "zig" | "nix" | "hs" | "ml" | "ex" | "dart"
        | "r" | "jl" | "ipynb" | "patch" | "diff" | "qml" | "desktop" | "service" => Category::Code,
        "zip" | "tar" | "gz" | "tgz" | "bz2" | "xz" | "zst" | "7z" | "rar" | "iso" | "img"
        | "deb" | "rpm" | "jar" | "apk" | "cab" | "lz4" | "br" | "dmg" => Category::Archive,
        _ => Category::Other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_extension_decides_in_any_case() {
        for (name, category) in [
            ("photo.JPG", Category::Image),
            ("backup.tar.zst", Category::Archive),
            ("main.rs", Category::Code),
            ("Makefile", Category::Other),
            // A hidden file without an extension, not a file of type "zip".
            (".zip", Category::Other),
        ] {
            assert_eq!(category_by_name(&EntryName::parse(name).unwrap()), category);
        }
    }
}
