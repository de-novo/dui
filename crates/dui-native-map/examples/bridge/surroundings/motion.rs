//! Motion facts as animations. The facts are read once and the result is written once. The
//! conversion of style facts and unreadable source values stay with the caller.
use super::*;
use dui_native_map::FactValue as F;
use dui_native_map::motion::native::{
    self as motion_facts, Cx, HANDLE, Host, Math, Segments, parts,
};
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::HashMap;

mod math {
    #[link(wasm_import_module = "math")]
    unsafe extern "C" {
        // Total scalar functions without pointer arguments.
        pub(super) safe fn platform_sin(x: f64) -> f64;
        pub(super) safe fn platform_cos(x: f64) -> f64;
        pub(super) safe fn platform_exp(x: f64) -> f64;
        pub(super) safe fn platform_log(x: f64) -> f64;
        pub(super) safe fn platform_pow(x: f64, y: f64) -> f64;
    }
}
const MATH: Math = Math {
    sin_cos: |angle| (math::platform_sin(angle), math::platform_cos(angle)),
    exp: |x| math::platform_exp(x),
    log: |x| math::platform_log(x),
    pow: |x, y| math::platform_pow(x, y),
};

/// Nesting beyond this comes from a cycle of new objects.
const DEEPEST: usize = 100;

/// A value that stays with the caller.
fn handle(v: Js) -> F {
    F::Record(vec![(HANDLE.to_owned(), F::numeric(f64::from(v.0)))])
}

/// The records that were read, with the objects they stand for, and the words that were
/// written: each of the many frames of a sampled way repeats the same few.
#[derive(Default)]
struct Source {
    known: RefCell<Vec<(F, Js)>>,
    words: RefCell<HashMap<String, Js>>,
    null: OnceCell<Js>,
}
impl Source {
    fn word(&self, word: &str) -> Js {
        if let Some(&known) = self.words.borrow().get(word) {
            return known;
        }
        let written = text(word);
        self.words.borrow_mut().insert(word.to_owned(), written);
        written
    }
    fn fact(&self, v: Js) -> F {
        self.read(v, &mut Vec::new())
    }
    fn given(&self, v: Js) -> Option<F> {
        (v != NONE).then(|| self.fact(v))
    }
    fn read(&self, v: Js, around: &mut Vec<Js>) -> F {
        if v == NONE || null(v) {
            return F::Null;
        }
        if is_string(v) {
            return F::Text(string_value(v));
        }
        if is_number(v) {
            return F::numeric(as_number(v));
        }
        for flag in [false, true] {
            if equal(v, boolean(flag)) {
                return F::Bool(flag);
            }
        }
        let inside = around.iter().any(|&one| equal(one, v));
        if !is_object(v) || inside || around.len() > DEEPEST {
            return handle(v);
        }
        around.push(v);
        let out = if is_array(v) {
            F::List(entries(v).map(|item| self.item(item, around)).collect())
        } else {
            let record = F::Record(self.fields(v, around));
            self.known.borrow_mut().push((record.clone(), v));
            record
        };
        around.pop();
        out
    }
    /// An undefined entry keeps its place in the list and is no null.
    fn item(&self, v: Js, around: &mut Vec<Js>) -> F {
        if v == NONE {
            return handle(v);
        }
        self.read(v, around)
    }
    fn fields(&self, v: Js, around: &mut Vec<Js>) -> Vec<(String, F)> {
        let mut fields = Vec::new();
        for key in v.fields() {
            let item = get(v, key);
            if item != NONE {
                fields.push((string_value(key), self.read(item, around)));
            } else if string_value(key) == "epicenter" {
                // A popup that says it has no anchor differs from one that does not say.
                fields.push(("epicenter".to_owned(), F::Null));
            }
        }
        // An argument that is undefined on purpose has no default.
        let given = v.field("arguments");
        if is_string(v.field("type")) && is_object(given) {
            let unset: Vec<F> = given
                .fields()
                .filter(|&key| get(given, key) == NONE)
                .map(|key| F::Text(string_value(key)))
                .collect();
            if !unset.is_empty() {
                fields.push(("unset".to_owned(), F::List(unset)));
            }
        }
        fields
    }
    /// The value for the caller: its own object where the value is still what was read.
    fn written(&self, v: &F) -> Js {
        match v {
            F::Null => *self.null.get_or_init(builtins::nil),
            F::Bool(flag) => boolean(*flag),
            F::Number(n) => numeric(n.value),
            F::Text(s) => self.word(s),
            F::List(items) => {
                let out = array();
                for item in items {
                    append(out, self.written(item));
                }
                out
            }
            F::Record(fields) => {
                if let [(name, F::Number(handle))] = fields.as_slice()
                    && name == HANDLE
                {
                    return Js(handle.value as u32);
                }
                let known = self.known.borrow();
                if let Some((_, own)) = known.iter().rfind(|(one, _)| one == v) {
                    return *own;
                }
                let out = fresh();
                for (key, item) in fields {
                    define(out, self.word(key), self.written(item));
                }
                out
            }
        }
    }
}

/// What the documentation or the model does not decide. It is the reason why a motion input
/// stays unresolved.
fn gap(reason: Js) -> Js {
    builtins::raised("Error", reason)
}
/// An answer of the motion converter that needs no live object.
pub(super) fn plain(action: Js, value: Js) -> Outcome {
    answered(action, value, gap)
}
/// The same for a rule that cannot go on without the answer. What is not decided is then a
/// fact that nobody gave.
pub(super) fn needed(action: Js, value: Js) -> Outcome {
    answered(action, value, builtins::missing)
}
fn answered(action: Js, value: Js, refusal: impl FnOnce(Js) -> Js) -> Outcome {
    let reply = builtins::wire(object([("motion", action), ("value", value)]))?;
    let refused = reply.field("Err");
    if refused == NONE {
        Ok(reply.field("Ok"))
    } else {
        Err(refusal(refused))
    }
}
/// The two functions of the caller, and the first failure of one of them.
struct Caller<'a> {
    source: &'a Source,
    convert: Js,
    writes: Js,
    failed: Cell<Option<Js>>,
}
impl Caller<'_> {
    fn ask(&self, function: Js, input: Js) -> Result<F, String> {
        if self.failed.get().is_none() {
            match single(function, input) {
                Ok(reply) => return Ok(Source::default().fact(reply)),
                Err(error) => self.failed.set(Some(error)),
            }
        }
        Err("The caller failed".to_owned())
    }
}
impl Host for Caller<'_> {
    fn convert(&self, fact: &F) -> Result<F, String> {
        self.ask(self.convert, list(&[self.source.written(fact)]))
    }
    fn writes(&self, platform: &str, input: &str) -> Result<Vec<String>, String> {
        let styles = self.ask(self.writes, text(&format!("{platform}/{input}")))?;
        let names = styles.items().iter();
        Ok(names
            .filter_map(|style| style.string("property").map(str::to_owned))
            .collect())
    }
    fn stopped(&self) -> bool {
        self.failed.get().is_some()
    }
}
fn around(host: &dyn Host, options: Js) -> Cx<'_> {
    let origin = if options.field("transformOrigin") != NONE {
        Source::default().fact(options.field("transformOrigin"))
    } else {
        F::List(vec![F::numeric(0.5); 2])
    };
    Cx {
        host,
        math: MATH,
        segments: Segments::read,
        origin,
        own_transform: options.yes("ownTransform"),
        rtl: options.is("direction", "rtl"),
    }
}

/// The animations of one element and the nodes that the platform adds for them:
/// `{ animations, parts, unresolved }`. `options.convert` converts the style facts of one
/// element, `target` is its node, `direction` its writing direction, `transformOrigin` its own
/// origin as shares of its size, and `ownTransform` says that its style has a transform.
fn native(facts: Js, options: Js) -> Outcome {
    let source = Source::default();
    let caller = Caller {
        source: &source,
        convert: options.field("convert"),
        writes: builtins::bound("styles.inputWrites", &[]),
        failed: Cell::new(None),
    };
    let facts: Vec<F> = entries(facts).map(|v| source.fact(v)).collect();
    let target = string_value(js_string(options.field("target")));
    let out = motion_facts::native_motion(&around(&caller, options), &target, &facts);
    match caller.failed.get() {
        Some(error) => Err(error),
        None => Ok(source.written(&out)),
    }
}

/// The easing that a curve of the platform is. What is not decided is a fact that nobody gave.
pub(super) fn curve(platform: &str, curve: Js) -> Outcome {
    let made = apply("curveOf", [text(platform), curve, NONE, NONE, NONE]);
    made.map_err(|failed| builtins::missing(failed.field("error").field("message")))
}
/// One answer about motion that another converter asks for, or the gap that it leaves.
pub(super) fn apply(name: &str, [first, second, third, ..]: [Js; 5]) -> Outcome {
    match name {
        "native" => return native(first, second),
        "plain" => return plain(first, second),
        _ => {}
    }
    let source = Source::default();
    let caller = Caller {
        source: &source,
        convert: NONE,
        writes: NONE,
        failed: Cell::new(None),
    };
    let answer = match name {
        "bodyPlaces" => {
            let steps = as_number(second).ceil().max(0.) as usize;
            parts::body_places(MATH, &source.fact(first), steps)
                .map(|places| source.written(&places))
        }
        "transitionLength" => parts::transition_length(&source.fact(first)).map(numeric),
        "colorOf" => {
            parts::color_of(source.given(first).as_ref()).map(|color| source.written(&color))
        }
        "chosen" => {
            let transitions: Vec<F> = entries(first).map(|v| source.fact(v)).collect();
            parts::chosen(&transitions, &source.fact(second), &source.fact(third)).map(|hit| {
                hit.map_or(NONE, |(index, reversed)| {
                    object([
                        ("transition", at(first, index as u32)),
                        ("reversed", boolean(reversed)),
                    ])
                })
            })
        }
        "timingOf" => {
            let cx = around(&caller, fresh());
            parts::timing_of(&cx, &string_value(first), source.given(second).as_ref())
                .map(|timing| source.written(&timing))
        }
        "curveOf" => parts::curve_of(&string_value(first), source.given(second).as_ref())
            .map(|curve| source.written(&curve)),
        "scrolled" => parts::scrolled(&source.fact(first)).map(|run| source.written(&run)),
        "scrollToMotion" => parts::scroll_to(&source.fact(first), source.given(second))
            .map(|moves| list(&[source.written(&moves)])),
        _ => Err(format!("No motion answer has the name {name}")),
    };
    answer.map_err(|reason| gap(text(&reason)))
}
