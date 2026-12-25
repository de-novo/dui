//! `fontVariantCaps`: the capitals the text asks for (CSS Fonts 4 §6.6). The features of
//! `font-variant-caps` also join the composed `fontFeatures`, which draw them when the font has
//! them. The keyword says that the text asks for them at all, so that the smaller capitals made
//! up for a font without them follow `font-variant-caps` only, never `font-feature-settings`.

use super::states::FontInputState;
use dui_core::source_model as sm;
use std::collections::BTreeMap;

/// The keyword whose features `settings` are, as `font-variant-caps` parses them.
fn keyword_of(settings: &[sm::FontFeatureSetting]) -> Option<&'static str> {
    let mut on: Vec<&str> = settings
        .iter()
        .filter(|setting| setting.value != 0)
        .map(|setting| setting.tag.as_str())
        .collect();
    on.sort_unstable();
    Some(match on.as_slice() {
        ["smcp"] => "small-caps",
        ["c2sc", "smcp"] => "all-small-caps",
        ["pcap"] => "petite-caps",
        ["c2pc", "pcap"] => "all-petite-caps",
        ["unic"] => "unicase",
        ["titl"] => "titling-caps",
        _ => return None,
    })
}

/// The `fontVariantCaps` of an element, from its `font-variant-caps` input. None without one,
/// and for an input that is not proven: its own declaration says why.
pub(super) fn compose_font_variant_caps(
    states: &[BTreeMap<&'static str, FontInputState>],
    element_index: usize,
) -> Option<(sm::StyleValue, sm::StyleSource)> {
    let FontInputState::Value { value, from } =
        states.get(element_index)?.get("font-variant-caps")?
    else {
        return None;
    };
    let keyword = match value {
        sm::StyleValue::Keyword { value } if value == "normal" => "normal",
        sm::StyleValue::FontFeatures { settings } => keyword_of(settings)?,
        _ => return None,
    };
    Some((
        sm::StyleValue::Keyword {
            value: keyword.to_owned(),
        },
        from.clone(),
    ))
}

#[cfg(test)]
mod tests {
    use super::keyword_of;
    use dui_core::source_model as sm;

    fn settings(tags: &[&str]) -> Vec<sm::FontFeatureSetting> {
        tags.iter()
            .map(|tag| sm::FontFeatureSetting {
                tag: (*tag).to_owned(),
                value: 1,
            })
            .collect()
    }

    #[test]
    fn each_caps_keyword_comes_back_from_its_features() {
        for (tags, keyword) in [
            (&["smcp"][..], Some("small-caps")),
            (&["smcp", "c2sc"], Some("all-small-caps")),
            (&["pcap"], Some("petite-caps")),
            (&["pcap", "c2pc"], Some("all-petite-caps")),
            (&["unic"], Some("unicase")),
            (&["titl"], Some("titling-caps")),
            (&["smcp", "liga"], None),
        ] {
            assert_eq!(keyword_of(&settings(tags)), keyword, "{tags:?}");
        }
    }
}
