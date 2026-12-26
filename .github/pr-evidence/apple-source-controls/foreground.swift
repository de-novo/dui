// Test whether SwiftUI's ForegroundStyle is interchangeable with a reference
// to the first color in the surrounding palette. These are all SDK pictures.
import SwiftUI

@MainActor
func render(_ size: CGSize, _ scale: CGFloat, _ slot: Int, _ variant: String) -> Data {
    let primary = Color(.sRGB, red: 0.8, green: 0.2, blue: 0.3)
    let second = Color(.sRGB, red: 0.1, green: 0.7, blue: 0.2)
    let third = Color(.sRGB, red: 0.3, green: 0.2, blue: 0.9)
    let symbol = Image(systemName: "person.3.sequence.fill")
        .symbolRenderingMode(.palette).font(.system(size: 100))
    let content = Group {
        switch (slot, variant) {
        case (1, "foreground"): symbol.foregroundStyle(primary, .foreground, third)
        case (2, "foreground"): symbol.foregroundStyle(primary, second, .foreground)
        case (1, "primary"): symbol.foregroundStyle(primary, primary, third)
        case (2, "primary"): symbol.foregroundStyle(primary, second, primary)
        case (_, "off"): symbol
        default: EmptyView()
        }
    }
    .foregroundStyle(primary, second, third)
    .frame(width: size.width, height: size.height)
    .background(Color.white)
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

func differences(_ a: Data, _ b: Data) -> Int {
    precondition(a.count == b.count)
    return a.withUnsafeBytes { a in
        b.withUnsafeBytes { b in
            let lhs = a.bindMemory(to: UInt32.self), rhs = b.bindMemory(to: UInt32.self)
            var count = 0
            for i in lhs.indices where lhs[i] != rhs[i] { count += 1 }
            return count
        }
    }
}

MainActor.assumeIsolated {
    print("width\theight\tscale\tslot\tforegroundOff\tprimaryOff\tforegroundPrimary")
    for (width, height) in [(390, 844), (1440, 920)] {
        let size = CGSize(width: width, height: height)
        for scale in [1, 2] {
            for slot in [1, 2] {
                autoreleasepool {
                    let off = render(size, CGFloat(scale), slot, "off")
                    let fg = render(size, CGFloat(scale), slot, "foreground")
                    let primary = render(size, CGFloat(scale), slot, "primary")
                    print(width, height, scale, slot, differences(fg, off), differences(primary, off),
                          differences(fg, primary), separator: "\t")
                }
            }
        }
    }
}
