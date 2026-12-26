// Use real container insets in ImageRenderer. There is no window or keyboard.
import SwiftUI

let out = URL(fileURLWithPath: CommandLine.arguments[1])
let dims = CommandLine.arguments.dropFirst(2).prefix(3).map { Int($0)! }
let width = dims[0], height = dims[1], scale = dims[2]
let inputs: [(String, Edge.Set)] = [
    ("omitted", []), ("auto", []), ("keyboard", .all), ("start", .leading),
    ("end", .trailing), ("top", .top), ("bottom", .bottom), ("start-end", .horizontal),
    ("all", .all), ("container", .all)
]

@MainActor
func save(_ rtl: Bool, _ name: String, _ edges: Edge.Set) throws {
    let color = Color(.sRGB, red: 0, green: 96.0 / 255, blue: 224.0 / 255)
    let panel = Group {
        switch name {
        case "omitted", "auto": color
        case "keyboard": color.ignoresSafeArea(.keyboard)
        case "container": color.ignoresSafeArea(.container)
        default: color.ignoresSafeArea(.all, edges: edges)
        }
    }
    .safeAreaPadding(EdgeInsets(top: 28, leading: 16, bottom: 32, trailing: 24))
    .frame(width: CGFloat(width), height: CGFloat(height))
    .background(Color.white)
    .environment(\.layoutDirection, rtl ? .rightToLeft : .leftToRight)
    .environment(\.colorScheme, .light)
    let renderer = ImageRenderer(content: panel)
    renderer.scale = CGFloat(scale)
    let ctx = CGContext(data: nil, width: width * scale, height: height * scale,
        bitsPerComponent: 8, bytesPerRow: width * scale * 4,
        space: CGColorSpace(name: CGColorSpace.sRGB)!,
        bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    ctx.scaleBy(x: CGFloat(scale), y: CGFloat(scale))
    renderer.render(rasterizationScale: CGFloat(scale)) { size, paint in
        precondition(size == CGSize(width: width, height: height))
        paint(ctx)
    }
    let file = (rtl ? "rtl-" : "ltr-") + "safe-" + name + ".rgba"
    try Data(bytes: ctx.data!, count: ctx.height * ctx.bytesPerRow)
        .write(to: out.appendingPathComponent(file))
}

try MainActor.assumeIsolated {
    let rtl = CommandLine.arguments[5] == "rtl"
    for (name, edges) in inputs {
        try autoreleasepool { try save(rtl, name, edges) }
    }
}
