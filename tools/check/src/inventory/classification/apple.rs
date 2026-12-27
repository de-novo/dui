use super::{Decision, Declaration, Role, decide, surface};

pub(super) fn member(d: &Declaration) -> Decision {
    let Some((owner, member)) = d.path.rsplit_once('.') else {
        return decide(Role::Unclassified, "missing-apple-owner");
    };
    if d.kind == "swift.method"
        && owner == "SwiftUICore.View"
        && d.attributes["owners"].as_array().is_some_and(|rels| {
            rels.iter()
                .any(|r| r[0] == "memberOf" && r[1] == "s:7SwiftUI4ViewP")
        })
        && d.attributes["returns"].as_array().is_some_and(|types| {
            matches!(types.as_slice(), [ty] if ty["id"] == "s:7SwiftUI4ViewP" && ty["name"] == "View")
        })
        && let Some((name, _)) = member.split_once('(')
        && matches!(
            name,
            "background"
                | "overlay"
                | "border"
                | "opacity"
                | "mask"
                | "clipShape"
                | "clipped"
                | "foregroundColor"
                | "foregroundStyle"
                | "backgroundStyle"
                | "padding"
                | "frame"
                | "position"
                | "offset"
                | "alignmentGuide"
                | "layoutPriority"
                | "aspectRatio"
                | "fixedSize"
                | "scaledToFit"
                | "scaledToFill"
                | "scaleEffect"
                | "rotationEffect"
                | "rotation3DEffect"
                | "transformEffect"
                | "zIndex"
                | "shadow"
                | "blur"
                | "saturation"
                | "colorMultiply"
                | "colorInvert"
                | "grayscale"
                | "contrast"
                | "hueRotation"
                | "brightness"
                | "blendMode"
                | "compositingGroup"
                | "drawingGroup"
                | "luminanceToAlpha"
                | "font"
                | "fontWeight"
                | "fontWidth"
                | "fontDesign"
                | "italic"
                | "bold"
                | "kerning"
                | "tracking"
                | "lineSpacing"
                | "lineLimit"
                | "multilineTextAlignment"
                | "truncationMode"
                | "minimumScaleFactor"
                | "textCase"
                | "underline"
                | "strikethrough"
                | "transition"
                | "animation"
                | "contentTransition"
                | "hidden"
        )
    {
        return surface("swiftui-view", "protocol-presentation-modifier");
    }
    if d.kind != "swift.property" {
        return decide(Role::Unclassified, "swift-call-effect-not-reviewed");
    }
    match (owner, member) {
        (
            "UIKit.UIView",
            "alpha"
            | "anchorPoint"
            | "autoresizingMask"
            | "autoresizesSubviews"
            | "backgroundColor"
            | "bounds"
            | "center"
            | "clipsToBounds"
            | "contentMode"
            | "contentScaleFactor"
            | "cornerConfiguration"
            | "directionalLayoutMargins"
            | "focusEffect"
            | "frame"
            | "hoverStyle"
            | "insetsLayoutMarginsFromSafeArea"
            | "isHidden"
            | "layoutMargins"
            | "mask"
            | "maximumContentSizeCategory"
            | "minimumContentSizeCategory"
            | "motionEffects"
            | "overrideUserInterfaceStyle"
            | "preservesSuperviewLayoutMargins"
            | "semanticContentAttribute"
            | "tintColor"
            | "tintAdjustmentMode"
            | "transform"
            | "transform3D",
        ) => surface("uikit-view", "view-layout-or-appearance"),
        (
            "AppKit.NSView",
            "alphaValue"
            | "autoresizesSubviews"
            | "autoresizingMask"
            | "bounds"
            | "boundsRotation"
            | "clipsToBounds"
            | "backgroundFilters"
            | "compositingFilter"
            | "contentFilters"
            | "frame"
            | "frameCenterRotation"
            | "frameRotation"
            | "isHidden"
            | "layerContentsPlacement"
            | "shadow"
            | "additionalSafeAreaInsets"
            | "userInterfaceLayoutDirection",
        ) => surface("appkit-view", "view-layout-or-appearance"),
        (
            "UIKit.UILabel" | "AppKit.NSTextField",
            "adjustsFontSizeToFitWidth"
            | "allowsDefaultTighteningForTruncation"
            | "backgroundColor"
            | "baselineAdjustment"
            | "bezelStyle"
            | "drawsBackground"
            | "font"
            | "highlightedTextColor"
            | "isBezeled"
            | "isBordered"
            | "lineBreakMode"
            | "lineBreakStrategy"
            | "maximumNumberOfLines"
            | "minimumScaleFactor"
            | "numberOfLines"
            | "preferredMaxLayoutWidth"
            | "shadowColor"
            | "shadowOffset"
            | "textAlignment"
            | "textColor",
        ) => surface("apple-text", "control-text-or-chrome"),
        (
            "QuartzCore.CALayer",
            "maskedCorners"
            | "cornerCurve"
            | "allowsEdgeAntialiasing"
            | "allowsGroupOpacity"
            | "isDoubleSided"
            | "isGeometryFlipped"
            | "isHidden"
            | "masksToBounds"
            | "edgeAntialiasingMask"
            | "mask"
            | "magnificationFilter"
            | "minificationFilter"
            | "contentsGravity"
            | "sublayerTransform"
            | "transform"
            | "backgroundColor"
            | "borderColor"
            | "shadowColor"
            | "anchorPointZ"
            | "borderWidth"
            | "cornerRadius"
            | "shadowRadius"
            | "zPosition"
            | "shadowPath"
            | "anchorPoint"
            | "position"
            | "bounds"
            | "contentsCenter"
            | "contentsRect"
            | "frame"
            | "shadowOffset"
            | "minificationFilterBias"
            | "opacity"
            | "shadowOpacity"
            | "backgroundFilters"
            | "compositingFilter"
            | "filters"
            | "contentsScale",
        ) => surface("ca-layer", "layer-composition-or-appearance"),
        (
            "QuartzCore.CAShapeLayer",
            "fillRule" | "lineCap" | "lineJoin" | "fillColor" | "strokeColor" | "lineDashPhase"
            | "lineWidth" | "miterLimit" | "strokeEnd" | "strokeStart" | "path" | "lineDashPattern",
        )
        | (
            "QuartzCore.CAGradientLayer",
            "type" | "endPoint" | "startPoint" | "locations" | "colors",
        ) => surface("ca-paint", "shape-or-gradient"),
        ("QuartzCore.CAAnimation", "timingFunction" | "isRemovedOnCompletion")
        | ("QuartzCore.CATransition", "subtype" | "type" | "endProgress" | "startProgress") => {
            surface("ca-motion", "animation-timing-or-transition")
        }
        _ => decide(Role::Unclassified, "apple-member-effect-not-reviewed"),
    }
}
