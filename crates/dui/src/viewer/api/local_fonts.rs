//! Local faces for one numbered picture. Only the server maps slots to installed files.
mod selection;
#[cfg(test)]
mod tests;

use super::{glyph_fonts, live};
use crate::viewer::{
    http::{NO_STORE, Request, Response},
    state::SharedState,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::sync::{Arc, Mutex};

const MAX_FILES: usize = 16;
const MAX_FILE: usize = 8 * 1024 * 1024;
const MAX_BYTES: usize = 24 * 1024 * 1024;

#[derive(Default)]
struct Files {
    bytes: usize,
    data: Vec<([u8; 32], Vec<u8>)>,
    slots: Vec<Value>,
    unavailable: bool,
}

impl Files {
    fn add(&mut self, data: &[u8]) -> Option<usize> {
        if data.is_empty() || data.len() > MAX_FILE || data.starts_with(b"ttcf") {
            return None;
        }
        let hash: [u8; 32] = Sha256::digest(data).into();
        if let Some(i) = self.data.iter().position(|(key, _)| *key == hash) {
            return Some(i);
        }
        if self.data.len() >= MAX_FILES || self.bytes + data.len() > MAX_BYTES {
            return None;
        }
        self.bytes += data.len();
        self.data.push((hash, data.to_vec()));
        Some(self.data.len() - 1)
    }

    fn response(&self, slot: &str) -> Result<Response, Response> {
        if slot == "index" {
            return Ok(Response::json(
                200,
                &json!({"slots":self.slots,"files":self.data.len(),"unavailable":self.unavailable}),
            ));
        }
        let (_, bytes) = slot
            .parse::<usize>()
            .ok()
            .and_then(|i| self.data.get(i))
            .ok_or_else(|| Response::empty(404))?;
        Ok(Response::new(200, "font/ttf", NO_STORE, bytes.clone()))
    }
}

// Keep only the last picture's files. A cache hit never replaces the check that
// this server still shows the picture and that it is the same model.
struct Cached {
    digest: [u8; 32],
    files: Arc<Files>,
}

static LAST: Mutex<Option<Cached>> = Mutex::new(None);

pub(super) fn answer(request: &Request, state: &SharedState) -> Result<Response, Response> {
    serve(request, || live::picture(request, state))
}

fn serve(
    request: &Request,
    picture: impl FnOnce() -> Result<Arc<[u8]>, Response>,
) -> Result<Response, Response> {
    request.require_get()?;
    request.require_same_origin()?;
    if !request.names_loopback()
        || !request.local_addr.is_some_and(|a| a.ip().is_loopback())
        || request
            .header("sec-fetch-site")
            .is_some_and(|s| s != "same-origin")
    {
        return Err(Response::empty(403));
    }
    if request.query.len() != 2
        || request
            .given("number")
            .and_then(|n| n.parse::<u64>().ok())
            .is_none()
    {
        return Err(Response::empty(400));
    }
    let slot = request.given("slot").ok_or_else(|| Response::empty(400))?;
    let model = picture()?;
    let digest = Sha256::digest(&model).into();
    let cached = LAST
        .lock()
        .map_err(|_| Response::state_unavailable())?
        .as_ref()
        .filter(|c| c.digest == digest)
        .map(|c| c.files.clone());
    let files = match cached {
        Some(files) => files,
        None => {
            let files = Arc::new(selection::for_model(&model, glyph_fonts::installed())?);
            *LAST.lock().map_err(|_| Response::state_unavailable())? = Some(Cached {
                digest,
                files: files.clone(),
            });
            files
        }
    };
    files.response(slot)
}
