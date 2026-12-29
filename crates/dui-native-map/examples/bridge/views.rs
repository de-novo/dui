//! Binding plans for the existing measured Apple appearance readers.
//! Selectors remain ordered as in the host registry. A negative index reads
//! the most recent fact, while geometry modifiers use the first fact.
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "camelCase")]
pub(super) enum Request {
    Rules,
    Projection {
        empty: bool,
        model: bool,
        content: bool,
        value: bool,
        plain: bool,
    },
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
    ButtonWeight,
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
    Stroke {
        paint: bool,
        width: bool,
    },
}
impl Request {
    pub(super) fn reply(self) -> Value {
        match self {
            Self::Projection {
                empty,
                model,
                content,
                value,
                plain,
            } => {
                if empty {
                    json!("empty")
                } else if model {
                    json!("model")
                } else if content {
                    json!("content")
                } else if !value {
                    Value::Null
                } else if plain {
                    json!("plain")
                } else {
                    json!("gives")
                }
            }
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
            Self::ButtonWeight => json!({"font":"font(_:)","own":"fontWeight(_:)"}),
            Self::Role { api } => json!(api.rsplit('.').next()),
            Self::Label { api } => json!(api.rsplit('.').next() == Some("increased")),
            Self::Stroke { paint, width } => json!(if paint {
                "paint"
            } else if width {
                "width"
            } else {
                "inset"
            }),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn models_precede_content_and_absent_values_stay_absent() {
        let project = |model, content, value| {
            Request::Projection {
                empty: false,
                model,
                content,
                value,
                plain: false,
            }
            .reply()
        };
        assert_eq!(project(true, true, true), "model");
        assert_eq!(project(false, true, true), "content");
        assert_eq!(project(false, false, true), "gives");
        assert!(project(false, false, false).is_null());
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
        assert_eq!(
            Request::Stroke {
                paint: true,
                width: true
            }
            .reply(),
            "paint"
        );
        assert_eq!(
            Request::Stroke {
                paint: false,
                width: true
            }
            .reply(),
            "width"
        );
        assert_eq!(
            Request::Stroke {
                paint: false,
                width: false
            }
            .reply(),
            "inset"
        );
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
