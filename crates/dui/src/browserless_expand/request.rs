//! Owns the public request and result types of an executed expansion.

use super::build_evidence;
use crate::{served_fonts::ServedFonts, served_inputs::ServedFacts};
use dui_core::source_model::SourceModel;
use dui_render_browserless::budget::ProcessBudget;
use serde_json::Value;
use std::{
    borrow::Cow,
    net::IpAddr,
    path::{Path, PathBuf},
    sync::{Arc, atomic::AtomicBool},
    time::Duration,
};

/// Which moment of its virtual time an executed page is shown at. The command line, the viewer
/// and the archive ask for the default; the worker chooses that moment (`time/shown-time.mts`).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ExecuteTimeSelection {
    /// After the last change of a page whose work ends, else as the page settled.
    #[default]
    Shown,
    /// One document of all times. A value that differs between times is unknown in it.
    Combined,
    Settle,
    TimeMs(u64),
}

impl ExecuteTimeSelection {
    /// An offered virtual time in milliseconds, or the word for a moment.
    pub fn from_text(text: &str) -> Option<Self> {
        match text {
            "settle" => Some(Self::Settle),
            "combined" => Some(Self::Combined),
            time => time.parse().ok().map(Self::TimeMs),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct ExecuteOptions {
    /// Generated suffix after the selected state's explicit plan. Even an empty
    /// suffix requests an initial observation. Never mutate the bound input file.
    pub exploration: Option<Vec<dui_core::state_machine::recorded::Action>>,
    /// The caller expands the executed model itself, so a stored expansion does not do.
    pub keep_model: bool,
    /// The first run of an explored path measures its targets in the document of each visit.
    /// One search shares this. It turns false once that did not do for a path.
    pub measure_targets: Option<Arc<AtomicBool>>,
    /// Preserve a default navigation as the result of its requested archive card.
    pub archive_navigation: bool,
    /// The caller shows the picture, so a page that draws nothing fails with that reason. Without
    /// this the caller gets its model, whose evidence says that it draws nothing.
    pub needs_picture: bool,
    /// Media selections also apply to script when no static width was supplied.
    pub media: dui_expand::MediaEnvironment,
    pub enabled: bool,
    /// Latest source edit observed by this live viewer. Zero for archive/CLI use.
    pub source_edit_ns: u128,
    pub artifact_root: Option<PathBuf>,
    /// Explicit public URL directory for local assets. Never changes the selected route.
    pub asset_prefix: Option<String>,
    /// Also serve a byte-bound literal HTML document under the public prefix.
    pub site_prefix: bool,
    pub html: Option<PathBuf>,
    /// The document comes from the running local server that `base_url` names.
    pub served: bool,
    /// The address of that server, which can be named `localhost`.
    pub served_address: Option<IpAddr>,
    /// The fonts that this server gave already.
    pub(crate) served_fonts: Arc<ServedFonts>,
    pub time_zone: dui_ports::TimeZone,
    pub module: Option<String>,
    pub virtual_clock: bool,
    pub bootstrap_js: Option<PathBuf>,
    pub base_url: Option<String>,
    /// dui made up a part of the address in `base_url`.
    pub made_up_address: bool,
    /// The route whose screen to execute when the component is the screen of several routes.
    pub route: Option<String>,
    pub timeout_ms: Option<u64>,
    pub execute_time: ExecuteTimeSelection,
    pub memory_mebibytes: Option<u64>,
    pub report_path: Option<PathBuf>,
    pub language: Option<String>,
    /// Where a page that stays open leaves the errors that it opened with, for the one after it.
    pub opened_with: Option<PathBuf>,
    /// The page before this one could not stay open. This one stays as it is when the project has
    /// another font meanwhile, or a font that goes on changing would open pages for ever.
    pub keeps_fonts: bool,
    pub cancellation: Option<Arc<AtomicBool>>,
}

impl ExecuteOptions {
    /// The CPU time that one run of the screen may take.
    pub(crate) fn cpu_limit(&self) -> Duration {
        Duration::from_millis(self.timeout_ms.unwrap_or(10_000).max(1))
    }
}

/// The limits of one run of a screen. The build that finds the routes has limits of its own.
pub(crate) fn screen_limits(cpu: Duration) -> ProcessBudget {
    ProcessBudget::cpu(cpu)
}

pub enum PreparedExpansion {
    Expanded(Box<dui_expand::ExpandedModel>),
    Cached { model: Value, report: Value },
}

pub struct ExecutionPreparation<'a> {
    pub dependencies: build_evidence::Hashes,
    /// Private, cache-only observations consumed while exploring a path.
    pub(crate) cache_reads: crate::remote_resources::CacheReads,
    pub model: Cow<'a, SourceModel>,
    pub evidence: Option<Value>,
    pub failure: Option<String>,
    pub expanded: Option<PreparedExpansion>,
    /// Exact bytes for runtime-constructed font faces in this execution, keyed by hash.
    /// They are verified again before measurement or archive materialization.
    pub runtime_fonts: std::collections::BTreeMap<String, Vec<u8>>,
    /// About the running server that the document came from, when it came from one.
    pub served: ServedFacts,
}

pub(super) fn reown_preparation<'a>(
    preparation: ExecutionPreparation<'_>,
) -> ExecutionPreparation<'a> {
    let model = match preparation.model {
        Cow::Borrowed(model) => Cow::Owned(model.clone()),
        Cow::Owned(model) => Cow::Owned(model),
    };
    ExecutionPreparation {
        dependencies: preparation.dependencies,
        cache_reads: preparation.cache_reads,
        model,
        evidence: preparation.evidence,
        failure: preparation.failure,
        expanded: preparation.expanded,
        runtime_fonts: preparation.runtime_fonts,
        served: preparation.served,
    }
}

pub struct PrepareModelRequest<'a> {
    pub model_path: &'a Path,
    pub component: &'a str,
    pub inputs: Option<&'a Value>,
    pub state: Option<&'a str>,
    pub width: Option<f64>,
    pub height: Option<f64>,
    pub model_sha256: Option<&'a str>,
    pub options: &'a ExecuteOptions,
    pub expand_options: Option<&'a dui_expand::ExpandOptions>,
}
