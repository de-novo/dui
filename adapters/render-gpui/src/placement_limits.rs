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
        "slotPlacement" => {
            "a bar lays out its slots itself, and the model does not describe the bar's layout"
        }
        "depthAlignment" => "dui-layout places boxes in a plane and has no depth axis",
        "scrollbarPlacement"
        | "scrollbarInsetTop"
        | "scrollbarInsetBottom"
        | "scrollbarInsetStart"
        | "scrollbarInsetEnd" => "scrollbars are not drawn, so where they sit is not shown",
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
        assert_eq!(reason("edgeConstraint"), None);
        assert!(reason("scrollbarInsetEnd").is_some_and(|text| text.contains("scrollbars")));
        assert_eq!(reason("width"), None);
    }
}
