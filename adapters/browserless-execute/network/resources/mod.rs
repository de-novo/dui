//! Resource decisions over host-parsed WHATWG URL fields. The host retains
//! URL objects, filesystem access, HTTP handles and live document state.
pub mod address;
pub mod declared;
pub mod headers;
