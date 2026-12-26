// Offscreen only. Images are SwiftUI's own draws, including every corner.
import AppKit
import SwiftUI

let directory = URL(fileURLWithPath: CommandLine.arguments[1])
let dims = CommandLine.arguments.dropFirst(2).map { Int($0)! }
let page = CGSize(width: dims[0], height: dims[1])
let scale = CGFloat(dims[2])
let faceURL = URL(fileURLWithPath: "adapters/render-gpui/fonts/DroidSansFallback.ttf")
precondition(CTFontManagerRegisterFontsForURL(faceURL as CFURL, .process, nil))
let root = NSFont(name: "DroidSansFallback", size: 18)!
let local = NSFont(name: "DroidSansFallback", size: 23)!
precondition(root.familyName == "Droid Sans Fallback" && local.familyName == root.familyName)

@MainActor
func save(_ key: String, _ body: some View) throws {
    let content = body.frame(width: page.width, height: page.height, alignment: .topLeading)
        .background(Color.white).font(Font(root)).environment(\.colorScheme, .light)
    let renderer = ImageRenderer(content: content)
    renderer.scale = scale
    let w = Int(page.width * scale), h = Int(page.height * scale)
    let ctx = CGContext(data: nil, width: w, height: h, bitsPerComponent: 8,
        bytesPerRow: w * 4, space: CGColorSpace(name: CGColorSpace.sRGB)!,
        bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    ctx.scaleBy(x: scale, y: scale)
    renderer.render(rasterizationScale: scale) { measured, paint in
        precondition(measured == page)
        paint(ctx)
    }
    try Data(bytes: ctx.data!, count: w * h * 4)
        .write(to: directory.appendingPathComponent(key + ".rgba"))
}

struct Panel: View {
    let solid: Bool
    let amount: CGFloat?
    let ink = Color(.sRGB, red: 0, green: 96.0/255, blue: 224.0/255)
    var tiles: some View {
        ZStack(alignment: .topLeading) {
            if solid { ink }
            else {
                Color.clear
                ForEach([0, 16, 40], id: \.self) { step in
                    ForEach(0..<4) { i in
                        ink.frame(width: 6, height: 6)
                            .offset(x: CGFloat(i % 2 == 0 ? step : 234 - step),
                                    y: CGFloat(i < 2 ? step : 194 - step))
                    }
                }
            }
        }.frame(width: 240, height: 200).font(Font(local))
    }
    var body: some View {
        let outer = RoundedRectangle(cornerRadius: 24)
        Group {
            if let amount {
                tiles.clipShape(ConcentricRectangle(corners: .concentric(minimum: .fixed(amount))))
            } else { tiles.clipped() }
        }
        .padding(20).frame(width: 280, height: 240)
        .containerShape(outer).clipShape(outer)
    }
}

struct Pair: View {
    var spacing: CGFloat?
    var pieces: some View {
        HStack(spacing: 10) {
            ForEach(0..<2) { _ in
                Color.clear.frame(width: 80, height: 60)
                    .glassEffect(.regular, in: RoundedRectangle(cornerRadius: 16, style: .circular))
            }
        }
    }
    var body: some View {
        Group {
            if let spacing { GlassEffectContainer(spacing: spacing) { pieces } }
            else { GlassEffectContainer { pieces } }
        }
        .padding(20)
        .background(LinearGradient(colors: [.blue, .orange], startPoint: .leading, endPoint: .trailing))
    }
}

try MainActor.assumeIsolated {
    for (name, amount) in [("given", CGFloat(40)), ("other", 88), ("omitted", nil), ("zero", 0)] {
        for solid in [true, false] {
            try save((solid ? "solid-" : "tiles-") + name, Panel(solid: solid, amount: amount))
        }
    }
    for (name, spacing) in [("narrow", CGFloat(4)), ("wide", 32), ("omitted", nil)] {
        try save("glass-" + name, Pair(spacing: spacing))
    }
}
