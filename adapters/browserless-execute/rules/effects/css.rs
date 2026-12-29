//! Serialize a keyframe list for the existing CSS cascade and sampler.
use super::{index, same, write};

/// One keyframe at a repeated offset is the earlier side of a jump. CSS
/// would otherwise merge the two blocks.
const JUMP: f64 = 1e-9;

struct Input<'a> {
    text: &'a [u16],
    fields: std::slice::Iter<'a, f64>,
}

impl<'a> Input<'a> {
    fn take(&mut self) -> Option<&'a [u16]> {
        let n = index(*self.fields.next()?)?;
        let (value, rest) = self.text.split_at_checked(n)?;
        self.text = rest;
        Some(value)
    }
}

struct Block<'a> {
    offset: f64,
    declarations: Vec<(&'a [u16], &'a [u16])>,
    easing: &'a [u16],
    composite: &'a [u16],
}

fn usable(value: &[u16]) -> bool {
    !value.is_empty()
        && !value.iter().any(|&unit| matches!(unit, 123 | 125))
        && (!value.contains(&59)
            || value.iter().any(|&unit| matches!(unit, 34 | 39))
            || value.windows(4).any(|part| same(part, "url(")))
}

/// Round the binary percentage to nine decimal places, with ties going
/// up as in Number.toFixed. Avoid rounding twice at a half step.
fn percentage(fraction: f64) -> String {
    let bits = (fraction * 100.).to_bits();
    let shift = 1075 - ((bits >> 52) & 0x7ff);
    if shift >= 128 {
        return "0".into();
    }
    let significand = (bits & ((1 << 52) - 1)) | (1 << 52);
    let scaled = (u128::from(significand) * 1_000_000_000 + (1 << (shift - 1))) >> shift;
    let rounded = scaled as f64 / 1e9;
    if (1..1000).contains(&scaled) {
        format!("{rounded:e}")
    } else {
        rounded.to_string()
    }
}

impl Block<'_> {
    fn emit(&self, out: &mut Vec<u16>) {
        write(out, &percentage(self.offset));
        write(out, "%{");
        for (key, value) in &self.declarations {
            out.extend_from_slice(key);
            write(out, ":");
            out.extend_from_slice(value);
            write(out, ";");
        }
        write(out, "animation-timing-function:");
        out.extend_from_slice(self.easing);
        if !self.composite.is_empty() && !same(self.composite, "auto") {
            write(out, ";animation-composition:");
            out.extend_from_slice(self.composite);
        }
        write(out, "}");
    }
}

/// Fields give the name length, then each offset, declaration count,
/// key and value lengths, easing length and composite length in UTF-16.
pub(super) fn compile(units: &[u16], fields: &[f64], out: &mut Vec<u16>) -> Option<()> {
    let mut input = Input {
        text: units,
        fields: fields.iter(),
    };
    let name = input.take()?;
    let mut blocks = Vec::new();
    let mut previous = 0.;
    while let Some(&offset) = input.fields.next() {
        if !(previous..=1.).contains(&offset) {
            return None;
        }
        previous = offset;
        let count = index(*input.fields.next()?)?;
        let mut declarations = Vec::new();
        for _ in 0..count {
            let property = input.take()?;
            let value = input.take()?;
            if usable(value) {
                declarations.push((property, value));
            }
        }
        blocks.push(Block {
            offset,
            declarations,
            easing: input.take()?,
            composite: input.take()?,
        });
    }
    if !input.text.is_empty() {
        return None;
    }
    let mut next = f64::INFINITY;
    for block in blocks.iter_mut().rev() {
        if block.offset >= next {
            block.offset = (next - JUMP).max(0.);
        }
        next = block.offset;
    }
    write(out, "@keyframes ");
    out.extend_from_slice(name);
    write(out, "{");
    for block in blocks {
        block.emit(out);
    }
    write(out, "}");
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percentage_preserves_whole_values_and_small_jumps() {
        for (offset, want) in [
            (0., "0"),
            (-0., "0"),
            (1., "100"),
            (1. / 3., "33.333333333"),
            (0.5 - JUMP, "49.9999999"),
            (JUMP, "1e-7"),
            (0.00000001, "0.000001"),
        ] {
            assert_eq!(percentage(offset), want);
        }
    }

    #[test]
    fn reject_incomplete_fields_and_keep_literal_declaration_contents() {
        let source = "kwidthurl(a;b)linearadd".encode_utf16().collect::<Vec<_>>();
        let fields = [1., 1., 1., 5., 8., 6., 3.];
        let mut out = Vec::new();
        compile(&source, &fields, &mut out).expect("rule");
        assert_eq!(
            String::from_utf16(&out).expect("text"),
            "@keyframes k{100%{width:url(a;b);animation-timing-function:linear;animation-composition:add}}"
        );
        for i in 0..fields.len() {
            assert!(compile(&source, &fields[..i], &mut Vec::new()).is_none());
        }
        assert!(compile(&source[..source.len() - 1], &fields, &mut Vec::new()).is_none());
        for v in ["", "abc}", "a;b", "{"] {
            assert!(!usable(&v.encode_utf16().collect::<Vec<_>>()));
        }
    }
}
