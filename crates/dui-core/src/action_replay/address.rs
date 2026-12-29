//! A scoped address is an exact sequence of one-based element indices in
//! each tree followed by the live instance number at this location. It is
//! never a CSS selector. Plain document IDs have their original meaning.

use super::label;

fn ordinal(token: &str) -> bool {
    !token.starts_with('0')
        && token.bytes().all(|b| b.is_ascii_digit())
        && token.parse::<u16>().is_ok_and(|n| n > 0)
}

pub(crate) fn valid_target(id: &str, scoped: bool) -> bool {
    if !label(id) {
        return false;
    }
    if !scoped {
        return true;
    }
    let Some((path, instance)) = id.strip_prefix('@').and_then(|s| s.split_once('~')) else {
        return false;
    };
    if !ordinal(instance) {
        return false;
    }
    let mut element = false;
    for (depth, part) in path.split('.').enumerate() {
        if depth >= 48 {
            return false;
        }
        if element && matches!(part, "s" | "f") {
            element = false;
        } else if ordinal(part) {
            element = true;
        } else {
            return false;
        }
    }
    element
}

#[cfg(test)]
mod tests {
    use super::valid_target;
    #[test]
    fn a_scoped_target_is_bounded_and_never_treated_as_a_selector() {
        for target in ["@1.2.1~1", "@1.2.3.s.1~2", "@1.2.f.1.2.s.3~4"] {
            assert!(valid_target(target, true));
        }
        for target in [
            "#foo",
            "@1.s~1",
            "@s.2~1",
            "@1.f.s.1~1",
            "@0~1",
            "@01~1",
            "@1~0",
            "@1~01",
            "@1~-1",
            "@1~65536",
        ] {
            assert!(valid_target(target, false));
            assert!(!valid_target(target, true));
        }
        assert!(!valid_target(&format!("@{}1~1", "1.".repeat(48)), true));
    }
}
