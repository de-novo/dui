// Windowless macOS reference. The converter gets the authored inputs only.
import AppKit
import Metal
import QuartzCore

typealias Row = [String: Any]
let out = URL(fileURLWithPath: CommandLine.arguments[1])
let device = MTLCreateSystemDefaultDevice()!
let queue = device.makeCommandQueue()!
let space = CGColorSpace(name: CGColorSpace.sRGB)!
func rectangle(_ r: CGRect) -> [Int] {
    [r.minX, r.minY, r.width, r.height].map { Int(exactly: $0)! }
}
func render(_ page: CALayer, _ scale: Int) -> Data {
    let frame = page.frame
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
    return bytes
}

func save(_ name: String, _ pixels: Data, _ inputs: Row, _ observations: Row) throws {
    let data: Row = ["inputs": inputs.merging(["rootSize": NSFont.systemFontSize]) { _, v in v }, "observations": observations]
    try JSONSerialization.data(withJSONObject: data, options: [.sortedKeys])
        .write(to: out.appendingPathComponent(name + ".json"))
    try pixels.write(to: out.appendingPathComponent(name + ".rgba"))
}

func color(_ v: [Int]) -> CGColor {
    CGColor(colorSpace: space, components: v.map { CGFloat($0) / 255 })!
}

func copies(_ name: String, _ frame: CGRect, _ scale: Int, _ tint: [Int]?, outer: [Int]? = nil) throws {
    CATransaction.begin()
    CATransaction.setDisableActions(true)
    let page: CALayer
    if let outer {
        let parent = CAReplicatorLayer()
        parent.instanceColor = color(outer)
        precondition(parent.instanceCount == 1 && parent.instanceColor == color(outer))
        page = parent
    } else {
        page = CALayer()
    }
    page.frame = frame
    page.backgroundColor = color([255, 255, 255, 255])
    let group = CAReplicatorLayer()
    group.frame = CGRect(x: 32, y: 40, width: 320, height: 136)
    page.addSublayer(group)
    group.instanceCount = 4
    group.instanceTransform = CATransform3DMakeTranslation(80, 8, 0)
    let step = CATransform3DGetAffineTransform(group.instanceTransform)
    var inputs: Row = ["frame": rectangle(group.frame), "count": group.instanceCount,
                       "step": [step.tx, step.ty]]
    if let outer { inputs["outer"] = outer }
    if let tint {
        group.instanceColor = color(tint)
        precondition(group.instanceColor == color(tint))
        inputs["tint"] = tint
    }
    var boxes = ["case": rectangle(frame), "case.0": rectangle(group.frame)]
    let colors = [[255, 255, 255, 255], [32, 128, 224, 255]]
    var tiles = [Row]()
    for (i, value) in colors.enumerated() {
        let tile = CALayer()
        tile.frame = CGRect(x: 4, y: 4 + 56 * i, width: 64, height: 48)
        tile.backgroundColor = color(value)
        group.addSublayer(tile)
        tiles.append(["frame": rectangle(tile.frame), "color": value])
        var last = tile.frame
        for _ in 1..<group.instanceCount { last = last.applying(step) }
        boxes["case.0.\(i)"] = rectangle(group.convert(last, to: page))
    }
    inputs["tiles"] = tiles
    try save(name, render(page, scale), inputs, boxes)
}

NSApplication.shared.setActivationPolicy(.prohibited)
NSApp.appearance = NSAppearance(named: .aqua)
let size = CommandLine.arguments.dropFirst(2).prefix(3).map { Int($0)! }
let frame = CGRect(x: 0, y: 0, width: size[0], height: size[1])
let variants: [(String, [Int]?)] = [
    ("tint", [0, 255, 255, 255]), ("other", [255, 0, 255, 255]),
    ("white", [255, 255, 255, 255]), ("omitted", nil),
    ("mixed", [64, 192, 128, 255]), ("alpha", [0, 255, 255, 128]),
]
for (name, tint) in variants {
    try autoreleasepool { try copies(name, frame, size[2], tint) }
}

let outer = [64, 192, 128, 255]
try copies("nested", frame, size[2], outer, outer: outer)
try copies("removed", frame, size[2], nil, outer: outer)
try copies("alternate", frame, size[2], [255, 0, 255, 255], outer: outer)

func indicator(_ name: String, _ frame: CGRect, _ scale: Int,
               _ side: NSSlider.TickMarkPosition?, _ major: Int?, _ count: Int = 11) throws {
    let width = Int(frame.width) * scale, height = Int(frame.height) * scale
    let context = CGContext(data: nil, width: width, height: height,
                            bitsPerComponent: 8, bytesPerRow: width * 4, space: space,
                            bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    context.scaleBy(x: CGFloat(scale), y: CGFloat(scale))
    context.setFillColor(color([255, 255, 255, 255]))
    context.fill(frame)
    let control = NSLevelIndicator(frame: .zero)
    control.levelIndicatorStyle = .continuousCapacity
    control.minValue = 0
    control.maxValue = 10
    control.doubleValue = 4
    control.numberOfTickMarks = count
    var inputs: Row = ["ticks": count, "value": control.doubleValue, "min": control.minValue,
                       "max": control.maxValue, "style": "continuousCapacity"]
    if let side {
        control.tickMarkPosition = side
        inputs["side"] = side == .above ? "above" : "below"
    }
    if let major {
        control.numberOfMajorTickMarks = major
        inputs["major"] = major
    }
    let box = CGRect(x: 32, y: 40, width: frame.width - (count == 11 ? 70 : 71), height: 23)
    inputs["frame"] = rectangle(box)
    control.frame = CGRect(x: box.minX, y: frame.height - box.maxY, width: box.width, height: box.height)
    precondition(!control.isFlipped && control.numberOfTickMarks == count)
    context.translateBy(x: box.minX, y: frame.height - box.maxY)
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = NSGraphicsContext(cgContext: context, flipped: false)
    control.cell!.draw(withFrame: control.bounds, in: control)
    NSGraphicsContext.restoreGraphicsState()
    let marks = (0..<count).map { i in
        let r = control.rectOfTickMark(at: i)
        return rectangle(CGRect(x: r.minX, y: frame.height - r.maxY,
                                width: r.width, height: r.height))
    }
    let observations: Row = ["marks": marks, "frame": rectangle(CGRect(x: control.frame.minX, y: frame.height - control.frame.maxY, width: control.frame.width, height: control.frame.height)),
                             "major": control.numberOfMajorTickMarks,
                             "intrinsicHeight": control.intrinsicContentSize.height,
                             "side": control.tickMarkPosition == .above ? "above" : "below"]
    try save(name, Data(bytes: context.data!, count: width * height * 4), inputs, observations)
}

try indicator("above", frame, size[2], .above, 3)
try indicator("below", frame, size[2], .below, 3)
try indicator("default", frame, size[2], nil, 3)
try indicator("ends", frame, size[2], .above, 2)
try indicator("uneven", frame, size[2], .above, 4)
try indicator("minor", frame, size[2], .above, 0)
try indicator("all", frame, size[2], .above, 1)
try indicator("plain", frame, size[2], .above, nil)
try indicator("one", frame, size[2], .above, 3, 1)
try indicator("fraction", frame, size[2], .below, 3, 8)
