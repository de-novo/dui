import Foundation
import SwiftUI
import UIKit


public struct RenderEnvironment {
    var viewportWidth: Double
    var viewportHeight: Double
    var fontScale: Double
    var colorScheme: String
    var colorSchemeUnproven: Bool
    var interaction: String?
    var motionTimeMs: Double
    var gestureProgress: Double
    var scrollProgress: Double

    init(
        viewportWidth: Double = 390,
        viewportHeight: Double = 844,
        fontScale: Double = 1,
        colorScheme: String = "light",
        colorSchemeUnproven: Bool = false,
        interaction: String? = nil,
        motionTimeMs: Double = 0,
        gestureProgress: Double = 0,
        scrollProgress: Double = 0
    ) {
        self.viewportWidth = viewportWidth
        self.viewportHeight = viewportHeight
        self.fontScale = fontScale
        self.colorScheme = colorScheme
        self.colorSchemeUnproven = colorSchemeUnproven
        self.interaction = interaction
        self.motionTimeMs = motionTimeMs
        self.gestureProgress = gestureProgress
        self.scrollProgress = scrollProgress
    }
}

extension RenderEnvironment: Decodable {
    enum CodingKeys: String, CodingKey {
        case viewportWidth, viewportHeight, fontScale, colorScheme, interaction, motionTimeMs, gestureProgress, scrollProgress
    }

    public init(from decoder: Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        self.init(
            viewportWidth: try container.decodeIfPresent(Double.self, forKey: .viewportWidth) ?? 390,
            viewportHeight: try container.decodeIfPresent(Double.self, forKey: .viewportHeight) ?? 844,
            fontScale: try container.decodeIfPresent(Double.self, forKey: .fontScale) ?? 1,
            colorScheme: try container.decodeIfPresent(String.self, forKey: .colorScheme) ?? "light",
            interaction: try container.decodeIfPresent(String.self, forKey: .interaction),
            motionTimeMs: try container.decodeIfPresent(Double.self, forKey: .motionTimeMs) ?? 0,
            gestureProgress: try container.decodeIfPresent(Double.self, forKey: .gestureProgress) ?? 0,
            scrollProgress: try container.decodeIfPresent(Double.self, forKey: .scrollProgress) ?? 0
        )
    }
}

struct RenderEnvironmentInput: Decodable {
    let viewportWidth: Double?
    let viewportHeight: Double?
    let fontScale: Double?
    let colorScheme: String?
    let interaction: String?
    let motionTimeMs: Double?
    let gestureProgress: Double?
    let scrollProgress: Double?
}

struct RenderControl: Decodable {
    let cell: String
    let fixture: String
    let nonce: Int
    let environment: RenderEnvironmentInput?
    let unresolvedLabels: Bool?
    let frameExport: Bool?
    let layoutTree: String?
    let glyphCoverageProbe: Bool?
}

struct RenderIssue: Equatable {
    var property: String
    var text: String
    var reason: String
    var unrenderable: Bool

    var detail: String {
        let prefix = unrenderable ? "unrenderable" : "unresolved"
        return "\(prefix): \(property): \(text) - \(reason)"
    }
}

struct SwiftUIResolvedStyle {
    var values: [String: StyleValue] = [:]
    var issues: [RenderIssue] = []
    /// Properties won by a declaration on this element. Inherited values are present in
    /// `values` but are not declarations, which lets user-agent rules apply underneath them.
    var declared: Set<String> = []

    func keyword(_ property: String, default fallback: String) -> String {
        if case .keyword(let value) = values[property] { return value }
        return fallback
    }

    func optionalKeyword(_ property: String) -> String? {
        if case .keyword(let value) = values[property] { return value }
        return nil
    }

    func number(_ property: String, default fallback: Double) -> Double {
        if case .number(let value) = values[property] { return value }
        return fallback
    }

    func color(_ property: String) -> RGBAColor? {
        if case .color(let value) = values[property] { return RGBAColor(hex: value) }
        return nil
    }

    func has(_ property: String) -> Bool { values[property] != nil }

    var withoutIssues: SwiftUIResolvedStyle {
        SwiftUIResolvedStyle(values: values, issues: [], declared: declared)
    }
}


/// Encoded user-agent defaults, limited to WHATWG HTML Rendering §15.3.4 for links:
/// `:link { color: LinkText }` and `:any-link { text-decoration: underline }`. The
/// light-scheme LinkText used by the web reference is `#0000ee`. These are cascade values:
/// a resolved author declaration (including `inherit`) wins, while an unresolved one does not.
func swiftUIApplyUserAgentDefaults(style input: SwiftUIResolvedStyle, tag: String, role: String?) -> SwiftUIResolvedStyle {
    guard role == "link" || tag.lowercased() == "a" else { return input }
    var style = input
    if !style.declared.contains("color") {
        style.values["color"] = .color("#0000ee")
    }
    if !style.declared.contains("textDecorationLine") {
        style.values["textDecorationLine"] = .keyword("underline")
    }
    return style
}

func swiftUIAnnotateDecorationDetailsUnsupported(style input: SwiftUIResolvedStyle) -> SwiftUIResolvedStyle {
    let lines = Set((input.optionalKeyword("textDecorationLine") ?? "").split(whereSeparator: { $0.isWhitespace }).map(String.init))
    let anyLine = !lines.isDisjoint(with: ["underline", "overline", "line-through"])
    let underline = lines.contains("underline")
    let underlineOrOverline = underline || lines.contains("overline")
    let reasons: [(String, Bool, String)] = [
        ("textDecorationColor", anyLine, "the modeled decoration color mapping is not implemented in the iOS text renderer"),
        ("textDecorationStyle", anyLine, "the modeled decoration stroke-pattern mapping is not implemented in the iOS text renderer"),
        ("textDecorationThickness", anyLine, "the modeled decoration thickness mapping is not implemented in the iOS text renderer"),
        ("textUnderlineOffset", underline, "the iOS text attribute model used by this renderer has no underline offset control"),
        ("textUnderlinePosition", underline, "the iOS text attribute model used by this renderer has no underline position control"),
        ("textDecorationSkipInk", underlineOrOverline, "the iOS text attribute model used by this renderer has no skip-ink control"),
    ]
    var style = input
    for (property, relevant, reason) in reasons where relevant && style.has(property) {
        if !style.issues.contains(where: { $0.property == property && $0.text == property && $0.unrenderable }) {
            style.issues.append(RenderIssue(property: property, text: property, reason: reason, unrenderable: true))
        }
    }
    return style
}

let swiftUISecondaryJustifyItemsSupported: Set<String> = ["start", "center", "end", "stretch"]
let swiftUISecondaryJustifySelfSupported: Set<String> = ["auto", "start", "center", "end", "stretch"]
let swiftUISecondaryAlignSelfSupported: Set<String> = ["auto", "start", "center", "end", "stretch"]
let swiftUISecondaryAlignContentSupported: Set<String> = [
    "start", "center", "end", "stretch", "spaceBetween", "spaceAround", "spaceEvenly",
]

private func swiftUIAlignmentValueText(_ value: StyleValue) -> String {
    switch value {
    case .keyword(let keyword): return keyword
    case .number(let number): return String(number)
    case .length(let length): return "\(length.value)\(length.unit)"
    case .color(let color): return color
    case .clamp: return "clamp"
    case .tracks: return "tracks"
    case .transforms: return "transforms"
    case .fillLayers: return "fillLayers"
    case .token(let token, _): return token
    case .unresolved(let text, _, _): return text
    }
}

func swiftUIAnnotateSecondaryAlignmentUnsupported(
    style input: SwiftUIResolvedStyle,
    direction: String?,
    sharedLayout: Bool
) -> SwiftUIResolvedStyle {
    var style = input
    func add(_ property: String, _ text: String, _ reason: String) {
        if !style.issues.contains(where: { $0.property == property && $0.text == text && $0.unrenderable }) {
            style.issues.append(RenderIssue(property: property, text: text, reason: reason, unrenderable: true))
        }
    }

    if let value = style.values["justifyItems"] {
        if case .keyword(let keyword) = value {
            if keyword == "baseline" {
                add(
                    "justifyItems",
                    keyword,
                    sharedLayout
                        ? "inline-axis baseline alignment is not supported by dui-layout or iOS"
                        : "SwiftUI grid-cell alignment has no inline baseline sharing"
                )
            } else if !swiftUISecondaryJustifyItemsSupported.contains(keyword) {
                add("justifyItems", keyword, "unknown inline-alignment keyword")
            } else if !sharedLayout, direction != "grid" {
                add("justifyItems", keyword, "SwiftUI native layout only supports justifyItems on grid containers")
            }
        } else {
            add("justifyItems", swiftUIAlignmentValueText(value), "unknown inline-alignment keyword")
        }
    }

    if let value = style.values["justifySelf"] {
        if case .keyword(let keyword) = value {
            if keyword == "baseline" {
                add(
                    "justifySelf",
                    keyword,
                    sharedLayout
                        ? "inline-axis baseline alignment is not supported by dui-layout or iOS"
                        : "SwiftUI grid-cell alignment has no inline baseline sharing"
                )
            } else if !swiftUISecondaryJustifySelfSupported.contains(keyword) {
                add("justifySelf", keyword, "unknown inline self-alignment keyword")
            }
        } else {
            add("justifySelf", swiftUIAlignmentValueText(value), "unknown inline self-alignment keyword")
        }
    }

    if let value = style.values["alignSelf"] {
        if case .keyword(let keyword) = value {
            if keyword == "baseline" {
                add(
                    "alignSelf",
                    keyword,
                    sharedLayout
                        ? "cross-axis baseline alignment is not proven in the iOS renderer"
                        : "SwiftUI custom flex layout has no shared cross-axis baseline placement"
                )
            } else if !swiftUISecondaryAlignSelfSupported.contains(keyword) {
                add("alignSelf", keyword, "unknown cross self-alignment keyword")
            }
        } else {
            add("alignSelf", swiftUIAlignmentValueText(value), "unknown cross self-alignment keyword")
        }
    }

    if let value = style.values["alignContent"] {
        if case .keyword(let keyword) = value {
            if keyword == "baseline" {
                add(
                    "alignContent",
                    keyword,
                    sharedLayout
                        ? "line baseline distribution is not supported by dui-layout or iOS"
                        : "SwiftUI custom flex line distribution has no baseline line alignment"
                )
            } else if !swiftUISecondaryAlignContentSupported.contains(keyword) {
                add("alignContent", keyword, "unknown line-distribution alignment keyword")
            } else if !sharedLayout, direction != "row" && direction != "column" {
                add("alignContent", keyword, "SwiftUI native layout only supports alignContent on flex containers")
            }
        } else {
            add("alignContent", swiftUIAlignmentValueText(value), "unknown line-distribution alignment keyword")
        }
    }

    return style
}

enum SwiftUILengthAxis {
    case horizontal
    case vertical
    case font
}

struct SwiftUIStyleResolver {
    let environment: RenderEnvironment
    let tokens: [String: DesignToken]
    let rootFontSize: Double

    init(model: SourceModel, environment: RenderEnvironment, rootFontSize: Double = 16) {
        self.environment = environment
        var values: [String: DesignToken] = [:]
        for token in model.tokens { values[token.id] = token }
        tokens = values
        self.rootFontSize = rootFontSize
    }

    init(environment: RenderEnvironment, tokens: [String: DesignToken], rootFontSize: Double) {
        self.environment = environment
        self.tokens = tokens
        self.rootFontSize = rootFontSize
    }

    func withRootFontSize(_ size: Double) -> SwiftUIStyleResolver {
        SwiftUIStyleResolver(environment: environment, tokens: tokens, rootFontSize: size)
    }

    static let inheritedProperties: Set<String> = [
        "borderCollapse", "color", "fontFamily", "fontSize", "fontStyle", "fontWeight",
        "letterSpacing", "lineHeight", "lineSpacing", "textAlign", "textDecorationLine",
        "textTransform", "textUnderlineOffset", "textUnderlinePosition", "textDecorationSkipInk",
        "whiteSpace", "writingDirection", "fontOpticalSize",
    ]

    func resolvedStyle(
        declarations: [StyleDeclaration],
        unresolvedStyle: [UnresolvedStyle] = [],
        parent: SwiftUIResolvedStyle
    ) -> SwiftUIResolvedStyle {
        var result = SwiftUIResolvedStyle()
        for property in Self.inheritedProperties {
            if let value = parent.values[property] { result.values[property] = value }
        }
        for declaration in declarations {
            if let condition = declaration.when, !conditionHolds(condition) { continue }
            switch resolveValue(declaration.value, property: declaration.property, parent: parent) {
            case .value(let value):
                result.values[declaration.property] = value
                result.declared.insert(declaration.property)
            case .unresolved(let issue):
                result.issues.append(issue)
            }
        }
        for entry in unresolvedStyle {
            result.issues.append(RenderIssue(
                property: "unmappedStyle",
                text: entry.text,
                reason: entry.reason,
                unrenderable: false
            ))
        }
        return result
    }

    func documentStyle(_ element: DocumentElementStyle?) -> SwiftUIResolvedStyle {
        resolvedStyle(declarations: element?.style ?? [], parent: SwiftUIResolvedStyle())
    }

    enum ValueResolution {
        case value(StyleValue)
        case unresolved(RenderIssue)
    }

    private func resolveValue(
        _ value: StyleValue,
        property: String,
        parent: SwiftUIResolvedStyle,
        depth: Int = 0
    ) -> ValueResolution {
        switch value {
        case .unresolved(let text, let reason, _):
            return .unresolved(RenderIssue(property: property, text: text, reason: reason, unrenderable: false))
        case .token(let token, let inlineResolved):
            guard depth < 8 else {
                return .unresolved(RenderIssue(property: property, text: token, reason: "token recursion", unrenderable: false))
            }
            var nested = inlineResolved
            if nested == nil, let record = tokens[token] {
                nested = record.modes[environment.colorScheme] ?? record.value
            }
            guard let nested else {
                return .unresolved(RenderIssue(property: property, text: token, reason: "missing token", unrenderable: false))
            }
            return resolveValue(nested, property: property, parent: parent, depth: depth + 1)
        case .keyword(let keyword) where keyword == "inherit":
            guard let inherited = parent.values[property] else {
                return .unresolved(RenderIssue(property: property, text: "inherit", reason: "no inherited value", unrenderable: false))
            }
            return .value(inherited)
        default:
            return .value(value)
        }
    }

    func conditionHolds(_ condition: Condition) -> Bool {
        if let minWidth = condition.minWidth,
           resolveLength(minWidth, axis: .horizontal, fontSize: rootFontSize, containerWidth: environment.viewportWidth, containerHeight: environment.viewportHeight) > environment.viewportWidth {
            return false
        }
        if let maxWidth = condition.maxWidth,
           resolveLength(maxWidth, axis: .horizontal, fontSize: rootFontSize, containerWidth: environment.viewportWidth, containerHeight: environment.viewportHeight) < environment.viewportWidth {
            return false
        }
        if let interaction = condition.interaction, interaction != environment.interaction { return false }
        if let colorScheme = condition.colorScheme, colorScheme != environment.colorScheme { return false }
        if let expr = condition.expr {
            guard let value = evaluate(expr) else { return false }
            if let equals = condition.equals { return value == equals }
            return value.truthy
        }
        return true
    }

    func evaluate(_ expr: Expr) -> JSONValue? {
        switch expr {
        case .literal(let value): return value
        case .viewportMatches(let minWidth, let maxWidth):
            if let minWidth,
               resolveLength(minWidth, axis: .horizontal, fontSize: rootFontSize, containerWidth: environment.viewportWidth, containerHeight: environment.viewportHeight) > environment.viewportWidth {
                return .bool(false)
            }
            if let maxWidth,
               resolveLength(maxWidth, axis: .horizontal, fontSize: rootFontSize, containerWidth: environment.viewportWidth, containerHeight: environment.viewportHeight) < environment.viewportWidth {
                return .bool(false)
            }
            return .bool(true)
        case .unary(let operatorName, let nested):
            guard let value = evaluate(nested) else { return nil }
            switch operatorName {
            case "!": return .bool(!value.truthy)
            case "-":
                if case .number(let number) = value { return .number(-number) }
                return nil
            case "+":
                if case .number(let number) = value { return .number(number) }
                return nil
            default: return nil
            }
        case .binary(let operatorName, let left, let right):
            if operatorName == "&&" {
                guard let l = evaluate(left), l.truthy else { return .bool(false) }
                return evaluate(right)
            }
            if operatorName == "||" {
                if let l = evaluate(left), l.truthy { return l }
                return evaluate(right)
            }
            if operatorName == "??" {
                if let l = evaluate(left), l != .null { return l }
                return evaluate(right)
            }
            guard let l = evaluate(left), let r = evaluate(right) else { return nil }
            switch operatorName {
            case "===", "==": return .bool(l == r)
            case "!==", "!=": return .bool(l != r)
            case "+":
                if case .string(let ls) = l, case .string(let rs) = r { return .string(ls + rs) }
                if case .number(let ln) = l, case .number(let rn) = r { return .number(ln + rn) }
                return nil
            case "-", "*", "/", "%":
                guard case .number(let ln) = l, case .number(let rn) = r else { return nil }
                switch operatorName {
                case "-": return .number(ln - rn)
                case "*": return .number(ln * rn)
                case "/": return rn == 0 ? nil : .number(ln / rn)
                default: return rn == 0 ? nil : .number(ln.truncatingRemainder(dividingBy: rn))
                }
            case ">", ">=", "<", "<=":
                guard case .number(let ln) = l, case .number(let rn) = r else { return nil }
                switch operatorName {
                case ">": return .bool(ln > rn)
                case ">=": return .bool(ln >= rn)
                case "<": return .bool(ln < rn)
                default: return .bool(ln <= rn)
                }
            case "in":
                guard case .string(let key) = l, case .object(let object) = r else { return nil }
                return .bool(object[key] != nil)
            default: return nil
            }
        case .conditional(let condition, let consequent, let alternate):
            guard let conditionValue = evaluate(condition) else { return nil }
            return evaluate(conditionValue.truthy ? consequent : alternate)
        case .undefined: return .null
        case .opaque: return nil
        }
    }

    func resolveLength(
        _ length: Length,
        axis: SwiftUILengthAxis,
        fontSize: Double,
        containerWidth: Double,
        containerHeight: Double
    ) -> Double {
        switch length.unit {
        case "px", "pt", "dp": return length.value
        case "sp": return length.value * environment.fontScale
        case "rem": return length.value * rootFontSize
        case "em": return length.value * fontSize
        case "percent":
            switch axis {
            case .horizontal: return length.value * containerWidth / 100
            case .vertical: return length.value * containerHeight / 100
            case .font: return length.value * fontSize / 100
            }
        case "vw", "svw", "lvw", "dvw": return length.value * environment.viewportWidth / 100
        case "vh", "svh", "lvh", "dvh": return length.value * environment.viewportHeight / 100
        case "vmin": return length.value * min(environment.viewportWidth, environment.viewportHeight) / 100
        case "vmax": return length.value * max(environment.viewportWidth, environment.viewportHeight) / 100
        default: return length.value
        }
    }

    func scalar(
        _ value: StyleValue?,
        axis: SwiftUILengthAxis,
        fontSize: Double,
        containerWidth: Double,
        containerHeight: Double
    ) -> Double? {
        guard let value else { return nil }
        switch value {
        case .length(let length):
            return resolveLength(length, axis: axis, fontSize: fontSize, containerWidth: containerWidth, containerHeight: containerHeight)
        case .clamp(let minimum, let preferred, let maximum):
            let lo = resolveLength(minimum, axis: axis, fontSize: fontSize, containerWidth: containerWidth, containerHeight: containerHeight)
            let mid = resolveLength(preferred, axis: axis, fontSize: fontSize, containerWidth: containerWidth, containerHeight: containerHeight)
            let hi = resolveLength(maximum, axis: axis, fontSize: fontSize, containerWidth: containerWidth, containerHeight: containerHeight)
            return min(max(mid, lo), hi)
        default:
            return nil
        }
    }

    func lineHeight(_ value: StyleValue?, fontSize: Double, containerWidth: Double, containerHeight: Double) -> Double? {
        guard let value else { return nil }
        if case .number(let multiplier) = value { return multiplier * fontSize }
        return scalar(value, axis: .font, fontSize: fontSize, containerWidth: containerWidth, containerHeight: containerHeight)
    }
}

struct SwiftUIFontSpec {
    var font: Font
    var size: Double
    var weight: Double
    var italic: Bool
    var naturalLineHeight: Double
    var familyName: String?
}

func swiftUIWeight(_ value: Double) -> Font.Weight {
    switch value {
    case ..<150: return .ultraLight
    case ..<250: return .thin
    case ..<350: return .light
    case ..<450: return .regular
    case ..<550: return .medium
    case ..<650: return .semibold
    case ..<750: return .bold
    case ..<850: return .heavy
    default: return .black
    }
}

func swiftUIFontSpec(style: SwiftUIResolvedStyle, resolver: SwiftUIStyleResolver, containerWidth: Double, containerHeight: Double, parentFontSize: Double = 16) -> SwiftUIFontSpec {
    let size = resolver.scalar(style.values["fontSize"], axis: .font, fontSize: parentFontSize, containerWidth: containerWidth, containerHeight: containerHeight) ?? parentFontSize
    let weightValue = style.number("fontWeight", default: 400)
    let weight = swiftUIWeight(weightValue)
    var selectedFamily: String?
    var font: Font?
    if case .keyword(let list) = style.values["fontFamily"] {
        for raw in list.split(separator: ",") {
            let family = String(raw).trimmingCharacters(in: .whitespacesAndNewlines).trimmingCharacters(in: CharacterSet(charactersIn: "\"'"))
            let lowered = family.lowercased()
            if family.contains("/") || family.first?.isNumber == true || family.hasPrefix(".") { continue }
            if ["system", "system-ui", "sans-serif", "ui-sans-serif", "-apple-system", "blinkmacsystemfont"].contains(lowered) {
                font = .system(size: size, weight: weight)
                selectedFamily = family
                break
            }
            if ["monospace", "ui-monospace", "monospaced"].contains(lowered) {
                font = .system(size: size, weight: weight, design: .monospaced)
                selectedFamily = family
                break
            }
            if lowered == "serif" {
                font = .system(size: size, weight: weight, design: .serif)
                selectedFamily = family
                break
            }
            if !family.isEmpty {
                font = .custom(family, size: size).weight(weight)
                selectedFamily = family
                break
            }
        }
    }
    let finalFont = font ?? .system(size: size, weight: weight)
    let nsFont: UIFont
    if let selectedFamily,
       !["system", "system-ui", "sans-serif", "ui-sans-serif", "-apple-system", "blinkmacsystemfont", "monospace", "ui-monospace", "monospaced", "serif"].contains(selectedFamily.lowercased()),
       let custom = UIFont(name: selectedFamily, size: size) {
        nsFont = custom
    } else {
        nsFont = UIFont.systemFont(ofSize: size)
    }
    let natural = Double(nsFont.ascender - nsFont.descender + nsFont.leading)
    return SwiftUIFontSpec(
        font: finalFont,
        size: size,
        weight: weightValue,
        italic: style.keyword("fontStyle", default: "normal") == "italic",
        naturalLineHeight: max(size * 1.2, natural),
        familyName: selectedFamily
    )
}

func swiftUIColor(_ color: RGBAColor) -> Color {
    Color(.sRGB, red: color.red, green: color.green, blue: color.blue, opacity: color.alpha)
}

func transparent(_ color: RGBAColor?) -> Bool {
    guard let color else { return true }
    return color.alpha <= 0
}


func cubicBezierCurve(_ x1: Double, _ y1: Double, _ x2: Double, _ y2: Double, at x: Double) -> Double {
    if x <= 0 { return 0 }
    if x >= 1 { return 1 }
    func cubic(_ a: Double, _ b: Double, _ t: Double) -> Double {
        let inv = 1 - t
        return 3 * inv * inv * t * a + 3 * inv * t * t * b + t * t * t
    }
    var low = 0.0
    var high = 1.0
    var t = x
    for _ in 0..<32 {
        let estimate = cubic(x1, x2, t)
        if abs(estimate - x) < 0.000001 { break }
        if estimate < x { low = t } else { high = t }
        t = (low + high) / 2
    }
    return cubic(y1, y2, t)
}

func easingProgress(_ easing: MotionEasing, at progress: Double) -> Double {
    switch easing.kind {
    case "linear": return progress
    case "ease": return cubicBezierCurve(0.25, 0.1, 0.25, 1, at: progress)
    case "ease-in": return cubicBezierCurve(0.42, 0, 1, 1, at: progress)
    case "ease-out": return cubicBezierCurve(0, 0, 0.58, 1, at: progress)
    case "ease-in-out": return cubicBezierCurve(0.42, 0, 0.58, 1, at: progress)
    case "cubicBezier":
        let points = easing.points ?? [0.25, 0.1, 0.25, 1]
        return cubicBezierCurve(points[0], points[1], points[2], points[3], at: progress)
    default: return progress
    }
}

func interpolateNumber(_ from: Double, _ to: Double, progress: Double) -> Double {
    from + (to - from) * progress
}

func interpolateColor(_ from: RGBAColor, _ to: RGBAColor, progress: Double) -> RGBAColor {
    RGBAColor(
        red: interpolateNumber(from.red, to.red, progress: progress),
        green: interpolateNumber(from.green, to.green, progress: progress),
        blue: interpolateNumber(from.blue, to.blue, progress: progress),
        alpha: interpolateNumber(from.alpha, to.alpha, progress: progress)
    )
}

func interpolateStyleValue(_ from: StyleValue, _ to: StyleValue, progress: Double, resolver: SwiftUIStyleResolver, fontSize: Double) -> StyleValue? {
    switch (from, to) {
    case (.number(let a), .number(let b)):
        return .number(interpolateNumber(a, b, progress: progress))
    case (.color(let a), .color(let b)):
        guard let ca = RGBAColor(hex: a), let cb = RGBAColor(hex: b) else { return nil }
        let mixed = interpolateColor(ca, cb, progress: progress)
        func hex(_ value: Double) -> String { String(format: "%02x", max(0, min(255, Int((value * 255).rounded())))) }
        return .color("#\(hex(mixed.red))\(hex(mixed.green))\(hex(mixed.blue))")
    default:
        let width = resolver.environment.viewportWidth
        let height = resolver.environment.viewportHeight
        if let a = resolver.scalar(from, axis: .horizontal, fontSize: fontSize, containerWidth: width, containerHeight: height),
           let b = resolver.scalar(to, axis: .horizontal, fontSize: fontSize, containerWidth: width, containerHeight: height) {
            return .length(Length(value: interpolateNumber(a, b, progress: progress), unit: "px"))
        }
        return progress < 0.5 ? from : to
    }
}

func activeMotionValue(_ motion: Motion, resolver: SwiftUIStyleResolver, fontSize: Double) -> StyleValue? {
    if resolver.environment.interaction == "reduced", let reduced = motion.reducedMotion {
        if reduced.kind == "replacement" { return reduced.value }
        return nil
    }
    let duration = max(0.000001, motion.durationMs)
    let time = max(0, resolver.environment.motionTimeMs - (motion.delayMs ?? 0))
    var progress: Double
    switch motion.trigger.kind {
    case "gesture": progress = resolver.environment.gestureProgress
    case "scroll": progress = resolver.environment.scrollProgress
    default: progress = min(max(time / duration, 0), 1)
    }
    if motion.trigger.kind == "presence", motion.trigger.phase == "exit" {
        progress = 1 - progress
    }
    if motion.trigger.kind == "state", let condition = motion.trigger.condition, !resolver.conditionHolds(condition) {
        progress = 0
    }
    let eased = easingProgress(motion.easing, at: min(max(progress, 0), 1))
    return interpolateStyleValue(motion.from, motion.to, progress: eased, resolver: resolver, fontSize: fontSize)
}
