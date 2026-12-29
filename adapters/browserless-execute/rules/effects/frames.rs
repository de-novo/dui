//! Web Animations property indices and missing offsets. A plan carries
//! indices into the values held by the caller, never application objects.
use super::{same, write};

pub(super) fn property(name: &[u16], out: &mut Vec<u16>) -> bool {
    if ["offset", "easing", "composite"]
        .iter()
        .any(|key| same(name, key))
    {
        return false;
    }
    let hyphen = u16::from(b'-');
    if name.starts_with(&[hyphen, hyphen]) {
        out.extend_from_slice(name);
    } else if same(name, "cssFloat") {
        write(out, "float");
    } else if same(name, "cssOffset") {
        write(out, "offset");
    } else if name.contains(&hyphen) {
        return false;
    } else {
        for &unit in name {
            if (65..=90).contains(&unit) {
                out.push(hyphen);
                out.push(unit + 32);
            } else {
                out.push(unit);
            }
        }
    }
    true
}

/// Return each value in offset order, keeping property order at a shared
/// offset. A one-value property belongs to the end of the effect.
pub(super) fn indexed(lengths: &[f64]) -> Option<Vec<f64>> {
    let total = lengths.iter().try_fold(0usize, |total, &length| {
        total.checked_add(super::index(length)?)
    })?;
    let mut entries = Vec::new();
    entries.try_reserve_exact(total).ok()?;
    for (column, &length) in lengths.iter().enumerate() {
        let count = length as usize;
        for row in 0..count {
            let offset = if count == 1 {
                1.
            } else {
                row as f64 / (length - 1.)
            };
            entries.push((offset, column, row));
        }
    }
    entries.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let mut plan = Vec::new();
    plan.try_reserve_exact(total.checked_mul(3)?).ok()?;
    for (offset, column, row) in entries {
        plan.extend([offset, column as f64, row as f64]);
    }
    Some(plan)
}

/// NaN denotes an omitted offset. Explicit values have already passed
/// validation in getter order, including rejection of an explicit NaN.
pub(super) fn spread(offsets: &mut [f64]) {
    let count = offsets.len();
    let Some(last) = offsets.last_mut() else {
        return;
    };
    if last.is_nan() {
        *last = 1.;
    }
    if count > 1 && offsets[0].is_nan() {
        offsets[0] = 0.;
    }
    let mut from = 0;
    for to in 1..count {
        if !offsets[to].is_nan() {
            let start = offsets[from];
            let delta = offsets[to] - start;
            for (gap, value) in offsets[from + 1..to].iter_mut().enumerate() {
                *value = start + delta * (gap + 1) as f64 / (to - from) as f64;
            }
            from = to;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_offsets_keep_explicit_endpoints() {
        let gap = f64::NAN;
        for (mut offsets, want) in [
            (vec![], vec![]),
            (vec![gap], vec![1.]),
            (vec![gap; 4], vec![0., 1. / 3., 2. / 3., 1.]),
            (vec![gap, 0.8, gap], vec![0., 0.8, 1.]),
            (vec![0.25, gap, 0.75, gap], vec![0.25, 0.50, 0.75, 1.]),
        ] {
            spread(&mut offsets);
            assert_eq!(offsets, want);
        }
    }

    #[test]
    fn indexed_values_merge_only_equal_offsets_in_property_order() {
        let plan = indexed(&[3., 2., 0., 1.]).expect("plan");
        assert_eq!(
            plan,
            [
                0., 0., 0., 0., 1., 0., 0.5, 0., 1., 1., 0., 2., 1., 1., 1., 1., 3., 0.
            ]
        );
        for bad in [f64::NAN, f64::INFINITY, -1., 1.5] {
            assert!(indexed(&[bad]).is_none());
        }
    }

    #[test]
    fn preserve_custom_names_and_unpaired_code_units() {
        let key = |name: &[u16]| {
            let mut out = Vec::new();
            property(name, &mut out).then_some(out)
        };
        let units = |s: &str| s.encode_utf16().collect::<Vec<_>>();
        for (name, want) in [
            ("backgroundColor", "background-color"),
            ("--Case", "--Case"),
            ("cssOffset", "offset"),
            ("cssFloat", "float"),
        ] {
            assert_eq!(key(&units(name)), Some(units(want)));
        }
        assert_eq!(key(&[0xd800, 65]), Some(vec![0xd800, 45, 97]));
        for skipped in ["composite", "easing", "offset", "not-idl"] {
            assert_eq!(key(&units(skipped)), None);
        }
    }
}
