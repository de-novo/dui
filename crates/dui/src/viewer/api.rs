//! Names the API that answers each request path.

mod archive;
mod audit;
pub(super) mod built;
mod comments;
mod diff;
mod glyph_fonts;
mod live;
mod local_fonts;
mod responsive;
mod source_model;

use super::{
    assets::ViewerAssets,
    http::{NO_STORE, Request, Response},
    state::SharedState,
};

pub(super) fn answer(request: &Request, state: &SharedState, assets: &ViewerAssets) -> Response {
    let answer = match request.path.as_str() {
        "/api/responsive" => responsive::answer(request, state),
        "/api/source-model" | "/api/source-model/" => source_model::answer(request, state),
        "/api/live" => live::answer(request, state),
        "/api/live/fonts" => local_fonts::answer(request, state),
        "/api/live/model" => live::model(request, state),
        "/api/audit" | "/api/audit/" => audit::answer(request, state),
        "/api/comments" | "/api/comments/" => comments::answer(request, state),
        "/api/diff" | "/api/diff/" => diff::compare(request, state),
        "/api/diff/overlay" => diff::overlay(request, state),
        "/api/glyph-fonts" => glyph_fonts::answer(request),
        path => match path.strip_prefix("/archive/") {
            Some(member) => archive::answer(request, member, state),
            None => viewer_file(request, assets),
        },
    };
    answer.unwrap_or_else(|refusal| refusal)
}

fn viewer_file(request: &Request, assets: &ViewerAssets) -> Result<Response, Response> {
    request.require_get()?;
    Ok(match assets.asset(&request.path) {
        Some((bytes, mime)) => Response::new(200, mime, NO_STORE, bytes),
        None => Response::new(404, "text/plain", NO_STORE, &b"Not Found"[..]),
    })
}
