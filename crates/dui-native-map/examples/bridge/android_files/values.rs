//! The values that an attribute or a resource writes out in full.
use super::{F, text};
use dui_native_map::foundation::fact::Number;

/// A value with its unit, or neither when the file leaves the value to something else.
#[derive(Default)]
pub struct Written {
    pub value: Option<F>,
    pub unit: Option<&'static str>,
}

impl Written {
    pub fn of(value: F) -> Self {
        Self {
            value: Some(value),
            unit: None,
        }
    }
}

pub fn number(value: f64) -> F {
    F::Number(Number {
        value,
        whole: false,
    })
}

/// The bytes of `#rgb`, `#argb`, `#rrggbb` or `#aarrggbb`, with the alpha last.
pub fn color(raw: &str) -> Option<F> {
    let digits = raw.strip_prefix('#')?;
    let nibbles: Vec<u32> = digits
        .chars()
        .map(|digit| digit.to_digit(16))
        .collect::<Option<_>>()?;
    let mut bytes: Vec<u32> = match nibbles.len() {
        3 | 4 => nibbles.iter().map(|one| one * 17).collect(),
        6 | 8 => nibbles
            .chunks(2)
            .map(|pair| pair.iter().fold(0, |byte, one| byte * 16 + one))
            .collect(),
        _ => return None,
    };
    if bytes.len() == 4 {
        bytes.rotate_left(1);
    } else {
        bytes.push(255);
    }
    let bytes = bytes.into_iter().map(|byte| number(f64::from(byte)));
    Some(F::List(bytes.collect()))
}

/// A number such as `-1`, `1.` or `.5`, without an exponent.
pub fn decimal(raw: &str) -> Option<f64> {
    let bare = raw.strip_prefix(['+', '-']).unwrap_or(raw);
    let plain = bare.bytes().all(|b| b.is_ascii_digit() || b == b'.');
    plain
        .then(|| raw.parse().ok())
        .flatten()
        .filter(|v: &f64| v.is_finite())
}

pub fn is_word(name: &str) -> bool {
    !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_')
}

/// The attribute of the theme in `?android:attr/colorAccent`, `?attr/colorPrimary` or
/// `?colorPrimary`.
pub fn theme(raw: &str) -> Option<String> {
    let mut name = raw.strip_prefix('?')?;
    if let Some((package, rest)) = name.split_once(':') {
        if !is_word(&package.replace('.', "_")) {
            return None;
        }
        name = rest;
    }
    let name = name.strip_prefix("attr/").unwrap_or(name);
    is_word(name).then(|| format!("R.attr.{name}"))
}

/// What the text of an attribute says without a rule of that attribute.
pub fn literal(raw: &str) -> Written {
    if let Some(color) = color(raw) {
        return Written::of(color);
    }
    let units = [("dp", "dp"), ("dip", "dp"), ("px", "px"), ("sp", "sp")];
    let (amount, unit) = units
        .iter()
        .find_map(|(suffix, unit)| Some((raw.strip_suffix(suffix)?, Some(*unit))))
        .unwrap_or((raw, None));
    if let Some(value) = decimal(amount) {
        return Written {
            value: Some(number(value)),
            unit,
        };
    }
    match raw {
        "true" | "false" => Written::of(F::Bool(raw == "true")),
        _ => theme(raw).map_or_else(Written::default, |name| {
            Written::of(F::object([("api", text(name))]))
        }),
    }
}
