//! Binding plans for the existing measured Apple appearance readers.
//! Selectors remain ordered as in the host registry. A negative index reads
//! the most recent fact, while geometry modifiers use the first fact.
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "camelCase")]
pub(super) enum Request {
    Rules,
    Absent {
        path: String,
    },
    Keyboard {
        height: Option<f64>,
        positive_infinity: bool,
    },
    Stack {
        hidden: bool,
        keeps: bool,
    },
    Effect {
        owner: String,
        name: String,
    },

    Role {
        api: String,
    },
    Label {
        api: String,
    },
    Style {
        owner: String,
        name: String,
    },
}
impl Request {
    pub(super) fn reply(self) -> Value {
        match self {
            Self::Absent { path } => json!(format!(
                "{path} is code of the app, and its result is not given"
            )),
            Self::Rules => json!({
            "filters":["layerBlend","layerFilters","imageMask"],
            "images":["capInsets","flippedImage","alignmentRect"],
            "views":["dimmedTint","keptMargins","turnedContent"],
            "sizes":["ratioFrame","containerFrame","unsizedCell","centeredAt","guidePadding","buttonWidth","askedSize"],
            "strokes":["strokedShape","strokeInside"],
            "first":0,"latest":-1
            }),
            Self::Keyboard {
                height,
                positive_infinity,
            } => {
                if positive_infinity || height.is_some_and(|x| x > 0.) {
                    json!({"error":"What the modifier does with the room of the keyboard is not known"})
                } else {
                    json!({"regions":{"value":"container"}})
                }
            }
            Self::Stack { hidden, keeps } => {
                if hidden && keeps {
                    json!({"model":{"property":"visibility","value":{"kind":"keyword","value":"hidden"}}})
                } else {
                    Value::Null
                }
            }
            Self::Effect { owner, name } | Self::Style { owner, name } => {
                json!(format!("{owner}.{name}"))
            }

            Self::Role { api } => json!(api.rsplit('.').next()),
            Self::Label { api } => json!(api.rsplit('.').next() == Some("increased")),
        }
    }
}
#[cfg(any(test, target_arch = "wasm32"))]
pub(super) fn projection(
    empty: bool,
    model: bool,
    content: bool,
    value: bool,
    plain: bool,
) -> Option<&'static str> {
    if empty {
        Some("empty")
    } else if model {
        Some("model")
    } else if content {
        Some("content")
    } else if !value {
        None
    } else if plain {
        Some("plain")
    } else {
        Some("gives")
    }
}
#[cfg(any(test, target_arch = "wasm32"))]
pub(super) fn stroke(paint: bool, width: bool) -> &'static str {
    if paint {
        "paint"
    } else if width {
        "width"
    } else {
        "inset"
    }
}
#[cfg(target_arch = "wasm32")]
#[path = "live.rs"]
mod live;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn models_precede_content_and_absent_values_stay_absent() {
        let project = |model, content, value| projection(false, model, content, value, false);
        assert_eq!(project(true, true, true), Some("model"));
        assert_eq!(project(false, true, true), Some("content"));
        assert_eq!(project(false, false, true), Some("gives"));
        assert!(project(false, false, false).is_none());
    }
    #[test]
    fn stack_requires_both_observations() {
        for hidden in [false, true] {
            for keeps in [false, true] {
                let reply = Request::Stack { hidden, keeps }.reply();
                assert_eq!(!reply.is_null(), hidden && keeps);
                if !reply.is_null() {
                    assert_eq!(reply["model"]["value"]["value"], "hidden")
                }
            }
        }
    }
    #[test]
    fn keyboard_does_not_infer_an_unmeasured_region() {
        for height in [None, Some(-1.), Some(0.), Some(0.1)] {
            let reply = Request::Keyboard {
                height,
                positive_infinity: false,
            }
            .reply();
            assert_eq!(reply.get("error").is_some(), height.is_some_and(|x| x > 0.));
        }
    }
    #[test]
    fn selectors_keep_order_and_paint_precedes_width() {
        let rules = Request::Rules.reply();
        assert_eq!(rules["images"][0], "capInsets");
        assert_eq!(rules["sizes"][6], "askedSize");
        assert_eq!(stroke(true, true), "paint");
        assert_eq!(stroke(false, true), "width");
        assert_eq!(stroke(false, false), "inset");
    }
    #[test]
    fn only_the_final_component_selects_prominence() {
        for (name, expected) in [
            ("SDK.increased", true),
            ("increased.false", false),
            ("increased", true),
        ] {
            assert_eq!(Request::Label { api: name.into() }.reply(), expected)
        }
    }
}
