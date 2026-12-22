//! The two axes of a query container and the scrollbar gutters that make them uncertain.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::engine) enum ContainerAxis {
    Inline,
    Block,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(in crate::engine) struct ScrollbarGutterRisk {
    pub(in crate::engine) inline: bool,
    pub(in crate::engine) block: bool,
}

impl ScrollbarGutterRisk {
    pub(in crate::engine) fn axis(self, axis: ContainerAxis) -> bool {
        match axis {
            ContainerAxis::Inline => self.inline,
            ContainerAxis::Block => self.block,
        }
    }
}
