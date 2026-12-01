import AppKit
import CoreGraphics
import Foundation

public struct RGBAColor {
    public var red: Double
    public var green: Double
    public var blue: Double
    public var alpha: Double

    public init(red: Double, green: Double, blue: Double, alpha: Double = 1) {
        self.red = red
        self.green = green
        self.blue = blue
        self.alpha = alpha
    }

    public init?(hex: String) {
        guard hex.hasPrefix("#") else { return nil }
        let digits = String(hex.dropFirst())
        guard digits.count == 6 || digits.count == 8 else { return nil }
        var value: UInt64 = 0
        guard Scanner(string: digits).scanHexInt64(&value) else { return nil }
        if digits.count == 6 {
            red = Double((value >> 16) & 0xff) / 255
            green = Double((value >> 8) & 0xff) / 255
            blue = Double(value & 0xff) / 255
            alpha = 1
        } else {
            red = Double((value >> 24) & 0xff) / 255
            green = Double((value >> 16) & 0xff) / 255
            blue = Double((value >> 8) & 0xff) / 255
            alpha = Double(value & 0xff) / 255
        }
    }

    public func multipliedAlpha(_ factor: Double) -> RGBAColor {
        RGBAColor(red: red, green: green, blue: blue, alpha: alpha * factor)
    }

    public var nsColor: NSColor {
        NSColor(srgbRed: red, green: green, blue: blue, alpha: alpha)
    }
}

public struct Affine2D: Sendable {
    public var a: Double
    public var b: Double
    public var c: Double
    public var d: Double
    public var tx: Double
    public var ty: Double

    public static let identity = Affine2D(a: 1, b: 0, c: 0, d: 1, tx: 0, ty: 0)

    public init(a: Double, b: Double, c: Double, d: Double, tx: Double, ty: Double) {
        self.a = a
        self.b = b
        self.c = c
        self.d = d
        self.tx = tx
        self.ty = ty
    }

    public static func translation(x: Double, y: Double) -> Affine2D {
        Affine2D(a: 1, b: 0, c: 0, d: 1, tx: x, ty: y)
    }

    public static func scale(x: Double, y: Double) -> Affine2D {
        Affine2D(a: x, b: 0, c: 0, d: y, tx: 0, ty: 0)
    }

    public static func rotation(degrees: Double) -> Affine2D {
        let radians = degrees * .pi / 180
        return Affine2D(a: cos(radians), b: sin(radians), c: -sin(radians), d: cos(radians), tx: 0, ty: 0)
    }

    /// Matrix multiplication for column-vector points: self(other(point)).
    public func concatenated(after other: Affine2D) -> Affine2D {
        Affine2D(
            a: a * other.a + c * other.b,
            b: b * other.a + d * other.b,
            c: a * other.c + c * other.d,
            d: b * other.c + d * other.d,
            tx: a * other.tx + c * other.ty + tx,
            ty: b * other.tx + d * other.ty + ty
        )
    }

    public func applying(to point: CGPoint) -> CGPoint {
        CGPoint(x: a * point.x + c * point.y + tx, y: b * point.x + d * point.y + ty)
    }

    public var cg: CGAffineTransform {
        CGAffineTransform(a: a, b: b, c: c, d: d, tx: tx, ty: ty)
    }
}

public struct CornerRadii: Sendable {
    public var topLeft: Double
    public var topRight: Double
    public var bottomRight: Double
    public var bottomLeft: Double

    public init(_ uniform: Double = 0) {
        topLeft = uniform
        topRight = uniform
        bottomRight = uniform
        bottomLeft = uniform
    }
}

public struct BorderEdge {
    public var width: Double
    public var color: RGBAColor
    public var style: String

    public init(width: Double, color: RGBAColor, style: String) {
        self.width = width
        self.color = color
        self.style = style
    }
}

public struct BorderEdges {
    public var top: BorderEdge?
    public var right: BorderEdge?
    public var bottom: BorderEdge?
    public var left: BorderEdge?

    public init(top: BorderEdge? = nil, right: BorderEdge? = nil, bottom: BorderEdge? = nil, left: BorderEdge? = nil) {
        self.top = top
        self.right = right
        self.bottom = bottom
        self.left = left
    }

    public var isEmpty: Bool {
        top == nil && right == nil && bottom == nil && left == nil
    }
}

public struct ShadowSpec {
    public var x: Double
    public var y: Double
    public var blur: Double
    public var spread: Double
    public var color: RGBAColor
    public var inset: Bool

    public init(x: Double, y: Double, blur: Double, spread: Double, color: RGBAColor, inset: Bool = false) {
        self.x = x
        self.y = y
        self.blur = blur
        self.spread = spread
        self.color = color
        self.inset = inset
    }
}

public struct DotPattern {
    public var radius: Double
    public var color: RGBAColor
    public var tileWidth: Double
    public var tileHeight: Double
}

public struct BoxPrimitive {
    public var id: String
    public var frame: CGRect
    public var fill: RGBAColor?
    public var radii: CornerRadii
    public var borders: BorderEdges
    public var shadows: [ShadowSpec]
    public var dotPattern: DotPattern?
    public var opacity: Double
    public var transform: Affine2D
    public var clip: CGRect?
    public var role: String?
    public var backdropBlur: Double?
    public var horizontalScrollbar: Bool
    public var verticalScrollbar: Bool

    public init(
        id: String,
        frame: CGRect,
        fill: RGBAColor? = nil,
        radii: CornerRadii = CornerRadii(),
        borders: BorderEdges = BorderEdges(),
        shadows: [ShadowSpec] = [],
        dotPattern: DotPattern? = nil,
        opacity: Double = 1,
        transform: Affine2D = .identity,
        clip: CGRect? = nil,
        role: String? = nil,
        backdropBlur: Double? = nil,
        horizontalScrollbar: Bool = false,
        verticalScrollbar: Bool = false
    ) {
        self.id = id
        self.frame = frame
        self.fill = fill
        self.radii = radii
        self.borders = borders
        self.shadows = shadows
        self.dotPattern = dotPattern
        self.opacity = opacity
        self.transform = transform
        self.clip = clip
        self.role = role
        self.backdropBlur = backdropBlur
        self.horizontalScrollbar = horizontalScrollbar
        self.verticalScrollbar = verticalScrollbar
    }
}

public struct FontSpec {
    public var families: [String]
    public var size: Double
    public var weight: Double
    public var italic: Bool
    public var opticalSize: Double?

    public init(families: [String] = [], size: Double = 16, weight: Double = 400, italic: Bool = false, opticalSize: Double? = nil) {
        self.families = families
        self.size = size
        self.weight = weight
        self.italic = italic
        self.opticalSize = opticalSize
    }
}

public struct TextLinePrimitive {
    public var text: String
    public var frame: CGRect
    public var font: FontSpec
    public var color: RGBAColor
    public var letterSpacing: Double
    public var wordSpacing: Double
    public var decoration: String?
    public var opacity: Double
    public var transform: Affine2D
    public var clip: CGRect?
}

public struct TextPrimitive {
    public var id: String
    public var lines: [TextLinePrimitive]

    public init(id: String, lines: [TextLinePrimitive]) {
        self.id = id
        self.lines = lines
    }
}

public struct PlaceholderPrimitive {
    public var frame: CGRect
    public var label: String
    public var opacity: Double
    public var transform: Affine2D
    public var clip: CGRect?
}

public enum ScenePrimitive {
    case box(BoxPrimitive)
    case text(TextPrimitive)
    case placeholder(PlaceholderPrimitive)
}

public struct RenderScene {
    public var width: Double
    public var height: Double
    public var background: RGBAColor
    public var primitives: [ScenePrimitive]

    public init(width: Double, height: Double, background: RGBAColor = RGBAColor(red: 1, green: 1, blue: 1), primitives: [ScenePrimitive]) {
        self.width = width
        self.height = height
        self.background = background
        self.primitives = primitives
    }
}
