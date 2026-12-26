//! React Native v0.89.1 Libraries/StyleSheet/StyleSheetTypes.js spreads
//! ViewStyle into TextStyle and ImageStyle before the child declarations.
use super::Inputs;

impl Inputs {
    pub(super) fn inherited_view_style(&self, input: &str) -> Option<String> {
        let member = input
            .strip_prefix("ReactNative/TextStyle.")
            .or_else(|| input.strip_prefix("ReactNative/ImageStyle."))?;
        // The shared registry also contains newer ViewStyle declarations.
        // Do not project those onto the pinned SDK, or widen a child override
        // such as ImageStyle.overflow.
        if self.known(input)
            || matches!(
                member,
                "borderBlockWidth"
                    | "borderBlockStartWidth"
                    | "borderBlockEndWidth"
                    | "borderInlineWidth"
                    | "borderInlineStartWidth"
                    | "borderInlineEndWidth"
                    | "borderInlineColor"
                    | "borderInlineStartColor"
                    | "borderInlineEndColor"
            )
        {
            return None;
        }
        let view = format!("ReactNative/ViewStyle.{member}");
        self.known(&view).then_some(view)
    }
}
