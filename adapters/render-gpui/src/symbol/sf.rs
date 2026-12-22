//! SF Symbols as macOS draws them. Their license allows no copy of the outlines, so nothing
//! of them is stored: AppKit draws each one when it is painted.

use super::{Look, Pixels};
use objc2::{AllocAnyThread, rc::Retained};
use objc2_app_kit::{
    NSBitmapImageRep, NSColor, NSDeviceRGBColorSpace, NSGraphicsContext, NSImage,
    NSImageSymbolConfiguration, NSImageSymbolScale,
};
use objc2_foundation::{NSArray, NSPoint, NSRect, NSSize, NSString};

/// Drawn at this size and scaled: AppKit gives the picture's proportions in whole points.
const SIZE: f64 = 100.0;

pub(crate) struct Image {
    image: Retained<NSImage>,
    /// One color for every layer, laid over the picture's coverage.
    ink: Option<u32>,
}

/// The AppKit weight of a CSS font weight (`NSFont.Weight`).
fn weight(css: f32) -> f64 {
    const WEIGHTS: [(f32, f64); 9] = [
        (100.0, -0.8),
        (200.0, -0.6),
        (300.0, -0.4),
        (400.0, 0.0),
        (500.0, 0.23),
        (600.0, 0.3),
        (700.0, 0.4),
        (800.0, 0.56),
        (900.0, 0.62),
    ];
    WEIGHTS
        .into_iter()
        .min_by(|a, b| (a.0 - css).abs().total_cmp(&(b.0 - css).abs()))
        .map_or(0.0, |(_, weight)| weight)
}

/// `mic` in the variant `circle fill` is `mic.circle.fill`. SwiftUI leaves out what the
/// name already says.
fn name_in(name: &str, variant: &str) -> String {
    let mut parts: Vec<&str> = name.split('.').collect();
    let filled = parts.last() == Some(&"fill");
    if filled {
        parts.pop();
    }
    let words: Vec<&str> = variant.split(' ').collect();
    // The names put the slash first: `mic.slash.circle.fill`.
    for word in ["slash", "circle", "square", "rectangle"] {
        if words.contains(&word) && !parts.contains(&word) {
            parts.push(word);
        }
    }
    if filled || words.contains(&"fill") {
        parts.push("fill");
    }
    parts.join(".")
}

fn color(rgba: u32) -> Retained<NSColor> {
    let [red, green, blue, alpha] = rgba.to_be_bytes().map(|part| f64::from(part) / 255.0);
    NSColor::colorWithSRGBRed_green_blue_alpha(red, green, blue, alpha)
}

impl Image {
    pub(crate) fn named(name: &str, look: &Look) -> Result<Self, String> {
        let find = |name: &str| {
            let name = NSString::from_str(name);
            match look.value {
                Some(value) => {
                    NSImage::imageWithSystemSymbolName_variableValue_accessibilityDescription(
                        &name, value, None,
                    )
                }
                None => NSImage::imageWithSystemSymbolName_accessibilityDescription(&name, None),
            }
        };
        // A symbol without the asked form keeps its own.
        let image = find(&name_in(name, &look.variant))
            .or_else(|| find(name))
            .ok_or_else(|| "macOS has no symbol of this name".to_owned())?;
        let shape = NSImageSymbolConfiguration::configurationWithPointSize_weight_scale(
            SIZE,
            weight(look.weight),
            NSImageSymbolScale::Medium,
        );
        let colors = match look.mode.as_str() {
            "hierarchical" => Some(
                NSImageSymbolConfiguration::configurationWithHierarchicalColor(&color(look.ink)),
            ),
            "palette" => Some(NSImageSymbolConfiguration::configurationWithPaletteColors(
                &NSArray::from_retained_slice(&[
                    color(look.ink),
                    color(look.second),
                    color(look.third),
                ]),
            )),
            "multicolor" => Some(NSImageSymbolConfiguration::configurationPreferringMulticolor()),
            _ => None,
        };
        let ink = colors.is_none().then_some(look.ink);
        let configuration = match colors {
            Some(colors) => shape.configurationByApplyingConfiguration(&colors),
            None => shape,
        };
        let image = image
            .imageWithSymbolConfiguration(&configuration)
            .ok_or_else(|| "macOS cannot draw this symbol".to_owned())?;
        Ok(Self { image, ink })
    }

    pub(crate) fn extent(&self) -> (f32, f32) {
        let size = self.image.size();
        ((size.width / SIZE) as f32, (size.height / SIZE) as f32)
    }

    pub(crate) fn pixels(&self, columns: u32, rows: u32) -> Option<Pixels> {
        let (width, height) = (columns as isize, rows as isize);
        // SAFETY: a null plane pointer asks AppKit to own the pixels, and the name is one of
        // its own constants.
        let bitmap = unsafe {
            NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
                NSBitmapImageRep::alloc(),
                std::ptr::null_mut(),
                width,
                height,
                8,
                4,
                true,
                false,
                NSDeviceRGBColorSpace,
                width * 4,
                32,
            )
        }?;
        let context = NSGraphicsContext::graphicsContextWithBitmapImageRep(&bitmap)?;
        NSGraphicsContext::saveGraphicsState_class();
        NSGraphicsContext::setCurrentContext(Some(&context));
        self.image.drawInRect(NSRect::new(
            NSPoint::new(0.0, 0.0),
            NSSize::new(columns.into(), rows.into()),
        ));
        context.flushGraphics();
        NSGraphicsContext::restoreGraphicsState_class();
        let data = bitmap.bitmapData();
        let length = columns as usize * rows as usize * 4;
        if data.is_null() || bitmap.bytesPerRow() != width * 4 {
            return None;
        }
        // SAFETY: AppKit made the bitmap with `rows` rows of `columns` four-byte pixels, and
        // `bitmap` lives until the bytes are copied.
        let bytes = unsafe { std::slice::from_raw_parts(data, length) };
        let mut bytes = bytes.to_vec();
        let ink = self.ink.map(u32::to_be_bytes);
        for pixel in bytes.as_chunks_mut::<4>().0 {
            let [red, green, blue, alpha] = *pixel;
            *pixel = match ink {
                Some([red, green, blue, own]) => {
                    let alpha = (u32::from(alpha) * u32::from(own) + 127) / 255;
                    [blue, green, red, alpha as u8]
                }
                // The bitmap is premultiplied.
                None => {
                    let straight = |channel: u8| match u32::from(alpha) {
                        0 => 0,
                        alpha => ((u32::from(channel) * 255 + alpha / 2) / alpha).min(255) as u8,
                    };
                    [straight(blue), straight(green), straight(red), alpha]
                }
            };
        }
        Pixels::from_raw(columns, rows, bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_variant_changes_the_name_as_the_symbols_are_named() {
        assert_eq!(name_in("mic", "none"), "mic");
        assert_eq!(name_in("mic", "circle fill"), "mic.circle.fill");
        assert_eq!(name_in("mic", "circle fill slash"), "mic.slash.circle.fill");
        assert_eq!(name_in("mic.fill", "slash"), "mic.slash.fill");
        assert_eq!(name_in("heart.fill", "fill"), "heart.fill");
    }

    fn look() -> Look {
        super::super::look(&serde_json::json!({}), &Default::default())
    }

    #[test]
    fn a_monochrome_symbol_has_the_ink_and_a_palette_its_own_colors() {
        // `circle.fill` is one disc in one color.
        let red = Look {
            ink: 0xff0000ff,
            ..look()
        };
        let disc = Image::named(
            "circle",
            &Look {
                variant: "fill".into(),
                ..red.clone()
            },
        );
        let pixels = disc.expect("symbol").pixels(40, 40).expect("pixels");
        assert_eq!(pixels.get_pixel(20, 20).0, [0, 0, 255, 255]);
        assert_eq!(pixels.get_pixel(0, 0).0[3], 0);
        // `person.crop.circle.badge.plus` has a badge in the second layer.
        let palette = Look {
            mode: "palette".into(),
            second: 0x0000ffff,
            third: 0x0000ffff,
            ..red
        };
        let badge = Image::named("person.crop.circle.badge.plus", &palette).expect("symbol");
        let pixels = badge.pixels(80, 80).expect("pixels");
        let has = |wanted: [u8; 4]| pixels.pixels().any(|pixel| pixel.0 == wanted);
        assert!(has([0, 0, 255, 255]) && has([255, 0, 0, 255]));
        assert!(Image::named("no.such.symbol", &look()).is_err());
    }
}
