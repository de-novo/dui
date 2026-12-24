import AppKit
import DuiMacModel
import SwiftUI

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
        ("textDecorationColor", anyLine, "the modeled decoration color mapping is not implemented in the macOS text renderer"),
        ("textDecorationStyle", anyLine, "the modeled decoration stroke-pattern mapping is not implemented in the macOS text renderer"),
        ("textDecorationThickness", anyLine, "the modeled decoration thickness mapping is not implemented in the macOS text renderer"),
        ("textUnderlineOffset", underline, "the macOS text attribute model used by this renderer has no underline offset control"),
        ("textUnderlinePosition", underline, "the macOS text attribute model used by this renderer has no underline position control"),
        ("textDecorationSkipInk", underlineOrOverline, "the macOS text attribute model used by this renderer has no skip-ink control"),
    ]
    var style = input
    for (property, relevant, reason) in reasons where relevant && style.has(property) {
        if !style.issues.contains(where: { $0.property == property && $0.text == property && $0.unrenderable }) {
            style.issues.append(RenderIssue(property: property, text: property, reason: reason, unrenderable: true))
        }
    }
    return style
}

func swiftUIAnnotateSecondaryAlignmentUnsupported(
    style input: SwiftUIResolvedStyle,
    direction: String?,
    parentDirection: String? = nil,
    sharedLayout: Bool = false
) -> SwiftUIResolvedStyle {
    var style = input
    for issue in secondaryAlignmentIssues(
        values: style.values,
        direction: direction,
        parentDirection: parentDirection,
        sharedLayout: sharedLayout,
        rendererName: "SwiftUI"
    ) {
        if !style.issues.contains(where: { $0.property == issue.property && $0.text == issue.text && $0.unrenderable == issue.unrenderable }) {
            style.issues.append(RenderIssue(property: issue.property, text: issue.text, reason: issue.reason, unrenderable: issue.unrenderable))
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
    let nsFont: NSFont
    if let selectedFamily,
       !["system", "system-ui", "sans-serif", "ui-sans-serif", "-apple-system", "blinkmacsystemfont", "monospace", "ui-monospace", "monospaced", "serif"].contains(selectedFamily.lowercased()),
       let custom = NSFont(name: selectedFamily, size: size) {
        nsFont = custom
    } else {
        nsFont = NSFont.systemFont(ofSize: size)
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
