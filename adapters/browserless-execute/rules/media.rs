//! HTML media range snapshots and Web IDL unsigned long indices.
//! https://html.spec.whatwg.org/multipage/media.html#time-ranges
//! https://webidl.spec.whatwg.org/#abstract-opdef-converttoint

/// The host has no decoder. Initial values alone do not prove an empty
/// timeline when a resource or a media provider could supply data.
#[unsafe(no_mangle)]
pub extern "C" fn dui_media_empty(
    src: bool,
    source_child: bool,
    provider: bool,
    current_src: bool,
    network_state: u32,
    ready_state: u32,
    duration: f64,
    paused: bool,
) -> bool {
    !src && !source_child
        && !provider
        && !current_src
        && network_state == 0 // NETWORK_EMPTY
        && ready_state == 0 // HAVE_NOTHING
        && duration.is_nan()
        && paused
}

/// ToNumber, including any user code, has already run in the method's Window.
fn unsigned_long(value: f64) -> u32 {
    if !value.is_finite() {
        return 0;
    }
    value.trunc().rem_euclid(4_294_967_296.) as u32
}

/// A snapshot holds normalized [start, end] pairs in seconds. Single instants
/// are valid. Neither endpoint can be inferred from a neighboring interval.
pub fn endpoint(snapshot: &[f64], index: f64, end: bool) -> Option<f64> {
    let (ranges, remainder) = snapshot.as_chunks::<2>();
    if !remainder.is_empty() {
        return None;
    }
    let range = ranges.get(unsigned_long(index) as usize)?;
    Some(range[usize::from(end)])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_resource_free_initial_state_proves_empty_ranges() {
        let unknown = f64::NAN;
        for flags in 0..16 {
            assert_eq!(
                dui_media_empty(
                    flags & 1 != 0,
                    flags & 2 != 0,
                    flags & 4 != 0,
                    flags & 8 != 0,
                    0,
                    0,
                    unknown,
                    true,
                ),
                flags == 0
            );
        }
        let empty = |network, ready, duration, paused| {
            dui_media_empty(false, false, false, false, network, ready, duration, paused)
        };
        assert!(!empty(1, 0, unknown, true));
        assert!(!empty(0, 1, unknown, true));
        assert!(!empty(0, 0, unknown, false));
        assert!(!empty(0, 0, 0., true));
        assert!(!empty(0, 0, f64::INFINITY, true));
    }

    #[test]
    fn supplied_intervals_use_the_converted_index_for_both_endpoints() {
        let snapshot = [-2., -0.25, 1.5, 3.75, 7., 7.];
        for (inputs, first, last) in [
            (
                &[
                    0.,
                    -0.,
                    -0.9,
                    f64::NAN,
                    f64::INFINITY,
                    f64::NEG_INFINITY,
                    f64::MAX,
                ][..],
                -2.,
                -0.25,
            ),
            (&[1., 1.9, 4_294_967_297.5, -4_294_967_295.5], 1.5, 3.75),
            (&[2., 4_294_967_298., -4_294_967_294.], 7., 7.),
        ] {
            for &index in inputs {
                assert_eq!(endpoint(&snapshot, index, false), Some(first));
                assert_eq!(endpoint(&snapshot, index, true), Some(last));
            }
        }
        assert_eq!(unsigned_long(-1.9), u32::MAX);
        assert_eq!(unsigned_long(4_294_967_295.), u32::MAX);
    }

    #[test]
    fn invalid_indices_and_incomplete_pairs_do_not_yield_times() {
        for end in [false, true] {
            for index in [-1., 1., 4_294_967_295., 4_294_967_297.] {
                assert_eq!(endpoint(&[0., 1.], index, end), None);
            }
            assert_eq!(endpoint(&[], 0., end), None);
            assert_eq!(endpoint(&[0., 1., 2.], 0., end), None);
        }
    }
}
