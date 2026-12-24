import Foundation

public indirect enum JSONValue: Decodable, Equatable {
    case null
    case bool(Bool)
    case number(Double)
    case string(String)
    case array([JSONValue])
    case object([String: JSONValue])

    public init(from decoder: Decoder) throws {
        if let container = try? decoder.singleValueContainer() {
            if container.decodeNil() {
                self = .null
                return
            }
            if let value = try? container.decode(Bool.self) {
                self = .bool(value)
                return
            }
            if let value = try? container.decode(Double.self) {
                self = .number(value)
                return
            }
            if let value = try? container.decode(String.self) {
                self = .string(value)
                return
            }
            if let value = try? container.decode([JSONValue].self) {
                self = .array(value)
                return
            }
            if let value = try? container.decode([String: JSONValue].self) {
                self = .object(value)
                return
            }
        }
        throw DecodingError.dataCorrupted(.init(codingPath: decoder.codingPath, debugDescription: "unsupported JSON value"))
    }

    public var truthy: Bool {
        switch self {
        case .null: false
        case .bool(let value): value
        case .number(let value): value != 0 && !value.isNaN
        case .string(let value): !value.isEmpty
        case .array, .object: true
        }
    }
}

public struct SourceModel: Decodable {
    public let schemaVersion: Int
    public let files: [SourceFile]
    public let components: [Component]
    public let tokens: [DesignToken]
    public let motion: [Motion]
    public let documentStyle: DocumentStyle?

    enum CodingKeys: String, CodingKey {
        case schemaVersion, files, components, tokens, motion, documentStyle
    }

    public init(from decoder: Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        schemaVersion = try container.decode(Int.self, forKey: .schemaVersion)
        files = try container.decode([SourceFile].self, forKey: .files)
        components = try container.decodeIfPresent([Component].self, forKey: .components) ?? []
        tokens = try container.decodeIfPresent([DesignToken].self, forKey: .tokens) ?? []
        motion = try container.decodeIfPresent([Motion].self, forKey: .motion) ?? []
        documentStyle = try container.decodeIfPresent(DocumentStyle.self, forKey: .documentStyle)
    }
}

public struct DocumentStyle: Decodable {
    public let displayClasses: [String: [ClassDisplay]]
    public let root: DocumentElementStyle?
    public let body: DocumentElementStyle?
    public let rootFontSize: Length?
    public let colorScheme: String?

    enum CodingKeys: String, CodingKey { case displayClasses, root, body, rootFontSize, colorScheme }

    public init(from decoder: Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        displayClasses = try container.decodeIfPresent([String: [ClassDisplay]].self, forKey: .displayClasses) ?? [:]
        root = try container.decodeIfPresent(DocumentElementStyle.self, forKey: .root)
        body = try container.decodeIfPresent(DocumentElementStyle.self, forKey: .body)
        rootFontSize = try container.decodeIfPresent(Length.self, forKey: .rootFontSize)
        colorScheme = try container.decodeIfPresent(String.self, forKey: .colorScheme)
    }
}

public struct ClassDisplay: Decodable {
    public let className: String
    public let declaration: StyleDeclaration
}

public struct DocumentElementStyle: Decodable {
    public let style: [StyleDeclaration]
}

public struct SourceFile: Decodable {
    public let path: String
}

public struct Location: Decodable {
    public let file: String
    public let line: Int
    public let column: Int
    public let start: Int
    public let end: Int
}

public struct Component: Decodable {
    public let id: String
    public let name: String
    public let root: ModelNode
}

public indirect enum ModelNode: Decodable {
    case element(ElementNode)
    case layer(LayerNode)
    case fragment(FragmentNode)
    case text(TextNode)
    case placeholder(PlaceholderNode)
    case unsupported(UnsupportedNode)

    public var id: String {
        switch self {
        case .element(let node): node.id
        case .layer(let node): node.id
        case .fragment(let node): node.id
        case .text(let node): node.id
        case .placeholder(let node): node.id
        case .unsupported(let node): node.id
        }
    }

    enum KindKey: String, CodingKey { case kind }

    public init(from decoder: Decoder) throws {
        let kindContainer = try decoder.container(keyedBy: KindKey.self)
        let kind = try kindContainer.decode(String.self, forKey: .kind)
        switch kind {
        case "element": self = .element(try ElementNode(from: decoder))
        case "layer": self = .layer(try LayerNode(from: decoder))
        case "fragment": self = .fragment(try FragmentNode(from: decoder))
        case "text": self = .text(try TextNode(from: decoder))
        case "placeholder": self = .placeholder(try PlaceholderNode(from: decoder))
        default: self = .unsupported(try UnsupportedNode(from: decoder, kind: kind))
        }
    }
}

public struct ElementNode: Decodable {
    public let id: String
    public let tag: String
    public let module: String?
    public let role: String?
    public let props: [String: Expr]
    public let style: [StyleDeclaration]
    public let unresolvedStyle: [UnresolvedStyle]
    public let children: [ModelNode]

    enum CodingKeys: String, CodingKey { case id, tag, module, role, props, style, unresolvedStyle, children, generatedBoxes }

    public init(from decoder: Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        id = try container.decode(String.self, forKey: .id)
        tag = try container.decode(String.self, forKey: .tag)
        module = try container.decodeIfPresent(String.self, forKey: .module)
        role = try container.decodeIfPresent(String.self, forKey: .role)
        props = try container.decodeIfPresent([String: Expr].self, forKey: .props) ?? [:]
        style = try container.decodeIfPresent([StyleDeclaration].self, forKey: .style) ?? []
        unresolvedStyle = try container.decodeIfPresent([UnresolvedStyle].self, forKey: .unresolvedStyle) ?? []
        // Generated boxes are drawn as the first and last child of their element.
        let generated = try container.decodeIfPresent(GeneratedBoxes.self, forKey: .generatedBoxes)
        let own = try container.decodeIfPresent([ModelNode].self, forKey: .children) ?? []
        children = [generated?.before].compactMap { $0 } + own + [generated?.after].compactMap { $0 }
    }
}

private struct GeneratedBoxes: Decodable {
    let before: ModelNode?
    let after: ModelNode?
}

public struct UnresolvedStyle: Decodable {
    public let syntax: String
    public let text: String
    public let reason: String
}

public struct LayerNode: Decodable {
    public let id: String
    public let style: [StyleDeclaration]
    public let children: [ModelNode]

    enum CodingKeys: String, CodingKey { case id, style, children }

    public init(from decoder: Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        id = try container.decode(String.self, forKey: .id)
        style = try container.decodeIfPresent([StyleDeclaration].self, forKey: .style) ?? []
        children = try container.decodeIfPresent([ModelNode].self, forKey: .children) ?? []
    }
}

public struct FragmentNode: Decodable {
    public let id: String
    public let children: [ModelNode]
}

public struct TextNode: Decodable {
    public let id: String
    public let parts: [Expr]
}

public struct PlaceholderNode: Decodable {
    public let id: String
    public let reason: String
    public let subject: String?

    enum CodingKeys: String, CodingKey { case id, reason, subject }

    public init(from decoder: Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        id = try container.decode(String.self, forKey: .id)
        reason = try container.decodeIfPresent(String.self, forKey: .reason) ?? "placeholder"
        subject = try container.decodeIfPresent(String.self, forKey: .subject)
    }
}

public struct UnsupportedNode: Decodable {
    public let id: String
    public let nodeKind: String

    enum CodingKeys: String, CodingKey { case id }

    public init(from decoder: Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        id = try container.decode(String.self, forKey: .id)
        nodeKind = "unsupported"
    }

    init(from decoder: Decoder, kind: String) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        id = try container.decode(String.self, forKey: .id)
        nodeKind = kind
    }
}

public struct StyleProvenance: Decodable {
    public let syntax: String
    public let text: String?

    enum CodingKeys: String, CodingKey { case syntax, text }

    public init(from decoder: Decoder) throws {
        if let single = try? decoder.singleValueContainer(), let syntax = try? single.decode(String.self) {
            self.syntax = syntax
            text = nil
            return
        }
        let container = try decoder.container(keyedBy: CodingKeys.self)
        syntax = try container.decodeIfPresent(String.self, forKey: .syntax) ?? "unknown"
        text = try container.decodeIfPresent(String.self, forKey: .text)
    }
}

public struct StyleDeclaration: Decodable {
    public let property: String
    public let value: StyleValue
    public let when: Condition?
    public let from: StyleProvenance?
}

public indirect enum StyleValue: Decodable {
    case length(Length)
    case clamp(min: Length, preferred: Length, max: Length)
    case color(String)
    case number(Double)
    case keyword(String)
    case tracks([GridTrack])
    case transforms([TransformOperation])
    case fillLayers([JSONValue])
    case token(String, resolved: StyleValue?)
    case unresolved(text: String, reason: String, refinement: StyleValue?)

    enum KindKey: String, CodingKey { case kind }
    enum CodingKeys: String, CodingKey {
        case kind, value, unit, min, preferred, max, tracks, operations, layers, token, resolved, text, reason, refinement, settings, axes
    }

    public init(from decoder: Decoder) throws {
        let keyed = try decoder.container(keyedBy: CodingKeys.self)
        let kind = try keyed.decode(String.self, forKey: .kind)
        switch kind {
        case "length":
            self = .length(Length(value: try keyed.decode(Double.self, forKey: .value), unit: try keyed.decode(String.self, forKey: .unit)))
        case "clamp":
            self = .clamp(
                min: try keyed.decode(Length.self, forKey: .min),
                preferred: try keyed.decode(Length.self, forKey: .preferred),
                max: try keyed.decode(Length.self, forKey: .max)
            )
        case "color": self = .color(try keyed.decode(String.self, forKey: .value))
        case "number": self = .number(try keyed.decode(Double.self, forKey: .value))
        case "keyword": self = .keyword(try keyed.decode(String.self, forKey: .value))
        case "tracks": self = .tracks(try keyed.decode([GridTrack].self, forKey: .tracks))
        case "transforms": self = .transforms(try keyed.decode([TransformOperation].self, forKey: .operations))
        case "fillLayers": self = .fillLayers(try keyed.decodeIfPresent([JSONValue].self, forKey: .layers) ?? [])
        case "token":
            self = .token(
                try keyed.decode(String.self, forKey: .token),
                resolved: try keyed.decodeIfPresent(StyleValue.self, forKey: .resolved)
            )
        case "unresolved":
            self = .unresolved(
                text: try keyed.decode(String.self, forKey: .text),
                reason: try keyed.decode(String.self, forKey: .reason),
                refinement: try keyed.decodeIfPresent(StyleValue.self, forKey: .refinement)
            )
        case "fontFeatures":
            let count = (try keyed.decodeIfPresent([JSONValue].self, forKey: .settings) ?? []).count
            self = .unresolved(
                text: "\(count) font feature settings",
                reason: "this renderer does not apply font shaping features",
                refinement: nil
            )
        case "fontVariationAxes":
            let count = (try keyed.decodeIfPresent([JSONValue].self, forKey: .axes) ?? []).count
            self = .unresolved(
                text: "\(count) font variation axes",
                reason: "this renderer does not apply font variation axes",
                refinement: nil
            )
        default:
            throw DecodingError.dataCorruptedError(forKey: .kind, in: keyed, debugDescription: "unknown style value kind \(kind)")
        }
    }
}

public struct Length: Decodable {
    public let value: Double
    public let unit: String
}

public indirect enum GridTrack: Decodable {
    case length(Length)
    case fraction(Double)
    case keyword(String)
    case minmax(min: GridTrack, max: GridTrack)

    public init(from decoder: Decoder) throws {
        if let keyword = try? decoder.singleValueContainer().decode(String.self) {
            self = .keyword(keyword)
            return
        }
        enum Keys: String, CodingKey { case fr, min, max, value, unit }
        let container = try decoder.container(keyedBy: Keys.self)
        if container.contains(.fr) {
            self = .fraction(try container.decode(Double.self, forKey: .fr))
        } else if container.contains(.min) || container.contains(.max) {
            self = .minmax(
                min: try container.decode(GridTrack.self, forKey: .min),
                max: try container.decode(GridTrack.self, forKey: .max)
            )
        } else {
            self = .length(Length(value: try container.decode(Double.self, forKey: .value), unit: try container.decode(String.self, forKey: .unit)))
        }
    }
}

public enum TransformOperation: Decodable {
    case translate(x: Length, y: Length)
    case scale(x: Double, y: Double)
    case rotate(degrees: Double)

    enum Keys: String, CodingKey { case translate, scale, rotate }
    enum TranslateKeys: String, CodingKey { case x, y }
    enum ScaleKeys: String, CodingKey { case x, y }
    enum RotateKeys: String, CodingKey { case degrees }

    public init(from decoder: Decoder) throws {
        let container = try decoder.container(keyedBy: Keys.self)
        if container.contains(.translate) {
            let nested = try container.nestedContainer(keyedBy: TranslateKeys.self, forKey: .translate)
            self = .translate(
                x: try nested.decode(Length.self, forKey: .x),
                y: try nested.decode(Length.self, forKey: .y)
            )
        } else if container.contains(.scale) {
            let nested = try container.nestedContainer(keyedBy: ScaleKeys.self, forKey: .scale)
            self = .scale(x: try nested.decode(Double.self, forKey: .x), y: try nested.decode(Double.self, forKey: .y))
        } else {
            let nested = try container.nestedContainer(keyedBy: RotateKeys.self, forKey: .rotate)
            self = .rotate(degrees: try nested.decode(Double.self, forKey: .degrees))
        }
    }
}

public struct Condition: Decodable {
    public let minWidth: Length?
    public let maxWidth: Length?
    public let interaction: String?
    public let colorScheme: String?
    public let expr: Expr?
    public let equals: JSONValue?
}

public indirect enum Expr: Decodable {
    case literal(JSONValue)
    case viewportMatches(minWidth: Length?, maxWidth: Length?)
    case unary(operatorName: String, value: Expr)
    case binary(operatorName: String, left: Expr, right: Expr)
    case conditional(condition: Expr, consequent: Expr, alternate: Expr)
    case undefined
    case opaque(String)

    enum Keys: String, CodingKey {
        case kind, value, minWidth, maxWidth, `operator`, left, right, condition, consequent, alternate, text
    }

    public init(from decoder: Decoder) throws {
        let container = try decoder.container(keyedBy: Keys.self)
        let kind = try container.decode(String.self, forKey: .kind)
        switch kind {
        case "literal": self = .literal(try container.decode(JSONValue.self, forKey: .value))
        case "viewportMatches":
            self = .viewportMatches(
                minWidth: try container.decodeIfPresent(Length.self, forKey: .minWidth),
                maxWidth: try container.decodeIfPresent(Length.self, forKey: .maxWidth)
            )
        case "unary":
            self = .unary(
                operatorName: try container.decode(String.self, forKey: .operator),
                value: try container.decode(Expr.self, forKey: .value)
            )
        case "binary":
            self = .binary(
                operatorName: try container.decode(String.self, forKey: .operator),
                left: try container.decode(Expr.self, forKey: .left),
                right: try container.decode(Expr.self, forKey: .right)
            )
        case "conditional":
            self = .conditional(
                condition: try container.decode(Expr.self, forKey: .condition),
                consequent: try container.decode(Expr.self, forKey: .consequent),
                alternate: try container.decode(Expr.self, forKey: .alternate)
            )
        case "undefined": self = .undefined
        default: self = .opaque(try container.decodeIfPresent(String.self, forKey: .text) ?? kind)
        }
    }
}

public struct DesignToken: Decodable {
    public let id: String
    public let value: StyleValue
    public let modes: [String: StyleValue]

    enum CodingKeys: String, CodingKey { case id, value, modes }

    public init(from decoder: Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        id = try container.decode(String.self, forKey: .id)
        value = try container.decode(StyleValue.self, forKey: .value)
        modes = try container.decodeIfPresent([String: StyleValue].self, forKey: .modes) ?? [:]
    }
}

public struct ReducedMotion: Decodable {
    public let kind: String
    public let value: StyleValue?
}

public struct Motion: Decodable {
    public let id: String
    public let target: String
    public let property: String
    public let trigger: MotionTrigger
    public let from: StyleValue
    public let to: StyleValue
    public let durationMs: Double
    public let delayMs: Double?
    public let easing: MotionEasing
    public let iterations: Double?
    public let reducedMotion: ReducedMotion?

    enum CodingKeys: String, CodingKey { case id, target, property, trigger, from, to, durationMs, delayMs, easing, iterations, reducedMotion }

    public init(from decoder: Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        id = try container.decode(String.self, forKey: .id)
        target = try container.decode(String.self, forKey: .target)
        property = try container.decode(String.self, forKey: .property)
        trigger = try container.decode(MotionTrigger.self, forKey: .trigger)
        from = try container.decode(StyleValue.self, forKey: .from)
        to = try container.decode(StyleValue.self, forKey: .to)
        durationMs = try container.decode(Double.self, forKey: .durationMs)
        delayMs = try container.decodeIfPresent(Double.self, forKey: .delayMs)
        easing = try container.decode(MotionEasing.self, forKey: .easing)
        iterations = try container.decodeIfPresent(Double.self, forKey: .iterations)
        reducedMotion = try container.decodeIfPresent(ReducedMotion.self, forKey: .reducedMotion)
    }
}

public struct MotionTrigger: Decodable {
    public let kind: String
    public let phase: String?
    public let condition: Condition?

    enum CodingKeys: String, CodingKey { case kind, phase, condition }

    public init(from decoder: Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        kind = try container.decode(String.self, forKey: .kind)
        phase = try container.decodeIfPresent(String.self, forKey: .phase)
        condition = try container.decodeIfPresent(Condition.self, forKey: .condition)
    }
}

public struct MotionEasing: Decodable {
    public let kind: String
    public let points: [Double]?

    enum CodingKeys: String, CodingKey { case kind, points }

    public init(from decoder: Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        kind = try container.decode(String.self, forKey: .kind)
        points = try container.decodeIfPresent([Double].self, forKey: .points)
    }
}
