//! Owns parsing cached JSON without changing the bits of its numbers.

use serde_json::{Map, Number, Value};

struct ExactJsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl ExactJsonParser<'_> {
    fn skip_ws(&mut self) {
        while matches!(self.bytes.get(self.pos), Some(b' ' | b'\n' | b'\r' | b'\t')) {
            self.pos += 1;
        }
    }

    fn consume(&mut self, expected: u8) -> bool {
        if self.bytes.get(self.pos) == Some(&expected) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn expect_bytes(&mut self, expected: &[u8]) -> bool {
        if self.bytes.get(self.pos..self.pos + expected.len()) == Some(expected) {
            self.pos += expected.len();
            true
        } else {
            false
        }
    }

    fn parse_value(&mut self, depth: usize) -> Option<Value> {
        if depth == 0 {
            return None;
        }
        self.skip_ws();
        match self.bytes.get(self.pos)? {
            b'{' => self.parse_object(depth - 1),
            b'[' => self.parse_array(depth - 1),
            b'"' => self.parse_string().map(Value::String),
            b't' => self.expect_bytes(b"true").then_some(Value::Bool(true)),
            b'f' => self.expect_bytes(b"false").then_some(Value::Bool(false)),
            b'n' => self.expect_bytes(b"null").then_some(Value::Null),
            b'-' | b'0'..=b'9' => self.parse_number().map(Value::Number),
            _ => None,
        }
    }

    fn parse_object(&mut self, depth: usize) -> Option<Value> {
        if !self.consume(b'{') {
            return None;
        }
        let mut object = Map::new();
        self.skip_ws();
        if self.consume(b'}') {
            return Some(Value::Object(object));
        }
        loop {
            self.skip_ws();
            let key = self.parse_string()?;
            self.skip_ws();
            if !self.consume(b':') {
                return None;
            }
            let value = self.parse_value(depth)?;
            object.insert(key, value);
            self.skip_ws();
            if self.consume(b'}') {
                return Some(Value::Object(object));
            }
            if !self.consume(b',') {
                return None;
            }
        }
    }

    fn parse_array(&mut self, depth: usize) -> Option<Value> {
        if !self.consume(b'[') {
            return None;
        }
        let mut array = Vec::new();
        self.skip_ws();
        if self.consume(b']') {
            return Some(Value::Array(array));
        }
        loop {
            array.push(self.parse_value(depth)?);
            self.skip_ws();
            if self.consume(b']') {
                return Some(Value::Array(array));
            }
            if !self.consume(b',') {
                return None;
            }
        }
    }

    fn parse_hex4(&mut self) -> Option<u32> {
        let digits = self.bytes.get(self.pos..self.pos + 4)?;
        let mut value = 0_u32;
        for digit in digits {
            value = value * 16
                + match digit {
                    b'0'..=b'9' => u32::from(digit - b'0'),
                    b'a'..=b'f' => u32::from(digit - b'a') + 10,
                    b'A'..=b'F' => u32::from(digit - b'A') + 10,
                    _ => return None,
                };
        }
        self.pos += 4;
        Some(value)
    }

    fn parse_string(&mut self) -> Option<String> {
        if !self.consume(b'"') {
            return None;
        }
        let mut out = String::new();
        let mut segment_start = self.pos;
        while self.pos < self.bytes.len() {
            let byte = self.bytes[self.pos];
            if byte == b'"' {
                if segment_start < self.pos {
                    out.push_str(std::str::from_utf8(&self.bytes[segment_start..self.pos]).ok()?);
                }
                self.pos += 1;
                return Some(out);
            }
            if byte != b'\\' {
                if byte < 0x20 {
                    return None;
                }
                self.pos += 1;
                continue;
            }
            if segment_start < self.pos {
                out.push_str(std::str::from_utf8(&self.bytes[segment_start..self.pos]).ok()?);
            }
            self.pos += 1;
            let escaped = *self.bytes.get(self.pos)?;
            self.pos += 1;
            match escaped {
                b'"' => out.push('"'),
                b'\\' => out.push('\\'),
                b'/' => out.push('/'),
                b'b' => out.push('\u{0008}'),
                b'f' => out.push('\u{000c}'),
                b'n' => out.push('\n'),
                b'r' => out.push('\r'),
                b't' => out.push('\t'),
                b'u' => {
                    let first = self.parse_hex4()?;
                    let scalar = if (0xd800..0xdc00).contains(&first) {
                        if !(self.consume(b'\\') && self.consume(b'u')) {
                            return None;
                        }
                        let second = self.parse_hex4()?;
                        if !(0xdc00..0xe000).contains(&second) {
                            return None;
                        }
                        0x1_0000 + ((first - 0xd800) << 10) + (second - 0xdc00)
                    } else if (0xdc00..0xe000).contains(&first) {
                        return None;
                    } else {
                        first
                    };
                    out.push(char::from_u32(scalar)?);
                }
                _ => return None,
            }
            segment_start = self.pos;
        }
        None
    }

    fn parse_number(&mut self) -> Option<Number> {
        let start = self.pos;
        self.consume(b'-');
        if self.consume(b'0') {
            if matches!(self.bytes.get(self.pos), Some(b'0'..=b'9')) {
                return None;
            }
        } else {
            let digits_start = self.pos;
            while matches!(self.bytes.get(self.pos), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
            if self.pos == digits_start {
                return None;
            }
        }
        let mut floating = false;
        if self.consume(b'.') {
            floating = true;
            let fraction_start = self.pos;
            while matches!(self.bytes.get(self.pos), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
            if self.pos == fraction_start {
                return None;
            }
        }
        if matches!(self.bytes.get(self.pos), Some(b'e' | b'E')) {
            floating = true;
            self.pos += 1;
            if matches!(self.bytes.get(self.pos), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            let exponent_start = self.pos;
            while matches!(self.bytes.get(self.pos), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
            if self.pos == exponent_start {
                return None;
            }
        }
        let text = std::str::from_utf8(self.bytes.get(start..self.pos)?).ok()?;
        if !floating {
            let integer = if text.starts_with('-') {
                text.parse::<i64>().ok().map(Number::from)
            } else {
                text.parse::<u64>().ok().map(Number::from)
            };
            if let Some(number) = integer {
                return Some(number);
            }
        }
        Number::from_f64(text.parse::<f64>().ok()?)
    }
}

pub(super) fn parse_exact_json_value(bytes: &[u8]) -> Option<Value> {
    let mut parser = ExactJsonParser { bytes, pos: 0 };
    let value = parser.parse_value(256)?;
    parser.skip_ws();
    (parser.pos == bytes.len()).then_some(value)
}

#[cfg(test)]
mod tests {
    use super::parse_exact_json_value;

    #[test]
    fn exact_json_parser_preserves_float_bits() {
        let input = r#"{"escaped":"a\n\uD83D\uDE00","float":0.9793420045906657,"integer":42}"#;
        let Some(value) = parse_exact_json_value(input.as_bytes()) else {
            panic!("cache json parses")
        };
        assert_eq!(
            value["float"].as_f64().map(f64::to_bits),
            Some(0x3fef56c50b2a1c99)
        );
        assert_eq!(value["escaped"].as_str(), Some("a\n😀"));
        assert_eq!(value["integer"].as_u64(), Some(42));
    }
}
