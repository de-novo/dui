//! A vector icon keeps its geometry in the expanded model and the shared layout. The viewer's
//! screen also contains its controls, so it is not compared with the native pixels.
use super::{Fixture, Mounted, Result, Value, array, json, string, tree};
use regex::Regex;

const TAGS: [&str; 5] = ["svg", "g", "circle", "path", "foreignObject"];
fn counts(root: &Value) -> Value {
    let count = |tag: &str| (tag.to_owned(), json!(tree::tagged(root, tag).len()));
    Value::Object(TAGS.map(count).into_iter().collect())
}
fn number(value: &Value, key: &str) -> Result<f64> {
    let found = value[key].as_f64();
    found.ok_or_else(|| format!("missing {key}: {value}").into())
}
/// Whether two pixels differ. A transparent pixel has no color.
fn has_ink(png: &[u8]) -> Result<bool> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(png));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info()?;
    let mut bytes = vec![0; reader.output_buffer_size().ok_or("image is too large")?];
    let info = reader.next_frame(&mut bytes)?;
    bytes.truncate(info.buffer_size());
    let alpha = info.color_type.samples() % 2 == 0;
    let mut pixels = bytes
        .chunks_exact(info.color_type.samples())
        .map(|pixel| (!alpha || pixel.last() != Some(&0)).then_some(pixel));
    let first = pixels.next();
    Ok(pixels.any(|pixel| Some(pixel) != first))
}

pub(in super::super) struct Icon;
impl Fixture for Icon {
    const NAME: &'static str = "vector-icon";
    const SOURCE: &'static str = "index.html";
    const NATIVE: &'static str = "index.html";
    const TEXT: &'static str = "Vector icon";
    const EXPRESSION: &'static str = r#"(() => {
  const svg = document.querySelector("svg");
  const circle = document.querySelector("circle");
  const path = document.querySelector("path");
  const read = (el, names) => Object.fromEntries(names.map((name) => [name, el ? el.getAttribute(name) : null]));
  const size = (box) => box && { x: box.x, y: box.y, width: box.width, height: box.height };
  const count = (tag) => [tag, document.querySelectorAll(tag).length];
  return {
    counts: Object.fromEntries(["svg", "g", "circle", "path", "foreignObject"].map(count)),
    namespace: svg ? svg.namespaceURI : null,
    heading: (document.querySelector("h1")?.textContent ?? "").trim(),
    svg: read(svg, ["viewBox"]),
    circle: read(circle, ["cx", "cy", "r", "fill"]),
    path: read(path, ["d", "stroke", "stroke-width"]),
    bbox: size(circle && circle.getBBox ? circle.getBBox() : null),
    rect: size(svg ? svg.getBoundingClientRect() : null),
  };
})()"#;

    fn archived(&self, model: &Value) -> Result {
        let mut found = [0; 5];
        for component in array(&model["components"]) {
            for (count, tag) in found.iter_mut().zip(TAGS) {
                *count += tree::tagged(&component["root"], tag).len();
            }
        }
        let [svg, _, circle, path, foreign] = found;
        ensure!(
            svg == 1 && circle >= 1 && path >= 1,
            "lost a shape: {found:?}"
        );
        ensure!(foreign == 0, "the icon must stay outside foreignObject");
        Ok(())
    }
    fn native(&self, view: &Value) -> Result {
        assert_eq!(view["counts"]["svg"], 1, "{view}");
        assert_eq!(view["counts"]["foreignObject"], 0, "{view}");
        assert_eq!(view["svg"]["viewBox"], "0 0 24 24");
        assert_eq!(view["namespace"], "http://www.w3.org/2000/svg");
        Ok(())
    }
    fn view(&self, root: &Value) -> Value {
        let icon = tree::first(root, "svg");
        assert_eq!(tree::attribute(icon, "href"), None);
        assert_eq!(tree::tagged(icon, "script").len(), 0);
        let name = Regex::new(r"(?i)^(?:xlink:)?href$|^on").expect("pattern");
        let reference = Regex::new(r"(?i)url\s*\(|https?:").expect("pattern");
        for node in tree::nodes(icon, None) {
            for (key, prop) in node["props"].as_object().into_iter().flatten() {
                assert!(!name.is_match(key), "{key} in {node}");
                assert!(!reference.is_match(&prop["value"].to_string()), "{node}");
            }
        }
        let group = tree::first(icon, "g");
        let read = |node: &Value, names: &[&str]| -> Value {
            let fields = names.iter().map(|name| {
                let value = tree::attribute(node, name);
                ((*name).to_owned(), json!(value))
            });
            Value::Object(fields.collect())
        };
        json!({
            "counts": counts(root),
            "heading": tree::text(tree::first(root, "h1")).trim(),
            "svg": read(icon, &["viewBox"]),
            "circle": read(tree::first(group, "circle"), &["cx", "cy", "r", "fill"]),
            "path": read(tree::first(group, "path"), &["d", "stroke", "stroke-width"]),
        })
    }
    fn shows(&self, view: &Value, native: &Value, text: &str) {
        assert_eq!(view["heading"], text);
        for key in ["counts", "svg", "circle", "path"] {
            assert_eq!(view[key], native[key], "{key}");
        }
        let given = |key: &str| {
            let value = string(&view["circle"][key]).parse::<f64>();
            value.expect("circle number")
        };
        let (cx, cy, r) = (given("cx"), given("cy"), given("r"));
        let expected = [
            ("x", cx - r),
            ("y", cy - r),
            ("width", 2.0 * r),
            ("height", 2.0 * r),
        ];
        for (key, value) in expected {
            assert_eq!(native["bbox"][key].as_f64(), Some(value), "{key}: {native}");
        }
    }
    fn edit(&self, source: &str, text: &str, _index: u32) -> String {
        source.replacen(">Vector icon</h1>", &format!(">{text}</h1>"), 1)
    }
    fn mounted(&self, mounted: Mounted) -> Result<Value> {
        let Mounted {
            c,
            page,
            url,
            picture,
            native,
            size: (width, height),
        } = mounted;
        let icon = tree::first(&picture.root, "svg");
        let boxes = json!(tree::layout(c, &picture.model, width, height)?);
        let icon = super::super::find(&boxes, "id", icon["id"].clone());
        assert_eq!(icon["visible"], true, "{icon}");
        for key in ["x", "y", "width", "height"] {
            let distance = number(icon, key)? - number(&native["rect"], key)?;
            assert!(distance.abs() < 0.01, "{key}: {icon} and {native}");
        }
        let loaded = page
            .evaluate(r#"performance.getEntriesByType("resource").map((entry) => entry.name)"#)?;
        let own = format!("{url}/");
        let foreign: Vec<_> = array(&loaded)
            .iter()
            .map(string)
            .filter(|entry| {
                let local = [own.as_str(), "data:", "blob:", "chrome-extension:"];
                !local.iter().any(|start| entry.starts_with(start))
            })
            .collect();
        ensure!(foreign.is_empty(), "the viewer loaded {foreign:?}");
        let screen = page.screenshot()?;
        ensure!(has_ink(&screen)?, "the viewer is blank");
        assert_eq!(super::super::png_size(&screen)?, (width, height));
        Ok(json!({"box":icon}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_visible_differences_are_ink() {
        let png = |pixels: [[u8; 4]; 2]| {
            let mut bytes = Vec::new();
            let mut encoder = png::Encoder::new(&mut bytes, 2, 1);
            encoder.set_color(png::ColorType::Rgba);
            let mut writer = encoder.write_header().expect("header");
            writer.write_image_data(&pixels.concat()).expect("pixels");
            writer.finish().expect("end");
            bytes
        };
        let ink = |pixels| has_ink(&png(pixels)).expect("image");
        assert!(ink([[1, 2, 3, 255], [1, 2, 4, 255]]));
        assert!(ink([[1, 2, 3, 255], [1, 2, 3, 0]]));
        assert!(!ink([[1, 2, 3, 0], [9, 9, 9, 0]]));
        assert!(!ink([[1, 2, 3, 255], [1, 2, 3, 255]]));
    }
}
