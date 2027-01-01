//! The tree of a component. Nodes, expressions, conditions and style declarations contain each
//! other.

use super::condition::Interaction;
use super::control::Control;
use super::declaration::{
    BuiltCssCascadeReference, FontSizeEvidence, StyleDeclarationProvenance, StyleSource,
    UnmodeledStyle, UnresolvedStyle,
};
use super::drawing::Drawing;
use super::environment::{ColorScheme, EnvironmentFact};
use super::length::Length;
use super::list_marker::ListMarker;
use super::model::SourceModel;
use super::particles::Particles;
use super::property::StyleProperty;
use super::role::{ElementRole, ElementRoleProvenance};
use super::shadow::{
    ShadowRootMode, ShadowRootOmission, ShadowRootProjection, ShadowSlot, ShadowSlotAssignment,
    ShadowStyleSheet,
};
use super::source::Location;
use super::symbol::Symbol;
use super::text_selection::Highlight;
use super::type_ref::TypeRef;
use super::value::StyleValue;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// A documented registry class-helper rule applied because the package is installed in the
/// selected project. `rule` and `package` carry versioned provenance, for example
/// `clsx-2` and `clsx@2.1.1`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RegistryClass {
    pub rule: String,
    pub package: String,
    pub helper: RegistryClassHelper,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub arguments: Vec<Expr>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub config: Option<RegistryClassConfig>,
}

/// Documented registry class helpers with versioned clean-room semantics.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RegistryClassHelper {
    Clsx,
    Cva,
    #[serde(rename = "tailwindMerge")]
    TailwindMerge,
    Cn,
}

/// Static helper configuration extracted from project source. Values are limited to
/// documented string shapes; unsupported dynamic configuration leaves the call opaque.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum RegistryClassConfig {
    #[serde(rename_all = "camelCase")]
    Cva {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        base: Option<String>,
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        variants: BTreeMap<String, BTreeMap<String, String>>,
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        default_variants: BTreeMap<String, String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        compound_variants: Vec<RegistryCvaCompoundVariant>,
    },
    #[serde(rename_all = "camelCase")]
    TailwindMerge {
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        theme: BTreeMap<String, Vec<String>>,
    },
}

/// A documented cva compound variant. Every variant value is a finite set because cva
/// accepts one value or an array of values for each compound condition.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RegistryCvaCompoundVariant {
    pub variants: BTreeMap<String, Vec<String>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub classes: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum Expr {
    Environment {
        fact: EnvironmentFact,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        resource: Option<String>,
    },
    /// A value supplied by the nearest enclosing provider, across component outlets.
    Context {
        context: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        path: Vec<String>,
        /// The `createContext` fallback used when no provider encloses the read.
        /// Absent means the fallback is outside the bounded proof subset.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        default: Option<Box<Expr>>,
    },
    /// Own fields of a record. Unresolved properties remain unknown independently.
    Record {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        base: Option<Box<Expr>>,
        fields: BTreeMap<String, Expr>,
    },
    Literal {
        value: Value,
    },
    /// JSON data shipped as a project file. The expression carries provenance only;
    /// expansion receives the bounded bytes through source inputs, keyed by `sha256`.
    #[serde(rename_all = "camelCase")]
    StaticAsset {
        path: String,
        sha256: String,
    },
    /// A source-proven width query evaluated against the logical screen viewport.
    #[serde(rename_all = "camelCase")]
    ViewportMatches {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        min_width: Option<Length>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        max_width: Option<Length>,
    },
    /// A literal media query evaluated by expansion against the logical viewport and
    /// proven document colour scheme. Unsupported features remain unresolved.
    ViewportMedia {
        query: String,
    },
    /// The logical viewport width in CSS pixels, known only to expansion.
    ViewportWidth,
    /// The logical viewport height in CSS pixels, known only to expansion.
    ViewportHeight,
    /// A read of a slot of the enclosing component, optionally a field path into it.
    Slot {
        slot: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        path: Vec<String>,
    },
    /// A read of the current item of an enclosing list node: a field-to-UI binding.
    Item {
        list: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        path: Vec<String>,
    },
    /// A read of a render-function parameter bound by an enclosing `invoke` node.
    Binding {
        name: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        path: Vec<String>,
    },
    /// An ordered collection whose elements can carry lexical render templates.
    Array {
        items: Vec<Expr>,
    },
    /// Project the elements of a bounded input array using a lexical parameter.
    Project {
        source: Box<Expr>,
        parameter: String,
        body: Box<Expr>,
    },
    /// Select the first or all rows with a known scalar field strictly equal to the comparison value.
    SelectRows {
        source: Box<Expr>,
        field: String,
        equals: Box<Expr>,
        first: bool,
    },
    /// Iterate a source-constructed map in insertion order, retaining the last value for duplicate keys.
    MapPairs {
        source: Box<Expr>,
    },
    /// Build a string-keyed lookup from an array of [key, value] pairs.
    Entries {
        source: Box<Expr>,
    },
    /// A JSX callback value. Captures its declaration scope when the expression is read.
    /// Drawn only through an `invoke` node. A zero-argument function is still a callback.
    Template {
        node: Box<Node>,
    },
    /// A UI node value, drawn where the expression is read.
    /// Distinct from `Template`: the node is the element or fragment itself, not a render function.
    NodeValue {
        node: Box<Node>,
    },
    /// A bounded object literal with statically visible keys.
    Object {
        properties: BTreeMap<String, Expr>,
    },
    /// A bounded keyed lookup. Both object and key are model expressions; a missing key or
    /// unknown input stays unresolved rather than falling back to another entry.
    Index {
        object: Box<Expr>,
        key: Box<Expr>,
    },
    /// Read from a nullable receiver. Known nullish receivers short-circuit without reading the key.
    OptionalIndex {
        object: Box<Expr>,
        key: Box<Expr>,
    },
    /// Select a value using only the active arm, as in a JSX prop expression.
    Conditional {
        condition: Box<Expr>,
        consequent: Box<Expr>,
        alternate: Box<Expr>,
    },
    /// A deterministic unary operation over a modeled value.
    Unary {
        operator: String,
        value: Box<Expr>,
    },
    /// A deterministic binary operation over modeled values.
    Binary {
        operator: String,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    /// A versioned registry class-helper invocation recorded only when the installed
    /// package version is inside the documented rule range.
    #[serde(rename_all = "camelCase")]
    RegistryClass {
        registry_class: Box<RegistryClass>,
    },
    /// A pure project function or closure. The body is already lowered to model expressions;
    /// expansion binds positional arguments in the captured lexical scope and never executes source code.
    Function {
        parameters: Vec<BindingPattern>,
        body: Box<Expr>,
    },
    /// A bounded call of a pure project function value with positional arguments.
    Call {
        callee: Box<Expr>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        arguments: Vec<Expr>,
    },
    /// A bounded function body with lexical locals, loops and mutation confined to values
    /// created inside that evaluation. Evaluation is deterministic and step-bounded.
    Program {
        statements: Vec<ProgramStatement>,
    },
    /// A documented pure built-in operation. `name` is a closed adapter-written operation id,
    /// never arbitrary source text.
    Builtin {
        name: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        arguments: Vec<Expr>,
    },
    /// The source keyword `undefined`. This is a known undefined value.
    /// An opaque expression whose text is the same word stays unresolved.
    Undefined,
    /// Code the model does not evaluate. `reads` lists the slot and item reads in it.
    Opaque {
        text: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        reads: Vec<Expr>,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum Node {
    Fragment(Fragment),
    Element(Element),
    /// A one-child ordered wrapper. Nesting layers reproduces modifier order exactly.
    Layer(Layer),
    Instance(Instance),
    Text(Text),
    Branch(Branch),
    List(List),
    Outlet(Outlet),
    /// A function passed as renderable UI input. The node is a value template; it is
    /// drawn only through an `invoke` node, never executed as code.
    RenderFunction(RenderFunction),
    /// A bounded render-prop invocation: one callee expression and positional arguments.
    Invoke(Invoke),
    /// A bounded `React.createElement` call with statically visible props and children.
    CreateElement(CreateElement),
    Placeholder(Placeholder),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProvidedValue {
    pub context: String,
    pub value: Expr,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Fragment {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provides: Option<ProvidedValue>,
    pub id: String,
    pub children: Vec<Node>,
    pub location: Location,
}

/// Expansion-time tri-state evidence for one class token. `maybe` means the token is
/// present in some but not every finite interpretation of the source expression.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ElementClassPresence {
    Present,
    Maybe,
}

/// The component instance and prop that supplied a class token while expansion inlined
/// the caller chain. The location is the instance's source location.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CallerClassSource {
    pub instance: String,
    pub prop: String,
    pub location: Location,
}

/// One class token in expansion-time element class evidence.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ElementClassFact {
    pub name: String,
    pub presence: ElementClassPresence,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sources: Vec<CallerClassSource>,
}

/// Tri-state evidence for an element's class set. Static extraction uses it when client
/// scripts make the parsed class attribute only pre-script evidence; expansion also uses it
/// for open runtime class expressions. When `closed` is false an opaque runtime string can
/// add classes outside this list, so absence of a token is not a proof. When it is true,
/// tokens not listed are absent; `maybe` tokens are the only uncertain ones.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ElementClassEvidence {
    pub closed: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub classes: Vec<ElementClassFact>,
}

/// A literal CSS string at an originating element. The string is paint and
/// layout evidence, never a DOM child, a text edit target or a translated label.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GeneratedString {
    pub text: String,
    pub location: Location,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GeneratedText {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<GeneratedString>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<GeneratedString>,
}

/// Boxes an element generates around its own content without a DOM node behind them
/// (CSS Pseudo-Elements 4 §4.1). Each side is an ordinary element node carrying its own
/// resolved style and generated content, so every reader treats it like any other box.
/// They stay outside `children`: they change no sibling path, `:empty` match, source
/// text or edit target. [`Node::attach_generated_boxes`] yields the tree a renderer draws.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GeneratedBoxes {
    /// Box before the element's first child.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<Node>,
    /// Box after the element's last child.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<Node>,
    /// `::first-letter` (CSS Pseudo-Elements 4 §2.3): an element with the box's own style
    /// and no children. [`Node::attach_generated_boxes`] wraps the first letter of the
    /// element's first formatted line in it, or drops it when there is no letter.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_letter: Option<Node>,
    /// `::first-line` (CSS Pseudo-Elements 4 §2.2): an element with the style of the
    /// element's first formatted line and no children. Readers apply it to that line;
    /// attached, it is the element's last child and generates no box.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_line: Option<Node>,
}

/// Tag of the element node in [`GeneratedBoxes::before`]. No source element can use it.
pub const GENERATED_BEFORE_TAG: &str = "dui:before";

/// Tag of the element node in [`GeneratedBoxes::after`].
pub const GENERATED_AFTER_TAG: &str = "dui:after";

/// Tag of the element node in [`GeneratedBoxes::first_letter`].
pub const GENERATED_FIRST_LETTER_TAG: &str = "dui:first-letter";

/// Tag of the element node in [`GeneratedBoxes::first_line`].
pub const GENERATED_FIRST_LINE_TAG: &str = "dui:first-line";

/// Tag of the element nodes after the content of a box with `repeatedCopies` that hold the
/// content of the second copy, the third and so on, where a moment gives the copies different
/// content. Without them every copy looks like the content.
pub const GENERATED_COPY_TAG: &str = "dui:copy";

/// Identity of an external component boundary omitted from a proven box-free document
/// projection. The element is evidence about the source boundary, not a layout child.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OmittedComponentAncestor {
    pub id: String,
    pub tag: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub module: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package: Option<String>,
    pub location: Location,
}

/// A platform element or a component the model does not describe.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Element {
    /// Records applied in source order before the trailing named props and children.
    /// Spread records use the same merge semantics as component-instance `propSources`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub prop_sources: Vec<Expr>,
    pub id: String,
    pub tag: String,
    /// Platform-neutral element kind. `tag` remains the source spelling.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<ElementRole>,
    /// Provenance for `role` when assigned from compiler or syntax import facts and a rule pack.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role_provenance: Option<Box<ElementRoleProvenance>>,
    /// Package that exports the tag, for components from libraries.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub module: Option<String>,
    /// Installed `package@version` evidence that supplied static data for an intrinsic element.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub props: BTreeMap<String, Expr>,
    /// Expansion-only tri-state class evidence and caller-class provenance. Source
    /// extraction leaves this absent; `dui expand` writes it only when it adds evidence
    /// beyond the literal class attribute.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub class_evidence: Option<ElementClassEvidence>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub style: Vec<StyleDeclaration>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unresolved_style: Vec<UnresolvedStyle>,
    /// Winning CSS declarations for properties outside the neutral StyleProperty vocabulary.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unmodeled_style: Vec<UnmodeledStyle>,
    /// Expansion-only literal text from compiled ::before and ::after rules.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub generated_text: Option<Box<GeneratedText>>,
    /// Expansion-only boxes generated before and after the element's own content.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub generated_boxes: Option<Box<GeneratedBoxes>>,
    /// Expansion-only marker box evidence for a list item (CSS Lists 3). Absent in
    /// models written before marker modeling and on elements that are not list items.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub marker: Option<Box<ListMarker>>,
    /// External component boundaries between this element and its proven document parent
    /// that expansion omitted because occurrence-specific document-ancestry evidence proved
    /// they produce no element in that initial document. Source extraction never writes it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub omitted_component_ancestors: Vec<OmittedComponentAncestor>,
    /// What the app draws on the element itself with drawing commands, such as a canvas.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drawing: Option<Box<Drawing>>,
    /// The platform control this element stands for. `crate::controls` draws it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub control: Option<Box<Control>>,
    /// The picture from an icon set this element stands for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub symbol: Option<Box<Symbol>>,
    /// Particles over the background of this element and under its content.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub particles: Option<Box<Particles>>,
    /// The document inside a frame (HTML `iframe`), as a model of its own: it inherits
    /// nothing from the page and its viewport is the content box of this element.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub embedded_document: Option<Box<SourceModel>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<Node>,
    /// Shadow-root evidence attached to this element at the documented observation time.
    /// `children` remains the host's light-tree child list. It is not the flattened tree:
    /// a reader that supports this additive feature must use the root's slot assignment
    /// and scoped-tree evidence instead of treating light children as rendered content.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shadow_root: Option<Box<ShadowRoot>>,
    pub location: Location,
}

/// Versioned shadow-root evidence attached to a host element.
///
/// `children` is the shadow root's own child list when fully represented. It is not part
/// of the host element's light-tree `children`. `slots` records direct assignment in
/// shadow-tree order; fallback content remains the slot element's ordinary children.
/// `styleSheets` is ordered as the root's final CSS style sheets: tree-order style/link
/// sheets first, then adopted sheets in array order (CSSOM 1 §6.2). No sheet in this list
/// applies outside its root without implementing the shadow cascade contract.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ShadowRoot {
    pub version: u32,
    pub mode: ShadowRootMode,
    pub slot_assignment: ShadowSlotAssignment,
    pub projection: ShadowRootProjection,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub omitted_cause: Option<ShadowRootOmission>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub children: Option<Vec<Node>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slots: Option<Vec<ShadowSlot>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style_sheets: Option<Vec<ShadowStyleSheet>>,
}

impl ShadowRoot {
    /// Whether the tree is drawn in the place of the light children: a complete open tree without a
    /// slot and without a sheet of its own, with nothing in it but text and plain `span` elements.
    /// The user-agent sheet has no rule for a `span`, so nothing is missing without a cascade in
    /// the tree. An empty tree draws nothing, and nothing is missing either.
    pub fn is_drawn(&self) -> bool {
        self.projection == ShadowRootProjection::Represented
            && self.slots.as_ref().is_some_and(Vec::is_empty)
            && self.style_sheets.as_ref().is_some_and(Vec::is_empty)
            && self
                .children
                .as_ref()
                .is_some_and(|children| children.iter().all(is_plain_text))
    }
}

/// Text, or a `span` that shows only what is in it.
fn is_plain_text(node: &Node) -> bool {
    match node {
        Node::Text(_) => true,
        Node::Element(element) => {
            element.tag == "span"
                && element.shadow_root.is_none()
                && element.style.is_empty()
                && element.unresolved_style.is_empty()
                && element.props.keys().all(|name| changes_no_look(name))
                && element.children.iter().all(is_plain_text)
        }
        Node::Fragment(_)
        | Node::Layer(_)
        | Node::Instance(_)
        | Node::List(_)
        | Node::Branch(_)
        | Node::Outlet(_)
        | Node::RenderFunction(_)
        | Node::Invoke(_)
        | Node::CreateElement(_)
        | Node::Placeholder(_) => false,
    }
}

/// Whether an attribute says nothing about the look of an element in a tree without sheets. A
/// `part` has a look only from a `::part()` rule of the page, which stands in `unresolved_style`.
fn changes_no_look(name: &str) -> bool {
    // The model has the classes under both names.
    let is_named = matches!(
        name,
        "part" | "class" | "className" | "id" | "role" | "title"
    );
    is_named
        || name.starts_with("aria-")
        || (name.starts_with("data-") && name != "data-dui-execution-inline-style")
}

impl Element {
    /// The conservative visual child view available to consumers that do not implement
    /// the WHATWG flat tree. Only the exact `default-slot` proof preserves light children
    /// through a shadow host. An explicitly empty represented tree and the narrow
    /// empty-live-region proof render no light children, while every other shadow host is
    /// an unresolved unknown whose light children must not supply layout or rendering
    /// evidence. This is not a general flat-tree traversal.
    ///
    /// The content of `progress`, `meter`, `canvas`, `video`, `audio` and `iframe` is a
    /// fallback for user agents that do not know them and is never shown (HTML §4.8.5,
    /// §4.8.8, §4.8.9, §4.10.13, §4.10.14, §4.12.5). The content of a `textarea` and a
    /// `select` is shown by the control, not as boxes of the page.
    pub fn visual_children(&self) -> &[Node] {
        if self.light_children_are_rendered() && !shows_no_children(&self.tag) {
            &self.children
        } else {
            &[]
        }
    }

    /// Whether the exact default-slot proof makes the light children the
    /// rendered flat-tree children in unchanged order.
    pub fn light_children_are_rendered(&self) -> bool {
        self.shadow_root
            .as_ref()
            .is_none_or(|root| root.projection == ShadowRootProjection::DefaultSlot)
    }

    /// Whether the shadow evidence shows all that the host paints without its light children: a
    /// tree that is drawn ([`ShadowRoot::is_drawn`]), an empty one included, or the narrow
    /// visually empty live-region proof.
    pub fn shadow_tree_is_shown(&self) -> bool {
        self.shadow_root.as_ref().is_some_and(|root| {
            root.projection == ShadowRootProjection::EmptyLiveRegion || root.is_drawn()
        })
    }

    /// Whether a shadow root exists but its rendered content is not proven by
    /// the narrow consumer contract. Such a host is never a visually empty
    /// leaf.
    pub fn shadow_tree_is_unresolved(&self) -> bool {
        self.shadow_root.is_some()
            && !self.light_children_are_rendered()
            && !self.shadow_tree_is_shown()
    }
}

/// Whether the children of an HTML element with this tag are never boxes of the page.
pub fn shows_no_children(tag: &str) -> bool {
    matches!(
        tag,
        "progress" | "meter" | "canvas" | "video" | "audio" | "iframe" | "textarea" | "select"
    )
}

/// A box that wraps exactly one child. Outer layers apply before inner layers so
/// ordered modifiers such as padding-then-background and background-then-padding stay distinct.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Layer {
    pub id: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub style: Vec<StyleDeclaration>,
    /// The source modifier or style operation this layer preserves.
    pub from: StyleSource,
    pub children: Vec<Node>,
    pub location: Location,
}

/// A use of a component in the model. Prop names match the target's `prop` slots.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Instance {
    /// Records applied in source order before the trailing named props and JSX body.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub prop_sources: Vec<Expr>,
    pub id: String,
    pub component: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub props: BTreeMap<String, Expr>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<Node>,
    pub location: Location,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Text {
    pub id: String,
    pub parts: Vec<Expr>,
    pub location: Location,
}

/// UI that depends on a value: `if`, `&&`, ternaries, `switch`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Branch {
    pub id: String,
    pub on: Expr,
    pub arms: Vec<Arm>,
    pub location: Location,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Arm {
    pub when: Match,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<Node>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Match {
    Equals(Value),
    Truthy(bool),
    Otherwise,
}

/// UI repeated for each item of a collection. Children are the per-item template.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct List {
    pub id: String,
    pub source: Expr,
    /// Name the source gives the item, for display.
    pub item: String,
    pub item_type: TypeRef,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<Expr>,
    pub children: Vec<Node>,
    pub location: Location,
}

/// Renders UI content held by a `node`-typed slot.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Outlet {
    pub id: String,
    pub slot: String,
    pub location: Location,
}

/// One statement in a bounded local function body. Mutation statements are explicit so
/// evaluation can reject writes to values not created by the current function-body evaluation.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum ProgramStatement {
    Declare {
        pattern: BindingPattern,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        value: Option<Expr>,
        mutable: bool,
    },
    Assign {
        name: String,
        value: Expr,
    },
    Evaluate {
        expression: Expr,
    },
    If {
        condition: Expr,
        consequent: Vec<ProgramStatement>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        alternate: Vec<ProgramStatement>,
    },
    ForOf {
        pattern: BindingPattern,
        source: Expr,
        body: Vec<ProgramStatement>,
    },
    /// A bounded classic `for` loop. `init` and `update` use the same statement forms as
    /// the enclosing program; evaluation rejects control-flow statements in either part.
    For {
        init: Vec<ProgramStatement>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        condition: Option<Expr>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        update: Vec<ProgramStatement>,
        body: Vec<ProgramStatement>,
    },
    Continue,
    Break,
    Return {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        value: Option<Expr>,
    },
    Push {
        target: Expr,
        values: Vec<Expr>,
    },
    SetAdd {
        target: Expr,
        value: Expr,
    },
    MapSet {
        target: Expr,
        key: Expr,
        value: Expr,
    },
}

/// A positional render-function parameter. Object patterns are bounded to one level of
/// `key: localName` destructuring; anything else stays a placeholder in the adapter.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum BindingPattern {
    Identifier {
        name: String,
    },
    Object {
        properties: BTreeMap<String, String>,
        /// Remaining own properties not named in `properties`, bound as a new object.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        rest: Option<String>,
        /// Closed literal default initializers keyed by the public property name. They are
        /// used only when the property is absent or `undefined`.
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        defaults: BTreeMap<String, Value>,
        /// Properties whose default initializer is outside the closed literal subset. When
        /// such a property is absent or `undefined`, its binding stays unknown.
        #[serde(
            rename = "unsupportedDefaults",
            alias = "unsupported_defaults",
            default,
            skip_serializing_if = "BTreeSet::is_empty"
        )]
        unsupported_defaults: BTreeSet<String>,
    },
    /// One-level array destructuring. Missing elements bind `undefined`; `rest` receives
    /// the remaining elements as a new array.
    Array {
        items: Vec<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        rest: Option<String>,
    },
    /// A parameter or local destructuring default. `default` is present only for a closed
    /// literal initializer; `null` means the initializer is outside the bounded proof subset,
    /// so an absent input keeps the binding unknown rather than receiving a guessed value.
    Default {
        pattern: Box<BindingPattern>,
        default: Option<Value>,
    },
    /// A final function rest parameter. Expansion collects all remaining positional arguments
    /// into a new array; it never guesses a value for an omitted earlier argument.
    Rest {
        name: String,
    },
}

/// A render-function value template. `children` is the function body's UI template.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RenderFunction {
    pub id: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parameters: Vec<BindingPattern>,
    pub children: Vec<Node>,
    pub location: Location,
}

/// A render-prop invocation. Arguments are positional and evaluated only as model
/// expressions; no application code runs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Invoke {
    pub id: String,
    pub callee: Expr,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub arguments: Vec<Expr>,
    pub location: Location,
}

/// A bounded `React.createElement` call. `tag` may be a literal intrinsic name or a
/// model expression; the renderer resolves only modeled values and otherwise uses a placeholder.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreateElement {
    pub id: String,
    pub tag: Expr,
    /// The tag expression is a supplied React element and `props` are delegated onto it
    /// by a documented render-delegation rule rather than by `React.createElement`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub render_delegate: bool,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub props: BTreeMap<String, Expr>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<Node>,
    pub location: Location,
}

/// Source the adapter could not map. Drawn as a labeled placeholder.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Placeholder {
    pub id: String,
    pub reason: String,
    /// Short renderer-facing label for the unresolved input or expression head.
    /// The full reason remains the diagnostic text and is never re-parsed for display.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject: Option<String>,
    pub location: Location,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StyleDeclaration {
    pub property: StyleProperty,
    pub value: StyleValue,
    /// CSS importance when this fact comes from an element-attached declaration list.
    /// Absent means the source is not such a list or importance was not proven.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub important: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<Condition>,
    /// Expansion-only evidence for a value evaluated exactly from the expansion
    /// environment. Source extraction leaves this absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provenance: Option<StyleDeclarationProvenance>,
    /// Candidate built-CSS rules for a definition-local cascade proof that stayed incomplete.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cascade: Option<BuiltCssCascadeReference>,
    /// Font-size specified/computed provenance recorded by expansion. Source
    /// extraction leaves this absent because it depends on the expansion environment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_size_evidence: Option<FontSizeEvidence>,
    pub from: StyleSource,
}

/// When a declaration applies. All present fields must hold.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Condition {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_width: Option<Length>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_width: Option<Length>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interaction: Option<Interaction>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color_scheme: Option<ColorScheme>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expr: Option<Expr>,
    /// When present, `expr` must resolve to exactly this JSON value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub equals: Option<Value>,
    /// The declaration styles this highlighted part of the element's text, never the element.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub highlight: Option<Highlight>,
}
