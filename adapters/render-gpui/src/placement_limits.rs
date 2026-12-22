//! Why the painter cannot show some box, scroll and placement styles yet.

pub fn reason(property: &str) -> Option<&'static str> {
    Some(match property {
        "embeddedContentSizing" => {
            "an embedded document is not laid out, so its content size is unknown"
        }
        "subtreeFit" => "dui-layout does not scale a subtree into its box yet",
        "spacePriority" => "dui-layout does not hand out space to siblings by priority yet",
        "scrollMarkerGroup" => "scroll marker boxes are not generated, so their group has no box",
        "topLayer" => {
            "the box is placed and painted in the top layer, but its `::backdrop` box is not \
             generated, so the backdrop behind it is not drawn"
        }
        "contentVisibility" => {
            "whether `auto` skips content far from the viewport depends on a viewport position \
             dui-layout does not decide"
        }
        "anchorPlacement" => {
            "the model does not link a native popup to its anchor box, so it is not placed \
             against it"
        }
        "edgeConstraint" => "dui-layout does not solve edge constraints between boxes yet",
        "safeAreaInsets" => {
            "the render environment has no safe-area insets, so how far content keeps clear of \
             system bars, cutouts and corners is not known"
        }
        "slotPlacement" => {
            "a bar lays out its slots itself, and the model does not describe the bar's layout"
        }
        "depthAlignment" => "dui-layout places boxes in a plane and has no depth axis",
        "fittingAlternative" => {
            "dui-layout does not choose the first child that fits among alternatives yet"
        }
        "maxItemsPerLine" => "dui-layout does not end a wrapping line after a number of items yet",
        "scrollbarPlacement"
        | "scrollbarInsetTop"
        | "scrollbarInsetBottom"
        | "scrollbarInsetStart"
        | "scrollbarInsetEnd" => "scrollbars are not drawn, so where they sit is not shown",
        "opticalInsetTop" | "opticalInsetBottom" | "opticalInsetStart" | "opticalInsetEnd" => {
            "dui-layout aligns the box by its frame, not by its optical bounds, yet"
        }
        "pixelSnapping" => "dui-layout does not round box edges to device pixels yet",
        "masonryTolerance" => {
            "dui-layout has no masonry layout, and Chrome 159 has none to measure it against"
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unsupported_placement_styles_name_their_cause() {
        assert!(reason("scrollMarkerGroup").is_some_and(|text| text.contains("marker")));
        assert_eq!(reason("marginTrim"), None);
        assert!(reason("topLayer").is_some_and(|text| text.contains("::backdrop")));
        assert!(reason("edgeConstraint").is_some_and(|text| text.contains("constraints")));
        assert!(reason("scrollbarInsetEnd").is_some_and(|text| text.contains("scrollbars")));
        assert_eq!(reason("width"), None);
    }
}
