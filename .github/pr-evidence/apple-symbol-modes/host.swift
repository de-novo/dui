// Offscreen public SDK calls. A missing child modifier and a nil argument are distinct.
import SwiftUI
import AppKit

typealias Record = [String: Any]
let folder = URL(fileURLWithPath: CommandLine.arguments[1])
let inks = [[184, 56, 113, 255], [62, 143, 206, 255]]
let names = ["person.2.fill", "square.stack.3d.up.fill"]

func fact(_ path: String, _ value: Any) -> Record {
    ["platform": "macOS", "path": path, "value": value]
}

enum Mode: String {
    case off, reset, monochrome, hierarchical
    var setting: SymbolRenderingMode? {
        switch self {
        case .off: preconditionFailure("no call")
        case .reset: return nil
        case .monochrome: return .monochrome
        case .hierarchical: return .hierarchical
        }
    }
    var facts: [Record] {
        if self == .off { return [] }
        let input: Any = self == .reset ? NSNull() as Any : rawValue as Any
        return [fact("SwiftUICore.View.symbolRenderingMode(_:)", input)]
    }
}

// Use View's environment modifier, not the overload on Image.
@MainActor @ViewBuilder
func apply<V: View>(_ mode: Mode, to content: V) -> some View {
    if mode == .off { content } else { content.symbolRenderingMode(mode.setting) }
}

@MainActor
func symbol(_ canvas: CGSize, _ scale: Int, _ index: Int, _ parent: Mode, _ child: Mode, resize: Bool = false) -> (Record, CGImage) {
    let name = resize && index == 0 ? "person.3.sequence.fill" : names[index], ink = inks[index]
    let color = Color(.sRGB, red: Double(ink[0])/255, green: Double(ink[1])/255, blue: Double(ink[2])/255)
    let size: CGFloat = 100
    let image = NSImage(systemSymbolName: name, accessibilityDescription: nil)!
        .withSymbolConfiguration(.init(pointSize: size, weight: .regular, scale: .medium))!
    let frame = CGSize(width: image.alignmentRect.width, height: image.size.height)
    let source = Image(systemName: name)
    let picture = (resize ? source.resizable() : source)
        .frame(width: frame.width, height: frame.height)
        .font(.system(size: size))
        .foregroundColor(color)
    let content = apply(child, to: picture)
        .frame(width: canvas.width, height: canvas.height, alignment: .center)
        .symbolRenderingMode(parent.setting)
        .background(Color.white)
        .environment(\.colorScheme, .light)
    let renderer = ImageRenderer(content: content)
    renderer.scale = CGFloat(scale)
    let facts = [
        fact("SwiftUICore.View.font(_:)", ["size": ["value": size, "unit": "dp"]]),
        fact("SwiftUICore.View.foregroundColor(_:)", ink)
    ] + child.facts
    return (["name": name, "resizable": resize, "parent": parent.facts, "child": facts,
             "width": frame.width, "height": frame.height], renderer.cgImage!)
}

func context(_ size: CGSize, _ scale: Int) -> CGContext {
    let w = Int(size.width) * scale, h = Int(size.height) * scale
    return CGContext(data: nil, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w*4,
                     space: CGColorSpace(name: CGColorSpace.sRGB)!,
                     bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
}

func png(_ image: CGImage) -> Data {
    NSBitmapImageRep(cgImage: image).representation(using: .png, properties: [:])!
}

@MainActor
func tint(_ canvas: CGSize, _ scale: Int, _ index: Int, _ variant: String) -> (Record, CGImage) {
    let size = CGSize(width: 100, height: 100)
    let mask = context(size, 1)
    mask.setFillColor(NSColor.black.cgColor)
    mask.fill(CGRect(x: 8, y: 12, width: 84, height: 76))
    mask.clear(CGRect(x: 20, y: 24, width: 60, height: 52))
    let bitmap = mask.makeImage()!
    let image = NSImage(cgImage: bitmap, size: size)
    image.isTemplate = true
    let view = NSImageView(frame: CGRect(origin: .zero, size: size))
    view.image = image
    view.appearance = NSAppearance(named: .aqua)!
    let path = "AppKit.NSImageView.contentTintColor"
    var facts = [fact("AppKit.NSImage.template", image.isTemplate)]
    if variant != "absent" && variant != "default" {
        let ink = inks[index]
        view.contentTintColor = NSColor(srgbRed: CGFloat(ink[0])/255, green: CGFloat(ink[1])/255,
                                        blue: CGFloat(ink[2])/255, alpha: 1)
        facts.append(fact(path, ink))
    }
    if variant == "reset" || variant == "default" {
        view.contentTintColor = nil
        facts.append(fact(path, NSNull()))
    }
    precondition((view.contentTintColor != nil) == (variant == "off"))
    let ctx = context(canvas, scale)
    ctx.scaleBy(x: CGFloat(scale), y: CGFloat(scale))
    ctx.setFillColor(NSColor.white.cgColor)
    ctx.fill(CGRect(origin: .zero, size: canvas))
    ctx.translateBy(x: (canvas.width-size.width)/2, y: (canvas.height-size.height)/2)
    let graphics = NSGraphicsContext(cgContext: ctx, flipped: false)
    view.displayIgnoringOpacity(view.bounds, in: graphics)
    return (["template": png(bitmap).base64EncodedString(), "parent": [], "child": facts,
             "width": size.width, "height": size.height], ctx.makeImage()!)
}

@MainActor
func capture() throws {
    var rows: [Record] = []
    for (w, h) in [(390, 844), (1440, 920)] {
        let canvas = CGSize(width: w, height: h)
        for scale in [1, 2] {
            for i in 0...1 {
                func save(_ series: String, _ variant: String, _ render: () -> (Record, CGImage)) throws {
                    try autoreleasepool {
                        let (facts, image) = render()
                        let id = "\(series)-\(w)-\(scale)-\(i)-\(variant)"
                        precondition(image.width == w*scale && image.height == h*scale)
                        let ctx = context(canvas, scale)
                        ctx.draw(image, in: CGRect(x: 0, y: 0, width: w*scale, height: h*scale))
                        try png(ctx.makeImage()!).write(to: folder.appendingPathComponent(id + "-sdk.png"))
                        rows.append(["id": id, "series": series, "variant": variant, "index": i,
                                     "width": w, "height": h, "scale": scale, "facts": facts])
                    }
                }
                for parent in [Mode.hierarchical, .monochrome] {
                    for child in [Mode.off, .reset, .monochrome, .hierarchical] {
                        try save(parent.rawValue, child.rawValue) { symbol(canvas, scale, i, parent, child) }
                    }
                }
                // No resizing declaration is converted. Retain this failing probe separately.
                for child in [Mode.off, .reset] {
                    try save("resizable", child.rawValue) {
                        symbol(canvas, scale, i, .hierarchical, child, resize: true)
                    }
                }
                for variant in ["off", "reset", "absent", "default"] {
                    try save("tint", variant) { tint(canvas, scale, i, variant) }
                }
            }
        }
    }
    try JSONSerialization.data(withJSONObject: rows, options: [.sortedKeys])
        .write(to: folder.appendingPathComponent("facts.json"))
}

try MainActor.assumeIsolated { try capture() }
