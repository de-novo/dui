//! Deterministic navigator facts shared by every realm of an execution job.
//! https://html.spec.whatwg.org/multipage/system-state.html#navigatorid
use std::collections::BTreeMap;

// A trustworthy URL does not prove the opener, embedder or permissions
// policies required for cross-origin isolation. Jobs supply no such policy.
pub const CROSS_ORIGIN_ISOLATED: bool = false;
pub const UNEXPOSED_GLOBALS: &[&str] = if CROSS_ORIGIN_ISOLATED {
    &[]
} else {
    &["SharedArrayBuffer"]
};

/// Generate identity strings once. No part of this profile is obtained from
/// the host computer, Node version or an installed browser.
pub fn identity() -> BTreeMap<&'static str, String> {
    let version = "5.0 (dui) AppleWebKit/537.36 (KHTML, like Gecko)";
    BTreeMap::from([
        ("appCodeName", "Mozilla".into()),
        ("appName", "Netscape".into()),
        ("appVersion", version.into()),
        ("platform", String::new()),
        ("product", "Gecko".into()),
        ("userAgent", format!("Mozilla/{version}")),
    ])
}

/// Select the default (0) or the supplied (1) string. The binding retains
/// the actual JS string, including any unpaired UTF-16 code units.
pub fn language_source(units: usize) -> u32 {
    u32::from(units != 0)
}

/// This is the observable navigator flag. It never grants network access.
pub fn online(supplied: bool, value: bool) -> bool {
    !supplied || value
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_keeps_version_fields_consistent_without_isolation_evidence() {
        let facts = identity();
        assert_eq!(facts.len(), 6);
        assert_eq!(
            facts["userAgent"],
            format!("Mozilla/{}", facts["appVersion"])
        );
        assert_eq!(facts["platform"], "");
        assert_eq!(UNEXPOSED_GLOBALS, ["SharedArrayBuffer"]);
    }

    #[test]
    fn preserve_nonempty_language_and_an_explicit_offline_setting() {
        assert_eq!(language_source(0), 0);
        for units in [1, 5, usize::MAX] {
            assert_eq!(language_source(units), 1);
        }
        for present in [false, true] {
            assert!(online(present, true));
            assert_eq!(online(present, false), !present);
        }
    }
}
