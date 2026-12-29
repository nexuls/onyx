//! Hands the values in `.env` to the compiler, so that the finished program has them without
//! a file beside it. A variable of the same name in the environment comes first.

use std::{env, fs};

/// The only ones that are looked for. Others in the file stay out of the program.
const NAMES: [&str; 1] = ["ONYX_MEETING_POINT"];

fn main() {
    println!("cargo::rerun-if-changed=.env");
    let file = fs::read_to_string(".env").unwrap_or_default();
    for name in NAMES {
        println!("cargo::rerun-if-env-changed={name}");
        let written = file.lines().find_map(|line| {
            let (key, value) = line.split_once('=')?;
            (key.trim() == name).then(|| value.trim().to_owned())
        });
        let value = env::var(name).ok().or(written).unwrap_or_default();
        println!("cargo::rustc-env={name}={value}");
    }
}
