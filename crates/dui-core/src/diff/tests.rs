use super::*;

fn snap(
    path: &str,
    state: &str,
    width: u32,
    status: &str,
    reason: Option<&str>,
    image: Option<&str>,
    files: &[(&str, &str)],
) -> DiffCellSnapshot {
    DiffCellSnapshot {
        path: path.to_owned(),
        scenario: "default".to_owned(),
        state: state.to_owned(),
        width,
        locale: None,
        status: status.to_owned(),
        screen_status: None,
        reason: reason.map(str::to_owned),
        image: image.map(str::to_owned),
        cache_key: None,
        source_files: files
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect(),
        render_tree: Vec::new(),
    }
}

#[test]
fn identical_captures_produce_empty_diff() {
    let before = vec![
        snap(
            "/catalog",
            "s1",
            375,
            "verified",
            None,
            Some("aaa-375.png"),
            &[("Catalog.tsx", "h1")],
        ),
        snap(
            "/settings",
            "s2",
            1280,
            "verified",
            None,
            Some("bbb-1280.png"),
            &[("Settings.tsx", "h2")],
        ),
    ];
    let diff = diff_captures(&before, &before);
    assert_eq!(diff.summary.total_changed, 0);
    assert_eq!(diff.summary.unchanged, 2);
    assert!(diff.screens.is_empty());
}

#[test]
fn groups_changed_added_and_removed_cells_with_changed_files() {
    let before = vec![
        snap(
            "/catalog",
            "s1",
            375,
            "verified",
            None,
            Some("aaa-375.png"),
            &[("Catalog.tsx", "h1"), ("Shared.tsx", "s0")],
        ),
        snap(
            "/settings",
            "s2",
            375,
            "verified",
            None,
            Some("bbb-375.png"),
            &[("Settings.tsx", "h2"), ("Shared.tsx", "s0")],
        ),
        snap(
            "/legacy",
            "s3",
            375,
            "verified",
            None,
            Some("ccc-375.png"),
            &[("Legacy.tsx", "h3")],
        ),
    ];
    let after = vec![
        snap(
            "/catalog",
            "s1",
            375,
            "verified",
            None,
            Some("ddd-375.png"),
            &[("Catalog.tsx", "h1-updated"), ("Shared.tsx", "s0")],
        ),
        snap(
            "/settings",
            "s2",
            375,
            "verified",
            None,
            Some("bbb-375.png"),
            &[("Settings.tsx", "h2"), ("Shared.tsx", "s0")],
        ),
        snap(
            "/billing",
            "s4",
            1280,
            "verified",
            None,
            Some("eee-1280.png"),
            &[("Billing.tsx", "h4")],
        ),
    ];

    let diff = diff_captures(&before, &after);
    assert_eq!(diff.summary.added, 1);
    assert_eq!(diff.summary.removed, 1);
    assert_eq!(diff.summary.changed, 1);
    assert_eq!(diff.summary.unchanged, 1);
    assert_eq!(diff.summary.screens_affected, 3);
    let paths: Vec<&str> = diff.screens.iter().map(|s| s.path.as_str()).collect();
    assert_eq!(paths, vec!["/billing", "/catalog", "/legacy"]);
    let catalog = &diff.screens[1].cells[0];
    assert_eq!(catalog.kind, CellDiffKind::Changed);
    assert_eq!(catalog.changed_files, vec!["Catalog.tsx"]);
    assert!(catalog.supports_pixel_diff());
}

#[test]
fn unrenderable_or_unverified_cells_report_status_change_without_pixel_diff() {
    let before = vec![snap(
        "/checkout",
        "s1",
        375,
        "verified",
        None,
        Some("aaa-375.png"),
        &[("Checkout.tsx", "h1")],
    )];
    let after = vec![snap(
        "/checkout",
        "s1",
        375,
        "unrenderable",
        Some("no-render-env"),
        None,
        &[("Checkout.tsx", "h1")],
    )];

    let diff = diff_captures(&before, &after);
    assert_eq!(diff.summary.changed, 1);
    let entry = &diff.screens[0].cells[0];
    assert!(!entry.supports_pixel_diff());
    let sc = entry.status_change.as_ref().expect("status change");
    assert_eq!(sc.from, "verified");
    assert_eq!(sc.to, "unrenderable");
    assert_eq!(sc.to_reason.as_deref(), Some("no-render-env"));
}

#[test]
fn rgba_diff_computes_exact_changed_bounds_and_ratio() {
    let before = vec![
        10, 10, 10, 255, 10, 10, 10, 255, // row 0
        10, 10, 10, 255, 10, 10, 10, 255, // row 1
    ];
    let after = vec![
        10, 10, 10, 255, 200, 10, 10, 255, // pixel (1,0) changed
        10, 10, 10, 255, 10, 10, 10, 255, // row 1 unchanged
    ];
    let (metrics, overlay) = compute_rgba_diff(2, 2, &before, 2, 2, &after);
    assert_eq!(metrics.diff_pixels, 1);
    assert_eq!(metrics.total_pixels, 4);
    assert_eq!(metrics.diff_ratio, 0.25);
    assert_eq!(
        metrics.changed_bounds,
        Some(PixelBounds {
            x: 1,
            y: 0,
            width: 1,
            height: 1,
        })
    );
    // Pixel (1,0) alpha-blended with #EF803F (58% orange over 42% [200, 10, 10]).
    assert_eq!(&overlay[4..8], &[222, 78, 40, 255]);
}

#[test]
fn affected_files_propagates_changes_transitively_without_touching_unrelated_screens() {
    let graph = BTreeMap::from([
        ("Checkout.tsx".into(), vec!["Button.tsx".into()]),
        (
            "App.tsx".into(),
            vec!["Checkout.tsx".into(), "About.tsx".into()],
        ),
        ("About.tsx".into(), vec!["Footer.tsx".into()]),
    ]);
    let changed = BTreeSet::from(["Button.tsx".into()]);
    let affected = affected_files(&graph, &changed);
    assert!(affected.contains("Button.tsx"));
    assert!(affected.contains("Checkout.tsx"));
    assert!(affected.contains("App.tsx"));
    assert!(!affected.contains("About.tsx"));
    assert!(!affected.contains("Footer.tsx"));
}

fn render_node(
    id: &str,
    tag: &str,
    text: &str,
    rect: RenderRect,
    style: BTreeMap<String, String>,
) -> RenderNodeSnapshot {
    RenderNodeSnapshot {
        id: id.into(),
        tag: tag.into(),
        role: None,
        text: text.into(),
        rect,
        style,
        parent_id: None,
        box_model: None,
        attributes: BTreeMap::new(),
    }
}

#[test]
fn diff_render_trees_tracks_text_layout_style_added_removed_and_ignores_1px_jitter() {
    let before = vec![
        render_node(
            "h1#0",
            "h1",
            "Catalog",
            RenderRect {
                x: 16,
                y: 16,
                width: 200,
                height: 32,
            },
            BTreeMap::from([("color".into(), "rgb(0, 0, 0)".into())]),
        ),
        render_node(
            "button#0",
            "button",
            "Save",
            RenderRect {
                x: 16,
                y: 120,
                width: 80,
                height: 36,
            },
            BTreeMap::new(),
        ),
        render_node(
            "p#0",
            "p",
            "Stable copy",
            RenderRect {
                x: 16,
                y: 200,
                width: 300,
                height: 20,
            },
            BTreeMap::new(),
        ),
        render_node(
            "aside#0",
            "aside",
            "Old banner",
            RenderRect {
                x: 0,
                y: 0,
                width: 375,
                height: 40,
            },
            BTreeMap::new(),
        ),
    ];
    let after = vec![
        render_node(
            "h1#0",
            "h1",
            "Updated Catalog",
            RenderRect {
                x: 16,
                y: 16,
                width: 240,
                height: 32,
            },
            BTreeMap::from([("color".into(), "rgb(0, 0, 0)".into())]),
        ),
        render_node(
            "button#0",
            "button",
            "Save",
            RenderRect {
                x: 16,
                y: 144,
                width: 80,
                height: 36,
            },
            BTreeMap::new(),
        ),
        render_node(
            "p#0",
            "p",
            "Stable copy",
            // 1px subpixel jitter must be ignored.
            RenderRect {
                x: 16,
                y: 201,
                width: 300,
                height: 20,
            },
            BTreeMap::new(),
        ),
        render_node(
            "section#0",
            "section",
            "New promo",
            RenderRect {
                x: 16,
                y: 240,
                width: 300,
                height: 48,
            },
            BTreeMap::new(),
        ),
    ];
    let diff = diff_render_trees(&before, &after, true);
    assert_eq!(diff.text_changed, 1);
    assert_eq!(diff.layout_moved, 1);
    assert_eq!(diff.added, 1);
    assert_eq!(diff.removed, 1);
    assert_eq!(diff.style_changed, 0);
    assert!(!diff.visual_only);
    assert!(!diff.changes.iter().any(|c| c.id == "p#0"));

    // Identical render trees with differing PNG hashes flag visual_only=true.
    let visual_only = diff_render_trees(&before, &before, true);
    assert!(visual_only.visual_only);
    assert!(visual_only.changes.is_empty());
}

#[test]
fn render_node_snapshot_supports_legacy_json_and_box_model_round_trip() {
    let legacy = r#"{"id":"h1#0","tag":"h1","text":"Title","rect":{"x":0,"y":0,"width":100,"height":24},"style":{}}"#;
    let parsed: RenderNodeSnapshot = serde_json::from_str(legacy).expect("legacy snapshot parses");
    assert_eq!(parsed.parent_id, None);
    assert_eq!(parsed.box_model, None);
    assert!(parsed.attributes.is_empty());

    let enriched = RenderNodeSnapshot {
        parent_id: Some("main#0".into()),
        box_model: Some(BoxModel {
            margin: BoxSpacing {
                top: 0,
                right: 0,
                bottom: 16,
                left: 0,
            },
            padding: BoxSpacing {
                top: 8,
                right: 12,
                bottom: 8,
                left: 12,
            },
            border: BoxSpacing::default(),
            border_radius: Some("8px".into()),
            gap: Some("12px".into()),
        }),
        attributes: BTreeMap::from([("data-testid".into(), "hero-title".into())]),
        ..parsed
    };
    let encoded = serde_json::to_string(&enriched).expect("serialize enriched node");
    assert!(encoded.contains("\"boxModel\""));
    assert!(encoded.contains("\"parentId\":\"main#0\""));
    assert!(!encoded.contains("\"border\""));
    let decoded: RenderNodeSnapshot =
        serde_json::from_str(&encoded).expect("deserialize enriched node");
    assert_eq!(decoded, enriched);
}

#[test]
fn accesskit_elements_convert_to_render_tree_and_diff_cleanly() {
    let before_els = vec![
        serde_json::json!({
            "path": "[0, 1]",
            "role": "CheckBox",
            "label": "Primary alerts",
            "checked": false,
            "visible": true,
            "bounds": {"x": 16.0, "y": 48.0, "width": 160.0, "height": 24.0}
        }),
        serde_json::json!({
            "path": "[0, 2]",
            "role": "Button",
            "label": "Primary density: compact",
            "checked": null,
            "visible": true,
            "bounds": {"x": 16.0, "y": 84.0, "width": 180.0, "height": 32.0}
        }),
        serde_json::json!({
            "path": "[0, 3]",
            "role": "Label",
            "label": "Hidden",
            "visible": false,
            "bounds": {"x": 0.0, "y": 0.0, "width": 50.0, "height": 20.0}
        }),
    ];
    let after_els = vec![
        serde_json::json!({
            "path": "[0, 1]",
            "role": "CheckBox",
            "label": "Primary alerts",
            "checked": true,
            "visible": true,
            "bounds": {"x": 16.0, "y": 48.0, "width": 160.0, "height": 24.0}
        }),
        serde_json::json!({
            "path": "[0, 2]",
            "role": "Button",
            "label": "Primary density: expanded",
            "checked": null,
            "visible": true,
            "bounds": {"x": 16.0, "y": 84.0, "width": 200.0, "height": 32.0}
        }),
    ];

    let before = accesskit_elements_to_render_tree(&before_els);
    let after = accesskit_elements_to_render_tree(&after_els);
    assert_eq!(before.len(), 2);
    assert_eq!(before[0].tag, "checkbox");
    assert_eq!(before[1].tag, "button");
    assert_eq!(
        before[0].attributes.get("checked").map(String::as_str),
        Some("false")
    );

    let diff = diff_render_trees(&before, &after, true);
    assert_eq!(diff.text_changed, 1);
    assert_eq!(diff.changes[0].id, "button#0");
    assert_eq!(
        diff.changes[0].before_text.as_deref(),
        Some("Primary density: compact")
    );
    assert_eq!(
        diff.changes[0].after_text.as_deref(),
        Some("Primary density: expanded")
    );
}

#[test]
fn formats_diff_json_into_pr_ready_markdown_table() {
    let payload = serde_json::json!({
        "beforeBranch": "main",
        "afterBranch": "feat/auth",
        "summary": {"changed": 1, "added": 1, "removed": 0, "unchanged": 4},
        "screens": [{
            "path": "/dashboard",
            "cells": [{
                "width": 1280,
                "kind": "changed",
                "renderDiff": {
                    "changes": [{"summary": "h1 text \"Old\" -> \"New\""}]
                }
            }]
        }]
    });
    let md = format_diff_markdown(&payload);
    assert!(md.contains("## dui UI Diff Summary"));
    assert!(md.contains("`main` -> `feat/auth`"));
    assert!(md.contains("| `/dashboard` | `1280px` | `changed` | h1 text \"Old\" -> \"New\" |"));
}
