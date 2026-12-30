//! Files that people do not write, and which would drown all others in numbers of lines.

/// What package managers write down.
const LOCKS: [&str; 20] = [
    "package-lock.json",
    "npm-shrinkwrap.json",
    "yarn.lock",
    "pnpm-lock.yaml",
    "bun.lock",
    "bun.lockb",
    "cargo.lock",
    "go.sum",
    "poetry.lock",
    "pipfile.lock",
    "uv.lock",
    "composer.lock",
    "gemfile.lock",
    "mix.lock",
    "pubspec.lock",
    "podfile.lock",
    "flake.lock",
    "deno.lock",
    "packages.lock.json",
    "gradle.lockfile",
];

/// Whether a file was most likely made by a program, or by somebody else.
pub(super) fn is_noise(path: &str) -> bool {
    let path = path.to_ascii_lowercase();
    let name = path.rsplit('/').next().unwrap_or_default();
    let mut folders = path.split('/').rev().skip(1);
    LOCKS.contains(&name)
        || [".min.js", ".min.css", ".js.map", ".css.map"]
            .iter()
            .any(|end| name.ends_with(end))
        || folders.any(|folder| matches!(folder, "node_modules" | "vendor"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_nobody_writes_is_left_out() {
        for noise in ["Cargo.lock", "web/app.min.js", "vendor/a/b.go"] {
            assert!(is_noise(noise), "{noise}");
        }
        for text in ["src/lock.rs", "vendor", "a/mindmap.js"] {
            assert!(!is_noise(text), "{text}");
        }
    }
}
