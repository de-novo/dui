//! Bounded targets in DOM tree order. Only the caller holds node references.
//! Geometry is in CSS pixels, in the selected viewport. Non-finite readings
//! are missing evidence. The point test covers axis-aligned boxes only.
use super::super::utf16;
use super::{
    TARGET_CLIPPED, TARGET_DEPTH, TARGET_DISABLED, TARGET_ELIGIBLE, TARGET_FRAME, TARGET_INVISIBLE,
    TARGET_OCCLUDED, TARGET_OUTSIDE, TARGET_POINTER_EVENTS, TARGET_SHADOW, TARGET_UNKNOWN,
};
use std::{cell::RefCell, collections::BTreeMap, fmt::Write};

thread_local! {
    static ADDRESS:RefCell<Vec<u16>>=const{RefCell::new(Vec::new())};
    static SCOPES: RefCell<Scopes> = RefCell::new(Scopes::default());
    static PROBE:RefCell<Probe>=const{RefCell::new(Probe::unknown())};
}

/// Mirror the scalar length and whitespace checks on replay labels in
/// dui-core before retaining any target or submitter from a live event.
#[unsafe(no_mangle)]
pub extern "C" fn dui_replay_identifier() -> bool {
    super::super::utf16::read(|units| {
        !units.is_empty()
            && units.len() <= super::TARGET_ID_UNITS as usize
            && char::decode_utf16(units.iter().copied())
                .enumerate()
                .all(|(i, scalar)| {
                    i < 128 && scalar.is_ok_and(|c| !c.is_control() && !c.is_whitespace())
                })
    })
}

fn address(path: &[u16], instance: usize) -> Option<String> {
    if path.len() > TARGET_DEPTH as usize || instance == 0 || instance > u16::MAX as usize {
        return None;
    }
    let mut id = String::from("@");
    let mut element = false;
    for (i, &part) in path.iter().enumerate() {
        if i != 0 {
            id.push('.');
        }
        match u32::from(part) {
            TARGET_SHADOW | TARGET_FRAME => {
                if !element {
                    return None;
                }
                id.push(if part == 0 { 's' } else { 'f' });
                element = false;
            }
            value => {
                write!(&mut id, "{value}").ok()?;
                element = true;
            }
        }
    }
    write!(&mut id, "~{instance}").ok()?;
    (element && id.len() <= 128).then_some(id)
}

/// Which node stands at a path now. The host keeps a ticket for each node, so
/// one that is replaced, or that moves and comes back, is another instance.
#[derive(Default)]
struct Scopes {
    paths: BTreeMap<Vec<u16>, (u32, usize)>,
    tickets: u32,
}
impl Scopes {
    fn ticket(&mut self, path: &[u16], held: u32) -> (u32, usize) {
        if let Some(current) = self.paths.get(path)
            && current.0 == held
        {
            return *current;
        }
        self.tickets += 1;
        let entry = self.paths.entry(path.to_vec()).or_default();
        *entry = (self.tickets, entry.1 + 1);
        *entry
    }
}

/// The ticket of the node at this path. Zero is one without a ticket.
#[unsafe(no_mangle)]
pub extern "C" fn dui_target_ticket(held: u32) -> u32 {
    SCOPES.with_borrow_mut(|scopes| utf16::read(|path| scopes.ticket(path, held).0))
}

/// The address of the node that stands at this path.
#[unsafe(no_mangle)]
pub extern "C" fn dui_target_address() -> usize {
    let addr = utf16::read(|path| {
        let instance = SCOPES.with_borrow(|scopes| scopes.paths.get(path).map(|(_, n)| *n));
        address(path, instance?)
    });
    ADDRESS.with_borrow_mut(|out| {
        out.clear();
        if let Some(addr) = addr {
            out.extend(addr.encode_utf16());
        }
        out.len()
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_target_address_units() -> *const u16 {
    ADDRESS.with_borrow(|v| v.as_ptr())
}

pub const ACCESS: &[(u32, &str)] = &[
    (TARGET_ELIGIBLE, "eligible"),
    (TARGET_DISABLED, "disabled"),
    (TARGET_INVISIBLE, "invisible"),
    (TARGET_POINTER_EVENTS, "pointer-events"),
    (TARGET_CLIPPED, "clipped"),
    (TARGET_OUTSIDE, "outside"),
    (TARGET_OCCLUDED, "occluded"),
    (TARGET_UNKNOWN, "unknown"),
];

#[unsafe(no_mangle)]
pub extern "C" fn dui_target_access(
    disabled: bool,
    invisible: bool,
    pointer_none: bool,
    measured: bool,
) -> u32 {
    if disabled {
        TARGET_DISABLED
    } else if invisible {
        TARGET_INVISIBLE
    } else if pointer_none {
        TARGET_POINTER_EVENTS
    } else if measured {
        TARGET_ELIGIBLE
    } else {
        TARGET_UNKNOWN
    }
}

#[derive(Clone, Copy)]
struct Rect {
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
}
impl Rect {
    fn finite(self) -> bool {
        [self.left, self.top, self.right, self.bottom]
            .iter()
            .all(|x| x.is_finite())
    }
    fn empty(self) -> bool {
        self.right <= self.left || self.bottom <= self.top
    }
    fn contains(self, x: i32, y: i32) -> bool {
        self.left <= f64::from(x)
            && f64::from(x) < self.right
            && self.top <= f64::from(y)
            && f64::from(y) < self.bottom
    }
}
struct Probe {
    unknown_cover: bool,
    rect: Rect,
    status: u32,
}
impl Probe {
    const fn unknown() -> Self {
        Self {
            rect: Rect {
                left: 0.0,
                top: 0.0,
                right: 0.0,
                bottom: 0.0,
            },
            status: TARGET_UNKNOWN,
            unknown_cover: false,
        }
    }
    fn clip(&mut self, other: Rect, x: bool, y: bool, reason: u32) {
        if self.status != TARGET_ELIGIBLE {
            return;
        }
        if !other.finite() {
            self.status = TARGET_UNKNOWN;
            return;
        }
        if x {
            self.rect.left = self.rect.left.max(other.left);
            self.rect.right = self.rect.right.min(other.right);
        }
        if y {
            self.rect.top = self.rect.top.max(other.top);
            self.rect.bottom = self.rect.bottom.min(other.bottom);
        }
        if self.rect.empty() {
            self.status = reason;
        }
    }
    fn point(&self) -> (i32, i32) {
        let r = self.rect;
        (
            (r.left.midpoint(r.right)).floor() as i32,
            (r.top.midpoint(r.bottom)).floor() as i32,
        )
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_target_start(
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
    width: f64,
    height: f64,
) {
    let rect = Rect {
        left,
        top,
        right,
        bottom,
    };
    let status = if !rect.finite() {
        TARGET_UNKNOWN
    } else if rect.empty() {
        TARGET_CLIPPED
    } else {
        TARGET_ELIGIBLE
    };
    let mut p = Probe {
        rect,
        status,
        unknown_cover: false,
    };
    p.clip(
        Rect {
            left: 0.,
            top: 0.,
            right: width,
            bottom: height,
        },
        true,
        true,
        TARGET_OUTSIDE,
    );
    PROBE.with_borrow_mut(|probe| *probe = p);
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_target_clip(left: f64, top: f64, right: f64, bottom: f64, x: bool, y: bool) {
    PROBE.with_borrow_mut(|p| {
        p.clip(
            Rect {
                left,
                top,
                right,
                bottom,
            },
            x,
            y,
            TARGET_CLIPPED,
        )
    });
}

/// The caller supplies only independent painted candidates. Incomparable
/// stacking contexts and missing layout cannot prove which box wins.
#[unsafe(no_mangle)]
pub extern "C" fn dui_target_cover(
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
    stack: i32,
    other_stack: i32,
    later: bool,
    comparable: bool,
) {
    PROBE.with_borrow_mut(|p| {
        if p.status != TARGET_ELIGIBLE {
            return;
        }
        let other = Rect {
            left,
            top,
            right,
            bottom,
        };
        if comparable && (other_stack < stack || other_stack == stack && !later) {
            return;
        }
        if !other.finite() {
            p.unknown_cover = true;
            return;
        }
        let (x, y) = p.point();
        if !other.contains(x, y) {
            return;
        }
        if comparable {
            p.status = TARGET_OCCLUDED;
        } else {
            p.unknown_cover = true;
        }
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_target_status() -> u32 {
    PROBE.with_borrow(|p| {
        let (x, y) = p.point();
        if p.status == TARGET_ELIGIBLE && p.unknown_cover
            || matches!(p.status, TARGET_ELIGIBLE | TARGET_OCCLUDED) && !p.rect.contains(x, y)
        {
            TARGET_UNKNOWN
        } else {
            p.status
        }
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_target_x() -> i32 {
    PROBE.with_borrow(|p| p.point().0)
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_target_y() -> i32 {
    PROBE.with_borrow(|p| p.point().1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_access_has_a_name() {
        let codes: Vec<_> = ACCESS.iter().map(|(code, _)| *code).collect();
        assert_eq!(
            codes,
            (TARGET_ELIGIBLE..=TARGET_UNKNOWN).collect::<Vec<_>>()
        );
    }

    #[test]
    fn ids_are_bounded_in_unicode_scalars() {
        for (value, valid) in [
            ("".to_owned(), false),
            ("abc\tdef".to_owned(), false),
            ("a\u{0085}b".to_owned(), false),
            ("🍀".repeat(128), true),
            ("🍀".repeat(129), false),
            ("a".repeat(129), false),
        ] {
            super::super::super::utf16::write(&value);
            assert_eq!(dui_replay_identifier(), valid);
        }
    }
    #[test]
    fn path_separates_tree_boundaries_and_live_instances() {
        assert_eq!(
            address(&[1, 2, 3, 0, 1, 65535, 1, 2], 2).as_deref(),
            Some("@1.2.3.s.1.f.1.2~2")
        );
        assert_eq!(address(&[1, 0], 1), None);
        assert_eq!(address(&[1, 0, 65535, 1], 1), None);
        assert_eq!(address(&[1, 2], 0), None);
        assert_eq!(address(&[1; 49], 1), None);
        assert_eq!(address(&[54321; 40], 1), None);
    }

    #[test]
    fn a_node_that_was_replaced_or_moved_away_is_another_instance() {
        let mut scopes = Scopes::default();
        let first = scopes.ticket(&[1, 2], 0);
        assert_eq!(first.1, 1);
        assert_eq!(scopes.ticket(&[1, 2], first.0), first);
        let other = scopes.ticket(&[1, 3], 0);
        assert_eq!((other.1, other.0 == first.0), (1, false));
        // The first node moved to the second path and back.
        let moved = scopes.ticket(&[1, 3], first.0);
        assert_eq!(moved.1, 2);
        assert_eq!(scopes.ticket(&[1, 2], moved.0).1, 2);
        assert_eq!(scopes.ticket(&[1, 2], first.0).1, 3);
    }

    #[test]
    fn clip_to_the_visible_region_before_testing_the_point() {
        dui_target_start(-20., 60., 50., 130., 390., 100.);
        dui_target_clip(0., 70., 30., 90., true, false);
        assert_eq!((dui_target_x(), dui_target_y()), (15, 80));
        dui_target_clip(0., 70., 10., 120., false, true);
        assert_eq!((dui_target_x(), dui_target_y()), (15, 85));
        dui_target_cover(0., 80., 16., 86., 3, 1, true, true);
        assert_eq!(dui_target_status(), TARGET_ELIGIBLE);
        dui_target_cover(f64::NAN, 80., 16., 86., 3, 3, false, true);
        assert_eq!(dui_target_status(), TARGET_ELIGIBLE);
        dui_target_cover(f64::NAN, 80., 16., 86., 3, 3, false, false);
        assert_eq!(dui_target_status(), TARGET_UNKNOWN);
        dui_target_cover(0., 80., 16., 86., 3, 3, true, true);
        assert_eq!(dui_target_status(), TARGET_OCCLUDED);
        dui_target_start(50., 10., 65., 32., 390., 844.);
        dui_target_clip(0., 0., 50., 100., true, true);
        assert_eq!(dui_target_status(), TARGET_CLIPPED);
        dui_target_start(f64::NAN, 10., 65., 32., 390., 844.);
        assert_eq!(dui_target_status(), TARGET_UNKNOWN);
        dui_target_start(400., 10., 460., 32., 390., 844.);
        assert_eq!(dui_target_status(), TARGET_OUTSIDE);
        assert_eq!(
            dui_target_access(false, false, true, true),
            TARGET_POINTER_EVENTS
        );
        assert_eq!(dui_target_access(true, true, false, true), TARGET_DISABLED);
    }
}
