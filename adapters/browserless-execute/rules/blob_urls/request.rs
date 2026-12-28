//! Fetch §5.4 and Web IDL dictionary conversion. A host's Request
//! constructor may ask for fields in declaration order, so generate the
//! observable order and finish one field before the next getter runs.
//! https://webidl.spec.whatwg.org/#es-dictionary
//! https://fetch.spec.whatwg.org/#requestinit

use super::{
    BODY_VALUE, FLAG_VALUE, HEADER_LIST, OBJECT_VALUE, REFERRER_VALUE, SIGNAL_VALUE, TEXT_VALUE,
};

pub const FIELDS: [(&str, u32); 15] = [
    ("body", BODY_VALUE),
    ("cache", TEXT_VALUE),
    ("credentials", TEXT_VALUE),
    ("duplex", TEXT_VALUE),
    ("headers", HEADER_LIST),
    ("integrity", TEXT_VALUE),
    ("keepalive", FLAG_VALUE),
    ("method", TEXT_VALUE),
    ("mode", TEXT_VALUE),
    ("priority", TEXT_VALUE),
    ("redirect", TEXT_VALUE),
    ("referrer", REFERRER_VALUE),
    ("referrerPolicy", TEXT_VALUE),
    ("signal", SIGNAL_VALUE),
    ("window", OBJECT_VALUE),
];

pub fn valid(index: usize, value: &[u16]) -> bool {
    let Some(&(name, TEXT_VALUE)) = FIELDS.get(index) else {
        return false;
    };
    let choices: &[&str] = match name {
        "cache" => &[
            "default",
            "no-store",
            "reload",
            "no-cache",
            "force-cache",
            "only-if-cached",
        ],
        "credentials" => &["omit", "same-origin", "include"],
        "duplex" => &["half"],
        "mode" => &["navigate", "same-origin", "no-cors", "cors"],
        "priority" => &["high", "low", "auto"],
        "redirect" => &["follow", "error", "manual"],
        "referrerPolicy" => &[
            "",
            "no-referrer",
            "no-referrer-when-downgrade",
            "same-origin",
            "origin",
            "strict-origin",
            "origin-when-cross-origin",
            "strict-origin-when-cross-origin",
            "unsafe-url",
        ],
        "method" => return value.iter().all(|&unit| u8::try_from(unit).is_ok()),
        "integrity" => return true,
        _ => return false,
    };
    choices
        .iter()
        .any(|item| value.iter().copied().eq(item.encode_utf16()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dictionary_visits_only_fetch_members_in_order() {
        assert!(FIELDS.windows(2).all(|v| v[0].0 < v[1].0));
        assert!(!FIELDS.iter().any(|(name, _)| *name == "dispatcher"));
        assert_eq!(FIELDS.first(), Some(&("body", BODY_VALUE)));
        assert_eq!(FIELDS.last(), Some(&("window", OBJECT_VALUE)));
    }

    #[test]
    fn enums_and_method_bytes_fail_before_reading_later_fields() {
        for (name, pass, fail) in [
            ("method", "A\u{ff}", "A\u{100}"),
            ("priority", "auto", "Auto"),
            ("cache", "only-if-cached", "only-if-cached "),
            ("credentials", "include", "anonymous"),
            ("redirect", "follow", "manual "),
            ("duplex", "half", "full"),
            ("mode", "same-origin", "SAME-ORIGIN"),
            ("referrerPolicy", "", "never"),
        ] {
            let index = FIELDS.iter().position(|(k, _)| *k == name).expect("member");
            assert!(valid(index, &pass.encode_utf16().collect::<Vec<_>>()));
            assert!(!valid(index, &fail.encode_utf16().collect::<Vec<_>>()));
        }
        assert!(!valid(usize::MAX, &[]));
        assert!(!valid(0, &[]));
    }
}
