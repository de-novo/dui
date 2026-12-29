// Draw each completed source once, including the transparent parts inside its bounds.
import CoreGraphics
import Foundation

let directory = URL(fileURLWithPath: CommandLine.arguments[1])
let dims = CommandLine.arguments.dropFirst(2).map { Int($0)! }
let scale = dims[2]
let space = CGColorSpace(name: CGColorSpace.sRGB)!
func bitmap(_ width: Int, _ height: Int) -> CGContext {
    let ctx = CGContext(data: nil, width: width * scale, height: height * scale,
        bitsPerComponent: 8, bytesPerRow: width * scale * 4, space: space,
        bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    ctx.scaleBy(x: CGFloat(scale), y: CGFloat(scale))
    return ctx
}
func fill(_ ctx: CGContext, _ x: Int, _ y: Int, _ w: Int, _ h: Int, _ rgb: [CGFloat]) {
    ctx.setFillColor(CGColor(colorSpace: space, components: rgb.map { $0/255 } + [1])!)
    ctx.fill(CGRect(x: x, y: ctx.height / scale - y - h, width: w, height: h))
}
let source = bitmap(100, 80)
fill(source, 8, 8, 56, 40, [225, 75, 25])
fill(source, 40, 24, 56, 48, [175, 25, 150])
let image = source.makeImage()!
let modes: [(String, CGBlendMode?)] = [
    ("omitted", nil), ("normal", .normal), ("source", .copy), ("clear", .clear),
    ("source-in", .sourceIn), ("source-out", .sourceOut), ("source-atop", .sourceAtop),
    ("destination-in", .destinationIn), ("destination-out", .destinationOut),
    ("destination-over", .destinationOver), ("destination-atop", .destinationAtop),
    ("xor", .xor), ("plus", .plusLighter), ("plus-darker", .plusDarker),
]
for (key, mode) in modes {
    try autoreleasepool {
        let group = bitmap(160, 120)
        fill(group, 12, 16, 80, 72, [25, 125, 225])
        fill(group, 60, 36, 56, 40, [50, 175, 75])
        group.saveGState()
        if let mode { group.setBlendMode(mode) }
        group.draw(image, in: CGRect(x: 44, y: 16, width: 100, height: 80))
        group.restoreGState()
        fill(group, 16, 64, 130, 4, [0, 0, 0])
        let page = bitmap(dims[0], dims[1])
        fill(page, 0, 0, dims[0], dims[1], [255, 255, 255])
        page.setAlpha(0.8)
        page.draw(group.makeImage()!, in: CGRect(x: 20, y: dims[1] - 140, width: 160, height: 120))
        try Data(bytes: page.data!, count: page.bytesPerRow * page.height)
            .write(to: directory.appendingPathComponent(key + ".rgba"))
    }
}
