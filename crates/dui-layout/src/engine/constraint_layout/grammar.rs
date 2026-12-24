//! The text of `edgeConstraint`: linear relations between box attributes, separated by
//! `, `, and chains.
//!
//! ```text
//! <rule>      = <attribute> ( = | <= | >= ) <term> ( ( + | - ) <term> )* [ @<priority> ]
//! <term>      = <operand> [ * <number> ] | <number>
//! <operand>   = ( parent | self | #<id> ) . <attribute>
//! <attribute> = left | right | top | bottom | start | end | center-x | center-y
//!             | baseline | last-baseline | width | height
//! <chain>     = chain( ( horizontal | vertical ) ( spread | spread-inside | packed ) #<id>+ )
//! ```
//!
//! A rule constrains an attribute of the box that carries it. Numbers are CSS pixels, or
//! factors after `*`. `+` and `-` stand between spaces, so they never split an id or
//! `center-x`. A priority is on the Auto Layout scale, from 1 to 1000 (required, the
//! default). Guides are terms of `parent` (`left = parent.width * 0.3`) and barriers are
//! inequalities (`left >= #a.right, left >= #b.right`). Chains stand on the parent.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Attribute {
    Left,
    Right,
    Top,
    Bottom,
    Start,
    End,
    CenterX,
    CenterY,
    Baseline,
    LastBaseline,
    Width,
    Height,
}

impl Attribute {
    fn parse(word: &str) -> Option<Self> {
        Some(match word {
            "left" => Self::Left,
            "right" => Self::Right,
            "top" => Self::Top,
            "bottom" => Self::Bottom,
            "start" => Self::Start,
            "end" => Self::End,
            "center-x" => Self::CenterX,
            "center-y" => Self::CenterY,
            "baseline" => Self::Baseline,
            "last-baseline" => Self::LastBaseline,
            "width" => Self::Width,
            "height" => Self::Height,
            _ => return None,
        })
    }

    /// Whether the attribute places the box along the horizontal axis.
    pub(super) fn horizontal(self) -> bool {
        matches!(
            self,
            Self::Left | Self::Right | Self::Start | Self::End | Self::CenterX
        )
    }

    /// Whether the attribute places the box along the vertical axis.
    pub(super) fn vertical(self) -> bool {
        matches!(
            self,
            Self::Top | Self::Bottom | Self::CenterY | Self::Baseline | Self::LastBaseline
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Target {
    Parent,
    Itself,
    Sibling(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Relation {
    Equal,
    AtMost,
    AtLeast,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Term {
    pub(super) target: Target,
    pub(super) attribute: Attribute,
    pub(super) factor: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Rule {
    pub(super) attribute: Attribute,
    pub(super) relation: Relation,
    pub(super) terms: Vec<Term>,
    pub(super) constant: f64,
    /// From 1 to 1000; 1000 is required.
    pub(super) priority: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ChainStyle {
    /// Equal room before, between and after the boxes.
    Spread,
    /// The ends touch the parent; equal room between the boxes.
    SpreadInside,
    /// The boxes touch each other; equal room before and after them.
    Packed,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Chain {
    pub(super) horizontal: bool,
    pub(super) style: ChainStyle,
    pub(super) ids: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Entry {
    Rule(Rule),
    Chain(Chain),
}

/// The entries of an `edgeConstraint` text, or what in it cannot be read.
pub(super) fn parse(text: &str) -> Result<Vec<Entry>, String> {
    let text = text.trim();
    let text = text
        .strip_prefix('"')
        .and_then(|inner| inner.strip_suffix('"'))
        .unwrap_or(text);
    text.split(',')
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
        .map(|entry| {
            if let Some(inner) = entry
                .strip_prefix("chain(")
                .and_then(|rest| rest.strip_suffix(')'))
            {
                chain(inner).map(Entry::Chain)
            } else {
                rule(entry).map(Entry::Rule)
            }
        })
        .collect()
}

fn chain(inner: &str) -> Result<Chain, String> {
    let mut words = inner.split_whitespace();
    let horizontal = match words.next() {
        Some("horizontal") => true,
        Some("vertical") => false,
        _ => return Err(format!("chain({inner}) names no axis")),
    };
    let style = match words.next() {
        Some("spread") => ChainStyle::Spread,
        Some("spread-inside") => ChainStyle::SpreadInside,
        Some("packed") => ChainStyle::Packed,
        _ => return Err(format!("chain({inner}) names no style")),
    };
    let ids = words
        .map(|word| {
            word.strip_prefix('#')
                .filter(|id| !id.is_empty())
                .map(str::to_owned)
        })
        .collect::<Option<Vec<_>>>()
        .filter(|ids| ids.len() >= 2)
        .ok_or_else(|| format!("chain({inner}) needs two or more #ids"))?;
    Ok(Chain {
        horizontal,
        style,
        ids,
    })
}

fn rule(entry: &str) -> Result<Rule, String> {
    let (body, priority) = match entry.rsplit_once('@') {
        Some((body, priority)) => {
            let priority: f64 = priority
                .trim()
                .parse()
                .ok()
                .filter(|value: &f64| (1.0..=1000.0).contains(value))
                .ok_or_else(|| format!("{entry}: the priority is not from 1 to 1000"))?;
            (body.trim(), priority)
        }
        None => (entry, 1000.0),
    };
    let (at, relation, width) = [("<=", Relation::AtMost), (">=", Relation::AtLeast)]
        .into_iter()
        .find_map(|(sign, relation)| body.find(sign).map(|at| (at, relation, 2)))
        .or_else(|| body.find('=').map(|at| (at, Relation::Equal, 1)))
        .ok_or_else(|| format!("{entry}: no =, <= or >="))?;
    let attribute = Attribute::parse(body[..at].trim())
        .ok_or_else(|| format!("{entry}: the left side is not an attribute"))?;
    let (terms, constant) = expression(body[at + width..].trim())
        .ok_or_else(|| format!("{entry}: the right side is not a linear expression"))?;
    Ok(Rule {
        attribute,
        relation,
        terms,
        constant,
        priority,
    })
}

/// `<term> ( ( + | - ) <term> )*` as operand terms and a constant.
fn expression(text: &str) -> Option<(Vec<Term>, f64)> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let mut terms = Vec::new();
    let mut constant = 0.0;
    let mut sign = 1.0;
    let mut at = 0;
    loop {
        let word = *words.get(at)?;
        at += 1;
        if let Ok(number) = word.parse::<f64>() {
            constant += sign * number;
        } else {
            let mut factor = sign;
            if words.get(at) == Some(&"*") {
                factor *= words.get(at + 1)?.parse::<f64>().ok()?;
                at += 2;
            }
            terms.push(operand(word, factor)?);
        }
        match words.get(at) {
            None => return Some((terms, constant)),
            Some(&"+") => sign = 1.0,
            Some(&"-") => sign = -1.0,
            Some(_) => return None,
        }
        at += 1;
    }
}

fn operand(word: &str, factor: f64) -> Option<Term> {
    let (target, attribute) = word.rsplit_once('.')?;
    let target = match target {
        "parent" => Target::Parent,
        "self" => Target::Itself,
        _ => Target::Sibling(
            target
                .strip_prefix('#')
                .filter(|id| !id.is_empty())?
                .to_owned(),
        ),
    };
    Some(Term {
        target,
        attribute: Attribute::parse(attribute)?,
        factor,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn only_rule(text: &str) -> Rule {
        match parse(text).as_deref() {
            Ok([Entry::Rule(rule)]) => rule.clone(),
            other => panic!("{text}: {other:?}"),
        }
    }

    #[test]
    fn rules_read_attributes_terms_and_priorities() {
        let rule = only_rule("\"left = #title.right + 8\"");
        assert_eq!(rule.attribute, Attribute::Left);
        assert_eq!(rule.relation, Relation::Equal);
        assert_eq!(rule.constant, 8.0);
        assert_eq!(rule.priority, 1000.0);
        assert_eq!(
            rule.terms,
            [Term {
                target: Target::Sibling("title".into()),
                attribute: Attribute::Right,
                factor: 1.0,
            }]
        );
        let ratio = only_rule("width = self.height * 1.5 @750");
        assert_eq!(ratio.terms[0].factor, 1.5);
        assert_eq!(ratio.terms[0].target, Target::Itself);
        assert_eq!(ratio.priority, 750.0);
        let guide = only_rule("center-x >= parent.width * 0.3 - #a-b.center-x - 4");
        assert_eq!(guide.relation, Relation::AtLeast);
        assert_eq!(guide.terms[1].factor, -1.0);
        assert_eq!(guide.terms[1].target, Target::Sibling("a-b".into()));
        assert_eq!(guide.constant, -4.0);
    }

    #[test]
    fn chains_and_mistakes() {
        assert_eq!(
            parse("chain(horizontal packed #a #b), top = parent.top"),
            Ok(vec![
                Entry::Chain(Chain {
                    horizontal: true,
                    style: ChainStyle::Packed,
                    ids: vec!["a".into(), "b".into()],
                }),
                Entry::Rule(only_rule("top = parent.top")),
            ])
        );
        for text in [
            "left = #a.right +8",
            "middle = parent.top",
            "left = parent.top @0",
            "chain(horizontal spread #a)",
            "left == parent.left",
        ] {
            assert!(parse(text).is_err(), "{text}");
        }
    }
}
