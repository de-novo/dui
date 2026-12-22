//! `dui expand --at-time`: the screen at one moment of its transitions and animations.

mod boxes;

use crate::archive_text::FontSession;
use crate::browserless_expand::expand_container_query_fixed_point;
use crate::source_inputs::selected_values;
use dui_core::motion::{Moment, MotionNote, MotionNoteKind, sample};
use dui_core::source_model::{MediaReducedMotion, SourceModel};
use dui_expand::motion::{BEGAN_BEFORE, expand_change, expand_with_motion};
use dui_expand::{ExpandError, ExpandOptions, ExpandedModel, InputValues};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::ffi::OsStr;

/// The moment the command line names.
#[derive(Debug, Default)]
pub struct Request {
    at_ms: Option<f64>,
    from_state: Option<String>,
    started: BTreeMap<String, f64>,
    progress: BTreeMap<String, f64>,
}

impl Request {
    pub fn accepts(argument: &OsStr) -> bool {
        ["--at-time", "--from-state", "--start", "--progress"]
            .iter()
            .any(|name| argument == *name)
    }

    /// Takes the value of an accepted option.
    pub fn set(&mut self, argument: &OsStr, value: Option<&OsStr>) -> Result<(), String> {
        let name = argument.to_string_lossy();
        let value = value
            .and_then(OsStr::to_str)
            .ok_or_else(|| format!("missing value for {name}"))?;
        let number = |raw: &str| {
            let number = raw.parse::<f64>().ok().filter(|number| number.is_finite());
            number.ok_or_else(|| format!("invalid {name}"))
        };
        let pair = || {
            let (id, raw) = value
                .rsplit_once('=')
                .ok_or_else(|| format!("expected {name} ANIMATION=NUMBER"))?;
            Ok::<_, String>((id.to_owned(), number(raw)?))
        };
        match name.as_ref() {
            "--at-time" => self.at_ms = Some(number(value)?),
            "--from-state" => self.from_state = Some(value.to_owned()),
            "--start" => self.started.extend([pair()?]),
            _ => self.progress.extend([pair()?]),
        }
        Ok(())
    }

    pub fn is_set(&self) -> bool {
        self.at_ms.is_some()
    }

    /// The other options say nothing without a time, and what is missing from the frame is
    /// only in the answer when the model goes to a file.
    pub fn check(&self, executes: bool, writes_file: bool) -> Result<(), &'static str> {
        let detailed =
            self.from_state.is_some() || !self.started.is_empty() || !self.progress.is_empty();
        if detailed && !self.is_set() {
            return Err("--from-state, --start and --progress require --at-time");
        }
        if self.is_set() && !writes_file {
            return Err("--at-time requires --out");
        }
        if self.from_state.is_some() && executes {
            return Err("--from-state cannot be combined with --execute");
        }
        Ok(())
    }

    /// The inputs of the state the screen comes from, in the same environment.
    pub fn before(
        &self,
        inputs: Option<&Value>,
        after: &ExpandOptions,
    ) -> Result<Option<InputValues>, String> {
        let Some(state) = self.from_state.as_deref() else {
            return Ok(None);
        };
        let mut values = selected_values(inputs, Some(state))?;
        values.environment = after.values.environment.clone();
        Ok(Some(values))
    }

    fn moment(&self, options: &ExpandOptions) -> Moment {
        let reduce = |viewport: dui_expand::Viewport| {
            viewport.media.prefers_reduced_motion == MediaReducedMotion::Reduce
        };
        Moment {
            time_ms: self.at_ms.unwrap_or_default(),
            started: self.started.clone(),
            progress: self.progress.clone(),
            boxes: BTreeMap::new(),
            reduced_motion: options.viewport.is_some_and(reduce),
        }
    }
}

/// One frame and what is not in it.
pub struct Frame {
    pub expanded: ExpandedModel,
    /// The time and the animations that are missing from the picture, for the command's answer.
    pub summary: Value,
}

/// Expands the screen and stops it at the requested time. `before` holds the inputs of the
/// state the screen comes from.
pub fn frame(
    fonts: &mut FontSession<'_>,
    model: &SourceModel,
    options: &ExpandOptions,
    before: Option<InputValues>,
    request: &Request,
) -> Result<Frame, ExpandError> {
    let mut options = options.clone();
    options.proven_container_inline_sizes =
        expand_container_query_fixed_point(fonts, model, &options)?.proven_container_inline_sizes;
    let before = before.map(|values| ExpandOptions {
        values,
        ..options.clone()
    });
    let mut motion = match &before {
        None => expand_with_motion(model, &options)?,
        Some(before) => expand_change((model, before), (model, &options))?,
    };
    let screen = &mut motion.expanded.model;
    boxes::settle_sizes(fonts, screen, &options);
    let mut moment = request.moment(&options);
    for given in [&mut moment.started, &mut moment.progress] {
        give_to_followers(given, screen);
    }
    let old = motion.before.as_ref().map(|before| &before.model);
    moment.boxes = boxes::changes(fonts, old, screen, &options);
    let sample = sample(&motion.expanded.model, &moment);
    let mut notes = motion.notes;
    notes.retain(|note| {
        note.kind != MotionNoteKind::Open(BEGAN_BEFORE)
            || !request.started.contains_key(&note.animation)
    });
    notes.extend(sample.notes);
    Ok(Frame {
        expanded: ExpandedModel {
            model: sample.model,
            report: motion.expanded.report,
        },
        summary: summary(moment.time_ms, &notes),
    })
}

/// What an animation changes on other nodes has the id of the animation and the node, and
/// the same time.
fn give_to_followers(given: &mut BTreeMap<String, f64>, model: &SourceModel) {
    for animation in &model.animations {
        let owner = (given.iter())
            .find(|(id, _)| {
                (animation.id.strip_prefix(*id)).is_some_and(|rest| rest.starts_with('/'))
            })
            .map(|(_, value)| *value);
        if let Some(value) = owner {
            given.entry(animation.id.clone()).or_insert(value);
        }
    }
}

fn summary(time_ms: f64, notes: &[MotionNote]) -> Value {
    let mut waiting = Vec::new();
    let mut open = Vec::new();
    for note in notes {
        let mut entry = json!({ "animation": note.animation, "target": note.target });
        if let Some(property) = note.property {
            entry["property"] = json!(property);
        }
        match &note.kind {
            MotionNoteKind::Waiting => waiting.push(entry),
            MotionNoteKind::Open(reason) => {
                entry["reason"] = json!(reason);
                open.push(entry);
            }
            MotionNoteKind::Unmodeled(name) => {
                entry["reason"] = json!(format!("the model has no property for `{name}`"));
                open.push(entry);
            }
        }
    }
    json!({ "timeMs": time_ms, "waiting": waiting, "open": open })
}

#[cfg(test)]
mod tests {
    use super::Request;
    use std::ffi::OsStr;

    fn set(request: &mut Request, name: &str, value: &str) -> Result<(), String> {
        request.set(OsStr::new(name), Some(OsStr::new(value)))
    }

    #[test]
    fn options_name_a_moment() {
        let mut request = Request::default();
        assert!(Request::accepts(OsStr::new("--at-time")));
        assert!(!Request::accepts(OsStr::new("--width")));
        set(&mut request, "--start", "a=b/animation-0=250").expect("a start");
        assert!(request.check(false, true).is_err(), "a start needs a time");
        set(&mut request, "--at-time", "-20.5").expect("a time");
        assert_eq!(request.check(true, true), Ok(()));
        assert!(request.check(false, false).is_err());
        assert_eq!(request.started["a=b/animation-0"], 250.0);
        assert!(set(&mut request, "--at-time", "soon").is_err());
        assert!(set(&mut request, "--progress", "0.5").is_err());
    }
}
