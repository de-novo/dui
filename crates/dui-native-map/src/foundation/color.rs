//! Recorded colors allow fractional and out-of-gamut components. The rgba
//! value kind has its own stricter boundary and accepts only bytes.
use super::fact::FactValue;

pub fn color(value: &FactValue) -> Option<String> {
    match value {
        FactValue::Text(text)
            if matches!(text.len(), 7 | 9)
                && text
                    .strip_prefix('#')?
                    .bytes()
                    .all(|b| b.is_ascii_hexdigit()) =>
        {
            let mut result = text.to_ascii_lowercase();
            if result.len() == 7 {
                result.push_str("ff");
            }
            Some(result)
        }
        FactValue::List(values) if values.len() == 4 => {
            let mut bytes = [0; 4];
            for (out, item) in bytes.iter_mut().zip(values) {
                *out = item
                    .number()
                    .filter(|n| n.is_finite())?
                    .clamp(0.0, 255.0)
                    .round() as u8;
            }
            Some(format!("#{:08x}", u32::from_be_bytes(bytes)))
        }
        FactValue::Text(_)
        | FactValue::List(_)
        | FactValue::Null
        | FactValue::Number(_)
        | FactValue::Bool(_)
        | FactValue::Record(_) => None,
    }
}

/// Unlike a recorded drawing color, each native style channel must already be a byte.
pub fn rgba_bytes<T>(items: &[T], number: impl Fn(&T) -> Option<f64>) -> Option<[u8; 4]> {
    let [r, g, b, a] = items else { return None };
    let byte = |item: &T| {
        let n = number(item)?;
        (n.fract() == 0. && (0.0..=255.).contains(&n)).then_some(n as u8)
    };
    Some([byte(r)?, byte(g)?, byte(b)?, byte(a)?])
}

pub fn hex(bytes: [u8; 4]) -> String {
    format!("#{:08x}", u32::from_be_bytes(bytes))
}
