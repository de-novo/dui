//! Missing accessors are evidence of writes, not evidence of support.
//! The host resolves the first descriptor on the live prototype chain.
use super::{ACCESS_INSTALL, ACCESS_KEEP, ACCESS_REPORT, ACCESS_WRAP};

#[unsafe(no_mangle)]
pub extern "C" fn dui_accessor_probe(
    found: bool,
    setter: bool,
    data: bool,
    configurable: bool,
) -> u32 {
    if !found {
        ACCESS_INSTALL
    } else if setter || data {
        ACCESS_KEEP
    } else if configurable {
        ACCESS_WRAP
    } else {
        ACCESS_REPORT
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_window_miss(catalogued: bool, present: bool) -> bool {
    catalogued && !present
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn data_and_setters_win_even_if_nonconfigurable() {
        assert_eq!(
            dui_accessor_probe(false, false, false, false),
            ACCESS_INSTALL
        );
        for configurable in [true, false] {
            assert_eq!(
                dui_accessor_probe(true, true, false, configurable),
                ACCESS_KEEP
            );
            assert_eq!(
                dui_accessor_probe(true, false, true, configurable),
                ACCESS_KEEP
            );
        }
        assert_eq!(dui_accessor_probe(true, false, false, true), ACCESS_WRAP);
        assert_eq!(dui_accessor_probe(true, false, false, false), ACCESS_REPORT);
    }
    #[test]
    fn named_properties_override_catalogued_misses() {
        assert!(dui_window_miss(true, false));
        assert!(!dui_window_miss(true, true));
        assert!(!dui_window_miss(false, false));
    }
}
