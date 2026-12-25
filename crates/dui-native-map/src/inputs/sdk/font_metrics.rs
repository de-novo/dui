//! The vertical extent of a system face comes from the runtime of the input.
//! The font used for painting may have different metrics even under the same family name.
use super::dp;
use crate::foundation::number::four_decimals;
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::LazyLock;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Face {
    platform: String,
    os: String,
    idiom: String,
    catalyst: bool,
    design: String,
    weight: String,
    metrics: Vec<Extent>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Extent {
    point_size: f64,
    ascender: f64,
    descender: f64,
}

static FACE: LazyLock<serde_json::Result<Face>> = LazyLock::new(|| {
    serde_json::from_str(include_str!(
        "../../../../../rules/input/native-values/apple-system-font.v1.json"
    ))
});

impl Face {
    fn extent(&self, platform: &Value, runtime: &Value, font: &Value) -> Option<&Extent> {
        if platform != &self.platform
            || runtime["idiom"] != self.idiom
            || runtime["os"] != self.os
            || runtime["catalyst"] != self.catalyst
            || font["design"]["value"] != self.design
            || font
                .get("weight")
                .is_some_and(|w| w["value"] != self.weight)
            || font.get("italic").is_some_and(|v| v["value"] != false)
        {
            return None;
        }
        for key in [
            "familyName",
            "families",
            "width",
            "ascentOverride",
            "descentOverride",
        ] {
            if font.get(key).is_some() {
                return None;
            }
        }
        let size = font.get("size").or_else(|| font.get("pointSize"))?;
        if size["unit"] != "dp" {
            return None;
        }
        let points = size["value"].as_f64()?;
        self.metrics.iter().find(|row| row.point_size == points)
    }
}

/// Return only the additional members of the resolved font argument. A caller
/// without a matching runtime, face or point size keeps its original record.
pub(super) fn members(args: &Value, default_line: f64) -> Option<Value> {
    let font = &args[2];
    let extent = FACE.as_ref().ok()?.extent(&args[0], &args[1], font)?;
    let size = extent.point_size;
    let mut fields = json!({
        "ascentOverride": {"value": extent.ascender / size},
        "descentOverride": {"value": -extent.descender / size},
    });
    // styleGap already compensated for the painting font's natural height.
    // Keep the same baseline distance after replacing both metrics. A gap
    // supplied directly by the caller has no such compensation.
    if args[3] == true && font["leading"]["unit"] == "dp" {
        let distance = font["leading"]["value"].as_f64()? + size * default_line;
        let height = extent.ascender - extent.descender;
        fields["leading"] = dp(four_decimals(distance - height));
    }
    Some(fields)
}
