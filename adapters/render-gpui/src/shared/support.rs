//! Says which style properties the painter draws exactly.

use super::{
    blur_style, border_image, box_extras, box_shadow, box_shape, clip_path, content_limits,
    control_value, corner_shape, font_values, foreground, gap_rule, image_content, image_slice,
    invisible_marks, line_rules, line_style, marker_image, native_paint, platform_effects,
    style_values::{Values, keyword},
    symbol_image,
};
use crate::RenderEnv;
use serde_json::Value;

/// Whether the shared painter draws a property whose support depends on the assets or on
/// other values, and why not. `None` for the properties `paints_property` decides.
pub(crate) fn support(
    values: &Values,
    property: &str,
    env: &RenderEnv,
) -> Option<Result<(), &'static str>> {
    match property {
        "borderImage" => Some(border_image::support(values, Some(env))),
        "glyphSmoothing" => crate::glyph_smoothing::support(),
        _ => gap_rule::support(values, property)
            .or_else(|| clip_path::support(values, property, env))
            .or_else(|| crate::fill_layers::support(values, property))
            .or_else(|| image_content::support(values, property))
            .or_else(|| image_slice::support(values, property))
            .or_else(|| foreground::support(values, property, env))
            .or_else(|| box_shape::support(values, property, env))
            .or_else(|| symbol_image::support(property))
            .or_else(|| native_paint::support(values, property))
            .or_else(|| box_extras::support(values, property))
            .or_else(|| blur_style::support(values, property))
            .or_else(|| platform_effects::support(values, property))
            .or_else(|| font_values::support(values, property))
            .or_else(|| line_rules::support(values, property))
            .or_else(|| invisible_marks::support(values, property))
            .or_else(|| marker_image::support(property)),
    }
}

pub(crate) fn paints_property(values: &Values, property: &str) -> bool {
    if content_limits::follows(values, property) {
        return true;
    }
    match property {
        // Paint transforms: see `crate::transform`.
        "transform"
        | "transformOriginX"
        | "transformOriginY"
        | "transformOriginZ"
        | "transformReferenceBox"
        | "perspectiveDistance"
        | "perspectiveOriginX"
        | "perspectiveOriginY"
        | "backFaceVisibility"
        // Motion path inputs: layout composes the offset transform into the box matrix.
        | "offsetPath"
        | "offsetDistance"
        | "offsetRotateMode"
        | "offsetRotateAngle"
        | "offsetAnchorX"
        | "offsetAnchorY"
        | "offsetPositionX"
        | "offsetPositionY" => true,
        // Layout orders the planes of a shared 3D context back to front, or reports the
        // intersecting ones, which keep tree order.
        "transformDepthMode" => true,
        // Percentages count from the border box (CSS Backgrounds 3 §4.1).
        "borderRadius"
        | "borderTopLeftRadius"
        | "borderTopRightRadius"
        | "borderBottomRightRadius"
        | "borderBottomLeftRadius" => {
            matches!(values.get(property), Some(crate::RValue::Length(_)))
        }
        "textShadow" => matches!(values.get(property), Some(crate::RValue::TextShadows(_))),
        "wordSpacing" => matches!(
            values.get(property),
            Some(crate::RValue::Length(crate::LengthValue::Px(_)))
        ),
        "borderStyle" => [
            "borderStyle",
            "borderTopStyle",
            "borderRightStyle",
            "borderBottomStyle",
            "borderLeftStyle",
        ]
        .iter()
        .filter_map(|name| keyword(values, name))
        .all(|s| matches!(s, "none" | "hidden") || line_style::draws(s)),
        "borderColor"
        | "textDecorationColor"
        | "outlineColor"
        | "outlineOffset"
        | "outlineWidth"
        | "inlineTruncation"
        | "replacedContentFit"
        | "replacedContentPosition" => true,
        "outlineStyle" => {
            keyword(values, property)
                .is_some_and(|s| matches!(s, "none" | "auto") || line_style::draws(s))
        }
        "caretColor" | "caretShape" | "caretWidth" | "caretHeight" | "caretCornerRadius" => true,
        // No text is selected in the picture of a page.
        "selectionHighlightHeight" | "selectionHighlightWidth" => true,
        "tickMarks" | "tickMarkSide" => true,
        "boxShadow" => box_shadow::paints(values),
        property if box_shadow::PARTS.contains(&property) => true,
        "borderImage" => border_image::paints(values),
        // The native chrome draws the progress and meter value in the accent colour and
        // their track in the track colour. `auto` keeps the chrome's own colours.
        "accentColor" | "controlTrackColor" => match values.get(property) {
            Some(crate::RValue::Color(_)) => true,
            Some(crate::RValue::Keyword(keyword)) => {
                matches!(keyword.as_str(), "auto" | "currentcolor")
            }
            Some(_) => false,
            None => true,
        },
        property if corner_shape::PROPERTIES.contains(&property) => {
            corner_shape::paints(values, property)
        }
        "textFillColor" | "emptyCells" => true,
        // See `glyph_outline` and `glyph_paint`.
        "fontFeatures" | "fontSynthesisSmallCaps" | "fontSynthesisPosition" => true,
        "fontSynthesisWeight" | "fontSynthesisStyle" | "glyphSmoothing" | "glyphScaleX"
        | "glyphSkewX" | "fixedGlyphAdvance" => true,
        "tallScriptGlyphVariant" => keyword(values, property) != Some("compact"),
        // dui-layout already placed the boxes and text lines these styles move.
        "borderCollapse"
        | "borderSpacing"
        | "captionSide"
        | "tableLayout"
        | "textAlignLast"
        | "minLines"
        | "minLineBoxHeight"
        | "maxLineBoxHeight"
        | "balancedLineCount"
        | "containedIntrinsicWidth"
        | "containedIntrinsicHeight"
        // Layout and paint order apply the containing blocks and stacking contexts it makes.
        | "willChange"
        // dui-layout gives scroll containers their initial offset and places sticky boxes.
        | "initialScrollTarget"
        | "initialScrollPosition"
        | "scrollSnapType"
        | "scrollSnapAlign"
        | "scrollPaddingTop"
        | "scrollPaddingRight"
        | "scrollPaddingBottom"
        | "scrollPaddingLeft"
        | "scrollMarginTop"
        | "scrollMarginRight"
        | "scrollMarginBottom"
        | "scrollMarginLeft"
        // dui-layout places anchored boxes against their anchors.
        | "anchorName"
        | "anchorScope"
        | "placementAnchor"
        | "placementArea"
        | "placementFallbacks"
        | "placementFallbackOrder"
        | "textMask"
        // Layout picks the hyphens and the line breaks of the language.
        | "contentLanguage"
        | "hyphenation"
        | "hyphenationCharacter"
        | "hyphenationLimits"
        | "lineBreakStrictness"
        | "rubyAlign"
        | "textFit"
        | "textFitMinimumSize"
        | "textFitMaximumSize"
        | "rubyOverhang"
        | "fontExtentPadding"
        | "textWidthBasis"
        | "truncationTightening"
        | "leadingDistribution"
        | "lineSpacing"
        | "paragraphSpacing"
        | "textBoxTrim"
        | "textSpacingTrim"
        // Fragmentation and float shapes: dui-layout splits the boxes and lines over the
        // columns and shortens the lines beside a float shape. What it cannot place is
        // reported as unresolved on the box.
        | "breakBefore"
        | "breakAfter"
        | "breakInside"
        | "columnSpan"
        | "columnHeight"
        | "columnWrap"
        | "minimumLinesBeforeBreak"
        | "minimumLinesAfterBreak"
        | "wrapShape"
        | "wrapShapeMargin"
        // dui-layout crops the natural size of an img and gives the view box to the image
        // painter; on other elements it reports the crop as unresolved.
        | "imageCrop" => true,
        "rubyPosition" => keyword(values, property) != Some("inter-character"),
        "textBoxEdge" => {
            !keyword(values, property).is_some_and(|edge| edge.contains("ideographic-ink"))
        }
        // The text lines hold these too. What layout cannot place it reports on the box.
        "firstBaselineOffset"
        | "lastBaselineOffset"
        | "tabSize"
        | "tabStops"
        | "maxLines"
        | "blockEllipsis"
        | "baselineSource"
        | "textIndent"
        | "truncationPosition"
        | "whiteSpace"
        | "writingDirection"
        | "writingMode"
        | "verticalGlyphOrientation"
        | "combinedUprightText"
        | "listMarkerGap"
        | "listMarkerSize" => true,
        "bidiMode" => {
            !keyword(values, property).is_some_and(|mode| mode.contains("override"))
        }
        "textAutospace" => {
            !keyword(values, property).is_some_and(|value| {
                value
                    .split(' ')
                    .any(|part| matches!(part, "punctuation" | "replace"))
            })
        }
        "textJustify" => {
            !keyword(values, property).is_some_and(|value| value.contains("no-compress"))
        }
        // dui-layout sizes contained boxes and reports the containment it cannot lay out.
        "containment" => true,
        // dui-layout trims the margins; the painter draws the boxes where they are.
        "marginTrim" => true,
        // dui-layout marks the boxes their placement hides; the painted tree leaves them out.
        "placementVisibility" => true,
        // It only lets the cascade select the current marker; by itself it draws nothing.
        "scrollMarkers" => true,
        // dui-layout extends the boxes into the safe area; the painter draws them there.
        "safeAreaInsets" => true,
        // dui-layout solves the edge constraints and gives the boxes their frames.
        "edgeConstraint" => true,
        // dui-layout places a native popup on its side of the anchor.
        "anchorPlacement" => true,
        // dui-layout decides the popover arrow and the painter fills it.
        "popoverArrowEdge" => true,
        // dui-layout ends the lines of a wrapping container after the most items.
        "maxItemsPerLine" => true,
        // dui-layout keeps the first fitting child and hides the others.
        "fittingAlternative" => true,
        // dui-layout aligns the box by its alignment rectangle and the frame reaches past it.
        "opticalInsetTop" | "opticalInsetBottom" | "opticalInsetStart" | "opticalInsetEnd" => {
            true
        }
        // dui-layout marks the boxes and the painter puts their edges on device pixels.
        "pixelSnapping" => true,
        // dui-layout places bar items in their slots and reports those it cannot show.
        "slotPlacement" => true,
        // dui-layout places the classic scroll indicators and the painter fills them.
        "scrollbarPlacement"
        | "scrollbarInsetTop"
        | "scrollbarInsetBottom"
        | "scrollbarInsetStart"
        | "scrollbarInsetEnd"
        | "scrollbarColor"
        | "scrollbarWidth" => true,
        "contentVisibility" => keyword(values, property) == Some("hidden"),
        "scrollMarkerGroup" => keyword(values, property) == Some("none"),
        // dui-layout places top-layer boxes against the viewport and paint order draws them
        // last, but the `::backdrop` box behind them is not drawn.
        "topLayer" => keyword(values, property) == Some("none"),
        "overflowClipBox" | "overflowClipMargin" => true,
        "wrap" => matches!(
            keyword(values, property),
            Some("wrap" | "nowrap" | "wrap-reverse" | "balance" | "balance-reverse")
        ),
        "textDecorationLine" => keyword(values, property).is_some_and(|line| {
            line.split_whitespace()
                .all(|s| matches!(s, "none" | "underline" | "line-through" | "overline"))
        }),
        "overflowX" | "overflowY" | "overflow" => matches!(
            keyword(values, property),
            Some("auto" | "hidden" | "clip" | "scroll" | "visible")
        ),
        // CSS `line-height: normal` is dui-layout's unset line height. Shared
        // paint uses those fragment baselines. GPUI's own text-style default is
        // the golden ratio, so the legacy div path still reports this value.
        "lineHeight" => keyword(values, "lineHeight") == Some("normal"),
        // dui-layout rewrites uppercase, lowercase, and capitalize into the
        // text lines before measurement. Shared paint draws that text, and
        // control fallback text uses the same transform.
        "textTransform" => matches!(
            keyword(values, "textTransform"),
            Some("none" | "uppercase" | "lowercase" | "capitalize")
        ),
        "justifyItems" => matches!(
            keyword(values, "justifyItems"),
            Some("start" | "center" | "end" | "stretch")
        ),
        "justifySelf" => matches!(
            keyword(values, "justifySelf"),
            Some("auto" | "start" | "center" | "end" | "stretch")
        ),
        _ => {
            crate::decoration::paints(values, property) || crate::emphasis::paints(values, property)
        }
    }
}

/// Whether the box casts a shadow or has one inside.
pub(crate) fn casts_shadow(values: &Values) -> bool {
    box_shadow::casts(values)
}

/// Whether a node is a progress bar without a value in its native look, which moves.
pub(crate) fn animated_progress(node: &Value, values: &Values) -> bool {
    node.get("tag").and_then(Value::as_str) == Some("progress")
        && control_value::native(node, values)
        && node.pointer("/props/value").is_none()
}

#[cfg(test)]
mod tests {
    use super::paints_property;
    use crate::{
        RenderEnv,
        shared::{
            controls::control_part_color,
            placed::{enter_transform, leave_transform},
            style_values::Values,
        },
    };

    #[test]
    fn broken_borders_are_exact_under_every_transform() {
        let mut values = Values::new();
        values.insert(
            "borderStyle".into(),
            crate::RValue::Keyword("dashed".into()),
        );
        values.insert(
            "transformDepthMode".into(),
            crate::RValue::Keyword("shared".into()),
        );
        for operation in [
            serde_json::json!({ "rotate": { "degrees": 30 } }),
            serde_json::json!({ "skew": { "x": 20, "y": 0 } }),
            serde_json::json!({ "rotate3d": { "x": 0, "y": 1, "z": 0, "degrees": 40 } }),
        ] {
            values.insert(
                "transform".into(),
                crate::RValue::Transforms(serde_json::json!({ "operations": [operation] })),
            );
            for property in ["transform", "perspectiveDistance", "transformDepthMode"] {
                assert!(paints_property(&values, property), "{property}");
            }
            let mut report = crate::RenderReport::default();
            leave_transform(enter_transform(&values, &RenderEnv::default(), &mut report));
            assert!(report.unrenderable.is_empty());
        }
    }

    #[test]
    fn control_part_colors_paint_only_as_colors_or_auto() {
        let with = |value: crate::RValue| {
            let mut values = Values::new();
            values.insert("accentColor".into(), value);
            values
        };
        let accent = with(crate::RValue::Color(0xff0000ff));
        assert!(paints_property(&accent, "accentColor"));
        assert_eq!(control_part_color(&accent, "accentColor"), Some(0xff0000ff));
        let auto = with(crate::RValue::Keyword("auto".into()));
        assert!(paints_property(&auto, "accentColor"));
        assert_eq!(control_part_color(&auto, "accentColor"), None);
        assert!(!paints_property(
            &with(crate::RValue::Number(1.0)),
            "accentColor"
        ));
        // No thumb is drawn, so a thumb colour stays reported.
        assert!(!paints_property(&Values::new(), "controlThumbColor"));
    }
}
