//! Kind names are part of the agent protocol. A clear operation must
//! refer to an existing handle of the right kind and realm.
use super::super::utf16;

pub const KINDS: &[(&str, &str)] = &[
    ("TIMER", "timer"),
    ("FRAME", "animation-frame"),
    ("IDLE", "idle"),
    ("IDLE_TIMEOUT", "idle-timeout"),
    ("MESSAGE", "message"),
    ("SCHEDULER", "scheduler"),
    ("SCHEDULER_DELAY", "scheduler-delay"),
    ("ANIMATION", "script-animation"),
    ("DELIVERY", "delivery"),
];

pub const DEFAULT_PRIORITY: i32 = 2;
pub const PRIORITIES: &[(&str, u32)] = &[
    ("BACKGROUND", 0),
    ("USER_VISIBLE", DEFAULT_PRIORITY as u32),
    ("USER_BLOCKING", 4),
];
pub const FRAME_MS: u32 = 16;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Kind(usize);

impl Kind {
    pub(super) fn read() -> Self {
        utf16::read(|text| {
            let code = KINDS
                .iter()
                .position(|(_, kind)| text.iter().copied().eq(kind.encode_utf16()));
            Self(code.unwrap_or(KINDS.len()))
        })
    }

    pub(super) fn is(self, name: &str) -> bool {
        KINDS.get(self.0).is_some_and(|(_, kind)| *kind == name)
    }

    pub(super) fn matches(self, requested: Self) -> bool {
        self.0 < KINDS.len() && self == requested
    }
}
