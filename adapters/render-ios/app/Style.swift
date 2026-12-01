import Foundation
import CoreGraphics
import UIKit

struct RenderEnvironment: Decodable {
    var fontScale: Double?
    var colorScheme: String?
    var interaction: String?
    var scrollX: Double?
    var scrollY: Double?
    var motionTimeMs: Double?
    var presence: String?
    var gestureProgress: Double?
    var scrollProgress: Double?
    var viewportWidth: Double?
    var viewportHeight: Double?

    var resolvedFontScale: Double { fontScale ?? 1 }
    var resolvedColorScheme: String { colorScheme ?? "light" }
    var resolvedMotionTime: Double { motionTimeMs ?? 0 }
    var size: CGSize {
        CGSize(width: viewportWidth ?? 390, height: viewportHeight ?? 844)
    }
}

struct RenderControl: Decodable {
    let cell: String
    let fixture: String
    let nonce: Int
    let environment: RenderEnvironment?
}

struct RGBA: Equatable {
    var red: Double
    var green: Double
    var blue: Double
    var alpha: Double

    var cgColor: CGColor {
        // Keep source-model sRGB literals in sRGB. Passing components directly to CGColor(red:)
        // is interpreted through the device's extended-range space on modern Simulator screens.
        if let space = CGColorSpace(name: CGColorSpace.sRGB), let color = CGColor(colorSpace: space, components: [red, green, blue, alpha]) {
            return color
        }
        return CGColor(red: red, green: green, blue: blue, alpha: alpha)
    }

    func withAlpha(_ value: Double) -> RGBA {
        RGBA(red: red, green: green, blue: blue, alpha: alpha * value)
    }

    static let black = RGBA(red: 0, green: 0, blue: 0, alpha: 1)
    static let white = RGBA(red: 1, green: 1, blue: 1, alpha: 1)
    static let transparent = RGBA(red: 0, green: 0, blue: 0, alpha: 0)
}

func parseColor(_ text: String) -> RGBA? {
    guard text.hasPrefix("#") else { return nil }
    let hex = String(text.dropFirst())
    guard hex.count == 6 || hex.count == 8, let raw = UInt64(hex, radix: 16) else { return nil }
    if hex.count == 6 {
        return RGBA(red: Double((raw >> 16) & 0xff) / 255, green: Double((raw >> 8) & 0xff) / 255, blue: Double(raw & 0xff) / 255, alpha: 1)
    }
    return RGBA(red: Double((raw >> 24) & 0xff) / 255, green: Double((raw >> 16) & 0xff) / 255, blue: Double((raw >> 8) & 0xff) / 255, alpha: Double(raw & 0xff) / 255)
}

struct LengthContext {
    var viewport: CGSize
    var fontScale: Double
    var fontSize: Double
    var emBase: Double
    var percentBase: Double
}

func resolveLength(_ length: Length, context: LengthContext) -> Double {
    switch length.unit {
    case "px", "pt", "dp": return length.value
    case "rem": return length.value * 16
    case "em": return length.value * context.emBase
    case "percent": return length.value * context.percentBase / 100
    case "vw", "svw", "lvw", "dvw": return length.value * context.viewport.width / 100
    case "vh", "svh", "lvh", "dvh": return length.value * context.viewport.height / 100
    case "vmin": return length.value * min(context.viewport.width, context.viewport.height) / 100
    case "vmax": return length.value * max(context.viewport.width, context.viewport.height) / 100
    case "sp": return length.value * context.fontScale
    default: return length.value
    }
}

func resolveLengthValue(_ value: StyleValue, context: LengthContext) -> Double? {
    switch value {
    case .length(let length): return resolveLength(length, context: context)
    case .clamp(let minLength, let preferred, let maxLength):
        let lower = resolveLength(minLength, context: context)
        let middle = resolveLength(preferred, context: context)
        let upper = resolveLength(maxLength, context: context)
        return max(lower, min(middle, upper))
    default: return nil
    }
}

struct ComputedStyle {
    var storage: [String: StyleValue]
    var unresolved: Set<String>

    init(storage: [String: StyleValue] = [:], unresolved: Set<String> = []) {
        self.storage = storage
        self.unresolved = unresolved
    }

    func value(_ property: String) -> StyleValue? { storage[property] }

    func keyword(_ property: String, default defaultValue: String) -> String {
        if case .keyword(let value)? = storage[property] { return value }
        return defaultValue
    }

    func number(_ property: String, default defaultValue: Double) -> Double {
        if case .number(let value)? = storage[property] { return value }
        return defaultValue
    }

    func color(_ property: String, default defaultValue: RGBA?) -> RGBA? {
        if case .color(let text)? = storage[property] { return parseColor(text) }
        return defaultValue
    }

    func length(_ property: String, percentBase: Double, environment: RenderEnvironment, fontSize: Double? = nil, emBase: Double? = nil) -> Double? {
        guard let value = storage[property] else { return nil }
        return resolveLengthValue(value, context: LengthContext(
            viewport: environment.size,
            fontScale: environment.resolvedFontScale,
            fontSize: fontSize ?? self.fontSize,
            emBase: emBase ?? self.fontSize,
            percentBase: percentBase
        ))
    }

    var fontSize: Double {
        if case .number(let value)? = storage["fontSize"] { return value }
        return 16
    }

    var display: String { keyword("display", default: "block") }
    var writingDirection: String { keyword("writingDirection", default: "ltr") }
    var opacity: Double { number("opacity", default: 1) }
}

let inheritedProperties: Set<String> = [
    "color", "fontFamily", "fontWeight", "fontStyle", "letterSpacing", "textAlign",
    "textTransform", "whiteSpace", "writingDirection", "borderCollapse", "lineSpacing"
]

func evaluateExpr(_ expr: Expr, environment: RenderEnvironment) -> JSONValue? {
    switch expr.kind {
    case "literal": return expr.value
    case "viewportMatches":
        let context = LengthContext(viewport: environment.size, fontScale: environment.resolvedFontScale, fontSize: 16, emBase: 16, percentBase: environment.size.width)
        if let minWidth = expr.minWidth, environment.size.width < resolveLength(minWidth, context: context) { return .bool(false) }
        if let maxWidth = expr.maxWidth, environment.size.width > resolveLength(maxWidth, context: context) { return .bool(false) }
        return .bool(true)
    default: return nil
    }
}

func conditionHolds(_ condition: Condition, environment: RenderEnvironment) -> Bool {
    let context = LengthContext(viewport: environment.size, fontScale: environment.resolvedFontScale, fontSize: 16, emBase: 16, percentBase: environment.size.width)
    if let minWidth = condition.minWidth, environment.size.width < resolveLength(minWidth, context: context) { return false }
    if let maxWidth = condition.maxWidth, environment.size.width > resolveLength(maxWidth, context: context) { return false }
    if let interaction = condition.interaction, interaction != environment.interaction { return false }
    if let colorScheme = condition.colorScheme, colorScheme != environment.resolvedColorScheme { return false }
    if let expr = condition.expr {
        guard let value = evaluateExpr(expr, environment: environment) else { return false }
        if let equals = condition.equals {
            if value != equals { return false }
        } else if !value.truthy { return false }
    } else if condition.equals != nil { return false }
    return true
}

func resolvedStyleValue(_ value: StyleValue, tokens: [String: StyleValue], depth: Int = 0) -> StyleValue? {
    guard depth < 16 else { return nil }
    switch value {
    case .token(let id, let resolved):
        if let resolved { return resolvedStyleValue(resolved, tokens: tokens, depth: depth + 1) }
        if let token = tokens[id] { return resolvedStyleValue(token, tokens: tokens, depth: depth + 1) }
        return nil
    case .unresolved(_, _, let refinement):
        if let refinement { return resolvedStyleValue(refinement, tokens: tokens, depth: depth + 1) }
        return nil
    default: return value
    }
}

func computeStyle(declarations: [StyleDeclaration]?, parent: ComputedStyle?, tokens: [String: StyleValue], environment: RenderEnvironment) -> ComputedStyle {
    var storage: [String: StyleValue] = [:]
    var unresolved = Set<String>()
    for declaration in declarations ?? [] {
        if let condition = declaration.when, !conditionHolds(condition, environment: environment) { continue }
        if case .keyword(let keyword)? = Optional(declaration.value), keyword == "inherit" {
            if let inherited = parent?.value(declaration.property) {
                storage[declaration.property] = inherited
                unresolved.remove(declaration.property)
            }
            continue
        }
        if let value = resolvedStyleValue(declaration.value, tokens: tokens) {
            storage[declaration.property] = value
            unresolved.remove(declaration.property)
        } else if storage[declaration.property] == nil {
            unresolved.insert(declaration.property)
        }
    }
    if let parent {
        for property in inheritedProperties where storage[property] == nil && !unresolved.contains(property) {
            if let value = parent.value(property) { storage[property] = value }
        }
    }
    return ComputedStyle(storage: storage, unresolved: unresolved)
}

func cubicBezier(_ x1: Double, _ y1: Double, _ x2: Double, _ y2: Double, at x: Double) -> Double {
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

func easingProgress(_ easing: Motion.Easing, at progress: Double) -> Double {
    switch easing.kind {
    case "linear": return progress
    case "ease": return cubicBezier(0.25, 0.1, 0.25, 1, at: progress)
    case "ease-in": return cubicBezier(0.42, 0, 1, 1, at: progress)
    case "ease-out": return cubicBezier(0, 0, 0.58, 1, at: progress)
    case "ease-in-out": return cubicBezier(0.42, 0, 0.58, 1, at: progress)
    case "cubicBezier":
        let points = easing.points ?? [0.25, 0.1, 0.25, 1]
        return cubicBezier(points[0], points[1], points[2], points[3], at: progress)
    default: return progress
    }
}

func interpolateNumber(_ from: Double, _ to: Double, progress: Double) -> Double {
    from + (to - from) * progress
}

func interpolateColor(_ from: RGBA, _ to: RGBA, progress: Double) -> RGBA {
    RGBA(red: interpolateNumber(from.red, to.red, progress: progress), green: interpolateNumber(from.green, to.green, progress: progress), blue: interpolateNumber(from.blue, to.blue, progress: progress), alpha: interpolateNumber(from.alpha, to.alpha, progress: progress))
}

func interpolateStyleValue(_ from: StyleValue, _ to: StyleValue, progress: Double, environment: RenderEnvironment, fontSize: Double = 16, percentBase: Double = 390) -> StyleValue? {
    switch (from, to) {
    case (.number(let a), .number(let b)):
        return .number(interpolateNumber(a, b, progress: progress))
    case (.color(let a), .color(let b)):
        guard let ca = parseColor(a), let cb = parseColor(b) else { return nil }
        let mixed = interpolateColor(ca, cb, progress: progress)
        func hex(_ value: Double) -> String { String(format: "%02x", max(0, min(255, Int((value * 255).rounded())))) }
        return .color("#\(hex(mixed.red))\(hex(mixed.green))\(hex(mixed.blue))")
    default:
        let context = LengthContext(viewport: environment.size, fontScale: environment.resolvedFontScale, fontSize: fontSize, emBase: fontSize, percentBase: percentBase)
        if let a = resolveLengthValue(from, context: context), let b = resolveLengthValue(to, context: context) {
            return .length(Length(value: interpolateNumber(a, b, progress: progress), unit: "px"))
        }
        return progress < 0.5 ? from : to
    }
}

func activeMotionValue(_ motion: Motion, environment: RenderEnvironment) -> StyleValue? {
    let duration = max(0.000001, motion.durationMs)
    let time = max(0, environment.resolvedMotionTime - (motion.delayMs ?? 0))
    var progress: Double
    switch motion.trigger.kind {
    case "gesture": progress = environment.gestureProgress ?? 0
    case "scroll": progress = environment.scrollProgress ?? 0
    default: progress = duration == 0 ? 1 : min(max(time / duration, 0), 1)
    }
    if motion.trigger.kind == "presence", motion.trigger.phase == "exit" {
        progress = 1 - progress
    }
    if motion.trigger.kind == "state", let condition = motion.trigger.condition, !conditionHolds(condition, environment: environment) {
        progress = 0
    }
    if environment.interaction == "reduced", let reduced = motion.reducedMotion {
        if reduced.kind == "replacement", let value = reduced.value { return value }
        return nil
    }
    let eased = easingProgress(motion.easing, at: min(max(progress, 0), 1))
    return interpolateStyleValue(motion.from, motion.to, progress: eased, environment: environment)
}
