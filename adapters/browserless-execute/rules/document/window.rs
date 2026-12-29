//! Decisions for realm installation and the one source-bound dialog edge.
//! Never retain a borrow across event dispatch. Listeners may close, remove
//! or reopen the element before control returns to the worker.
use super::super::utf16;
use super::{
    DIALOG_BEFORE, DIALOG_BLOCK, DIALOG_CANCEL, DIALOG_CLOSE, DIALOG_IGNORE, DIALOG_OPEN,
    DIALOG_REPLACE, DIALOG_RESTORE, DIALOG_THROW, FRAME_ATTACH, FRAME_DISPOSE,
};
use std::cell::Cell;

#[unsafe(no_mangle)]
pub extern "C" fn dui_frame_global(defined: bool, language: bool) -> bool {
    defined
        && !language
        && utf16::read(|name| {
            name.iter().copied().ne("matchMedia".encode_utf16())
                && (name.is_empty() || !name.iter().all(|v| (48..=57).contains(v)))
        })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_frame_change(previous: bool, current: bool, same: bool) -> u32 {
    if same {
        return 0;
    }
    (u32::from(previous) * FRAME_DISPOSE) | (u32::from(current) * FRAME_ATTACH)
}

// A mapped action has exactly one target in the executed document. The
// native implementation reports :modal directly. The fallback remembers
// only a completed show, never a mere write to the open attribute.
#[derive(Clone, Copy, Default)]
struct Dialog {
    modal: bool,
    activated: bool,
}
thread_local! { static DIALOG:Cell<Dialog>=Cell::default(); }

#[unsafe(no_mangle)]
pub extern "C" fn dui_dialog_source(scripts: bool, digest: bool) -> bool {
    scripts && digest
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_dialog_binding(
    dialog: bool,
    open: bool,
    location: bool,
    triggers: usize,
    ids: usize,
) -> bool {
    let bound = dialog && !open && location && triggers == 1 && ids == 1;
    if bound {
        DIALOG.set(Dialog::default());
    }
    bound
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_dialog_trigger(
    open: bool,
    connected: bool,
    disabled: bool,
    hidden: bool,
    controls: bool,
) -> bool {
    !open && connected && !disabled && !hidden && controls
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_dialog_show(target: bool, connected: bool, open: bool) -> u32 {
    if !target || !connected || (open && !DIALOG.get().modal) {
        DIALOG_THROW
    } else if open {
        DIALOG_IGNORE
    } else {
        DIALOG_BEFORE
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_dialog_commit(proceed: bool, open: bool, connected: bool) -> u32 {
    if !proceed || open || !connected {
        return DIALOG_IGNORE;
    }
    DIALOG_OPEN
}
/// The host open setter can throw. Only record the transition once it returned.
#[unsafe(no_mangle)]
pub extern "C" fn dui_dialog_opened() {
    DIALOG.set(Dialog {
        modal: true,
        ..DIALOG.get()
    });
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_dialog_modal() -> bool {
    DIALOG.get().modal
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_dialog_activated() -> bool {
    DIALOG.get().activated
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_dialog_clicked(open: bool, native: bool, matches: bool) {
    let mut d = DIALOG.get();
    d.activated = open && if native { matches } else { d.modal };
    DIALOG.set(d);
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_dialog_evidence(
    open: bool,
    connected: bool,
    same_id: bool,
    same_target: bool,
) -> bool {
    DIALOG.get().activated && open && connected && same_id && same_target
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_dialog_closed(connected: bool) -> u32 {
    DIALOG.set(Dialog {
        modal: false,
        ..DIALOG.get()
    });
    if connected {
        DIALOG_RESTORE
    } else {
        DIALOG_IGNORE
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_dialog_event(
    open: bool,
    click: bool,
    inside: bool,
    escape: bool,
    prevented: bool,
) -> u32 {
    if !open || !DIALOG.get().modal {
        return DIALOG_IGNORE;
    }
    if click && !inside {
        DIALOG_BLOCK
    } else if !click && escape && !prevented {
        DIALOG_CANCEL
    } else {
        DIALOG_IGNORE
    }
}
/// A second completed close replaces the queued toggle but never removes
/// the first close task. A callback that removed open needs neither.
#[unsafe(no_mangle)]
pub extern "C" fn dui_dialog_close(open: bool, after: bool, pending: bool) -> u32 {
    if !open {
        DIALOG_IGNORE
    } else if !after {
        DIALOG_BEFORE
    } else if pending {
        DIALOG_REPLACE
    } else {
        DIALOG_CLOSE
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_share_runtime_additions() {
        for (name, expected) in [
            ("0", false),
            ("019", false),
            ("3d", true),
            ("", true),
            ("matchMedia", false),
            ("MessageChannel", true),
        ] {
            utf16::write(name);
            assert_eq!(dui_frame_global(true, false), expected);
            assert!(!dui_frame_global(true, true));
            assert!(!dui_frame_global(false, false));
        }
    }
    #[test]
    fn frame_replacement_releases_only_the_old_realm() {
        assert_eq!(dui_frame_change(true, true, true), 0);
        assert_eq!(
            dui_frame_change(true, true, false),
            FRAME_DISPOSE | FRAME_ATTACH
        );
        assert_eq!(dui_frame_change(true, false, false), FRAME_DISPOSE);
        assert_eq!(dui_frame_change(false, true, false), FRAME_ATTACH);
    }
    #[test]
    fn ambiguous_or_stale_edges_cannot_activate() {
        assert!(!dui_dialog_source(true, false));
        assert!(!dui_dialog_binding(true, false, true, 1, 2));
        assert!(!dui_dialog_binding(true, false, true, 2, 1));
        assert!(!dui_dialog_trigger(false, true, false, true, true));
        assert!(dui_dialog_binding(true, false, true, 1, 1));
        dui_dialog_clicked(true, true, false);
        assert!(!dui_dialog_evidence(true, true, true, true));
        dui_dialog_clicked(true, true, true);
        assert!(!dui_dialog_evidence(true, true, true, false));
    }
    #[test]
    fn callback_changes_and_default_prevention_are_respected() {
        assert!(dui_dialog_binding(true, false, true, 1, 1));
        assert_eq!(dui_dialog_show(true, true, true), DIALOG_THROW);
        assert_eq!(dui_dialog_commit(false, false, true), DIALOG_IGNORE);
        assert_eq!(dui_dialog_commit(true, false, false), DIALOG_IGNORE);
        assert_eq!(
            dui_dialog_event(true, true, false, false, false),
            DIALOG_IGNORE
        );
        assert_eq!(dui_dialog_commit(true, false, true), DIALOG_OPEN);
        assert!(!dui_dialog_modal());
        dui_dialog_opened();
        assert_eq!(dui_dialog_show(true, true, true), DIALOG_IGNORE);
        assert_eq!(
            dui_dialog_event(true, true, false, false, false),
            DIALOG_BLOCK
        );
        assert_eq!(
            dui_dialog_event(true, false, false, true, true),
            DIALOG_IGNORE
        );
        assert_eq!(
            dui_dialog_event(true, false, false, true, false),
            DIALOG_CANCEL
        );
        assert_eq!(dui_dialog_close(false, true, true), DIALOG_IGNORE);
        assert_eq!(dui_dialog_close(true, true, true), DIALOG_REPLACE);
        assert_eq!(dui_dialog_closed(true), DIALOG_RESTORE);
    }
}
