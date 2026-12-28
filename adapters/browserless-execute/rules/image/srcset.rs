use std::cell::LazyCell;

#[derive(Debug, PartialEq)]
pub enum Selection<'a> {
    Missing,
    Unknown,
    Selected { url: &'a str, density: f64 },
}

enum Descriptor {
    Width(f64),
    Density(f64),
}

fn positive_integer(text: &str) -> Option<f64> {
    if !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse::<f64>().ok().filter(|n| *n > 0.0)
}

fn density(text: &str) -> Option<f64> {
    // Rust also accepts leading plus, trailing decimal points and named infinities.
    let mantissa = text.split(['e', 'E']).next()?;
    if text.starts_with('+')
        || mantissa.ends_with('.')
        || !text
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'.' | b'-' | b'+' | b'e' | b'E'))
    {
        return None;
    }
    text.parse::<f64>().ok().filter(|n| *n >= 0.0)
}

fn parse_descriptors(text: &str) -> Option<Descriptor> {
    let mut items = text.split_ascii_whitespace();
    let Some(first) = items.next() else {
        return Some(Descriptor::Density(1.0));
    };
    let second = items.next();
    if items.next().is_some() {
        return None;
    }
    if let Some(value) = first.strip_suffix('x') {
        return second
            .is_none()
            .then_some(Descriptor::Density(density(value)?));
    }
    // A future height is valid only alongside a width, in either order.
    let width = match second {
        None => first,
        Some(other) => {
            let (height, width) = if first.ends_with('h') {
                (first, other)
            } else {
                (other, first)
            };
            positive_integer(height.strip_suffix('h')?)?;
            width
        }
    };
    Some(Descriptor::Width(positive_integer(
        width.strip_suffix('w')?,
    )?))
}

fn candidates(mut input: &str) -> impl Iterator<Item = (&str, Descriptor)> {
    std::iter::from_fn(move || {
        loop {
            input = input.trim_start_matches(|c: char| c == ',' || c.is_ascii_whitespace());
            if input.is_empty() {
                return None;
            }
            // Commas inside the URL belong to it, including the comma in a data URL.
            let end = input
                .find(|c: char| c.is_ascii_whitespace())
                .unwrap_or(input.len());
            let (url, rest) = input.split_at(end);
            input = rest;
            if url.ends_with(',') {
                return Some((url.trim_end_matches(','), Descriptor::Density(1.0)));
            }

            // Even invalid descriptors consume commas through the next closing parenthesis.
            let mut in_parens = false;
            let mut parts = input.splitn(2, |c| {
                match c {
                    '(' => in_parens = true,
                    ')' => in_parens = false,
                    _ => {}
                }
                c == ',' && !in_parens
            });
            let descriptors = parts.next()?;
            input = parts.next().unwrap_or_default();
            if let Some(descriptor) = parse_descriptors(descriptors) {
                return Some((url, descriptor));
            }
        }
    })
}

pub fn select<'a>(
    src: &'a str,
    srcset: &'a str,
    dpr: f64,
    source_size: impl FnOnce() -> Option<f64>,
) -> Selection<'a> {
    let target = if dpr.is_finite() && dpr > 0.0 {
        dpr
    } else {
        1.0
    };
    let size = LazyCell::new(source_size);
    let mut fallback = !src.is_empty();
    let mut best = Selection::Missing;
    let mut consider = |url, density| {
        // Prefer the lowest sufficient density, otherwise the highest available.
        // Strict comparisons keep the first URL on ties.
        if let Selection::Selected {
            density: current, ..
        } = best
        {
            let better = if current < target {
                density > current
            } else {
                density >= target && density < current
            };
            if !better {
                return;
            }
        }
        best = Selection::Selected { url, density };
    };
    for (url, descriptor) in candidates(srcset) {
        let density = match descriptor {
            Descriptor::Width(width) => {
                fallback = false;
                let Some(value) = *size else {
                    return Selection::Unknown;
                };
                width / value
            }
            Descriptor::Density(value) => {
                // An implicit 1x also wins any tie with the appended src.
                fallback &= value != 1.0;
                value
            }
        };
        consider(url, density);
    }
    if fallback {
        consider(src, 1.0);
    }
    best
}

#[cfg(test)]
mod tests {
    use super::{Selection::*, select};

    fn unused() -> Option<f64> {
        panic!("unexpected source size request")
    }

    #[test]
    fn urls_and_separators() {
        for url in ["data:image/png;base64,AA", "a,b", "雪\u{a0}山\u{b}"] {
            let list = format!(" ,\t,\n{url},,,\x0c\rnext 2x");
            assert_eq!(
                select("src", &list, 1.0, unused),
                Selected { url, density: 1.0 }
            );
        }
        assert_eq!(select("", " ,, \t", 1.0, unused), Missing);
    }

    #[test]
    fn malformed_descriptors() {
        for item in [
            "0w", "-1w", "+2w", "1.5w", "1e2w", "2W", "2w 3w", "1h", "1w 0h", "1h 1h 2w", "1x 2x",
            "2w 1x", "1x 2w", "2h 1x", "1x 2h", "+1x", "1.x", "1.e2x", "-1x", "1e+x", "infx",
            "NaNx", "1X", "1x\u{b}", "１w",
        ] {
            assert_eq!(
                select("", &format!("bad {item}"), 1.0, unused),
                Missing,
                "{item}"
            );
        }
        assert_eq!(
            select("src", "bad (a, hidden 1x, b), ok .5E+1x", 2.0, unused),
            Selected {
                url: "ok",
                density: 5.0
            }
        );
        assert_eq!(select("", "bad (a, hidden 1x", 1.0, unused), Missing);
    }

    #[test]
    fn width_and_size() {
        let list = "a 0200w 1h, b 2h 200w, c 400w";
        assert_eq!(
            select("src", list, 1.0, || Some(400.0)),
            Selected {
                url: "c",
                density: 1.0
            }
        );
        assert_eq!(
            select("src", list, 1.0, || Some(100.0)),
            Selected {
                url: "a",
                density: 2.0
            }
        );
        assert_eq!(
            select("src", list, 1.0, || Some(0.0)),
            Selected {
                url: "a",
                density: f64::INFINITY
            }
        );
        assert_eq!(select("src", "a 1x, b 2w", 1.0, || None), Unknown);
    }

    #[test]
    fn fallback_and_stable_order() {
        for dpr in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            assert_eq!(
                select("src", "a 2x, b .5x", dpr, unused),
                Selected {
                    url: "src",
                    density: 1.0
                }
            );
        }
        for dpr in [1.5, 2.0, 4.0] {
            assert_eq!(
                select("src", "a 20e-1x, b 2x, c 1x", dpr, unused),
                Selected {
                    url: "a",
                    density: 2.0
                }
            );
        }
        assert_eq!(
            select("", "zero -0x", 1.0, unused),
            Selected {
                url: "zero",
                density: 0.0
            }
        );
    }

    #[test]
    fn long_list() {
        use std::fmt::Write;
        let mut list = String::new();
        for i in 1..=20000 {
            write!(list, "bad (x, y), u{i} {i}x, ").expect("write to string");
        }
        assert_eq!(
            select("", &list, 19999.5, unused),
            Selected {
                url: "u20000",
                density: 20000.0
            }
        );
    }
}
