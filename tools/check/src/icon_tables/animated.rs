//! AnimatedIcons retain only the two settled frames.
use super::{Cache, Source};
use crate::Result;
use serde::Serialize;
use std::collections::BTreeMap;

pub(super) const NAMES: [&str; 14] = [
    "add_event",
    "arrow_menu",
    "close_menu",
    "ellipsis_search",
    "event_add",
    "home_menu",
    "list_view",
    "menu_arrow",
    "menu_close",
    "menu_home",
    "pause_play",
    "play_pause",
    "search_ellipsis",
    "view_list",
];

#[derive(Serialize)]
pub(super) struct Table {
    #[serde(rename = "schemaVersion")]
    schema_version: u8,
    set: &'static str,
    sources: Vec<Source>,
    icons: BTreeMap<&'static str, Frames>,
}

#[derive(Serialize)]
struct Frames {
    size: [serde_json::Number; 2],
    start: Vec<Path>,
    end: Vec<Path>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    mirrored: bool,
}

#[derive(Serialize)]
struct Path {
    data: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    opacity: Option<f64>,
}

fn between<'a>(text: &'a str, start: &str, end: char) -> Result<&'a str> {
    text.split_once(start)
        .and_then(|(_, s)| s.split_once(end))
        .map(|(value, _)| value)
        .ok_or_else(|| format!("missing {start}…{end} in animated icon").into())
}

fn round(value: &str) -> Result<f64> {
    // Math.round selects the positive neighbour on a tie, including negative coordinates.
    let n = value.trim().parse::<f64>()? * 1000.;
    Ok((n.floor() + if n - n.floor() >= 0.5 { 1. } else { 0. }) / 1000.)
}

fn endpoints<'a>(mut values: impl Iterator<Item = &'a str>) -> Result<[&'a str; 2]> {
    let first = values.next().ok_or("missing frame values")?;
    Ok([first, values.last().unwrap_or(first)])
}

fn paths(text: &str, frames: &mut Frames) -> Result {
    let opacity = endpoints(
        between(text, "opacities: <double>[", ']')?
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty()),
    )?;
    let mut data = [String::new(), String::new()];
    for command in text.split("_Path").skip(1) {
        let op = match command.split_once('(').map(|(op, _)| op) {
            Some("MoveTo") => 'M',
            Some("LineTo") => 'L',
            Some("CubicTo") => 'C',
            Some("Close") => 'Z',
            _ => continue,
        };
        for d in &mut data {
            // Keep the recorded close/move grouping. The six missing moves are
            // audited in docs/en/flutter-animated-icons.md and remain unverified.
            if !(op == 'M' && d.ends_with('Z')) {
                d.push(op);
            }
        }
        for (index, list) in command.split("<Offset>[").skip(1).enumerate() {
            let (list, _) = list.split_once(']').ok_or("unclosed offset list")?;
            let offsets = endpoints(list.split("Offset(").skip(1))?;
            for (d, offset) in data.iter_mut().zip(offsets) {
                let (x, y) = offset
                    .split_once(')')
                    .and_then(|(point, _)| point.split_once(','))
                    .ok_or("invalid offset")?;
                if index > 0 {
                    d.push(' ');
                }
                d.push_str(&format!("{} {}", round(x)?, round(y)?));
            }
        }
    }
    for ((out, data), opacity) in [&mut frames.start, &mut frames.end]
        .into_iter()
        .zip(data)
        .zip(opacity)
    {
        let opacity = round(opacity)?;
        if opacity != 0. {
            out.push(Path {
                data,
                opacity: (opacity < 1.).then_some(opacity),
            });
        }
    }
    Ok(())
}

fn parse(text: &str) -> Result<Frames> {
    let (width, height) = between(text, "_AnimatedIconData(Size(", ')')?
        .split_once(',')
        .ok_or("invalid icon size")?;
    let dimension = |s: &str| -> Result<serde_json::Number> {
        Ok(s.trim().parse::<f64>()?.to_string().parse()?)
    };
    let mut frames = Frames {
        size: [dimension(width)?, dimension(height)?],
        start: vec![],
        end: vec![],
        mirrored: text
            .split_once("matchTextDirection:")
            .is_some_and(|(_, s)| s.trim_start().starts_with("true")),
    };
    for path in text.split("_PathFrames(").skip(1) {
        paths(path, &mut frames)?;
    }
    Ok(frames)
}

pub(super) fn build(cache: &Cache) -> Result<Table> {
    let mut table = Table {
        schema_version: 1,
        set: "flutter-animated-icons",
        sources: vec![],
        icons: BTreeMap::new(),
    };
    for name in NAMES {
        let file = format!("{name}.g.dart");
        let (source, text) =
            cache.flutter(&file, &format!("material/animated_icons/data/{file}"))?;
        table.sources.push(source);
        table
            .icons
            .insert(name, parse(&text).map_err(|e| format!("{file}: {e}"))?);
    }
    Ok(table)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keep_only_visible_endpoints_and_round_ties_toward_positive_infinity() -> Result {
        let icon = parse(
            "_AnimatedIconData(Size(24.0, 18.5), matchTextDirection: true,
            _PathFrames(opacities: <double>[0, 1, 0.75],
            _PathMoveTo(<Offset>[Offset(1, 2), Offset(3, 4), Offset(-1.0625, 0.0625)])
            _PathLineTo(<Offset>[Offset(0, 0)]) _PathClose())
            _PathFrames(opacities: <double>[1, 0],
            _PathCubicTo(<Offset>[Offset(1, 2)], <Offset>[Offset(3, 4)], <Offset>[Offset(5, 6)]))",
        )?;
        assert_eq!(
            serde_json::to_value(icon)?,
            serde_json::json!({
                "size":[24,18.5],"mirrored":true,"start":[{"data":"C1 2 3 4 5 6"}],
                "end":[{"data":"M-1.062 0.063L0 0Z","opacity":0.75}]
            })
        );
        Ok(())
    }

    #[test]
    fn preserve_recorded_contour_gap_after_close() -> Result {
        let icon = parse(
            "_AnimatedIconData(Size(1, 1), _PathFrames(opacities: <double>[1], _PathClose(), _PathMoveTo(<Offset>[Offset(1, 2)]))",
        )?;
        assert_eq!(icon.start[0].data, "Z1 2");
        assert_eq!(icon.end[0].data, "Z1 2");
        Ok(())
    }

    #[test]
    fn reject_missing_size_or_frames() {
        assert!(parse("").is_err());
        assert!(parse("_AnimatedIconData(Size(1, 2), _PathFrames(opacities: <double>[])").is_err());
        assert!(parse("_AnimatedIconData(Size(1, 2), _PathFrames(opacities: <double>[1], _PathMoveTo(<Offset>[]))").is_err());
    }
}
