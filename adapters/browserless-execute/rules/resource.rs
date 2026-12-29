//! The document owns one Wasm instance. Transfer parsed URL fields and
//! opaque identities only. No host calls are made while Rust borrows a field.
#[path = "../network/observations.rs"]
mod observations;
#[path = "../network/resources/mod.rs"]
mod resources;
#[path = "../network/routing.rs"]
mod routing;
use super::{network, utf16};
use observations::{Abort, DeferredAborts, Outcome, Replay, ServedInputs};
use resources::{address, declared, headers};
use routing::{Declared, Inline, Recording, RemoteAnswer, Route};
use std::{cell::RefCell, fmt::Write};

thread_local! {
    static RESULT:RefCell<Vec<u16>>=const { RefCell::new(Vec::new()) };
    static INPUTS:RefCell<ServedInputs>=RefCell::default();
    static REPLAY:RefCell<Replay>=RefCell::default();
    static ABORTS:RefCell<DeferredAborts<u32>>=RefCell::default();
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
    input(|s| address::relative_path(s).map_or(-1, |p| result(&p) as i32))
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_resource_recording(blob: bool) -> i32 {
    input(|href| {
        declared::recording(
            Some(declared::Parsed {
                href,
                protocol: if blob { "blob:" } else { "" },
                pathname: "",
                search: "",
                same_origin: false,
            }),
            |key| Some(result(key) as i32),
        )
        .unwrap_or(-1)
    })
}

// Return keys in precedence order. Raw input is a separate handle so that
// invalid URLs and isolated UTF-16 surrogates never have to round-trip.
#[unsafe(no_mangle)]
pub extern "C" fn dui_resource_keys(blob: bool, same_origin: bool) -> i32 {
    if blob {
        return -1;
    }
    input(|s| {
        let mut parts = s.split('\0');
        let url = declared::Parsed {
            protocol: "",
            href: parts.next().unwrap_or_default(),
            pathname: parts.next().unwrap_or_default(),
            search: parts.next().unwrap_or_default(),
            same_origin,
        };
        let mut keys = Vec::new();
        declared::select("", Some(url), |key| {
            keys.push(key.to_owned());
            None::<()>
        });
        result(&keys.join("\0")) as i32
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_resource_headers() -> usize {
    input(|s| result(&headers::request_headers(s)[0].1))
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_resource_sheet_owner() -> bool {
    input(headers::stylesheet_owner)
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_resource_sheet(known: bool, css: bool) -> usize {
    input(|s| {
        let mut fields = s.splitn(4, '\0');
        let mode = fields.next();
        let mime = fields.next().filter(|_| known);
        let file = fields.next().unwrap_or_default();
        let href = fields.next().unwrap_or_default();
        let info = headers::sheet(
            href,
            file,
            mime,
            css,
            || mode,
            |a, b, c, d| network::dui_stylesheet_known(a, b, c, d),
        )
        .expect("stylesheet decision");
        result(&format!(
            "{}\0{}",
            info.outcome,
            info.reason.unwrap_or_default()
        ))
    })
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
#[unsafe(no_mangle)]
pub extern "C" fn dui_resource_abort(id: u32, defer: bool) -> u32 {
    input(|s| {
        let mut parts = s.splitn(3, '\0');
        ABORTS.with_borrow_mut(|a| {
            match a.abort(
                defer,
                id,
                parts.next().unwrap_or_default(),
                parts.next(),
                parts.next().unwrap_or_default(),
            ) {
                Abort::Reject(id) => id,
                Abort::KeepLatest { forget } => forget.unwrap_or(0),
            }
        })
    })
}

fn route(action: Route) -> usize {
    result(match action {
        Route::Inline => "inline",
        Route::Declared => "declared",
        Route::ScheduleDeclared => "schedule",
        Route::Update => "update",
        Route::LocalFile => "local",
        Route::RejectBlob => "blob",
        Route::Fail(reason) | Route::Wait(reason) => reason,
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_resource_scheme() -> usize {
    input(|s| route(routing::scheme(s)))
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_resource_fetch(
    written: bool,
    failed: bool,
    held: bool,
    unknown: bool,
) -> usize {
    route(routing::after_declaration(if written {
        Declared::Written
    } else if failed {
        Declared::Failure("failed")
    } else if held {
        Declared::Held
    } else if unknown {
        Declared::Unknown
    } else {
        Declared::Missing
    }))
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_resource_inline(
    budget: u32,
    failed: bool,
    unknown: bool,
    written: bool,
) -> usize {
    route(routing::inline_source(budget, || {
        if failed {
            Inline::Failed
        } else if unknown {
            Inline::Unknown
        } else if written {
            Inline::Written
        } else {
            Inline::Missing
        }
    }))
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_resource_decoded(valid: bool) -> usize {
    route(routing::decoded_inline(valid))
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_resource_remote(fail: bool) -> usize {
    input(|outcome| {
        let recording = match outcome {
            "" => Recording::Missing,
            "accepted" => Recording::Accepted,
            "opaque" => Recording::Opaque,
            "refused" => Recording::Refused("refused"),
            _ => Recording::Unavailable("unavailable"),
        };
        result(match routing::remote(recording, None, fail) {
            RemoteAnswer::Respond { opaque: true, .. } => "opaque",
            RemoteAnswer::Respond { opaque: false, .. } => "accepted",
            RemoteAnswer::Refuse { .. } => "refused",
            RemoteAnswer::FailState(_) => "state",
            RemoteAnswer::Pending(reason) => reason,
        })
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
