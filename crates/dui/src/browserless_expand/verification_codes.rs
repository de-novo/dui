pub(super) const SHADOW_ROOT_UNRESOLVED: &str = "shadow-root-unresolved";
/// Diagnostic code and `unverified` reason of a layout-read-tainted settled screen.
pub(super) const LAYOUT_READ_UNKNOWN: &str = "layout-read-unknown";
/// Diagnostic code and `unverified` reason of an execution that used random values no seed
/// reaches. Such a value can decide any branch, so another run may draw another screen.
pub(super) const RANDOM_VALUES_UNSEEDED: &str = "random-values-unseeded";
/// Two runs of a static document with the same input that do not give the same page.
pub(super) const EXECUTED_RUNS_DIFFER: &str = "executed-runs-differ";
pub(super) const SCRIPT_ANIMATION_UNVERIFIED: &str = "script-animation-unverified";
/// Diagnostic code and `unverified` reason of the combined output of an execution that never
/// reached the quiet-settle condition. The per-element `time-dependent` markers still explain
/// which observed mutations participate, but timer chains can change text, attributes, structure,
/// and styles; the model has no per-value unresolved form for all of those facts, so the whole
/// screen is not verification evidence.
pub(super) const NEVER_SETTLED_TIME_DEPENDENT: &str = "never-settled-time-dependent";
/// #1479: a drain bound stopped a settled execution while virtual work due inside the time-state
/// horizon was still pending. Such work never ran, so the combined document carries no
/// `time-dependent` mark for the values it would change. Work due only past the horizon is the
/// explicit `beyondHorizon` limit instead.
pub(super) const TIMER_DRAIN_INCOMPLETE: &str = "timer-drain-incomplete";
/// The diagnostics that make an executed screen unverified.
pub(super) const UNVERIFIED_EXECUTIONS: [&str; 9] = [
    LAYOUT_READ_UNKNOWN,
    NEVER_SETTLED_TIME_DEPENDENT,
    TIMER_DRAIN_INCOMPLETE,
    SCRIPT_ANIMATION_UNVERIFIED,
    RANDOM_VALUES_UNSEEDED,
    SHADOW_ROOT_UNRESOLVED,
    dui_core::source_model::UNSUPPORTED_BROWSER_API,
    EXECUTED_RUNS_DIFFER,
    "dialog-presentation-unverified",
];
