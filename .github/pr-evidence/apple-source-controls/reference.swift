// Offline macOS reference. Capture the binding at the call site, never infer
// a reference from two colors which happen to be equal.
import AppKit
import Metal
import QuartzCore

typealias Row = [String: Any]
let out = URL(fileURLWithPath: CommandLine.arguments[1])
let space = CGColorSpace(name: CGColorSpace.sRGB)!
let device = MTLCreateSystemDefaultDevice()!
let queue = device.makeCommandQueue()!
let foregrounds = [[184, 56, 113], [62, 143, 206]]
let variants = ["off", "bound", "literal"]
let alternate = [201, 144, 13]

func color(_ rgb: [Int]) -> NSColor {
    NSColor(srgbRed: CGFloat(rgb[0]) / 255, green: CGFloat(rgb[1]) / 255,
            blue: CGFloat(rgb[2]) / 255, alpha: 1)
}

func rgb(_ c: CGColor) -> [Int] {
    precondition(c.colorSpace == space && c.alpha == 1)
    return c.components!.prefix(3).map { Int(($0 * 255).rounded()) }
}

func rectangle(_ r: CGRect) -> [Int] {
    [r.minX, r.minY, r.width, r.height].map { Int(exactly: $0)! }
}

// The inner layer explicitly reads its parent's multiplier. Leaving the
// assignment out tests the SDK default, not another form of inheritance.
func copies(_ frame: CGRect, _ scale: Int, _ ink: [Int], _ variant: String) -> (Row, Data) {
    CATransaction.begin()
    CATransaction.setDisableActions(true)
    let page = CALayer()
    page.frame = frame
    page.backgroundColor = NSColor.white.cgColor
    let outer = CAReplicatorLayer()
    outer.frame = CGRect(x: 24, y: 40, width: 240, height: 72)
    outer.instanceColor = color(ink).cgColor
    page.addSublayer(outer)
    let inner = CAReplicatorLayer()
    outer.addSublayer(inner)
    inner.frame = outer.bounds
    inner.instanceCount = 3
    inner.instanceTransform = CATransform3DMakeTranslation(72, 0, 0)
    let parent = inner.superlayer as! CAReplicatorLayer
    if variant == "bound" { inner.instanceColor = parent.instanceColor }
    if variant == "literal" { inner.instanceColor = color(alternate).cgColor }
    let tile = CALayer()
    tile.frame = CGRect(x: 8, y: 8, width: 52, height: 40)
    tile.backgroundColor = color([255, 255, 255]).cgColor
    inner.addSublayer(tile)
    let facts: Row = [
        "parent": rgb(parent.instanceColor!), "outer": rectangle(parent.frame),
        "inner": rectangle(inner.frame), "tile": rectangle(tile.frame),
        "fill": rgb(tile.backgroundColor!), "count": inner.instanceCount,
        "dx": Int(inner.instanceTransform.m41),
        "instanceColor": inner.instanceColor.map(rgb) ?? [],
        "binding": variant == "bound" ? "superlayer.instanceColor" : variant,
    ]
    let width = Int(frame.width) * scale, height = Int(frame.height) * scale
    let desc = MTLTextureDescriptor.texture2DDescriptor(
        pixelFormat: .rgba8Unorm, width: width, height: height, mipmapped: false)
    desc.usage = [.renderTarget, .shaderRead]
    desc.storageMode = .shared
    let texture = device.makeTexture(descriptor: desc)!
    let renderer = CARenderer(mtlTexture: texture, options: [
        kCARendererColorSpace: space, kCARendererMetalCommandQueue: queue])
    let root = CALayer()
    root.frame = CGRect(x: 0, y: 0, width: width, height: height)
    page.anchorPoint = .zero
    page.position = .zero
    page.transform = CATransform3DMakeScale(CGFloat(scale), CGFloat(scale), 1)
    root.addSublayer(page)
    renderer.layer = root
    renderer.bounds = root.bounds
    CATransaction.commit()
    CATransaction.flush()
    renderer.beginFrame(atTime: CACurrentMediaTime(), timeStamp: nil)
    renderer.addUpdate(root.bounds)
    renderer.render()
    renderer.endFrame()
    let fence = queue.makeCommandBuffer()!
    fence.commit()
    fence.waitUntilCompleted()
    precondition(fence.status == .completed)
    var bytes = Data(count: width * height * 4)
    bytes.withUnsafeMutableBytes { (p: UnsafeMutableRawBufferPointer) in
        texture.getBytes(p.baseAddress!, bytesPerRow: width * 4,
                         from: MTLRegionMake2D(0, 0, width, height), mipmapLevel: 0)
    }
    return (facts, bytes)
}

// The host supplies a palette to NSImage. The app can refer to the primary
// ink in another slot. AppKit receives resolved colors, not CSS keywords.
func palette(_ frame: CGRect, _ scale: Int, _ ink: [Int], _ variant: String,
             slot: Int) -> (Row, Data) {
    let name = "person.3.sequence.fill"
    let parent = [color(ink), color([28, 187, 61]), color([92, 39, 205])]
    var colors = parent
    if variant == "bound" { colors[slot] = parent[0] }
    if variant == "literal" { colors[slot] = color(alternate) }
    let size: CGFloat = 100
    let configuration = NSImage.SymbolConfiguration(pointSize: size, weight: .regular, scale: .medium)
        .applying(NSImage.SymbolConfiguration(paletteColors: colors))
    let image = NSImage(systemSymbolName: name, accessibilityDescription: nil)!
        .withSymbolConfiguration(configuration)!
    let rect = CGRect(origin: CGPoint(x: 30, y: 48), size: image.size)
    let width = Int(frame.width) * scale, height = Int(frame.height) * scale
    let rep = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: width, pixelsHigh: height,
        bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false,
        colorSpaceName: .deviceRGB, bytesPerRow: width * 4, bitsPerPixel: 32)!
    let context = NSGraphicsContext(bitmapImageRep: rep)!
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = context
    context.cgContext.scaleBy(x: CGFloat(scale), y: CGFloat(scale))
    NSColor.white.setFill()
    frame.fill()
    appearance.performAsCurrentDrawingAppearance {
        image.draw(in: CGRect(x: rect.minX, y: frame.height - rect.maxY,
                              width: rect.width, height: rect.height))
    }
    context.flushGraphics()
    NSGraphicsContext.restoreGraphicsState()
    let facts: Row = [
        "name": name, "size": Int(size), "frame": rectangle(rect), "slot": slot,
        "palette": parent.map { rgb($0.cgColor) }, "arguments": colors.map { rgb($0.cgColor) },
        "binding": variant == "bound" ? "palette[0]" : variant,
    ]
    return (facts, Data(bytes: rep.bitmapData!, count: width * height * 4))
}

let appearance = NSAppearance(named: .aqua)!
let rootFontSize = NSFont.systemFontSize
var rows: [Row] = []
for (width, height) in [(390, 844), (1440, 920)] {
    let frame = CGRect(x: 0, y: 0, width: width, height: height)
    for scale in [1, 2] {
        for (index, ink) in foregrounds.enumerated() {
            for (slot, series) in ["copies", "secondary", "tertiary"].enumerated() {
                for variant in variants {
                    try autoreleasepool {
                        let (facts, bytes) = slot == 0 ? copies(frame, scale, ink, variant)
                            : palette(frame, scale, ink, variant, slot: slot)
                        let id = "\(series)-\(width)-\(scale)-\(index)-\(variant)"
                        rows.append(["rootFontSize": rootFontSize, "appearance": appearance.name.rawValue, "id": id, "series": series, "width": width, "height": height,
                                     "scale": scale, "variant": variant, "ink": index, "facts": facts])
                        try bytes.write(to: out.appendingPathComponent(id + ".rgba"))
                    }
                }
            }
        }
    }
}
let data = try JSONSerialization.data(withJSONObject: rows, options: [.sortedKeys])
try data.write(to: out.appendingPathComponent("facts.json"))
