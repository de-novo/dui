import Foundation

public enum NativeLayoutAxis {
    case width
    case height
    case other
}

public struct NativeStyle {
    public let values: [String: StyleValue]
    public let environment: RenderEnvironment

    public init(declarations: [StyleDeclaration], environment: RenderEnvironment) {
        var values: [String: StyleValue] = [:]
        for declaration in declarations {
            if let condition = declaration.when, !NativeStyle.conditionHolds(condition, environment: environment) { continue }
            // An unprovable (unresolved) declaration must not shadow a value that was
            // proven resolvable: skip it so the resolved declarations still paint.
            if case .unresolved = declaration.value, values[declaration.property] != nil { continue }
            // A refinement is the extractor's best-effort value carried inside the model:
            // paint it in the real-screen path instead of dropping the property.
            if case .unresolved(_, _, let refinement) = declaration.value, let refinement {
                values[declaration.property] = refinement
                continue
            }
            values[declaration.property] = declaration.value
        }
        self.values = values
        self.environment = environment
    }

    static func conditionHolds(_ condition: Condition, environment: RenderEnvironment) -> Bool {
        if let colorScheme = condition.colorScheme, colorScheme != environment.colorScheme { return false }
        if let interaction = condition.interaction, interaction != environment.interaction { return false }
        if let minWidth = condition.minWidth {
            let width = NativeStyle(declarations: [], environment: environment).resolve(minWidth, axis: .width)
            if environment.viewportWidth < width { return false }
        }
        if let maxWidth = condition.maxWidth {
            let width = NativeStyle(declarations: [], environment: environment).resolve(maxWidth, axis: .width)
            if environment.viewportWidth > width { return false }
        }
        if let expr = condition.expr {
            guard case .literal(let value) = expr else { return false }
            if let equals = condition.equals { return value == equals }
            return value.truthy
        }
        return condition.equals == nil
    }

    public func keyword(_ property: String, default fallback: String) -> String {
        if case .keyword(let value) = values[property] { return value }
        return fallback
    }

    public func color(_ property: String) -> RGBAColor? {
        if case .color(let value) = values[property] { return RGBAColor(hex: value) }
        return nil
    }

    public func resolve(_ length: Length, axis: NativeLayoutAxis, containerWidth: Double? = nil, containerHeight: Double? = nil) -> Double {
        let width = containerWidth ?? environment.viewportWidth
        let height = containerHeight ?? environment.viewportHeight
        switch length.unit {
        case "px", "pt", "dp": return length.value
        case "sp": return length.value * environment.fontScale
        case "rem", "em": return length.value * 16
        case "percent":
            switch axis {
            case .width: return length.value * width / 100
            case .height: return length.value * height / 100
            case .other: return length.value * width / 100
            }
        case "vw", "svw", "lvw", "dvw": return length.value * environment.viewportWidth / 100
        case "vh", "svh", "lvh", "dvh": return length.value * environment.viewportHeight / 100
        case "vmin": return length.value * min(environment.viewportWidth, environment.viewportHeight) / 100
        case "vmax": return length.value * max(environment.viewportWidth, environment.viewportHeight) / 100
        default: return length.value
        }
    }

    public func length(_ property: String, axis: NativeLayoutAxis, containerWidth: Double? = nil, containerHeight: Double? = nil) -> Double? {
        guard let value = values[property] else { return nil }
        switch value {
        case .length(let length):
            return resolve(length, axis: axis, containerWidth: containerWidth, containerHeight: containerHeight)
        case .clamp(let minLength, let preferred, let maxLength):
            let lo = resolve(minLength, axis: axis, containerWidth: containerWidth, containerHeight: containerHeight)
            let mid = resolve(preferred, axis: axis, containerWidth: containerWidth, containerHeight: containerHeight)
            let hi = resolve(maxLength, axis: axis, containerWidth: containerWidth, containerHeight: containerHeight)
            return min(max(mid, lo), hi)
        default:
            return nil
        }
    }

    public func horizontalLength(_ property: String) -> Double? { length(property, axis: .width) }
    public func verticalLength(_ property: String) -> Double? { length(property, axis: .height) }

    public var marginTop: Double { horizontalLength("marginTop") ?? 0 }
    public var marginBottom: Double { horizontalLength("marginBottom") ?? 0 }
    public var marginStart: Double { horizontalLength("marginStart") ?? 0 }
    public var marginEnd: Double { horizontalLength("marginEnd") ?? 0 }
    public var paddingTop: Double { horizontalLength("paddingTop") ?? 0 }
    public var paddingBottom: Double { horizontalLength("paddingBottom") ?? 0 }
    public var paddingStart: Double { horizontalLength("paddingStart") ?? 0 }
    public var paddingEnd: Double { horizontalLength("paddingEnd") ?? 0 }
    public var left: Double { horizontalLength("left") ?? 0 }
    public var right: Double { horizontalLength("right") ?? 0 }
    public var top: Double { verticalLength("top") ?? 0 }
    public var bottom: Double { verticalLength("bottom") ?? 0 }

    public var width: Double? { horizontalLength("width") }
    public var height: Double? { verticalLength("height") }
    public var minWidth: Double? { horizontalLength("minWidth") }
    public var maxWidth: Double? { horizontalLength("maxWidth") }
    public var minHeight: Double? { verticalLength("minHeight") }
    public var maxHeight: Double? { verticalLength("maxHeight") }

    public var rowGap: Double? { horizontalLength("rowGap") ?? horizontalLength("gap") }
    public var columnGap: Double? { horizontalLength("columnGap") ?? horizontalLength("gap") }

    public var fillWidth: Bool {
        if keyword("width", default: "") == "fill" { return true }
        // CSS block layout: block-level boxes stretch to the containing width.
        guard values["width"] == nil else { return false }
        switch keyword("display", default: "block") {
        case "block", "grid", "flex", "inline-grid", "inline-flex": return true
        default: return false
        }
    }
    public var fillHeight: Bool { keyword("height", default: "") == "fill" }

    public var background: RGBAColor? { color("background") }

    public var unresolvedProperties: [String] {
        values.compactMap { property, value in
            if case .unresolved = value { return property }
            return nil
        }.sorted()
    }

    public func radius(_ edge: String) -> Double {
        horizontalLength(edge) ?? horizontalLength("borderRadius") ?? 0
    }

    public var radii: CornerRadii {
        var result = CornerRadii()
        result.topLeft = radius("borderTopLeftRadius")
        result.topRight = radius("borderTopRightRadius")
        result.bottomRight = radius("borderBottomRightRadius")
        result.bottomLeft = radius("borderBottomLeftRadius")
        return result
    }

    public func borderWidth(_ edge: String) -> Double {
        horizontalLength(edge) ?? horizontalLength("borderWidth") ?? 0
    }

    public var borderColor: RGBAColor { color("borderColor") ?? RGBAColor(red: 0, green: 0, blue: 0) }
    public var borderStyle: String { keyword("borderStyle", default: "solid") }

    public var borders: BorderEdges {
        func edge(_ width: Double) -> BorderEdge? {
            width > 0 ? BorderEdge(width: width, color: borderColor, style: borderStyle) : nil
        }
        return BorderEdges(
            top: edge(borderWidth("borderTopWidth")),
            right: edge(borderWidth("borderRightWidth")),
            bottom: edge(borderWidth("borderBottomWidth")),
            left: edge(borderWidth("borderLeftWidth"))
        )
    }
}

public func nativeRootAndStyle(_ model: SourceModel, environment: RenderEnvironment) -> (ModelNode, NativeStyle)? {
    guard let root = model.components.first?.root else { return nil }
    let declarations: [StyleDeclaration]
    switch root {
    case .element(let element): declarations = element.style
    case .layer(let layer): declarations = layer.style
    default: declarations = []
    }
    return (root, NativeStyle(declarations: declarations, environment: environment))
}
