//! The fonts installed on the machine, read from their files: the tables GPUI does not give,
//! and the faces a page names with `local()` (CSS Fonts 4 §4.3), which a browser finds by
//! their full or PostScript name. The browser viewer has no access to installed font files.

#[cfg(not(target_family = "wasm"))]
use usvg::fontdb::Database;

#[cfg(not(target_family = "wasm"))]
static FONTS: std::sync::OnceLock<Database> = std::sync::OnceLock::new();

/// The installed fonts, read once.
#[cfg(not(target_family = "wasm"))]
pub(crate) fn database() -> &'static Database {
    FONTS.get_or_init(|| with_files(Vec::new()))
}

/// The installed fonts, and font files that a program gives the text system itself. A given
/// face comes before an installed one of the same name.
#[cfg(not(target_family = "wasm"))]
fn with_files(files: Vec<Vec<u8>>) -> Database {
    let mut fonts = Database::new();
    for file in files {
        fonts.load_font_data(file);
    }
    fonts.load_system_fonts();
    fonts
}

/// Tells the painter which font files the program added to the text system, for the tables GPUI
/// does not give. Fonts are read once, so this comes before the first drawing.
#[cfg(not(target_family = "wasm"))]
pub fn know_font_files(files: Vec<Vec<u8>>) -> Result<(), String> {
    FONTS
        .set(with_files(files))
        .map_err(|_| "the fonts have been read already".to_owned())
}

/// The installed face whose full name (`name` ID 4) or PostScript name (ID 6) is `name`, as a
/// font file of its own. Names compare without regard to ASCII case, as Chrome compares them.
#[cfg(not(target_family = "wasm"))]
pub(crate) fn face_named(name: &str) -> Result<Vec<u8>, String> {
    let fonts = database();
    fonts
        .faces()
        .find_map(|face| {
            fonts.with_face_data(face.id, |data, index| {
                named(data, index, name).then(|| {
                    crate::font_files::sfnt::Tables::read(data, index as usize)
                        .map(|tables| tables.write())
                })
            })?
        })
        .unwrap_or_else(|| Err("no installed font has that full or PostScript name".to_owned()))
}

#[cfg(target_family = "wasm")]
pub(crate) fn face_named(_: &str) -> Result<Vec<u8>, String> {
    Err("the browser viewer cannot read installed fonts".to_owned())
}

#[cfg(not(target_family = "wasm"))]
fn named(data: &[u8], index: u32, wanted: &str) -> bool {
    let Ok(face) = ttf_parser::Face::parse(data, index) else {
        return false;
    };
    face.names().into_iter().any(|name| {
        matches!(
            name.name_id,
            ttf_parser::name_id::FULL_NAME | ttf_parser::name_id::POST_SCRIPT_NAME
        ) && text_of(&name).is_some_and(|text| text.eq_ignore_ascii_case(wanted))
    })
}

/// A name record as text: Unicode records, and the ASCII names of Mac Roman records, which
/// Apple's own fonts use.
#[cfg(not(target_family = "wasm"))]
fn text_of(name: &ttf_parser::name::Name<'_>) -> Option<String> {
    name.to_string().or_else(|| {
        let roman = name.platform_id == ttf_parser::PlatformId::Macintosh && name.encoding_id == 0;
        (roman && name.name.is_ascii()).then(|| String::from_utf8_lossy(name.name).into_owned())
    })
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;

    #[test]
    fn a_given_file_is_known_by_its_family() {
        let file = include_bytes!("../fixtures/page-fonts/fonts/DuiTestSans-Bold.ttf").to_vec();
        let family = ttf_parser::Face::parse(&file, 0)
            .ok()
            .and_then(|face| {
                let names = face.names().into_iter();
                names
                    .filter(|name| name.name_id == ttf_parser::name_id::FAMILY)
                    .find_map(|name| text_of(&name))
            })
            .expect("a family name");
        let known = |fonts: &Database| {
            let mut faces = fonts.faces();
            faces.any(|face| face.families.iter().any(|(name, _)| *name == family))
        };
        assert!(known(&with_files(vec![file])));
        assert!(!known(&with_files(Vec::new())));
    }

    #[test]
    fn local_names_find_installed_faces_by_full_and_postscript_name() {
        // Chrome 161 draws `local("Courier New")` and `local("CourierNewPSMT")` in Courier New.
        let full = face_named("Courier New").expect("full name");
        let postscript = face_named("CourierNewPSMT").expect("PostScript name");
        assert_eq!(full, postscript);
        assert!(face_named("Menlo-Regular").is_ok_and(|face| face != full));
        assert!(face_named("No Such Face Anywhere").is_err());
    }
}
