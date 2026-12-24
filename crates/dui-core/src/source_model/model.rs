//! The source model itself, and redirects resolved within it.

use super::animation;
use super::built_css::cascade::BuiltCssCascade;
use super::component::Component;
use super::document_ancestry::DocumentAncestryProof;
use super::document_style::DocumentStyle;
use super::edge::{Edge, RedirectEdge, RedirectResolution, RedirectTarget, normalize_route};
use super::environment::ExpansionEnvironment;
use super::execution::{ExecutedDocument, MockValue};
use super::item_schema::ItemSchema;
use super::motion::Motion;
use super::screen::Screen;
use super::slot::{FetchRead, SessionRead, SessionWrite};
use super::source::{Extractor, Location, SourceFile};
use super::text_selection::TextSelection;
use super::token::Token;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SourceModel {
    pub schema_version: u32,
    pub extractor: Extractor,
    pub files: Vec<SourceFile>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub screens: Vec<Screen>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub components: Vec<Component>,
    /// Effective document typography extracted from a bundled stylesheet, when proven.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub document_style: Option<DocumentStyle>,
    /// Occurrence-specific proof that two intrinsic source elements are direct parent and
    /// child in one emitted initial document. Expansion may use this only for the exact
    /// route, build and pre-script state the evidence names.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub document_ancestry: Vec<DocumentAncestryProof>,
    /// Shared built-CSS cascade evidence used by expansion-time per-instance proofs.
    /// Rules are stored once here and declarations reference them by id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub built_css_cascade: Option<BuiltCssCascade>,
    /// Declared motion timelines and bindings. Playback inputs such as clocks and gesture
    /// velocity remain outside the source model.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub motion: Vec<Motion>,
    /// Everything that changes over time, in the union form. The sampler of `crate::motion`
    /// reads it together with `motion`; renderers read neither.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub animations: Vec<animation::Animation>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub item_schemas: Vec<ItemSchema>,
    /// Standard storage/cookie reads proven by syntax or the official compiler.
    /// A missing key means the key is dynamic or otherwise unresolved.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub session_reads: Vec<SessionRead>,
    /// Standard storage writes whose serialized value shape is proven by the official compiler.
    /// Only literal-key `Storage.setItem` writes through the platform JSON serializer appear here.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub session_writes: Vec<SessionWrite>,
    /// Standard `fetch` request sites whose response type is proven by the official compiler.
    /// A missing URL means the request target is dynamic or otherwise unresolved.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fetch_reads: Vec<FetchRead>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tokens: Vec<Token>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub edges: Vec<Edge>,
    /// Routes the router configuration declares as redirects. A redirect route is not a
    /// screen: a request for `from` is answered by the declared target. Additive schema-v1
    /// feature (`ReaderFeature::RedirectEdge`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub redirect_edges: Vec<RedirectEdge>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub diagnostics: Vec<Diagnostic>,
    /// Input values selected from type-derived mocks by expansion. Source extraction never
    /// writes this field; it exists only in expanded artifacts so renderers can label them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mock_values: Vec<MockValue>,
    /// Host viewport values selected by expansion. Source extraction never writes this field;
    /// it exists only in expanded artifacts so renderers can label viewport-proven values.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub viewport_values: Vec<MockValue>,
    /// Expansion environment facts resolved by the CLI shell and passed through the pure core.
    /// Source extraction leaves this absent; expansion writes it even when the language is unknown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub environment: Option<ExpansionEnvironment>,
    /// The document the browserless executor ran for an executed expansion. Source
    /// extraction never writes this field; renderers use it to load the executed tree's
    /// same-origin resources from the build output the executor served.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub executed_document: Option<ExecutedDocument>,
    /// The selected text of the input state ([`TextSelection`]). Source extraction never
    /// writes this field; expansion copies it from the selected state.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_selection: Option<TextSelection>,
}

/// Follows declared redirect edges from `route`. Pure: the same model and route always give
/// the same result. A target that is runtime-computed, not a concrete screen route, or part
/// of a cycle stays unknown with a reason; nothing is guessed.
pub fn resolve_redirect(model: &SourceModel, route: &str) -> RedirectResolution {
    let find = |route: &str| {
        let route = normalize_route(route);
        model
            .redirect_edges
            .iter()
            .find(|edge| normalize_route(&edge.from) == route)
    };
    let Some(mut edge) = find(route) else {
        return RedirectResolution::NotRedirect;
    };
    let mut chain = vec![normalize_route(route).to_owned()];
    loop {
        let target = match &edge.to {
            RedirectTarget::Route { route } => normalize_route(route).to_owned(),
            RedirectTarget::Unresolved { reason } => {
                return RedirectResolution::Unknown {
                    chain,
                    reason: format!("redirect target of {} is unresolved: {reason}", edge.from),
                };
            }
        };
        if chain.contains(&target) {
            chain.push(target);
            return RedirectResolution::Unknown {
                reason: format!("declared redirects form a cycle: {}", chain.join(" → ")),
                chain,
            };
        }
        chain.push(target.clone());
        if let Some(next) = find(&target) {
            edge = next;
            continue;
        }
        let screens: Vec<&Screen> = model
            .screens
            .iter()
            .filter(|screen| {
                screen
                    .route
                    .as_deref()
                    .is_some_and(|candidate| normalize_route(candidate) == target)
            })
            .collect();
        return match screens.as_slice() {
            [screen] => RedirectResolution::Screen {
                chain,
                screen: screen.id.clone(),
            },
            [] => RedirectResolution::Unknown {
                reason: format!("redirect target {target} is not a concrete screen route"),
                chain,
            },
            _ => RedirectResolution::Unknown {
                reason: format!("redirect target {target} names more than one screen"),
                chain,
            },
        };
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Diagnostic {
    pub code: String,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub location: Option<Location>,
}
