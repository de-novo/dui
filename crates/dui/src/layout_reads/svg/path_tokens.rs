//! Reads path data into commands, numbers and arc flags.

const INVALID_NUMBER: &str = "SVG path data contains an invalid number";
const NOT_FINITE: &str = "SVG path coordinates are not finite";

#[derive(Clone, Debug)]
enum Token {
    Command(char),
    Number(f64),
    ArcFlag(bool),
}

/// The tokens of path data, read from front to back.
pub(super) struct PathTokens {
    tokens: Vec<Token>,
    index: usize,
}

impl PathTokens {
    pub(super) fn read(data: &str) -> Result<Self, String> {
        let tokens = tokenize(&data.chars().collect::<Vec<_>>())?;
        // SVG 2 §9.3.9: path data must begin with a moveto. Anything else is an error whose
        // partial rendering is not modeled here.
        if !matches!(tokens.first(), None | Some(Token::Command('M' | 'm'))) {
            return Err("SVG path data does not begin with a moveto".to_owned());
        }
        Ok(Self { tokens, index: 0 })
    }

    pub(super) fn at_end(&self) -> bool {
        self.index >= self.tokens.len()
    }

    /// The command that starts here; none where the values of the last one go on.
    pub(super) fn command(&mut self) -> Option<char> {
        let Some(Token::Command(command)) = self.tokens.get(self.index) else {
            return None;
        };
        self.index += 1;
        Some(*command)
    }

    pub(super) fn number(&mut self) -> Result<f64, String> {
        let Some(Token::Number(value)) = self.tokens.get(self.index) else {
            return Err("SVG path data ended inside a command".to_owned());
        };
        self.index += 1;
        Ok(*value)
    }

    /// A point, which a relative command counts from `origin`.
    pub(super) fn point(&mut self, origin: Option<(f64, f64)>) -> Result<(f64, f64), String> {
        let (dx, dy) = (self.number()?, self.number()?);
        let out = origin.map_or((dx, dy), |(x, y)| (x + dx, y + dy));
        if !out.0.is_finite() || !out.1.is_finite() {
            return Err(NOT_FINITE.to_owned());
        }
        Ok(out)
    }

    pub(super) fn arc_flag(&mut self) -> Result<bool, String> {
        let Some(Token::ArcFlag(flag)) = self.tokens.get(self.index) else {
            return Err("SVG path data ended inside an arc command".to_owned());
        };
        self.index += 1;
        Ok(*flag)
    }
}

fn tokenize(chars: &[char]) -> Result<Vec<Token>, String> {
    let mut tokens = Vec::new();
    let mut index = 0usize;
    let mut arc_parameter = None;
    while let Some(&ch) = chars.get(index) {
        if ch.is_whitespace() || ch == ',' {
            index += 1;
            continue;
        }
        if ch.is_ascii_alphabetic() {
            arc_parameter = matches!(ch, 'A' | 'a').then_some(0_u8);
            tokens.push(Token::Command(ch));
            index += 1;
            continue;
        }
        if !ch.is_ascii_digit() && !matches!(ch, '+' | '-' | '.') {
            return Err("SVG path data contains an unsupported character".to_owned());
        }
        // Each seven-parameter arc has two single-character flags. Split them before
        // scanning a number: even its exponent belongs only to the coordinate that follows
        // the flags.
        if let Some(parameter) = &mut arc_parameter {
            let flag = matches!(*parameter, 3 | 4);
            *parameter = (*parameter + 1) % 7;
            if flag {
                if !matches!(ch, '0' | '1') {
                    return Err("SVG elliptical arc flag is not 0 or 1".to_owned());
                }
                tokens.push(Token::ArcFlag(ch == '1'));
                index += 1;
                continue;
            }
        }
        let end = number_end(chars, index)?;
        let number = chars[index..end]
            .iter()
            .collect::<String>()
            .parse::<f64>()
            .ok()
            .filter(|number| number.is_finite())
            .ok_or(INVALID_NUMBER)?;
        tokens.push(Token::Number(number));
        index = end;
    }
    Ok(tokens)
}

/// Where the number that starts at `start` ends.
fn number_end(chars: &[char], start: usize) -> Result<usize, String> {
    let sign = |at: usize| usize::from(matches!(chars.get(at), Some('+' | '-')));
    let digits = |from: usize| {
        chars[from.min(chars.len())..]
            .iter()
            .take_while(|ch| ch.is_ascii_digit())
            .count()
    };
    let mut index = start + sign(start);
    let mut count = digits(index);
    index += count;
    if chars.get(index) == Some(&'.') {
        let decimals = digits(index + 1);
        index += 1 + decimals;
        count += decimals;
    }
    if count == 0 {
        return Err(INVALID_NUMBER.to_owned());
    }
    if matches!(chars.get(index), Some('e' | 'E')) {
        index += 1 + sign(index + 1);
        let exponent = digits(index);
        if exponent == 0 {
            return Err(INVALID_NUMBER.to_owned());
        }
        index += exponent;
    }
    Ok(index)
}
