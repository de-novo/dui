//! The marks of the views as plain geometry at the places the pictures of the host show.
use super::writing::*;
use super::*;

/// The marks of a player, as they are and as the line around them.
const PLAYER: [(&str, &str); 6] = [
    ("previous", "M20 17.2H24V46.8H20ZM44 17V47L20.4 32Z"),
    ("rewind", "M32 18.6V45.4L10.6 32ZM52 18.6V45.4L30.6 32Z"),
    ("play", "M16 13.8V50.2L48.1 32Z"),
    ("pause", "M16 16H28V48H16ZM36 16H48V48H36Z"),
    ("forward", "M12 18.6V45.4L33.4 32ZM32 18.6V45.4L53.4 32Z"),
    ("next", "M40 17.2H44V46.8H40ZM20 17L43.6 32L20 47Z"),
];
/// Each with the side of its box.
const MARKS: [(&str, u32, &str); 9] = [
    // The turned corner of a badge: a line across it, and what lies behind.
    ("badgeEdge", 16, "M16 2V4.2L4.2 16H2Z"),
    ("badgeCorner", 16, "M16 4.2V16H4.2Z"),
    // The mark of a checked box is a hole.
    (
        "checkedBox",
        18,
        "M2 0H16A2 2 0 0 1 18 2V16A2 2 0 0 1 16 18H2A2 2 0 0 1 0 16V2A2 2 0 0 1 2 0ZM16 5L14.6 3.6L7 11.2L3.4 7.6L2 9L7 14Z",
    ),
    // Bars with straight ends, two units wide.
    (
        "chevronLeft",
        24,
        "M15.4 7.4L14 6L8 12L14 18L15.4 16.6L10.8 12Z",
    ),
    (
        "chevronRight",
        24,
        "M8.6 7.4L10 6L16 12L10 18L8.6 16.6L13.2 12Z",
    ),
    (
        "clear",
        24,
        "M19 6.4L17.6 5L12 10.6L6.4 5L5 6.4L10.6 12L5 17.6L6.4 19L12 13.4L17.6 19L19 17.6L13.4 12Z",
    ),
    (
        "search",
        24,
        "M9.5 3A6.5 6.5 0 1 1 9.5 16A6.5 6.5 0 1 1 9.5 3ZM9.5 5A4.5 4.5 0 1 0 9.5 14A4.5 4.5 0 1 0 9.5 5ZM14.7 14H15.5L20.5 19L19 20.5L14 15.5V14.7L13 13.7L13.7 13Z",
    ),
    // The left half of a star. The view draws it under every filled star, a little lower.
    (
        "starHalf",
        48,
        "M24 4.9V35.4L11.6 42.9L14.9 28.8L4 19.4L18.4 18.1Z",
    ),
    (
        "keyboard",
        24,
        "M4 5H20A2 2 0 0 1 22 7V17A2 2 0 0 1 20 19H4A2 2 0 0 1 2 17V7A2 2 0 0 1 4 5ZM5 8V10H7V8ZM8 8V10H10V8ZM11 8V10H13V8ZM14 8V10H16V8ZM17 8V10H19V8ZM5 11V13H7V11ZM8 11V13H10V11ZM11 11V13H13V11ZM14 11V13H16V11ZM17 11V13H19V11ZM8 15V17H16V15Z",
    ),
];
fn drawn(size: u32, path: &str) -> Js {
    js!({ viewBox: format!("0 0 {size} {size}"), d: path, source: "drawn" })
}
pub(super) fn all() -> Js {
    let out = fresh();
    for (name, path) in PLAYER {
        put(out, name, drawn(64, path));
        let edge = js!({ ..drawn(64, path), stroke: 6.6 });
        put(out, &format!("{name}Edge"), edge)
    }
    for (name, size, path) in MARKS {
        put(out, name, drawn(size, path))
    }
    out
}
