// Public AppKit calls only. The same bitmap is supplied to both image modes.
// Render the context controls over transparency to keep alpha observable.
import AppKit

let out = URL(fileURLWithPath: CommandLine.arguments[1])
let side = 72
let variants = [
    "initial", "tint", "reset", "nil",
    "parent", "parent-tint", "parent-reset", "copy",
    "parent-disabled", "disabled", "disabled-tint", "disabled-reset",
    "emphasis", "emphasis-tint", "emphasis-reset", "direct",
    "opposite", "secondary", "disabled-ink", "selected-ink"
]
let parentInk = [184, 56, 113, 255]
let childInk = [32, 126, 188, 255]
let background = [213, 217, 221, 255]
typealias Fact = [String: Any]

func color(_ ink: [Int]) -> NSColor {
    NSColor(srgbRed: CGFloat(ink[0])/255, green: CGFloat(ink[1])/255,
            blue: CGFloat(ink[2])/255, alpha: CGFloat(ink[3])/255)
}

func context(_ w: Int, _ h: Int, _ scale: Int) -> CGContext {
    let ctx = CGContext(data: nil, width: w*scale, height: h*scale, bitsPerComponent: 8,
                        bytesPerRow: w*scale*4, space: CGColorSpace(name: CGColorSpace.sRGB)!,
                        bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    ctx.scaleBy(x: CGFloat(scale), y: CGFloat(scale))
    return ctx
}

func save(_ image: CGImage, _ name: String) throws {
    let data = NSBitmapImageRep(cgImage: image).representation(using: .png, properties: [:])!
    try data.write(to: out.appendingPathComponent(name + ".png"))
}

// Opaque and translucent regions expose both replacement and alpha handling.
// Supply the matching density so resampling is not part of this comparison.
func source(_ scale: Int) -> CGImage {
    let ctx = context(side, side, scale)
    ctx.setFillColor(NSColor.black.cgColor)
    ctx.fill(CGRect(x: 8, y: 8, width: 56, height: 56))
    ctx.clear(CGRect(x: 16, y: 16, width: 40, height: 40))
    ctx.setAlpha(0.5)
    ctx.fill(CGRect(x: 24, y: 24, width: 24, height: 24))
    return ctx.makeImage()!
}

@MainActor
func draw(_ input: CGImage, _ scale: Int, _ dark: Bool, _ template: Bool,
          _ name: String) -> (CGImage, Fact) {
    let bounds = CGRect(x: 0, y: 0, width: side, height: side)
    let parent = NSImageView(frame: bounds)
    parent.appearance = NSAppearance(named: dark ? .darkAqua : .aqua)!
    let view = NSImageView(frame: bounds)
    let image = NSImage(cgImage: input, size: bounds.size)
    image.isTemplate = template
    view.image = image
    parent.addSubview(view)
    let hasParentTint = ["parent", "parent-tint", "parent-reset", "copy"].contains(name)
    if hasParentTint { parent.contentTintColor = color(parentInk) }
    if name == "parent-disabled" { parent.isEnabled = false }
    if name == "direct" { view.appearance = parent.effectiveAppearance }
    if name == "opposite" { view.appearance = NSAppearance(named: dark ? .aqua : .darkAqua)! }
    if ["disabled", "disabled-tint", "disabled-reset"].contains(name) { view.isEnabled = false }
    if name.hasPrefix("emphasis") { view.cell!.backgroundStyle = .emphasized }
    var assignments = [Any]()
    if name.hasSuffix("tint") || name.hasSuffix("reset") {
        view.contentTintColor = color(childInk)
        assignments.append(childInk)
    }
    if name == "nil" || name.hasSuffix("reset") {
        view.contentTintColor = nil
        assignments.append(NSNull())
    }
    if name == "copy" {
        view.contentTintColor = parent.contentTintColor
        assignments.append("parent.contentTintColor")
    }
    // Compare SDK roles by drawing them independently, never by picking a screen color.
    let roles: [String: (String, NSColor)] = [
        "secondary": ("secondaryLabelColor", .secondaryLabelColor),
        "disabled-ink": ("disabledControlTextColor", .disabledControlTextColor),
        "selected-ink": ("alternateSelectedControlTextColor", .alternateSelectedControlTextColor)
    ]
    if let (role, ink) = roles[name] {
        view.contentTintColor = ink
        assignments.append(role)
    }
    let ctx = context(side, side, scale)
    view.effectiveAppearance.performAsCurrentDrawingAppearance {
        view.displayIgnoringOpacity(view.bounds, in: NSGraphicsContext(cgContext: ctx, flipped: false))
    }
    let record: Fact = [
        "case": name, "template": view.image!.isTemplate, "parentEnabled": parent.isEnabled,
        "enabled": view.isEnabled, "emphasized": view.cell!.backgroundStyle == .emphasized,
        "parentTint": hasParentTint ? parentInk : [], "assignments": assignments,
        "hasTint": view.contentTintColor != nil, "parentAppearance": parent.effectiveAppearance.name.rawValue,
        "effective": view.effectiveAppearance.name.rawValue, "inheritsAppearance": view.appearance == nil
    ]
    return (ctx.makeImage()!, record)
}

@MainActor
func run() throws {
    var rows = [Fact]()
    for scale in [1, 2] {
        let bitmap = source(scale)
        try save(bitmap, "mask-\(scale)")
        for (w, h) in [(390, 844), (1440, 920)] {
            for dark in [false,true] {
                let mode = dark ? "dark" : "light"
                for template in [false, true] {
                    let id = "\(w)-\(scale)-\(mode)-" + (template ? "template" : "ordinary")
                    let sheet = context(w, h, scale)
                    var calls = [Fact]()
                    for (i, name) in variants.enumerated() {
                        try autoreleasepool {
                            let (image, facts) = draw(bitmap, scale, dark, template, name)
                            let x = w/2 - 135 + 90*(i%4) - side/2
                            let y = h/2 - 180 + 90*(i/4) - side/2
                            sheet.draw(image, in: CGRect(x: x, y: h-y-side, width: side, height: side))
                            calls.append(facts.merging(["x": x, "y": y]) { _, new in new })
                            if name == "initial" || (template && ["tint","reset"].contains(name)) {
                                let canvas = context(w, h, scale)
                                canvas.setFillColor(color(background).cgColor)
                                canvas.fill(CGRect(x: 0, y: 0, width: w, height: h))
                                canvas.draw(image, in: CGRect(x: (w-side)/2, y: (h-side)/2,
                                                             width: side, height: side))
                                try save(canvas.makeImage()!, id + "-" + name + "-sdk")
                            }
                        }
                    }
                    try save(sheet.makeImage()!, id)
                    rows.append(["id": id, "width": w, "height": h, "scale": scale, "scheme": mode,
                                 "side": side, "background": background, "calls": calls])
                }
            }
        }
    }
    try JSONSerialization.data(withJSONObject: rows, options: [.sortedKeys])
        .write(to: out.appendingPathComponent("facts.json"))
}
try MainActor.assumeIsolated { try run() }
