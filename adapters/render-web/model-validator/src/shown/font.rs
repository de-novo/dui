//! The test fonts of the cells, whose letters are boxes.
use crate::{Result, adapter_root};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::fs;

/// A test font. The reference page has the bytes itself, under a name of its own.
#[derive(Clone, Copy)]
pub struct Font {
    file: &'static str,
    /// The name that the model gives it.
    pub family: &'static str,
    pub reference: &'static str,
}

/// It has an axis for the optical size.
pub const OPTICAL: Font = Font {
    file: "cell-optical.ttf",
    family: "DuiCellOptical",
    reference: "DuiCellOpticalReference",
};

/// Its ascent is 0.9 and its descent 0.1 of the size.
pub const BOXES: Font = Font {
    file: "cell-boxes.ttf",
    family: "DuiCellBoxes",
    reference: "DuiCellBoxesReference",
};

/// The palette face has separate light and dark color tables.
pub const PALETTE: Font = Font {
    file: "cell-palette.ttf",
    family: "DuiCellPalette",
    reference: "DuiCellPaletteReference",
};

/// The test face has distinct script scales and cramped shifts.
pub const MATH: Font = Font {
    file: "cell-math.ttf",
    family: "DuiCellMath",
    reference: "DuiCellMathReference",
};

impl Font {
    /// The font for the model, and the style of the reference page with the same bytes.
    pub fn face(&self) -> Result<(Value, String)> {
        let (model, rule) = self.rule("")?;
        Ok((model, format!("<style>{rule}</style>")))
    }

    /// Cell tables combine several faces in one style and specify the format explicitly.
    pub fn rule(&self, format: &str) -> Result<(Value, String)> {
        let Self {
            file,
            family,
            reference,
        } = self;
        let path = format!("fixtures/cell-fonts/{file}");
        let bytes = fs::read(adapter_root().join(&path))?;
        let sha256: String = Sha256::digest(&bytes)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        let model = json!({ "fontFaces": [{
        "id": format!("face-{family}"),
        "family": family,
        "screenEvidence": { "status": "applies", "media": "" },
        "sources": [{
            "kind": "asset", "path": path, "asset": format!("asset-{sha256}.ttf"),
            "sha256": sha256, "bytes": bytes.len(), "format": "truetype",
        }],
        "origin": "syntax",
        "location": super::location(),
    }] });
        let data = STANDARD.encode(&bytes);
        let page = format!(
            "@font-face{{font-family:{reference};src:url(data:font/ttf;base64,{data}){format}}}"
        );
        Ok((model, page))
    }
}
