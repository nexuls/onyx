//! [`OwnSignals`]: the buttons that the speaker has made for guests (TLK-08), and how they
//! are changed.

use onyx_fs::Field;
use onyx_talk::{Hue, Signal, SignalWords, Signals, Symbol};
use serde_json::Value;

/// At most [`Signals::MOST`]. None at all is a choice as well: then guests cannot signal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnSignals(Signals);

impl OwnSignals {
    /// In their order.
    #[must_use]
    pub fn all(&self) -> &[Signal] {
        self.0.all()
    }

    /// Whether there is room for another one.
    #[must_use]
    pub fn has_room(&self) -> bool {
        self.all().len() < Signals::MOST
    }

    /// Adds one that the speaker can change then. Does nothing without room.
    pub fn add(&mut self) {
        self.edit(|all| all.push(signal("New signal", Symbol::Bell, Hue::Blue)));
    }

    /// Takes the one with this place away.
    pub fn remove(&mut self, place: usize) {
        self.edit(|all| {
            if place < all.len() {
                all.remove(place);
            }
        });
    }

    /// Changes the one with this place, if there is one.
    pub fn change(&mut self, place: usize, change: impl FnOnce(&mut Signal)) {
        self.edit(|all| {
            if let Some(signal) = all.get_mut(place) {
                change(signal);
            }
        });
    }

    fn edit(&mut self, edit: impl FnOnce(&mut Vec<Signal>)) {
        let mut all = self.all().to_vec();
        edit(&mut all);
        if let Some(signals) = Signals::new(all) {
            self.0 = signals;
        }
    }
}

fn signal(words: &str, symbol: Symbol, hue: Hue) -> Signal {
    let words = SignalWords::parse(words).expect("ours are short");
    Signal { words, symbol, hue }
}

impl Default for OwnSignals {
    fn default() -> Self {
        let all = vec![
            signal("5 minutes left", Symbol::Clock, Hue::Yellow),
            signal("Louder, please", Symbol::Loud, Hue::Red),
            signal("Question", Symbol::Question, Hue::Blue),
        ];
        Self(Signals::new(all).expect("these are few"))
    }
}

impl From<OwnSignals> for Signals {
    fn from(signals: OwnSignals) -> Self {
        signals.0
    }
}

impl Field for OwnSignals {
    fn read(json: &Value) -> Option<Self> {
        serde_json::from_value(json.clone()).ok().map(Self)
    }

    fn write(&self) -> Value {
        serde_json::to_value(&self.0).expect("signals are plain words")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_speaker_makes_the_buttons() {
        let mut own = OwnSignals::default();
        own.remove(1);
        own.remove(7);
        own.add();
        own.change(2, |it| it.hue = Hue::Green);
        let words: Vec<_> = own.all().iter().map(|it| it.words.as_str()).collect();
        assert_eq!(words, ["5 minutes left", "Question", "New signal"]);
        assert_eq!(own.all()[2].hue, Hue::Green);
        assert_eq!(OwnSignals::read(&own.write()), Some(own.clone()));
        for _ in 0..9 {
            own.add();
        }
        assert_eq!((own.all().len(), own.has_room()), (8, false));
    }

    #[test]
    fn having_none_is_not_the_same_as_the_usual_ones() {
        let none = OwnSignals::read(&serde_json::json!([])).unwrap();
        assert_eq!(none.all(), []);
        assert_eq!(OwnSignals::read(&serde_json::json!("Question")), None);
    }
}
