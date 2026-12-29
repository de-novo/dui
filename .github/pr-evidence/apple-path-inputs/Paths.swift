import SwiftUI
#if os(macOS)
import AppKit
typealias Bezier = NSBezierPath
#else
import UIKit
typealias Bezier = UIBezierPath
#endif

@MainActor func checkPaths() {
    let box = CGRect(x: 3, y: 4, width: 40, height: 32)
    let shape = Bezier(rect: box)
    let oval = Bezier(ovalIn: box)
    let copy = Bezier(cgPath: shape.cgPath)
    copy.cgPath = oval.cgPath
    print("copy", copy.cgPath.boundingBoxOfPath)
    shape.lineWidth = 3
    shape.miterLimit = 6
    shape.lineJoinStyle = .bevel
    shape.lineCapStyle = .square
    precondition(shape.lineWidth == 3 && shape.miterLimit == 6)
    precondition(shape.lineJoinStyle == .bevel && shape.lineCapStyle == .square)
    #if os(macOS)
    for cap in [NSBezierPath.LineCapStyle.butt, .round, .square] {
        shape.lineCapStyle = cap
        precondition(shape.lineCapStyle == cap)
    }
    for join in [NSBezierPath.LineJoinStyle.miter, .round, .bevel] {
        shape.lineJoinStyle = join
        precondition(shape.lineJoinStyle == join)
    }
    for fill in [NSBezierPath.WindingRule.evenOdd, .nonZero] {
        shape.windingRule = fill
        precondition(shape.windingRule == fill)
    }
    let rounded = Bezier(roundedRect: box, xRadius: 5, yRadius: 3)
    #else
    let rounded = Bezier(roundedRect: box, cornerRadius: 5)
    #endif
    let ellipse = Path(ellipseIn: box)
    print("ellipse", ellipse.cgPath.boundingBoxOfPath)
    let trimmed = Path { p in
        p.move(to: .zero)
        p.addLine(to: CGPoint(x: 100, y: 0))
    }.trimmedPath(from: 0.25, to: 0.75)
    print(trimmed.cgPath.boundingBoxOfPath)
    for (values, count, phase) in [([CGFloat(2),5,3],3,CGFloat(-1)),([3,4,9],2,6),([],0,0)] {
        values.withUnsafeBufferPointer { buffer in
            shape.setLineDash(buffer.baseAddress, count: count, phase: phase)
        }
        var stored = [CGFloat](repeating: 0, count: 16)
        var n = 0, offset: CGFloat = 0
        shape.getLineDash(&stored, count: &n, phase: &offset)
        print(Array(stored.prefix(n)), offset)
    }
    for path in [shape.cgPath, oval.cgPath, ellipse.cgPath, rounded.cgPath] {
        path.applyWithBlock { element in
            let e = element.pointee
            let count = [1,1,2,3,0][Int(e.type.rawValue)]
            print(e.type.rawValue, Array(UnsafeBufferPointer(start:e.points,count:count)))
        }
    }
}
checkPaths()
