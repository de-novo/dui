use dui_core::source_model as m;
use dui_lang_typescript::extract;
use std::fs;
use std::path::Path;

fn write(path: &Path, text: &str) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("parent");
    }
    fs::write(path, text).expect("write");
}

fn package(root: &Path, name: &str, version: &str) {
    write(
        &root.join("node_modules").join(name).join("package.json"),
        &format!(r#"{{"name":"{name}","version":"{version}"}}"#),
    );
}

const SOURCE: &str = r#"import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { createCanvas, type Canvas2DViewState } from "@de-novo/canvas/2d";

const minZoom = 0.02;
const maxZoom = 3;
const clampZoom = (zoom: number) => Math.min(maxZoom, Math.max(minZoom, zoom));

type Bounds = { minX: number; minY: number; maxX: number; maxY: number };
type Pad = { left: number; right: number; top: number; bottom: number };

function viewportOf(runtime: any): { width: number; height: number } {
  const rect = runtime.canvas.getBoundingClientRect();
  return { width: Math.max(1, rect.width), height: Math.max(1, rect.height) };
}

function fitView(runtime: any, bounds: Bounds, padding: Pad): Canvas2DViewState {
  const viewport = viewportOf(runtime);
  const contentWidth = Math.max(1, bounds.maxX - bounds.minX);
  const contentHeight = Math.max(1, bounds.maxY - bounds.minY);
  const availableWidth = Math.max(1, viewport.width - padding.left - padding.right);
  const availableHeight = Math.max(1, viewport.height - padding.top - padding.bottom);
  const zoom = clampZoom(Math.min(availableWidth / contentWidth, availableHeight / contentHeight));
  const centreX = padding.left + availableWidth / 2;
  const centreY = padding.top + availableHeight / 2;
  return {
    offset: [centreX - ((bounds.minX + bounds.maxX) / 2) * zoom, centreY - ((bounds.minY + bounds.maxY) / 2) * zoom],
    zoom,
  };
}

export default function MapSurface({ railInset, nodes }: { railInset: number; nodes: any[] }) {
  const stageRef = useRef<HTMLDivElement>(null);
  const edgeRef = useRef<SVGSVGElement>(null);
  const cardRef = useRef<HTMLDivElement>(null);
  const runtimeRef = useRef<any>(null);

  const applyView = useCallback((view: Canvas2DViewState) => {
    const cssTransform = `translate(${view.offset[0]}px, ${view.offset[1]}px) scale(${view.zoom})`;
    for (const ref of [edgeRef]) {
      if (ref.current) ref.current.style.transform = cssTransform;
    }
    if (cardRef.current) cardRef.current.style.transform = cssTransform;
  }, []);

  useEffect(() => {
    const stage = stageRef.current;
    if (!stage) return;
    const runtime = createCanvas(stage, { scene: { id: "x", mode: "2d", background: "transparent", layers: [] }, renderer: "canvas2d" });
    runtimeRef.current = runtime;
    return () => runtime.destroy();
  }, []);

  const padding = useMemo(
    () => ({ left: railInset + 18, right: 18, top: 66, bottom: 18 }),
    [railInset],
  );
  const sceneBounds = useMemo(() => {
    let minX = Infinity;
    let minY = Infinity;
    let maxX = -Infinity;
    let maxY = -Infinity;
    for (const node of nodes) {
      minX = Math.min(minX, node.x);
      minY = Math.min(minY, node.y);
      maxX = Math.max(maxX, node.x + 100);
      maxY = Math.max(maxY, node.y + 80);
    }
    return { minX, minY, maxX, maxY };
  }, [nodes]);

  const fitNow = useCallback(() => {
    const runtime = runtimeRef.current;
    if (!runtime) return;
    const next = fitView(runtime, sceneBounds, padding);
    runtime.current.setViewState(next);
  }, [sceneBounds, padding]);

  useEffect(() => {
    fitNow();
  }, [fitNow]);

  return (
    <div className="map-root">
      <div ref={stageRef} className="map-stage">
        <svg ref={edgeRef} className="edge-layer" />
        <div ref={cardRef} className="card-plane">
          <div className="card">card</div>
        </div>
      </div>
    </div>
  );
}
"#;

fn extract_source(versioned: &[(&str, &str)], source: &str) -> m::SourceModel {
    let dir = tempfile::tempdir().expect("project");
    write(&dir.path().join("App.tsx"), source);
    for (name, version) in versioned {
        package(dir.path(), name, version);
    }
    extract(dir.path(), Path::new("App.tsx")).expect("extract")
}

fn find_by_class<'n>(node: &'n m::Node, class: &str, out: &mut Vec<&'n m::Element>) {
    match node {
        m::Node::Element(element) => {
            let has = element
                .props
                .get("className")
                .is_some_and(|v| matches!(v, m::Expr::Literal { value } if value.as_str().is_some_and(|s| s.split_whitespace().any(|c| c == class))));
            if has {
                out.push(element);
            }
            for child in &element.children {
                find_by_class(child, class, out);
            }
        }
        m::Node::Fragment(fragment) => {
            for child in &fragment.children {
                find_by_class(child, class, out);
            }
        }
        m::Node::Branch(branch) => {
            for arm in &branch.arms {
                for child in &arm.children {
                    find_by_class(child, class, out);
                }
            }
        }
        m::Node::List(list) => {
            for child in &list.children {
                find_by_class(child, class, out);
            }
        }
        _ => {}
    }
}

fn transform_of(element: &m::Element) -> Option<m::Expr> {
    match element.props.get("style") {
        Some(m::Expr::Object { properties }) => properties.get("transform").cloned(),
        _ => None,
    }
}

#[test]
fn canvas_view_transform_reaches_edge_and_card_layers() {
    let model = extract_source(&[("@de-novo/canvas", "0.2.0")], SOURCE);
    let mut edges = Vec::new();
    let mut cards = Vec::new();
    let mut stage = Vec::new();
    for component in &model.components {
        find_by_class(&component.root, "edge-layer", &mut edges);
        find_by_class(&component.root, "card-plane", &mut cards);
        find_by_class(&component.root, "map-stage", &mut stage);
    }
    assert_eq!(edges.len(), 1, "edge layer");
    assert_eq!(cards.len(), 1, "card plane");
    let edge_transform = transform_of(edges[0]).expect("edge transform written");
    let card_transform = transform_of(cards[0]).expect("card transform written");
    assert!(!matches!(edge_transform, m::Expr::Opaque { .. }));
    assert!(!matches!(card_transform, m::Expr::Opaque { .. }));
    assert!(
        stage
            .first()
            .is_none_or(|element| transform_of(element).is_none()),
        "stage itself is not transformed"
    );
}

#[test]
fn unknown_canvas_version_leaves_layers_untouched() {
    let model = extract_source(&[("@de-novo/canvas", "1.4.0")], SOURCE);
    let mut cards = Vec::new();
    for component in &model.components {
        find_by_class(&component.root, "card-plane", &mut cards);
    }
    assert_eq!(cards.len(), 1);
    assert!(
        transform_of(cards[0]).is_none(),
        "no transform outside the rule range"
    );
}

#[test]
fn missing_canvas_package_leaves_layers_untouched() {
    let model = extract_source(&[], SOURCE);
    let mut cards = Vec::new();
    for component in &model.components {
        find_by_class(&component.root, "card-plane", &mut cards);
    }
    assert_eq!(cards.len(), 1);
    assert!(transform_of(cards[0]).is_none());
}

#[test]
fn canvas_fit_compile_bisect() {
    for (label, body) in [
        ("trivial", "return { offset: [1, 2], zoom: 1 };"),
        (
            "viewport-only",
            "const viewport = viewportOf(runtime); return { offset: [viewport.width, viewport.height], zoom: 1 };",
        ),
        (
            "no-viewportof",
            "const rect = runtime.canvas.getBoundingClientRect(); return { offset: [rect.width, rect.height], zoom: 1 };",
        ),
        (
            "arith",
            "const viewport = viewportOf(runtime); const w = Math.max(1, viewport.width - padding.left); return { offset: [w - ((bounds.minX + bounds.maxX) / 2)], zoom: 1 };",
        ),
    ] {
        let source = SOURCE.replace(
            "const viewport = viewportOf(runtime);\n  const contentWidth = Math.max(1, bounds.maxX - bounds.minX);\n  const contentHeight = Math.max(1, bounds.maxY - bounds.minY);\n  const availableWidth = Math.max(1, viewport.width - padding.left - padding.right);\n  const availableHeight = Math.max(1, viewport.height - padding.top - padding.bottom);\n  const zoom = clampZoom(Math.min(availableWidth / contentWidth, availableHeight / contentHeight));\n  const centreX = padding.left + availableWidth / 2;\n  const centreY = padding.top + availableHeight / 2;\n  return {\n    offset: [centreX - ((bounds.minX + bounds.maxX) / 2) * zoom, centreY - ((bounds.minY + bounds.maxY) / 2) * zoom],\n    zoom,\n  };",
            body,
        );
        assert!(source.contains(body), "replacement applied for {label}");
        let model = extract_source(&[("@de-novo/canvas", "0.2.0")], &source);
        let mut cards = Vec::new();
        for component in &model.components {
            find_by_class(&component.root, "card-plane", &mut cards);
        }
        let written = cards
            .first()
            .and_then(|element| transform_of(element))
            .is_some();
        eprintln!("bisect {label}: transform written = {written}");
    }
}

#[test]
fn canvas_fit_compile_probe_literals() {
    let source = SOURCE.replace(
        "const next = fitView(runtime, sceneBounds, padding);",
        "const next = fitView(runtime, { minX: 0, minY: 0, maxX: 100, maxY: 100 }, { left: 1, right: 1, top: 1, bottom: 1 });",
    );
    assert!(source.contains("maxX: 100"));
    let model = extract_source(&[("@de-novo/canvas", "0.2.0")], &source);
    let mut cards = Vec::new();
    for component in &model.components {
        find_by_class(&component.root, "card-plane", &mut cards);
    }
    let written = cards
        .first()
        .and_then(|element| transform_of(element))
        .is_some();
    eprintln!("probe literal-args: transform written = {written}");
}

fn expand_component(
    model: &m::SourceModel,
    component: &str,
    width: f64,
    height: f64,
) -> dui_expand::ExpandedModel {
    dui_expand::expand_model(
        model,
        &dui_expand::ExpandOptions {
            component: component.into(),
            values: dui_expand::input_values(
                &serde_json::json!({"states":{"default":{"slots":{}}}}),
                None,
            )
            .expect("inputs"),
            viewport: Some(dui_expand::Viewport {
                width,
                height: Some(height),
                initial_font_size: 16.0,
                color_scheme: None,
                media: dui_expand::MediaEnvironment::default(),
            }),
            root_font_size: None,
            settled_execution: false,
            proven_container_inline_sizes: Default::default(),
        },
    )
    .expect("expansion")
}

fn find_transform(node: &m::Node, class: &str) -> Option<(f64, f64, f64)> {
    let mut found = Vec::new();
    find_by_class(node, class, &mut found);
    let element = found.first()?;
    let decl = element
        .style
        .iter()
        .find(|decl| matches!(&decl.property, m::StyleProperty::Transform))?;
    let m::StyleValue::Transforms { operations } = &decl.value else {
        return None;
    };
    let mut x = None;
    let mut zoom = None;
    for operation in operations {
        match operation {
            m::TransformOperation::Translate(translate) => {
                x = Some((translate.translate.x.value, translate.translate.y.value));
            }
            m::TransformOperation::Scale(scale) => {
                zoom = Some(scale.scale.x);
            }
            _ => {}
        }
    }
    Some((x?.0, x?.1, zoom?))
}

fn expanded_root(expanded: &dui_expand::ExpandedModel) -> &m::Node {
    &expanded
        .model
        .components
        .iter()
        .find(|component| component.id == expanded.report.component)
        .or_else(|| expanded.model.components.first())
        .expect("component")
        .root
}

fn expand_fixture(width: f64, height: f64) -> (m::SourceModel, dui_expand::ExpandedModel) {
    let source = SOURCE.replace(
        "const next = fitView(runtime, sceneBounds, padding);",
        "const next = fitView(runtime, { minX: 0, minY: 0, maxX: 1000, maxY: 800 }, { left: 228, right: 18, top: 66, bottom: 18 });",
    );
    let model = extract_source(&[("@de-novo/canvas", "0.2.0")], &source);
    let component = model.components[0].id.clone();
    let expanded = expand_component(&model, &component, width, height);
    (model, expanded)
}

#[test]
fn expansion_evaluates_camera_fit_for_known_viewports() {
    // width 1440, height 920: availW = 1440-246 = 1194, availH = 920-84 = 836
    // zoom = min(1194/1000, 836/800) = min(1.194, 1.045) = 1.045
    let (_, expanded) = expand_fixture(1440.0, 920.0);
    let root = expanded_root(&expanded);
    let (x, y, zoom) = find_transform(root, "card-plane").expect("card transform");
    assert!((zoom - 1.045).abs() < 0.001, "zoom {zoom}");
    let expect_x = 228.0 + 1194.0 / 2.0 - 500.0 * zoom;
    let expect_y = 66.0 + 836.0 / 2.0 - 400.0 * zoom;
    assert!((x - expect_x).abs() < 0.01, "x {x} vs {expect_x}");
    assert!((y - expect_y).abs() < 0.01, "y {y} vs {expect_y}");
    let edge = find_transform(root, "edge-layer").expect("edge transform");
    assert_eq!(
        edge,
        (x, y, zoom),
        "edge and card layers share the view transform"
    );
}

#[test]
fn expansion_clamps_zoom_at_the_project_limits() {
    let (_, expanded) = expand_fixture(100.0, 100.0);
    let (_, _, zoom) =
        find_transform(expanded_root(&expanded), "card-plane").expect("card transform");
    assert!((zoom - 0.02).abs() < 0.0001, "lower clamp, got {zoom}");
    let (_, expanded) = expand_fixture(20000.0, 20000.0);
    let (_, _, zoom) =
        find_transform(expanded_root(&expanded), "card-plane").expect("card transform");
    assert!((zoom - 3.0).abs() < 0.0001, "upper clamp, got {zoom}");
}

#[test]
fn real_shaped_fit_with_cast_and_early_return() {
    let shaped = SOURCE
        .replace("    zoom,\n  };", "    zoom,\n  } as Canvas2DViewState;")
        .replace(
            "const sceneBounds = useMemo(() => {\n    let minX",
            "const sceneBounds = useMemo(() => {\n    if (!nodes.length) return { minX: 0, minY: 0, maxX: 1, maxY: 1 };\n    let minX",
        );
    assert!(shaped.contains("as Canvas2DViewState"));
    let model = extract_source(&[("@de-novo/canvas", "0.2.0")], &shaped);
    let mut cards = Vec::new();
    for component in &model.components {
        find_by_class(&component.root, "card-plane", &mut cards);
    }
    let written = cards
        .first()
        .and_then(|element| transform_of(element))
        .is_some();
    assert!(written, "real-shaped fit compiles");
}
