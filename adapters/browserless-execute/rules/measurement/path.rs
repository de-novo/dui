//! Straight SVG path commands have different arities. In particular, H
//! and V do not start a new coordinate pair. Complete a relative subpath
//! at its own starting point before interpreting the next command.
use super::{Rect, space};

struct Input<'a>(&'a str);

impl Input<'_> {
    fn skip(&mut self) {
        self.0 = self.0.trim_start_matches(|c: char| space(c) || c == ',');
    }
    fn take(&mut self, options: &[u8]) -> Option<u8> {
        let byte = *self.0.as_bytes().first()?;
        if !options.contains(&byte) {
            return None;
        }
        self.0 = &self.0[1..];
        Some(byte)
    }
    fn digits(&mut self) -> usize {
        let n = self.0.bytes().take_while(u8::is_ascii_digit).count();
        self.0 = &self.0[n..];
        n
    }
    fn number(&mut self) -> Option<f64> {
        self.skip();
        self.decimal()
    }
    fn decimal(&mut self) -> Option<f64> {
        let start = self.0;
        self.take(b"+-");
        let mut digits = self.digits();
        if self.take(b".").is_some() {
            digits += self.digits();
        }
        if digits == 0 {
            return None;
        }
        let exponent = self.0;
        if self.take(b"eE").is_some() {
            self.take(b"+-");
            if self.digits() == 0 {
                // A length may end in em. Leave the suffix untouched.
                // The path grammar still rejects an incomplete exponent.
                self.0 = exponent;
            }
        }
        let value = start[..start.len() - self.0.len()].parse::<f64>().ok()?;
        value.is_finite().then_some(value)
    }
}

/// Scalar attributes take the longest finite decimal prefix, unlike
/// paths, where the remainder must also be valid commands or numbers.
pub(super) fn prefix(text: &str) -> Option<f64> {
    Input(text.trim_start_matches(space)).decimal()
}

pub(super) fn points(text: &str) -> Option<Rect> {
    let mut input = Input(text);
    let mut bounds: Option<Rect> = None;
    loop {
        input.skip();
        if input.0.is_empty() {
            return Some(bounds.unwrap_or_default());
        }
        let point = Rect::point(input.number()?, input.number()?);
        bounds = Some(bounds.map_or(point, |old| old.union(point)));
    }
}

pub(super) fn path(text: &str) -> Option<Rect> {
    let mut input = Input(text);
    let mut command = 0u8;
    let mut cursor = (0., 0.);
    let mut start = cursor;
    let mut bounds: Option<Rect> = None;
    loop {
        input.skip();
        if input.0.is_empty() {
            return Some(bounds.unwrap_or_default());
        }
        if let Some(op) = input.take(b"MmLlHhVvZz") {
            command = op;
            if bounds.is_none() && !op.eq_ignore_ascii_case(&b'M') {
                return None;
            }
            if op.eq_ignore_ascii_case(&b'Z') {
                cursor = start;
                command = 0;
                continue;
            }
        }
        if command == 0 {
            return None;
        }
        let relative = command.is_ascii_lowercase();
        let op = command.to_ascii_uppercase();
        if op != b'V' {
            cursor.0 = if relative { cursor.0 } else { 0. } + input.number()?;
        }
        if op != b'H' {
            cursor.1 = if relative { cursor.1 } else { 0. } + input.number()?;
        }
        if !cursor.0.is_finite() || !cursor.1.is_finite() {
            return None;
        }
        if op == b'M' {
            start = cursor;
            command = if relative { b'l' } else { b'L' };
        }
        let point = Rect::point(cursor.0, cursor.1);
        bounds = Some(bounds.map_or(point, |old| old.union(point)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn axis_commands_repeat_and_close_resets_the_cursor() {
        assert_eq!(
            path("m10 20 h5 -12 v-4 10 z l1 -2"),
            Some(Rect([3., 16., 12., 10.]))
        );
        assert_eq!(path("M.5 0V.5H380.5V0"), Some(Rect([0.5, 0., 380., 0.5])));
        assert_eq!(path("M+1e2 -2 40-4h-4"), Some(Rect([36., -4., 64., 2.])));
        assert_eq!(points("-1,3 +4 .5e1 -1 0"), Some(Rect([-1., 0., 5., 5.])));
    }
    #[test]
    fn an_invalid_coordinate_or_unsupported_command_cannot_supply_a_box() {
        for text in [
            "L10 20",
            "M0 0Z 5 6",
            "M10",
            "M1e400 0",
            "M1e- 0",
            "M1 2C3 4 5 6 7 8",
        ] {
            assert_eq!(path(text), None);
        }
        assert_eq!(points("1 2 3"), None);
        assert_eq!(points("1 2 x 4"), None);
        assert_eq!(points(""), Some(Rect::default()));
    }

    #[test]
    fn scalar_lengths_end_at_a_unit_or_an_incomplete_exponent() {
        for (text, value) in [
            (" +.5em", 0.5),
            ("-2.1e-2px", -0.021),
            ("1e+", 1.),
            ("2. 4", 2.),
            ("0x10", 0.),
        ] {
            assert_eq!(prefix(text), Some(value));
        }
        for text in ["", "NaN", "-Infinity", "1e400", ",1", "px"] {
            assert_eq!(prefix(text), None);
        }
    }
}
