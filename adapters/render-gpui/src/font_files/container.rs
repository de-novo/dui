//! The font file inside a WOFF or WOFF2 wrapper (W3C WOFF 1.0, WOFF 2.0). Plain OpenType,
//! TrueType and collection files are already what GPUI reads.

use dui_core::source_model::font_type_of;

/// The OpenType bytes of `file`, unwrapped when the page served them compressed.
pub(super) fn unwrap(file: &[u8]) -> Result<Vec<u8>, String> {
    match font_type_of(file) {
        Some("woff2") => wuff::decompress_woff2(file)
            .map_err(|error| format!("the WOFF2 file does not decode: {error:?}")),
        Some("woff") => wuff::decompress_woff1(file)
            .map_err(|error| format!("the WOFF file does not decode: {error:?}")),
        Some(_) => Ok(file.to_vec()),
        None => Err("the bytes are not a font file of a type browsers load".to_owned()),
    }
}
