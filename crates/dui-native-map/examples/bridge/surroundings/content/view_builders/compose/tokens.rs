//! Names the colors Compose answers with the Material 3 tokens they are: a color whose light
//! and dark values are those of one scheme color, at one alpha, is written `$name` or
//! `$name/alpha`, as the look tables write colors.
use super::*;

const TRANSPARENT: &str = "#00000000";
/// Roles Material 3 keeps only for older apps, which have the values of the surface roles:
/// a color both give is named by the surface role.
const LEGACY: [&str; 3] = ["background", "onBackground", "surfaceVariant"];

/// The digits of a color without its alpha.
fn channels(hex: Js) -> String {
    need(hex, "slice");
    let hex = string_value(hex);
    hex.get(1..).unwrap_or_default().chars().take(6).collect()
}
pub(super) fn alpha(hex: Js) -> Result<f64, Js> {
    Ok(if number(hex, "length") == 9. {
        faded(hex)?
    } else {
        1.
    })
}
/// The alpha of a color written `#rrggbbaa`.
pub(super) fn faded(hex: Js) -> Result<f64, Js> {
    need(hex, "slice");
    let end: String = string_value(hex).chars().skip(7).take(2).collect();
    let digits = pair(port("parseInt"), text(&end), numeric(16.))?;
    Ok(as_number(digits) / 255.)
}

pub(super) struct Tokens {
    /// The scheme colors of the look the table extends, by name.
    colors: Vec<(String, Js)>,
    /// The colors of the table itself, by name.
    pub(super) table: Js,
}
impl Tokens {
    pub(super) fn new(colors: Js) -> Self {
        let named = |old: bool| {
            entries(keys(colors))
                .map(|name| (string_value(name), get(colors, name)))
                .filter(move |(name, _)| LEGACY.contains(&name.as_str()) == old)
        };
        Self {
            colors: named(false).chain(named(true)).collect(),
            table: fresh(),
        }
    }
    /// The token of a color given in light and dark. A color no scheme color gives, such as one
    /// Compose composites over the surface itself, becomes a color of the table called `name`;
    /// without a name it is an error.
    pub(super) fn of(&self, pair: Js, name: Option<&str>) -> Outcome {
        let (light, dark) = (pair.need("light"), pair.need("dark"));
        let share = alpha(light)?;
        if share == 0. && alpha(dark)? == 0. {
            return Ok(text(TRANSPARENT));
        }
        if share != alpha(dark)? {
            return fail(&format!(
                "{} and {} differ in alpha",
                string_value(light),
                string_value(dark)
            ));
        }
        let seen = (channels(light), channels(dark));
        let found = self.colors.iter().find(|(_, color)| {
            let light = color.need("light");
            let dark = color.need("dark");
            let dark = if absent(dark) { light } else { dark };
            channels(light) == seen.0 && channels(dark) == seen.1
        });
        match (found, name) {
            (Some((found, _)), _) => {
                let opacity = rounded(share, 100.);
                Ok(text(&if opacity == 1. {
                    format!("${found}")
                } else {
                    format!("${found}/{}", shown(opacity))
                }))
            }
            (None, Some(name)) => self.own(name, light, dark),
            (None, None) => fail(&format!(
                "no token is {} in light and {} in dark",
                string_value(light),
                string_value(dark)
            )),
        }
    }
    fn own(&self, name: &str, light: Js, dark: Js) -> Outcome {
        let known = self.table.field(name);
        if truth(known) && !(equal(known.need("light"), light) && equal(known.need("dark"), dark)) {
            return fail(&format!("color {name} has two values"));
        }
        put(
            self.table,
            name,
            js!({ light: light, dark: dark, source: "measured" }),
        );
        Ok(text(&format!("${name}")))
    }
}
