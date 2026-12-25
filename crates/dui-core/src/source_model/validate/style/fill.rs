//! Fill layers, their paint and filters.

use crate::source_model::Ripple;
use crate::source_model::fill::{
    FillColorStop, FillImageReference, FillLayer, FillPaint, FillPosition, FillSize,
    FilterOperation,
};
use crate::source_model::validate::check::Check;
use crate::source_model::validate::text::{is_hex_color, is_relative_path, is_sha256};

impl<'a> Check<'a> {
    pub(super) fn filter_operation(&mut self, pointer: &str, operation: &FilterOperation) {
        use FilterOperation as F;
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
            F::ColorMatrix { values } => {
                if values.len() != 20 || !values.iter().all(|value| value.is_finite()) {
                    self.error(format!("{pointer}/values"), "must be 20 finite numbers");
                }
            }
            F::AlphaThreshold { min, max, color } => {
                if !(0.0 <= *min && min <= max && *max <= 1.0) {
                    self.error(format!("{pointer}/min"), "must lie between 0 and `max`");
                }
                if !is_hex_color(color) {
                    self.error(format!("{pointer}/color"), "must be #rrggbb or #rrggbbaa");
                }
            }
            F::Blur { radius } => {
                self.absolute_length_sum(&format!("{pointer}/radius"), radius, true);
            }
            F::EdgeStretch { x, y } => {
                for (name, amount) in [("x", x), ("y", y)] {
                    if !(-1.0..=1.0).contains(amount) {
                        self.error(format!("{pointer}/{name}"), "must be from -1 to 1");
                    }
                }
            }
            F::EdgeExtend {
                top,
                right,
                bottom,
                left,
            } => {
                for (name, length) in [
                    ("top", top),
                    ("right", right),
                    ("bottom", bottom),
                    ("left", left),
                ] {
                    self.absolute_length_sum(&format!("{pointer}/{name}"), length, true);
                }
            }
            F::DropShadow { x, y, blur, color } => {
                for (name, length) in [("x", x), ("y", y), ("blur", blur)] {
                    self.absolute_length_sum(&format!("{pointer}/{name}"), length, name == "blur");
                }
                if let Some(color) = color
                    && !is_hex_color(color)
                {
                    self.error(format!("{pointer}/color"), "must be #rrggbb or #rrggbbaa");
                }
            }
        }
    }

    pub(super) fn fill_layer(&mut self, pointer: &str, layer: &FillLayer) {
        use FillSize;
        self.fill_paint(&format!("{pointer}/paint"), &layer.paint);
        self.layer_picture(pointer, layer);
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
                if let Some(length) = length {
                    self.length_sum(&format!("{pointer}/size/{name}"), length, true);
                }
            }
        }
        if let Some(position) = &layer.position {
            self.fill_position(&format!("{pointer}/position"), position);
        }
    }

    /// The members that only a picture has.
    fn layer_picture(&mut self, pointer: &str, layer: &FillLayer) {
        use FilterOperation as F;
        let picture = matches!(layer.paint, FillPaint::Image { .. });
        if let Some(resolution) = layer.resolution {
            let pointer = format!("{pointer}/resolution");
            if !picture {
                self.error(pointer, "only an image layer has a resolution");
            } else if !resolution.is_finite() || resolution <= 0.0 {
                self.error(pointer, "must be a finite number above 0");
            }
        }
        if !layer.filter.is_empty() && !picture {
            self.error(
                format!("{pointer}/filter"),
                "only an image layer is filtered",
            );
        }
        for (index, operation) in layer.filter.iter().enumerate() {
            let pointer = format!("{pointer}/filter/{index}");
            self.filter_operation(&pointer, operation);
            if matches!(
                operation,
                F::Blur { .. }
                    | F::DropShadow { .. }
                    | F::AlphaThreshold { .. }
                    | F::EdgeStretch { .. }
                    | F::EdgeExtend { .. }
            ) {
                self.error(pointer, "must change each pixel by its own color");
            }
        }
    }

    fn color_stops(&mut self, pointer: &str, stops: &[FillColorStop]) {
        if stops.len() < 2 {
            self.error(
                format!("{pointer}/stops"),
                "must list at least two colour stops",
            );
        }
        for (index, stop) in stops.iter().enumerate() {
            let stop_pointer = format!("{pointer}/stops/{index}");
            if !is_hex_color(&stop.color) {
                self.error(
                    format!("{stop_pointer}/color"),
                    "must be #rrggbb or #rrggbbaa",
                );
            }
            for (name, length) in [
                ("start", &stop.start),
                ("end", &stop.end),
                ("hint", &stop.hint),
            ] {
                if let Some(length) = length {
                    self.length_sum(&format!("{stop_pointer}/{name}"), length, false);
                }
            }
        }
    }

    fn fill_paint(&mut self, paint_pointer: &str, paint: &FillPaint) {
        match paint {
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
                self.color_stops(paint_pointer, stops);
            }
            FillPaint::RadialGradient {
                radius,
                center,
                stops,
                ..
            } => {
                if let Some(radius) = radius {
                    for (axis, length) in [("x", &radius.x), ("y", &radius.y)] {
                        self.length_sum(&format!("{paint_pointer}/radius/{axis}"), length, true);
                    }
                }
                self.fill_position(&format!("{paint_pointer}/center"), center);
                self.color_stops(paint_pointer, stops);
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
                self.color_stops(paint_pointer, stops);
            }
            FillPaint::MeshGradient(mesh) => {
                for (place, reason) in mesh.invalid() {
                    self.error(format!("{paint_pointer}/{place}"), reason);
                }
            }
            FillPaint::Ripple(ripple) => self.ripple(paint_pointer, ripple),
            FillPaint::Image { reference, part } => {
                self.image_reference(&format!("{paint_pointer}/reference"), reference);
                if let Some(part) = part
                    && !(part.iter().all(|share| share.is_finite())
                        && part[2] > 0.0
                        && part[3] > 0.0)
                {
                    self.error(
                        format!("{paint_pointer}/part"),
                        "the part of a picture has a positive width and height",
                    );
                }
            }
        }
    }

    fn ripple(&mut self, pointer: &str, ripple: &Ripple) {
        self.fill_position(&format!("{pointer}/center"), &ripple.center);
        self.length_sum(&format!("{pointer}/radius"), &ripple.radius, true);
        if !(0.0..=2.0).contains(&ripple.softness) {
            self.error(format!("{pointer}/softness"), "must be from 0 to 2");
        }
        let glitter = ripple.glitter.as_ref();
        let colors = [
            ("color", ripple.color.as_ref()),
            ("glitter/color", glitter.map(|glitter| &glitter.color)),
        ];
        for (name, color) in colors {
            if color.is_some_and(|color| !is_hex_color(color)) {
                self.error(format!("{pointer}/{name}"), "must be #rrggbb or #rrggbbaa");
            }
        }
        let Some(glitter) = glitter else {
            return;
        };
        let pointer = format!("{pointer}/glitter");
        self.length_sum(&format!("{pointer}/thickness"), &glitter.thickness, true);
        self.length_sum(&format!("{pointer}/grain"), &glitter.grain, true);
        for (name, value) in [("strength", glitter.strength), ("density", glitter.density)] {
            if !(0.0..=1.0).contains(&value) {
                self.error(format!("{pointer}/{name}"), "must be from 0 to 1");
            }
        }
        if !glitter.phase.is_finite() {
            self.error(format!("{pointer}/phase"), "must be a finite number");
        }
    }

    fn image_reference(&mut self, pointer: &str, reference: &FillImageReference) {
        use FillImageReference;
        match reference {
            FillImageReference::Project { path } => {
                if !is_relative_path(path) {
                    self.error(format!("{pointer}/path"), "must be a project-relative path");
                }
            }
            FillImageReference::Asset {
                asset,
                sha256,
                bytes,
                alpha,
            } => {
                if alpha.as_ref().is_some_and(|alpha| !alpha.is_well_formed()) {
                    self.error(
                        format!("{pointer}/alpha/values"),
                        "must be padded base64 of one byte per pixel",
                    );
                }
                if !is_sha256(sha256) {
                    self.error(format!("{pointer}/sha256"), "must be lowercase hex SHA-256");
                }
                let expected = format!("asset-{sha256}");
                if !asset.starts_with(&expected) || *bytes == 0 || *bytes > 8 * 1024 * 1024 {
                    self.error(
                        format!("{pointer}/asset"),
                        "must be the bounded content-addressed image asset",
                    );
                }
            }
            FillImageReference::External { url } => {
                let known = ["https://", "http://", "data:image/"];
                if !known.iter().any(|start| url.starts_with(start)) {
                    self.error(
                        format!("{pointer}/url"),
                        "must be an HTTP URL or a data: URL of an image",
                    );
                }
            }
        }
    }

    pub(super) fn fill_position(&mut self, pointer: &str, position: &FillPosition) {
        for (axis, value) in [("x", &position.x), ("y", &position.y)] {
            if !value.alignment.is_finite() {
                self.error(
                    format!("{pointer}/{axis}/alignment"),
                    "must be a finite number",
                );
            }
            if let Some(offset) = &value.offset {
                self.length_sum(&format!("{pointer}/{axis}/offset"), offset, false);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::source_model::SourceModel;
    use serde_json::json;

    fn styled(property: &str, value: serde_json::Value) -> Result<SourceModel, String> {
        let location = json!({ "file": "a", "line": 1, "column": 1, "start": 0, "end": 6 });
        let from = json!({ "syntax": "modifier", "text": "a", "location": location });
        let root = json!({ "kind": "element", "id": "r", "tag": "div", "children": [],
            "style": [{ "property": property, "value": value, "from": from }],
            "location": location });
        let model = json!({ "schemaVersion": 1,
            "extractor": { "name": "test", "version": "1" },
            "files": [{ "path": "a", "language": "css", "sha256": "0".repeat(64) }],
            "components": [{ "id": "c", "name": "C", "location": location, "root": root }] });
        SourceModel::from_json(&model.to_string()).map_err(|error| format!("{error:?}"))
    }

    fn stretched(x: f64, y: f64) -> Result<SourceModel, String> {
        let stretch = json!({ "kind": "edgeStretch", "x": x, "y": y });
        styled(
            "filter",
            json!({ "kind": "filters", "operations": [stretch] }),
        )
    }

    #[test]
    fn only_a_picture_has_a_resolution_and_a_filter() {
        let layer = |paint, resolution: f64, step| {
            let layer = json!({ "paint": paint, "size": { "kind": "scaleDown" },
                "resolution": resolution, "filter": [step] });
            styled(
                "fillLayers",
                json!({ "kind": "fillLayers", "layers": [layer] }),
            )
        };
        let image = json!({ "kind": "image",
            "reference": { "kind": "project", "path": "sea.png" } });
        let solid = json!({ "kind": "solid", "color": "#112233" });
        let invert = json!({ "kind": "invert", "amount": 1 });
        let blur = json!({ "kind": "blur", "radius": { "value": 1, "unit": "px" } });
        assert!(layer(image.clone(), 2.0, invert.clone()).is_ok());
        for (paint, resolution, step, field) in [
            (image.clone(), 0.0, invert.clone(), "resolution"),
            (solid.clone(), 2.0, invert.clone(), "resolution"),
            (solid, 2.0, invert, "filter"),
            (image, 2.0, blur, "filter/0"),
        ] {
            let error = layer(paint, resolution, step).expect_err(field);
            assert!(error.contains(&format!("layers/0/{field}")), "{error}");
        }
    }

    #[test]
    fn an_edge_stretch_goes_to_the_whole_length() {
        assert!(stretched(-1.0, 1.0).is_ok());
        for (x, y, field) in [(1.1, 0.0, "x"), (0.0, -1.5, "y")] {
            let error = stretched(x, y).expect_err("out of range");
            assert!(error.contains(&format!("operations/0/{field}")), "{error}");
        }
    }

    #[test]
    fn a_mesh_has_a_point_for_each_corner_of_its_patches() {
        let point = |x: f64, y: f64| json!({ "x": x, "y": y, "color": "#ff0000" });
        let mesh = |columns: u32, space: &str| {
            let points = [point(0., 0.), point(1., 0.), point(0., 1.), point(1.2, 1.)];
            styled(
                "fillLayers",
                json!({ "kind": "fillLayers", "layers": [{ "paint": { "kind": "meshGradient",
                    "columns": columns, "rows": 1, "points": points,
                    "interpolation": { "space": space } } }] }),
            )
        };
        assert!(mesh(1, "oklab").is_ok());
        assert!(mesh(2, "oklab").is_err_and(|error| error.contains("for each corner")));
        assert!(mesh(1, "oklch").is_err_and(|error| error.contains("without a hue")));
    }
}
