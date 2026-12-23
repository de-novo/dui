//! SVG and MathML: the namespaces and the names the standard adjusts in them.

use super::{HtmlAttribute, HtmlAttributeNamespace};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Namespace {
    Html,
    Svg,
    MathMl,
}

// HTML Standard §13.2.6.1, "adjust SVG attributes".
const SVG_ATTRIBUTE_ADJUSTMENTS: &[(&str, &str)] = &[
    ("attributename", "attributeName"),
    ("attributetype", "attributeType"),
    ("basefrequency", "baseFrequency"),
    ("baseprofile", "baseProfile"),
    ("calcmode", "calcMode"),
    ("clippathunits", "clipPathUnits"),
    ("diffuseconstant", "diffuseConstant"),
    ("edgemode", "edgeMode"),
    ("filterunits", "filterUnits"),
    ("glyphref", "glyphRef"),
    ("gradienttransform", "gradientTransform"),
    ("gradientunits", "gradientUnits"),
    ("kernelmatrix", "kernelMatrix"),
    ("kernelunitlength", "kernelUnitLength"),
    ("keypoints", "keyPoints"),
    ("keysplines", "keySplines"),
    ("keytimes", "keyTimes"),
    ("lengthadjust", "lengthAdjust"),
    ("limitingconeangle", "limitingConeAngle"),
    ("markerheight", "markerHeight"),
    ("markerunits", "markerUnits"),
    ("markerwidth", "markerWidth"),
    ("maskcontentunits", "maskContentUnits"),
    ("maskunits", "maskUnits"),
    ("numoctaves", "numOctaves"),
    ("pathlength", "pathLength"),
    ("patterncontentunits", "patternContentUnits"),
    ("patterntransform", "patternTransform"),
    ("patternunits", "patternUnits"),
    ("pointsatx", "pointsAtX"),
    ("pointsaty", "pointsAtY"),
    ("pointsatz", "pointsAtZ"),
    ("preservealpha", "preserveAlpha"),
    ("preserveaspectratio", "preserveAspectRatio"),
    ("primitiveunits", "primitiveUnits"),
    ("refx", "refX"),
    ("refy", "refY"),
    ("repeatcount", "repeatCount"),
    ("repeatdur", "repeatDur"),
    ("requiredextensions", "requiredExtensions"),
    ("requiredfeatures", "requiredFeatures"),
    ("specularconstant", "specularConstant"),
    ("specularexponent", "specularExponent"),
    ("spreadmethod", "spreadMethod"),
    ("startoffset", "startOffset"),
    ("stddeviation", "stdDeviation"),
    ("stitchtiles", "stitchTiles"),
    ("surfacescale", "surfaceScale"),
    ("systemlanguage", "systemLanguage"),
    ("tablevalues", "tableValues"),
    ("targetx", "targetX"),
    ("targety", "targetY"),
    ("textlength", "textLength"),
    ("viewbox", "viewBox"),
    ("viewtarget", "viewTarget"),
    ("xchannelselector", "xChannelSelector"),
    ("ychannelselector", "yChannelSelector"),
    ("zoomandpan", "zoomAndPan"),
];

// HTML Standard §13.2.6.1, "adjust foreign attributes".
const FOREIGN_ATTRIBUTE_ADJUSTMENTS: &[(
    &str,
    Option<&'static str>,
    &str,
    HtmlAttributeNamespace,
)] = &[
    (
        "xlink:actuate",
        Some("xlink"),
        "actuate",
        HtmlAttributeNamespace::XLink,
    ),
    (
        "xlink:arcrole",
        Some("xlink"),
        "arcrole",
        HtmlAttributeNamespace::XLink,
    ),
    (
        "xlink:href",
        Some("xlink"),
        "href",
        HtmlAttributeNamespace::XLink,
    ),
    (
        "xlink:role",
        Some("xlink"),
        "role",
        HtmlAttributeNamespace::XLink,
    ),
    (
        "xlink:show",
        Some("xlink"),
        "show",
        HtmlAttributeNamespace::XLink,
    ),
    (
        "xlink:title",
        Some("xlink"),
        "title",
        HtmlAttributeNamespace::XLink,
    ),
    (
        "xlink:type",
        Some("xlink"),
        "type",
        HtmlAttributeNamespace::XLink,
    ),
    ("xml:lang", Some("xml"), "lang", HtmlAttributeNamespace::Xml),
    (
        "xml:space",
        Some("xml"),
        "space",
        HtmlAttributeNamespace::Xml,
    ),
    ("xmlns", None, "xmlns", HtmlAttributeNamespace::Xmlns),
    (
        "xmlns:xlink",
        Some("xmlns"),
        "xlink",
        HtmlAttributeNamespace::Xmlns,
    ),
];

pub(super) fn adjust_foreign_attributes(attrs: &mut [HtmlAttribute], namespace: Namespace) {
    for attr in attrs {
        if namespace == Namespace::MathMl && attr.name == "definitionurl" {
            // HTML Standard §13.2.6.1, "adjust MathML attributes".
            attr.name = "definitionURL".into();
        }
        if namespace == Namespace::Svg
            && let Some((_, adjusted)) = SVG_ATTRIBUTE_ADJUSTMENTS
                .iter()
                .find(|(token_name, _)| *token_name == attr.name)
        {
            attr.name = (*adjusted).into();
        }
        if let Some((_, prefix, local_name, attribute_namespace)) = FOREIGN_ATTRIBUTE_ADJUSTMENTS
            .iter()
            .find(|(token_name, _, _, _)| *token_name == attr.name)
        {
            attr.name = (*local_name).into();
            attr.prefix = *prefix;
            attr.namespace = Some(*attribute_namespace);
        }
    }
}

// HTML Standard §13.2.6.1, SVG tag-name adjustment table used when a start tag appears in
// the SVG namespace.
const SVG_TAG_NAME_ADJUSTMENTS: &[(&str, &str)] = &[
    ("altglyph", "altGlyph"),
    ("altglyphdef", "altGlyphDef"),
    ("altglyphitem", "altGlyphItem"),
    ("animatecolor", "animateColor"),
    ("animatemotion", "animateMotion"),
    ("animatetransform", "animateTransform"),
    ("clippath", "clipPath"),
    ("feblend", "feBlend"),
    ("fecolormatrix", "feColorMatrix"),
    ("fecomponenttransfer", "feComponentTransfer"),
    ("fecomposite", "feComposite"),
    ("feconvolvematrix", "feConvolveMatrix"),
    ("fediffuselighting", "feDiffuseLighting"),
    ("fedisplacementmap", "feDisplacementMap"),
    ("fedistantlight", "feDistantLight"),
    ("fedropshadow", "feDropShadow"),
    ("feflood", "feFlood"),
    ("fefunca", "feFuncA"),
    ("fefuncb", "feFuncB"),
    ("fefuncg", "feFuncG"),
    ("fefuncr", "feFuncR"),
    ("fegaussianblur", "feGaussianBlur"),
    ("feimage", "feImage"),
    ("femerge", "feMerge"),
    ("femergenode", "feMergeNode"),
    ("femorphology", "feMorphology"),
    ("feoffset", "feOffset"),
    ("fepointlight", "fePointLight"),
    ("fespecularlighting", "feSpecularLighting"),
    ("fespotlight", "feSpotLight"),
    ("fetile", "feTile"),
    ("feturbulence", "feTurbulence"),
    ("foreignobject", "foreignObject"),
    ("glyphref", "glyphRef"),
    ("lineargradient", "linearGradient"),
    ("radialgradient", "radialGradient"),
    ("textpath", "textPath"),
];

pub(super) fn adjust_svg_tag_name(tag: &mut String, namespace: Namespace) {
    if namespace == Namespace::Svg
        && let Some((_, adjusted)) = SVG_TAG_NAME_ADJUSTMENTS
            .iter()
            .find(|(token_name, _)| *token_name == tag)
    {
        *tag = (*adjusted).into();
    }
}
