//! The value of `tabStops`: the explicit tab stops of a paragraph, as a native text system
//! sets them (a paragraph style's list of text tabs).
//!
//! The value is `none` or a list of stops separated by `", "`. Each stop is an alignment and
//! a position, for example `start 28px, end 120px`. The position is the distance in `px`
//! from the start edge of the line box. Positions are not negative and strictly increase.
//! A number has one spelling: the shortest form that reads back as the same number, with no
//! sign, exponent or trailing zero.

/// Where the text after a tab sits against its stop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabAlignment {
    /// The text starts at the stop.
    Start,
    /// The text ends at the stop.
    End,
    /// The text is centred on the stop.
    Center,
    /// The decimal separator of the text sits on the stop.
    Decimal,
}

impl TabAlignment {
    fn from_keyword(keyword: &str) -> Option<Self> {
        match keyword {
            "start" => Some(Self::Start),
            "end" => Some(Self::End),
            "center" => Some(Self::Center),
            "decimal" => Some(Self::Decimal),
            _ => None,
        }
    }

    /// The model keyword.
    pub fn keyword(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::End => "end",
            Self::Center => "center",
            Self::Decimal => "decimal",
        }
    }
}

/// One explicit tab stop.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TabStopSpec {
    pub alignment: TabAlignment,
    /// The distance in px from the start edge of the line box.
    pub position: f64,
}

/// The most stops one value holds.
pub const MAX_TAB_STOPS: usize = 64;

/// The stops of a `tabStops` keyword value: empty for `none`, `None` for a value outside the
/// grammar.
pub fn parse_tab_stops(value: &str) -> Option<Vec<TabStopSpec>> {
    if value == "none" {
        return Some(Vec::new());
    }
    let mut stops: Vec<TabStopSpec> = Vec::new();
    for stop in value.split(", ") {
        let (alignment, position) = stop.split_once(' ')?;
        let alignment = TabAlignment::from_keyword(alignment)?;
        let number = position.strip_suffix("px")?;
        let position: f64 = number.parse().ok()?;
        let canonical = position.is_finite() && position >= 0.0 && format!("{position}") == number;
        let increasing = stops.last().is_none_or(|last| position > last.position);
        if !canonical || !increasing || stops.len() == MAX_TAB_STOPS {
            return None;
        }
        stops.push(TabStopSpec {
            alignment,
            position,
        });
    }
    Some(stops)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stops_have_one_spelling_and_increase() {
        let stops = parse_tab_stops("start 28px, decimal 120.5px").expect("valid stops");
        assert_eq!(
            stops,
            [
                TabStopSpec {
                    alignment: TabAlignment::Start,
                    position: 28.0
                },
                TabStopSpec {
                    alignment: TabAlignment::Decimal,
                    position: 120.5
                },
            ]
        );
        assert_eq!(parse_tab_stops("none"), Some(Vec::new()));
        for value in [
            "",
            "start 28",
            "start 28.0px",
            "start +28px",
            "start -1px",
            "left 28px",
            "start 28px,end 40px",
            "start 40px, end 28px",
            "start 28px, end 28px",
            "start 1e3px",
            "start NaNpx",
            "start  28px",
        ] {
            assert_eq!(parse_tab_stops(value), None, "{value:?}");
        }
        let many = (1..=MAX_TAB_STOPS + 1)
            .map(|n| format!("start {n}px"))
            .collect::<Vec<_>>();
        assert!(parse_tab_stops(&many[..MAX_TAB_STOPS].join(", ")).is_some());
        assert_eq!(parse_tab_stops(&many.join(", ")), None);
    }
}
