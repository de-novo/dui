//! The test font of the cells about fonts, whose letters are boxes that its axes change.
use crate::{Result, adapter_root};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::fs;

const FILE: &str = "fixtures/cell-fonts/cell-optical.ttf";
/// The name that the model gives it.
pub const FAMILY: &str = "DuiCellOptical";
/// The name of the reference page, which has the bytes itself.
pub const REFERENCE: &str = "DuiCellOpticalReference";

/// The font for the model, and the same bytes for the reference page.
pub fn face() -> Result<(Value, String)> {
    let bytes = fs::read(adapter_root().join(FILE))?;
    let sha256: String = Sha256::digest(&bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let model = json!({ "fontFaces": [{
        "id": format!("face-{FAMILY}"),
        "family": FAMILY,
        "screenEvidence": { "status": "applies", "media": "" },
        "sources": [{
            "kind": "asset", "path": FILE, "asset": format!("asset-{sha256}.ttf"),
            "sha256": sha256, "bytes": bytes.len(), "format": "truetype",
        }],
        "origin": "syntax",
        "location": super::location(),
    }] });
    let data = STANDARD.encode(&bytes);
    let page = format!(
        "<style>@font-face{{font-family:{REFERENCE};src:url(data:font/ttf;base64,{data})}}</style>"
    );
    Ok((model, page))
}
