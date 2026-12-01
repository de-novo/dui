import Foundation

struct SourceModel: Decodable {
    let components: [Component]
    let tokens: [Token]?
    let motion: [Motion]?
}

struct Component: Decodable {
    let id: String
    let name: String
    let root: Node
}

struct Token: Decodable {
    let id: String
    let value: StyleValue
}

struct Location: Decodable {}
struct StyleSource: Decodable {}

enum JSONValue: Decodable, Equatable {
    case null
    case bool(Bool)
    case number(Double)
    case string(String)
    case array([JSONValue])
    case object([String: JSONValue])

    init(from decoder: Decoder) throws {
        let container = try decoder.singleValueContainer()
        if container.decodeNil() { self = .null }
        else if let value = try? container.decode(Bool.self) { self = .bool(value) }
        else if let value = try? container.decode(Double.self) { self = .number(value) }
        else if let value = try? container.decode(String.self) { self = .string(value) }
        else if let value = try? container.decode([JSONValue].self) { self = .array(value) }
        else { self = .object(try container.decode([String: JSONValue].self)) }
    }

    var truthy: Bool {
        switch self {
        case .null: false
        case .bool(let value): value
        case .number(let value): value != 0
        case .string(let value): !value.isEmpty
        case .array(let value): !value.isEmpty
        case .object: true
        }
    }
}

struct Expr: Decodable {
    let kind: String
    let value: JSONValue?
    let minWidth: Length?
    let maxWidth: Length?

    enum CodingKeys: String, CodingKey {
        case kind, value, minWidth, maxWidth
    }

    init(from decoder: Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        kind = try container.decode(String.self, forKey: .kind)
        value = try container.decodeIfPresent(JSONValue.self, forKey: .value)
        minWidth = try container.decodeIfPresent(Length.self, forKey: .minWidth)
        maxWidth = try container.decodeIfPresent(Length.self, forKey: .maxWidth)
    }
}

struct Length: Decodable {
    let value: Double
    let unit: String
}

indirect enum StyleValue: Decodable {
    case length(Length)
    case clamp(min: Length, preferred: Length, max: Length)
    case color(String)
    case number(Double)
    case keyword(String)
    case tracks([GridTrack])
    case transforms([TransformOperation])
    case token(String, StyleValue?)
    case unresolved(text: String, reason: String, refinement: StyleValue?)

    enum CodingKeys: String, CodingKey {
        case kind, value, unit, min, preferred, max, tracks, operations, token, resolved, text, reason, refinement
    }

    init(from decoder: Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        switch try container.decode(String.self, forKey: .kind) {
        case "length":
            self = .length(Length(value: try container.decode(Double.self, forKey: .value), unit: try container.decode(String.self, forKey: .unit)))
        case "clamp":
            self = .clamp(min: try container.decode(Length.self, forKey: .min), preferred: try container.decode(Length.self, forKey: .preferred), max: try container.decode(Length.self, forKey: .max))
        case "color": self = .color(try container.decode(String.self, forKey: .value))
        case "number": self = .number(try container.decode(Double.self, forKey: .value))
        case "keyword": self = .keyword(try container.decode(String.self, forKey: .value))
        case "tracks": self = .tracks(try container.decode([GridTrack].self, forKey: .tracks))
        case "transforms": self = .transforms(try container.decode([TransformOperation].self, forKey: .operations))
        case "token": self = .token(try container.decode(String.self, forKey: .token), try container.decodeIfPresent(StyleValue.self, forKey: .resolved))
        case "unresolved":
            self = .unresolved(text: try container.decode(String.self, forKey: .text), reason: try container.decode(String.self, forKey: .reason), refinement: try container.decodeIfPresent(StyleValue.self, forKey: .refinement))
        case let other: throw DecodingError.dataCorruptedError(forKey: .kind, in: container, debugDescription: "unknown style value \(other)")
        }
    }
}

indirect enum GridTrack: Decodable {
    case length(Length)
    case fraction(Double)
    case keyword(String)
    case minmax(GridTrack, GridTrack)

    init(from decoder: Decoder) throws {
        if let container = try? decoder.singleValueContainer(), let keyword = try? container.decode(String.self) {
            self = .keyword(keyword)
            return
        }
        let container = try decoder.container(keyedBy: OperationCodingKeys.self)
        if container.contains(.fr) {
            self = .fraction(try container.decode(Double.self, forKey: .fr))
        } else if container.contains(.min) && container.contains(.max) {
            self = .minmax(try container.decode(GridTrack.self, forKey: .min), try container.decode(GridTrack.self, forKey: .max))
        } else {
            self = .length(Length(value: try container.decode(Double.self, forKey: .value), unit: try container.decode(String.self, forKey: .unit)))
        }
    }
}


enum TransformOperation: Decodable {
    case translate(x: Length, y: Length)
    case scale(x: Double, y: Double)
    case rotate(degrees: Double)

    private struct Translate: Decodable { let x: Length; let y: Length }
    private struct Scale: Decodable { let x: Double; let y: Double }
    private struct Rotate: Decodable { let degrees: Double }

    init(from decoder: Decoder) throws {
        let container = try decoder.container(keyedBy: OperationCodingKeys.self)
        if let value = try container.decodeIfPresent(Translate.self, forKey: .translate) {
            self = .translate(x: value.x, y: value.y)
        } else if let value = try container.decodeIfPresent(Scale.self, forKey: .scale) {
            self = .scale(x: value.x, y: value.y)
        } else if let value = try container.decodeIfPresent(Rotate.self, forKey: .rotate) {
            self = .rotate(degrees: value.degrees)
        } else {
            throw DecodingError.dataCorruptedError(forKey: .kind, in: container, debugDescription: "unknown transform operation")
        }
    }
}

private enum OperationCodingKeys: String, CodingKey {
    case fr, min, max, translate, scale, rotate, value, unit, kind
}

struct Condition: Decodable {
    let minWidth: Length?
    let maxWidth: Length?
    let interaction: String?
    let colorScheme: String?
    let expr: Expr?
    let equals: JSONValue?
}

struct StyleDeclaration: Decodable {
    let property: String
    let value: StyleValue
    let when: Condition?
    let from: StyleSource?
}

struct Element: Decodable {
    let id: String
    let tag: String
    let role: String?
    let props: [String: Expr]?
    let style: [StyleDeclaration]?
    let children: [Node]?
}

struct TextNode: Decodable {
    let id: String
    let parts: [Expr]
}

struct Layer: Decodable {
    let id: String
    let style: [StyleDeclaration]?
    let children: [Node]
}

struct Fragment: Decodable {
    let id: String
    let children: [Node]
}

struct Placeholder: Decodable {
    let id: String
    let reason: String
}

indirect enum Node: Decodable {
    case element(Element)
    case text(TextNode)
    case layer(id: String, style: [StyleDeclaration]?, child: Node)
    case fragment(Fragment)
    case placeholder(Placeholder)
    case unsupported(kind: String, id: String)

    private enum KindKey: String, CodingKey { case kind }

    init(from decoder: Decoder) throws {
        let kind = try decoder.container(keyedBy: KindKey.self).decode(String.self, forKey: .kind)
        switch kind {
        case "element": self = .element(try Element(from: decoder))
        case "text": self = .text(try TextNode(from: decoder))
        case "layer":
            let layer = try Layer(from: decoder)
            guard layer.children.count == 1, let child = layer.children.first else {
                throw DecodingError.dataCorruptedError(forKey: .kind, in: try decoder.container(keyedBy: KindKey.self), debugDescription: "layer needs exactly one child")
            }
            self = .layer(id: layer.id, style: layer.style, child: child)
        case "fragment": self = .fragment(try Fragment(from: decoder))
        case "placeholder": self = .placeholder(try Placeholder(from: decoder))
        default:
            let raw = try decoder.singleValueContainer().decode([String: JSONValue].self)
            let id: String
            if case .string(let value)? = raw["id"] { id = value } else { id = "unknown" }
            self = .unsupported(kind: kind, id: id)
        }
    }

    var id: String {
        switch self {
        case .element(let node): node.id
        case .text(let node): node.id
        case .layer(let id, _, _): id
        case .fragment(let node): node.id
        case .placeholder(let node): node.id
        case .unsupported(_, let id): id
        }
    }
}

struct Motion: Decodable {
    struct Trigger: Decodable {
        let kind: String
        let phase: String?
        let condition: Condition?
    }
    struct Easing: Decodable {
        let kind: String
        let points: [Double]?
    }
    struct Reduced: Decodable {
        let kind: String
        let value: StyleValue?
    }

    let id: String
    let target: String
    let property: String
    let trigger: Trigger
    let from: StyleValue
    let to: StyleValue
    let durationMs: Double
    let delayMs: Double?
    let easing: Easing
    let iterations: Double?
    let reducedMotion: Reduced?
}
