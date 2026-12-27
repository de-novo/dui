//! Own HTML attribute reflection. Resolve the IDL union before mutating the
//! element. Only the host can invoke a page's string conversion hooks.
//! https://html.spec.whatwg.org/multipage/interaction.html#dom-hidden
//! https://webidl.spec.whatwg.org/#es-union

use super::protocol::protocol;

pub const KEYWORD: &str = "until-found";

protocol! {
    READ_HIDDEN = 0, WRITE_HIDDEN = 1, READ_BOOLEAN = 2, WRITE_BOOLEAN = 3,
    NULLISH = 0, SCALAR = 1, TEXT = 2, OTHER = 3, ZERO_BIGINT = 4,
    ABSENT = 0, PRESENT = 1, UNTIL_FOUND = 2, TO_STRING = 3, INVALID = 4,
}

fn present(value: bool) -> u32 {
    if value { PRESENT } else { ABSENT }
}

// A string longer than the transfer buffer cannot be empty or match the
// keyword. Never accept a truncated prefix as the whole attribute.
pub fn step(operation: u32, kind: u32, number: f64, text: Option<&[u8]>) -> u32 {
    match (operation, kind) {
        (READ_HIDDEN | READ_BOOLEAN | WRITE_HIDDEN | WRITE_BOOLEAN, NULLISH) => ABSENT,
        (READ_BOOLEAN, TEXT) => PRESENT,
        (WRITE_BOOLEAN | WRITE_HIDDEN, SCALAR) => present(number != 0. && !number.is_nan()),
        (WRITE_BOOLEAN, TEXT) => present(text != Some(b"")),
        (WRITE_BOOLEAN, OTHER) => PRESENT,
        (WRITE_BOOLEAN, ZERO_BIGINT) => ABSENT,
        (WRITE_HIDDEN, OTHER | ZERO_BIGINT) => TO_STRING,
        (READ_HIDDEN | WRITE_HIDDEN, TEXT) => {
            if text.is_some_and(|s| s.eq_ignore_ascii_case(KEYWORD.as_bytes())) {
                UNTIL_FOUND
            } else {
                present(operation == READ_HIDDEN || text != Some(b""))
            }
        }
        _ => INVALID,
    }
}

// Mounted documents must retain each flag independently. An inert subtree
// and a hidden subtree cannot stand in for each other. Distinguish explicit
// ARIA false from the absence of a true/false token.
pub fn mounted_flags(hidden: u32, inert: bool, aria: Option<&[u8]>) -> u32 {
    let accessibility = match aria {
        Some(s) if s.eq_ignore_ascii_case(b"true") => 1,
        Some(s) if s.eq_ignore_ascii_case(b"false") => 2,
        _ => 0,
    };
    hidden | (u32::from(inert) << 2) | (accessibility << 3)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_mounted_flag_masks_a_change_in_another() {
        let mut seen = std::collections::BTreeSet::new();
        for hidden in [ABSENT, PRESENT, UNTIL_FOUND] {
            for inert in [false, true] {
                for aria in [None, Some(b"TRUE".as_slice()), Some(b"false".as_slice())] {
                    assert!(seen.insert(mounted_flags(hidden, inert, aria)));
                }
            }
        }
        assert_eq!(seen.len(), 18);
        assert_eq!(
            mounted_flags(PRESENT, true, Some(b"TrUe")),
            mounted_flags(PRESENT, true, Some(b"true"))
        );
        assert_eq!(
            mounted_flags(PRESENT, true, Some(b"true!")),
            mounted_flags(PRESENT, true, None)
        );
    }

    #[test]
    fn absence_is_distinct_from_a_present_empty_attribute() {
        for read in [READ_HIDDEN, READ_BOOLEAN] {
            assert_eq!(step(read, NULLISH, 0., None), ABSENT);
            assert_eq!(step(read, TEXT, 0., Some(b"")), PRESENT);
        }
        assert_eq!(step(WRITE_HIDDEN, TEXT, 0., Some(b"")), ABSENT);
        assert_eq!(step(WRITE_HIDDEN, NULLISH, 0., None), ABSENT);
        assert_eq!(step(WRITE_HIDDEN, OTHER, 0., None), TO_STRING);
        assert_eq!(step(READ_BOOLEAN, TEXT, 0., Some(b"false")), PRESENT);
        assert_eq!(step(READ_HIDDEN, SCALAR, 0., None), INVALID);
        assert_eq!(step(u32::MAX, NULLISH, 0., None), INVALID);
    }

    #[test]
    fn boolean_conversion_never_requests_string_hooks() {
        for kind in [NULLISH, ZERO_BIGINT] {
            assert_eq!(step(WRITE_BOOLEAN, kind, 0., None), ABSENT);
        }
        assert_eq!(step(WRITE_HIDDEN, ZERO_BIGINT, 0., None), TO_STRING);
        assert_eq!(step(WRITE_BOOLEAN, OTHER, 0., None), PRESENT);
        assert_eq!(step(WRITE_BOOLEAN, TEXT, 0., Some(b"")), ABSENT);
        assert_eq!(step(WRITE_BOOLEAN, TEXT, 0., Some(b"false")), PRESENT);
        assert_eq!(step(WRITE_BOOLEAN, TEXT, 0., None), PRESENT);
    }

    #[test]
    fn keyword_matching_preserves_the_boundary_of_the_whole_value() {
        for op in [READ_HIDDEN, WRITE_HIDDEN] {
            for text in ["until-found", "Until-Found", "UNTIL-FOUND", "uNtIl-FoUnD"] {
                assert_eq!(step(op, TEXT, 0., Some(text.as_bytes())), UNTIL_FOUND);
            }
            for text in [
                "until-found ",
                "\tuntil-found",
                "untıl-found",
                "until-found\0",
                "0",
            ] {
                assert_eq!(step(op, TEXT, 0., Some(text.as_bytes())), PRESENT);
            }
            assert_eq!(step(op, TEXT, 0., None), PRESENT);
        }
    }

    #[test]
    fn unrestricted_doubles_clear_only_nan_and_signed_zero() {
        for x in [-0., 0., f64::NAN] {
            assert_eq!(step(WRITE_HIDDEN, SCALAR, x, None), ABSENT);
        }
        for x in [-1., 1., f64::from_bits(1), f64::INFINITY, f64::NEG_INFINITY] {
            assert_eq!(step(WRITE_HIDDEN, SCALAR, x, None), PRESENT);
        }
        assert_eq!(step(WRITE_BOOLEAN, SCALAR, 0., None), ABSENT);
        assert_eq!(step(WRITE_BOOLEAN, SCALAR, 1., None), PRESENT);
    }
}
