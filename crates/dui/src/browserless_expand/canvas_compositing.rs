//! The compositing state of a recorded Canvas 2D frame: the composite operation and the
//! shadow (HTML Standard, "Compositing" and "Shadows"). A paint takes both as they are when
//! it is drawn. The shadow's blur is `shadowBlur`, whose Gaussian has half of it as its
//! standard deviation; a shadow is kept only when its blur or offset is not zero, as a
//! shadow color alone draws nothing.

use dui_core::source_model as sm;
use serde_json::Value;

#[derive(Clone)]
pub(super) struct Compositing {
    blend: Result<sm::DrawBlend, String>,
    shadow_color: Result<String, String>,
    shadow_blur: f64,
    shadow_offset: (f64, f64),
    filter: Option<String>,
}

impl Default for Compositing {
    fn default() -> Self {
        Compositing {
            blend: Ok(sm::DrawBlend::SourceOver),
            shadow_color: Ok("#00000000".to_owned()),
            shadow_blur: 0.0,
            shadow_offset: (0.0, 0.0),
            filter: None,
        }
    }
}

impl Compositing {
    /// Takes a state the frame set; `false` when the name is not compositing state.
    pub(super) fn set(&mut self, name: &str, value: &Value) -> bool {
        let text = value.as_str().unwrap_or_default();
        let number = value.as_f64().unwrap_or_default();
        match name {
            "globalCompositeOperation" => {
                self.blend = serde_json::from_value(Value::String(text.to_owned()))
                    .map_err(|_| format!("the composite operation {text:?} is not modeled"));
            }
            "shadowColor" => self.shadow_color = super::canvas_drawing::color_text(text),
            "shadowBlur" => self.shadow_blur = number,
            "shadowOffsetX" => self.shadow_offset.0 = number,
            "shadowOffsetY" => self.shadow_offset.1 = number,
            "filter" => self.filter = (text != "none").then(|| text.to_owned()),
            _ => return false,
        }
        true
    }

    /// The blend and shadow of a paint drawn now, or the state and reason that the model
    /// cannot express.
    pub(super) fn paint(
        &self,
    ) -> Result<(sm::DrawBlend, Option<sm::DrawShadow>), (&'static str, String)> {
        if let Some(filter) = &self.filter {
            return Err((
                "filter",
                format!("the canvas filter {filter:?} is not modeled"),
            ));
        }
        let blend = self
            .blend
            .clone()
            .map_err(|reason| ("globalCompositeOperation", reason))?;
        let (x, y) = self.shadow_offset;
        if self.shadow_blur == 0.0 && x == 0.0 && y == 0.0 {
            return Ok((blend, None));
        }
        let color = self
            .shadow_color
            .clone()
            .map_err(|reason| ("shadowColor", reason))?;
        Ok((
            blend,
            Some(sm::DrawShadow {
                color,
                blur: self.shadow_blur / 2.0,
                offset_x: x,
                offset_y: y,
            }),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_paint_takes_the_operation_and_the_shadow_of_the_moment() {
        let mut state = Compositing::default();
        assert_eq!(state.paint(), Ok((sm::DrawBlend::SourceOver, None)));
        state.set("shadowColor", &json!("rgba(0, 0, 0, 0.5)"));
        assert_eq!(state.paint(), Ok((sm::DrawBlend::SourceOver, None)));
        state.set("shadowBlur", &json!(8));
        state.set("shadowOffsetX", &json!(3));
        state.set("globalCompositeOperation", &json!("destination-out"));
        let (blend, shadow) = state.paint().expect("modeled");
        assert_eq!(blend, sm::DrawBlend::DestinationOut);
        let shadow = shadow.expect("shadow");
        assert_eq!(
            (shadow.blur, shadow.offset_x, shadow.offset_y),
            (4.0, 3.0, 0.0)
        );
        assert_eq!(shadow.color, "#00000080");
    }

    #[test]
    fn a_filter_or_an_unknown_operation_is_named() {
        let mut state = Compositing::default();
        state.set("globalCompositeOperation", &json!("plus-darker"));
        assert_eq!(
            state.paint().map_err(|e| e.0),
            Err("globalCompositeOperation")
        );
        state.set("filter", &json!("blur(2px)"));
        assert_eq!(state.paint().map_err(|e| e.0), Err("filter"));
    }
}
