//! What an operator asks of the boxes around it (MathML Core §3.2.4).

use super::{
    attribute::Length,
    dictionary::{ACROSS, INFIX, PAIRS, POSTFIX, PREFIX},
    metrics::grid,
};

/// Where an operator is among its operands.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Form {
    Infix,
    Prefix,
    Postfix,
}

/// The rows of figure 26. An operator in none of them has [`Traits::DEFAULT`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Category {
    A,
    B,
    C,
    D,
    E,
    F,
    G,
    H,
    I,
    J,
    K,
    L,
    M,
}

/// The entry of a category: the two spaces in em and what the operator does.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Traits {
    before: f64,
    after: f64,
    flags: Flags,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct Flags {
    stretchy: bool,
    symmetric: bool,
    large: bool,
    movable_limits: bool,
}

const NONE: Flags = Flags {
    stretchy: false,
    symmetric: false,
    large: false,
    movable_limits: false,
};

impl Traits {
    const DEFAULT: Self = Self::spaced(5.0 / 18.0, NONE);

    const fn spaced(em: f64, flags: Flags) -> Self {
        Self {
            before: em,
            after: em,
            flags,
        }
    }

    const fn of(category: Category) -> Self {
        const STRETCHY: Flags = Flags {
            stretchy: true,
            ..NONE
        };
        const FENCE: Flags = Flags {
            symmetric: true,
            ..STRETCHY
        };
        const LARGE: Flags = Flags {
            symmetric: true,
            large: true,
            ..NONE
        };
        const LIMITS: Flags = Flags {
            movable_limits: true,
            ..LARGE
        };
        const THIN: f64 = 1.0 / 6.0;
        match category {
            Category::A => Self::spaced(5.0 / 18.0, STRETCHY),
            Category::B => Self::spaced(2.0 / 9.0, NONE),
            Category::C => Self::spaced(THIN, NONE),
            Category::D | Category::E | Category::K => Self::spaced(0.0, NONE),
            Category::F | Category::G => Self::spaced(0.0, FENCE),
            Category::H => Self::spaced(THIN, LARGE),
            Category::I => Self::spaced(0.0, STRETCHY),
            Category::J => Self::spaced(THIN, LIMITS),
            Category::L => Self {
                before: THIN,
                after: 0.0,
                flags: NONE,
            },
            Category::M => Self {
                before: 0.0,
                after: THIN,
                flags: NONE,
            },
        }
    }
}

/// The character the dictionary has for the text of an operator (appendix B.1).
fn entry(text: &str) -> Option<u16> {
    let chars: Vec<char> = text.chars().collect();
    let single = match *chars.as_slice() {
        [only] => only,
        [first, '\u{338}' | '\u{20d2}'] => first,
        [_, _] => {
            let index = PAIRS.iter().position(|pair| *pair == text)?;
            return u16::try_from(0x320 + index).ok();
        }
        _ => return None,
    };
    let code = u16::try_from(u32::from(single)).ok()?;
    (!(0x320..=0x3ff).contains(&code)).then_some(code)
}

/// The traits of a text in one form, or nothing when the dictionary does not have it.
fn listed(text: &str, form: Form) -> Option<Traits> {
    let code = entry(text)?;
    if form == Form::Infix && matches!(code, 0x7c | 0x223c) {
        return Some(Traits::DEFAULT);
    }
    let runs = match form {
        Form::Infix => INFIX,
        Form::Prefix => PREFIX,
        Form::Postfix => POSTFIX,
    };
    let at = runs.partition_point(|(_, last, _)| *last < code);
    let (first, _, category) = *runs.get(at)?;
    (first <= code).then(|| Traits::of(category))
}

/// The `mo` element an embellished operator is about (§3.2.4.1), with its attributes.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Core {
    /// The text, when the element has nothing else in it.
    pub(super) text: Option<String>,
    /// The form the element asks for.
    pub(super) asked: Option<Form>,
    /// The form its place gives it, once a row holds it.
    pub(super) placed: Option<Form>,
    pub(super) before: Option<Length>,
    pub(super) after: Option<Length>,
    pub(super) stretchy: Option<bool>,
    pub(super) symmetric: Option<bool>,
    pub(super) large: Option<bool>,
    pub(super) movable_limits: Option<bool>,
    /// The least and the most size it stretches to (`minsize`, `maxsize`).
    pub(super) least: Option<Length>,
    pub(super) most: Option<Length>,
    /// The font size of the element in px.
    pub(super) em: f64,
}

/// What an operator does at its place, in px.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Properties {
    pub(super) before: f64,
    pub(super) after: f64,
    pub(super) stretchy: bool,
    pub(super) symmetric: bool,
    pub(super) large: bool,
    pub(super) movable_limits: bool,
}

impl Core {
    pub(super) fn properties(&self) -> Properties {
        let form = self.asked.or(self.placed).unwrap_or(Form::Infix);
        let text = self.text.as_deref().unwrap_or_default();
        let traits = listed(text, form)
            .or_else(|| {
                // Without a form of its own any entry of the text will do.
                let others = [Form::Infix, Form::Postfix, Form::Prefix];
                let open = self.asked.is_none();
                others
                    .into_iter()
                    .filter(|_| open)
                    .find_map(|form| listed(text, form))
            })
            .unwrap_or(Traits::DEFAULT);
        let space = |asked: &Option<Length>, em: f64| {
            let listed = em * self.em;
            grid(
                asked
                    .as_ref()
                    .and_then(|length| length.px(listed))
                    .unwrap_or(listed),
            )
        };
        Properties {
            before: space(&self.before, traits.before),
            after: space(&self.after, traits.after),
            stretchy: self.stretchy.unwrap_or(traits.flags.stretchy),
            symmetric: self.symmetric.unwrap_or(traits.flags.symmetric),
            large: self.large.unwrap_or(traits.flags.large),
            movable_limits: self.movable_limits.unwrap_or(traits.flags.movable_limits),
        }
    }

    /// Whether the glyph of the operator depends on the form its place gives it.
    pub(super) fn looks_by_form(&self) -> bool {
        let look = |core: &Self| {
            let own = core.properties();
            (own.stretchy, own.symmetric, own.large)
        };
        let unplaced = Self {
            placed: None,
            ..self.clone()
        };
        look(self) != look(&unplaced)
    }

    /// Whether the operator stretches along the line, not across it.
    pub(super) fn along_line(&self) -> bool {
        let mut chars = self.text.as_deref().unwrap_or_default().chars();
        let (Some(only), None) = (chars.next(), chars.next()) else {
            return false;
        };
        let code = u32::from(only);
        let at = ACROSS.partition_point(|(_, last)| *last < code);
        ACROSS.get(at).is_some_and(|(first, _)| *first <= code)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn core(text: &str) -> Core {
        Core {
            text: Some(text.to_owned()),
            em: 18.0,
            ..Core::default()
        }
    }

    #[test]
    fn the_dictionary_gives_an_operator_its_spaces_by_form() {
        for (text, form, before, after) in [
            ("-", Form::Infix, 4.0, 4.0),
            ("-", Form::Prefix, 0.0, 0.0),
            // There is no postfix minus, so the infix one counts.
            ("-", Form::Postfix, 4.0, 4.0),
            (",", Form::Infix, 0.0, 3.0),
            ("=", Form::Infix, 5.0, 5.0),
            ("|", Form::Infix, 5.0, 5.0),
            ("&&", Form::Infix, 4.0, 4.0),
            ("\u{2202}", Form::Prefix, 3.0, 0.0),
            ("lim", Form::Prefix, 5.0, 5.0),
            ("=\u{338}", Form::Infix, 5.0, 5.0),
        ] {
            let properties = Core {
                placed: Some(form),
                ..core(text)
            }
            .properties();
            let close = |left: f64, right: f64| (left - right).abs() <= 1.0 / 64.0;
            assert!(close(properties.before, before), "{text} {form:?}");
            assert!(close(properties.after, after), "{text} {form:?}");
        }
    }

    #[test]
    fn an_asked_form_does_not_look_further() {
        let asked = Core {
            asked: Some(Form::Postfix),
            ..core("(")
        };
        assert!(!asked.properties().stretchy);
        assert!(core("(").properties().stretchy);
    }

    #[test]
    fn attributes_win_over_the_dictionary() {
        let own = Core {
            before: Some(Length::Px(7.0)),
            after: Some(Length::Percent(200.0)),
            stretchy: Some(true),
            ..core("+")
        }
        .properties();
        assert_eq!((own.before, own.after, own.stretchy), (7.0, 8.0, true));
    }

    #[test]
    fn sums_are_large_and_move_their_limits() {
        let sum = core("\u{2211}").properties();
        assert!(sum.large && sum.movable_limits && sum.symmetric && !sum.stretchy);
        let integral = core("\u{222b}").properties();
        assert!(integral.large && !integral.movable_limits);
    }

    #[test]
    fn arrows_and_bars_stretch_along_the_line() {
        for (text, along) in [
            ("\u{2192}", true),
            ("_", true),
            ("(", false),
            ("lim", false),
        ] {
            assert_eq!(core(text).along_line(), along, "{text}");
        }
    }
}
