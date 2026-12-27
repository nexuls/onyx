//! Reads the form of `SubRip`: a number, two times, and the words, with an empty line after
//! each. Some have a few tags for the look of the letters, and commands from other forms.

use std::io::Read;
use std::time::Duration;

/// Words for a part of the film.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cue {
    /// When they come.
    pub from: Duration,
    /// When they go.
    pub to: Duration,
    /// Pieces that each have one look. Lines are parted by `\n`.
    pub runs: Vec<Run>,
    /// Where they stand.
    pub side: Side,
}

/// Where words stand, so that they hide nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Side {
    /// As usual.
    #[default]
    Below,
    /// Where something else is written below.
    Above,
}

/// Words that look the same.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Run {
    /// The words.
    pub text: String,
    /// Strong letters.
    pub is_bold: bool,
    /// Mostly somebody who is not seen.
    pub is_italic: bool,
    /// A line below.
    pub is_underlined: bool,
}

/// More than this at once is no subtitle.
const LONGEST: usize = 16 << 10;

/// What was read, but not yet understood.
#[derive(Default)]
pub(super) struct Reading {
    bytes: Vec<u8>,
    is_over: bool,
}

impl Reading {
    /// The next words. `None` at the end.
    pub(super) fn next(&mut self, from: &mut dyn Read) -> Option<Cue> {
        loop {
            while let Some(block) = self.block() {
                let cue = cue(&String::from_utf8_lossy(&block));
                if cue.is_some() {
                    return cue;
                }
            }
            if self.is_over {
                return None;
            }
            let mut read = [0; 4096];
            match from.read(&mut read) {
                Ok(0) | Err(_) => self.is_over = true,
                Ok(count) => {
                    let new = read[..count].iter().copied();
                    self.bytes.extend(new.filter(|byte| *byte != b'\r'));
                }
            }
        }
    }

    /// Everything up to an empty line.
    fn block(&mut self) -> Option<Vec<u8>> {
        let end = self.bytes.windows(2).position(|two| two == b"\n\n");
        match end {
            Some(end) => {
                let rest = self.bytes.split_off(end + 2);
                Some(std::mem::replace(&mut self.bytes, rest))
            }
            None if self.bytes.len() > LONGEST || self.is_over && !self.bytes.is_empty() => {
                Some(std::mem::take(&mut self.bytes))
            }
            None => None,
        }
    }
}

fn cue(block: &str) -> Option<Cue> {
    let mut lines = block.lines().skip_while(|line| !line.contains("-->"));
    let (from, to) = lines.next()?.split_once("-->")?;
    let (from, to) = (time(from)?, time(to)?);
    let lines: Vec<_> = lines
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    let (runs, side) = runs(&lines.join("\n"));
    (from < to && !runs.is_empty()).then_some(Cue {
        from,
        to,
        runs,
        side,
    })
}

/// `01:02:03,456`, and sometimes something behind it.
fn time(text: &str) -> Option<Duration> {
    let text = text.split_whitespace().next()?;
    let (clock, rest) = text.split_once([',', '.'])?;
    let parts = clock.split(':').map(|part| part.parse::<u64>().ok());
    let seconds = parts
        .into_iter()
        .try_fold(0_u64, |sum, part| sum.checked_mul(60)?.checked_add(part?))?;
    Some(Duration::from_secs(seconds).saturating_add(Duration::from_millis(rest.parse().ok()?)))
}

/// Parts the words by their look.
fn runs(text: &str) -> (Vec<Run>, Side) {
    let (mut runs, mut now, mut side) = (Vec::new(), Run::default(), Side::Below);
    let mut rest = text;
    while let Some(letter) = rest.chars().next() {
        let command = match letter {
            '{' if rest.starts_with("{\\") => rest.split_once('}'),
            '<' => rest.split_once('>').filter(|(tag, _)| is_tag(&tag[1..])),
            _ => None,
        };
        let Some((command, behind)) = command else {
            now.text.push(letter);
            rest = &rest[letter.len_utf8()..];
            continue;
        };
        rest = behind;
        let before = now.clone();
        match command[1..].to_ascii_lowercase().as_str() {
            "b" => now.is_bold = true,
            "/b" => now.is_bold = false,
            "i" => now.is_italic = true,
            "/i" => now.is_italic = false,
            "u" => now.is_underlined = true,
            "/u" => now.is_underlined = false,
            "\\an7" | "\\an8" | "\\an9" => side = Side::Above,
            _ => continue,
        }
        now.text.clear();
        if !before.text.is_empty() {
            runs.push(before);
        }
    }
    if !now.text.is_empty() {
        runs.push(now);
    }
    if runs.iter().all(|run| run.text.trim().is_empty()) {
        runs.clear();
    }
    (runs, side)
}

/// Anything else in such brackets was meant to be read.
fn is_tag(name: &str) -> bool {
    let name = name.trim_start_matches('/');
    let name = name.split_whitespace().next().unwrap_or_default();
    ["b", "i", "u", "s", "font", "c", "v"]
        .iter()
        .any(|tag| name.eq_ignore_ascii_case(tag))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Vec<Cue> {
        let (mut reading, mut from) = (Reading::default(), text.as_bytes());
        std::iter::from_fn(|| reading.next(&mut from)).collect()
    }

    #[test]
    fn words_come_with_their_times_and_look() {
        let cues = read(
            "1\r\n00:00:01,500 --> 00:00:02,000\r\n<font size=\"9\">Where is <i>she</i>?</font>\r\n\r\n\
             2\n01:00:00,000 --> 01:00:01,000\n{\\an8}2 < 3\nand <that>\n\n",
        );
        assert_eq!(cues[0].from, Duration::from_millis(1500));
        let pieces: Vec<_> = (cues[0].runs.iter())
            .map(|run| (run.text.as_str(), run.is_italic))
            .collect();
        assert_eq!(pieces, [("Where is ", false), ("she", true), ("?", false)]);
        assert_eq!(cues[1].from, Duration::from_secs(3600));
        assert_eq!(cues[1].side, Side::Above);
        assert_eq!(cues[1].runs[0].text, "2 < 3\nand <that>");
    }

    #[test]
    fn broken_ones_are_left_out() {
        assert_eq!(read(""), []);
        assert_eq!(read("no times\n\n9\n00:00 --> 1\nx\n\n"), []);
        assert_eq!(read("1\n00:00:05,000 --> 00:00:04,000\nback\n\n"), []);
        assert_eq!(read("1\n00:00:05,000 --> 00:00:06,000\n<i> </i>\n\n"), []);
        let last = read("\n\n\n1\n00:00:05,000 --> 00:00:06,000\nend");
        assert_eq!(last.len(), 1);
    }
}
