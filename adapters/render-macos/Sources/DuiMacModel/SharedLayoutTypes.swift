import Foundation

public struct SharedLayoutTree: Decodable {
    public let component: String
    public let viewport: SharedLayoutSize
    public let root: SharedLayoutBox
}

public struct SharedLayoutSize: Decodable {
    public let width: Double
    public let height: Double
}

public struct SharedLayoutBox: Decodable {
    public let id: String
    public let kind: String
    public let tag: String?
    public let x: Double
    public let y: Double
    public let width: Double
    public let height: Double
    public let unresolved: [String]
    public let textLines: [SharedTextLineFragment]
    public let children: [SharedLayoutBox]

    enum CodingKeys: String, CodingKey {
        case id, kind, tag, x, y, width, height, unresolved, textLines, children
    }

    public init(from decoder: Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        id = try container.decode(String.self, forKey: .id)
        kind = try container.decodeIfPresent(String.self, forKey: .kind) ?? "element"
        tag = try container.decodeIfPresent(String.self, forKey: .tag)
        x = try container.decode(Double.self, forKey: .x)
        y = try container.decode(Double.self, forKey: .y)
        width = try container.decode(Double.self, forKey: .width)
        height = try container.decode(Double.self, forKey: .height)
        unresolved = try container.decodeIfPresent([String].self, forKey: .unresolved) ?? []
        textLines = try container.decodeIfPresent([SharedTextLineFragment].self, forKey: .textLines) ?? []
        children = try container.decodeIfPresent([SharedLayoutBox].self, forKey: .children) ?? []
    }
}

public struct SharedTextLineFragment: Decodable {
    public let line: Int
    public let text: String
    public let nodeId: String?
    public let x: Double
    public let y: Double
    public let width: Double
    public let height: Double
    public let baseline: Double
    public let style: SharedFragmentStyle
}

public struct SharedFragmentStyle: Decodable {
    public let font: SharedTextFont
    public let lineHeight: Double?
    public let whiteSpace: String?
}

public struct SharedTextFont: Decodable {
    public let family: String
    public let size: Double
    public let weight: Double
    public let italic: Bool
    public let letterSpacing: Double

    enum CodingKeys: String, CodingKey { case family, size, weight, italic, letterSpacing }

    public init(from decoder: Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        family = try container.decodeIfPresent(String.self, forKey: .family) ?? "sans-serif"
        size = try container.decodeIfPresent(Double.self, forKey: .size) ?? 16
        weight = try container.decodeIfPresent(Double.self, forKey: .weight) ?? 400
        italic = try container.decodeIfPresent(Bool.self, forKey: .italic) ?? false
        letterSpacing = try container.decodeIfPresent(Double.self, forKey: .letterSpacing) ?? 0
    }
}

public struct SharedLayoutFlatBox: Encodable {
    public let id: String
    public let x: Double
    public let y: Double
    public let width: Double
    public let height: Double
}

public enum SharedLayoutFlatten {
    public static func flatten(_ box: SharedLayoutBox, into output: inout [SharedLayoutFlatBox]) {
        output.append(SharedLayoutFlatBox(id: box.id, x: box.x, y: box.y, width: box.width, height: box.height))
        for child in box.children { flatten(child, into: &output) }
    }

    public static func boxes(_ tree: SharedLayoutTree) -> [SharedLayoutFlatBox] {
        var output: [SharedLayoutFlatBox] = []
        flatten(tree.root, into: &output)
        return output
    }
}
