//! Why a fact was not converted. Each text is written in one place, as the present converter
//! writes it (examples/bridge/surroundings/content/styles).

use std::fmt;

#[derive(Clone, Debug, PartialEq)]
pub enum Reason {
    /// The value or its unit is not one that the kind takes.
    UnresolvedValue,
    /// The tables assessed the input and left it out, for the reason they name.
    NotConverted(String),
    /// The rule converts only where the element around it says how, which it did not.
    NotConvertedHere(String),
    /// A named value of an SDK, which another input reads.
    NamedValue,
    /// No table names the input.
    Unmapped,
    /// The reader could not resolve the fact.
    Problem(String),
}

impl fmt::Display for Reason {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Reason::UnresolvedValue => formatter.write_str("Unresolved native style value or unit"),
            Reason::NotConverted(why) => write!(formatter, "Not converted: {why}"),
            Reason::NotConvertedHere(why) => write!(formatter, "Not converted here: {why}"),
            Reason::NamedValue => {
                formatter.write_str("A named value sets nothing by itself; another input reads it")
            }
            Reason::Unmapped => formatter.write_str("Unmapped native style input"),
            Reason::Problem(text) => formatter.write_str(text),
        }
    }
}
