//! Uses the app without any plan: random keys, clicks, drags and words.
//!
//! Half of the clicks go to things that the app names for screen readers, since most
//! of a window is empty. They are given as places, so that the commands which are kept
//! do the same again without having to find anything.

use serde_json::Value;

use super::Trouble;
use super::app::{App, Lost};
use super::random::Random;

/// How often it does something in one round. Few enough to read them all afterwards.
const STEPS: u32 = 150;

/// `secondary` is Command on macOS and Ctrl elsewhere.
const KEYS: [&str; 78] = [
    "up",
    "down",
    "left",
    "right",
    "home",
    "end",
    "pageup",
    "pagedown",
    "enter",
    "enter",
    "space",
    "space",
    "escape",
    "escape",
    "escape",
    "tab",
    "shift-tab",
    "backspace",
    "delete",
    "shift-delete",
    "shift-enter",
    "alt-enter",
    "alt-left",
    "alt-right",
    "alt-1",
    "alt-2",
    "alt-p",
    "alt-g",
    "alt-n",
    "alt-b",
    "alt-up",
    "alt-down",
    "f1",
    "f2",
    "f3",
    "shift-f3",
    "f4",
    "f5",
    "f6",
    "f9",
    "shift-f9",
    "f11",
    "f12",
    "ctrl-tab",
    "ctrl-f6",
    "shift-down",
    "shift-up",
    "secondary-a",
    "secondary-b",
    "secondary-c",
    "secondary-d",
    "secondary-e",
    "secondary-f",
    "secondary-h",
    "secondary-l",
    "secondary-n",
    "secondary-s",
    "secondary-t",
    "secondary-v",
    "secondary-w",
    "secondary-x",
    "secondary-y",
    "secondary-z",
    "secondary-shift-b",
    "secondary-shift-g",
    "secondary-shift-h",
    "secondary-shift-l",
    "secondary-shift-n",
    "secondary-shift-t",
    "secondary-shift-v",
    "secondary-alt-n",
    "secondary-alt-g",
    "secondary-shift-e",
    "secondary-alt-c",
    "secondary-alt-e",
    "secondary-alt-i",
    "secondary-,",
    "secondary-+",
];

const WORDS: [&str; 14] = [
    "a",
    "note",
    "new name.txt",
    "..",
    "/",
    "CON",
    "a/b",
    "日本 ünï",
    "~",
    "-rf",
    // Archives, and the password of one.
    "gift",
    "locked",
    "solid",
    "right",
];

const ROLES: [&str; 14] = [
    "button",
    "button",
    "button",
    "tab",
    "listboxoption",
    "listitem",
    "row",
    "gridcell",
    "treeitem",
    "radiobutton",
    "link",
    "switch",
    "slider",
    "menuitem",
];

/// Plays for one round. The same seed does the same, as far as the app does.
pub(super) fn play(app: &mut App, seed: u64) -> Result<(), Trouble> {
    let mut random = Random::new(seed);
    app.ask("wait 1000")?;
    for _ in 0..STEPS {
        match step(app, &mut random) {
            Ok(()) => {}
            // The window was closed with a key or a click, as it should be. Whether the
            // app ended well is seen afterwards.
            Err(Lost::Ended) => return Err(Lost::Ended.into()),
            Err(Lost::Silent) => return Err(Lost::Silent.into()),
        }
    }
    Ok(())
}

fn step(app: &mut App, random: &mut Random) -> Result<(), Lost> {
    let command = match random.below(100) {
        0..40 => format!("key {}", random.one_of(&KEYS).unwrap_or(&"escape")),
        40..60 => match named(app, random)? {
            Some(place) => format!("click {place}{}", button(random)),
            None => return Ok(()),
        },
        60..70 => format!("click {}{}", place(app, random)?, button(random)),
        70..80 => format!("drag {} to {}", place(app, random)?, place(app, random)?),
        80..86 => {
            let (by, place) = (random.below(2000), place(app, random)?);
            format!("scroll {place} 0 {}", i64::from(by) - 1000)
        }
        86..94 => format!("type {}", random.one_of(&WORDS).unwrap_or(&"a")),
        94..96 => format!(
            "resize {} {}",
            300 + random.below(1000),
            200 + random.below(700)
        ),
        96..97 => String::from(if random.below(2) == 0 {
            "appearance light"
        } else {
            "appearance dark"
        }),
        _ => format!("wait {}", random.below(500)),
    };
    // An answer that something was not possible is fine: nobody knows what is there.
    app.ask(&command).map(drop)
}

fn button(random: &mut Random) -> &'static str {
    ["", "", "", " count=2", " right", " middle", " mods=shift"][random.below(7) as usize]
}

/// Somewhere in the window, which may be another size by now.
fn place(app: &mut App, random: &mut Random) -> Result<String, Lost> {
    let windows = app.ask("windows")?;
    let of_target = |name: &str| {
        let windows = windows["windows"].as_array()?;
        let target = windows.iter().find(|window| window["target"] == true)?;
        whole(&target[name])
    };
    let width = of_target("width").unwrap_or(1);
    let height = of_target("height").unwrap_or(1);
    Ok(format!("{} {}", random.below(width), random.below(height)))
}

/// The middle of something with a name.
fn named(app: &mut App, random: &mut Random) -> Result<Option<String>, Lost> {
    let role = random.one_of(&ROLES).unwrap_or(&"button");
    let found = app.ask(&format!("find role:{role}"))?;
    let seen: Vec<&Value> = found["elements"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|element| element["visible"] == true)
        .collect();
    Ok(random.one_of(&seen).and_then(|element| middle(element)))
}

fn middle(element: &Value) -> Option<String> {
    let bounds = &element["bounds"];
    let x = whole(&bounds["x"])? + whole(&bounds["width"])? / 2;
    let y = whole(&bounds["y"])? + whole(&bounds["height"])? / 2;
    Some(format!("{x} {y}"))
}

/// Pixels without their fraction. What is out of the window to the left or above has none.
fn whole(number: &Value) -> Option<u32> {
    let text = format!("{:.0}", number.as_f64()?);
    text.parse().ok()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn the_middle_of_an_element_is_found() {
        let bounds = |x: f64| json!({"bounds": {"x": x, "y": 20.0, "width": 30.0, "height": 9.0}});
        assert_eq!(middle(&bounds(10.4)).as_deref(), Some("25 24"));
        assert_eq!(middle(&bounds(-10.0)), None);
        assert_eq!(middle(&json!({})), None);
    }
}
