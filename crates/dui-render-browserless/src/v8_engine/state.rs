//! What the host keeps between calls, in one slot of the isolate.

use super::compress::Codec;
use super::files::Files;
use std::{
    collections::{BTreeMap, HashMap, VecDeque},
    time::Instant,
};

/// One context that the host made, with its global object: scripts and modules name a context
/// by its global, as `vm` does.
pub(super) struct ContextEntry {
    pub context: v8::Global<v8::Context>,
    pub global: v8::Global<v8::Object>,
}

/// One module record that `compileModule` made.
pub(super) struct ModuleEntry {
    pub module: v8::Global<v8::Module>,
    /// The context it was compiled for; it is linked and evaluated there.
    pub context: v8::Global<v8::Context>,
    pub identity: i32,
    /// What each import specifier of this module was linked to: an index into `modules`.
    pub linked: HashMap<String, usize>,
    /// Fills `import.meta` of this module.
    pub import_meta: Option<v8::Global<v8::Function>>,
}

/// A timer of the host's own event loop. Its callback stays in JavaScript; the loop only says
/// which id is due.
pub(super) struct Timer {
    /// A timer that does not keep the process alive, as Node's `unref()`.
    pub keeps_alive: bool,
}

#[derive(Default)]
pub(super) struct Host {
    pub contexts: Vec<ContextEntry>,
    pub modules: Vec<ModuleEntry>,
    /// The `import()` handlers of scripts and modules, by the number in their origin.
    pub dynamic: Vec<v8::Global<v8::Function>>,
    pub timers: BTreeMap<(Instant, u64), Timer>,
    pub timer_deadlines: HashMap<u64, (Instant, u64)>,
    pub next_timer: u64,
    pub immediates: VecDeque<u64>,
    /// Runs a due timer or immediate by its id: `run(kind, id)`.
    pub task_runner: Option<v8::Global<v8::Function>>,
    /// Gets an exception that no code caught, and a rejection that no code handled.
    pub uncaught: Option<v8::Global<v8::Function>>,
    pub unhandled: Option<v8::Global<v8::Function>>,
    pub rejections: Vec<(v8::Global<v8::Promise>, v8::Global<v8::Value>)>,
    pub files: Files,
    /// Open streaming codecs, by number.
    pub codecs: HashMap<u64, Codec>,
    pub next_codec: u64,
    pub exit_code: Option<i32>,
    /// The main module, the worker bundle, and its `import.meta.url`.
    pub main: Option<(v8::Global<v8::Module>, String)>,
    pub started: Option<Instant>,
}

impl Host {
    pub fn new(files: Files) -> Self {
        Self {
            files,
            started: Some(Instant::now()),
            ..Self::default()
        }
    }
}

pub(super) fn host<'a>(scope: &'a mut v8::PinScope<'_, '_>) -> Option<&'a mut Host> {
    scope.get_slot_mut::<Host>()
}
