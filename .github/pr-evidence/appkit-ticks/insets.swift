// Offscreen AppKit layout. Use one guide to size the space on the tested side.
// The app draws a solid rectangle so that a moved edge is unambiguous.
import AppKit

final class Surface: NSView {
    override var isFlipped: Bool { true }
}
final class Tile: NSControl {
    override func draw(_ dirtyRect: NSRect) {
        NSColor(srgbRed: 0, green: 96/255, blue: 224/255, alpha: 1).setFill()
        bounds.fill()
    }
}

NSApplication.shared.setActivationPolicy(.prohibited)
let dir = URL(fileURLWithPath: CommandLine.arguments[1])
let args = CommandLine.arguments.dropFirst(2).map { Int($0)! }
let width = args[0], height = args[1], scale = args[2]

func capture(_ side: String, _ variant: String, _ constant: CGFloat?) throws {
    let screen = Surface(frame: CGRect(x: 0, y: 0, width: width, height: height))
    let tile = Tile(frame: .zero)
    tile.translatesAutoresizingMaskIntoConstraints = false
    screen.addSubview(tile)
    let gap = NSLayoutGuide()
    screen.addLayoutGuide(gap)
    let horizontal = side == "left" || side == "right"
    let dimension = horizontal ? gap.widthAnchor : gap.heightAnchor
    let size = horizontal ? screen.widthAnchor : screen.heightAnchor
    let before = constant == nil || side == "left" || side == "top"
    let spacing = constant.map {
        dimension.constraint(equalTo: size, multiplier: 0.5, constant: $0)
    } ?? dimension.constraint(equalToConstant: 0)
    let leading = [gap.leftAnchor.constraint(equalTo: screen.leftAnchor),
                   tile.leftAnchor.constraint(equalTo: gap.rightAnchor)]
    let trailing = [gap.rightAnchor.constraint(equalTo: screen.rightAnchor),
                    tile.rightAnchor.constraint(equalTo: gap.leftAnchor)]
    let top = [gap.topAnchor.constraint(equalTo: screen.topAnchor),
               tile.topAnchor.constraint(equalTo: gap.bottomAnchor)]
    let bottom = [gap.bottomAnchor.constraint(equalTo: screen.bottomAnchor),
                  tile.bottomAnchor.constraint(equalTo: gap.topAnchor)]
    let along = horizontal ? (before ? leading : trailing) : (before ? top : bottom)
    let across = horizontal ? [
        tile.topAnchor.constraint(equalTo: screen.topAnchor, constant: 24),
        gap.topAnchor.constraint(equalTo: screen.topAnchor),
        gap.heightAnchor.constraint(equalToConstant: 1)
    ] : [
        tile.leftAnchor.constraint(equalTo: screen.leftAnchor, constant: 24),
        gap.leftAnchor.constraint(equalTo: screen.leftAnchor),
        gap.widthAnchor.constraint(equalToConstant: 1)
    ]
    NSLayoutConstraint.activate(along + across + [
        spacing, tile.widthAnchor.constraint(equalToConstant: 64),
        tile.heightAnchor.constraint(equalToConstant: 40)
    ])
    screen.layoutSubtreeIfNeeded()
    precondition(!tile.hasAmbiguousLayout && !gap.hasAmbiguousLayout)
    let box = tile.frame
    let w = width * scale, h = height * scale
    let context = CGContext(data: nil, width: w, height: h, bitsPerComponent: 8,
                            bytesPerRow: 4 * w, space: CGColorSpace(name: CGColorSpace.sRGB)!,
                            bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    context.scaleBy(x: CGFloat(scale), y: CGFloat(scale))
    context.setFillColor(CGColor(gray: 1, alpha: 1))
    context.fill(screen.bounds)
    context.translateBy(x: box.minX, y: screen.frame.height - box.maxY)
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = NSGraphicsContext(cgContext: context, flipped: false)
    tile.draw(tile.bounds)
    NSGraphicsContext.restoreGraphicsState()
    let key = side + "-" + variant
    let row: [String: Any] = [
        "side": side, "variant": variant,
        "multiplier": spacing.multiplier, "constant": spacing.constant,
        "rootSize": NSFont.systemFontSize,
        "box": [box.minX, box.minY, box.width, box.height]
    ]
    try JSONSerialization.data(withJSONObject: row, options: [.sortedKeys])
        .write(to: dir.appendingPathComponent(key + ".json"))
    try Data(bytes: context.data!, count: w*h*4)
        .write(to: dir.appendingPathComponent(key + ".rgba"))
}
for side in ["left", "right", "top", "bottom"] {
    for (name, offset) in [("given", CGFloat(4)), ("other", CGFloat(28)), ("omitted", nil)] {
        try autoreleasepool { try capture(side, name, offset) }
    }
}
