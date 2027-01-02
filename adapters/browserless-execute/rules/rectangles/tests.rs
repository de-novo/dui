use super::*;

#[test]
fn worker_codes_cover_the_shared_limits_and_all_equivalence_decisions() {
    let codes: BTreeMap<_, _> = CODES.iter().copied().collect();
    assert_eq!(codes["SIBLING_LIMIT"], 256);
    assert_eq!(codes["SIBLING_LIMIT"], SIBLING_LIMIT);
    assert_eq!(codes["NORMAL_LAYOUTS"] as usize * 2, wire::COMPACT_LAYOUTS);
    let names: BTreeMap<_, _> = equivalence::CODES.iter().copied().collect();
    assert_eq!(names.len(), equivalence::CODES.len());
    assert_eq!(
        ["DISCARD", "RETAIN", "INVALIDATE", "CLASSES", "TIMING"].map(|name| names[name]),
        [0, 1, 2, 3, 4]
    );
}

#[test]
fn each_limit_includes_its_exact_boundary() {
    assert_eq!(dui_layout_source(ELEMENTS, HTML_UNITS, wire::FRAME), ACCEPT);
    assert_eq!(dui_layout_source(ELEMENTS + 1, 0, 0), ELEMENT_LIMIT);
    assert_eq!(dui_layout_source(ELEMENTS, HTML_UNITS + 1, 0), HTML_LIMIT);
    assert_eq!(dui_layout_source(0, 0, wire::FRAME + 1), BYTE_LIMIT);
    assert_eq!(dui_layout_frame(wire::FRAME), ACCEPT);
    assert_eq!(dui_layout_frame(wire::FRAME + 1), COMPRESS);
    assert_eq!(dui_layout_frame(wire::DECODED), COMPRESS);
    assert_eq!(dui_layout_frame(wire::DECODED + 1), BYTE_LIMIT);
    assert!(!dui_layout_reply(0));
    assert!(dui_layout_reply(wire::REPLY));
    assert!(!dui_layout_reply(wire::REPLY + 1));
    assert_eq!(wire::BUDGET, 14);
    assert_eq!(wire::MAX_FRAMES, 13);
    assert_eq!(wire::TEXTS, super::super::readback::TEXT_LIMIT);
    assert_eq!(reasons()[&ELEMENT_LIMIT], "delivery-element-limit");
    assert_eq!(purposes()["intersection"], INTERSECTION);
    for _ in 0..128 {
        assert!(dui_layout_attempt());
    }
    assert!(!dui_layout_attempt());
    assert!(!dui_layout_attempt());
}

#[test]
fn restored_digests_win_even_after_exhaustion_but_never_from_counts_alone() {
    for (compact, sampling, limit) in [(false, true, 4), (false, false, 6), (true, false, 12)] {
        let plan = dui_layout_plan(RECTANGLE, true, compact, sampling, limit);
        assert_eq!(dui_layout_action(RECTANGLE, plan, 20, limit, true), CACHED);
        assert_eq!(
            dui_layout_action(RECTANGLE, plan, 20, limit, false),
            LIMITED
        );
        assert!(dui_layout_skip(plan, false, false));
        assert!(!dui_layout_skip(plan, true, false));
        assert!(!dui_layout_skip(plan, false, true));
        let last = dui_layout_plan(RECTANGLE, true, compact, sampling, limit - 1);
        assert_eq!(
            dui_layout_action(RECTANGLE, last, wire::COMPACT, limit - 1, false),
            NEW_LAYOUT
        );
    }
    let plan = dui_layout_plan(CLIENT, true, true, false, 6);
    assert_ne!(plan & SHARED_CLIENT, 0);
    assert_eq!(
        dui_layout_action(CLIENT, plan, wire::COMPACT + 1, 6, false),
        LIMITED
    );
    assert_eq!(dui_layout_action(EXTENT, FULL, 2, 6, false), STOP);
    assert_eq!(
        dui_layout_action(RECTANGLE, 0, wire::DECODED + 1, 1, true),
        STOP
    );
}

#[test]
fn delivery_never_turns_a_width_or_stale_box_into_full_evidence() {
    let choose = dui_layout_delivery;
    assert_eq!(choose(SHARED_CLIENT, false, false, false), CLIENT_SAMPLE);
    assert_eq!(choose(OBSERVE, false, false, true), RECENT_SAMPLE);
    assert_eq!(choose(OBSERVE, true, false, false), NONE);
    assert_eq!(choose(SHARED_CLIENT, true, true, false), NONE);
    assert_eq!(choose(FULL, false, true, false), REQUEST_SAMPLE);
    assert_eq!(choose(FULL, false, true, true), NONE);
    assert_eq!(choose(RETRY, false, false, false), NONE);

    let accept = dui_layout_sample;
    assert!(accept(CLIENT_SAMPLE, false, true, true));
    assert!(!accept(CLIENT_SAMPLE, true, false, true));
    assert!(!accept(CLIENT_SAMPLE, true, true, false));
    for source in [RECENT_SAMPLE, REQUEST_SAMPLE] {
        assert!(accept(source, true, false, false));
        assert!(!accept(source, false, false, true));
        assert!(!accept(source, true, true, true));
    }
    assert!(!accept(NONE, true, false, true));

    assert_eq!(dui_layout_retain(SIBLINGS, false), KEEP_SIBLINGS);
    assert_eq!(dui_layout_retain(INTERSECTION, false), KEEP_SWEEP);
    assert_eq!(
        dui_layout_retain(INTERSECTION, true),
        KEEP_SWEEP | KEEP_EQUIVALENT
    );
    assert_eq!(dui_layout_retain(EXTENT, true), KEEP_EQUIVALENT);
    assert_eq!(dui_layout_retain(EXTENT, false), 0);
    assert_eq!(dui_layout_retain(RECTANGLE, true), 0);
}

#[test]
fn samples_follow_the_pair_and_never_admit_an_unproven_rectangle() {
    assert!(dui_layout_sampling(true, true, false, 4., 4., true));
    assert!(!dui_layout_sampling(true, true, false, 5., 4., true));
    assert!(dui_layout_sampling(true, true, true, 5., 4., true));
    assert!(!dui_layout_sampling(false, true, true, 5., 4., true));
    assert!(!dui_layout_allowed(FLOW, true, true, false, false));
    assert!(dui_layout_allowed(FLOW, true, false, true, false));
    assert!(!dui_layout_allowed(RECTANGLE, true, false, true, false));
    assert!(!dui_layout_allowed(SIBLINGS, false, false, false, false));
    assert!(dui_layout_allowed(INTERSECTION, true, false, true, true));
    assert_eq!(
        dui_layout_metadata(INTERSECTION, true, true, false, true),
        INITIAL | PRIORITY
    );
    assert_eq!(
        dui_layout_answer(RECTANGLE, true, true, false, true, true, false),
        MISSING_BOX
    );
    assert_eq!(
        dui_layout_answer(RECTANGLE, true, false, false, false, false, false),
        NO_REPLY
    );
    assert_eq!(
        dui_layout_answer(CLIENT, false, true, false, true, true, false),
        BOX
    );
    assert_eq!(
        dui_layout_answer(EXTENT, false, true, true, false, false, false),
        NONE
    );
}

#[test]
fn only_flow_and_intersection_check_ancestors_after_a_miss() {
    for (name, purpose) in purposes() {
        let check = matches!(name, "flow" | "intersection");
        assert_eq!(
            history::dui_layout_start(purpose),
            if check { CHECK_SCROLL } else { MEASURE },
            "{name}"
        );
        assert_eq!(dui_layout_allowed(purpose, true, false, true, false), check);
    }
}

#[test]
fn an_exhausted_attempt_never_asks_the_host_to_walk_ancestors() {
    for _ in 1..ATTEMPTS {
        assert!(dui_layout_attempt());
    }
    assert_eq!(history::dui_layout_start(FLOW), CHECK_SCROLL);
    assert_eq!(history::dui_layout_start(INTERSECTION), STOP);
    assert_eq!(history::dui_layout_start(RECTANGLE), STOP);
}
