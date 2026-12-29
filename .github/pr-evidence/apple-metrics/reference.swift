// Offscreen AppKit and QuartzCore controls. Only the SDK sees the solved frames.
import AppKit
import Metal
import QuartzCore

typealias Row = [String: Any]
let out = URL(fileURLWithPath: CommandLine.arguments[1])
let fontURL = URL(fileURLWithPath: "adapters/render-gpui/fonts/DroidSansFallback.ttf")
precondition(CTFontManagerRegisterFontsForURL(fontURL as CFURL, .process, nil))
let descriptor = CTFontManagerCreateFontDescriptorsFromURL(fontURL as CFURL) as! [CTFontDescriptor]
let postscript = CTFontDescriptorCopyAttribute(descriptor[0], kCTFontNameAttribute) as! String
let device = MTLCreateSystemDefaultDevice()!
let queue = device.makeCommandQueue()!
let space = CGColorSpace(name: CGColorSpace.sRGB)!
let blue = NSColor(srgbRed: 0, green: 96.0/255, blue: 224.0/255, alpha: 1).cgColor

final class Control: NSTextField {
    override var isFlipped: Bool { true }
    var edges = NSEdgeInsets()
    override var alignmentRectInsets: NSEdgeInsets { edges }
}

func font(_ view: Control, _ size: CGFloat) -> Row {
    view.font = NSFont(name: postscript, size: size)!
    let face = view.font!
    precondition(face.fontName == postscript && face.pointSize == size)
    return ["familyName": face.familyName!, "pointSize": Int(face.pointSize)]
}

func rectangle(_ r: CGRect) -> [Int] {
    [r.minX, r.minY, r.width, r.height].map { Int(exactly: $0)! }
}

func align(_ parent: Control, _ item: Control, _ values: [CGFloat], _ sized: Bool, _ rtl: Bool) -> Row {
    item.edges = NSEdgeInsets(top: values[0], left: values[1], bottom: values[2], right: values[3])
    item.translatesAutoresizingMaskIntoConstraints = false
    // Use physical anchors for the RTL control. Only the mapping from
    // physical insets to start/end changes direction.
    let start = rtl ? parent.leftAnchor : parent.leadingAnchor
    let anchors = [
        (rtl ? item.leftAnchor : item.leadingAnchor).constraint(equalTo: start, constant: 32),
        item.topAnchor.constraint(equalTo: parent.topAnchor, constant: 40),
    ] + (sized ? [
        item.widthAnchor.constraint(equalToConstant: 96),
        item.heightAnchor.constraint(equalToConstant: 64),
    ] : [
        (rtl ? item.rightAnchor : item.trailingAnchor).constraint(equalTo: start, constant: 128),
        item.bottomAnchor.constraint(equalTo: parent.topAnchor, constant: 104),
    ])
    NSLayoutConstraint.activate(anchors)
    parent.layoutSubtreeIfNeeded()
    let alignment = item.alignmentRect(forFrame: item.frame)
    let constants = anchors.map { Int(exactly: $0.constant)! }
    let edges = [alignment.minX, alignment.minY, alignment.maxX, alignment.maxY]
    precondition((sized ? rectangle(alignment) : edges.map { Int($0) }) == constants)
    precondition(item.frame(forAlignmentRect: alignment) == item.frame)
    let e = item.alignmentRectInsets
    return ["anchors": constants, "insets": [e.top, e.left, e.bottom, e.right]]
}

func replicate(_ layer: CAReplicatorLayer, _ step: [CGFloat], _ boxes: inout Row) -> Row {
    layer.instanceCount = 4
    layer.instanceTransform = CATransform3DMakeTranslation(step[0], step[1], 0)
    let tile = CALayer()
    tile.frame = CGRect(x: 4, y: 4, width: 24, height: 16)
    tile.backgroundColor = blue
    layer.addSublayer(tile)
    let transform = CATransform3DGetAffineTransform(layer.instanceTransform)
    // The layout report keeps the last instance of an element. CARenderer
    // itself draws all instances, including when they overlap.
    var last = tile.frame
    for _ in 1..<layer.instanceCount { last = last.applying(transform) }
    boxes["case.0.0"] = rectangle(layer.convert(last, to: layer.superlayer))
    return ["count": layer.instanceCount, "step": [transform.tx, transform.ty],
            "frame": rectangle(layer.frame), "tile": rectangle(tile.frame)]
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

func capture(_ name: String, _ frame: CGRect, _ scale: Int, _ values: [CGFloat]) throws {
    let parent = Control(frame: frame)
    let item = Control(frame: .zero)
    parent.addSubview(item)
    var inputs: Row = ["rootFont": font(parent, 18), "localFont": font(item, 23)]
    var boxes: Row = ["case": rectangle(parent.frame)]
    CATransaction.begin()
    CATransaction.setDisableActions(true)
    let page = CALayer()
    page.frame = parent.frame
    page.backgroundColor = NSColor.white.cgColor
    if values.count == 4 {
        let rtl = name.hasPrefix("rtl")
        if rtl {
            for control in [parent, item] {
                control.userInterfaceLayoutDirection = .rightToLeft
                control.baseWritingDirection = .rightToLeft
                precondition(control.userInterfaceLayoutDirection == .rightToLeft)
            }
            inputs["rtl"] = true
        }
        if name.contains("frame") {
            let physical = CGRect(x: 32, y: 40, width: 96, height: 64)
            item.edges = NSEdgeInsets(top: values[0], left: values[1], bottom: values[2], right: values[3])
            item.frame = physical
            inputs["physical"] = rectangle(physical)
            inputs["alignment"] = ["insets": values]
        } else {
            inputs["alignment"] = align(parent, item, values, name.contains("dimensions"), rtl)
        }
        let layer = CALayer()
        layer.frame = item.frame
        layer.backgroundColor = blue
        page.addSublayer(layer)
    } else {
        item.frame = CGRect(x: 32, y: 40, width: 160, height: 48)
        let layer = CAReplicatorLayer()
        layer.frame = item.frame
        page.addSublayer(layer)
        inputs["copies"] = replicate(layer, values, &boxes)
    }
    boxes["case.0"] = rectangle(item.frame)
    let bytes = render(page, scale)
    let row: Row = ["inputs": inputs, "boxes": boxes]
    try bytes.write(to: out.appendingPathComponent(name + ".rgba"))
    try JSONSerialization.data(withJSONObject: row, options: [.sortedKeys])
        .write(to: out.appendingPathComponent(name + ".json"))
}

let size = CommandLine.arguments.dropFirst(2).prefix(3).map { Int($0)! }
let frame = CGRect(x: 0, y: 0, width: size[0], height: size[1])
let groups: [(String, [CGFloat])] = [("alignment", [4, 6, 2, 8]), ("copies", [32, 6])]
if CommandLine.arguments.last == "--dimensions" {
    try capture("dimensions", frame, size[2], groups[0].1)
    exit(0)
}
if CommandLine.arguments.contains("--sizing") {
    let base = groups[0].1
    for name in CommandLine.arguments.dropFirst(6) {
        try autoreleasepool { try capture(name, frame, size[2], base) }
        for i in base.indices {
            for (variant, amount) in [("zero", CGFloat.zero), ("other", base[i] * 2)] {
                var values = base
                values[i] = amount
                try autoreleasepool { try capture("\(name)-\(i)-\(variant)", frame, size[2], values) }
            }
        }
    }
    exit(0)
}
for (name, base) in groups {
    try autoreleasepool { try capture(name, frame, size[2], base) }
    for i in base.indices {
        for (variant, amount) in [("zero", CGFloat.zero), ("other", base[i] * 2)] {
            var values = base
            values[i] = amount
            try autoreleasepool { try capture("\(name)-\(i)-\(variant)", frame, size[2], values) }
        }
    }
}
