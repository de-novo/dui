//! Why the painter cannot show some box, scroll and placement styles yet.

pub fn reason(property: &str) -> Option<&'static str> {
    Some(match property {
        "marginTrim" => "dui-layout does not trim the margins of children yet",
        "embeddedContentSizing" => {
            "an embedded document is not laid out, so its content size is unknown"
        }
        "subtreeFit" => "dui-layout does not scale a subtree into its box yet",
        "spacePriority" => "dui-layout does not hand out space to siblings by priority yet",
        "scrollMarkerGroup" => "scroll marker boxes are not generated, so their group has no box",
        "contentVisibility" => {
            "whether `auto` skips content far from the viewport depends on a viewport position \
             dui-layout does not decide"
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
        assert!(reason("marginTrim").is_some());
        assert_eq!(reason("width"), None);
    }
}
