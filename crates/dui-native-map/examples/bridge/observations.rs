//! Only observations cross the wire. Node keeps live result objects, provenance
//! and callbacks, even when a result contains a cycle or an undefined field.
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "camelCase")]
pub(super) enum Observation {
    Appearance {
        request: super::views::Request,
    },
    Returned {
        own: bool,
        source: bool,
    },
    Callback {
        present: bool,
        each: bool,
        array: bool,
        wrap: bool,
    },
    Item {
        name: String,
        index: usize,
    },
    Point {
        path: String,
        valid: bool,
    },
    AndroidSibling {
        kind: String,
        unit: bool,
        foreground: bool,
        enabled: bool,
    },
    ViewSibling {
        name: String,
    },
    KeyPath {
        path: String,
    },
}

impl Observation {
    pub(super) fn reply(self) -> Value {
        match self {
            Self::Appearance { request } => request.reply(),
            Self::Returned { own, source } => json!(if own {
                "result"
            } else if source {
                "absent"
            } else {
                "original"
            }),
            Self::Callback {
                present,
                each,
                array,
                wrap,
            } => {
                if !present {
                    json!({"error":" is code of the app, and the facts do not include what it returns"})
                } else if each && !array {
                    json!({"error":" gives one length for each item, and the facts do not include them all"})
                } else if each {
                    json!({"near":"scrollDirection","missing":"It depends on the scroll axis, and the facts do not include scrollDirection"})
                } else {
                    json!({"wrap":wrap})
                }
            }
            Self::Item { name, index } => json!({"unit":"dp","on":format!("{name}-{}",index+1)}),
            Self::Point { path, valid } => {
                if valid {
                    json!([{"path":format!("{path}.left"),"field":"dx","unit":"dp"},{"path":format!("{path}.top"),"field":"dy","unit":"dp"}])
                } else {
                    json!({"error":" is code of the app, and the facts do not include the point it returns"})
                }
            }
            Self::AndroidSibling {
                kind,
                unit,
                foreground,
                enabled,
            } => match kind.as_str() {
                "androidDrawable" if !unit && !foreground => {
                    json!({"path":"Android/R.attr.layout_width","own":true})
                }
                "shadowAlpha" if !unit => json!({"option":"color"}),
                "shiftedInk" if !unit && enabled => {
                    json!({"path":"Android/R.attr.useBoundsForWidth"})
                }
                _ => Value::Null,
            },
            Self::ViewSibling { name } => match name.as_str() {
                "other" | "start" => json!({"option":name}),
                _ => json!({"path":format!("Android/R.attr.{name}")}),
            },
            Self::KeyPath { path } => {
                let stripped = path
                    .strip_prefix('\\')
                    .and_then(|s| s.split_once('.'))
                    .filter(|(ty, _)| ty.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'))
                    .map_or(path.as_str(), |(_, rest)| rest);
                json!(stripped)
            }
        }
    }
}

// JSON maps all nonfinite numbers to null and loses the sign of zero.
// Send back the tag only for values that need alternate wire spelling.
#[cfg(any(test, target_arch = "wasm32"))]
pub(super) fn exceptional_dimension(value: f64) -> bool {
    !value.is_finite() || (value == 0. && value.is_sign_negative())
}
#[cfg(test)]
mod tests {
    use super::*;
    fn reply(input: Value) -> Value {
        serde_json::from_value::<Observation>(input)
            .expect("observation")
            .reply()
    }
    #[test]
    fn missing_result_and_missing_lengths_precede_axis_read() {
        let mut request =
            json!({"op":"callback","present":false,"each":true,"array":false,"wrap":false});
        assert_eq!(
            reply(request.clone())["error"],
            " is code of the app, and the facts do not include what it returns"
        );
        request["present"] = json!(true);
        assert_eq!(
            reply(request.clone())["error"],
            " gives one length for each item, and the facts do not include them all"
        );
        request["array"] = json!(true);
        assert_eq!(reply(request)["near"], "scrollDirection");
        assert_eq!(
            reply(json!({"op":"item","index":2,"name":"cell"})),
            json!({"unit":"dp","on":"cell-3"})
        );
    }
    #[test]
    fn point_writes_both_coordinates_or_neither() {
        let point = |valid| reply(json!({"op":"point","valid":valid,"path":"origin"}));
        assert!(point(false)["error"].is_string());
        assert_eq!(
            point(true),
            json!([{"path":"origin.left","field":"dx","unit":"dp"},{"path":"origin.top","field":"dy","unit":"dp"}])
        );
    }
    #[test]
    fn sibling_lookup_respects_explicit_units_and_foreground() {
        let query = |unit, foreground| {
            reply(
                json!({"op":"androidSibling","kind":"androidDrawable","unit":unit,"foreground":foreground,"enabled":false}),
            )
        };
        assert_eq!(
            query(false, false),
            json!({"path":"Android/R.attr.layout_width","own":true})
        );
        assert!(query(true, false).is_null());
        assert!(query(false, true).is_null());
        assert_eq!(
            reply(json!({"op":"viewSibling","name":"start"})),
            json!({"option":"start"})
        );
    }
    #[test]
    fn qualified_keys() {
        for (path, want) in [
            (r"\Entry.name.first", "name.first"),
            (r"\.id", "id"),
            (r"\a-b.c", r"\a-b.c"),
            ("name.first", "name.first"),
        ] {
            assert_eq!(reply(json!({"op":"keyPath","path":path})), want);
        }
    }
    #[test]
    fn dimensions_keep_special_values() {
        for x in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -0.] {
            assert!(exceptional_dimension(x))
        }
        for x in [0., -1., f64::MIN_POSITIVE] {
            assert!(!exceptional_dimension(x))
        }
    }
}
/// Handles are valid only while Node holds the current call's collection.
/// Expand the first supplied grouping argument. Keep unexpanded entries
/// verbatim so the consumer can diagnose them, including a missing group.
#[cfg(target_arch = "wasm32")]
mod groups {
    type Handle = u32;
    const UNDEFINED: Handle = 0;
    const GROUPS: Handle = 1;
    const ENTRIES: Handle = 3;
    #[link(wasm_import_module = "groups")]
    unsafe extern "C" {
        safe fn list(value: Handle) -> Handle;
        safe fn count(list: Handle) -> u32;
        safe fn item(list: Handle, index: u32) -> Handle;
        safe fn type_of(entry: Handle) -> Handle;
        safe fn arguments_of(entry: Handle) -> Handle;
        safe fn own(value: Handle, key: Handle) -> Handle;
        safe fn truthy(value: Handle) -> bool;
        safe fn enter(entry: Handle);
        safe fn leave(entry: Handle);
        safe fn emit(entry: Handle);
    }
    fn items(value: Handle) -> impl Iterator<Item = Handle> {
        let values = list(value);
        (0..count(values)).map(move |i| item(values, i))
    }
    fn children(entry: Handle) -> Option<Handle> {
        let holds = own(GROUPS, type_of(entry));
        if !truthy(holds) {
            return None;
        }
        let name = items(holds).find(|&key| own(arguments_of(entry), key) != UNDEFINED)?;
        truthy(name).then(|| own(arguments_of(entry), name))
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn expand_groups() {
        let mut stack = vec![(UNDEFINED, items(ENTRIES))];
        while let Some((parent, level)) = stack.last_mut() {
            let Some(entry) = level.next() else {
                if *parent != UNDEFINED {
                    leave(*parent)
                }
                stack.pop();
                continue;
            };
            if let Some(inner) = children(entry) {
                enter(entry);
                stack.push((entry, items(inner)))
            } else {
                emit(entry)
            }
        }
    }
}
