//! The page faces the text system holds.
//!
//! A page's faces are loaded once and shared by every card of the page: a card keeps its
//! [`Page`] alive, and the page is dropped with the last card that draws it. Font files are
//! decoded once and shared by every page that uses the same file. GPUI cannot forget a font it
//! was given, so each face prepared for it (one per set of [`FaceChanges`]) stays registered
//! for the life of the process; [`registered_bytes`] says how much that is.

use super::plan::{self, PlannedFace, Refused, Source};
use crate::font_files::{self, FaceChanges, FormulaFace};
use gpui::TextSystem;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    borrow::Cow,
    cell::{Cell, RefCell},
    collections::{BTreeMap, BTreeSet},
    rc::{Rc, Weak},
    sync::Arc,
};

/// A variation axis of a face: its tag and its range.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Axis {
    pub tag: [u8; 4],
    pub min: f32,
    pub max: f32,
}

/// A decoded face file and what matching needs to know of it.
#[derive(Debug)]
pub(crate) struct FaceFile {
    /// The face as a font file of its own.
    pub bytes: Rc<[u8]>,
    /// A name for the content of the face.
    id: String,
    pub units_per_em: f64,
    pub axes: Vec<Axis>,
    /// Whether the font itself is bold or italic (`OS/2` weight class and selection).
    pub bold: bool,
    pub italic: bool,
    /// What of the face the text system draws otherwise than Chrome, if anything.
    pub limit: Option<&'static str>,
    coverage: RefCell<BTreeMap<char, bool>>,
}

/// GPUI's text systems draw the layered colour glyphs of `COLR` version 0, and draw the paint
/// graphs of version 1 as the plain outlines a face carries for systems without colour.
const COLR_V1: &str =
    "its COLR version 1 colour glyphs are drawn as plain outlines in the text colour";

/// What of `face` the text system draws otherwise than Chrome.
fn limit(face: &ttf_parser::Face) -> Option<&'static str> {
    let colr = face
        .raw_face()
        .table(ttf_parser::Tag::from_bytes(b"COLR"))?;
    (colr.get(..2)? != [0, 0]).then_some(COLR_V1)
}

impl FaceFile {
    pub(crate) fn read(file: &[u8], origin: font_files::Origin) -> Result<Self, String> {
        let bytes: Rc<[u8]> = font_files::decode(file, origin)?.into();
        let face = ttf_parser::Face::parse(&bytes, 0)
            .map_err(|error| format!("the font does not parse: {error}"))?;
        let axes = face
            .variation_axes()
            .into_iter()
            .map(|axis| Axis {
                tag: axis.tag.to_bytes(),
                min: axis.min_value,
                max: axis.max_value,
            })
            .collect();
        let digest = Sha256::digest(&bytes);
        let file = Self {
            id: digest[..12]
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect(),
            units_per_em: f64::from(face.units_per_em()),
            axes,
            bold: face.weight().to_number() >= 600,
            italic: face.is_italic(),
            limit: limit(&face),
            coverage: RefCell::default(),
            bytes: bytes.clone(),
        };
        Ok(file)
    }

    /// Whether the face has a glyph for `character` (its `cmap`).
    pub fn has(&self, character: char) -> bool {
        if let Some(known) = self.coverage.borrow().get(&character) {
            return *known;
        }
        let has = ttf_parser::Face::parse(&self.bytes, 0)
            .ok()
            .and_then(|face| face.glyph_index(character))
            .is_some();
        self.coverage.borrow_mut().insert(character, has);
        has
    }

    pub fn axis(&self, tag: &[u8; 4]) -> Option<Axis> {
        self.axes.iter().find(|axis| &axis.tag == tag).copied()
    }
}

/// One `@font-face` rule of the page and the face it loaded, or why it loaded none.
#[derive(Debug)]
pub(crate) struct PageFace {
    pub planned: PlannedFace,
    pub file: Result<Rc<FaceFile>, Failure>,
}

/// Why a face did not load.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Failure {
    pub reason: String,
    /// Whether a browser would have loaded it: the archive or the viewer lacks what the
    /// browser has, such as the file's bytes or the installed fonts.
    pub gap: bool,
}

/// The faces of one family name, in cascade order.
#[derive(Debug)]
pub(crate) struct Family {
    /// The name as the page declared it.
    pub name: String,
    pub faces: Vec<PageFace>,
}

impl Family {
    /// Whether no face of the family loaded: a browser then looks for an installed font of
    /// the same name.
    pub fn failed(&self) -> bool {
        self.faces.iter().all(|face| face.file.is_err())
    }
}

/// The page's families, by the index their alias carries.
#[derive(Debug)]
pub(crate) struct Page {
    pub key: String,
    pub families: Vec<Family>,
    /// Rules that take no part, with the reason.
    pub refused: Vec<Refused>,
    /// Faces that loaded but could not be prepared for some text, by family, with the reason.
    pub unprepared: RefCell<BTreeSet<(String, String)>>,
    /// Faces drawn otherwise than Chrome draws them, by family, with what differs.
    pub limited: RefCell<BTreeSet<(String, &'static str)>>,
    /// The page's `@font-palette-values` rules.
    pub palettes: Vec<super::palettes::PaletteRule>,
    /// How many files the viewer had provided when the faces were loaded.
    pub provided: usize,
}

impl Page {
    /// Whether a face is missing whose file may have come since.
    fn may_load_more(&self) -> bool {
        self.provided != provided_count()
            && self
                .families
                .iter()
                .flat_map(|family| &family.faces)
                .any(|face| face.file.is_err())
    }
}

thread_local! {
    /// Font files the viewer fetched before layout, by asset name.
    static PROVIDED: RefCell<BTreeMap<String, Arc<[u8]>>> = const { RefCell::new(BTreeMap::new()) };
    static PAGES: RefCell<BTreeMap<String, Weak<Page>>> = const { RefCell::new(BTreeMap::new()) };
    static FILES: RefCell<BTreeMap<String, Weak<FaceFile>>> = const { RefCell::new(BTreeMap::new()) };
    static PREPARED: RefCell<BTreeMap<String, Result<String, String>>> =
        const { RefCell::new(BTreeMap::new()) };
    /// The formula tables of the prepared faces, by the family GPUI knows them by.
    static FORMULAS: RefCell<BTreeMap<String, Rc<FormulaFace>>> =
        const { RefCell::new(BTreeMap::new()) };
    /// The files of the prepared faces and the family GPUI knows each by, without those whose
    /// glyphs are pictures in colour.
    static PREPARED_FILES: RefCell<Vec<(String, Arc<[u8]>)>> = const { RefCell::new(Vec::new()) };
    // GPUI on macOS labels every glyph of a colour face as a picture.
    // Keep just the layer membership for mixed outline and COLR v0 faces.
    static COLOUR_LAYERS: RefCell<BTreeMap<String, Rc<[bool]>>> =
        const { RefCell::new(BTreeMap::new()) };
    static REGISTERED: Cell<usize> = const { Cell::new(0) };
}

/// Give the bytes of an archived font file, for a viewer that fetches files itself. Whether
/// they are new: the name of a file is the digest of its bytes.
pub(crate) fn provide(asset: String, bytes: Arc<[u8]>) -> bool {
    PROVIDED.with(|provided| provided.borrow_mut().insert(asset, bytes).is_none())
}

/// Whether [`provide`] was given the file `asset`.
pub(crate) fn provided(asset: &str) -> bool {
    PROVIDED.with(|provided| provided.borrow().contains_key(asset))
}

fn provided_count() -> usize {
    PROVIDED.with(|provided| provided.borrow().len())
}

/// The archived font files `model` names, for a viewer that fetches them before layout.
pub(crate) fn assets(model: &Value) -> Vec<String> {
    let plan = plan::plan(model);
    let mut assets: Vec<String> = plan
        .faces
        .iter()
        .flat_map(|face| &face.sources)
        .filter_map(|source| match source {
            Source::Asset(asset) => Some(asset.clone()),
            Source::Local(_) => None,
        })
        .collect();
    assets.sort();
    assets.dedup();
    assets
}

/// The page of `model`, loaded with `read` for archived files the viewer did not provide.
/// `None` when the page declares no faces.
pub(crate) fn page(
    model: &Value,
    read: &mut dyn FnMut(&str) -> Option<Arc<[u8]>>,
) -> Option<Rc<Page>> {
    let faces = model["documentStyle"]["fontFaces"].as_array()?;
    if faces.is_empty() {
        return None;
    }
    let key = page_key(&[faces.as_slice(), palette_rules(model)].concat());
    if let Some(page) = find(&key).filter(|page| !page.may_load_more()) {
        return Some(page);
    }
    let plan = plan::plan(model);
    let mut families: Vec<Family> = Vec::new();
    for planned in plan.faces {
        let file = load(&planned, read);
        let face = PageFace { planned, file };
        match families
            .iter_mut()
            .find(|family| family.name.eq_ignore_ascii_case(&face.planned.family))
        {
            Some(family) => family.faces.push(face),
            None => families.push(Family {
                name: face.planned.family.clone(),
                faces: vec![face],
            }),
        }
    }
    let page = Rc::new(Page {
        key: key.clone(),
        families,
        refused: plan.refused,
        unprepared: RefCell::default(),
        limited: RefCell::default(),
        palettes: super::palettes::rules(model),
        provided: provided_count(),
    });
    PAGES.with(|pages| pages.borrow_mut().insert(key, Rc::downgrade(&page)));
    Some(page)
}

fn palette_rules(model: &Value) -> &[Value] {
    model["documentStyle"]["fontPaletteValues"]
        .as_array()
        .map_or(&[], Vec::as_slice)
}

/// A page some card still draws.
pub(crate) fn find(key: &str) -> Option<Rc<Page>> {
    PAGES.with(|pages| pages.borrow().get(key).and_then(Weak::upgrade))
}

/// A short name for a page's set of rules: the same rules give the same page.
fn page_key(rules: &[Value]) -> String {
    let digest = Sha256::digest(Value::from(rules.to_vec()).to_string().as_bytes());
    digest[..6]
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// The first `src` entry of the rule that gives a usable face, or the reason of every entry.
fn load(
    face: &PlannedFace,
    read: &mut dyn FnMut(&str) -> Option<Arc<[u8]>>,
) -> Result<Rc<FaceFile>, Failure> {
    let mut reasons = face.skipped.clone();
    let mut gap = face.skipped_gap;
    for source in &face.sources {
        let loaded = match source {
            Source::Asset(asset) => asset_file(asset, read),
            Source::Local(name) => local_file(name),
        };
        match loaded {
            Ok(file) => return Ok(file),
            Err(failure) => {
                gap |= failure.gap;
                reasons.push(format!("{}: {}", source.label(), failure.reason));
            }
        }
    }
    Err(Failure {
        reason: reasons.join("; "),
        gap,
    })
}

fn asset_file(
    asset: &str,
    read: &mut dyn FnMut(&str) -> Option<Arc<[u8]>>,
) -> Result<Rc<FaceFile>, Failure> {
    if let Some(file) = FILES.with(|files| files.borrow().get(asset).and_then(Weak::upgrade)) {
        return Ok(file);
    }
    let bytes = PROVIDED
        .with(|provided| provided.borrow().get(asset).cloned())
        .or_else(|| read(asset))
        .ok_or_else(|| Failure {
            reason: "the archive has no bytes for the file".to_owned(),
            gap: true,
        })?;
    let file = Rc::new(
        FaceFile::read(&bytes, font_files::Origin::Download)
            .map_err(|reason| Failure { reason, gap: false })?,
    );
    FILES.with(|files| {
        files
            .borrow_mut()
            .insert(asset.to_owned(), Rc::downgrade(&file))
    });
    Ok(file)
}

/// An installed face named by `local()`. In the browser viewer this is a gap: Chrome reads the
/// fonts of the machine it runs on.
fn local_file(name: &str) -> Result<Rc<FaceFile>, Failure> {
    let bytes = crate::installed_fonts::face_named(name).map_err(|reason| Failure {
        reason,
        gap: cfg!(target_family = "wasm"),
    })?;
    FaceFile::read(&bytes, font_files::Origin::Installed)
        .map(Rc::new)
        .map_err(|reason| Failure { reason, gap: false })
}

/// The GPUI family of `file` prepared with `changes`, registered on first use.
pub(crate) fn prepared(
    system: &TextSystem,
    file: &FaceFile,
    changes: &FaceChanges,
) -> Result<String, String> {
    let key = format!("{}/{changes:?}", file.id);
    if let Some(known) = PREPARED.with(|prepared| prepared.borrow().get(&key).cloned()) {
        return known;
    }
    let result = font_files::prepare(&file.bytes, changes).and_then(|face| {
        let size = face.bytes.len();
        if let Some(formulas) = FormulaFace::read(&face.bytes, 0) {
            FORMULAS.with(|known| {
                (known.borrow_mut()).insert(face.family.clone(), Rc::new(formulas));
            });
        }
        let file: Arc<[u8]> = Arc::from(face.bytes.as_slice());
        system
            .add_fonts(vec![Cow::Owned(face.bytes)])
            .map_err(|error| format!("the text system did not take the face: {error}"))?;
        keep_file(&face.family, file);
        REGISTERED.with(|registered| registered.set(registered.get() + size));
        Ok(face.family)
    });
    PREPARED.with(|prepared| prepared.borrow_mut().insert(key, result.clone()));
    result
}

/// Whether the glyphs of a font file are outlines filled with the text colour.
fn has_one_colour(file: &[u8]) -> bool {
    ttf_parser::Face::parse(file, 0).is_ok_and(|face| {
        [b"COLR", b"SVG ", b"sbix", b"CBDT"].into_iter().all(|tag| {
            face.raw_face()
                .table(ttf_parser::Tag::from_bytes(tag))
                .is_none()
        })
    })
}

/// Remembers the file of a prepared face whose glyphs are outlines.
fn keep_file(family: &str, file: Arc<[u8]>) {
    if has_one_colour(&file) {
        PREPARED_FILES.with(|files| files.borrow_mut().push((family.to_owned(), file)));
    } else if let Some(layers) = layer_membership(&file) {
        COLOUR_LAYERS.with(|known| known.borrow_mut().insert(family.to_owned(), layers));
    }
}

/// A plain outline in a layered face takes the text colour. Other picture
/// formats and paint graphs stay with the platform text system.
fn layer_membership(file: &[u8]) -> Option<Rc<[bool]>> {
    let face = ttf_parser::Face::parse(file, 0).ok()?;
    let table = |tag| face.raw_face().table(ttf_parser::Tag::from_bytes(tag));
    if table(b"COLR")?.get(..2)? != [0, 0]
        || [b"SVG ", b"sbix", b"CBDT"]
            .iter()
            .any(|tag| table(tag).is_some())
    {
        return None;
    }
    let layers = face.tables().colr?;
    Some(
        (0..face.number_of_glyphs())
            .map(|id| layers.contains(ttf_parser::GlyphId(id)))
            .collect(),
    )
}

pub(crate) fn colour_layers(family: &str) -> Option<Rc<[bool]>> {
    COLOUR_LAYERS.with(|known| known.borrow().get(family).cloned())
}

/// The place of the prepared face with the family name `family`, whose glyphs are outlines.
pub(crate) fn prepared_face(family: &str) -> Option<usize> {
    PREPARED_FILES.with(|files| files.borrow().iter().position(|(name, _)| name == family))
}

/// The font file of the prepared face at a place [`prepared_face`] gave.
pub(crate) fn prepared_file(at: usize) -> Option<Arc<[u8]>> {
    PREPARED_FILES.with(|files| files.borrow().get(at).map(|(_, file)| file.clone()))
}

/// The formula tables of the prepared face with the family name `family`.
pub(crate) fn formula_face(family: &str) -> Option<Rc<FormulaFace>> {
    FORMULAS.with(|known| known.borrow().get(family).cloned())
}

/// The bytes of every face prepared for the text system so far.
pub(crate) fn registered_bytes() -> usize {
    REGISTERED.with(Cell::get)
}

impl Source {
    fn label(&self) -> String {
        match self {
            Source::Asset(asset) => asset.clone(),
            Source::Local(name) => format!("local(\"{name}\")"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::font_files::tests::fixture;
    use serde_json::json;

    #[test]
    fn the_file_of_a_prepared_face_is_known_unless_its_glyphs_are_coloured() {
        let kept = |family: &str, name: &str| {
            let file = FaceFile::read(&fixture(name), font_files::Origin::Download).expect("face");
            let bytes: Arc<[u8]> = Arc::from(&file.bytes[..]);
            keep_file(family, bytes.clone());
            prepared_face(family).and_then(prepared_file) == Some(bytes)
        };
        assert!(kept("kept-sans", "DuiTestSans-Regular.woff2"));
        assert!(!kept("kept-colour", "DuiTestColor-COLRv0.ttf"));
        assert!(prepared_face("never-prepared").is_none());
    }

    #[test]
    fn a_plain_glyph_in_a_layered_face_uses_the_text_colour() {
        let file = fixture("DuiTestColor-COLRv0.ttf");
        let face = ttf_parser::Face::parse(&file, 0).expect("face");
        let layers = layer_membership(&file).expect("COLR v0");
        let layered = |c| layers[usize::from(face.glyph_index(c).expect("test glyph").0)];
        assert!(layered('A'));
        assert!(!layered(' '));
        assert!(layer_membership(&fixture("DuiTestColor-COLRv1.ttf")).is_none());
    }

    #[test]
    fn only_colour_glyphs_of_colr_version_1_are_a_limit() {
        let limit = |name: &str| {
            FaceFile::read(&fixture(name), font_files::Origin::Download)
                .expect("face")
                .limit
        };
        assert_eq!(limit("DuiTestColor-COLRv1.ttf"), Some(COLR_V1));
        assert_eq!(limit("DuiTestColor-COLRv0.ttf"), None);
        assert_eq!(limit("DuiTestSans-Regular.woff2"), None);
    }

    fn document(names: &[&str]) -> Value {
        let faces = names.iter().map(|name| {
            json!({
                "family": name, "screenEvidence": {"status": "applies"},
                "sources": [{"kind": "asset", "asset": asset(name)}],
            })
        });
        json!({"documentStyle": {"fontFaces": faces.collect::<Vec<_>>()}})
    }

    fn asset(name: &str) -> String {
        format!("asset-{:x}.ttf", Sha256::digest(fixture(name)))
    }

    fn give(name: &str) -> bool {
        provide(asset(name), fixture(name).into())
    }

    fn loaded(page: &Page) -> Vec<bool> {
        let faces = page.families.iter().flat_map(|family| &family.faces);
        faces.map(|face| face.file.is_ok()).collect()
    }

    #[test]
    fn a_drawn_page_keeps_its_fonts_while_the_next_picture_brings_them_again() {
        assert!(give("DuiTestTall.ttf"));
        let drawn = page(&document(&["DuiTestTall.ttf"]), &mut |_| None).expect("page");
        assert!(!give("DuiTestTall.ttf"), "nothing new");
        assert!(find(&drawn.key).is_some_and(|found| Rc::ptr_eq(&found, &drawn)));
        // A file of another page.
        assert!(give("DuiTestDigits.ttf"));
        assert!(find(&drawn.key).is_some_and(|found| Rc::ptr_eq(&found, &drawn)));
    }

    #[test]
    fn a_page_that_lacked_a_file_is_read_again_when_a_file_came() {
        let model = document(&["DuiTestTall.ttf", "DuiTestDigits.ttf"]);
        give("DuiTestTall.ttf");
        let before = page(&model, &mut |_| None).expect("page");
        assert_eq!(loaded(&before), [true, false]);
        let same = page(&model, &mut |_| None).expect("page");
        assert!(Rc::ptr_eq(&before, &same), "no file came");
        give("DuiTestDigits.ttf");
        assert!(find(&before.key).is_some(), "it is still drawn");
        let after = page(&model, &mut |_| None).expect("page");
        assert_eq!(loaded(&after), [true, true]);
    }
}
