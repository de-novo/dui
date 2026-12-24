//! What is proven about the DOM attributes of one element instance.

#[derive(Clone, Default)]
pub(crate) struct DomFacts {
    pub(crate) attrs_closed: bool,
    pub(crate) style_complete: bool,
    pub(crate) host: Option<String>,
}
