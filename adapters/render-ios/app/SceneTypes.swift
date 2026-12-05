import CoreGraphics
import Foundation
import UIKit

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

    public var uiColor: UIColor {
        UIColor(red: red, green: green, blue: blue, alpha: alpha)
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

    public var isEmpty: Bool { top == nil && right == nil && bottom == nil && left == nil }
}
