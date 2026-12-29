//! Parsed units and lazy node iterators stay in jsdom. Each match owns its
//! cursor, including nested :has() and reentrant selector callbacks.
use super::*;

/// The pseudo-element that a subject has to begin with, by subject.
pub const SUBJECTS: [&str; 4] = ["", "", "slotted", "part"];

/// Whether an unnamed token of a selector is `:popover-open`. The units are
/// its kind, U+0000 and its value.
#[unsafe(no_mangle)]
pub extern "C" fn dui_popover_condition() -> bool {
    utf16::read(|units| {
        units
            .iter()
            .copied()
            .eq("pseudo-class\0popover-open".encode_utf16())
    })
}

/// The next check of a selector whose subject is a pseudo-element. Zero
/// starts. The checks of the element behind it come first, and the DOM engine
/// matches what is left of the selector without the popover conditions last.
#[unsafe(no_mangle)]
pub extern "C" fn dui_popover_subject(subject: u32, check: u32, passes: bool) -> u32 {
    let plan: &[u32] = match subject {
        SUBJECT_PSEUDO => &[CHECK_ORIGIN, CHECK_CLASSES, CHECK_CHAIN],
        SUBJECT_SLOTTED => &[
            CHECK_NAME,
            CHECK_COMPOUND,
            CHECK_CLASSES,
            CHECK_ORIGIN,
            CHECK_CHAIN,
        ],
        SUBJECT_PART => &[CHECK_NAME, CHECK_CLASSES, CHECK_HOSTS, CHECK_CHAIN],
        _ => return UNMATCHED,
    };
    if check == 0 {
        return plan[0];
    }
    match plan.iter().position(|known| *known == check) {
        Some(at) if passes => plan.get(at + 1).copied().unwrap_or(MATCHED),
        _ => UNMATCHED,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_popover_pseudo() -> u32 {
    utf16::read(|units| match String::from_utf16_lossy(units).as_str() {
        "is" | "where" => ANY_OF,
        "not" => NEGATE,
        "has" => HAS,
        "host" => HOST,
        "host-context" => HOST_CONTEXT,
        "nth-child" => NTH,
        "nth-last-child" => NTH_LAST,
        _ => NONE,
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_popover_position(
    a: f64,
    b: f64,
    position: i32,
    count: i32,
    reverse: bool,
) -> bool {
    if !(0..count).contains(&position) {
        return false;
    }
    let index = if reverse {
        count - position
    } else {
        position + 1
    };
    dui_popover_nth(a, b, f64::from(index))
}

/// Ordinary selectors already matched the subject. Relative selectors
/// begin with the anchor's first combinator and consume every unit.
#[unsafe(no_mangle)]
pub extern "C" fn dui_popover_unit(count: i32, depth: i32, relative: bool) -> i32 {
    if relative { depth } else { count - 2 - depth }
}

/// A negative depth exhausts the search. A depth past the last unit
/// accepts the chain. A failed candidate resumes the same lazy iterator.
#[unsafe(no_mangle)]
pub extern "C" fn dui_popover_follow(depth: i32, available: bool, matched: bool) -> i32 {
    if !available {
        depth - 1
    } else if matched {
        depth + 1
    } else {
        depth
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_unnamed_pseudo_class_is_a_popover_condition() {
        for (token, condition) in [
            ("pseudo-class\0popover-open", true),
            ("pseudo-class\0popover-openx", false),
            ("pseudo-class\0Popover-open", false),
            ("pseudo-element\0popover-open", false),
            ("pseudo-class", false),
            ("", false),
        ] {
            utf16::write(token);
            assert_eq!(dui_popover_condition(), condition, "{token:?}");
        }
        let longest = "pseudo-class\0popover-open".len();
        assert!(longest <= TOKEN_UNITS as usize);
    }

    #[test]
    fn a_subject_matches_only_after_all_its_checks() {
        for (subject, count) in [(SUBJECT_PSEUDO, 3), (SUBJECT_SLOTTED, 5), (SUBJECT_PART, 4)] {
            let mut check = dui_popover_subject(subject, 0, true);
            for _ in 0..count {
                assert_eq!(dui_popover_subject(subject, check, false), UNMATCHED);
                check = dui_popover_subject(subject, check, true);
            }
            assert_eq!(check, MATCHED);
            assert_eq!(dui_popover_subject(subject, check, true), UNMATCHED);
            let named = dui_popover_subject(subject, 0, true) == CHECK_NAME;
            assert_eq!(named, !SUBJECTS[subject as usize].is_empty());
        }
        assert_eq!(dui_popover_subject(0, 0, true), UNMATCHED);
    }
    #[test]
    fn ordinary_and_relative_backtracking() {
        for (relative, count, units) in [(false, 4, [2, 1, 0]), (true, 3, [0, 1, 2])] {
            let mut depth = 0;
            for (available, matched, index) in [
                (true, true, 0),
                (true, true, 1),
                (false, false, 2),
                (true, false, 1),
                (true, true, 1),
                (true, true, 2),
            ] {
                assert_eq!(dui_popover_unit(count, depth, relative), units[index]);
                depth = dui_popover_follow(depth, available, matched);
            }
            assert_eq!(depth, 3);
            assert!(!(0..count).contains(&dui_popover_unit(count, depth, relative)));
        }
        assert_eq!(dui_popover_follow(0, false, false), -1);
    }
    #[test]
    fn filtered_positions_and_nested_pseudos() {
        for (name, kind) in [
            ("is", ANY_OF),
            ("where", ANY_OF),
            ("not", NEGATE),
            ("has", HAS),
            ("host", HOST),
            ("host-context", HOST_CONTEXT),
            ("nth-child", NTH),
            ("nth-last-child", NTH_LAST),
            ("unknown", NONE),
        ] {
            utf16::write(name);
            assert_eq!(dui_popover_pseudo(), kind);
        }
        assert!(!dui_popover_position(1., 0., -1, 3, true));
        assert!(dui_popover_position(0., 1., 2, 3, true));
        assert!(!dui_popover_position(0., 1., 2, 3, false));
        assert!(dui_popover_position(-2., 3., 0, 3, false));
    }
}
