// Independent macOS SwiftUI control using the dimensions of corners-least.
// Keep the enclosing clip transparent so that only the inner edge contributes.
import SwiftUI

@MainActor
func capture(_ size: CGSize, _ scale: CGFloat, _ variant: String) -> Data {
    let tile = Color(.sRGB, red: 32.0/255, green: 144.0/255, blue: 72.0/255)
        .frame(width: 48, height: 32)
    let surrounding = RoundedRectangle(cornerRadius: 24)
    let content = Group {
        switch variant {
        case "given": tile.clipShape(ConcentricRectangle(corners: .concentric(minimum: 6)))
        case "other": tile.clipShape(ConcentricRectangle(corners: .concentric(minimum: 12)))
        case "zero": tile.clipShape(ConcentricRectangle(corners: .concentric(minimum: 0)))
        case "omitted": tile.clipped()
        default: EmptyView()
        }
    }
    .padding(20)
    .frame(width: 88, height: 72)
    .containerShape(surrounding)
    .clipShape(surrounding)
    .frame(width: size.width, height: size.height, alignment: .topLeading)
    .background(Color.white)
    .font(.system(size: 18))
    .environment(\.colorScheme, .light)
    let renderer = ImageRenderer(content: content)
    renderer.scale = scale
    let image = renderer.cgImage!
    let width = Int(size.width * scale), height = Int(size.height * scale)
    precondition(image.width == width && image.height == height)
    var bytes = Data(count: width * height * 4)
    bytes.withUnsafeMutableBytes { (p: UnsafeMutableRawBufferPointer) in
        let context = CGContext(data: p.baseAddress, width: width, height: height,
            bitsPerComponent: 8, bytesPerRow: width * 4, space: CGColorSpace(name: CGColorSpace.sRGB)!,
            bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
        context.draw(image, in: CGRect(x: 0, y: 0, width: width, height: height))
    }
    return bytes
}

let out = URL(fileURLWithPath: CommandLine.arguments[1])
let dimensions = CommandLine.arguments.dropFirst(2).map { Int($0)! }
let size = CGSize(width: dimensions[0], height: dimensions[1])
for name in ["given", "other", "zero", "omitted"] {
    try MainActor.assumeIsolated {
        try capture(size, CGFloat(dimensions[2]), name)
            .write(to: out.appendingPathComponent("corners-" + name + ".rgba"))
    }
}
