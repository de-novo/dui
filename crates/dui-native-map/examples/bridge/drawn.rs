//! Recorded drawing calls from the tools that run a platform's own drawing beside them.
use dui_native_map::{
    FactValue,
    drawing::calls::{Size, convert},
};
use serde::Deserialize;
use serde_json::{Value as V, json};

/// How deep a request may nest: what the stack of the Wasm module has room for.
pub const MOST_DEPTH: usize = 1024;

/// How deep the lists and records of a JSON text nest.
pub fn depth(json: &[u8]) -> usize {
    let (mut now, mut most, mut quoted, mut escaped) = (0usize, 0, false, false);
    for byte in json {
        match byte {
            _ if escaped => escaped = false,
            b'\\' => escaped = quoted,
            b'"' => quoted = !quoted,
            b'[' | b'{' if !quoted => {
                now += 1;
                most = most.max(now)
            }
            b']' | b'}' if !quoted => now = now.saturating_sub(1),
            _ => {}
        }
    }
    most
}

#[derive(Deserialize)]
pub struct Calls {
    #[serde(default)]
    facts: Vec<FactValue>,
    #[serde(default)]
    width: Option<f64>,
    #[serde(default)]
    height: Option<f64>,
    source: Option<String>,
}
impl Calls {
    /// The drawing, or the reason why there is none as a text.
    pub fn reply(&self) -> V {
        let size = Size {
            width: self.width.unwrap_or(f64::NAN),
            height: self.height.unwrap_or(f64::NAN),
        };
        match convert(&self.facts, size, self.source.as_deref()) {
            Err(reason) => json!(reason),
            Ok(drawing) => {
                let mut drawing = json!(drawing);
                recorded(&mut drawing);
                drawing
            }
        }
    }
}
/// A line without dashes has no phase in the records of the hosts.
fn recorded(v: &mut V) {
    match v {
        V::Array(items) => items.iter_mut().for_each(recorded),
        V::Object(fields) => {
            if !fields.contains_key("dash") {
                fields.remove("dashOffset");
            }
            fields.values_mut().for_each(recorded)
        }
        V::Null | V::Bool(_) | V::Number(_) | V::String(_) => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layers(count: usize) -> V {
        let leaf = json!({"platform":"Compose","path":"androidx.compose.ui.graphics.Canvas.drawRect",
            "value":{"rect":{"left":1,"top":1,"right":9,"bottom":9}}});
        (0..count).fold(leaf, |inner, _| {
            let layer = json!({"size":{"width":9,"height":9},"facts":[inner]});
            json!({"platform":"Compose","value":{"layer":layer},
                "path":"androidx.compose.ui.graphics.layer.GraphicsLayerKt.drawLayer"})
        })
    }
    fn reply(count: usize) -> V {
        convert(layers(count))
    }
    fn convert(fact: V) -> V {
        let register = crate::Register::new(crate::AREAS).expect("drawing registry");
        let request = json!({"calls":{"facts":[fact],"width":9,"height":9}});
        let bytes = serde_json::to_vec(&request).expect("request");
        let reply = crate::convert(&register, &bytes).expect("conversion");
        serde_json::from_slice(&reply).expect("reply")
    }

    #[test]
    fn a_phase_without_dashes_is_not_written() {
        let stroke = |dash: V| {
            let paint = json!({"style":"stroke","dash":dash});
            let drawn = convert(json!({"platform":"Compose",
                "path":"androidx.compose.ui.graphics.Canvas.drawRect",
                "value":{"rect":{"left":1,"top":1,"right":9,"bottom":9},"paint":paint}}));
            drawn["commands"][0]["stroke"].clone()
        };
        let plain = stroke(json!({"intervals":[],"phase":2}));
        assert!(plain["width"].is_number(), "{plain}");
        assert!(plain.get("dash").is_none() && plain.get("dashOffset").is_none());
        assert_eq!(
            stroke(json!({"intervals":[3,2],"phase":2}))["dashOffset"],
            2.
        );
    }

    /// A stack as large as a drawing at the limit needs without optimization.
    #[test]
    fn drawings_nest_past_the_default_of_the_reader_up_to_a_named_limit() {
        let run = || {
            let drawn = reply(240);
            let commands = drawn["commands"].as_array().expect("commands");
            let fills = commands.iter().filter(|c| c["op"] == "fill").count();
            let layers = commands.iter().filter(|c| c["op"] == "beginLayer").count();
            assert_eq!((fills, layers), (1, 240));
            assert_eq!(reply(300), "The recorded drawing is nested too deep");
        };
        std::thread::Builder::new()
            .stack_size(64 << 20)
            .spawn(run)
            .expect("a thread")
            .join()
            .expect("deep drawings")
    }
}
