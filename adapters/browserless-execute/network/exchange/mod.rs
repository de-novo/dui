//! HTTP decisions over observations from the page realm. No IO, timers,
//! application handles or request payloads are retained between calls.
pub mod body;
pub mod response;
pub mod update;
