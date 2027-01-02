/// How the rows of an unverified screen are told and counted.
pub struct Unverified {
    pub code: &'static str,
    pub reason: &'static str,
    pub count: &'static str,
}

const fn unverified(code: &'static str, reason: &'static str, count: &'static str) -> Unverified {
    Unverified {
        code,
        reason,
        count,
    }
}

/// Application code received a layout answer nothing proves before settle (#922).
pub(super) const LAYOUT_READ: Unverified = unverified(
    "layout-read-unknown",
    "layout read unknown",
    "unverifiedLayoutReadUnknown",
);

/// The codes of `executed_verification` in crates/dui.
pub static UNVERIFIED: [Unverified; 9] = [
    LAYOUT_READ,
    // The document never became quiet (#1001).
    unverified(
        "never-settled-time-dependent",
        "never-settled time-dependent",
        "unverifiedNeverSettledTimeDependent",
    ),
    // Work due inside the time states never ran (#1479).
    unverified(
        "timer-drain-incomplete",
        "timer drain incomplete",
        "unverifiedTimerDrainIncomplete",
    ),
    unverified(
        "script-animation-unverified",
        "script animation not interpolated",
        "unverifiedScriptAnimation",
    ),
    // The execution used random values no seed reaches.
    unverified(
        "random-values-unseeded",
        "random values without a seed",
        "unverifiedRandomValues",
    ),
    unverified(
        "shadow-root-unresolved",
        "shadow root unresolved",
        "unverifiedShadowRoot",
    ),
    unverified(
        "unsupported-browser-api",
        "unsupported browser API",
        "unverifiedBrowserApi",
    ),
    unverified(
        "executed-runs-differ",
        "two runs differ",
        "unverifiedRunsDiffer",
    ),
    unverified(
        "dialog-presentation-unverified",
        "dialog presentation unverified",
        "unverifiedDialogPresentation",
    ),
];
