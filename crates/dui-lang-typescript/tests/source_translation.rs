use dui_core::source_model as m;
use dui_lang_typescript::{extract, extract_in_context, extract_with_css};
use std::fs;
use std::path::Path;

fn project() -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("temp project");
    fs::write(
        dir.path().join("style.css"),
        r#"section { --c:#921c36; --p:12px; }
em { --c:#16745c; --p:6px; }
.box { color: #333333; padding: 4px; }
.box.on { color: #921c36; padding: 12px; }
strong, em { color: var(--c); padding: var(--p); }
@media(min-width:700px) { .box { padding: 16px; } }
"#,
    )
    .expect("stylesheet");
    fs::write(
        dir.path().join("App.tsx"),
        r#"import "./style.css";
const flag = true;
const items = ["A", "B"];
const n = 7;
const labelProps = { label: "Spread" };
function Label({ label = "Default" }: { label?: string }) { return <strong>{label}</strong>; }
function Frame({ children }: { children?: any }) { return <article>{children}</article>; }
export default function App() {
  return <section className={"box " + (flag ? "on" : "")}>
    Count: {n} items
    {flag && <em>On</em>}
    {items.map((item) => <span key={item}>{item}</span>)}
    <Label {...labelProps} label="Override" />
    <Frame><strong>A</strong></Frame>
  </section>;
}
"#,
    )
    .expect("entry");
    dir
}

#[test]
fn source_stylesheets_and_static_bindings_are_preserved() {
    let dir = project();
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    assert!(
        model
            .diagnostics
            .iter()
            .all(|d| d.code != "unsupported-stylesheet")
    );
    let app = model
        .components
        .iter()
        .find(|component| component.name == "App")
        .expect("App");
    let m::Node::Element(root) = &app.root else {
        panic!("App root must remain an element")
    };
    assert!(
        root.style.iter().any(|declaration| {
            declaration.property == m::StyleProperty::PaddingTop
                && declaration.value
                    == m::StyleValue::Length {
                        value: 16.,
                        unit: m::LengthUnit::Px,
                    }
                && declaration
                    .when
                    .as_ref()
                    .and_then(|when| when.min_width.as_ref())
                    .is_some()
        }),
        "media-rule declarations must remain viewport-conditional: {:#?}",
        root.style
    );

    let list = root
        .children
        .iter()
        .find_map(|node| match node {
            m::Node::List(list) => Some(list),
            _ => None,
        })
        .expect("static list");
    assert_eq!(
        list.source,
        m::Expr::Literal {
            value: serde_json::json!(["A", "B"])
        }
    );
    assert!(matches!(list.key, Some(m::Expr::Item { .. })));

    let instance = root
        .children
        .iter()
        .find_map(|node| match node {
            m::Node::Instance(instance) if instance.component.ends_with("#Label") => Some(instance),
            _ => None,
        })
        .expect("Label instance");
    assert_eq!(
        instance.props.get("label"),
        Some(&m::Expr::Literal {
            value: serde_json::json!("Override")
        }),
        "ordered explicit props must override proven spread values"
    );

    let label = model
        .components
        .iter()
        .find(|component| component.name == "Label")
        .expect("Label");
    assert_eq!(
        label.slots[0].initial,
        Some(m::Expr::Literal {
            value: serde_json::json!("Default")
        })
    );
    let frame = model
        .components
        .iter()
        .find(|component| component.name == "Frame")
        .expect("Frame");
    assert_eq!(frame.slots[0].ty, m::TypeRef::Node);
}

#[test]
fn scoped_custom_properties_resolve_through_the_cascade() {
    let dir = project();
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    let app = model
        .components
        .iter()
        .find(|component| component.name == "App")
        .expect("App");
    fn find_tag<'a>(node: &'a m::Node, tag: &str) -> Option<&'a m::Element> {
        match node {
            m::Node::Element(element) if element.tag == tag => Some(element),
            m::Node::Element(element) => element
                .children
                .iter()
                .find_map(|child| find_tag(child, tag)),
            m::Node::Branch(branch) => branch
                .arms
                .iter()
                .flat_map(|arm| arm.children.iter())
                .find_map(|child| find_tag(child, tag)),
            _ => None,
        }
    }
    let em = find_tag(&app.root, "em").expect("em");
    assert!(
        em.style.iter().any(|declaration| {
            declaration.property == m::StyleProperty::Color
                && declaration.value
                    == m::StyleValue::Color {
                        value: "#16745c".into(),
                        css: None,
                    }
        }),
        "inner scoped variable must override the inherited value: {:#?}",
        em.style
    );
}

#[test]
fn unmodeled_variant_factories_do_not_guess_prop_defaults_or_styles() {
    let dir = tempfile::tempdir().expect("temp project");
    fs::write(
        dir.path().join("style.css"),
        r#".base { display: inline-flex; padding: 4px; }
.variant-default { background-color: #000000; color: #ffffff; }
.variant-outline { background-color: #ffffff; color: #000000; border-width: 1px; }
.size-default { height: 36px; }
"#,
    )
    .expect("stylesheet");
    fs::write(
        dir.path().join("App.tsx"),
        r#"import "./style.css";
const buttonVariants = cva("base", {
  variants: {
    variant: { default: "variant-default", outline: "variant-outline" },
    size: { default: "size-default" },
  },
  defaultVariants: { variant: "default", size: "default" },
});
function Button({ variant, size, className, ...props }: any) {
  return <button {...props} className={cn(buttonVariants({ variant, size, className }))} />;
}
export default function App() {
  return <><Button variant="outline">Go Back</Button><Button>Back Home</Button></>;
}
"#,
    )
    .expect("entry");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    let button = model
        .components
        .iter()
        .find(|component| component.name == "Button")
        .expect("Button");
    for name in ["variant", "size"] {
        let slot = button
            .slots
            .iter()
            .find(|slot| slot.name == name)
            .expect("variant slot");
        assert_eq!(
            slot.initial, None,
            "unmodeled variant factories must not invent prop defaults"
        );
    }
    let m::Node::Element(root) = &button.root else {
        panic!("Button root must remain an intrinsic button")
    };
    assert!(
        root.style.iter().all(|declaration| declaration
            .when
            .as_ref()
            .and_then(|w| w.expr.as_ref())
            .is_none()),
        "unmodeled variant factories must not invent conditional styles: {:#?}",
        root.style
    );
}

#[test]
fn bundled_font_faces_are_extracted_with_bounded_local_assets() {
    let dir = tempfile::tempdir().expect("temp project");
    let assets = dir.path().join("dist/assets/fonts");
    fs::create_dir_all(&assets).expect("font dir");
    let font = [b"wOF2".as_slice(), &[7u8; 128]].concat();
    fs::write(assets.join("demo.woff2"), &font).expect("font");
    fs::write(
        dir.path().join("dist/assets/index.css"),
        r#"@font-face{font-family:'Demo Sans';src:url('./fonts/demo.woff2') format('woff2'),url('https://fonts.example.com/demo.woff2') format('woff2');font-weight:400 900;font-style:normal;font-display:swap}
:root{--demo-font:'Demo Sans',ui-sans-serif,system-ui,sans-serif}
html{font-family:var(--demo-font,'Demo Sans',sans-serif)}"#,
    )
    .expect("built css");
    fs::write(
        dir.path().join("dist/index.html"),
        r#"<!doctype html><html><head><link rel="stylesheet" href="/assets/index.css"></head><body><div id="root"></div></body></html>"#,
    )
    .expect("built html");
    fs::write(
        dir.path().join("App.tsx"),
        r#"export default function App() { return <main>Hello</main>; }
"#,
    )
    .expect("entry");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    let document = model.document_style.expect("document style");
    assert_eq!(document.font_faces.len(), 1, "{:#?}", document.font_faces);
    let face = &document.font_faces[0];
    assert_eq!(face.family, "Demo Sans");
    assert_eq!(face.weight.as_deref(), Some("400 900"));
    assert_eq!(face.display.as_deref(), Some("swap"));
    assert_eq!(
        face.screen_evidence
            .as_ref()
            .map(|evidence| evidence.status),
        Some(m::FontFaceScreenApplicability::Applies),
        "an unconditional entry stylesheet is screen evidence: {face:#?}"
    );
    let root_family = document
        .root
        .as_ref()
        .and_then(|root| {
            root.style
                .iter()
                .find(|declaration| declaration.property == m::StyleProperty::FontFamily)
        })
        .expect("document root font family");
    assert_eq!(
        root_family.value,
        m::StyleValue::Keyword {
            value: "'Demo Sans',ui-sans-serif,system-ui,sans-serif".into(),
        },
        "@font-face descriptors must not obscure the document fallback list"
    );
    assert!(
        document.body.is_none(),
        "@font-face descriptors are not body element declarations: {:#?}",
        document.body
    );
    let app = model
        .components
        .iter()
        .find(|component| component.name == "App")
        .expect("App");
    let m::Node::Element(main) = &app.root else {
        panic!("App root must remain an element")
    };
    assert!(
        main.style
            .iter()
            .all(|declaration| declaration.property != m::StyleProperty::FontFamily),
        "the document font is inherited context, not a main element declaration: {:#?}",
        main.style
    );
    let mut kinds = face.sources.iter().map(|source| match source {
        m::FontSource::Asset {
            path,
            asset,
            sha256,
            bytes,
            format,
            ..
        } => {
            assert_eq!(path, "dist/assets/fonts/demo.woff2");
            assert_eq!(*bytes, font.len() as u64);
            assert_eq!(sha256.len(), 64);
            assert_eq!(asset, &format!("asset-{sha256}.woff2"));
            assert_eq!(format.as_deref(), Some("woff2"));
            "asset"
        }
        m::FontSource::External { url, format, .. } => {
            assert_eq!(url, "https://fonts.example.com/demo.woff2");
            assert_eq!(format.as_deref(), Some("woff2"));
            "external"
        }
        m::FontSource::Local { .. } => "local",
        m::FontSource::Unavailable { .. } => "unavailable",
    });
    assert_eq!(kinds.next(), Some("asset"));
    assert_eq!(kinds.next(), Some("external"));
    assert_eq!(kinds.next(), None);
}

#[test]
fn cached_public_remote_fonts_are_materialized_without_network() {
    use sha2::{Digest, Sha256};
    let dir = tempfile::tempdir().expect("temp project");
    let cache = tempfile::tempdir().expect("font cache");
    // SAFETY: this test process never restores or mutates the variable concurrently; the
    // extraction tests either have no remote font or tolerate a cache miss.
    unsafe { std::env::set_var("DUI_REMOTE_CACHE", cache.path()) };
    let url = "https://fonts.example.test/demo.woff2";
    let font = [b"wOF2".as_slice(), &[9u8; 256]].concat();
    let sha256 = format!("{:x}", Sha256::digest(&font));
    dui_built_css::remote::store(
        cache.path(),
        &dui_built_css::remote::RemoteResource {
            url: url.to_owned(),
            final_url: url.to_owned(),
            status: 200,
            content_type: Some("font/woff2".into()),
            access_control_allow_origin: Some("*".into()),
            request_origin: Some(dui_built_css::remote::DOCUMENT_ORIGIN.to_owned()),
            sha256: sha256.clone(),
            bytes: font.clone(),
            fetched_at: "2026-12-08T00:00:00Z".into(),
            replayed: false,
        },
    )
    .expect("cache entry");
    fs::create_dir_all(dir.path().join("dist/assets")).expect("assets");
    fs::write(
        dir.path().join("dist/assets/index.css"),
        format!(r#"@font-face{{font-family:'Remote Demo';src:url('{url}') format('woff2');font-display:swap}}"#),
    )
    .expect("built css");
    fs::write(
        dir.path().join("App.tsx"),
        r#"export default function App() { return <main>Hello</main>; }
"#,
    )
    .expect("entry");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    let face = &model.document_style.expect("document").font_faces[0];
    let m::FontSource::External {
        asset: Some(asset),
        sha256: Some(model_sha),
        bytes: Some(bytes),
        retrieved_url: Some(retrieved),
        ..
    } = &face.sources[0]
    else {
        panic!(
            "cached remote font must become a complete materialized source: {:#?}",
            face.sources
        )
    };
    assert_eq!(asset, &format!("asset-{sha256}.woff2"));
    assert_eq!(model_sha, &sha256);
    assert_eq!(*bytes, font.len() as u64);
    assert_eq!(retrieved, url);
}

#[test]
fn default_document_font_provider_class_is_source_proven() {
    let dir = tempfile::tempdir().expect("temp project");
    fs::create_dir_all(dir.path().join("dist/assets")).expect("assets");
    fs::write(
        dir.path().join("dist/assets/index.css"),
        r#".font-inter{font-family:Inter,"sans-serif"}.font-manrope{font-family:Manrope,"sans-serif"}"#,
    )
    .expect("built css");
    fs::write(
        dir.path().join("fonts.ts"),
        "export const fonts = ['inter', 'manrope'] as const
",
    )
    .expect("fonts");
    fs::write(
        dir.path().join("font-provider.tsx"),
        r#"import { useEffect, useState } from 'react'
import { fonts } from './fonts'
export function FontProvider() {
  const [font, setFont] = useState(() => fonts[0])
  useEffect(() => {
    const root = document.documentElement
    root.classList.add(`font-${font}`)
  }, [font])
  return null
}
"#,
    )
    .expect("provider");
    fs::write(
        dir.path().join("App.tsx"),
        r#"import './font-provider'
export default function App() { return <main>Hello</main>; }
"#,
    )
    .expect("entry");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    let root = model
        .document_style
        .and_then(|document| document.root)
        .expect("document root");
    let family = root
        .style
        .iter()
        .find(|declaration| declaration.property == m::StyleProperty::FontFamily)
        .expect("font family");
    assert_eq!(
        family.value,
        m::StyleValue::Keyword {
            value: "Inter,\"sans-serif\"".into()
        },
        "{:#?}",
        root.style
    );
}

#[test]
fn invalid_local_fonts_stay_out_of_the_model_and_report_a_diagnostic() {
    let dir = tempfile::tempdir().expect("temp project");
    fs::create_dir_all(dir.path().join("dist/assets")).expect("assets");
    fs::write(
        dir.path().join("dist/assets/not-a-font.woff2"),
        b"not a font",
    )
    .expect("font");
    fs::write(
        dir.path().join("dist/assets/index.css"),
        r#"@font-face{font-family:'Broken';src:url('./not-a-font.woff2') format('woff2')}"#,
    )
    .expect("built css");
    fs::write(
        dir.path().join("App.tsx"),
        r#"export default function App() { return <main>Hello</main>; }
"#,
    )
    .expect("entry");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    assert!(
        model
            .document_style
            .as_ref()
            .is_none_or(|document| document.font_faces.is_empty())
    );
    assert!(
        model
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "unsupported-font-resource"),
        "{:#?}",
        model.diagnostics
    );
}

#[test]
fn theme_states_and_logical_viewport_lengths_are_source_proven() {
    let dir = tempfile::tempdir().expect("temp project");
    fs::create_dir_all(dir.path().join("dist/assets")).expect("assets");
    fs::write(
        dir.path().join("dist/assets/index.css"),
        r#":root{--surface:#ffffff;--ink:#111111}
.dark{--surface:#020618;--ink:#f8fafc;--input:oklch(100% 0 0/.15)}
:root[data-theme=dark]{--muted:#90a1b9}
body{min-height:100svh;background-color:var(--surface);color:var(--ink)}
.h-svh{height:100svh}.h-full{height:100%}
.dark\:bg-input:is(.dark *){background-color:color-mix(in oklab,var(--input) 30%,transparent)}
.dark\:hover\:bg-input:is(.dark *):hover{background-color:#999999}
.themed{color:var(--muted)}
@media (prefers-color-scheme: dark){.themed{border-color:#445566}}"#,
    )
    .expect("built css");
    fs::write(
        dir.path().join("App.tsx"),
        r#"export default function App() { return <div className="h-svh dark:bg-input themed"><div className="h-full">Hello</div></div>; }
"#,
    )
    .expect("entry");
    let model = extract_in_context(
        dir.path(),
        Path::new("App.tsx"),
        Some(Path::new("dist/assets/index.css")),
        Some(1440),
        None,
    )
    .expect("extract");
    let document = model.document_style.expect("document style");
    let body = document.body.expect("body");
    let dark_background = body
        .style
        .iter()
        .find(|declaration| {
            declaration.property == m::StyleProperty::Background
                && declaration.when.as_ref().and_then(|when| when.color_scheme)
                    == Some(m::ColorScheme::Dark)
        })
        .expect("dark document background");
    let effective_document = match &dark_background.value {
        m::StyleValue::Unresolved {
            refinement: Some(refinement),
            ..
        } => refinement.as_ref(),
        value => value,
    };
    assert_eq!(
        effective_document,
        &m::StyleValue::Color {
            value: "#020618".into(),
            css: None,
        },
        "scheme-scoped root variables must resolve the selectable dark document state"
    );
    let app = model
        .components
        .iter()
        .find(|component| component.name == "App")
        .expect("App");
    let m::Node::Element(root) = &app.root else {
        panic!("App root must be an element")
    };
    let declarations = |property| {
        root.style
            .iter()
            .filter(move |declaration| declaration.property == property)
            .collect::<Vec<_>>()
    };
    let height = declarations(m::StyleProperty::Height)
        .into_iter()
        .next()
        .expect("height");
    let m::StyleValue::Unresolved {
        refinement: Some(refinement),
        ..
    } = &height.value
    else {
        panic!(
            "100svh must remain unresolved with a typed refinement: {:#?}",
            height
        )
    };
    assert_eq!(
        refinement.as_ref(),
        &m::StyleValue::Length {
            value: 100.,
            unit: m::LengthUnit::Svh,
        }
    );
    for (property, expected) in [
        (m::StyleProperty::Background, "#ffffff0b"),
        (m::StyleProperty::Color, "#90a1b9"),
        (m::StyleProperty::BorderColor, "#445566"),
    ] {
        assert!(
            declarations(property).iter().any(|declaration| {
                declaration.when.as_ref().and_then(|when| when.color_scheme)
                    == Some(m::ColorScheme::Dark)
                    && matches!(
                        &declaration.value,
                        m::StyleValue::Color { value, .. } if value == expected
                    )
            }),
            "missing selectable dark {property:?} state {expected}: {:#?}",
            declarations(property)
        );
    }
}

#[test]
fn built_css_wide_inherit_is_preserved_for_form_controls() {
    let dir = tempfile::tempdir().expect("temp project");
    fs::create_dir_all(dir.path().join("dist/assets")).expect("assets");
    fs::write(
        dir.path().join("dist/assets/index.css"),
        r#"button,input{font:inherit;font-feature-settings:inherit;font-variation-settings:inherit;letter-spacing:inherit;color:inherit;background-color:#0000}"#,
    )
    .expect("built css");
    fs::write(
        dir.path().join("App.tsx"),
        r#"export default function App() { return <main><button>Go Back</button></main>; }
"#,
    )
    .expect("entry");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    let app = model
        .components
        .iter()
        .find(|component| component.name == "App")
        .expect("App");
    fn find_button(node: &m::Node) -> Option<&m::Element> {
        match node {
            m::Node::Element(element) if element.tag == "button" => Some(element),
            m::Node::Element(element) => element.children.iter().find_map(find_button),
            _ => None,
        }
    }
    let button = find_button(&app.root).expect("button");
    for property in [
        m::StyleProperty::FontFamily,
        m::StyleProperty::FontSize,
        m::StyleProperty::LineHeight,
        m::StyleProperty::FontWeight,
        m::StyleProperty::LetterSpacing,
        m::StyleProperty::Color,
    ] {
        assert!(
            button.style.iter().any(|declaration| {
                declaration.property == property
                    && declaration.value
                        == m::StyleValue::Keyword {
                            value: "inherit".into(),
                        }
            }),
            "missing inherited {property:?}: {:#?}",
            button.style
        );
    }
}

#[test]
fn destructured_query_reads_are_slots() {
    let dir = tempfile::tempdir().expect("temp project");
    fs::write(
        dir.path().join("App.tsx"),
        r#"import { useQuery } from '@tanstack/react-query'
export default function App() {
  const { data, isPending: pending, isError = false } = useQuery({ queryKey: ['items'] })
  if (pending) return <p>Loading</p>
  if (isError) return <p>Error</p>
  return <ul>{data.map((item) => <li key={item}>{item}</li>)}</ul>
}
"#,
    )
    .expect("entry");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    let app = model
        .components
        .iter()
        .find(|component| component.name == "App")
        .expect("App");
    for name in ["data", "pending", "isError"] {
        let slot = app
            .slots
            .iter()
            .find(|slot| slot.name == name)
            .unwrap_or_else(|| panic!("missing {name} slot: {:#?}", app.slots));
        assert_eq!(slot.kind, m::SlotKind::Query);
        assert!(
            slot.source
                .as_deref()
                .is_some_and(|source| source.contains("useQuery"))
        );
    }
}

#[test]
fn conditional_early_returns_become_state_branches() {
    let dir = tempfile::tempdir().expect("temp project");
    fs::write(
        dir.path().join("App.tsx"),
        r#"import { useQuery } from '@tanstack/react-query'
export default function App() {
  const org = useQuery({ queryKey: ['org'] })
  if (org.isError) return <p>Error</p>
  if (org.isPending) return <p>Loading</p>
  return <ul>{org.data.map((item) => <li key={item}>{item}</li>)}</ul>
}
"#,
    )
    .expect("entry");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    let app = model
        .components
        .iter()
        .find(|c| c.name == "App")
        .expect("App");
    assert!(
        matches!(&app.root, m::Node::Branch(branch) if matches!(&branch.arms[1].children[0], m::Node::Branch(_))),
        "early returns must become nested branches: {:#?}",
        app.root
    );
}

#[test]
fn transparent_component_wrappers_preserve_component_functions() {
    let dir = tempfile::tempdir().expect("temp project");
    fs::write(
        dir.path().join("App.tsx"),
        r#"import { memo, forwardRef } from 'react'
import { observer } from 'mobx-react'
function Item({ label }: { label: string }) { return <strong>{label}</strong> }
const MemoizedItem = memo(Item)
const Forwarded = forwardRef((props: { label: string }, ref: any) => <p>{props.label}</p>)
const Observed = observer(function Observed() { return <MemoizedItem label="wrapped" /> })
export default function App() { return <section><Observed /><Forwarded label="forwarded" /></section> }
"#,
    )
    .expect("entry");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    for name in ["MemoizedItem", "Forwarded", "Observed"] {
        let component = model
            .components
            .iter()
            .find(|component| component.name == name)
            .unwrap_or_else(|| panic!("missing {name}"));
        assert!(
            !matches!(component.root, m::Node::Placeholder(_)),
            "{name} must unwrap to a renderable component: {:#?}",
            component.root
        );
    }
}

#[test]
fn react_route_composition_preserves_keys_props_objects_and_exported_entries() {
    let dir = tempfile::tempdir().expect("temp project");
    fs::write(
        dir.path().join("organization.tsx"),
        r#"type Shared = { entityType: string } & ({ isTemporary: true; entityId?: string } | { isTemporary?: false; entityId: string });
function Boundary(props: Shared & { children?: any }) {
  if (!props.entityType) return null;
  return <>{props.children}</>;
}
function Row(props: { id: string; rows: Record<string, string> }) {
  if (!props.id || !props.rows[props.id]) return null;
  return <p>{props.rows[props.id]}</p>;
}
function Rows({ ids, rows }: { ids: string[]; rows: Record<string, string> }) {
  let entities: Record<string, string[]> = {};
  if (ids.length) {
    entities = { all: ids };
  }
  return <div>{ids.map((id, index) => <Row key={id} id={id} rows={rows} />)}</div>;
}
export function OrganizationScreen() {
  return <Boundary entityType="project" entityId="project-benchmark"><Rows ids={["a"]} rows={{ a: "Benchmark issue" }} /></Boundary>;
}
"#,
    )
    .expect("entry");
    let model = extract(dir.path(), Path::new("organization.tsx")).expect("extract");
    let boundary = model
        .components
        .iter()
        .find(|component| component.name == "Boundary")
        .expect("Boundary");
    assert!(
        boundary.slots.iter().any(|slot| slot.name == "entityId"),
        "union-intersection prop types must expose entityId: {:#?}",
        boundary.slots
    );
    assert!(
        matches!(&boundary.root, m::Node::Branch(branch) if matches!(&branch.arms[1].children[0], m::Node::Fragment(_))),
        "object-form props children must remain in the composition: {:#?}",
        boundary.root
    );
    let rows = model
        .components
        .iter()
        .find(|component| component.name == "Rows")
        .expect("Rows");
    assert!(
        !matches!(rows.root, m::Node::Placeholder(_)),
        "imperative non-return statements must not erase the render tree: {:#?}",
        rows.root
    );
    fn contains_placeholder(node: &m::Node) -> bool {
        match node {
            m::Node::Placeholder(_) => true,
            _ => node.children().into_iter().any(contains_placeholder),
        }
    }
    assert!(
        !contains_placeholder(&rows.root),
        "React keys are list metadata, not unsupported component props: {:#?}",
        rows.root
    );
    assert!(
        model
            .screens
            .iter()
            .any(|screen| screen.name == "OrganizationScreen"),
        "a single exported entry component becomes the explicit-entry screen: {:#?}",
        model.screens
    );
}

#[test]
fn render_prop_invocations_and_create_element_have_explicit_nodes() {
    let dir = tempfile::tempdir().expect("temp project");
    fs::write(
        dir.path().join("App.tsx"),
        r#"import React from 'react'
function Frame({ children }: { children: any }) {
  return <>{typeof children === 'function' ? children({ filter: true }) : children}</>
}
function Dynamic({ as = 'div', children }: { as?: string; children?: any }) {
  const child = children
  return React.createElement(as, { className: 'box' }, child)
}
export default function App() {
  return <Frame>{({ filter }: { filter: boolean }) => <main>{filter && <Dynamic>Row</Dynamic>}</main>}</Frame>
}
"#,
    )
    .expect("entry");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    let kinds = |component: &str| -> Vec<&'static str> {
        let component = model
            .components
            .iter()
            .find(|candidate| candidate.name == component)
            .unwrap_or_else(|| panic!("missing {component}"));
        let mut out = Vec::new();
        let mut stack = vec![&component.root];
        while let Some(node) = stack.pop() {
            out.push(match node {
                m::Node::RenderFunction(_) => "renderFunction",
                m::Node::Invoke(_) => "invoke",
                m::Node::CreateElement(_) => "createElement",
                m::Node::Fragment(_) => "fragment",
                m::Node::Element(_) => "element",
                m::Node::Layer(_) => "layer",
                m::Node::Instance(_) => "instance",
                m::Node::Text(_) => "text",
                m::Node::Branch(_) => "branch",
                m::Node::List(_) => "list",
                m::Node::Outlet(_) => "outlet",
                m::Node::Placeholder(_) => "placeholder",
            });
            stack.extend(node.children());
        }
        out
    };
    assert!(
        kinds("Frame").contains(&"invoke"),
        "Frame: {:?}",
        kinds("Frame")
    );
    assert!(
        kinds("App").contains(&"renderFunction"),
        "App: {:?}",
        kinds("App")
    );
    assert!(
        kinds("Dynamic").contains(&"createElement"),
        "Dynamic: {:?}",
        kinds("Dynamic")
    );
    let app = model
        .components
        .iter()
        .find(|component| component.name == "App")
        .expect("App");
    let mut stack = vec![&app.root];
    let mut found = false;
    while let Some(node) = stack.pop() {
        if let m::Node::RenderFunction(function) = node {
            found = function.parameters.iter().any(|parameter| {
                matches!(
                    parameter,
                    m::BindingPattern::Object { properties, .. } if properties.get("filter").is_some()
                )
            });
        }
        stack.extend(node.children());
    }
    assert!(
        found,
        "object render-prop parameter missing: {:#?}",
        app.root
    );
}

#[test]
fn dynamic_keyed_lookup_is_modeled_across_props_derived_locals_and_loop_items() {
    let dir = tempfile::tempdir().expect("temp project");
    fs::write(
        dir.path().join("App.tsx"),
        r#"type RowProps = { id?: string; rows?: Record<string, string> };
function Row(props: RowProps) {
  const { id = "fallback", rows: rowsById = {} } = props;
  const row = rowsById[id];
  return <p>{row}</p>;
}
export default function Rows({ ids, rows }: { ids: string[]; rows: Record<string, string> }) {
  return <>{ids.map((id) => <Row key={id} id={id} rows={rows} />)}</>;
}
"#,
    )
    .expect("entry");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    let row = model
        .components
        .iter()
        .find(|component| component.name == "Row")
        .expect("Row");
    let slot = |name: &str| {
        row.slots
            .iter()
            .find(|slot| slot.name == name)
            .unwrap_or_else(|| panic!("missing Row slot {name}: {:#?}", row.slots))
    };
    assert!(
        matches!(slot("id").initial.as_ref(), Some(m::Expr::Literal { value }) if value == "fallback"),
        "props-object destructuring must preserve the source default: {:#?}",
        slot("id")
    );
    assert!(
        matches!(slot("rows").initial.as_ref(), Some(m::Expr::Literal { value }) if value.as_object().is_some_and(|object| object.is_empty())),
        "object source defaults must stay literal JSON rather than opaque text: {:#?}",
        slot("rows")
    );
    assert!(
        matches!(slot("rowsById").initial.as_ref(), Some(m::Expr::Slot { slot, path }) if slot.ends_with("#Row.rows") && path.is_empty()),
        "destructured aliases must read their source prop: {:#?}",
        slot("rowsById")
    );
    let initial = slot("row").initial.as_ref().expect("derived row initial");
    let m::Expr::Index { object, key } = initial else {
        panic!("rows[id] must become a keyed lookup: {initial:#?}")
    };
    assert!(
        matches!(object.as_ref(), m::Expr::Slot { slot, path } if slot.ends_with("#Row.rowsById") && path.is_empty()),
        "lookup object must be the destructured rows alias: {object:#?}"
    );
    assert!(
        matches!(key.as_ref(), m::Expr::Slot { slot, path } if slot.ends_with("#Row.id") && path.is_empty()),
        "lookup key must be the id prop value, not a literal path segment: {key:#?}"
    );
}

#[test]
fn imported_static_arrays_and_provider_children_stay_source_proven() {
    let dir = tempfile::tempdir().expect("temp project");
    fs::write(
        dir.path().join("data.ts"),
        r#"export const rows = [{ name: "Olivia", minutes: 7 * 2 }];"#,
    )
    .expect("data");
    fs::write(
        dir.path().join("App.tsx"),
        r#"import { rows } from "./data";
function TooltipProvider({ delay = 0, ...props }: any) {
  return <Primitive.Provider delay={delay} {...props} />;
}
export default function App() {
  return <TooltipProvider>{rows.map((row) => <p key={row.name}>{row.name}</p>)}</TooltipProvider>;
}
"#,
    )
    .expect("entry");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    let app = model
        .components
        .iter()
        .find(|component| component.name == "App")
        .expect("App");
    let m::Node::Instance(instance) = &app.root else {
        panic!("provider instance missing: {:#?}", app.root)
    };
    let provider = model
        .components
        .iter()
        .find(|component| component.name == "TooltipProvider")
        .expect("provider");
    assert!(
        provider.slots.iter().any(|slot| slot.name == "children"),
        "rest-forwarding provider must expose its children input: {:#?}",
        provider.slots
    );
    let mut stack = vec![&provider.root];
    let mut outlets = 0;
    while let Some(node) = stack.pop() {
        if matches!(node, m::Node::Outlet(outlet) if outlet.slot.ends_with("#TooltipProvider.children"))
        {
            outlets += 1;
        }
        stack.extend(node.children());
    }
    assert_eq!(
        outlets, 1,
        "self-closing provider must pass children through"
    );
    let list = instance
        .children
        .iter()
        .find_map(|node| match node {
            m::Node::List(list) => Some(list),
            _ => None,
        })
        .expect("rows list");
    assert!(
        matches!(&list.source, m::Expr::Literal { value } if value[0]["name"] == "Olivia" && value[0]["minutes"].as_f64() == Some(14.0)),
        "imported static rows must remain source literals: {:#?}",
        list.source
    );
}

#[test]
fn table_render_inputs_lower_to_model_invocations() {
    let dir = tempfile::tempdir().expect("temp project");
    fs::write(
        dir.path().join("App.tsx"),
        r#"import { useTable, flexRender as draw } from '@tanstack/react-table'
const columns = [
  {
    accessorKey: 'name',
    header: 'User',
    cell: ({ row }: any) => <span>{row.original.name}</span>,
  },
]
function TableView({ table }: { table: any }) {
  return <table>
    <thead>{table.getHeaderGroups().map((headerGroup: any) => <tr key={headerGroup.id}>{headerGroup.headers.map((header: any) => <th key={header.id}>{header.isPlaceholder ? null : <table.FlexRender header={header} />}</th>)}</tr>)}</thead>
    <tbody>{table.getRowModel().rows.map((row: any) => <tr key={row.id}>{row.getVisibleCells().map((cell: any) => <td key={cell.id}>{draw(cell.column.columnDef.cell, cell.getContext())}</td>)}</tr>)}</tbody>
  </table>
}
export default function App({ rows }: { rows: any[] }) {
  const table = useTable({
    data: rows,
    columns,
    state: { pagination: { pageIndex: 0, pageSize: 10 } },
    getRowId: (row: any) => row.id,
  })
  return <TableView table={table} />
}
"#,
    )
    .expect("entry");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    m::validate(&model).expect("model validates");
    let app = model
        .components
        .iter()
        .find(|component| component.name == "App")
        .expect("App");
    let table = app
        .slots
        .iter()
        .find(|slot| slot.name == "table")
        .expect("table slot");
    let Some(m::Expr::Object { properties }) = &table.initial else {
        panic!(
            "table initial must be a modeled object: {:#?}; slot: {:#?}; diagnostics: {:#?}",
            table.initial, table, model.diagnostics
        )
    };
    let Some(m::Expr::Literal { value: columns }) = properties.get("columns") else {
        panic!("table columns must be literal column metadata")
    };
    assert_eq!(columns[0]["header"], "User");
    assert_eq!(columns[0]["headerNode"]["kind"], "renderFunction");
    assert_eq!(columns[0]["cellNode"]["kind"], "renderFunction");

    let view = model
        .components
        .iter()
        .find(|component| component.name == "TableView")
        .expect("TableView");
    let mut stack = vec![&view.root];
    let mut invocations = Vec::new();
    let mut flex_render_tags = 0;
    while let Some(node) = stack.pop() {
        match node {
            m::Node::Invoke(invoke) => invocations.push(invoke),
            m::Node::Element(element) if element.tag == "table.FlexRender" => {
                flex_render_tags += 1;
            }
            _ => {}
        }
        stack.extend(node.children());
    }
    assert_eq!(
        flex_render_tags, 0,
        "library render tags must not reach the model"
    );
    assert_eq!(
        invocations.len(),
        2,
        "header and cell inputs must invoke templates"
    );
    assert!(
        invocations.iter().any(|invoke| matches!(
            &invoke.callee,
            m::Expr::Item { path, .. } if path.last().is_some_and(|part| part == "headerNode")
        )),
        "missing header template invocation: {:#?}",
        invocations
    );
    assert!(
        invocations.iter().any(|invoke| matches!(
            &invoke.callee,
            m::Expr::Item { path, .. } if path.last().is_some_and(|part| part == "cellNode")
        )),
        "missing cell template invocation: {:#?}",
        invocations
    );
}

#[test]
fn react_suspense_is_transparent_to_its_children() {
    let dir = tempfile::tempdir().expect("temp project");
    fs::write(
        dir.path().join("App.tsx"),
        r#"import { Suspense } from 'react'
function UsersPage() { return <main>Users</main> }
export default function Page() {
  return <Suspense><UsersPage /></Suspense>
}
"#,
    )
    .expect("entry");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    let page = model
        .components
        .iter()
        .find(|component| component.name == "Page")
        .expect("Page");
    let mut stack = vec![&page.root];
    let mut instances = 0;
    let mut suspense_elements = 0;
    while let Some(node) = stack.pop() {
        match node {
            m::Node::Instance(instance) if instance.component.ends_with("#UsersPage") => {
                instances += 1
            }
            m::Node::Element(element) if element.tag == "Suspense" => suspense_elements += 1,
            _ => {}
        }
        stack.extend(node.children());
    }
    assert_eq!(instances, 1, "Suspense must preserve the child instance");
    assert_eq!(
        suspense_elements, 0,
        "Suspense must not become a host element"
    );
}

#[test]
fn watched_entries_match_cold_after_local_shared_and_style_edits() {
    use dui_lang_typescript::{
        ParseCache, WatchedEntries, extract_entries, extract_entries_watched,
    };
    let dir = project();
    let root = dir.path();
    let entries = ["App.tsx".into(), "Other.tsx".into()];
    fs::write(
        root.join("Other.tsx"),
        "export default function Other(){return <p>One</p>}",
    )
    .expect("second root");
    let mut cache = ParseCache::default();
    let mut previous = WatchedEntries::default();
    extract_entries_watched(root, &entries, &mut cache, true, &mut previous, &[]).expect("seed");
    for (file, content) in [
        (
            "Other.tsx",
            "import './style.css'; export default function Other(){return <p>Two</p>}",
        ),
        ("style.css", "p { color: red }"),
        (
            "App.tsx",
            "export default function App(){return <b>Three</b>}",
        ),
    ] {
        fs::write(root.join(file), content).expect("save");
        let (warm, _) = extract_entries_watched(
            root,
            &entries,
            &mut cache,
            false,
            &mut previous,
            &[file.into()],
        )
        .expect("update");
        assert_eq!(
            warm,
            extract_entries(root, &entries).expect("cold"),
            "{file}"
        );
    }
}

#[test]
fn query_wrapper_results_keep_the_query_input_boundary() {
    let dir = tempfile::tempdir().expect("temp project");
    fs::write(
        dir.path().join("queries.ts"),
        r#"
import { useQuery as request } from '@tanstack/react-query'
export function useRows() { const limit = 10; return request({limit}) }
export function useCount() { return request({}).count }
"#,
    )
    .expect("queries");
    fs::write(
        dir.path().join("App.tsx"),
        r#"
import { useRows, useCount } from './queries'
export default function App() {
  const rows = useRows()
  const count = useCount()
  return <p>{count}</p>
}
"#,
    )
    .expect("entry");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    let slots = &model
        .components
        .iter()
        .find(|c| c.name == "App")
        .expect("App")
        .slots;
    assert_eq!(
        slots.iter().find(|s| s.name == "rows").expect("rows").kind,
        m::SlotKind::Query
    );
    assert_eq!(
        slots
            .iter()
            .find(|s| s.name == "count")
            .expect("count")
            .kind,
        m::SlotKind::External
    );
}

#[test]
fn local_jsx_under_a_conditional_native_tag_keeps_the_children_outlet() {
    let dir = tempfile::tempdir().expect("temp project");
    fs::write(
        dir.path().join("App.tsx"),
        r#"
export default function App({wide, children}: {wide: boolean; children: React.ReactNode}) {
  const Frame = wide ? "main" : "section";
  const content = <Frame>{children}</Frame>;
  return <article>{content}</article>;
}
"#,
    )
    .expect("entry");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    let component = model
        .components
        .iter()
        .find(|c| c.name == "App")
        .expect("App");
    let root = serde_json::to_value(&component.root).expect("json");
    let arms = &root["children"][0]["arms"];
    for (index, tag) in ["main", "section"].into_iter().enumerate() {
        assert_eq!(arms[index]["children"][0]["tag"], tag);
        assert_eq!(arms[index]["children"][0]["children"][0]["kind"], "outlet");
    }
}

#[test]
fn mixed_native_and_component_conditional_tag_stays_a_branch() {
    let dir = tempfile::tempdir().expect("temp project");
    fs::write(
        dir.path().join("App.tsx"),
        r#"
export default function Button({asChild = false, children}: {asChild?: boolean; children: React.ReactNode}) {
  const Comp = asChild ? Slot.Root : "button";
  return <Comp className="host">{children}</Comp>;
}
"#,
    )
    .expect("entry");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    let component = model
        .components
        .iter()
        .find(|c| c.name == "Button")
        .expect("Button");
    let root = serde_json::to_value(&component.root).expect("json");
    assert_eq!(
        root["kind"], "branch",
        "mixed host choice must not pick one arm statically: {root:#?}"
    );
    let arms = root["arms"].as_array().expect("arms");
    let otherwise = &arms[1]["children"][0];
    assert_eq!(otherwise["tag"], "button");
}

#[test]
fn pure_memo_of_input_rows_keeps_the_fallback_and_data_dependency() {
    let dir = tempfile::tempdir().expect("temp project");
    fs::write(
        dir.path().join("App.tsx"),
        r#"
import { useMemo as memo } from 'react'
export default function App({rows}: {rows?: string[]}) {
  const data = memo(() => rows ?? [], [rows]);
  const computed = memo(() => external(rows), [rows]);
  return <ul>{data.map(row => <li>{row}</li>)}</ul>;
}
"#,
    )
    .expect("entry");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    let slots = &model
        .components
        .iter()
        .find(|c| c.name == "App")
        .expect("App")
        .slots;
    let data = slots.iter().find(|s| s.name == "data").expect("data");
    assert!(matches!(&data.initial,Some(m::Expr::Binary{operator,..}) if operator=="??"));
    assert!(
        slots
            .iter()
            .find(|s| s.name == "computed")
            .expect("computed")
            .initial
            .is_none()
    );
}

#[test]
fn shorthand_context_requires_a_react_factory_and_preserves_children() {
    let dir = tempfile::tempdir().expect("temp project");
    fs::write(
        dir.path().join("context.ts"),
        r#"import { createContext as make } from 'react'
export const Shared = make(null)"#,
    )
    .expect("context");
    fs::write(dir.path().join("App.tsx"), r#"import { Shared as Current } from './context'
import * as React from 'react'
import { createContext as other } from 'another-library'
const Local = React.createContext(null)
const Foreign = other(null)
export default function App() {
  return <Current value={unknown}><Local value={unknown}><main>Hello</main><Foreign /></Local></Current>
}"#).expect("entry");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    m::validate(&model).expect("valid model");
    let app = model
        .components
        .iter()
        .find(|component| component.name == "App")
        .expect("App");
    let m::Node::Fragment(imported) = &app.root else {
        panic!("imported provider")
    };
    let m::Node::Fragment(local) = &imported.children[0] else {
        panic!("local provider")
    };
    assert!(matches!(&local.children[0], m::Node::Element(el) if el.tag == "main"));
    assert!(!matches!(&local.children[1], m::Node::Fragment(_)));
}

#[test]
fn scoped_store_providers_preserve_instance_defaults_and_selector_identity() {
    let dir = tempfile::tempdir().expect("project");
    fs::write(dir.path().join("App.tsx"),r#"
import {createContext,useContext,useState} from 'react'
import {createStore,useStore} from 'zustand'
import {persist} from 'zustand/middleware'
const Layout=createContext(null)
function initialize(defaults){return createStore()(persist(()=>({...defaults,ready:false}),{name:"layout",skipHydration:true}))}
function read(){const context=useContext(Layout);if(!context)throw Error('provider required');return context}
function useLayout(select){return useStore(read().store,select)}
function Frame({defaults,children}){const [store]=useState(()=>initialize(defaults));const [value]=useState(()=>({store}));return <Layout.Provider value={value}>{children}</Layout.Provider>}
function Page(){const mode=useLayout(s=>s.mode);return <h1>{mode}</h1>}
export default function App(){return <Frame defaults={{mode:"outer"}}><Page/><Frame defaults={{mode:"inner"}}><Page/></Frame><Page/></Frame>}
"#).expect("fixture");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("model");
    m::validate(&model).expect("valid");
    let frame = model
        .components
        .iter()
        .find(|c| c.name == "Frame")
        .expect("Frame");
    let m::Node::Fragment(fragment) = &frame.root else {
        panic!("provider")
    };
    assert_eq!(
        fragment.provides.as_ref().expect("provider value").context,
        "App.tsx#Layout"
    );
    assert!(matches!(
        &frame
            .slots
            .iter()
            .find(|s| s.name == "store")
            .expect("store")
            .initial,
        Some(m::Expr::Record { base: Some(_), .. })
    ));
    let page = model
        .components
        .iter()
        .find(|c| c.name == "Page")
        .expect("Page");
    assert!(
        serde_json::to_string(
            &page
                .slots
                .iter()
                .find(|s| s.name == "mode")
                .expect("mode")
                .initial
        )
        .expect("json")
        .contains("App.tsx#Layout")
    );
}

#[test]
fn store_initializers_with_eager_or_uncertain_hydration_stay_opaque() {
    let dir = tempfile::tempdir().expect("project");
    fs::write(dir.path().join("App.tsx"), r#"
import {useState} from 'react'
import {createStore} from 'zustand'
import {persist} from 'zustand/middleware'
export default function App({options, createStore: other}) {
  const [eager] = useState(() => createStore()(persist(() => ({x:1}), {name:"x"})))
  const [ambiguous] = useState(() => createStore()(persist(() => ({x:1}), {skipHydration:true,...options})))
  const [deferred] = useState(() => createStore()(persist(() => ({x:1}), {...options,skipHydration:true})))
  return <main>ready</main>
}"#).expect("fixture");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("model");
    let app = model
        .components
        .iter()
        .find(|c| c.name == "App")
        .expect("App");
    for name in ["eager", "ambiguous"] {
        let slot = app.slots.iter().find(|s| s.name == name).expect("slot");
        assert!(matches!(slot.initial, Some(m::Expr::Opaque { .. })));
    }
    let deferred = app
        .slots
        .iter()
        .find(|s| s.name == "deferred")
        .expect("deferred");
    assert!(matches!(deferred.initial, Some(m::Expr::Record { .. })));
}

#[test]
fn query_hooks_require_a_literal_width_and_a_proven_client_snapshot() {
    let dir = tempfile::tempdir().expect("project");
    fs::write(dir.path().join("modes.ts"),r#"
import {useSyncExternalStore as listen} from 'react';
export function available(query:string) {return listen(subscribe, () => window.matchMedia(query).matches, () => false)}
export function unrelated(query:string) {return true}
"#).expect("hooks");
    fs::write(
        dir.path().join("App.tsx"),
        r#"
import {available,unrelated} from './modes';
export default function App({query}){
  const wide=available('(min-width: 53rem)');
  const narrow=available('(width < 710px)');
  const dynamic=available(query);
  const color=available('(color-gamut: p3)');
  const coincidence=unrelated('(min-width: 1px)');
  return <section>{wide ? <p>Wide ledger</p>: <p>Compact ledger</p>}</section>
}"#,
    )
    .expect("fixture");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("model");
    let slots = &model
        .components
        .iter()
        .find(|c| c.name == "App")
        .expect("App")
        .slots;
    for name in ["wide", "narrow"] {
        assert!(matches!(
            slots.iter().find(|s| s.name == name).expect(name).initial,
            Some(m::Expr::ViewportMatches { .. })
        ));
    }
    for name in ["dynamic", "color", "coincidence"] {
        assert!(!matches!(
            slots.iter().find(|s| s.name == name).expect(name).initial,
            Some(m::Expr::ViewportMatches { .. })
        ));
    }
}

#[test]
fn unused_declared_props_preserve_composed_children() {
    let dir = tempfile::tempdir().expect("project");
    fs::write(
        dir.path().join("App.tsx"),
        r#"
type FrameInputs = { children: React.ReactNode; telemetry: string };
function Frame({ children }: FrameInputs) { return <section>{children}</section> }
const extra = {telemetry:"known"};
export default function App() { return <main>
  <Frame telemetry="known"><div>explicit</div></Frame>
  <Frame {...extra}><div>spread</div></Frame>
  <Frame unknown="unknown"><div>unsupported</div></Frame>
</main> }
"#,
    )
    .expect("entry");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    let app = model
        .components
        .iter()
        .find(|c| c.name == "App")
        .expect("App");
    let m::Node::Element(el) = &app.root else {
        panic!("root")
    };
    assert!(matches!(
        el.children.as_slice(),
        [
            m::Node::Instance(_),
            m::Node::Instance(_),
            m::Node::Placeholder(_)
        ]
    ));
}

#[test]
fn readonly_props_forward_through_a_closed_record_with_overrides() {
    let dir = tempfile::tempdir().expect("project");
    fs::write(dir.path().join("App.tsx"),r#"
import { Box } from "@fixture/box";
type Inputs = Readonly<{ title: string; children: React.ReactNode }>;
function Panel(input: Inputs) { return <article><h2>{input.title}</h2>{input.children}</article> }
function Forward(input: Inputs) {
  const title = input.title;
  const forwarded = {...input, title};
  return <Panel {...forwarded}>{input.children}</Panel>
}
function RestView({ title, ...options }: Inputs) {return <section>{options.muted ? title : options.children}</section>}
function Outer(input: Inputs) { return <Box {...unknownOptions()}><Panel title="Visible">{input.children}</Panel></Box> }
function Leaf() { return <Box {...unknownOptions()}/> }
function Same(input: Inputs) {
  const body = <article>{input.children}</article>;
  if (flag()) { return body; }
  return body;
}
function Escaped(input: Inputs) {
  const props = {...input, title: "before"};
  change(props);
  return <Panel {...props}/>
}
export default function App(){return <Forward title="Activity">Recent events</Forward>}
"#).expect("entry");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    let find = |name| {
        model
            .components
            .iter()
            .find(|c| c.name == name)
            .expect("component")
    };
    assert_eq!(
        find("Forward")
            .slots
            .iter()
            .filter(|s| s.kind == m::SlotKind::Prop)
            .count(),
        2
    );
    let m::Node::Instance(instance) = &find("Forward").root else {
        panic!("forwarded instance")
    };
    assert!(
        !instance.props.contains_key("title"),
        "a spread record is ordered evidence rather than a trailing named prop"
    );
    assert_eq!(instance.prop_sources.len(), 1);
    assert!(matches!(
        object_props(&instance.prop_sources[0]).get("title"),
        Some(m::Expr::Slot { .. })
    ));
    let m::Node::Element(rest) = &find("RestView").root else {
        panic!("rest view")
    };
    let m::Node::Branch(branch) = &rest.children[0] else {
        panic!("rest gate")
    };
    assert!(
        matches!(&branch.on,m::Expr::Slot{slot,path} if slot.ends_with("...options") && path==&["muted"])
    );
    let m::Node::Element(outer) = &find("Outer").root else {
        panic!("external wrapper")
    };
    assert_eq!(outer.module.as_deref(), Some("@fixture/box"));
    assert!(matches!(outer.children.as_slice(), [m::Node::Instance(_)]));
    assert!(
        model
            .diagnostics
            .iter()
            .any(|d| d.code == "unresolved-external-props")
    );
    assert!(matches!(find("Leaf").root, m::Node::Placeholder(_)));
    assert!(matches!(find("Same").root, m::Node::Element(_)));
    assert!(matches!(find("Escaped").root, m::Node::Placeholder(_)));
}

#[test]
fn optional_member_and_subscript_preserve_known_nullish_receivers() {
    let dir = tempfile::tempdir().expect("temp project");
    fs::write(
        dir.path().join("Queue.tsx"),
        r#"
      export default function Queue({ result, keyName }: { result: any; keyName: string }) {
        const selected = result?.pages?.[keyName];
        if (!selected?.items?.length) return <strong>Queue pending</strong>;
        return <span>{selected.items.length}</span>;
      }
    "#,
    )
    .expect("fixture");
    let model = extract(dir.path(), Path::new("Queue.tsx")).expect("extract");
    let queue = model
        .components
        .iter()
        .find(|c| c.name == "Queue")
        .expect("component");
    let selected = queue
        .slots
        .iter()
        .find(|s| s.name == "selected")
        .expect("slot");
    let value = serde_json::to_value(&selected.initial).expect("derived expression");
    assert_eq!(value["kind"], "optionalIndex");
    assert_eq!(value["object"]["kind"], "optionalIndex");
    assert!(
        serde_json::to_string(&queue.root)
            .expect("root")
            .contains("optionalIndex")
    );
}

fn element_text(node: &m::Node) -> String {
    match node {
        m::Node::Text(text) => text
            .parts
            .iter()
            .filter_map(|part| match part {
                m::Expr::Literal { value } => value.as_str().map(str::trim).map(str::to_owned),
                _ => None,
            })
            .filter(|text| !text.is_empty())
            .collect::<Vec<_>>()
            .join(""),
        m::Node::Element(element) => element
            .children
            .iter()
            .map(element_text)
            .filter(|text| !text.is_empty())
            .collect::<Vec<_>>()
            .join(" "),
        m::Node::Instance(instance) => instance
            .children
            .iter()
            .map(element_text)
            .filter(|text| !text.is_empty())
            .collect::<Vec<_>>()
            .join(" "),
        _ => String::new(),
    }
}

fn object_props(expr: &m::Expr) -> &std::collections::BTreeMap<String, m::Expr> {
    match expr {
        m::Expr::Object { properties } => properties,
        other => panic!("expected object, got {other:?}"),
    }
}

#[test]
fn conditional_object_spreads_keep_authored_children_and_source_order() {
    let dir = tempfile::tempdir().expect("temp project");
    fs::write(
        dir.path().join("App.tsx"),
        r#"
function Frame({ children, tone, label }: { children?: React.ReactNode; tone?: string; label?: string }) {
  return <article><h2>{label}</h2><p>{tone}</p>{children}</article>;
}
export default function App({ compact, extra }: { compact: boolean; extra: Record<string, unknown> }) {
  const quiet = compact ? { tone: "quiet" } : {};
  return <main>
    <Frame label="Kept" {...(compact ? { tone: "quiet" } : {})}>
      <h1>Train timetable</h1>
    </Frame>
    <Frame {...(compact ? { tone: "quiet" } : { tone: "loud" })} label="After">
      <h1>Known branch</h1>
    </Frame>
    <Frame label="Before" {...(compact ? { tone: "quiet" } : extra)}>
      <h1>Unknown branch</h1>
    </Frame>
    <Frame {...(compact ? { label: "Same", tone: "quiet" } : { label: "Same", tone: "loud" })}>
      <h1>Both keys</h1>
    </Frame>
    <Frame {...(compact ? { children: "Spread child", tone: "quiet" } : { tone: "loud" })}>
      <h1>Explicit child</h1>
    </Frame>
    <Frame {...quiet}>
      <h1>Const spread</h1>
    </Frame>
  </main>;
}
"#,
    )
    .expect("entry");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    let app = model
        .components
        .iter()
        .find(|component| component.name == "App")
        .expect("App");
    let m::Node::Element(root) = &app.root else {
        panic!("root");
    };
    let frames: Vec<_> = root
        .children
        .iter()
        .filter_map(|node| match node {
            m::Node::Instance(instance) => Some(instance),
            _ => None,
        })
        .collect();
    assert_eq!(
        frames.len(),
        6,
        "every conditional spread stays an instance"
    );
    assert!(model.components.iter().any(|component| {
        component.name == "Frame" && component.slots.iter().any(|slot| slot.name == "children")
    }));

    let timetable = frames[0];
    assert_eq!(
        element_text(&m::Node::Instance(timetable.clone())),
        "Train timetable"
    );
    assert!(timetable.props.is_empty());
    let kept = object_props(&timetable.prop_sources[0]);
    assert_eq!(
        kept.get("label"),
        Some(&m::Expr::Literal {
            value: serde_json::json!("Kept")
        })
    );
    let m::Expr::Conditional {
        condition,
        consequent,
        alternate,
    } = &timetable.prop_sources[1]
    else {
        panic!("present/absent spread");
    };
    assert!(matches!(condition.as_ref(), m::Expr::Slot { slot, .. } if slot.ends_with(".compact")));
    assert_eq!(
        object_props(consequent).get("tone"),
        Some(&m::Expr::Literal {
            value: serde_json::json!("quiet")
        })
    );
    assert!(
        object_props(alternate).is_empty(),
        "absent arm adds no keys"
    );

    let known = frames[1];
    assert_eq!(
        element_text(&m::Node::Instance(known.clone())),
        "Known branch"
    );
    assert_eq!(
        known.props.get("label"),
        Some(&m::Expr::Literal {
            value: serde_json::json!("After")
        }),
        "a later explicit prop overrides both arms"
    );
    let m::Expr::Conditional {
        consequent,
        alternate,
        ..
    } = &known.prop_sources[0]
    else {
        panic!("known arms");
    };
    assert_eq!(
        object_props(consequent).get("tone"),
        Some(&m::Expr::Literal {
            value: serde_json::json!("quiet")
        })
    );
    assert_eq!(
        object_props(alternate).get("tone"),
        Some(&m::Expr::Literal {
            value: serde_json::json!("loud")
        })
    );

    let unknown = frames[2];
    assert_eq!(
        element_text(&m::Node::Instance(unknown.clone())),
        "Unknown branch"
    );
    assert_eq!(
        object_props(&unknown.prop_sources[0]).get("label"),
        Some(&m::Expr::Literal {
            value: serde_json::json!("Before")
        })
    );
    let m::Expr::Conditional {
        consequent,
        alternate,
        ..
    } = &unknown.prop_sources[1]
    else {
        panic!("unknown arm");
    };
    assert!(matches!(
        object_props(consequent).get("tone"),
        Some(m::Expr::Literal { .. })
    ));
    assert!(
        matches!(alternate.as_ref(), m::Expr::Slot { slot, .. } if slot.ends_with(".extra")),
        "the unknown arm stays a slot read"
    );

    let both = frames[3];
    assert_eq!(element_text(&m::Node::Instance(both.clone())), "Both keys");
    let m::Expr::Conditional {
        consequent,
        alternate,
        ..
    } = &both.prop_sources[0]
    else {
        panic!("both keys");
    };
    for arm in [consequent.as_ref(), alternate.as_ref()] {
        assert_eq!(
            object_props(arm).get("label"),
            Some(&m::Expr::Literal {
                value: serde_json::json!("Same")
            })
        );
    }
    assert_ne!(
        object_props(consequent).get("tone"),
        object_props(alternate).get("tone")
    );

    let explicit = frames[4];
    assert_eq!(
        element_text(&m::Node::Instance(explicit.clone())),
        "Explicit child"
    );
    let m::Expr::Conditional { consequent, .. } = &explicit.prop_sources[0] else {
        panic!("explicit child");
    };
    assert_eq!(
        object_props(consequent).get("children"),
        Some(&m::Expr::Literal {
            value: serde_json::json!("Spread child")
        }),
        "the spread still records its children value"
    );
    assert!(
        explicit
            .children
            .iter()
            .any(|child| element_text(child) == "Explicit child"),
        "authored JSX children stay on the instance"
    );

    let via_const = frames[5];
    assert_eq!(
        element_text(&m::Node::Instance(via_const.clone())),
        "Const spread"
    );
    assert!(matches!(
        &via_const.prop_sources[0],
        m::Expr::Conditional { consequent, alternate, .. }
            if object_props(consequent).contains_key("tone") && object_props(alternate).is_empty()
    ));
}

#[test]
fn static_object_spreads_keep_jsx_attribute_order() {
    let dir = tempfile::tempdir().expect("project");
    fs::write(
        dir.path().join("App.tsx"),
        r#"const spread = { label: "Spread", title: "Title" };
function Label({ label, ...rest }: { label?: string; title?: string }) {
  return <strong {...rest}>{label}</strong>;
}
export default function App() {
  return <main>
    <Label label="Before" {...spread} label="After" />
    <Label {...spread} label="OnlyAfter" />
  </main>;
}
"#,
    )
    .expect("fixture");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    let app = model
        .components
        .iter()
        .find(|component| component.name == "App")
        .expect("App");
    let m::Node::Element(root) = &app.root else {
        panic!("root")
    };
    let instances: Vec<_> = root
        .children
        .iter()
        .filter_map(|node| match node {
            m::Node::Instance(instance) => Some(instance),
            _ => None,
        })
        .collect();
    assert_eq!(instances.len(), 2);

    let first = instances[0];
    assert_eq!(
        first.props.get("label"),
        Some(&m::Expr::Literal {
            value: serde_json::json!("After")
        }),
        "the unordered tail is still the final named attribute"
    );
    assert_eq!(first.prop_sources.len(), 2, "{:#?}", first.prop_sources);
    assert_eq!(
        object_props(&first.prop_sources[0]).get("label"),
        Some(&m::Expr::Literal {
            value: serde_json::json!("Before")
        })
    );
    let m::Expr::Literal { value } = &first.prop_sources[1] else {
        panic!("static object spread must stay one ordered source")
    };
    assert_eq!(value["label"], serde_json::json!("Spread"));

    let second = instances[1];
    assert_eq!(second.prop_sources.len(), 1, "{:#?}", second.prop_sources);
    assert!(matches!(second.prop_sources[0], m::Expr::Literal { .. }));
    assert_eq!(
        second.props.get("label"),
        Some(&m::Expr::Literal {
            value: serde_json::json!("OnlyAfter")
        }),
        "the trailing named prop is applied after every ordered source"
    );
}

#[test]
fn jsx_prop_templates_around_spreads_have_unique_node_ids() {
    let dir = tempfile::tempdir().expect("project");
    fs::write(
        dir.path().join("App.tsx"),
        r#"const spread = { tone: "quiet" };
function Label({ leading, trigger, tone }: { leading?: React.ReactNode; trigger?: React.ReactNode; tone?: string }) {
  return <strong data-tone={tone}>{leading}{trigger}</strong>;
}
export default function App() {
  return <Label leading={<em>Before</em>} {...spread} trigger={<button>After</button>} />;
}
"#,
    )
    .expect("fixture");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    m::validate(&model).expect("prop templates must be materialized only once");

    let app = model
        .components
        .iter()
        .find(|component| component.name == "App")
        .expect("App");
    let m::Node::Instance(instance) = &app.root else {
        panic!("Label instance")
    };
    assert!(
        object_props(&instance.prop_sources[0]).contains_key("leading"),
        "the pre-spread template stays in the first ordered source"
    );
    assert!(
        instance.props.contains_key("trigger"),
        "the post-spread template stays the trailing named prop"
    );
    assert_eq!(
        instance.prop_sources.len(),
        2,
        "the tail is represented once by props, not cloned into propSources: {:#?}",
        instance.prop_sources
    );
}

#[test]
fn named_prop_aliases_preserve_public_calls_local_reads_and_defaults() {
    let dir = tempfile::tempdir().expect("project");
    fs::write(dir.path().join("App.tsx"), r#"
function Notice({tone: shade = "soft", heading: title = shade, ...rest}: { tone?: string; heading?: string }) {
  const tone = shade;
  return <section {...rest}><strong>{title}</strong><i>{shade}</i><small>{tone}</small></section>;
}
export default function App(){ return <main><Notice tone="loud" heading="Ready" /><Notice /></main>; }
    "#).expect("fixture");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    let notice = model
        .components
        .iter()
        .find(|c| c.name == "Notice")
        .expect("Notice");
    let shade = notice
        .slots
        .iter()
        .find(|s| s.name == "tone")
        .expect("public tone");
    let title = notice
        .slots
        .iter()
        .find(|s| s.name == "heading")
        .expect("public heading");
    assert!(matches!(&shade.initial, Some(m::Expr::Literal{value}) if value=="soft"));
    assert!(
        matches!(&title.initial, Some(m::Expr::Slot{slot,path}) if slot==&shade.id && path.is_empty())
    );
    assert!(
        notice
            .slots
            .iter()
            .all(|s| s.name != "shade" && s.name != "title")
    );
    assert!(notice.slots.iter().any(|slot| slot.name == "local:tone"));
    let tree = serde_json::to_string(&notice.root).expect("tree");
    assert!(tree.contains(&shade.id) && tree.contains(&title.id));
    let app = model
        .components
        .iter()
        .find(|c| c.name == "App")
        .expect("App");
    let m::Node::Element(root) = &app.root else {
        panic!("main")
    };
    assert!(
        matches!(&root.children[0],m::Node::Instance(call) if call.props.contains_key("tone") && call.props.contains_key("heading"))
    );
    assert!(matches!(&root.children[1], m::Node::Instance(_)));
}

#[test]
fn repeated_destructured_prop_is_diagnosed_without_invalidating_the_model() {
    let dir = tempfile::tempdir().expect("project");
    fs::write(
        dir.path().join("App.tsx"),
        r#"
function Note({ label: first = "One", label: second = "Two" }: { label?: string }) {
    return <p>{first} {second}</p>;
}
export default function App() { return <Note label="Shared" />; }
    "#,
    )
    .expect("fixture");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    assert!(
        model
            .diagnostics
            .iter()
            .any(|d| d.code == "repeated-destructured-prop")
    );
}

#[test]
fn static_catalog_lookup_requires_locale_namespace_key_and_json_module() {
    let dir = tempfile::tempdir().expect("project");
    fs::write(
        dir.path().join("messages.json"),
        r#"{"empty":"Shelf is empty","greeting":"Hello {name}"}"#,
    )
    .expect("catalog");
    fs::write(
        dir.path().join("App.tsx"),
        r#"
import catalog from "./messages.json";
const locale = "en";
const namespace = "notes";
const resources = { en: { notes: catalog } };
function useNotes() {
  return { t: (key: string) => resources[locale][namespace][key] };
}
function useRuntime(locale: string) {
  return { t: (key: string) => resources[locale][namespace][key] };
}
function useFlat() {
  return { t: (key: string) => catalog[key] };
}
function useRequired() {
  const bundled = require("./messages.json");
  const locale = "en";
  const namespace = "notes";
  const resources = { en: { notes: bundled } };
  return { t: (key: string) => resources[locale][namespace][key] };
}
export function Shelf() {
  const { t } = useNotes();
  return <h1>{t("empty")}</h1>;
}
export function Runtime(props: { locale: string }) {
  const { t } = useRuntime(props.locale);
  return <h1>{t("empty")}</h1>;
}
export function Flat() {
  const { t } = useFlat();
  return <h1>{t("empty")}</h1>;
}
export function Required() {
  const { t } = useRequired();
  return <h1>{t("empty")}</h1>;
}
export function Interpolated() {
  const { t } = useNotes();
  return <h1>{t("greeting", { name: "Ada" })}</h1>;
}
export function Dynamic() {
  const locale = "en";
  const bundled = require(`./${locale}.json`);
  return <h1>{bundled.empty}</h1>;
}
"#,
    )
    .expect("entry");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    assert!(
        model
            .diagnostics
            .iter()
            .all(|diagnostic| diagnostic.message != "./messages.json"),
        "static json import must not be an unresolved module: {:?}",
        model.diagnostics
    );
    let text = |name: &str| {
        let component = model
            .components
            .iter()
            .find(|component| component.name == name)
            .unwrap_or_else(|| panic!("missing {name}"));
        serde_json::to_string(&component.root).expect("tree")
    };
    let shelf = text("Shelf");
    assert!(
        shelf.contains("Shelf is empty"),
        "proven lookup must compile the catalog string: {shelf}"
    );
    let required = text("Required");
    assert!(
        required.contains("Shelf is empty"),
        "static require must compile the same catalog string: {required}"
    );
    for name in ["Runtime", "Flat", "Interpolated", "Dynamic"] {
        let tree = text(name);
        assert!(
            !tree.contains("Shelf is empty") && !tree.contains("Hello"),
            "{name} must stay unresolved: {tree}"
        );
    }
}

#[test]
fn empty_string_subscripts_use_index_expressions() {
    let dir = tempfile::tempdir().expect("temporary project");
    fs::write(
        dir.path().join("Settings.tsx"),
        r#"export default function Settings({fields}: {fields:any}) {
        const fallback = fields[""]; return <main>{fallback}{fields[""]}</main>;
    }"#,
    )
    .expect("fixture");
    let model = extract(dir.path(), Path::new("Settings.tsx")).expect("valid source model");
    let encoded = serde_json::to_value(&model.components).expect("model JSON");
    let component = &encoded[0];
    let fallback = component["slots"]
        .as_array()
        .expect("slots")
        .iter()
        .find(|slot| slot["name"] == "fallback")
        .expect("derived binding");
    assert_eq!(fallback["initial"]["kind"], "index");
    assert_eq!(fallback["initial"]["key"]["value"], "");
    let root = serde_json::to_string(&component["root"]).expect("render JSON");
    assert!(root.contains(r#""kind":"index""#));
}

#[test]
fn bare_package_stylesheet_uses_exports_and_marks_build_time_css_unresolved() {
    let dir = tempfile::tempdir().expect("project");
    let root = dir.path();
    let package = root.join("node_modules/palette");
    fs::create_dir_all(&package).expect("package");
    fs::write(
        package.join("package.json"),
        r#"{"exports":{".":{"style":"./source.css","import":"./unused.js"}}}"#,
    )
    .expect("manifest");
    fs::write(
        package.join("source.css"),
        ".surface { background-color: #112233; }",
    )
    .expect("plain package css");
    fs::write(
        root.join("base.css"),
        "@import \"palette\"; .elsewhere { background-color: #0000ff; }",
    )
    .expect("import");
    fs::write(
        root.join("App.tsx"),
        r#"import "./base.css"; export default function App() {
      return <main className="surface">Sample</main>;
    }"#,
    )
    .expect("component");
    let model = extract(root, Path::new("App.tsx")).expect("extract");
    assert!(
        model
            .files
            .iter()
            .any(|f| f.path == "node_modules/palette/source.css")
    );
    let component = model
        .components
        .iter()
        .find(|c| c.name == "App")
        .expect("component");
    let m::Node::Element(el) = &component.root else {
        panic!("root element")
    };
    assert!(
        el.style
            .iter()
            .any(|entry| entry.property == m::StyleProperty::Background
                && entry.value
                    == m::StyleValue::Color {
                        value: "#112233".into(),
                        css: None,
                    })
    );

    // Build-time-only syntax in an imported package stylesheet is not applied CSS.
    fs::write(
        package.join("source.css"),
        "@theme { --color-foam: #bed8; }",
    )
    .expect("build-time package css");
    let unbuilt = extract(root, Path::new("App.tsx")).expect("extract build-time css");
    assert!(
        unbuilt
            .files
            .iter()
            .any(|f| f.path == "node_modules/palette/source.css")
    );
    let unbuilt_app = unbuilt
        .components
        .iter()
        .find(|c| c.name == "App")
        .expect("component");
    let m::Node::Element(unbuilt_el) = &unbuilt_app.root else {
        panic!("root element")
    };
    assert!(
        unbuilt_el
            .unresolved_style
            .iter()
            .any(|s| s.text == "surface" && s.reason == "stylesheet needs a build"),
        "expected unresolved class with build reason: {:?}",
        unbuilt_el.unresolved_style
    );

    fs::write(
        package.join("package.json"),
        r#"{"exports":{".":"./other.js"},"style":"source.css"}"#,
    )
    .expect("manifest");
    let next = extract(root, Path::new("App.tsx")).expect("extract without public CSS");
    assert!(!next.files.iter().any(|f| f.path.ends_with("/source.css")));
}

fn component_named<'a>(model: &'a m::SourceModel, name: &str) -> &'a m::Component {
    model
        .components
        .iter()
        .find(|component| component.name == name)
        .unwrap_or_else(|| panic!("missing {name}"))
}

fn walk_nodes(node: &m::Node, visit: &mut impl FnMut(&m::Node)) {
    visit(node);
    for child in node.children() {
        walk_nodes(child, visit);
    }
}

fn tags_under(node: &m::Node, tag: &str) -> Vec<String> {
    let mut ids = Vec::new();
    walk_nodes(node, &mut |current| {
        if let m::Node::Element(element) = current
            && element.tag == tag
        {
            ids.push(element.id.clone());
        }
    });
    ids
}

const SUBMIT_CONTROL: &str = r#"function SubmitControl({
  children,
  stacked = false,
}: {
  children?: React.ReactNode;
  stacked?: boolean;
}) {
  const mark = (
    <>
      {children}
      <small>!</small>
    </>
  );
  const echo = <>{mark}</>;
  return (
    <button type="submit">
      {stacked ? (
        <strong>
          {mark}
          {echo}
        </strong>
      ) : (
        mark
      )}
    </button>
  );
}
export default function NoticePage() {
  return (
    <section>
      <SubmitControl>Send notice</SubmitControl>
      <SubmitControl stacked>Send notice</SubmitControl>
    </section>
  );
}
"#;

#[test]
fn immutable_jsx_consts_keep_outlets_in_both_conditional_arms() {
    let dir = tempfile::tempdir().expect("temp project");
    fs::write(dir.path().join("App.tsx"), SUBMIT_CONTROL).expect("entry");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    m::validate(&model).expect("valid model");
    let control = component_named(&model, "SubmitControl");
    assert!(
        control
            .slots
            .iter()
            .all(|slot| slot.name != "mark" && slot.name != "echo"),
        "proven JSX consts stay out of the external slot list: {:?}",
        control.slots
    );
    let children_slot = control
        .slots
        .iter()
        .find(|slot| slot.name == "children")
        .expect("children prop");
    assert_eq!(children_slot.ty, m::TypeRef::Node);
    let m::Node::Element(button) = &control.root else {
        panic!("button root: {:?}", control.root);
    };
    assert_eq!(button.tag, "button");
    let m::Node::Branch(branch) = &button.children[0] else {
        panic!("conditional child: {:?}", button.children);
    };
    let true_small = tags_under(&branch.arms[0].children[0], "small");
    let false_small = tags_under(&branch.arms[1].children[0], "small");
    assert_eq!(
        true_small.len(),
        2,
        "mark and echo both render on the true arm"
    );
    assert_eq!(false_small.len(), 1, "the false arm renders mark");
    assert!(
        tags_under(&branch.arms[0].children[0], "strong").len() == 1
            && tags_under(&branch.arms[1].children[0], "strong").is_empty()
    );
    let mut outlets = Vec::new();
    let mut ids = Vec::new();
    let mut small_at = Vec::new();
    walk_nodes(&control.root, &mut |node| {
        ids.push(node.id().to_owned());
        if let m::Node::Outlet(outlet) = node {
            outlets.push(outlet.slot.clone());
        }
        if let m::Node::Element(element) = node
            && element.tag == "small"
        {
            small_at.push(element.location.start);
        }
    });
    assert_eq!(outlets.len(), 3);
    assert!(outlets.iter().all(|slot| slot == &children_slot.id));
    let mut unique = ids.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), ids.len(), "each use has its own node id");
    assert!(small_at.iter().all(|start| *start < button.location.start));
    assert!(small_at.windows(2).all(|pair| pair[0] == pair[1]));
}

#[test]
fn unresolved_jsx_locals_are_not_treated_as_children() {
    let cases = [
        (
            "mutable",
            r#"export default function Page({ children }: { children?: React.ReactNode }) {
  let mark = <>{children}<small>!</small></>;
  return <button>{mark}</button>;
}"#,
        ),
        (
            "before declaration",
            r#"export default function Page({ children }: { children?: React.ReactNode }) {
  return <button>{mark}</button>;
  const mark = <>{children}<small>!</small></>;
}"#,
        ),
        (
            "shadowed",
            r#"export default function Page({ children }: { children?: React.ReactNode }) {
  const mark = <>{children}<small>!</small></>;
  if (children) {
    let mark = <em>shadow</em>;
    return <button>{mark}</button>;
  }
  return <button>{mark}</button>;
}"#,
        ),
        (
            "later let",
            r#"export default function Page({ children }: { children?: React.ReactNode }) {
  const mark = <>{children}<small>!</small></>;
  if (children) {
    return <button>{mark}</button>;
    let mark = <em>later</em>;
  }
  return <button>{mark}</button>;
}"#,
        ),
        (
            "destructured",
            r#"export default function Page({ children }: { children?: React.ReactNode }) {
  const mark = <>{children}<small>!</small></>;
  if (children) {
    const { mark } = { mark: <em>inner</em> };
    return <button>{mark}</button>;
  }
  return <button>{mark}</button>;
}"#,
        ),
        (
            "cyclic",
            r#"export default function Page() {
  const mark = <>{echo}</>;
  const echo = <>{mark}<small>!</small></>;
  return <button>{mark}</button>;
}"#,
        ),
        (
            "assigned",
            r#"export default function Page({ children }: { children?: React.ReactNode }) {
  const mark = <>{children}<small>!</small></>;
  mark = <em>changed</em>;
  return <button>{mark}</button>;
}"#,
        ),
        (
            "function value",
            r#"export default function Page() {
  const mark = () => <small>nope</small>;
  return <button>{mark}</button>;
}"#,
        ),
        (
            "uninvoked call",
            r#"export default function Page({ stacked = false }: { stacked?: boolean }) {
  const mark = () => <small>nope</small>;
  return <button>{stacked ? mark() : mark}</button>;
}"#,
        ),
        (
            "module const",
            r#"const mark = <small>nope</small>;
export default function Page() {
  return <button>{mark}</button>;
}"#,
        ),
    ];
    for (name, source) in cases {
        let dir = tempfile::tempdir().expect("temp project");
        fs::write(dir.path().join("App.tsx"), source).expect("entry");
        let model = extract(dir.path(), Path::new("App.tsx")).expect(name);
        m::validate(&model).expect(name);
        let page = component_named(&model, "Page");
        let root_tags = tags_under(&page.root, "small");
        if matches!(name, "shadowed" | "later let" | "destructured") {
            let m::Node::Branch(branch) = &page.root else {
                panic!("{name}: {:?}", page.root);
            };
            assert!(
                tags_under(&branch.arms[0].children[0], "small").is_empty(),
                "{name} inner let must hide the const"
            );
            assert!(
                tags_under(&branch.arms[0].children[0], "em").is_empty(),
                "{name} must not execute the shadowed initializer"
            );
            assert_eq!(tags_under(&branch.arms[1].children[0], "small").len(), 1);
        } else {
            assert!(
                root_tags.is_empty(),
                "{name} lowered a JSX const that is not proven: {:?}",
                page.root
            );
        }
        assert!(
            !matches!(page.root, m::Node::RenderFunction(_)),
            "{name} treated a function as a child"
        );
    }
}

#[test]
fn built_css_recovers_standard_css_constructs_and_applies_following_rules() {
    let cases = [
        (
            "named container query",
            "@container status (width>=88px){.note{display:block}}.icon{color:#112233}.card{color:#123456;padding:12px}",
        ),
        (
            "unquoted url declarations",
            "@font-face{font-family:Sans;src:url(../media/font-abc123.woff2)format(\"woff2\");font-display:swap}.icon{background-image:url(../media/icon-a.svg);color:#112233}.card{color:#123456;padding:12px}",
        ),
        (
            "attribute case-sensitivity flags",
            ".prose :where(ol[type=A s]):not(:where([class~=not-prose] *)){list-style-type:upper-alpha}ol[type=\"a\" i]{color:#445566}.icon{color:#112233}.card{color:#123456;padding:12px}",
        ),
        (
            "escaped space in :not attribute selector",
            ".box[data-dir=vertical]:not([class^=h-]):not([class*=\\ h-]){align-self:stretch}.icon{color:#112233}.card{color:#123456;padding:12px}",
        ),
        (
            "all four constructs combined",
            "@font-face{font-family:Sans;src:url(../media/font-abc123.woff2)format(\"woff2\");font-display:swap}@container status (width>=88px){.note{display:block}}.prose :where(ol[type=A s]):not(:where([class~=not-prose] *)){list-style-type:upper-alpha}.box[data-dir=vertical]:not([class^=h-]):not([class*=\\ h-]){align-self:stretch}.icon{background-image:url(../media/icon-a.svg);color:#112233}.card{color:#123456;padding:12px}",
        ),
    ];
    for (name, css) in cases {
        let dir = tempfile::tempdir().expect("temp project");
        fs::create_dir_all(dir.path().join("dist/assets")).expect("assets");
        fs::write(dir.path().join("dist/assets/bundle.css"), css).expect("built css");
        fs::write(
            dir.path().join("App.tsx"),
            "export default function App() { return <section className=\"card\"><span className=\"icon\">Hi</span></section>; }\n",
        )
        .expect("entry");
        let model = extract_with_css(
            dir.path(),
            Path::new("App.tsx"),
            Some(Path::new("dist/assets/bundle.css")),
        )
        .unwrap_or_else(|err| panic!("{name}: expected recovery, got: {err}"));
        m::validate(&model).expect(name);
        assert!(
            model
                .diagnostics
                .iter()
                .all(|d| d.code != "unsupported-stylesheet"),
            "{name}: unexpected unsupported-stylesheet diagnostic: {:#?}",
            model.diagnostics
        );
        let app = component_named(&model, "App");
        let m::Node::Element(card) = &app.root else {
            panic!("{name}: App root must remain an element");
        };
        assert!(
            card.style.iter().any(|d| {
                d.property == m::StyleProperty::Color
                    && d.value
                        == m::StyleValue::Color {
                            value: "#123456".into(),
                            css: None,
                        }
            }),
            "{name}: missing .card color: {:#?}",
            card.style
        );
        assert!(
            card.style.iter().any(|d| {
                d.property == m::StyleProperty::PaddingTop
                    && d.value
                        == m::StyleValue::Length {
                            value: 12.,
                            unit: m::LengthUnit::Px,
                        }
            }),
            "{name}: missing .card padding: {:#?}",
            card.style
        );
        let m::Node::Element(icon) = &card.children[0] else {
            panic!("{name}: expected .icon child element");
        };
        assert!(
            icon.style.iter().any(|d| {
                d.property == m::StyleProperty::Color
                    && d.value
                        == m::StyleValue::Color {
                            value: "#112233".into(),
                            css: None,
                        }
            }),
            "{name}: missing .icon color: {:#?}",
            icon.style
        );
    }
}

#[test]
fn built_css_skips_remote_imports_and_records_a_diagnostic() {
    for (import, url, column) in [
        (
            r#"@import "https://localhost/font.css";"#,
            "https://localhost/font.css",
            10,
        ),
        (
            r#"@import url(http://localhost/font.css);"#,
            "http://localhost/font.css",
            13,
        ),
    ] {
        let dir = tempfile::tempdir().expect("temp project");
        fs::create_dir_all(dir.path().join("dist/assets")).expect("assets");
        fs::write(
            dir.path().join("App.tsx"),
            "export default function App() { return <section className=\"card\">Hi</section>; }\n",
        )
        .expect("entry");
        fs::write(
            dir.path().join("dist/assets/bundle.css"),
            format!("{import}\n.card{{color:#123456}}"),
        )
        .expect("built css");
        let model = extract_with_css(
            dir.path(),
            Path::new("App.tsx"),
            Some(Path::new("dist/assets/bundle.css")),
        )
        .expect("remote import must not abort extraction");
        m::validate(&model).expect("valid model");
        let found: Vec<_> = model
            .diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.code == "remote-stylesheet-import")
            .collect();
        assert_eq!(found.len(), 1, "{:#?}", model.diagnostics);
        assert_eq!(found[0].message, url);
        let location = found[0].location.as_ref().expect("import location");
        assert_eq!(location.file, "dist/assets/bundle.css");
        assert_eq!(location.line, 1);
        assert_eq!(location.column, column);
        let app = component_named(&model, "App");
        let m::Node::Element(card) = &app.root else {
            panic!("App root must remain an element");
        };
        assert!(
            card.style.iter().any(|declaration| {
                declaration.property == m::StyleProperty::Color
                    && declaration.value
                        == (m::StyleValue::Color {
                            value: "#123456".into(),
                            css: None,
                        })
            }),
            "rules after the remote import must still apply: {:#?}",
            card.style
        );
    }
}

#[test]
fn built_css_unbundled_local_imports_and_malformed_constructs_degrade_without_aborting() {
    let dir = tempfile::tempdir().expect("temp project");
    fs::create_dir_all(dir.path().join("dist/assets")).expect("assets");
    fs::write(
        dir.path().join("App.tsx"),
        "export default function App() { return <section className=\"card\">Hi</section>; }\n",
    )
    .expect("entry");
    let css_path = dir.path().join("dist/assets/bundle.css");

    fs::write(
        &css_path,
        "@import \"./missing.css\";\n@container status (width>=88px){.note{display:block}}.card{color:#123456}",
    )
    .expect("unbundled local css");
    let model = extract_with_css(
        dir.path(),
        Path::new("App.tsx"),
        Some(Path::new("dist/assets/bundle.css")),
    )
    .expect("unbundled local @import must degrade without aborting");
    m::validate(&model).expect("valid model");
    assert!(
        model
            .diagnostics
            .iter()
            .any(|d| d.code == "unbundled-stylesheet-import"),
        "expected unbundled-stylesheet-import diagnostic: {:?}",
        model.diagnostics
    );
    let unreadable = &model
        .document_style
        .as_ref()
        .expect("document_style")
        .style_evidence[0]
        .unreadable_stylesheets;
    assert!(
        unreadable
            .iter()
            .any(|s| s.href == "dist/assets/bundle.css"),
        "expected incomplete style evidence for bundle.css: {unreadable:?}"
    );

    fs::write(
        &css_path,
        "@container status (width>=88px){.note{display:block}}.card{color:#123456}",
    )
    .expect("bundled css");
    let model = extract_with_css(
        dir.path(),
        Path::new("App.tsx"),
        Some(Path::new("dist/assets/bundle.css")),
    )
    .expect("removing the leading local @import should recover");
    m::validate(&model).expect("valid model");
    assert!(
        model.document_style.as_ref().is_none_or(|doc| doc
            .style_evidence
            .iter()
            .all(|e| e.unreadable_stylesheets.is_empty())),
        "clean CSS must not carry unreadable stylesheets"
    );

    for bad_css in [
        ".card{color:#123456",
        ".card{color:}",
        "@container status (width>=88px){.note{color:}}",
        "@container none (width>=88px){.note{display:block}}",
        "@container 123 (width>=88px){.note{display:block}}",
        ".icon{background-image:url(../media/icon-a.svg}",
        "@font-face{src:url(../media/font.woff2)format(\"woff2\"}",
        "ol[type=A bogus]{color:#112233}",
        ".a]){color:#112233}",
        ".a:not([class*=\\ h-){height:10px}",
    ] {
        fs::write(&css_path, bad_css).expect("bad css");
        let model = extract_with_css(
            dir.path(),
            Path::new("App.tsx"),
            Some(Path::new("dist/assets/bundle.css")),
        )
        .unwrap_or_else(|err| panic!("malformed CSS must not abort map ({bad_css}): {err}"));
        m::validate(&model).expect("valid model");
        assert!(
            model
                .diagnostics
                .iter()
                .any(|d| d.code == "unparseable-built-css"),
            "expected unparseable-built-css diagnostic for: {bad_css}"
        );
        let unreadable = &model
            .document_style
            .as_ref()
            .expect("document_style")
            .style_evidence[0]
            .unreadable_stylesheets;
        assert!(
            unreadable
                .iter()
                .any(|s| s.href == "dist/assets/bundle.css"),
            "expected incomplete style evidence for {bad_css}: {unreadable:?}"
        );
    }
}

#[test]
fn unparseable_rule_in_built_css_maps_with_affected_rule_unknown_and_siblings_intact() {
    let dir = tempfile::tempdir().expect("temp project");
    fs::create_dir_all(dir.path().join("dist/assets")).expect("assets");
    fs::write(
        dir.path().join("App.tsx"),
        r#"export default function App() {
  return (
    <main>
      <div className="good">OK</div>
      <div className="bad">Broken</div>
    </main>
  );
}
"#,
    )
    .expect("entry");
    fs::write(
        dir.path().join("dist/assets/bundle.css"),
        ".good{color:#123456}.bad{color:}",
    )
    .expect("css");
    let model = extract_with_css(
        dir.path(),
        Path::new("App.tsx"),
        Some(Path::new("dist/assets/bundle.css")),
    )
    .expect("map must succeed with unparseable rule");
    m::validate(&model).expect("valid model");
    let screen = model.screens.first().expect("screen");
    let expanded = dui_expand::expand_model(
        &model,
        &dui_expand::ExpandOptions {
            component: screen.component.clone(),
            values: dui_expand::input_values(
                &serde_json::json!({"states":{"default":{"slots":{}}}}),
                None,
            )
            .expect("inputs"),
            viewport: Some(dui_expand::Viewport {
                width: 800.0,
                height: Some(600.0),
                initial_font_size: 16.0,
                color_scheme: None,
                media: dui_expand::MediaEnvironment::default(),
            }),
            root_font_size: None,
            settled_execution: false,
            proven_container_inline_sizes: Default::default(),
        },
    )
    .expect("expand screen");
    let app = expanded
        .model
        .components
        .iter()
        .find(|c| c.id == screen.component)
        .expect("component");
    let m::Node::Element(main) = &app.root else {
        panic!("expected main element");
    };
    let good = main
        .children
        .iter()
        .find_map(|c| match c {
            m::Node::Element(el)
                if el
                    .class_evidence
                    .as_ref()
                    .is_some_and(|e| e.classes.iter().any(|c| c.name == "good")) =>
            {
                Some(el)
            }
            _ => None,
        })
        .expect("good div");
    assert!(
        good.style.iter().any(|d| {
            d.property == m::StyleProperty::Color
                && d.value
                    == m::StyleValue::Color {
                        value: "#123456".into(),
                        css: None,
                    }
        }),
        "sibling valid rule must still resolve: {:#?}",
        good.style
    );
    let bad = main
        .children
        .iter()
        .find_map(|c| match c {
            m::Node::Element(el)
                if el
                    .class_evidence
                    .as_ref()
                    .is_some_and(|e| e.classes.iter().any(|c| c.name == "bad")) =>
            {
                Some(el)
            }
            _ => None,
        })
        .expect("bad div");
    assert!(
        bad.style
            .iter()
            .filter(|d| d.property == m::StyleProperty::Color)
            .all(|d| matches!(d.value, m::StyleValue::Unresolved { .. })),
        "unparseable rule must stay unknown/unresolved: {:#?}",
        bad.style
    );
    let evidence = &expanded
        .model
        .document_style
        .as_ref()
        .expect("document_style")
        .style_evidence;
    assert!(
        evidence.iter().any(|e| {
            e.screen == screen.id
                && e.unreadable_stylesheets
                    .iter()
                    .any(|s| s.href == "dist/assets/bundle.css")
        }),
        "screen must carry #836 incomplete style evidence marker: {evidence:#?}"
    );
}

#[test]
fn merged_typescript_interfaces_produce_one_item_schema() {
    let dir = tempfile::tempdir().expect("temp project");
    fs::write(
        dir.path().join("model.ts"),
        "export interface Options { font: string; }\nexport interface Options { font: string; ligatures: boolean; }\n",
    )
    .expect("model");
    fs::write(
        dir.path().join("App.tsx"),
        "import type { Options } from './model';\nexport default function App(_props: { opts?: Options }) { return <div>Hi</div>; }\n",
    )
    .expect("entry");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    m::validate(&model).expect("valid model");
    let schemas: Vec<_> = model
        .item_schemas
        .iter()
        .filter(|s| s.id == "model.ts#Options")
        .collect();
    assert_eq!(schemas.len(), 1);
    let field_names: Vec<&str> = schemas[0].fields.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(field_names, vec!["font", "ligatures"]);
}

#[test]
fn class_before_a_closed_rest_spread_keeps_ordered_class_evidence() {
    let dir = tempfile::tempdir().expect("temp project");
    fs::write(
        dir.path().join("App.tsx"),
        r#"function Button({ className = "", ...props }: any) {
  return <button className={"base " + className} {...props}>OK</button>;
}
export default function App() {
  return <Button className="caller" data-x="1" />;
}
"#,
    )
    .expect("entry");
    let model = extract(dir.path(), Path::new("App.tsx")).expect("extract");
    let component = model
        .components
        .iter()
        .find(|component| component.name == "App")
        .expect("App")
        .id
        .clone();
    let expanded = dui_expand::expand_model(
        &model,
        &dui_expand::ExpandOptions {
            component,
            values: dui_expand::input_values(
                &serde_json::json!({"states":{"default":{"slots":{}}}}),
                None,
            )
            .expect("inputs"),
            viewport: Some(dui_expand::Viewport {
                width: 800.0,
                height: Some(600.0),
                initial_font_size: 16.0,
                color_scheme: None,
                media: dui_expand::MediaEnvironment::default(),
            }),
            root_font_size: None,
            settled_execution: false,
            proven_container_inline_sizes: Default::default(),
        },
    )
    .expect("expansion");
    fn find_button(node: &m::Node) -> Option<&m::Element> {
        match node {
            m::Node::Element(element) if element.tag == "button" => Some(element),
            m::Node::Element(element) => element.children.iter().find_map(find_button),
            m::Node::Fragment(fragment) => fragment.children.iter().find_map(find_button),
            _ => None,
        }
    }
    let root = &expanded
        .model
        .components
        .iter()
        .find(|component| component.id == expanded.report.component)
        .expect("expanded component")
        .root;
    let button = find_button(root).expect("button");
    let evidence = button.class_evidence.as_ref().expect("class evidence");
    for class in ["base", "caller"] {
        assert!(
            evidence.classes.iter().any(|fact| {
                fact.name == class && fact.presence == m::ElementClassPresence::Present
            }),
            "missing present class {class}: {evidence:#?}"
        );
    }
}

#[test]
fn resolved_router_outlet_remains_an_outlet_element() {
    let dir = tempfile::tempdir().expect("project");
    let root = dir.path();
    let package = root.join("node_modules/react-router");
    fs::create_dir_all(&package).expect("package");
    fs::write(
        package.join("index.js"),
        r#"export { Outlet } from "./components.js";"#,
    )
    .expect("package index");
    fs::write(
        package.join("components.js"),
        r#"export function Outlet(props) { return null; }"#,
    )
    .expect("package component");
    fs::write(
        root.join("App.tsx"),
        r#"import { Outlet } from "react-router";
        export default function App() { return <main><Outlet /></main>; }"#,
    )
    .expect("component");
    let model = extract(root, Path::new("App.tsx")).expect("extract");
    let app = model
        .components
        .iter()
        .find(|component| component.name == "App")
        .expect("App");
    fn contains_outlet(node: &m::Node) -> bool {
        match node {
            m::Node::Element(element) => {
                element.tag == "Outlet" || element.children.iter().any(contains_outlet)
            }
            m::Node::Fragment(fragment) => fragment.children.iter().any(contains_outlet),
            m::Node::Branch(branch) => branch
                .arms
                .iter()
                .any(|arm| arm.children.iter().any(contains_outlet)),
            _ => false,
        }
    }
    assert!(
        contains_outlet(&app.root),
        "a resolved router Outlet must remain the router outlet element, not a package invocation: {:#?}",
        app.root
    );
}
