//! Browserless `wasm32-unknown-unknown` probe of one Servo selector match.
//!
//! The live tree is the #404 one-element case with a parent and a previous
//! sibling, so a child combinator and an adjacent-sibling combinator both walk
//! real nodes. Feature `invoke-match` is the only difference between the two
//! release binaries: it calls `selectors::matching::matches_selector_list`.

use std::fmt;

use cssparser::{Parser as CssParser, ToCss};
use precomputed_hash::PrecomputedHash;
use selectors::attr::{AttrSelectorOperation, CaseSensitivity, NamespaceConstraint};
use selectors::bloom::BloomFilter;
use selectors::matching::{
    MatchingContext, MatchingForInvalidation, MatchingMode, NeedsSelectorFlags, QuirksMode,
    SelectorCaches, matches_selector_list,
};
use selectors::parser::{
    NonTSPseudoClass, ParseRelative, PseudoElement, SelectorImpl, SelectorList,
    SelectorParseErrorKind,
};
use selectors::{Element, OpaqueElement, Parser as SelectorParser};

const SENTINEL: i32 = 0x4E4D;
const PARSE_FAIL: i32 = -1;
const PROBE_OK: i32 = 1;
const PROBE_MISMATCH: i32 = 2;
const SUBJECT: u16 = 2;

const POSITIVE_ID: &str = "#home";
const POSITIVE_CHILD: &str = "section > div.card";
const NEGATIVE_SIBLING: &str = ".missing + .card";

#[derive(Clone, Debug, Default, Eq, PartialEq)]
struct Atom(String);

impl AsRef<str> for Atom {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl ToCss for Atom {
    fn to_css<W>(&self, dest: &mut W) -> fmt::Result
    where
        W: fmt::Write,
    {
        dest.write_str(&self.0)
    }
}

impl From<&str> for Atom {
    fn from(text: &str) -> Self {
        Self(text.to_owned())
    }
}

impl PrecomputedHash for Atom {
    fn precomputed_hash(&self) -> u32 {
        let mut hash = 0x811c_9dc5u32;
        for byte in self.0.as_bytes() {
            hash ^= u32::from(*byte);
            hash = hash.wrapping_mul(0x0100_0193);
        }
        hash
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct NoPseudo;

impl ToCss for NoPseudo {
    fn to_css<W>(&self, dest: &mut W) -> fmt::Result
    where
        W: fmt::Write,
    {
        dest.write_str(":experimental")
    }
}

impl NonTSPseudoClass for NoPseudo {
    fn is_active_or_hover(&self) -> bool {
        false
    }

    fn is_user_action_state(&self) -> bool {
        false
    }
}

impl PseudoElement for NoPseudo {}

#[derive(Clone, Debug, Eq, PartialEq)]
struct ProbeImpl;

impl SelectorImpl for ProbeImpl {
    type ExtraMatchingData<'a> = ();
    type AttrValue = Atom;
    type Identifier = Atom;
    type LocalName = Atom;
    type NamespaceUrl = Atom;
    type NamespacePrefix = Atom;
    type BorrowedNamespaceUrl = Atom;
    type BorrowedLocalName = Atom;
    type NonTSPseudoClass = NoPseudo;
    type PseudoElement = NoPseudo;
}

struct ProbeParser;

impl<'i> SelectorParser<'i> for ProbeParser {
    type Impl = ProbeImpl;
    type Error = SelectorParseErrorKind;
}

struct Node {
    local_name: Atom,
    id: Option<Atom>,
    classes: Vec<Atom>,
    class_attr: String,
    parent: Option<u16>,
    prev: Option<u16>,
    next: Option<u16>,
    first_child: Option<u16>,
    is_root: bool,
}

fn atom(text: &str) -> Atom {
    Atom::from(text)
}

fn build_tree() -> Box<[Node]> {
    let section = Node {
        local_name: atom("section"),
        id: None,
        classes: Vec::new(),
        class_attr: String::new(),
        parent: None,
        prev: None,
        next: None,
        first_child: Some(1),
        is_root: true,
    };
    let paragraph = Node {
        local_name: atom("p"),
        id: None,
        classes: vec![atom("other")],
        class_attr: "other".to_owned(),
        parent: Some(0),
        prev: None,
        next: Some(SUBJECT),
        first_child: None,
        is_root: false,
    };
    let div = Node {
        local_name: atom("div"),
        id: Some(atom("home")),
        classes: vec![atom("card")],
        class_attr: "card".to_owned(),
        parent: Some(0),
        prev: Some(1),
        next: None,
        first_child: None,
        is_root: false,
    };
    vec![section, paragraph, div].into_boxed_slice()
}

fn fixture() -> &'static [Node] {
    // One leak per call keeps the nodes alive for the matcher without a lock.
    // wasm32-unknown-unknown has no thread parker, and this probe calls the
    // exports a handful of times.
    Box::leak(build_tree())
}

#[derive(Clone, Copy, Debug)]
struct El {
    nodes: *const Node,
    index: u16,
}

impl El {
    fn node(self) -> &'static Node {
        // `nodes` points at the slice leaked for this call. Indexes come from
        // that slice's own parent and sibling fields.
        unsafe { &*self.nodes.add(usize::from(self.index)) }
    }

    fn at(self, index: u16) -> Self {
        Self {
            nodes: self.nodes,
            index,
        }
    }
}

#[cfg_attr(not(feature = "invoke-match"), allow(dead_code))]
impl Element for El {
    type Impl = ProbeImpl;

    fn opaque(&self) -> OpaqueElement {
        OpaqueElement::new(self.node())
    }

    fn parent_element(&self) -> Option<Self> {
        self.node().parent.map(|index| self.at(index))
    }

    fn parent_node_is_shadow_root(&self) -> bool {
        false
    }

    fn containing_shadow_host(&self) -> Option<Self> {
        None
    }

    fn is_pseudo_element(&self) -> bool {
        false
    }

    fn prev_sibling_element(&self) -> Option<Self> {
        self.node().prev.map(|index| self.at(index))
    }

    fn next_sibling_element(&self) -> Option<Self> {
        self.node().next.map(|index| self.at(index))
    }

    fn first_element_child(&self) -> Option<Self> {
        self.node().first_child.map(|index| self.at(index))
    }

    fn is_html_element_in_html_document(&self) -> bool {
        true
    }

    fn has_local_name(&self, local_name: &Atom) -> bool {
        self.node().local_name.0 == local_name.0
    }

    fn has_namespace(&self, ns: &Atom) -> bool {
        ns.0.is_empty()
    }

    fn is_same_type(&self, other: &Self) -> bool {
        self.node().local_name == other.node().local_name
    }

    fn attr_matches(
        &self,
        ns: &NamespaceConstraint<&Atom>,
        local_name: &Atom,
        operation: &AttrSelectorOperation<&Atom>,
    ) -> bool {
        match ns {
            NamespaceConstraint::Any => {}
            NamespaceConstraint::Specific(url) if url.0.is_empty() => {}
            NamespaceConstraint::Specific(_) => return false,
        }
        let value = if local_name.0 == "id" {
            self.node().id.as_ref().map(|id| id.0.as_str())
        } else if local_name.0 == "class" {
            Some(self.node().class_attr.as_str())
        } else {
            None
        };
        value.is_some_and(|value| operation.eval_str(value))
    }

    fn match_non_ts_pseudo_class(
        &self,
        _pc: &NoPseudo,
        _context: &mut MatchingContext<ProbeImpl>,
    ) -> bool {
        false
    }

    fn match_pseudo_element(
        &self,
        _pe: &NoPseudo,
        _context: &mut MatchingContext<ProbeImpl>,
    ) -> bool {
        false
    }

    fn apply_selector_flags(&self, _flags: selectors::matching::ElementSelectorFlags) {}

    fn is_link(&self) -> bool {
        false
    }

    fn is_html_slot_element(&self) -> bool {
        false
    }

    fn has_id(&self, id: &Atom, case_sensitivity: CaseSensitivity) -> bool {
        self.node()
            .id
            .as_ref()
            .is_some_and(|own| case_sensitivity.eq(own.0.as_bytes(), id.0.as_bytes()))
    }

    fn has_class(&self, name: &Atom, case_sensitivity: CaseSensitivity) -> bool {
        self.node()
            .classes
            .iter()
            .any(|class| case_sensitivity.eq(class.0.as_bytes(), name.0.as_bytes()))
    }

    fn has_custom_state(&self, _name: &Atom) -> bool {
        false
    }

    fn imported_part(&self, _name: &Atom) -> Option<Atom> {
        None
    }

    fn is_part(&self, _name: &Atom) -> bool {
        false
    }

    fn is_empty(&self) -> bool {
        self.node().first_child.is_none()
    }

    fn is_root(&self) -> bool {
        self.node().is_root
    }

    fn add_element_unique_hashes(&self, filter: &mut BloomFilter) -> bool {
        let node = self.node();
        filter.insert_hash(node.local_name.precomputed_hash());
        if let Some(id) = &node.id {
            filter.insert_hash(id.precomputed_hash());
        }
        for class in &node.classes {
            filter.insert_hash(class.precomputed_hash());
        }
        true
    }
}

fn parse(selector: &str) -> Result<SelectorList<ProbeImpl>, ()> {
    let mut parser = CssParser::new(selector);
    SelectorList::parse(&ProbeParser, &mut parser, ParseRelative::No).map_err(|_| ())
}

#[cfg_attr(not(feature = "invoke-match"), allow(dead_code))]
#[inline(never)]
fn match_subject(list: &SelectorList<ProbeImpl>) -> bool {
    let nodes = fixture();
    // Hide the handle and the selector list from const-folding so release LTO
    // keeps the monomorphized matcher that this export's result depends on.
    let element = std::hint::black_box(El {
        nodes: nodes.as_ptr(),
        index: SUBJECT,
    });
    let list = std::hint::black_box(list);
    let mut caches = SelectorCaches::default();
    let mut context = MatchingContext::new(
        MatchingMode::Normal,
        None,
        &mut caches,
        QuirksMode::NoQuirks,
        NeedsSelectorFlags::No,
        MatchingForInvalidation::No,
    );
    std::hint::black_box(matches_selector_list(list, element, &mut context))
}

fn prepare(selector: &str) -> i32 {
    let nodes = std::hint::black_box(fixture());
    let Ok(list) = parse(selector) else {
        return PARSE_FAIL;
    };
    std::hint::black_box(list.slice().len());
    std::hint::black_box(nodes.len());
    #[cfg(feature = "invoke-match")]
    {
        i32::from(match_subject(&list))
    }
    #[cfg(not(feature = "invoke-match"))]
    {
        let _ = list;
        SENTINEL
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn matcher_invoked() -> i32 {
    i32::from(cfg!(feature = "invoke-match"))
}

#[unsafe(no_mangle)]
pub extern "C" fn tree_len() -> i32 {
    fixture().len() as i32
}

#[unsafe(no_mangle)]
pub extern "C" fn subject_index() -> i32 {
    i32::from(SUBJECT)
}

#[unsafe(no_mangle)]
pub extern "C" fn id_match() -> i32 {
    prepare(POSITIVE_ID)
}

#[unsafe(no_mangle)]
pub extern "C" fn child_match() -> i32 {
    prepare(POSITIVE_CHILD)
}

#[unsafe(no_mangle)]
pub extern "C" fn sibling_match() -> i32 {
    prepare(NEGATIVE_SIBLING)
}

#[unsafe(no_mangle)]
pub extern "C" fn probe() -> i32 {
    #[cfg(feature = "invoke-match")]
    {
        let id = id_match();
        let child = child_match();
        let sibling = sibling_match();
        if id == 1 && child == 1 && sibling == 0 {
            PROBE_OK
        } else {
            PROBE_MISMATCH
        }
    }
    #[cfg(not(feature = "invoke-match"))]
    {
        let _ = (
            prepare(POSITIVE_ID),
            prepare(POSITIVE_CHILD),
            prepare(NEGATIVE_SIBLING),
        );
        SENTINEL
    }
}
