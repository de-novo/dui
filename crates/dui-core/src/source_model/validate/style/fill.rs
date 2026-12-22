//! Fill layers, their paint and filters.

use crate::source_model::validate::check::Check;
use crate::source_model::validate::text::{is_hex_color, is_relative_path, is_sha256};

impl<'a> Check<'a> {
    pub(super) fn filter_operation(
        &mut self,
        pointer: &str,
        operation: &crate::source_model::FilterOperation,
    ) {
        use crate::source_model::FilterOperation as F;
        match operation {
            F::Brightness { amount }
            | F::Contrast { amount }
            | F::Grayscale { amount }
            | F::Invert { amount }
            | F::Opacity { amount }
            | F::Saturate { amount }
            | F::Sepia { amount } => {
                if !amount.is_finite() || *amount < 0.0 {
                    self.error(
                        format!("{pointer}/amount"),
                        "must be a finite non-negative number",
                    );
                }
                // Filter Effects 1 clamps these amounts to 100% at computed-value time.
                if matches!(
                    operation,
                    F::Grayscale { .. } | F::Invert { .. } | F::Opacity { .. } | F::Sepia { .. }
                ) && *amount > 1.0
                {
                    self.error(format!("{pointer}/amount"), "must be at most 1");
                }
            }
            F::HueRotate { degrees } => {
                if !degrees.is_finite() {
                    self.error(format!("{pointer}/degrees"), "must be a finite number");
                }
            }
            F::Blur { radius } => {
                if !radius.value.is_finite() || radius.value < 0.0 {
                    self.error(
                        format!("{pointer}/radius/value"),
                        "must be a finite non-negative number",
                    );
                }
                if radius.unit == crate::source_model::LengthUnit::Percent {
                    self.error(format!("{pointer}/radius/unit"), "must not be a percentage");
                }
            }
            F::DropShadow { x, y, blur, color } => {
                for (name, length) in [("x", x), ("y", y), ("blur", blur)] {
                    if !length.value.is_finite() || name == "blur" && length.value < 0.0 {
                        self.error(format!("{pointer}/{name}/value"), "must be a finite number");
                    }
                    if length.unit == crate::source_model::LengthUnit::Percent {
                        self.error(format!("{pointer}/{name}/unit"), "must not be a percentage");
                    }
                }
                if let Some(color) = color
                    && !is_hex_color(color)
                {
                    self.error(format!("{pointer}/color"), "must be #rrggbb or #rrggbbaa");
                }
            }
        }
    }

    pub(super) fn fill_layer(&mut self, pointer: &str, layer: &crate::source_model::FillLayer) {
        use crate::source_model::{FillImageReference, FillPaint, FillSize};
        let paint_pointer = format!("{pointer}/paint");
        let validate_stops =
            |check: &mut Self, pointer: String, stops: &[crate::source_model::FillColorStop]| {
                if stops.len() < 2 {
                    check.error(
                        format!("{pointer}/stops"),
                        "must list at least two colour stops",
                    );
                }
                for (index, stop) in stops.iter().enumerate() {
                    let stop_pointer = format!("{pointer}/stops/{index}");
                    if !is_hex_color(&stop.color) {
                        check.error(
                            format!("{stop_pointer}/color"),
                            "must be #rrggbb or #rrggbbaa",
                        );
                    }
                    for (name, length) in [
                        ("start", &stop.start),
                        ("end", &stop.end),
                        ("hint", &stop.hint),
                    ] {
                        if let Some(length) = length
                            && !length.value.is_finite()
                        {
                            check.error(
                                format!("{stop_pointer}/{name}/value"),
                                "must be a finite number",
                            );
                        }
                    }
                }
            };
        match &layer.paint {
            FillPaint::Solid { color } => {
                if !is_hex_color(color) {
                    self.error(
                        format!("{paint_pointer}/color"),
                        "must be #rrggbb or #rrggbbaa",
                    );
                }
            }
            FillPaint::LinearGradient { angle, stops, .. } => {
                if !angle.is_finite() {
                    self.error(format!("{paint_pointer}/angle"), "must be a finite number");
                }
                validate_stops(self, paint_pointer, stops);
            }
            FillPaint::RadialGradient {
                radius,
                center,
                stops,
                ..
            } => {
                if let Some(radius) = radius {
                    for (axis, length) in [("x", &radius.x), ("y", &radius.y)] {
                        if !length.value.is_finite() || length.value < 0.0 {
                            self.error(
                                format!("{paint_pointer}/radius/{axis}/value"),
                                "must be a finite non-negative number",
                            );
                        }
                    }
                }
                self.fill_position(&format!("{paint_pointer}/center"), center);
                validate_stops(self, paint_pointer, stops);
            }
            FillPaint::ConicGradient {
                from_angle,
                center,
                stops,
                ..
            } => {
                if !from_angle.is_finite() {
                    self.error(
                        format!("{paint_pointer}/fromAngle"),
                        "must be a finite number",
                    );
                }
                self.fill_position(&format!("{paint_pointer}/center"), center);
                validate_stops(self, paint_pointer, stops);
            }
            FillPaint::Image { reference } => match reference {
                FillImageReference::Project { path } => {
                    if !is_relative_path(path) {
                        self.error(
                            format!("{paint_pointer}/reference/path"),
                            "must be a project-relative path",
                        );
                    }
                }
                FillImageReference::Asset {
                    asset,
                    sha256,
                    bytes,
                } => {
                    if !is_sha256(sha256) {
                        self.error(
                            format!("{paint_pointer}/reference/sha256"),
                            "must be lowercase hex SHA-256",
                        );
                    }
                    let expected = format!("asset-{sha256}");
                    if !asset.starts_with(&expected) || *bytes == 0 || *bytes > 8 * 1024 * 1024 {
                        self.error(
                            format!("{paint_pointer}/reference/asset"),
                            "must be the bounded content-addressed image asset",
                        );
                    }
                }
                FillImageReference::External { url } => {
                    if !(url.starts_with("https://") || url.starts_with("http://")) {
                        self.error(
                            format!("{paint_pointer}/reference/url"),
                            "must be an HTTP URL",
                        );
                    }
                }
            },
        }
        if let Some(size) = &layer.size
            && let FillSize::Explicit { width, height } = size
        {
            if width.is_none() && height.is_none() {
                self.error(
                    format!("{pointer}/size"),
                    "explicit size needs at least one axis",
                );
            }
            for (name, length) in [("width", width), ("height", height)] {
                if let Some(length) = length
                    && (!length.value.is_finite() || length.value < 0.0)
                {
                    self.error(
                        format!("{pointer}/size/{name}/value"),
                        "must be a finite non-negative number",
                    );
                }
            }
        }
        if let Some(position) = &layer.position {
            self.fill_position(&format!("{pointer}/position"), position);
        }
    }

    pub(super) fn fill_position(
        &mut self,
        pointer: &str,
        position: &crate::source_model::FillPosition,
    ) {
        for (axis, value) in [("x", &position.x), ("y", &position.y)] {
            if !value.alignment.is_finite() {
                self.error(
                    format!("{pointer}/{axis}/alignment"),
                    "must be a finite number",
                );
            }
            if let Some(offset) = &value.offset
                && !offset.value.is_finite()
            {
                self.error(
                    format!("{pointer}/{axis}/offset/value"),
                    "must be a finite number",
                );
            }
        }
    }
}
