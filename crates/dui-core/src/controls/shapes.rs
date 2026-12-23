//! The paths of the shapes a look describes by numbers: an arc, a waving arc, and a shape on
//! its way from one path to another.

use super::{
    table::{Arc, Wave},
    value::rounded,
};
use std::f64::consts::TAU;

/// Straight pieces of one swing of a wave. Each is shorter than two pixels.
const PIECES: f64 = 12.0;

/// The path from one turn to another, clockwise from twelve o'clock.
pub(super) fn arc(arc: &Arc, from: f64, to: f64) -> String {
    let centre = arc.size / 2.0;
    let point = |turn: f64, radius: f64| {
        let angle = turn * TAU;
        format!(
            "{} {}",
            rounded(centre + radius * angle.sin()),
            rounded(centre - radius * angle.cos())
        )
    };
    if let Some(wave) = &arc.wave {
        return waving(wave, from, to, point);
    }
    let radius = (arc.size - arc.stroke) / 2.0;
    let segment = |from: f64, to: f64| {
        let large = u8::from(to - from > 0.5);
        format!(
            "A{0} {0} 0 {large} 1 {1}",
            rounded(radius),
            point(to, radius)
        )
    };
    // One arc command cannot draw a whole circle.
    let middle = (from + to) / 2.0;
    format!(
        "M{}{}{}",
        point(from, radius),
        segment(from, middle),
        segment(middle, to.min(from + 1.0))
    )
}

fn waving(wave: &Wave, from: f64, to: f64, point: impl Fn(f64, f64) -> String) -> String {
    let (middle, swing) = (
        (wave.outer + wave.inner) / 2.0,
        (wave.outer - wave.inner) / 2.0,
    );
    let pieces = ((to - from) * wave.count * PIECES).ceil().max(1.0);
    let points: Vec<String> = (0..=pieces as usize)
        .map(|piece| {
            let turn = from + (to - from) * piece as f64 / pieces;
            point(turn, middle + swing * (turn * wave.count * TAU).cos())
        })
        .collect();
    format!("M{}", points.join("L"))
}

/// The path between two paths of the same commands: each of its numbers is that far from the
/// number of the first path to that of the second.
pub(super) fn between(from: &str, to: &str, at: f64) -> Result<String, String> {
    let ((commands, first), (others, second)) = (split(from)?, split(to)?);
    if commands != others {
        return Err("two shapes of different commands have none between them".to_owned());
    }
    let mut numbers = first.iter().zip(&second);
    let mut path = String::new();
    for (command, count) in commands {
        path.push(command);
        let part: Vec<String> = numbers
            .by_ref()
            .take(count)
            .map(|(from, to)| rounded(from + (to - from) * at).to_string())
            .collect();
        path.push_str(&part.join(" "));
    }
    Ok(path)
}

/// The commands of a path, each with the number of its numbers, and all the numbers. The
/// numbers of a look's glyph stand apart by single spaces.
type Commands = (Vec<(char, usize)>, Vec<f64>);

fn split(path: &str) -> Result<Commands, String> {
    let mut commands = Vec::new();
    let mut numbers = Vec::new();
    let mut rest = path;
    while let Some(command) = rest.chars().next() {
        rest = &rest[command.len_utf8()..];
        let end = rest
            .find(|character: char| character.is_ascii_alphabetic())
            .unwrap_or(rest.len());
        let (own, next) = rest.split_at(end);
        let before = numbers.len();
        for number in own.split_whitespace() {
            numbers.push(
                number
                    .parse()
                    .map_err(|_| format!("bad number {number} in a path"))?,
            );
        }
        commands.push((command, numbers.len() - before));
        rest = next;
    }
    Ok((commands, numbers))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::controls::table::Amount;

    fn ring(wave: Option<Wave>) -> Arc {
        Arc {
            size: 40.0,
            stroke: 4.0,
            from: Amount::Fixed(0.0),
            to: Amount::Fixed(0.0),
            round: true,
            square: false,
            wave,
        }
    }

    #[test]
    fn an_arc_runs_clockwise_from_the_top() {
        assert_eq!(
            arc(&ring(None), 0.0, 0.25),
            "M20 2A18 18 0 0 1 32.7279 7.2721A18 18 0 0 1 38 20"
        );
    }

    #[test]
    fn a_waving_arc_starts_outside_and_swings_to_the_inner_radius() {
        let wave = Wave {
            count: 4.0,
            inner: 16.0,
            outer: 18.0,
        };
        let path = arc(&ring(Some(wave)), 0.0, 0.25);
        let points: Vec<&str> = path.trim_start_matches('M').split('L').collect();
        assert_eq!(points.len(), PIECES as usize + 1);
        assert_eq!(points[0], "20 2");
        // Half a swing further, an eighth of a turn round.
        let inner = 20.0 + 16.0 / 2.0_f64.sqrt();
        assert_eq!(
            points[6],
            format!("{} {}", rounded(inner), rounded(40.0 - inner))
        );
        assert_eq!(points[12], "38 20");
    }

    #[test]
    fn a_shape_between_two_has_the_numbers_between_theirs() {
        let half = between("M0 0L10 0Z", "M2 4L10 8Z", 0.5);
        assert_eq!(half.as_deref(), Ok("M1 2L10 4Z"));
        assert!(between("M0 0L1 1", "M0 0Z", 0.5).is_err());
        assert!(between("M0 x", "M0 0", 0.5).is_err());
    }
}
