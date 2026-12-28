//! Select each family in shorthand order. Every tied face stays in the
//! set's iteration order, including after a deletion and reinsertion.
use super::common::{self, FaceRanges, RequestedStyle};
use std::collections::BTreeMap;

pub struct Face {
    pub key: String,
    pub ranges: Option<FaceRanges>,
}

fn covers(face: &FaceRanges, text: &[u16]) -> bool {
    char::decode_utf16(text.iter().copied()).any(|unit| {
        let point = unit
            .map(u32::from)
            .unwrap_or_else(|e| u32::from(e.unpaired_surrogate()));
        face.unicode
            .iter()
            .any(|&(lo, hi)| (lo..=hi).contains(&point))
    })
}

/// CSS Font Loading §3.1. A family that exists but has no range
/// covering the sample is distinct from an absent family.
pub fn select(
    faces: &[Face],
    families: &[String],
    width: f64,
    weight: f64,
    style: RequestedStyle,
    text: &[u16],
) -> Option<Vec<usize>> {
    let mut groups = BTreeMap::<&str, Vec<(usize, &FaceRanges)>>::new();
    for (index, face) in faces.iter().enumerate() {
        if let Some(ranges) = &face.ranges {
            groups.entry(&face.key).or_default().push((index, ranges));
        }
    }
    let mut selected = None;
    for name in families {
        let Some(group) = groups.get(name.as_str()) else {
            continue;
        };
        let indexes = selected.get_or_insert_with(Vec::new);
        let ranges = group.iter().map(|(_, range)| *range).collect::<Vec<_>>();
        for i in common::matched(&ranges, width, style, weight) {
            let (index, range) = group[i];
            if covers(range, text) {
                indexes.push(index);
            }
        }
    }
    selected
}

#[cfg(test)]
mod tests {
    use super::super::family::family_key;
    use super::*;
    fn face(family: &str, weight: &str, range: &str) -> Face {
        Face {
            key: family_key(family),
            ranges: Some(FaceRanges::parse(Some(weight), None, None, Some(range)).expect("face")),
        }
    }

    #[test]
    fn order_and_coverage_follow_live_groups() {
        let faces = [
            face("ΟΣİ", "normal", "U+41"),
            face("A", "400", "U+0-10ffff"),
            face("A", "300 600", "U+42"),
            face("A", "bold", "U+43"),
        ];
        let find = |families: &[&str], text: &[u16]| {
            select(
                &faces,
                &families.iter().map(|f| family_key(f)).collect::<Vec<_>>(),
                100.,
                400.,
                RequestedStyle::Normal,
                text,
            )
        };
        assert_eq!(
            find(&["missing", "οσi\u{307}", "A"], &[66]),
            Some(vec![1, 2])
        );
        assert_eq!(find(&["A", "οσi\u{307}", "A"], &[65]), Some(vec![1, 0, 1]));
        assert_eq!(find(&["A"], &[]), Some(vec![]));
        assert_eq!(find(&["οςi\u{307}", "Ａ"], &[65]), Some(vec![0]));
    }

    #[test]
    fn utf16_pairs_and_lone_surrogates() {
        let f = face("A", "400", "U+D800-DFFF").ranges.expect("ranges");
        assert!(!covers(&f, &[0xd83d, 0xde00]));
        assert!(covers(&f, &[0xd83d, 65]));
        assert!(covers(&f, &[0xde00]));
        let f = face("A", "400", "U+1f600").ranges.expect("ranges");
        assert!(covers(&f, &[65, 0xd83d, 0xde00]));
    }
}
