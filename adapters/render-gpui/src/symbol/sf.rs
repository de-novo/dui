//! SF Symbols as macOS draws them. Their license allows no copy of the outlines, so nothing
//! of them is stored: AppKit draws each one when it is painted.

use super::{
    Look, Pixels,
    sf_gradient::{self, Ramp},
};
use block2::StackBlock;
use objc2::{AllocAnyThread, rc::Retained};
use objc2_app_kit::{
    NSAppearance, NSAppearanceNameAqua, NSAppearanceNameDarkAqua, NSBitmapImageRep, NSColor,
    NSDeviceRGBColorSpace, NSGraphicsContext, NSImage, NSImageSymbolColorRenderingMode,
    NSImageSymbolConfiguration, NSImageSymbolScale, NSImageSymbolVariableValueMode,
};
use objc2_foundation::{NSArray, NSPoint, NSRect, NSSize, NSString};
use std::{
    cell::Cell,
    sync::{Mutex, PoisonError},
};

/// Drawn at this size and scaled: AppKit gives the picture's proportions in whole points.
const SIZE: f64 = 100.0;

pub(crate) struct Image {
    image: Retained<NSImage>,
    ink: Ink,
    dark: bool,
}

/// What colors the layers of a picture.
enum Ink {
    /// AppKit did.
    Drawn,
    /// AppKit did, but for the layers without a color of their own: it leaves them black.
    /// Of the 9184 symbols of macOS 26 only `ladybug.fill` has black of its own.
    Rest(u32),
    /// One color for every layer, laid over the picture's coverage.
    Flat(u32),
    /// One gradient for every layer.
    Ramp(Ramp),
    /// A gradient for each layer. The picture has the layers in red, green and blue.
    Layers(Box<[Ramp; 3]>),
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

/// The three colors of a palette.
fn palette(colors: [u32; 3]) -> Retained<NSImageSymbolConfiguration> {
    NSImageSymbolConfiguration::configurationWithPaletteColors(&NSArray::from_retained_slice(
        &colors.map(color),
    ))
}

/// The colors of a look, and what is left to color afterwards.
///
/// SwiftUI fills the layers of every rendering mode with gradients. AppKit does so for a
/// hierarchical and a multicolor symbol only, so the others get AppKit's gradient here.
fn colors(look: &Look, gradient: bool) -> (Option<Retained<NSImageSymbolConfiguration>>, Ink) {
    match look.mode.as_str() {
        "hierarchical" => (
            Some(NSImageSymbolConfiguration::configurationWithHierarchicalColor(&color(look.ink))),
            Ink::Drawn,
        ),
        "palette" if gradient => (
            Some(palette([0xff0000ff, 0x00ff00ff, 0x0000ffff])),
            Ink::Layers(Box::new(
                [look.ink, look.second, look.third].map(sf_gradient::ramp),
            )),
        ),
        "palette" => (
            Some(palette([look.ink, look.second, look.third])),
            Ink::Drawn,
        ),
        "multicolor" => (
            Some(NSImageSymbolConfiguration::configurationPreferringMulticolor()),
            Ink::Rest(look.ink),
        ),
        _ if gradient => (None, Ink::Ramp(sf_gradient::ramp(look.ink))),
        _ => (None, Ink::Flat(look.ink)),
    }
}

/// How AppKit has to draw a look. The modes of macOS 26 change nothing on an older one.
fn configuration(look: &Look) -> (Retained<NSImageSymbolConfiguration>, Ink) {
    let scale = match look.scale.as_str() {
        "small" => NSImageSymbolScale::Small,
        "large" => NSImageSymbolScale::Large,
        _ => NSImageSymbolScale::Medium,
    };
    let mut whole = NSImageSymbolConfiguration::configurationWithPointSize_weight_scale(
        SIZE,
        weight(look.weight),
        scale,
    );
    let newer = objc2::available!(macos = 26.0);
    let gradient = newer && look.fill == "gradient";
    let (colors, ink) = colors(look, gradient);
    if let Some(colors) = colors {
        whole = whole.configurationByApplyingConfiguration(&colors);
    }
    if gradient && matches!(ink, Ink::Drawn | Ink::Rest(_)) {
        let mode = NSImageSymbolConfiguration::configurationWithColorRenderingMode(
            NSImageSymbolColorRenderingMode::Gradient,
        );
        whole = whole.configurationByApplyingConfiguration(&mode);
    }
    let value_mode = match look.value_mode.as_str() {
        "color" => Some(NSImageSymbolVariableValueMode::Color),
        "draw" => Some(NSImageSymbolVariableValueMode::Draw),
        _ => None,
    };
    if let Some(mode) = value_mode.filter(|_| newer) {
        let mode = NSImageSymbolConfiguration::configurationWithVariableValueMode(mode);
        whole = whole.configurationByApplyingConfiguration(&mode);
    }
    (whole, ink)
}

/// One drawing at a time: AppKit fills its catalog of named colors, which a multicolor symbol
/// reads, without a lock of its own, and two threads that do so crash.
static DRAWING: Mutex<()> = Mutex::new(());

/// Runs `work` in the light or dark appearance, not in the one this Mac shows. The colors
/// of a multicolor symbol depend on it, and so does the form of some, such as `eyes`.
fn in_appearance<T>(dark: bool, work: impl Fn() -> T) -> Option<T> {
    // SAFETY: both names are constants of AppKit.
    let name = unsafe {
        if dark {
            NSAppearanceNameDarkAqua
        } else {
            NSAppearanceNameAqua
        }
    };
    let result = Cell::new(None);
    NSAppearance::appearanceNamed(name)?
        .performAsCurrentDrawingAppearance(&StackBlock::new(|| result.set(Some(work()))));
    result.into_inner()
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
        let (configuration, ink) = configuration(look);
        let image = image
            .imageWithSymbolConfiguration(&configuration)
            .ok_or_else(|| "macOS cannot draw this symbol".to_owned())?;
        Ok(Self {
            image,
            ink,
            dark: look.dark,
        })
    }

    /// The width that layout gives the picture, without what hangs over, and its height.
    pub(crate) fn extent(&self) -> (f32, f32) {
        let (aligned, size) = (self.image.alignmentRect(), self.image.size());
        (
            (aligned.size.width / SIZE) as f32,
            (size.height / SIZE) as f32,
        )
    }

    /// How far a badge hangs over the left and the right side.
    pub(crate) fn overhang(&self) -> (f32, f32) {
        let (aligned, size) = (self.image.alignmentRect(), self.image.size());
        let right = size.width - aligned.origin.x - aligned.size.width;
        ((aligned.origin.x / SIZE) as f32, (right / SIZE) as f32)
    }

    /// Colors premultiplied RGBA pixels and leaves them straight in BGRA order.
    fn color(&self, bytes: &mut [u8], columns: usize) {
        match &self.ink {
            Ink::Drawn => {}
            Ink::Rest(ink) => {
                let [red, green, blue, own] = ink.to_be_bytes().map(u32::from);
                for pixel in bytes.as_chunks_mut::<4>().0 {
                    if let [0, 0, 0, alpha] = *pixel {
                        let alpha = u32::from(alpha) * own;
                        let part = |channel: u32| ((channel * alpha + 32512) / 65025) as u8;
                        *pixel = [part(red), part(green), part(blue), part(255)];
                    }
                }
            }
            Ink::Flat(ink) => {
                let [red, green, blue, own] = ink.to_be_bytes();
                for pixel in bytes.as_chunks_mut::<4>().0 {
                    let alpha = (u32::from(pixel[3]) * u32::from(own) + 127) / 255;
                    *pixel = [blue, green, red, alpha as u8];
                }
                return;
            }
            Ink::Ramp(ramp) => sf_gradient::fill(bytes, columns, |[_, _, _, alpha], place| {
                ramp.over(alpha, place)
            }),
            Ink::Layers(ramps) => {
                sf_gradient::fill(bytes, columns, |[red, green, blue, _], place| {
                    let layers = [red, green, blue];
                    let mut sum = [0.0; 4];
                    for (coverage, ramp) in layers.into_iter().zip(ramps.iter()) {
                        let part = ramp.over(coverage, place);
                        for (sum, part) in sum.iter_mut().zip(part) {
                            *sum += part;
                        }
                    }
                    sum
                });
            }
        }
        for pixel in bytes.as_chunks_mut::<4>().0 {
            let [red, green, blue, alpha] = *pixel;
            // The pixels are premultiplied.
            let straight = |channel: u8| match u32::from(alpha) {
                0 => 0,
                alpha => ((u32::from(channel) * 255 + alpha / 2) / alpha).min(255) as u8,
            };
            *pixel = [straight(blue), straight(green), straight(red), alpha];
        }
    }

    pub(crate) fn pixels(&self, columns: u32, rows: u32, points: (f32, f32)) -> Option<Pixels> {
        let mut bytes = in_appearance(self.dark, || self.drawn(columns, rows, points))??;
        self.color(&mut bytes, columns as usize);
        Pixels::from_raw(columns, rows, bytes)
    }

    /// The pixels as AppKit draws them, premultiplied RGBA.
    fn drawn(&self, columns: u32, rows: u32, points: (f32, f32)) -> Option<Vec<u8>> {
        let _alone = DRAWING.lock().unwrap_or_else(PoisonError::into_inner);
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
        // AppKit fits the symbol to points. A denser bitmap is a higher
        // backing scale, not a larger icon drawn at one pixel per point.
        let size = NSSize::new(points.0.into(), points.1.into());
        bitmap.setSize(size);
        let context = NSGraphicsContext::graphicsContextWithBitmapImageRep(&bitmap)?;
        NSGraphicsContext::saveGraphicsState_class();
        NSGraphicsContext::setCurrentContext(Some(&context));
        self.image
            .drawInRect(NSRect::new(NSPoint::new(0.0, 0.0), size));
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
        Some(bytes.to_vec())
    }
}

/// A square in AppKit's gradient of a color, premultiplied RGBA.
pub(super) fn shaded_square(ink: u32, side: u32) -> Option<Vec<u8>> {
    let look = Look {
        ink,
        mode: "hierarchical".to_owned(),
        variant: "fill".to_owned(),
        fill: "gradient".to_owned(),
        ..super::look(&serde_json::Value::Null, &super::Values::new())
    };
    Image::named("square", &look)
        .ok()?
        .drawn(side, side, (side as f32, side as f32))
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
        let pixels = disc
            .expect("symbol")
            .pixels(40, 40, (40.0, 40.0))
            .expect("pixels");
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
        let pixels = badge.pixels(80, 80, (80.0, 80.0)).expect("pixels");
        let has = |wanted: [u8; 4]| pixels.pixels().any(|pixel| pixel.0 == wanted);
        assert!(has([0, 0, 255, 255]) && has([255, 0, 0, 255]));
        assert!(Image::named("no.such.symbol", &look()).is_err());
    }

    fn drawn(name: &str, look: &Look) -> Pixels {
        let image = Image::named(name, look).expect("symbol");
        image.pixels(100, 100, (100.0, 100.0)).expect("pixels")
    }

    #[test]
    fn a_scale_changes_the_extent_as_appkit_does() {
        let width = |scale: &str| {
            let look = Look {
                scale: scale.into(),
                ..look()
            };
            Image::named("star", &look).expect("symbol").extent().0
        };
        // NSImage gives a star of 34 points 35, 44 and 56 points.
        assert!((width("small") / width("medium") - 0.795).abs() < 0.02);
        assert!((width("large") / width("medium") - 1.27).abs() < 0.02);
    }

    #[test]
    fn a_gradient_lightens_the_top_in_every_rendering_mode() {
        if !objc2::available!(macos = 26.0) {
            return;
        }
        for mode in ["automatic", "monochrome", "hierarchical", "palette"] {
            let look = Look {
                ink: 0x0000ffff,
                mode: mode.into(),
                fill: "gradient".into(),
                ..look()
            };
            let picture = drawn("square.fill", &look);
            let red = |row: u32| i32::from(picture.get_pixel(50, row).0[2]);
            // SwiftUI's own picture has 54 and 34 of red there, and none below.
            assert!((red(15) - 54).abs() <= 3, "{mode} {}", red(15));
            assert!((red(35) - 34).abs() <= 3, "{mode} {}", red(35));
            assert!(red(75) <= 1, "{mode} {}", red(75));
        }
    }

    #[test]
    fn a_value_is_shown_by_color_or_by_the_length_of_the_outline() {
        if !objc2::available!(macos = 26.0) {
            return;
        }
        let covered = |mode: &str| {
            let look = Look {
                value: Some(0.4),
                value_mode: mode.into(),
                ..look()
            };
            let pixels = drawn("circle", &look);
            pixels.pixels().filter(|pixel| pixel.0[3] > 240).count()
        };
        // AppKit leaves out a part of the circle, or none of it.
        let (drawn, colored) = (covered("draw"), covered("color"));
        assert!(drawn * 2 < colored, "{drawn} of {colored}");
    }

    #[test]
    fn a_multicolor_symbol_has_the_ink_and_the_colors_of_its_scheme() {
        let green = |dark: bool| {
            let look = Look {
                ink: 0x0000ffff,
                mode: "multicolor".into(),
                dark,
                ..look()
            };
            let picture = drawn("externaldrive.fill.badge.plus", &look);
            let has = |wanted: [u8; 4]| picture.pixels().any(|pixel| pixel.0 == wanted);
            assert!(has([255, 0, 0, 255]) && !has([0, 0, 0, 255]));
            // `systemGreen` in the light and in the dark appearance.
            (has([89, 199, 52, 255]), has([88, 209, 48, 255]))
        };
        assert_eq!((green(false), green(true)), ((true, false), (false, true)));
    }

    #[test]
    fn a_badge_hangs_over_the_side_of_its_symbol() {
        let sides = |name: &str| {
            let image = Image::named(name, &look()).expect("symbol");
            (image.extent().0, image.overhang().0)
        };
        let (plain, badge) = (
            sides("person.crop.circle"),
            sides("person.crop.circle.badge.plus"),
        );
        assert!((plain.0 - badge.0).abs() < 0.02 && plain.1 == 0.0 && badge.1 > 0.1);
    }
}
