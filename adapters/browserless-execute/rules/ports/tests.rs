use super::*;

fn setup() -> (Channels, u32, u32, u32) {
    let mut ports = Channels::default();
    let realm = ports.step(REGISTER, 0, 0);
    let first = ports.step(PAIR, realm, 0);
    let second = ports.step(PEER, first, 0);
    assert_ne!(first, second);
    assert_eq!(ports.step(PEER, second, 0), first);
    (ports, realm, first, second)
}

#[test]
fn only_enabled_queues_schedule_tasks_and_start_is_idempotent() {
    let (mut ports, _, a, b) = setup();
    let one = ports.step(POST, b, 0);
    let two = ports.step(POST, a, 0);
    let three = ports.step(POST, b, 0);
    assert_eq!(ports.step(SCHEDULE, b, 0), NONE);
    assert_eq!(ports.step(DELIVER, a, 0), NONE);
    ports.step(START, b, 0);
    assert_eq!(ports.step(SCHEDULE, b, 0), 2);
    ports.step(START, b, 0);
    assert_eq!(ports.step(SCHEDULE, b, 0), NONE);
    let four = ports.step(POST, b, 0);
    assert_eq!(ports.step(SCHEDULE, b, 0), 1);
    for packet in [one, three, four, NONE] {
        assert_eq!(ports.step(DELIVER, b, 0), packet);
    }
    assert_eq!(ports.step(SCHEDULE, a, 0), NONE);
    ports.step(START, a, 0);
    assert_eq!(ports.step(SCHEDULE, a, 0), 1);
    assert_eq!(ports.step(DELIVER, a, 0), two);
    assert_eq!(ports.pending, 0);
}

#[test]
fn repeated_moves_preserve_pending_packets_and_retract_old_callbacks() {
    let (mut ports, mut owner, a, mut b) = setup();
    let mut expected = Vec::new();
    for _ in 0..8 {
        ports.step(START, b, 0);
        expected.push(ports.step(POST, b, 0));
        assert_eq!(ports.step(SCHEDULE, b, 0) as usize, expected.len());
        assert_eq!(ports.step(VALIDATE, b, a), VALID);
        assert_eq!(ports.step(VALIDATE, b, b), NONE);
        let moved = ports.step(SHIP, b, 0);
        assert_ne!(moved, b);
        assert_eq!(ports.step(CANCEL, 0, 0), b);
        assert_eq!(ports.step(CANCEL, 0, 0), NONE);
        assert_eq!(ports.step(RELEASE, 0, 0), b);
        assert_eq!(ports.step(PEER, a, 0), moved);
        for action in [VALIDATE, DELIVER, SCHEDULE, SHIP, PEER, CLOSE, START] {
            assert_eq!(ports.step(action, b, 0), NONE);
        }
        assert_eq!(ports.step(VALIDATE, moved, 0), NONE);
        expected.push(ports.step(POST, moved, 0));
        assert_eq!(ports.step(SCHEDULE, moved, 0), NONE);
        owner = ports.step(REGISTER, owner, 0);
        assert_eq!(ports.step(RECEIVE, moved, owner), moved);
        assert_eq!(ports.step(RECEIVE, moved, owner), NONE);
        assert_eq!(ports.step(PEER, moved, 0), a);
        assert_eq!(ports.step(SCHEDULE, moved, 0), NONE);
        b = moved;
    }
    ports.step(START, b, 0);
    assert_eq!(ports.step(SCHEDULE, b, 0) as usize, expected.len());
    for key in expected {
        assert_eq!(ports.step(DELIVER, b, 0), key);
    }
    assert_eq!(ports.pending, 0);
}

#[test]
fn a_written_packet_follows_the_receiver_after_the_senders_realm_goes_away() {
    let (mut ports, page, a, b) = setup();
    let worker = ports.step(REGISTER, 0, 0);
    let carried = ports.step(SHIP, b, 0);
    ports.step(RECEIVE, carried, worker);
    let keep = ports.step(POST, a, 0);
    let cancel = ports.step(POST, carried, 0);
    ports.step(DISPOSE, worker, 0);
    ports.step(DISPOSE, worker, 0);
    assert_eq!(ports.step(PAIR, worker, 0), NONE);
    assert_ne!(ports.step(PAIR, page, 0), NONE);
    assert_eq!(ports.step(PEER, a, 0), NONE);
    assert_eq!(ports.step(VALIDATE, a, 0), VALID);
    assert_eq!(ports.step(FORGET, 0, 0), cancel);
    assert_eq!(ports.step(FORGET, 0, 0), NONE);
    ports.step(START, a, 0);
    assert_eq!(ports.step(SCHEDULE, a, 0), 1);
    assert_eq!(ports.step(DELIVER, a, 0), keep);
}

#[test]
fn a_worker_can_finish_sending_in_its_last_task_but_cannot_start_another() {
    let (mut ports, _, page, source) = setup();
    let worker = ports.step(REGISTER, 0, 0);
    let moved = ports.step(SHIP, source, 0);
    ports.step(RECEIVE, moved, worker);
    ports.step(START, moved, 0);
    ports.step(POST, moved, 0);
    assert_eq!(ports.step(SCHEDULE, moved, 0), 1);
    assert_eq!(ports.step(FINISH_TASK, worker, 0), VALID);
    assert_eq!(ports.step(FINISH_TASK, worker, 0), NONE);
    assert_eq!(ports.step(CANCEL, 0, 0), moved);
    assert_eq!(ports.step(DELIVER, moved, 0), NONE);
    assert_eq!(ports.step(SCHEDULE, moved, 0), NONE);
    let recipient = ports.step(PEER, moved, 0);
    assert_eq!(recipient, page);
    let last = ports.step(POST, recipient, 0);
    let fresh = ports.step(PAIR, worker, 0);
    ports.step(START, fresh, 0);
    ports.step(POST, fresh, 0);
    assert_eq!(ports.step(SCHEDULE, fresh, 0), NONE);
    ports.step(DISPOSE, worker, 0);
    assert_eq!(ports.step(PEER, moved, 0), NONE);
    ports.step(START, page, 0);
    assert_eq!(ports.step(SCHEDULE, page, 0), 1);
    assert_eq!(ports.step(DELIVER, page, 0), last);
    assert_eq!(ports.pending, 0);
}

#[test]
fn a_pair_in_flight_has_no_owner_until_rebound() {
    let (mut ports, owner, a, b) = setup();
    let key = ports.step(POST, b, 0);
    let sender = ports.step(SHIP, a, 0);
    let target = ports.step(SHIP, b, 0);
    ports.step(DISPOSE, owner, 0);
    let page = ports.step(REGISTER, 0, 0);
    assert_eq!(ports.step(RECEIVE, target, page), target);
    assert_eq!(ports.step(PEER, target, 0), sender);
    assert_eq!(ports.step(RECEIVE, sender, page), sender);
    assert_eq!(ports.step(PEER, sender, 0), target);
    ports.step(START, target, 0);
    assert_eq!(ports.step(SCHEDULE, target, 0), 1);
    assert_eq!(ports.step(DELIVER, target, 0), key);
}

#[test]
fn closing_one_endpoint_does_not_detach_or_cancel_the_other() {
    let (mut ports, page, a, b) = setup();
    let one = ports.step(POST, a, 0);
    let two = ports.step(POST, b, 0);
    ports.step(START, a, 0);
    ports.step(SCHEDULE, a, 0);
    ports.step(CLOSE, a, 0);
    ports.step(CLOSE, a, 0);
    assert_eq!(ports.step(RELEASE, 0, 0), a);
    assert_eq!(ports.step(RELEASE, 0, 0), NONE);
    assert_eq!(ports.step(FORGET, 0, 0), one);
    assert_eq!(ports.step(DELIVER, a, 0), NONE);
    assert_eq!(ports.step(PEER, b, 0), NONE);
    assert_eq!(ports.step(VALIDATE, a, 0), NONE);
    let next = ports.step(SHIP, b, 0);
    assert_eq!(ports.step(RECEIVE, next, page), next);
    assert_eq!(ports.step(PEER, next, 0), NONE);
    ports.step(START, next, 0);
    assert_eq!(ports.step(SCHEDULE, next, 0), 1);
    assert_eq!(ports.step(DELIVER, next, 0), two);
}

#[test]
fn a_port_carried_to_itself_or_a_dead_global_cannot_receive_more_tasks() {
    for lost in [true, false] {
        let (mut ports, _, a, b) = setup();
        let pending = ports.step(POST, b, 0);
        let recipient = ports.step(PREPARE, b, u32::from(lost));
        let moved = ports.step(SHIP, b, 0);
        assert_eq!(ports.step(CANCEL, 0, 0), NONE);
        if lost {
            assert_eq!(recipient, NONE);
            assert_eq!(ports.step(POST, recipient, 0), NONE);
            ports.step(ABANDON, moved, 0);
        } else {
            let realm = ports.step(REGISTER, 0, 0);
            ports.step(DISPOSE, realm, 0);
            assert_eq!(ports.step(RECEIVE, moved, realm), NONE);
        }
        assert_eq!(ports.step(PEER, a, 0), NONE);
        assert_eq!(ports.step(FORGET, 0, 0), pending);
        assert_eq!(ports.pending, 0);
    }
}

#[test]
fn limits_are_job_wide_and_do_not_overwrite_existing_queues() {
    let (mut ports, page, a, b) = setup();
    for _ in 1..MAX_REALMS {
        assert_ne!(ports.step(REGISTER, 0, 0), LIMIT);
    }
    assert_eq!(ports.step(REGISTER, 0, 0), LIMIT);
    for _ in 1..MAX_PORTS / 2 {
        assert_ne!(ports.step(PAIR, page, 0), LIMIT);
    }
    assert_eq!(ports.step(PAIR, page, 0), LIMIT);
    for _ in 0..MAX_QUEUED {
        assert_ne!(ports.step(POST, b, 0), LIMIT);
    }
    assert_eq!(ports.step(PREPARE, a, 0), LIMIT);
    assert_eq!(ports.step(PREPARE, a, 1), NONE);
    assert_eq!(ports.step(POST, a, 0), LIMIT);
    ports.step(START, b, 0);
    assert_eq!(ports.step(SCHEDULE, b, 0) as usize, MAX_QUEUED);
    assert_eq!(ports.step(DELIVER, b, 0), 1);
    assert_eq!(ports.step(PREPARE, a, 0), a);
    assert_ne!(ports.step(POST, a, 0), LIMIT);
    ports.step(DISPOSE, page, 0);
    assert_eq!(ports.pending, 0);
}

#[test]
fn the_exported_protocol_rejects_stale_and_unknown_handles() {
    let codes: std::collections::BTreeMap<_, _> = CODES.iter().copied().collect();
    assert_eq!(codes.len(), CODES.len());
    let owner = dui_port(codes["REGISTER"], 0, 0);
    let a = dui_port(codes["PAIR"], owner, 0);
    let b = dui_port(codes["PEER"], a, 0);
    for invalid in [NONE, u32::MAX, LIMIT, a + MAX_PORTS] {
        assert_eq!(dui_port(codes["VALIDATE"], invalid, 0), NONE);
        assert_eq!(dui_port(codes["POST"], invalid, 0), NONE);
    }
    assert_eq!(dui_port(u32::MAX, a, b), NONE);
    assert_eq!(dui_port(codes["PEER"], b, 0), a);
}
