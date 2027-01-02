//! What a model says of a page that may show less or too much, because a size or a place in it
//! is not proven. Both viewers say it with the picture.

use serde_json::Value;

/// How a viewer says it in English. The reason tells it apart from other notices.
pub const MAY_BE_INCOMPLETE: &str = "Page may be incomplete";
/// The code of the note in a model.
pub(super) const UNPROVEN_SIZE: &str = "unproven-size";

/// The reasons for the page of `screen`, from the diagnostics of its model. A model of many
/// screens places each note at its screen and puts the name of that in front.
pub fn unproven_sizes<'m>(metadata: &'m Value, screen: &str) -> Vec<&'m str> {
    let notes = metadata["diagnostics"].as_array().into_iter().flatten();
    let notes = notes.filter(|note| note["code"] == UNPROVEN_SIZE);
    let reason = |note: &'m Value| {
        let message = note["message"].as_str()?;
        if note["location"].is_null() {
            return Some(message);
        }
        message.strip_prefix(screen)?.strip_prefix(": ")
    };
    notes.filter_map(reason).collect()
}

#[cfg(test)]
mod tests {
    use super::unproven_sizes;
    use serde_json::json;

    #[test]
    fn a_note_counts_for_its_own_screen_only() {
        let one = json!({"diagnostics": [
            {"code": "page-errors", "message": "late"},
            {"code": "unproven-size", "message": "how wide?"},
        ]});
        assert_eq!(unproven_sizes(&one, "route:/a"), ["how wide?"]);
        let place = json!({"file": "a.tsx", "line": 1, "column": 1, "start": 0, "end": 1});
        let many = json!({"diagnostics": [
            {"code": "unproven-size", "message": "route:/a: how wide?", "location": place},
            {"code": "unproven-size", "message": "route:/a/b: is it seen?", "location": place},
        ]});
        assert_eq!(unproven_sizes(&many, "route:/a"), ["how wide?"]);
        assert_eq!(unproven_sizes(&many, "route:/a/b"), ["is it seen?"]);
        assert!(unproven_sizes(&many, "route:/").is_empty());
        assert!(unproven_sizes(&json!({}), "route:/a").is_empty());
    }
}
