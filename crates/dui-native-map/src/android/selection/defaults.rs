//! Compose Material defaults. Decide the role before asking the host for
//! theme colors, so disabled fields never read the focus state.
use super::*;
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Chip,
    Bounded,
    Search,
    Touch,
    Role,
    Indicator,
    Focus,
}

fn faded(v: &F, share: f64) -> Result<String, F> {
    let channels = v.at("color").items();
    if channels.len() != 4 {
        return Err(error(&format!(
            "{} is not a color",
            v.string("role").unwrap_or_default()
        )));
    }
    let mut out = String::from("#");
    for (i, part) in channels.iter().enumerate() {
        let Some(mut x) = part.number() else {
            out.push_str("NaN");
            continue;
        };
        if i == 3 {
            x *= share;
        }
        let nearest = if x - x.floor() >= 0.5 {
            x.ceil()
        } else {
            x.floor()
        };
        if nearest < 0. {
            out.push('-');
        }
        // The sign counts toward the minimum length in padStart(2).
        let digits = if nearest < 0. { 1 } else { 2 };
        out.push_str(&format!("{:0digits$x}", nearest.abs() as u128));
    }
    Ok(out)
}
pub(super) fn read(kind: Kind, v: &F) -> Option<F> {
    let dp = |x| size(x, "dp");
    match kind {
        Kind::Chip => Some(obj([
            (
                "start",
                dp(if yes(v, "avatar") || !yes(v, "leading") {
                    4.
                } else {
                    8.
                }),
            ),
            ("end", dp(if yes(v, "trailing") { 8. } else { 4. })),
        ])),
        Kind::Bounded => Some(obj([("min", dp(360.)), ("max", dp(720.))])),
        Kind::Search => {
            let room = v.at("room").number()?;
            let width = if room <= 312. {
                room
            } else {
                312_f64.max(room * 0.5)
            };
            Some(n(width.min(v.at("most").number().unwrap_or(f64::INFINITY))))
        }
        Kind::Touch => Some(n(v.at("size").number().unwrap_or(48.).max(0.))),
        Kind::Role => {
            if yes(v, "shaped") {
                return Some(error(
                    "The line follows the shape of the field, which no value of the model describes",
                ));
            }
            let enabled = yes(v, "enabled");
            if enabled && !v.has("focused") {
                return Some(obj([("askFocus", F::Bool(true))]));
            }
            let focused = enabled && yes(v, "focused");
            let role = if !enabled {
                "onSurface"
            } else if yes(v, "invalid") {
                "error"
            } else if focused {
                "primary"
            } else {
                "onSurfaceVariant"
            };
            Some(obj([
                ("role", text(role)),
                ("key", text(if focused { "focused" } else { "unfocused" })),
                ("thickness", n(if focused { 2. } else { 1. })),
            ]))
        }
        Kind::Indicator => {
            let share = if yes(v, "enabled") { 1. } else { 0.38 };
            let color = match faded(v, share) {
                Ok(x) => x,
                Err(e) => return Some(e),
            };
            let width = v.at("width").number()?;
            if width <= 0. {
                return Some(F::Bool(false));
            }
            Some(keyword(format!(
                "inset 0px {}px 0px 0px {color}",
                js_text(-width)
            )))
        }
        Kind::Focus => Some(match faded(v, 0.1) {
            Ok(x) => obj([("kind", text("color")), ("value", text(x))]),
            Err(e) => e,
        }),
    }
}
