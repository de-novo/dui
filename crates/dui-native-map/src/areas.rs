//! The one list of the areas of the converter. The foundation does not name them; the converter
//! is built from this list.

use crate::foundation::convert::{BuildError, Converter};
use crate::foundation::register::Area;
use crate::not_ported::NOT_PORTED;
use crate::{drawing, foundation, inputs};

pub static AREAS: &[&Area] = &[
    &foundation::AREA,
    &drawing::AREA,
    &inputs::AREA,
    &inputs::declarations::AREA,
    &crate::android::AREA,
];

/// The converter of every area, with the kinds not ported yet.
pub fn converter() -> Result<Converter, BuildError> {
    Converter::new(AREAS, NOT_PORTED)
}
