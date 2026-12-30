//! The buttons and tabs at the top of the window, with the real mouse on Windows.
//!
//! Windows asks the app what lies below the mouse, and keeps a press for itself if that is
//! a title or a window button. The driver hands its clicks to the app without all that, so
//! it cannot tell that a button is dead for users, as the window buttons and "New tab" were
//! until 2026-12-30.

use std::process::Command;

use serde_json::Value;

use super::Trouble;
use super::app::App;
use super::findings::Finding;

/// Where the results of this are found.
pub(super) const NAME: &str = "tour-mouse";

/// Moves the mouse and says what became of the window.
const SCRIPT: &str = include_str!("mouse.ps1");

/// Elsewhere the driver tells enough.
pub(super) const IS_NEEDED: bool = cfg!(windows);

type Point = (i64, i64);

/// The window after something was done.
#[derive(Debug, PartialEq, Eq)]
struct Outcome {
    state: String,
    corner: Point,
}

fn wrong(what: impl Into<String>) -> Trouble {
    Trouble::Wrong(Finding::Unexpected(what.into()))
}

/// Presses everything once. The window is closed at the end.
pub(super) fn walk(app: &mut App) -> Result<(), Trouble> {
    app.ask("wait 1500")?;
    let tabs = tabs(app)?.len();
    click(app, NEW_TAB, "normal")?;
    let with_new = self::tabs(app)?;
    if with_new.len() != tabs + 1 {
        return Err(wrong("\"New tab\" opened none"));
    }

    // The first one goes behind the second. Then it is further right than before.
    let (Some(first), Some(second)) = (with_new.first(), with_new.get(1)) else {
        return Err(wrong("there are no two tabs"));
    };
    let before = place(app, &format!("id:{first}"))?;
    let behind = place(app, &format!("id:{second}"))?;
    use_mouse(app, before, Some((behind.0 + 30, behind.1)))?;
    if place(app, &format!("id:{first}"))?.0 <= before.0 {
        return Err(wrong("a tab could not be dragged"));
    }

    click(app, "id:close-sidebar", "normal")?;
    click(app, "id:open-settings", "normal")?;
    app.ask("key escape")?;
    click(app, "id:open-sidebar", "normal")?;

    // Between the last tab and the buttons there is nothing but the bar. To the left, or
    // the buttons leave a small screen, and the mouse stops at its edge on another one.
    let (plus, minimise) = (place(app, NEW_TAB)?, place(app, "label:Minimise")?);
    let empty = (i64::midpoint(plus.0, minimise.0), plus.1);
    let first = use_mouse(app, empty, None)?;
    let moved = use_mouse(app, empty, Some((empty.0 - 60, empty.1 + 40)))?;
    if moved.corner == first.corner {
        return Err(wrong("the bar does not move the window"));
    }

    click(app, "label:Maximise", "maximized")?;
    click(app, "label:Restore", "normal")?;
    click(app, "label:Minimise", "minimized")?;
    // In a minimised window nothing has a place.
    let back = run_script(&format!("-Id {}", app.id()))?;
    if back.state != "normal" {
        return Err(wrong("the window did not come back"));
    }
    click(app, "label:\"Close window\"", "closed")
}

const NEW_TAB: &str = "id:new-tab";

fn click(app: &mut App, what: &str, wanted: &str) -> Result<(), Trouble> {
    let at = place(app, what)?;
    let outcome = use_mouse(app, at, None)?;
    if outcome.state == wanted {
        return Ok(());
    }
    let state = outcome.state;
    Err(wrong(format!(
        "after a click on `{what}` the window is {state}, not {wanted}"
    )))
}

/// The ids of all tabs in the strip, from left to right.
fn tabs(app: &mut App) -> Result<Vec<String>, Trouble> {
    let found = app.ask("find role:tab")?;
    let mut tabs: Vec<(f64, String)> = found["elements"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|tab| {
            let id = tab["path"].as_array()?.last()?.as_str()?;
            Some((tab["bounds"]["x"].as_f64()?, id.to_owned()))
        })
        .collect();
    tabs.sort_by(|one, other| one.0.total_cmp(&other.0));
    Ok(tabs.into_iter().map(|(_, id)| id).collect())
}

/// The middle of something in the window.
fn place(app: &mut App, what: &str) -> Result<Point, Trouble> {
    let found = app.ask(&format!("find {what}"))?;
    middle(&found["elements"][0]["bounds"]).ok_or_else(|| wrong(format!("{what} is not there")))
}

fn middle(bounds: &Value) -> Option<Point> {
    let number = |name: &str| bounds[name].as_f64();
    let x = number("x")? + number("width")? / 2.0;
    let y = number("y")? + number("height")? / 2.0;
    let whole = |number: f64| format!("{number:.0}").parse().ok();
    Some((whole(x)?, whole(y)?))
}

/// Clicks, or drags to another point.
fn use_mouse(app: &App, at: Point, to: Option<Point>) -> Result<Outcome, Trouble> {
    run_script(&arguments(app.id(), at, to))
}

fn run_script(arguments: &str) -> Result<Outcome, Trouble> {
    let mut script = Command::new("powershell");
    script
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command"])
        .arg(format!("& {{ {SCRIPT}\n}} {arguments}"));
    let output = script
        .output()
        .map_err(|error| wrong(format!("no mouse: {error}")))?;
    let said = String::from_utf8_lossy(&output.stdout);
    parse(&said).ok_or_else(|| {
        let error = String::from_utf8_lossy(&output.stderr);
        wrong(format!("no mouse: {} {}", said.trim(), error.trim()))
    })
}

fn arguments(id: u32, at: Point, to: Option<Point>) -> String {
    let to = to.map(|to| format!(" -ToX {} -ToY {}", to.0, to.1));
    format!("-Id {id} -X {} -Y {}{}", at.0, at.1, to.unwrap_or_default())
}

fn parse(said: &str) -> Option<Outcome> {
    let mut words = said.lines().last()?.split_whitespace();
    let state = words.next()?.to_owned();
    let corner = (words.next()?.parse().ok()?, words.next()?.parse().ok()?);
    Some(Outcome { state, corner })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn what_the_script_says_is_understood() {
        let outcome = parse("noise\r\nminimized -32000 8\r\n").unwrap();
        assert_eq!(
            (outcome.state.as_str(), outcome.corner),
            ("minimized", (-32000, 8))
        );
        assert_eq!(parse(""), None);
        assert_eq!(parse("an error"), None);
    }

    #[test]
    fn points_are_whole() {
        let bounds = json!({"x": 10.5, "y": 4.0, "width": 28.0, "height": 28.0});
        assert_eq!(middle(&bounds), Some((24, 18)));
        assert_eq!(arguments(7, (1, 2), None), "-Id 7 -X 1 -Y 2");
        assert_eq!(
            arguments(7, (1, 2), Some((3, 4))),
            "-Id 7 -X 1 -Y 2 -ToX 3 -ToY 4"
        );
    }
}
