//! The values of `<animateTransform>` (SVG Animations 2 §3.5) as CSS transform lists. Each
//! value is the numbers of one transform of its `type`. SMIL interpolates those numbers, and
//! CSS interpolates the arguments of the same functions one by one, so `rotate(a cx cy)` is
//! written as the translation to its center, the turn and the way back.

use super::frames::numbers;

/// The kinds of transform the element animates.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Type {
    Translate,
    Scale,
    Rotate,
    SkewX,
    SkewY,
}

impl Type {
    pub(super) fn of(text: Option<&str>) -> Result<Self, &'static str> {
        Ok(match text.map(str::trim) {
            None | Some("translate") => Self::Translate,
            Some("scale") => Self::Scale,
            Some("rotate") => Self::Rotate,
            Some("skewX") => Self::SkewX,
            Some("skewY") => Self::SkewY,
            Some(_) => return Err("its transform type is not one of SVG"),
        })
    }
}

/// The numbers of one value: separated by commas or white space.
fn parts(value: &str) -> Option<Vec<f64>> {
    numbers(&value.replace(',', " "), ' ')
}

/// The value as a CSS transform list.
pub(super) fn css_transform(kind: Type, value: &str) -> Option<String> {
    let parts = parts(value)?;
    Some(match (kind, parts.as_slice()) {
        (Type::Translate, [x]) => format!("translate({x}px,0px)"),
        (Type::Translate, [x, y]) => format!("translate({x}px,{y}px)"),
        (Type::Scale, [both]) => format!("scale({both},{both})"),
        (Type::Scale, [x, y]) => format!("scale({x},{y})"),
        (Type::Rotate, [angle]) => {
            format!("translate(0px,0px) rotate({angle}deg) translate(0px,0px)")
        }
        (Type::Rotate, [angle, x, y]) => {
            format!(
                "translate({x}px,{y}px) rotate({angle}deg) translate({}px,{}px)",
                -x, -y
            )
        }
        (Type::SkewX, [angle]) => format!("skewX({angle}deg)"),
        (Type::SkewY, [angle]) => format!("skewY({angle}deg)"),
        _ => return None,
    })
}

/// How far apart two values are for a paced animation: the distance of the translations or
/// scales, and the difference of the angles (SVG Animations 2 §3.5).
pub(super) fn distance(kind: Type, from: &str, to: &str) -> Option<f64> {
    let (from, to) = (parts(from)?, parts(to)?);
    let pick = |values: &[f64], index: usize| values.get(index).copied();
    match kind {
        Type::Translate => {
            let dx = pick(&to, 0)? - pick(&from, 0)?;
            let dy = pick(&to, 1).unwrap_or(0.0) - pick(&from, 1).unwrap_or(0.0);
            Some(dx.hypot(dy))
        }
        Type::Scale => {
            let dx = pick(&to, 0)? - pick(&from, 0)?;
            let dy = pick(&to, 1).or(pick(&to, 0))? - pick(&from, 1).or(pick(&from, 0))?;
            Some(dx.hypot(dy))
        }
        Type::Rotate | Type::SkewX | Type::SkewY => Some((pick(&to, 0)? - pick(&from, 0)?).abs()),
    }
}

#[cfg(test)]
mod tests {
    use super::{Type, css_transform, distance};

    #[test]
    fn values_become_transform_lists() {
        assert_eq!(
            css_transform(Type::Translate, "10, 20").as_deref(),
            Some("translate(10px,20px)")
        );
        assert_eq!(
            css_transform(Type::Scale, "2").as_deref(),
            Some("scale(2,2)")
        );
        assert_eq!(
            css_transform(Type::Rotate, "90 50 60").as_deref(),
            Some("translate(50px,60px) rotate(90deg) translate(-50px,-60px)")
        );
        assert_eq!(css_transform(Type::SkewX, "1 2"), None);
        assert_eq!(distance(Type::Translate, "0 0", "30 40"), Some(50.0));
        assert_eq!(distance(Type::Rotate, "0 5 5", "90"), Some(90.0));
    }
}
