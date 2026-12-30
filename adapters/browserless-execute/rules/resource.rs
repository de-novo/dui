//! The document owns one Wasm instance. Transfer parsed URL fields and
//! opaque identities only. No host calls are made while Rust borrows a field.
#[path = "../network/observations.rs"]
mod observations;
#[path = "../network/resources/mod.rs"]
mod resources;
#[path = "../network/routing.rs"]
mod routing;
use super::utf16;
use observations::{Outcome, Replay, ServedInputs};
use resources::{address, headers, path};
use routing::Route;
use std::{cell::RefCell, fmt::Write};

thread_local! {
    static RESULT:RefCell<Vec<u16>>=const { RefCell::new(Vec::new()) };
    static INPUTS:RefCell<ServedInputs>=RefCell::default();
    static REPLAY:RefCell<Replay>=RefCell::default();
}

fn input<T>(f: impl FnOnce(&str) -> T) -> T {
    utf16::read(|s| f(&String::from_utf16_lossy(s)))
}
fn result(value: &str) -> usize {
    RESULT.with_borrow_mut(|out| {
        out.clear();
        out.extend(value.encode_utf16());
        out.len()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_resource_result() -> *const u16 {
    RESULT.with_borrow(|out| out.as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_resource_address() -> bool {
    input(|s| {
        let mut fields = s.split('\0');
        address::same_address(
            fields.next().unwrap_or_default(),
            fields.next().unwrap_or_default(),
            fields.next(),
        )
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_resource_family() -> u32 {
    input(|s| address::lookup("localhost", s.parse().ok(), false).map_or(0, |a| a.family.into()))
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_resource_relative() -> i32 {
    input(|s| path::relative_path(s).map_or(-1, |p| result(&p) as i32))
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_resource_headers() -> usize {
    input(|s| result(headers::request_headers(s)[0].1))
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_resource_note() {
    input(|s| {
        let mut parts = s.splitn(3, '\0');
        let destination = parts.next().unwrap_or_default();
        let digest = parts.next().filter(|s| !s.is_empty());
        let url = parts.next().unwrap_or_default();
        INPUTS.with_borrow_mut(|list| {
            list.note(destination, url, digest);
        });
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_resource_inputs() -> usize {
    INPUTS.with_borrow(|list| {
        let mut out = String::new();
        for item in list.snapshot() {
            let _ = write!(
                out,
                "{}\0{}\0{}\0",
                item.destination,
                item.url,
                item.sha256.as_deref().unwrap_or_default()
            );
        }
        result(&out)
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_resource_observe(length: usize, status: i32) {
    input(|s| {
        let mut fields = s.splitn(3, '\0');
        let outcome = match fields.next() {
            Some("answered") => Outcome::Answered,
            Some("failed") => Outcome::Failed,
            _ => Outcome::Pending,
        };
        let kind = fields.next().unwrap_or_default();
        REPLAY.with_borrow_mut(|batch| {
            batch.observe(kind, outcome, fields.next(), length, status.try_into().ok())
        });
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_resource_advance() {
    REPLAY.with_borrow_mut(Replay::advance);
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_resource_snapshot() -> usize {
    REPLAY.with_borrow(|batch| {
        let mut out = String::from("[");
        for row in batch.snapshot() {
            if out.len() > 1 {
                out.push(',');
            }
            let outcome = match row.outcome {
                Outcome::Answered => "answered",
                Outcome::Failed => "failed",
                Outcome::Pending => "pending",
            };
            // Only the fixed source and outcome vocabulary enters JSON.
            let _ = write!(out, r#"{{"outcome":"{outcome}","source":"{}""#, row.source);
            if let Some(index) = row.ledger_index {
                let _ = write!(out, ",\"ledgerIndex\":{index}");
            }
            if let Some(status) = row.http_status {
                let _ = write!(out, ",\"httpStatus\":{status}");
            }
            out.push('}');
        }
        out.push(']');
        result(&out)
    })
}

fn route(action: Route) -> usize {
    result(match action {
        Route::LocalFile => "local",
        Route::Wait(reason) => reason,
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_resource_destination(module: bool) -> usize {
    input(|s| result(&routing::link_destination(module, s)))
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_resource_link(served: bool, allowed: bool, file: bool, cross: bool) -> usize {
    route(routing::link(served, || allowed, || file, || cross))
}
