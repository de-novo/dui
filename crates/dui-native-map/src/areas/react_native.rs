use crate::foundation::register::Area;

mod values;

pub(super) static AREA: Area = Area {
    name: "react-native",
    kinds: values::KINDS,
    controls: &[],
    selectors: &[],
    groups: &[],
};
