//! Any style value of a property.

use crate::source_model::fill::{FillLayer, FillPaint, FillPosition};
use crate::source_model::font::{FontFeatureSetting, FontVariationAxis};
use crate::source_model::text_shadow::TextShadowLayer;
use crate::source_model::validate::check::Check;
use crate::source_model::validate::text::{is_hex_color, is_opentype_tag};
use crate::source_model::value::StyleValue;

impl<'a> Check<'a> {
    pub(in crate::source_model::validate) fn style_value(
        &mut self,
        pointer: &str,
        value: &StyleValue,
    ) {
        match value {
            StyleValue::Length { value, .. } | StyleValue::Number { value } => {
                if !value.is_finite() {
                    self.error(format!("{pointer}/value"), "must be a finite number");
                }
            }
            StyleValue::Clamp {
                min,
                preferred,
                max,
            } => {
                for (name, length) in [("min", min), ("preferred", preferred), ("max", max)] {
                    if !length.value.is_finite() {
                        self.error(format!("{pointer}/{name}/value"), "must be a finite number");
                    }
                }
            }
            StyleValue::LengthExpression { expression } => {
                self.length_expression(&format!("{pointer}/expression"), expression);
            }
            StyleValue::BorderSpacing {
                horizontal,
                vertical,
            } => {
                self.length_expression(&format!("{pointer}/horizontal"), horizontal);
                self.length_expression(&format!("{pointer}/vertical"), vertical);
                for (axis, expression) in [("horizontal", horizontal), ("vertical", vertical)] {
                    if expression.contains_percentage() {
                        self.error(
                            format!("{pointer}/{axis}"),
                            "border-spacing lengths cannot be percentages",
                        );
                    }
                }
            }
            StyleValue::TextShadows { layers } => {
                self.text_shadows(pointer, layers);
            }
            StyleValue::Color { value, css } => {
                if !is_hex_color(value) {
                    self.error(format!("{pointer}/value"), "must be #rrggbb or #rrggbbaa");
                }
                if let Some(css) = css {
                    self.non_empty(format!("{pointer}/css"), css);
                }
            }
            StyleValue::Keyword { value } => self.non_empty(format!("{pointer}/value"), value),
            StyleValue::Tracks { tracks } => {
                if tracks.is_empty() {
                    self.error(format!("{pointer}/tracks"), "must list at least one track");
                }
                for (index, track) in tracks.iter().enumerate() {
                    self.grid_track(&format!("{pointer}/tracks/{index}"), track);
                }
            }
            StyleValue::GridAreas { rows } => {
                if let Err(reason) = crate::source_model::grid_template_area_rects(rows) {
                    self.error(format!("{pointer}/rows"), reason);
                }
            }
            StyleValue::GridLine { name, index, span } => {
                self.grid_line(pointer, name, *index, *span);
            }
            StyleValue::Transforms { operations } => {
                if operations.is_empty() {
                    self.error(
                        format!("{pointer}/operations"),
                        "must list at least one operation",
                    );
                }
                for (index, operation) in operations.iter().enumerate() {
                    self.transform_operation(&format!("{pointer}/operations/{index}"), operation);
                }
            }
            StyleValue::FillLayers { layers } => {
                for (index, layer) in layers.iter().enumerate() {
                    self.fill_layer(&format!("{pointer}/layers/{index}"), layer);
                }
            }
            StyleValue::Filters { operations } => {
                for (index, operation) in operations.iter().enumerate() {
                    self.filter_operation(&format!("{pointer}/operations/{index}"), operation);
                }
            }
            StyleValue::Image {
                paint,
                intrinsic_width,
                intrinsic_height,
                intrinsic_ratio,
            } => {
                self.image_paint(&format!("{pointer}/paint"), paint);
                self.intrinsic_size(
                    pointer,
                    [*intrinsic_width, *intrinsic_height],
                    *intrinsic_ratio,
                );
            }
            StyleValue::ScrollbarColor {
                thumb,
                thumb_css,
                track,
                track_css,
            } => {
                for (name, value) in [("thumb", thumb), ("track", track)] {
                    if !is_hex_color(value) {
                        self.error(format!("{pointer}/{name}"), "must be #rrggbb or #rrggbbaa");
                    }
                }
                for (name, value) in [("thumbCss", thumb_css), ("trackCss", track_css)] {
                    if let Some(value) = value {
                        self.non_empty(format!("{pointer}/{name}"), value);
                    }
                }
            }
            StyleValue::ClipShape { clips } => {
                if clips.is_empty() {
                    self.error(
                        format!("{pointer}/clips"),
                        "must list at least one clip shape",
                    );
                }
                for (index, clip) in clips.iter().enumerate() {
                    self.clip_shape_clip(&format!("{pointer}/clips/{index}"), clip);
                }
            }
            StyleValue::FontFeatures { settings } => {
                self.font_features(pointer, settings);
            }
            StyleValue::FontVariationAxes { axes } => {
                self.font_variation_axes(pointer, axes);
            }
            StyleValue::DashPattern { dashes } => {
                if dashes.is_empty() {
                    self.error(
                        format!("{pointer}/dashes"),
                        "must list at least one dash length",
                    );
                }
                for (index, dash) in dashes.iter().enumerate() {
                    self.length_sum(&format!("{pointer}/dashes/{index}"), dash, true);
                }
            }
            StyleValue::Reflection { offset, mask, .. } => {
                if !offset.value.is_finite() {
                    self.error(format!("{pointer}/offset/value"), "must be a finite number");
                }
                if let Some(mask) = mask {
                    if !matches!(**mask, StyleValue::NineSlice { .. }) {
                        self.error(format!("{pointer}/mask"), "must be a nine-slice value");
                    }
                    self.style_value(&format!("{pointer}/mask"), mask);
                }
            }
            StyleValue::NineSlice {
                source,
                slice,
                width,
                outset,
                ..
            } => {
                self.image_paint(&format!("{pointer}/source"), source);
                // CSS Backgrounds 3 §5.2-§5.4: no amount is negative; slices are numbers or
                // percentages, outsets are numbers or absolute lengths, and only a width may
                // be `auto`.
                for (name, edges, percent, auto) in [
                    ("slice", slice, true, false),
                    ("width", width, true, true),
                    ("outset", outset, false, false),
                ] {
                    let at = format!("{pointer}/{name}");
                    self.nine_slice_edges(&at, edges, percent, auto, name == "slice");
                }
            }
            StyleValue::ImageSlice { slice, .. } => {
                self.nine_slice_edges(&format!("{pointer}/slice"), slice, true, false, true);
            }
            StyleValue::Position { x, y } => {
                self.fill_position(
                    &format!("{pointer}/position"),
                    &FillPosition {
                        x: x.clone(),
                        y: y.clone(),
                    },
                );
            }
            StyleValue::Token { resolved, .. } => {
                if let Some(resolved) = resolved {
                    if let StyleValue::Token { .. } = resolved.as_ref() {
                        self.error(format!("{pointer}/resolved"), "must be a final value");
                    }
                    self.style_value(&format!("{pointer}/resolved"), resolved);
                }
            }
            StyleValue::Unresolved {
                text,
                reason,
                refinement,
            } => {
                self.non_empty(format!("{pointer}/text"), text);
                self.non_empty(format!("{pointer}/reason"), reason);
                if let Some(refinement) = refinement {
                    if matches!(
                        refinement.as_ref(),
                        StyleValue::Token { .. } | StyleValue::Unresolved { .. }
                    ) {
                        self.error(
                            format!("{pointer}/refinement"),
                            "must be a final typed value",
                        );
                    } else {
                        self.style_value(&format!("{pointer}/refinement"), refinement);
                    }
                }
            }
        }
    }

    fn text_shadows(&mut self, pointer: &str, layers: &[TextShadowLayer]) {
        if layers.len() > crate::source_model::MAX_TEXT_SHADOWS {
            self.error(format!("{pointer}/layers"), "too many text shadows");
        }
        for (index, layer) in layers.iter().enumerate() {
            let at = format!("{pointer}/layers/{index}");
            self.absolute_length_sum(&format!("{at}/x"), &layer.x, false);
            self.absolute_length_sum(&format!("{at}/y"), &layer.y, false);
            self.absolute_length_sum(&format!("{at}/blur"), &layer.blur, true);
            if layer
                .color
                .as_ref()
                .is_some_and(|color| !is_hex_color(color))
            {
                self.error(format!("{at}/color"), "must be #rrggbb or #rrggbbaa");
            }
        }
    }

    fn grid_line(&mut self, pointer: &str, name: &str, index: Option<i32>, span: bool) {
        if !crate::source_model::is_valid_grid_line_name(name) {
            self.error(
                format!("{pointer}/name"),
                "must be a valid CSS grid <custom-ident>",
            );
        }
        if let Some(index) = index {
            if span {
                if index < 1 {
                    self.error(
                        format!("{pointer}/index"),
                        "named grid span count must be a positive integer",
                    );
                }
            } else if index == 0 {
                self.error(
                    format!("{pointer}/index"),
                    "named grid line index must be a non-zero integer",
                );
            }
        }
    }

    fn intrinsic_size(
        &mut self,
        pointer: &str,
        [width, height]: [Option<f64>; 2],
        ratio: Option<f64>,
    ) {
        for (name, value) in [("intrinsicWidth", width), ("intrinsicHeight", height)] {
            if let Some(value) = value
                && (!value.is_finite() || value < 0.0)
            {
                self.error(
                    format!("{pointer}/{name}"),
                    "must be a finite non-negative number",
                );
            }
        }
        if let Some(ratio) = ratio
            && (!ratio.is_finite() || ratio <= 0.0)
        {
            self.error(
                format!("{pointer}/intrinsicRatio"),
                "must be a finite positive number",
            );
        }
    }

    fn font_features(&mut self, pointer: &str, settings: &[FontFeatureSetting]) {
        if settings.is_empty() {
            self.error(
                format!("{pointer}/settings"),
                "must list at least one feature setting",
            );
        }
        for (index, setting) in settings.iter().enumerate() {
            let setting_pointer = format!("{pointer}/settings/{index}");
            if !is_opentype_tag(&setting.tag) {
                self.error(
                    format!("{setting_pointer}/tag"),
                    "must be exactly four printable ASCII characters",
                );
            }
            if index > 0 && settings[index - 1].tag >= setting.tag {
                self.error(setting_pointer, "feature tags must be sorted and unique");
            }
        }
    }

    fn font_variation_axes(&mut self, pointer: &str, axes: &[FontVariationAxis]) {
        if axes.is_empty() {
            self.error(
                format!("{pointer}/axes"),
                "must list at least one variation axis",
            );
        }
        for (index, axis) in axes.iter().enumerate() {
            let axis_pointer = format!("{pointer}/axes/{index}");
            if !is_opentype_tag(&axis.tag) {
                self.error(
                    format!("{axis_pointer}/tag"),
                    "must be exactly four printable ASCII characters",
                );
            }
            if !axis.value.is_finite() {
                self.error(format!("{axis_pointer}/value"), "must be a finite number");
            }
            if index > 0 && axes[index - 1].tag >= axis.tag {
                self.error(
                    axis_pointer,
                    "variation axis tags must be sorted and unique",
                );
            }
        }
    }

    fn image_paint(&mut self, pointer: &str, paint: &FillPaint) {
        if matches!(paint, FillPaint::Solid { .. } | FillPaint::Ripple(_)) {
            self.error(pointer, "must be an image paint");
        }
        if matches!(paint, FillPaint::Image { part: Some(_), .. }) {
            self.error(
                format!("{pointer}/part"),
                "only a layer shows a part of a picture",
            );
        }
        self.fill_layer(
            pointer,
            &FillLayer {
                paint: paint.clone(),
                size: None,
                position: None,
                repeat: None,
                clip: None,
                origin: None,
                mode: None,
                composite: None,
                blend_mode: None,
                resolution: None,
                filter: Vec::new(),
            },
        );
    }
}
