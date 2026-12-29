//! Small reviewed sets for concrete SDK owners. Never extend the decision to an
//! unrelated type just because it provides a member with the same spelling.
use super::{Decision, Declaration, Role, decide, surface};

pub(super) fn property(d: &Declaration) -> Decision {
    let Some((owner, name)) = d.path.rsplit_once('.') else {
        return decide(Role::Unclassified, "missing-property-receiver");
    };
    match d.kind.as_str() {
        "gir-property" => gtk(d, owner, name),
        "qml-property" => qt(d, owner, name),
        "winui-property" => win(d, owner, name),
        _ => decide(Role::Unclassified, "unexpected-property-kind"),
    }
}

fn gtk(d: &Declaration, owner: &str, name: &str) -> Decision {
    if d.attributes["writable"] != "1" {
        return decide(Role::Unclassified, "inspect-read-only-or-nested-object");
    }
    match (owner, name) {
        (
            "Widget",
            "css-name" | "css-classes" | "name" | "sensitive" | "hexpand-set" | "vexpand-set",
        ) => decide(Role::Condition, "widget-style-or-layout-condition"),
        (
            "Widget",
            "width-request" | "height-request" | "margin-start" | "margin-end" | "margin-top"
            | "margin-bottom" | "halign" | "valign" | "hexpand" | "vexpand" | "cursor" | "visible"
            | "opacity" | "overflow" | "layout-manager",
        ) => surface("gtk-widget", "widget-layout-or-appearance"),
        ("TextTag", s) if s.ends_with("-set") => {
            decide(Role::Condition, "text-tag-property-participation")
        }
        ("TextTag", "name") => decide(Role::Excluded, "tag-identifier"),
        ("TextTag", "word" | "sentence") => decide(Role::Condition, "text-boundary"),
        (
            "TextTag",
            "allow-breaks"
            | "background"
            | "background-full-height"
            | "background-rgba"
            | "direction"
            | "fallback"
            | "family"
            | "font"
            | "font-desc"
            | "font-features"
            | "foreground"
            | "foreground-rgba"
            | "indent"
            | "insert-hyphens"
            | "invisible"
            | "justification"
            | "language"
            | "left-margin"
            | "letter-spacing"
            | "line-height"
            | "overline"
            | "overline-rgba"
            | "paragraph-background"
            | "paragraph-background-rgba"
            | "pixels-above-lines"
            | "pixels-below-lines"
            | "pixels-inside-wrap"
            | "right-margin"
            | "rise"
            | "scale"
            | "show-spaces"
            | "size"
            | "size-points"
            | "stretch"
            | "strikethrough"
            | "strikethrough-rgba"
            | "style"
            | "tabs"
            | "text-transform"
            | "underline"
            | "underline-rgba"
            | "variant"
            | "weight"
            | "wrap-mode",
        ) => surface("gtk-text", "text-tag-formatting"),
        (
            "TextView",
            "pixels-above-lines" | "pixels-below-lines" | "pixels-inside-wrap" | "left-margin"
            | "right-margin" | "top-margin" | "bottom-margin" | "indent" | "justification"
            | "monospace" | "tabs" | "wrap-mode" | "cursor-visible",
        ) => surface("gtk-text", "text-view-formatting"),
        (
            "Box" | "BoxLayout" | "CellAreaBox" | "IconView" | "Grid" | "GridLayout" | "FlowBox"
            | "Orientable" | "GridLayoutChild" | "CenterBox" | "CenterLayout",
            "spacing"
            | "column-spacing"
            | "row-spacing"
            | "baseline-position"
            | "homogeneous"
            | "row-homogeneous"
            | "column-homogeneous"
            | "orientation"
            | "row"
            | "column"
            | "row-span"
            | "column-span"
            | "max-children-per-line"
            | "min-children-per-line",
        ) => surface("gtk-layout", "container-or-child-geometry"),
        _ => decide(Role::Unclassified, "check-writable-property-screen-effect"),
    }
}

fn qt(d: &Declaration, owner: &str, name: &str) -> Decision {
    let receivers = d.attributes["receivers"].as_array();
    if receivers.is_none_or(Vec::is_empty) {
        return decide(
            Role::Unclassified,
            "check-grouped-attached-or-private-property",
        );
    }
    if owner == "QQuickItem" && receivers.is_some_and(|v| v.iter().any(|s| s == "QtQuick/Item")) {
        return match name {
            "layer" | "anchors" => decide(Role::Container, "item-grouped-property"),
            "state" | "enabled" | "focus" | "activeFocus" => decide(Role::Condition, "item-state"),
            "x" | "y" | "z" | "width" | "height" | "opacity" | "visible" | "palette"
            | "transitions" | "states" | "baselineOffset" | "clip" | "rotation" | "scale"
            | "transformOrigin" | "transform" | "smooth" | "antialiasing" | "implicitWidth"
            | "implicitHeight" => surface("qt-item", "item-geometry-or-paint"),
            _ => decide(Role::Unclassified, "item-member-not-reviewed"),
        };
    }
    decide(Role::Unclassified, "qml-effect-not-reviewed")
}

fn win(d: &Declaration, owner: &str, name: &str) -> Decision {
    if d.attributes["access"] != "get/set" {
        return decide(Role::Unclassified, "verify-access-and-screen-effect");
    }
    match (owner.strip_prefix("Microsoft.UI.Xaml.").unwrap_or(""), name) {
        (
            "UIElement",
            "CenterPoint"
            | "Clip"
            | "CompositeMode"
            | "HighContrastAdjustment"
            | "KeyTipHorizontalOffset"
            | "KeyTipVerticalOffset"
            | "KeyTipPlacementMode"
            | "Opacity"
            | "OpacityTransition"
            | "Projection"
            | "ProtectedCursor"
            | "RenderTransform"
            | "RenderTransformOrigin"
            | "Rotation"
            | "RotationAxis"
            | "RotationTransition"
            | "Scale"
            | "ScaleTransition"
            | "Shadow"
            | "Transform3D"
            | "TransformMatrix"
            | "Transitions"
            | "Translation"
            | "TranslationTransition"
            | "UseLayoutRounding"
            | "UseSystemFocusVisuals"
            | "Visibility",
        ) => surface("xaml-element", "element-rendering-or-motion"),
        (
            "FrameworkElement",
            "FlowDirection"
            | "FocusVisualMargin"
            | "FocusVisualPrimaryBrush"
            | "FocusVisualPrimaryThickness"
            | "FocusVisualSecondaryBrush"
            | "FocusVisualSecondaryThickness"
            | "Height"
            | "HorizontalAlignment"
            | "Margin"
            | "MaxHeight"
            | "MaxWidth"
            | "MinHeight"
            | "MinWidth"
            | "RequestedTheme"
            | "Style"
            | "VerticalAlignment"
            | "Width",
        ) => surface("xaml-element", "element-layout-or-theme"),
        (
            "Controls.Control" | "Controls.Border" | "Controls.TextBlock",
            "Background"
            | "BackgroundSizing"
            | "BackgroundTransition"
            | "BorderBrush"
            | "BorderThickness"
            | "CharacterSpacing"
            | "ChildTransitions"
            | "CornerRadius"
            | "FontFamily"
            | "FontSize"
            | "FontStretch"
            | "FontStyle"
            | "FontWeight"
            | "Foreground"
            | "HorizontalContentAlignment"
            | "HorizontalTextAlignment"
            | "IsColorFontEnabled"
            | "IsTextScaleFactorEnabled"
            | "LineHeight"
            | "LineStackingStrategy"
            | "MaxLines"
            | "Padding"
            | "SelectionHighlightColor"
            | "Template"
            | "TextAlignment"
            | "TextDecorations"
            | "TextLineBounds"
            | "TextReadingOrder"
            | "TextTrimming"
            | "TextWrapping"
            | "VerticalContentAlignment",
        ) => surface("xaml-control", "control-chrome-or-typography"),
        _ => decide(Role::Unclassified, "xaml-presentation-effect-not-reviewed"),
    }
}
