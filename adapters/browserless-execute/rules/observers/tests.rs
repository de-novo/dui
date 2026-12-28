use super::*;

impl Agent {
    fn command(&mut self, op: u32, a: Id) -> u32 {
        self.step(op, a, 0, 0, 0)
    }

    fn watch(&mut self, observer: Id, root: Id, flags: u32) {
        assert_eq!(self.step(OBSERVE, observer, root, flags, flags), 1);
    }

    fn event(&mut self, kind: u32, ancestors: &[Id], removed: &[Id]) -> (bool, Vec<(Id, u32)>) {
        for node in ancestors {
            self.command(ANCESTOR, *node);
        }
        for node in removed {
            self.command(REMOVED, *node);
        }
        let queued = self.mutate(kind, ancestors[0]);
        let mut rows = Vec::new();
        loop {
            let id = self.command(RECIPIENT, 0);
            if id == 0 {
                return (queued, rows);
            }
            rows.push((id, self.command(RECORD, 0)));
        }
    }
}

#[test]
fn misses_never_reserve_a_position_and_duplicate_matches_merge_old_value() {
    let mut a = Agent {
        text: "accepted".encode_utf16().collect(),
        ..Agent::default()
    };
    a.command(FILTER_NAME, 0);
    a.watch(1, 10, SUBTREE | ATTRIBUTE_FILTER | ATTRIBUTE_OLD);
    a.text = "other".encode_utf16().collect();
    assert_eq!(a.event(ATTRIBUTES, &[20, 10], &[]), (false, vec![]));
    a.text = "accepted".encode_utf16().collect();
    assert_eq!(a.event(NAMESPACED, &[20, 10], &[]), (false, vec![]));
    assert_eq!(a.event(CHILD_LIST, &[20, 10], &[]), (false, vec![]));
    a.watch(1, 20, ATTRIBUTES);
    assert_eq!(
        a.event(ATTRIBUTES, &[20, 10], &[]),
        (true, vec![(1, WITH_OLD)])
    );
    assert_eq!(
        a.event(NAMESPACED, &[20, 10], &[]),
        (false, vec![(1, WITHOUT_OLD)])
    );
}

#[test]
fn dictionary_presence_differs_from_truth_and_invalid_updates_leave_watches_alone() {
    let mut a = Agent::default();
    assert_eq!(a.step(OBSERVE, 4, 10, ATTRIBUTE_OLD, 0), 1);
    assert_eq!(
        a.step(
            OBSERVE,
            4,
            10,
            ATTRIBUTES | ATTRIBUTE_OLD | CHILD_LIST,
            ATTRIBUTE_OLD | CHILD_LIST
        ),
        0
    );
    assert_eq!(
        a.event(ATTRIBUTES, &[10], &[]),
        (true, vec![(4, WITHOUT_OLD)])
    );
    a.watch(4, 10, ATTRIBUTE_FILTER);
    assert_eq!(a.event(ATTRIBUTES, &[10], &[]), (false, vec![]));
    assert_eq!(a.step(OBSERVE, 5, 10, CHARACTER_OLD, 0), 1);
    assert_eq!(
        a.event(CHARACTER_DATA, &[10], &[]),
        (false, vec![(5, WITHOUT_OLD)])
    );
}

#[test]
fn nested_transients_keep_their_original_source_and_weak_lifetime() {
    let mut a = Agent::default();
    a.watch(2, 10, ATTRIBUTES | SUBTREE);
    a.watch(2, 11, CHARACTER_OLD | SUBTREE);
    assert_eq!(
        a.event(CHILD_LIST, &[11, 10], &[12]),
        (true, vec![(2, CLEANUP)])
    );
    assert_eq!(
        a.event(CHILD_LIST, &[12], &[13]),
        (false, vec![(2, CLEANUP)])
    );
    a.watch(2, 11, ATTRIBUTES);
    a.command(FORGET, 10);
    assert_eq!(a.event(CHARACTER_DATA, &[13], &[]), (false, vec![]));
    assert_eq!(
        a.event(ATTRIBUTES, &[13], &[]),
        (false, vec![(2, WITHOUT_OLD)])
    );
    a.command(BEGIN, 0);
    assert_eq!(a.command(NOTIFY, 0), 2);
    assert_eq!(a.event(ATTRIBUTES, &[13], &[]), (false, vec![]));
    a.command(DISCONNECT, 2);
    assert_eq!(a.command(UNLINK, 0), 11);
    assert_eq!(a.command(UNLINK, 0), 0);
}

#[test]
fn a_drain_or_disconnect_cannot_cancel_the_job_or_reorder_a_snapshot() {
    let mut a = Agent::default();
    a.watch(9, 10, ATTRIBUTES);
    assert!(a.event(ATTRIBUTES, &[10], &[]).0);
    a.command(DISCONNECT, 9);
    a.watch(3, 10, ATTRIBUTES);
    assert!(!a.event(ATTRIBUTES, &[10], &[]).0);
    a.command(BEGIN, 0);
    assert_eq!(a.command(NOTIFY, 0), 3);
    assert!(a.event(ATTRIBUTES, &[10], &[]).0);
    assert_eq!(a.command(NOTIFY, 0), 9);
    assert_eq!(a.command(NOTIFY, 0), 0);
    a.command(BEGIN, 0);
    assert_eq!(a.command(NOTIFY, 0), 3);
    assert_eq!(a.command(NOTIFY, 0), 0);
}

#[test]
fn slot_signals_share_the_first_job_and_are_snapshotted_in_signal_order() {
    let mut a = Agent::default();
    assert_eq!(a.command(SIGNAL, 6), 1);
    assert_eq!(a.command(SIGNAL, 4), 0);
    assert_eq!(a.command(SIGNAL, 6), 0);
    a.watch(1, 10, CHILD_LIST);
    assert!(!a.event(CHILD_LIST, &[10], &[]).0);
    a.command(BEGIN, 0);
    assert_eq!(a.command(NOTIFY, 0), 1);
    assert_eq!(a.command(SIGNAL, 4), 1);
    assert_eq!(a.command(SLOT, 0), 6);
    assert_eq!(a.command(SLOT, 0), 4);
    assert_eq!(a.command(SLOT, 0), 0);
    a.command(BEGIN, 0);
    assert_eq!(a.command(NOTIFY, 0), 0);
    assert_eq!(a.command(SLOT, 0), 4);
    assert_eq!(a.command(SLOT, 0), 0);
}

#[test]
fn the_generated_interface_stages_each_input_and_drains_each_effect_once() {
    let codes: BTreeMap<_, _> = CODES.iter().copied().collect();
    assert_eq!(codes.len(), CODES.len());
    let command = |key: &str, a| dui_observer(codes[key], a, 0, 0, 0);
    let attrs = codes["ATTRIBUTES"];
    assert_eq!(dui_observer(codes["OBSERVE"], 1, 2, attrs, attrs), 1);
    command("ANCESTOR", 2);
    assert_eq!(dui_observer(codes["MUTATE"], attrs, 2, 0, 0), 1);
    assert_eq!(command("RECIPIENT", 0), 1);
    assert_eq!(command("RECORD", 0), codes["WITHOUT_OLD"]);
    assert_eq!(command("RECIPIENT", 0), 0);
    command("BEGIN", 0);
    assert_eq!(command("NOTIFY", 0), 1);
    assert_eq!(command("NOTIFY", 0), 0);
    command("DISCONNECT", 1);
    assert_eq!(command("UNLINK", 0), 2);
    assert_eq!(command("UNLINK", 0), 0);
}
