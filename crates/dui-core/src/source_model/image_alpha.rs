//! The alpha channel of an image as a fact that the producer of a model gives.
//!
//! A float area from an image (CSS Shapes 1 §6.1, `shape-outside: <image>`) comes from the
//! image's alpha. Readers of the model have no access to image bytes, so the producer that
//! decodes the image writes its alpha next to the image reference. Without the fact the
//! area stays reported; the model never guesses it.

use serde::{Deserialize, Serialize};

/// One byte of alpha (0 transparent, 255 opaque) for each pixel of an image at its natural
/// size, rows from top to bottom and pixels from left to right, in standard padded base64.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ImageAlpha {
    pub width: u32,
    pub height: u32,
    pub values: String,
}

impl ImageAlpha {
    /// The length of `values` for `width × height` bytes.
    pub fn encoded_len(&self) -> Option<usize> {
        let bytes = usize::try_from(self.width)
            .ok()?
            .checked_mul(usize::try_from(self.height).ok()?)?;
        bytes.div_ceil(3).checked_mul(4)
    }

    /// Whether `values` is standard padded base64 of exactly `width × height` bytes.
    pub fn is_well_formed(&self) -> bool {
        let text = self.values.as_bytes();
        if self.width == 0 || self.height == 0 || Some(text.len()) != self.encoded_len() {
            return false;
        }
        let pad = text.iter().rev().take_while(|byte| **byte == b'=').count();
        let bytes = self.width as usize * self.height as usize;
        let expected_pad = (3 - bytes % 3) % 3;
        pad == expected_pad
            && text[..text.len() - pad]
                .iter()
                .all(|byte| byte.is_ascii_alphanumeric() || *byte == b'+' || *byte == b'/')
    }
}

#[cfg(test)]
mod tests {
    use super::ImageAlpha;

    fn alpha(width: u32, height: u32, values: &str) -> ImageAlpha {
        ImageAlpha {
            width,
            height,
            values: values.into(),
        }
    }

    #[test]
    fn the_values_hold_one_byte_per_pixel_in_padded_base64() {
        // Four bytes `00 ff 80 ff`.
        assert!(alpha(2, 2, "AP+A/w==").is_well_formed());
        assert!(alpha(3, 1, "AP+A").is_well_formed());
        assert!(!alpha(2, 2, "AP+A").is_well_formed());
        assert!(!alpha(2, 2, "AP+A/w=").is_well_formed());
        assert!(!alpha(2, 2, "AP+A/*==").is_well_formed());
        assert!(!alpha(0, 2, "").is_well_formed());
    }
}
