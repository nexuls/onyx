//! [`Field`]: one value in a settings file, and [`stored!`](crate::stored), which makes
//! settings out of many of them.
//!
//! Most settings are a flat list of choices. Written by hand, each of them needs a line in
//! the type, the default, the reader and the writer, and forgetting one loses what the user
//! chose. Here one line says all of it.

use onyx_core::{AbsPath, CommandLine, Within};
use serde_json::{Map, Value, json};

use crate::{path_from_text, path_to_text};

/// A value that can stand in a settings file.
pub trait Field: Sized {
    /// `None` if the value makes no sense to this version.
    fn read(json: &Value) -> Option<Self>;

    /// What [`Self::read`] understands.
    fn write(&self) -> Value;
}

impl Field for bool {
    fn read(json: &Value) -> Option<Self> {
        json.as_bool()
    }

    fn write(&self) -> Value {
        (*self).into()
    }
}

impl Field for String {
    fn read(json: &Value) -> Option<Self> {
        json.as_str().map(Into::into)
    }

    fn write(&self) -> Value {
        self.as_str().into()
    }
}

impl Field for AbsPath {
    fn read(json: &Value) -> Option<Self> {
        path_from_text(json.as_str()?)
    }

    fn write(&self) -> Value {
        path_to_text(self).into()
    }
}

impl Field for CommandLine {
    fn read(json: &Value) -> Option<Self> {
        Self::parse(json.as_str()?)
    }

    fn write(&self) -> Value {
        self.to_string().into()
    }
}

/// A number from another version may no longer be allowed, and is moved to the nearest.
impl<const LEAST: u32, const MOST: u32> Field for Within<LEAST, MOST> {
    fn read(json: &Value) -> Option<Self> {
        let number = json.as_u64()?;
        Some(Self::nearest(u32::try_from(number).unwrap_or(u32::MAX)))
    }

    fn write(&self) -> Value {
        self.get().into()
    }
}

/// Nothing is written as `null`.
impl<T: Field> Field for Option<T> {
    fn read(json: &Value) -> Option<Self> {
        if json.is_null() {
            Some(None)
        } else {
            T::read(json).map(Some)
        }
    }

    fn write(&self) -> Value {
        self.as_ref().map_or(Value::Null, T::write)
    }
}

impl<T: Field> Field for Vec<T> {
    fn read(json: &Value) -> Option<Self> {
        json.as_array()?.iter().map(T::read).collect()
    }

    fn write(&self) -> Value {
        self.iter().map(T::write).collect()
    }
}

/// Reads and writes the fields of one file, and notes whether all were understood.
#[derive(Debug)]
pub struct Fields {
    json: Value,
    understood: bool,
}

impl Fields {
    /// The version this build writes. Raise it when the meaning of a key changes.
    const VERSION: u64 = 1;

    /// Reads the text of a file.
    #[must_use]
    pub fn parse(text: &str) -> Self {
        let json: Value = serde_json::from_str(text).unwrap_or_default();
        Self {
            understood: json["version"] == Self::VERSION,
            json,
        }
    }

    /// One value. Leaving it out is a normal way to ask for the usual one.
    pub fn read<T: Field>(&mut self, key: &str, usual: T) -> T {
        let Some(value) = self.json.get(key) else {
            return usual;
        };
        let value = T::read(value);
        self.understood &= value.is_some();
        value.unwrap_or(usual)
    }

    /// Whether everything so far made sense.
    #[must_use]
    pub const fn understood(&self) -> bool {
        self.understood
    }

    /// The text of a file with these values.
    #[must_use]
    pub fn write<const N: usize>(values: [(&str, Value); N]) -> String {
        let version = ("version", Self::VERSION.into());
        let values = [version].into_iter().chain(values);
        let json: Map<_, _> = values.map(|(key, value)| (key.into(), value)).collect();
        format!("{:#}\n", json!(json))
    }
}

/// Says which word stands for each choice of an enum in a settings file.
///
/// ```
/// #[derive(Clone, Copy)]
/// enum Fruit { Apple, Pear }
/// onyx_fs::words!(Fruit { Fruit::Apple => "apple", Fruit::Pear => "pear" });
/// # fn main() {}
/// ```
#[macro_export]
macro_rules! words {
    ($type:ty { $($choice:path => $word:literal),+ $(,)? }) => {
        impl $crate::Field for $type {
            fn read(json: &$crate::Json) -> Option<Self> {
                match json.as_str()? {
                    $($word => Some($choice),)+
                    _ => None,
                }
            }

            fn write(&self) -> $crate::Json {
                match self {
                    $($choice => $word.into(),)+
                }
            }
        }
    };
}

/// Makes settings with a file of their own: the type, the usual values and the JSON form.
///
/// ```
/// onyx_fs::stored! {
///     /// How fruit is kept.
///     pub struct Basket in "basket.json", "The fruit" {
///         /// Whether there is a lid.
///         has_lid: bool = true, "lid";
///     }
/// }
/// # fn main() {}
/// ```
#[macro_export]
macro_rules! stored {
    (
        $(#[$about:meta])*
        pub struct $name:ident in $file:literal, $title:literal {
            $($(#[$note:meta])* $field:ident: $type:ty = $usual:expr, $key:literal;)+
        }
    ) => {
        $(#[$about])*
        #[derive(Clone, Debug, PartialEq, Eq)]
        pub struct $name {
            $($(#[$note])* pub $field: $type,)+
        }

        impl Default for $name {
            fn default() -> Self {
                Self { $($field: $usual,)+ }
            }
        }

        impl $crate::Stored for $name {
            const FILE_NAME: &'static str = $file;
            const TITLE: &'static str = $title;

            fn parse(text: &str) -> (Self, bool) {
                let mut fields = $crate::Fields::parse(text);
                let usual = Self::default();
                let settings = Self {
                    $($field: fields.read($key, usual.$field),)+
                };
                (settings, fields.understood())
            }

            fn to_text(&self) -> String {
                $crate::Fields::write([
                    $(($key, $crate::Field::write(&self.$field)),)+
                ])
            }
        }
    };
}

#[cfg(test)]
#[allow(unreachable_pub, reason = "the macro is made for whole crates")]
mod tests {
    use super::*;
    use crate::Stored as _;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Fruit {
        Apple,
        Pear,
    }

    crate::words!(Fruit { Fruit::Apple => "apple", Fruit::Pear => "pear" });

    crate::stored! {
        /// Everything that a file can hold.
        pub struct Basket in "basket.json", "The fruit" {
            /// A choice.
            fruit: Fruit = Fruit::Apple, "fruit";
            /// A switch.
            has_lid: bool = true, "lid";
            /// A number.
            count: Within<1, 9> = Within::nearest(4), "count";
            /// Something that may be missing.
            label: Option<String> = None, "label";
            /// A list.
            others: Vec<Fruit> = Vec::new(), "others";
        }
    }

    #[test]
    fn everything_comes_back() {
        let basket = Basket {
            fruit: Fruit::Pear,
            has_lid: false,
            count: Within::nearest(9),
            label: Some("Müll".into()),
            others: vec![Fruit::Pear, Fruit::Apple],
        };
        assert_eq!(Basket::parse(&basket.to_text()), (basket, true));
        let usual = Basket::default();
        assert_eq!(Basket::parse(r#"{"version": 1}"#), (usual.clone(), true));
        assert_eq!(Basket::parse(&usual.to_text()), (usual, true));
    }

    #[test]
    fn one_bad_value_does_not_lose_the_others() {
        let text = r#"{"version": 1, "fruit": "plum", "lid": false, "count": 99}"#;
        let (basket, understood) = Basket::parse(text);
        assert!(!understood);
        assert_eq!((basket.fruit, basket.has_lid), (Fruit::Apple, false));
        assert_eq!(basket.count.get(), 9);
    }

    #[test]
    fn broken_and_newer_files_are_noticed() {
        for text in ["", "{", "[]", "{}", r#"{"version": 2}"#] {
            assert_eq!(Basket::parse(text), (Basket::default(), false), "{text:?}");
        }
    }
}
