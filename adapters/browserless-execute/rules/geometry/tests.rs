use super::{replay::*, *};

#[test]
fn a_visual_transform_is_different_from_a_pure_translation() {
    for text in [
        "",
        "translate(4px,6px)",
        "matrix(1,0,0,1,10,20)",
        "matrix(0x1,-0.0,1e-10,1)",
        "matrix(1,2)",
    ] {
        utf16::write(text);
        assert!(!dui_geometry_visual(), "{text}");
    }
    for text in [
        "MaTrIx(1,0.1,0,1)",
        "matrix(2,0,0,1,20,1)",
        "matrix3d(",
        "rotate(10deg)",
        "skew(0)",
        "SCALE(1)",
        "perspective(2px)",
    ] {
        utf16::write(text);
        assert!(dui_geometry_visual(), "{text}");
    }
}

#[test]
fn missing_dimensions_are_neither_fragments_nor_origin_proofs() {
    assert_eq!(dui_geometry_fragments(false, true, false), EMPTY);
    assert_eq!(dui_geometry_fragments(false, false, false), UNKNOWN);
    assert_eq!(dui_geometry_fragments(false, true, true), UNKNOWN);
    assert_eq!(dui_geometry_fragments(true, true, false), UNKNOWN);
    assert_eq!(dui_geometry_list(true, true), EMPTY);
    assert_eq!(dui_geometry_list(false, true), INLINE);
    assert_eq!(
        dui_geometry_rect(false, false, false, false, true, 12., 3.),
        SIZE
    );
    assert_eq!(
        dui_geometry_rect(false, true, false, true, true, 12., 3.),
        UNKNOWN
    );
    for unknown in [f64::NAN, -1., f64::INFINITY] {
        assert_eq!(
            dui_geometry_rect(false, false, false, true, true, unknown, 3.),
            UNKNOWN
        );
    }
    assert_eq!(
        dui_geometry_rect(true, true, true, true, true, 12., 3.),
        UNKNOWN
    );
    assert_eq!(
        dui_geometry_rect(true, false, false, false, true, 12., 3.),
        UNKNOWN
    );
    assert_eq!(
        dui_geometry_rect(true, true, false, true, true, 12., 3.),
        VISUAL
    );
    assert_eq!(
        dui_geometry_rect(true, false, true, true, true, 12., 3.),
        LAYOUT
    );
    assert_eq!(dui_geometry_origin(20., 3., 5.), 12.);
}

#[test]
fn metric_proofs_are_axis_specific() {
    let codes = std::collections::BTreeMap::from_iter(CODES.iter().copied());
    assert_eq!(codes["WRITES"], 32);
    assert_eq!(codes.len(), CODES.len());
    assert_eq!(OUT_OF_FLOW.len(), 2);
    assert_eq!(
        NUMBERS
            .iter()
            .enumerate()
            .map(|(index, _)| dui_geometry_kind(index))
            .collect::<Vec<_>>(),
        [
            CLIENT,
            CLIENT | TALL,
            0,
            0,
            OFFSET,
            OFFSET,
            0,
            0,
            SCROLL,
            SCROLL | TALL
        ]
    );
    let number = |kind, root, standards, detached| {
        dui_geometry_value(kind, root, standards, detached, f64::NAN, 390., 844.)
    };
    assert_eq!(number(CLIENT, true, true, false), 390.);
    assert_eq!(number(CLIENT | TALL, true, true, false), 844.);
    assert!(number(CLIENT, true, false, false).is_nan());
    assert!(number(OFFSET, true, true, false).is_nan());
    assert_eq!(number(OFFSET, false, false, true), 0.);
    assert!(number(SCROLL, true, true, true).is_nan());
}

#[test]
fn rechecks_require_the_same_aligned_read() {
    for mask in 0u8..8 {
        assert_eq!(
            dui_geometry_recheck(mask & 1 != 0, mask & 2 != 0, mask & 4 != 0),
            mask == 7,
        );
    }
}

#[test]
fn only_live_flow_siblings_can_request_a_fresh_box() {
    let sibling = dui_geometry_sibling;
    assert_eq!(sibling(false, true, false, false, false, true), 0);
    assert_eq!(sibling(true, false, false, false, false, true), 0);
    assert_eq!(sibling(true, true, false, false, false, false), 0);
    assert_eq!(sibling(true, true, true, true, false, true), 0);
    assert_eq!(sibling(true, true, true, false, true, true), 0);
    assert_eq!(sibling(true, true, true, false, false, false), CONFIRM);
    assert_eq!(sibling(true, true, false, false, false, true), READ);
    for (position, flow) in [
        ("absolute", false),
        ("fixed", false),
        ("sticky", true),
        ("relative", true),
        ("", true),
        ("fixed-offset", true),
    ] {
        utf16::write(position);
        assert_eq!(dui_geometry_in_flow(), flow);
    }
    let accept = dui_geometry_flow_box;
    assert!(!accept(false, false, false, false));
    assert!(!accept(true, false, true, true));
    assert!(!accept(true, true, false, true));
    assert!(accept(true, true, true, false));
    assert!(accept(true, false, false, true));
}

#[test]
fn recovered_paths_share_one_budget_and_need_a_new_read() {
    let schedule = |count, recheck| {
        dui_geometry_schedule(true, false, true, true, false, recheck, true, false, count)
    };
    assert_eq!(schedule(0, false), 0);
    assert!(!dui_geometry_measured(0, true, true));
    assert!(!dui_geometry_measured(READ, false, true));
    assert!(dui_geometry_measured(READ | CONFIRM, false, true));
    assert!(dui_geometry_measured(READ, true, false));
    assert_eq!(schedule(0, false), 0);
    assert!(dui_geometry_measured(READ, true, true));
    assert_eq!(schedule(255, false), RETRY | READ);
    assert_eq!(schedule(255, true), RETRY | READ | CONFIRM);
    assert_eq!(schedule(256, false), 0);
    assert_eq!(
        dui_geometry_schedule(true, false, true, true, true, true, true, true, 256),
        READ | CONFIRM
    );
    assert_eq!(
        dui_geometry_schedule(true, true, true, true, true, true, true, true, 256),
        0
    );
    let metric = |length, tracked, scheduled| {
        dui_geometry_metric(
            OFFSET, true, false, false, true, false, false, length, tracked, scheduled, 256,
        )
    };
    assert_eq!(metric(512, true, true), READ | RETRY);
    assert_eq!(metric(513, true, true), 0);
    assert_eq!(metric(512, false, true), 0);
    assert_eq!(metric(512, true, false), 0);
}

#[test]
fn a_prewrite_box_is_limited_to_its_ordinal_path_and_digest() {
    let pick = |count, unknown| dui_geometry_prewrite(count, 4., unknown, true, true, true, true);
    assert_eq!(
        [1, 2, 3, 4, 5].map(|n| pick(n, false)),
        [SAME, PREVIOUS, FIRST, COMPANION, SAME]
    );
    assert_eq!(pick(3, true), ABSENT);
    assert_eq!(
        dui_geometry_prewrite(3, 4., false, false, false, true, true),
        SAME
    );
    assert!(!dui_geometry_replay(true, true, false, true));
    assert!(!dui_geometry_replay(true, false, true, true));
    assert!(!dui_geometry_replay(true, false, false, false));
    assert_eq!(dui_geometry_proof(true, false, false, false, false), RETRY);
    assert_eq!(dui_geometry_proof(true, true, false, false, false), 0);
    assert_eq!(dui_geometry_proof(true, false, true, false, true), 0);
    assert_eq!(dui_geometry_proof(false, false, true, true, true), CONFIRM);
}

#[test]
fn rejected_text_and_live_deliveries_have_priority_over_fresh_measurements() {
    let source = |failed, text, delivery, flow, capturing| {
        replay::dui_geometry_source(failed, text, delivery, flow, true, true, capturing)
    };
    assert_eq!(source(true, true, true, true, false), NO_TEXT);
    assert_eq!(source(false, true, true, true, false), PROBE_TEXT);
    assert_eq!(source(false, false, true, false, false), DIRECT);
    assert_eq!(source(false, false, false, true, false), DIRECT);
    assert_eq!(source(false, false, false, false, false), CURRENT);
    assert_eq!(source(false, false, false, false, true), CHECK);
}

#[test]
fn size_reads_distinguish_root_client_and_scroll_extents() {
    use replay::dui_geometry_access as access;
    assert_eq!(access(CLIENT, true, true), ROOT_CLIENT);
    assert_eq!(access(CLIENT, true, false), 0);
    assert_eq!(
        access(CLIENT | TALL, false, false),
        LOOKUP_SIZE | READ_CLIENT
    );
    assert_eq!(access(OFFSET, false, false), LOOKUP_SIZE);
    assert_eq!(access(SCROLL, true, true), ROOT_SCROLL);
    assert_eq!(access(SCROLL, false, false), 0);
}

#[test]
fn a_prewrite_read_needs_the_same_property_and_preceding_failure() {
    use replay::{dui_geometry_sample_bytes as fits, dui_geometry_write_matches as same};
    assert!(same(true, 8., 8., -1., -1.));
    assert!(!same(false, 8., 8., -1., -1.));
    assert!(!same(true, 8., 9., 7., 7.));
    assert!(!same(true, 8., 8., 7., -1.));
    assert!(!same(true, 8., 8., -1., f64::NAN));
    assert!(fits(1_048_576.));
    assert!(!fits(1_048_577.));
    assert!(!fits(f64::NAN));
}

#[test]
fn only_a_connected_replay_target_is_measured_in_the_current_document() {
    assert!(dui_geometry_target(true, false));
    assert!(!dui_geometry_target(true, true));
    assert!(!dui_geometry_target(false, false));
}

#[test]
fn a_settled_box_answers_a_target_only_after_the_last_recorded_read() {
    assert!(dui_geometry_settled(true, 9, 9));
    assert!(!dui_geometry_settled(true, 8, 9));
    assert!(!dui_geometry_settled(true, 0, 0));
    assert!(!dui_geometry_settled(false, 9, 9));
}

#[test]
fn text_evidence_never_borrows_a_previous_box_or_size() {
    let plan = |source, text, told| dui_geometry_text_plan(source, text, true, told, false);
    assert_eq!(
        dui_geometry_text_plan(CHECK, true, false, true, false),
        KEEP_OPEN
    );
    assert_eq!(
        dui_geometry_text_plan(CHECK, true, true, true, true),
        KEEP_OPEN
    );
    let finish = dui_geometry_text_result;
    assert_eq!(plan(NO_TEXT, true, true), CLEAR_STORED);
    for source in [DIRECT, CURRENT, CHECK] {
        assert_eq!(plan(source, false, true), 0);
        assert_eq!(plan(source, true, false), KEEP_OPEN);
    }
    for source in [DIRECT, CURRENT] {
        assert_eq!(plan(source, true, true), KEEP_OPEN);
    }
    assert_eq!(plan(PROBE_TEXT, false, false), CLEAR_STORED | RECORD_TEXT);
    let first = plan(CHECK, true, true);
    assert_eq!(first, CLEAR_STORED | READ_TEXT | KEEP_OPEN | CHECK_FRESH);
    let scheduled = plan(PROBE_TEXT, true, false);
    assert_eq!(scheduled, (first & !CHECK_FRESH) | RECORD_TEXT);
    for p in [first, scheduled] {
        assert_eq!(finish(p, false, false), p);
        let recorded = CLEAR_STORED | READ_TEXT | RECORD_TEXT;
        assert_eq!(finish(p, true, true), recorded);
        assert_eq!(finish(p, true, false), recorded | HASH_TEXT);
    }
}
