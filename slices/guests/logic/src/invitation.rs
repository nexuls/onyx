//! [`Invitation`]: what a guest types to join, which is the code or the whole link.

use onyx_talk::{Code, NoCode};

use crate::Address;

/// Leads to a talk.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Invitation {
    /// Of the talk.
    pub code: Code,
    /// Where to meet, if a link says so. The speaker may use another meeting point than we do.
    pub address: Option<Address>,
}

impl Invitation {
    /// Reads what was typed or pasted.
    ///
    /// # Errors
    ///
    /// Tells if there is no code in it.
    pub fn parse(typed: &str) -> Result<Self, NoCode> {
        let code = Code::parse(typed)?;
        let link = typed.rsplit_once('#');
        let address = link.and_then(|(address, _)| Address::parse(address).ok());
        Ok(Self { code, address })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_tells_where_to_meet() {
        let code = Code::parse("7K4M-Q2XP-9TRD").unwrap();
        let address = Address::parse("https://talk.example").unwrap();
        let link = Invitation::parse(&format!(" {} \n", address.link(&code))).unwrap();
        assert_eq!((link.code, link.address), (code.clone(), Some(address)));
        for typed in ["7k4m q2xp 9trd", "http://talk.example/#7K4MQ2XP9TRD"] {
            let typed = Invitation::parse(typed).unwrap();
            assert_eq!((typed.code, typed.address), (code.clone(), None));
        }
        assert!(Invitation::parse("https://talk.example").is_err());
    }
}
