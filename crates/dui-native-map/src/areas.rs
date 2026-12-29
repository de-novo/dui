//! The one list of the areas of the converter. The foundation does not name them; the converter
//! is built from this list.

use crate::foundation::convert::{BuildError, Converter};
use crate::foundation::register::Area;
use crate::{drawing, foundation, inputs};

mod react_native;

pub static AREAS: &[&Area] = &[
    &foundation::AREA,
    &drawing::AREA,
    &inputs::AREA,
    &inputs::declarations::AREA,
    &crate::android::AREA,
    &react_native::AREA,
];

/// Build all readers and verify coverage of every kind named by the tables.
pub fn converter() -> Result<Converter, BuildError> {
    Converter::new(AREAS)
}
