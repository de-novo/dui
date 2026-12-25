//! The background longhands that place and repeat a fill.

use dui_core::source_model as sm;

/// The layer geometry a separately declared background longhand sets.
#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum FillGeometry {
    Size,
    Position,
    PositionX,
    PositionY,
    Repeat,
    Origin,
    Clip,
    BlendMode,
}

impl FillGeometry {
    pub(super) const ALL: [Self; 8] = [
        Self::Size,
        Self::Position,
        Self::PositionX,
        Self::PositionY,
        Self::Repeat,
        Self::Origin,
        Self::Clip,
        Self::BlendMode,
    ];

    pub(super) fn css_property(self) -> &'static str {
        match self {
            Self::Size => "background-size",
            Self::Position => "background-position",
            Self::PositionX => "background-position-x",
            Self::PositionY => "background-position-y",
            Self::Repeat => "background-repeat",
            Self::Origin => "background-origin",
            Self::Clip => "background-clip",
            Self::BlendMode => "background-blend-mode",
        }
    }

    pub(super) fn initial(self) -> &'static str {
        match self {
            Self::Size => "auto",
            Self::Position => "0% 0%",
            Self::PositionX | Self::PositionY => "0%",
            Self::Repeat => "repeat",
            Self::Origin => "padding-box",
            Self::Clip => "border-box",
            Self::BlendMode => "normal",
        }
    }

    /// Whether a layer of an inline block says this geometry. The blend mode has its own rule.
    pub(super) fn is_declared(self, layer: &sm::FillLayer) -> bool {
        match self {
            Self::Size => layer.size.is_some(),
            Self::Position | Self::PositionX | Self::PositionY => layer.position.is_some(),
            Self::Repeat => layer.repeat.is_some(),
            Self::Origin => layer.origin.is_some(),
            Self::Clip => layer.clip.is_some(),
            Self::BlendMode => true,
        }
    }

    pub(super) fn apply(self, layers: &mut [sm::FillLayer], text: &str) -> Option<()> {
        use dui_css::fill;
        match self {
            Self::Size => fill::apply_size(layers, text),
            Self::Position => fill::apply_position(layers, text),
            Self::PositionX => fill::apply_position_axis(layers, text, true),
            Self::PositionY => fill::apply_position_axis(layers, text, false),
            Self::Repeat => fill::apply_repeat(layers, text),
            Self::Origin => fill::apply_origin(layers, text),
            Self::Clip => fill::apply_clip(layers, text),
            Self::BlendMode => fill::apply_blend_mode(layers, text),
        }
    }

    /// The same geometry out of an already composed shorthand, bottom layer first.
    pub(super) fn copy(self, layers: &mut [sm::FillLayer], from: &[sm::FillLayer]) {
        let count = layers.len();
        for (index, layer) in layers.iter_mut().enumerate() {
            // Both lists count from the top layer, and the shorter one repeats.
            let source = &from[from.len() - 1 - (count - 1 - index) % from.len()];
            match self {
                Self::Size => layer.size = source.size.clone(),
                Self::Position => layer.position = source.position.clone(),
                Self::PositionX | Self::PositionY => {
                    if let (Some(position), Some(source)) = (&mut layer.position, &source.position)
                    {
                        if self == Self::PositionX {
                            position.x = source.x.clone();
                        } else {
                            position.y = source.y.clone();
                        }
                    }
                }
                Self::Repeat => layer.repeat = source.repeat.clone(),
                Self::Origin => layer.origin = source.origin,
                Self::Clip => layer.clip = source.clip,
                Self::BlendMode => layer.blend_mode = source.blend_mode,
            }
        }
    }
}
