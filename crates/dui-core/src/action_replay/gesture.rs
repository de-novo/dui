//! Bounded replay of a synthetic gesture. Locations are measured CSS pixels.
//! These observations do not establish trusted user input or pixel parity.
use super::{ActionKind, ReplayStep, label};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum Gesture {
    Hover {},
    Leave {},
    Press {},
    Release {},
    Cancel {},
    Drag { to: String, moves: u8 },
    Touch {},
    Scroll { delta: i32 },
    Resize { width: u16, height: u16 },
}

impl Gesture {
    pub(super) fn valid(kind: ActionKind, gesture: Option<&Self>, target: &str) -> bool {
        if kind != ActionKind::Gesture {
            return gesture.is_none();
        }
        match gesture {
            Some(Self::Drag { to, moves }) => label(to) && to != target && (1..=8).contains(moves),
            Some(Self::Scroll { delta }) => *delta != 0 && delta.unsigned_abs() <= 4096,
            Some(Self::Resize { width, height }) => {
                (1..=8192).contains(width) && (1..=8192).contains(height)
            }
            Some(
                Self::Hover {}
                | Self::Leave {}
                | Self::Press {}
                | Self::Release {}
                | Self::Cancel {}
                | Self::Touch {},
            ) => true,
            None => false,
        }
    }

    pub(crate) fn describe(&self, id: &str) -> String {
        match self {
            Self::Hover {} => format!("hover {id}"),
            Self::Leave {} => format!("leave {id}"),
            Self::Press {} => format!("press {id}"),
            Self::Release {} => format!("release {id}"),
            Self::Cancel {} => format!("cancel {id}"),
            Self::Touch {} => format!("touch {id}"),
            Self::Drag { to, moves } => format!("drag {id} {to} {moves}"),
            Self::Scroll { delta } => format!("scroll {id} {delta}"),
            Self::Resize { width, height } => format!("resize {id} {width}x{height}"),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GestureEventKind {
    PointerOver,
    PointerEnter,
    PointerMove,
    PointerOut,
    PointerLeave,
    PointerDown,
    PointerUp,
    PointerCancel,
    GotPointerCapture,
    LostPointerCapture,
    MouseOver,
    MouseEnter,
    MouseMove,
    MouseOut,
    MouseLeave,
    MouseDown,
    MouseUp,
    Click,
    DragStart,
    Drag,
    DragEnter,
    DragOver,
    Drop,
    DragEnd,
    TouchStart,
    TouchEnd,
    Wheel,
    Resize,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GestureEvent {
    pub kind: GestureEventKind,
    pub target_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub point: Option<[i32; 2]>,
    pub prevented: bool,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GestureEvidence {
    pub trusted: bool,
    pub viewport: [u32; 2],
    pub final_viewport: [u32; 2],
    /// Vertical scroll offset at each end of a wheel command.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scroll: Option<[i32; 2]>,
    pub events: Vec<GestureEvent>,
}
impl GestureEvidence {
    pub(super) fn changed(&self) -> bool {
        self.viewport != self.final_viewport || self.scroll.is_some_and(|[a, b]| a != b)
    }

    pub(super) fn valid(&self, step: &ReplayStep) -> bool {
        use GestureEventKind as E;
        let Some(gesture) = &step.gesture else {
            return false;
        };
        if self.trusted
            || self.viewport.contains(&0)
            || self.final_viewport.contains(&0)
            || self.events.is_empty()
            || self.events.len() > 32
            || self.scroll.is_some() != matches!(gesture, Gesture::Scroll { .. })
            || self.events.iter().any(|e| {
                !label(&e.target_id)
                    || (e.point.is_none() != (e.kind == E::Resize))
                    || e.point.is_some_and(|[x, y]| {
                        x < 0
                            || y < 0
                            || x as u32 >= self.viewport[0]
                            || y as u32 >= self.viewport[1]
                    })
            })
        {
            return false;
        }
        if self.scroll.is_some_and(|[start, end]| start < 0 || end < 0) {
            return false;
        }
        let kinds: Vec<_> = self.events.iter().map(|e| e.kind).collect();
        if let Gesture::Resize { width, height } = gesture {
            return self.final_viewport == [u32::from(*width), u32::from(*height)]
                && kinds == [E::Resize]
                && self.events[0].target_id == step.target_id;
        }
        if self.viewport != self.final_viewport
            || self.events.iter().any(|e| {
                e.target_id != step.target_id
                    && !matches!(gesture, Gesture::Drag{to,..} if e.target_id == *to)
                    && !matches!(gesture, Gesture::Release { .. } | Gesture::Cancel { .. })
            })
        {
            return false;
        }
        match gesture {
            Gesture::Hover {} => matches!(
                &kinds[..],
                [
                    E::PointerOver,
                    E::PointerEnter,
                    E::MouseOver,
                    E::MouseEnter,
                    E::PointerMove,
                    E::MouseMove
                ] | [E::PointerMove, E::MouseMove]
            ),
            Gesture::Leave {} => {
                kinds == [E::PointerOut, E::PointerLeave, E::MouseOut, E::MouseLeave]
            }
            Gesture::Press {} => matches!(
                &kinds[..],
                [E::PointerDown] | [E::PointerDown, E::MouseDown]
            ),
            Gesture::Release {} | Gesture::Cancel {} => {
                let captured = kinds.first() == Some(&E::GotPointerCapture);
                if captured != kinds.contains(&E::LostPointerCapture)
                    || self.events.iter().any(|e| {
                        e.target_id != self.events[0].target_id || e.point != self.events[0].point
                    })
                    || !captured && self.events[0].target_id != step.target_id
                {
                    return false;
                }
                let body = kinds
                    .strip_prefix(&[E::GotPointerCapture])
                    .unwrap_or(&kinds);
                let Some((first, rest)) = body.split_first() else {
                    return false;
                };
                let rest = rest.strip_prefix(&[E::LostPointerCapture]).unwrap_or(rest);
                if matches!(gesture, Gesture::Cancel {}) {
                    *first == E::PointerCancel && rest.is_empty()
                } else {
                    *first == E::PointerUp
                        && matches!(
                            rest,
                            [] | [E::MouseUp] | [E::Click] | [E::MouseUp, E::Click]
                        )
                }
            }
            Gesture::Touch {} => {
                kinds
                    == [
                        E::PointerDown,
                        E::TouchStart,
                        E::GotPointerCapture,
                        E::PointerUp,
                        E::LostPointerCapture,
                        E::TouchEnd,
                    ]
            }
            Gesture::Scroll { .. } => kinds == [E::Wheel],
            Gesture::Drag { to, moves } => {
                if self.events[0].prevented {
                    return kinds == [E::DragStart] && self.events[0].target_id == step.target_id;
                }
                let count = usize::from(*moves);
                let Some(body) = kinds.get(1..=count) else {
                    return false;
                };
                let rest = &kinds[count + 1..];
                kinds[0] == E::DragStart
                    && body.iter().all(|k| *k == E::Drag)
                    && matches!(
                        rest,
                        [E::DragEnter, E::DragOver, E::Drop, E::DragEnd]
                            | [E::DragEnter, E::DragOver, E::DragEnd]
                    )
                    && (self.events[count + 2].prevented == rest.contains(&E::Drop))
                    && self.events.iter().all(|e| {
                        if matches!(e.kind, E::DragEnter | E::DragOver | E::Drop) {
                            e.target_id == *to
                        } else {
                            e.target_id == step.target_id
                        }
                    })
            }
            Gesture::Resize { .. } => false,
        }
    }
}

/// Check the ordered prefix as well as each dispatch. A synthetic release
/// requires a real press in the same replay, even across ordinary edits.
pub(super) fn validate_sequence(steps: &[ReplayStep]) -> Result<(), &'static str> {
    let mut pressed = None;
    let mut hover = None;
    let mut size = None;
    for step in steps {
        let (Some(gesture), Some(motion)) = (&step.gesture, &step.motion) else {
            continue;
        };
        if size.is_some_and(|last| last != motion.viewport) {
            return Err("gesture viewport discontinuity");
        }
        size = Some(motion.final_viewport);
        match gesture {
            Gesture::Release {} | Gesture::Cancel {} => {
                let down = pressed.take().ok_or("pointer is not pressed")?;
                if motion
                    .events
                    .iter()
                    .any(|e| e.kind == GestureEventKind::Click && e.target_id != down)
                {
                    return Err("click did not return to pressed control");
                }
            }
            Gesture::Press {}
            | Gesture::Hover {}
            | Gesture::Leave {}
            | Gesture::Drag { .. }
            | Gesture::Touch {}
            | Gesture::Scroll { .. }
            | Gesture::Resize { .. } => {
                if pressed.is_some() {
                    return Err("pointer is already pressed");
                }
                if matches!(gesture, Gesture::Press {}) {
                    pressed = Some(step.target_id.as_str());
                } else if matches!(gesture, Gesture::Hover {}) {
                    let repeated =
                        hover.replace(step.target_id.as_str()) == Some(step.target_id.as_str());
                    if repeated != (motion.events[0].kind == GestureEventKind::PointerMove) {
                        return Err("hover boundary mismatch");
                    }
                } else if matches!(gesture, Gesture::Leave {})
                    && hover.take() != Some(step.target_id.as_str())
                {
                    return Err("no matching pointer entry");
                }
            }
        }
    }
    Ok(())
}
