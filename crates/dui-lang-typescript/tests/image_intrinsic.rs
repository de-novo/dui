use dui_core::source_model as m;
use std::{fs, path::Path};

fn write_text(dir: &Path, rel: &str, text: &str) {
    write(dir, rel, text.as_bytes());
}

fn write(dir: &Path, rel: &str, bytes: &[u8]) {
    let path = dir.join(rel);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("parent");
    }
    fs::write(path, bytes).expect("write");
}

fn png(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 13];
    bytes.extend_from_slice(b"IHDR");
    bytes.extend_from_slice(&width.to_be_bytes());
    bytes.extend_from_slice(&height.to_be_bytes());
    bytes.extend_from_slice(&[8, 2, 0, 0, 0]);
    bytes
}

fn jpeg(width: u16, height: u16) -> Vec<u8> {
    let mut bytes = vec![0xff, 0xd8, 0xff, 0xc0, 0x00, 0x0b, 0x08];
    bytes.extend_from_slice(&height.to_be_bytes());
    bytes.extend_from_slice(&width.to_be_bytes());
    bytes.extend_from_slice(&[1, 3, 0x11, 0x00]);
    bytes
}

fn extract(dir: &Path) -> m::SourceModel {
    let model = dui_lang_typescript::extract(dir, Path::new("App.tsx")).expect("extract");
    m::validate(&model).expect("valid model");
    model
}

fn images<'a>(model: &'a m::SourceModel) -> Vec<&'a m::Element> {
    let mut found = Vec::new();
    fn walk<'a>(node: &'a m::Node, found: &mut Vec<&'a m::Element>) {
        if let m::Node::Element(element) = node
            && element.tag == "img"
        {
            found.push(element);
        }
        for child in node.children() {
            walk(child, found);
        }
    }
    for component in &model.components {
        walk(&component.root, &mut found);
    }
    found
}

fn number(expr: Option<&m::Expr>) -> Option<u64> {
    match expr {
        Some(m::Expr::Literal { value }) => value.as_u64(),
        _ => None,
    }
}

#[test]
fn local_png_sources_receive_intrinsic_dimensions() {
    let dir = tempfile::tempdir().expect("fixture");
    write(dir.path(), "img/hero.png", &png(640, 320));
    write(dir.path(), "public/img/public.png", &png(800, 400));
    write(dir.path(), "img/photo.jpg", &jpeg(200, 100));
    write_text(
        dir.path(),
        "App.tsx",
        r#"
export default function App({src = "img/slot.png"}) {
  return <main>
    <img id="direct" src="img/hero.png"/>
    <img id="public-file" src="/img/public.png"/>
    <img id="jpeg" src="img/photo.jpg"/>
    <img id="remote" src="https://example.com/a.png"/>
    <img id="escape" src="../outside.png"/>
  </main>;
}
"#,
    );
    let model = extract(dir.path());
    let images = images(&model);
    let direct = &images[0].props;
    assert_eq!(number(direct.get("intrinsicWidth")), Some(640));
    assert_eq!(number(direct.get("intrinsicHeight")), Some(320));
    let public = &images[1].props;
    assert_eq!(number(public.get("intrinsicWidth")), Some(800));
    assert_eq!(number(public.get("intrinsicHeight")), Some(400));
    let jpeg = &images[2].props;
    assert_eq!(number(jpeg.get("intrinsicWidth")), Some(200));
    assert_eq!(number(jpeg.get("intrinsicHeight")), Some(100));
    for (index, id) in [(3, "remote"), (4, "escape")] {
        let props = &images[index].props;
        assert!(!props.contains_key("intrinsicWidth"), "{id}");
        assert!(!props.contains_key("intrinsicHeight"), "{id}");
    }
}

#[test]
fn image_dimensions_can_flow_through_a_literal_default_prop() {
    let dir = tempfile::tempdir().expect("fixture");
    write(dir.path(), "img/slot.png", &png(320, 200));
    write_text(
        dir.path(),
        "App.tsx",
        r#"
function Card({src = "img/slot.png"}) {
  return <img id="through-slot" src={src}/>;
}
export default function App() {
  return <Card/>;
}
"#,
    );
    let model = extract(dir.path());
    let props = &images(&model)[0].props;
    assert_eq!(number(props.get("intrinsicWidth")), Some(320));
    assert_eq!(number(props.get("intrinsicHeight")), Some(200));
}
