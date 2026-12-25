//! Drawing: paths, shapes, gradients and outlines, on which the other areas lean. Its kinds move
//! here from the not-ported list as they are ported.

use crate::foundation::register::Area;

pub static AREA: Area = Area {
    name: "drawing",
    kinds: &[],
    groups: &[],
    controls: &[],
};
