//! `dui expand --at-time`: the screen at moments of its transitions and animations.

mod boxes;

use crate::archive_text::FontSession;
use crate::browserless_expand::expand_container_query_fixed_point;
use crate::source_inputs::selected_values;
use dui_core::motion::{Moment, MotionNote, MotionNoteKind, Sample, draft, sample};
use dui_core::source_model::{MediaReducedMotion, SourceModel};
use dui_expand::motion::{BEGAN_BEFORE, expand_change, expand_with_motion};
use dui_expand::{ExpandError, ExpandOptions, ExpandedModel, InputValues};
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// The moments the command line names.
#[derive(Debug, Default)]
pub struct Request {
    times_ms: Vec<f64>,
    from_state: Option<String>,
    started: BTreeMap<String, f64>,
    progress: BTreeMap<String, f64>,
}

impl Request {
    pub fn accepts(option: &str) -> bool {
        matches!(
            option,
            "--at-time" | "--from-state" | "--start" | "--progress"
        )
    }

    /// Takes the value of an accepted option.
    pub fn set(&mut self, name: &str, value: &str) -> Result<(), String> {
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
        match name {
            "--at-time" => {
                self.times_ms = value.split(',').map(number).collect::<Result<_, _>>()?;
            }
            "--from-state" => self.from_state = Some(value.to_owned()),
            "--start" => self.started.extend([pair()?]),
            _ => self.progress.extend([pair()?]),
        }
        Ok(())
    }

    pub fn is_set(&self) -> bool {
        !self.times_ms.is_empty()
    }

    /// Whether the models of several moments go to a folder.
    pub fn is_series(&self) -> bool {
        self.times_ms.len() > 1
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
            time_ms: 0.0,
            started: self.started.clone(),
            progress: self.progress.clone(),
            boxes: BTreeMap::new(),
            laid: BTreeMap::new(),
            reduced_motion: options.viewport.is_some_and(reduce),
        }
    }
}

/// One frame and what is not in it.
pub struct Frame {
    pub time_ms: f64,
    pub expanded: ExpandedModel,
    /// The time and the animations that are missing from the picture, for the command's answer.
    pub summary: Value,
}

/// Expands the screen once and stops it at every requested time. `before` holds the inputs of
/// the state the screen comes from.
pub fn frames(
    fonts: &mut FontSession<'_>,
    model: &SourceModel,
    options: &ExpandOptions,
    before: Option<InputValues>,
    request: &Request,
) -> Result<Vec<Frame>, ExpandError> {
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
    motion.notes.retain(|note| {
        note.kind != MotionNoteKind::Open(BEGAN_BEFORE)
            || !request.started.contains_key(&note.animation)
    });
    let frame = |time_ms: &f64| {
        moment.time_ms = *time_ms;
        let sample = sampled(fonts, &motion.expanded.model, &mut moment, &options);
        let notes = [motion.notes.as_slice(), &sample.notes].concat();
        Frame {
            time_ms: *time_ms,
            expanded: ExpandedModel {
                model: sample.model,
                report: motion.expanded.report.clone(),
            },
            summary: summary(*time_ms, &notes),
        }
    };
    Ok(request.times_ms.iter().map(frame).collect())
}

/// The screen of the moment. Where boxes move or resize, a layout of its draft tells first
/// where they lie among the others.
fn sampled(
    fonts: &mut FontSession<'_>,
    model: &SourceModel,
    moment: &mut Moment,
    options: &ExpandOptions,
) -> Sample {
    if !moment.boxes.is_empty() {
        let screen = draft(model, moment);
        moment.laid = boxes::places(fonts, &screen, options, &moment.boxes);
    }
    sample(model, moment)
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
mod lookahead;

#[cfg(test)]
mod tests {
    use super::Request;

    #[test]
    fn options_name_a_moment() {
        let mut request = Request::default();
        assert!(Request::accepts("--at-time"));
        assert!(!Request::accepts("--width"));
        request
            .set("--start", "a=b/animation-0=250")
            .expect("a start");
        assert!(request.check(false, true).is_err(), "a start needs a time");
        request.set("--at-time", "-20.5").expect("a time");
        assert_eq!(request.check(true, true), Ok(()));
        assert!(request.check(false, false).is_err());
        assert_eq!(request.started["a=b/animation-0"], 250.0);
        assert!(!request.is_series());
        request.set("--at-time", "0,250.5,500").expect("times");
        assert_eq!(request.times_ms, [0.0, 250.5, 500.0]);
        assert!(request.is_series());
        assert!(request.set("--at-time", "soon").is_err());
        assert!(request.set("--at-time", "0,,1").is_err());
        assert!(request.set("--progress", "0.5").is_err());
    }
}
