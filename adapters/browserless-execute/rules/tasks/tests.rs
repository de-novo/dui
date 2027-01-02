use super::super::{instants, moments};
use super::{MAX_DISTANT_DEPTH, Pass, Queue, Request, bindings};

fn plain(delay: f64) -> Request {
    Request {
        delay,
        priority: 2,
        blocks_idle: true,
        ..Request::default()
    }
}

fn pick(queue: &Queue, at: f64) -> u32 {
    queue.choose(at).expect("task").id
}

fn run(queue: &mut Queue, id: u32, now: f64, settled: Option<f64>) -> bool {
    queue.taken = queue.jobs.remove(&id);
    queue.start(now, settled)
}

#[test]
fn ready_work_uses_current_priority_and_future_work_uses_time_first() {
    let mut queue = Queue::default();
    let first = queue.push(0., None, plain(4.));
    let second = queue.push(0., None, plain(4.));
    let last = queue.push(
        0.,
        None,
        Request {
            priority: 5,
            ..plain(5.)
        },
    );
    assert_eq!(pick(&queue, 0.), first);
    queue.jobs.get_mut(&second).expect("waiting").priority = 3;
    assert_eq!(pick(&queue, 0.), second);
    assert_eq!(pick(&queue, 4.), second);
    assert_eq!(pick(&queue, 5.), last);
    queue.jobs.remove(&last);
    queue.jobs.get_mut(&second).expect("waiting").priority = 2;
    assert_eq!(pick(&queue, 5.), first);
}

#[test]
fn a_requeued_interval_keeps_its_handle_but_loses_an_equal_priority_tie() {
    let mut queue = Queue::default();
    let interval = queue.push(
        0.,
        None,
        Request {
            repeat: true,
            ..plain(0.)
        },
    );
    let cancel = queue.push(0., None, plain(0.));
    assert_eq!(pick(&queue, 0.), interval);
    assert!(!run(&mut queue, interval, 0., None));
    assert_eq!(queue.pass.recurring, 1);
    assert_eq!(pick(&queue, 0.), cancel);
    queue.jobs.remove(&interval);
    assert_eq!(queue.jobs.len(), 1);
}

#[test]
fn a_full_idle_period_can_be_shortened_by_an_idle_timeout() {
    let mut q = Queue::default();
    let first = q.push(
        0.,
        None,
        Request {
            idle: true,
            ..plain(0.)
        },
    );
    q.push(
        0.,
        None,
        Request {
            idle: true,
            ..plain(0.)
        },
    );
    let busy = q.push(0., None, plain(49.75));
    assert_eq!(pick(&q, 0.), busy);
    q.jobs.remove(&busy);
    q.push(0., None, plain(50.));
    assert_eq!(pick(&q, 0.), first);
    let timeout = q.push(
        0.,
        None,
        Request {
            blocks_idle: false,
            ..plain(3.)
        },
    );
    assert_eq!(pick(&q, 0.), first);
    assert_eq!(q.idle_deadline(0.), 3.);
    assert_eq!(pick(&q, 3.), timeout);
}

#[test]
fn a_same_update_frame_and_sweep_descendants_are_not_extra_visits() {
    let mut queue = Queue::default();
    let frame = queue.push(
        8.,
        Some(5.),
        Request {
            frame: true,
            scrolling: true,
            sweeping: true,
            ..plain(16.)
        },
    );
    assert!(!run(&mut queue, frame, 24., Some(5.)));
    let nested = queue.push(
        24.,
        Some(5.),
        Request {
            frame: true,
            scrolling: true,
            ..plain(16.)
        },
    );
    let job = queue.jobs[&nested];
    assert!(job.recurring && job.swept && !job.scroll_frame);
    assert_eq!(job.observed(Some(5.)), None);
    assert!(run(&mut queue, nested, 40., Some(5.)));
    let child = queue.push(40., Some(5.), plain(1.));
    assert!(queue.jobs[&child].swept);
    queue.running = None;
    let posted = queue.push(40., Some(5.), plain(1.));
    assert_eq!(queue.jobs[&posted].observed(Some(5.)), Some(41.));
}

#[test]
fn zero_delay_work_inherits_state_time_and_distant_depth() {
    let mut q = Queue::default();
    let settled = Some(500.);
    let late = q.push(0., settled, plain(10500.5));
    assert_eq!(q.jobs[&late].depth, 0);
    assert!(run(&mut q, late, 11000., settled));
    let same = q.push(
        11000.,
        settled,
        Request {
            same_callback: true,
            ..plain(-1.)
        },
    );
    let edge = q.push(11000., settled, plain(10000.));
    let far = q.push(11000., settled, plain(10001.));
    assert_eq!(q.jobs[&same].state_time, 10500.5);
    assert!(q.jobs[&same].recurring);
    assert_eq!(q.jobs[&edge].depth, 0);
    assert_eq!(q.jobs[&far].depth, 1);
    assert_eq!(q.jobs[&far].state_time, 21001.);
    assert!(run(&mut q, far, 21001., settled));
    let via = q.push(21001., settled, plain(0.));
    assert_eq!(q.jobs[&via].depth, 1);
}

#[test]
fn reaching_either_limit_leaves_the_next_task_queued() {
    let mut pass = Pass {
        limit: 3,
        recurring_limit: 2,
        ..Pass::default()
    };
    pass.count(true);
    pass.count(false);
    assert!(pass.ready());
    pass.count(false);
    assert!(!pass.ready());
    bindings::dui_task_pass(1, 3);
    let id = bindings::dui_task_add(
        true, 44., 2.0, true, false, false, false, false, false, false,
    );
    assert!(instants::dui_focus_schedule(1));
    assert_eq!(bindings::next(), bindings::Next::Focus(1));
    assert_eq!(bindings::next(), bindings::Next::Blocked);
    assert_eq!(bindings::dui_task_count(), 1);
    bindings::dui_task_pass(1, 3);
    assert_eq!(bindings::next(), bindings::Next::Callback(id));
    bindings::dui_task_remove(id);
}

#[test]
fn pending_documents_on_opposite_sides_of_the_horizon_report_both_limits() {
    moments::dui_time_settle(0.);
    instants::dui_clock_advance(10480.);
    assert!(instants::dui_focus_schedule(1));
    instants::dui_clock_advance(10490.);
    assert!(instants::dui_focus_schedule(2));
    let first = bindings::dui_task_pending();
    assert_eq!(first, 10496.);
    assert_eq!(moments::dui_time_unfinished(first), first);
    assert!(
        moments::dui_time_beyond(),
        "second check is due at 10506 ms"
    );
}

#[test]
fn the_first_unbounded_link_blocks_later_deadlines_across_passes() {
    moments::dui_time_settle(0.);
    for _ in 0..MAX_DISTANT_DEPTH {
        bindings::dui_task_pass(1, 1);
        let id = bindings::dui_task_add(
            true, 11000., 2.0, true, false, false, false, false, false, false,
        );
        assert_eq!(bindings::next(), bindings::Next::Callback(id));
        assert!(!bindings::dui_task_take(id));
        assert!(bindings::dui_task_start());
    }
    bindings::dui_task_add(
        true, 11000., 2.0, true, false, false, false, false, false, false,
    );
    bindings::dui_task_end();
    bindings::dui_task_add(
        true, 12000., 2.0, true, false, false, false, false, false, false,
    );
    bindings::dui_task_pass(2, 2);
    assert!(instants::dui_focus_schedule(11));
    assert_eq!(bindings::next(), bindings::Next::Focus(11));
    assert_eq!(bindings::next(), bindings::Next::Blocked);
    assert!(moments::dui_time_beyond());
    assert_eq!(bindings::dui_task_count(), 2);
    assert_eq!(
        bindings::dui_task_pending(),
        instants::dui_clock_now() + 11000.
    );
}

#[test]
fn the_picture_deadline_spans_passes_but_resets_for_a_new_step() {
    moments::dui_time_picture(true);
    instants::dui_clock_advance(9999.);
    instants::dui_clock_changed();
    let id = bindings::dui_task_add(true, 2., 2., true, false, false, false, false, false, false);
    assert!(instants::dui_focus_schedule(1));
    for recurring in [512, 64, 512] {
        bindings::dui_task_pass(recurring, 8192);
        assert_eq!(bindings::next(), bindings::Next::Blocked);
        assert_eq!(instants::dui_clock_now(), 10000.);
        assert_eq!(bindings::dui_task_count(), 2);
        assert!(moments::settlement().is_none());
        assert!(moments::dui_time_beyond());
    }
    moments::dui_time_reset(true);
    assert_eq!(bindings::next(), bindings::Next::Blocked);
    assert_eq!(instants::dui_clock_now(), 10000.);
    moments::dui_time_reset(false);
    assert!(!moments::dui_time_beyond());
    assert_eq!(bindings::next(), bindings::Next::Callback(id));
}

#[test]
fn a_quiet_gap_keeps_the_whole_window_after_settlement() {
    moments::dui_time_picture(true);
    let id = bindings::dui_task_add(
        true, 10500., 2., true, false, false, false, false, false, false,
    );
    assert_eq!(bindings::next(), bindings::Next::Quiet);
    moments::dui_time_settle(0.);
    assert_eq!(bindings::next(), bindings::Next::Callback(id));
    assert!(!moments::dui_time_beyond());
}

#[test]
fn an_opening_message_after_settlement_can_reach_its_own_quiet_state() {
    moments::dui_time_picture(true);
    moments::dui_time_settle(1000.);
    instants::dui_clock_advance(11400.);
    moments::dui_time_reset(true);
    instants::dui_clock_changed();
    let id = bindings::dui_task_add(true, 300., 2., true, true, false, true, false, false, false);
    assert_eq!(bindings::next(), bindings::Next::Callback(id));
    assert_eq!(moments::picture_deadline(), 21400.);
}
