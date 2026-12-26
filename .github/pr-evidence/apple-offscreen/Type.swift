// Offscreen macOS controls. No values are taken from a UIKit run.
import AppKit
import SwiftUI

let out = URL(fileURLWithPath: CommandLine.arguments[1])
let dims = CommandLine.arguments.dropFirst(2).map { Int($0)! }
let size = CGSize(width: dims[0], height: dims[1])
let scale = CGFloat(dims[2])
let url = URL(fileURLWithPath: "adapters/render-gpui/fonts/DroidSansFallback.ttf")
precondition(CTFontManagerRegisterFontsForURL(url as CFURL, .process, nil))
let fonts = CTFontManagerCreateFontDescriptorsFromURL(url as CFURL) as! [CTFontDescriptor]
let name = CTFontDescriptorCopyAttribute(fonts[0], kCTFontNameAttribute) as! String
let root = NSFont(name: name, size: 18)!
let local = NSFont(name: name, size: 23)!
let blue = NSColor(srgbRed: 0, green: 96.0/255, blue: 224.0/255, alpha: 1)
let bounds = CGRect(origin: .zero, size: size)

func render(_ key: String, _ facts: [String:Any], _ draw: (CGContext) -> Void) throws {
    let width = Int(size.width * scale), height = Int(size.height * scale)
    let ctx = CGContext(data: nil, width: width, height: height, bitsPerComponent: 8,
        bytesPerRow: width * 4, space: CGColorSpace(name: CGColorSpace.sRGB)!,
        bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    ctx.scaleBy(x: scale, y: scale)
    ctx.setFillColor(CGColor(gray: 1, alpha: 1))
    ctx.fill(bounds)
    draw(ctx)
    try Data(bytes: ctx.data!, count: width * height * 4)
        .write(to: out.appendingPathComponent(key + ".rgba"))
    try JSONSerialization.data(withJSONObject: facts, options: [.sortedKeys])
        .write(to: out.appendingPathComponent(key + ".json"))
}

// Record TextKit positions separately from the declarations. Only the
// declarations are given to the model, never these line or glyph positions.
func positions(_ string: NSAttributedString) -> [[CGFloat]] {
    let text = NSTextStorage(attributedString: string)
    let manager = NSLayoutManager()
    let container = NSTextContainer(size: CGSize(width: 320, height: 180))
    container.lineFragmentPadding = 0
    text.addLayoutManager(manager)
    manager.addTextContainer(container)
    manager.ensureLayout(for: container)
    return (0..<manager.numberOfGlyphs).compactMap { i in
        let at = manager.characterIndexForGlyph(at: i)
        if (string.string as NSString).character(at: at) == 10 { return nil }
        let position = manager.location(forGlyphAt: i)
        let rect = manager.lineFragmentRect(forGlyphAt: i, effectiveRange: nil)
        let used = manager.lineFragmentUsedRect(forGlyphAt: i, effectiveRange: nil)
        return [position.x + rect.minX, position.y + rect.minY, used.minY, used.width, used.height].map { $0 * scale }
    }
}

func sample(_ property: String, _ variant: String, _ amount: Int?, _ color: NSColor, _ key: String) throws {
    let content = property == "paragraphSpacingBefore" ? "港町\n街灯\n夜明け" : "海辺の灯台"
    let paragraph = NSMutableParagraphStyle()
    var face = local
    if let amount {
        if property == "fixedGlyphAdvance" {
            let descriptor = local.fontDescriptor.addingAttributes([.fixedAdvance: CGFloat(amount)])
            face = NSFont(descriptor: descriptor, size: local.pointSize)!
            precondition(face.fontDescriptor.object(forKey: .fixedAdvance) as? CGFloat == CGFloat(amount))
        } else if property == "paragraphSpacingBefore" {
            paragraph.paragraphSpacingBefore = CGFloat(amount)
        }
    }
    precondition(face.fontName == name && face.pointSize == 23)
    let text = NSMutableAttributedString(string: content, attributes: [
        .font: face, .paragraphStyle: paragraph, .foregroundColor: color
    ])
    var inputs: [String:Any] = ["text": content, "family": face.familyName!, "size": face.pointSize,
        "rootSize": root.pointSize, "color": key]
    if let amount { inputs["amount"] = amount }
    if property.hasPrefix("textDecoration") {
        let skip = amount ?? 0
        let first = property.hasSuffix("Start") ? skip : 0
        let range = NSRange(location: first, length: text.length - skip)
        text.addAttributes([.underlineStyle: NSUnderlineStyle.single.rawValue, .underlineColor: blue], range: range)
        if skip > 0 {
            let omit = NSRange(location: first == 0 ? range.length : 0, length: skip)
            let part = text.attributedSubstring(from: omit)
            inputs["amount"] = CTLineGetTypographicBounds(CTLineCreateWithAttributedString(part), nil, nil, nil)
        }
    }
    for unit in content.utf16 where unit != 10 {
        var glyph = CGGlyph(), code = unit
        precondition(CTFontGetGlyphsForCharacters(face, &code, &glyph, 1) && glyph != 0)
    }
    let info: [String:Any] = ["inputs":inputs, "positions":positions(text), "postscript":face.fontName]
    try render(key + "-" + property + "-" + variant, info) { ctx in
        NSGraphicsContext.saveGraphicsState()
        ctx.translateBy(x: 0, y: size.height)
        ctx.scaleBy(x: 1, y: -1)
        NSGraphicsContext.current = NSGraphicsContext(cgContext: ctx, flipped: true)
        text.draw(with: CGRect(x: 0, y: 0, width: 320, height: 180),
                  options: [.usesLineFragmentOrigin, .usesFontLeading])
        NSGraphicsContext.restoreGraphicsState()
    }
}

@MainActor
func leading(_ key: String, _ value: Font.Leading?) throws {
    let body = Font.custom(name, fixedSize: local.pointSize)
    let font = value.map { body.leading($0) } ?? body
    let text = "港町\n街灯\n夜明け"
    let content = Text(text).font(font).foregroundStyle(Color.black)
        .frame(width: size.width, height: size.height, alignment: .topLeading)
        .background(Color.white).environment(\.colorScheme, .light)
    let renderer = ImageRenderer(content: content)
    renderer.scale = scale
    let inputs: [String:Any] = ["family": local.familyName!, "size": local.pointSize,
        "rootSize": root.pointSize, "color":"black", "text":text]
    try render("black-fontLeading-" + key, ["inputs":inputs]) { ctx in
        renderer.render(rasterizationScale: scale) { measured, paint in
            precondition(measured == size)
            paint(ctx)
        }
    }
}

for (property, original) in [("fixedGlyphAdvance", 15), ("paragraphSpacingBefore", 10),
                             ("textDecorationInsetStart", 1), ("textDecorationInsetEnd", 1)] {
    for (key, color) in [("black", NSColor.black), ("blue", blue)] {
        for (variant, amount) in [("given", original), ("other", original*2), ("omitted", nil)] {
            try autoreleasepool { try sample(property, variant, amount, color, key) }
        }
    }
}
try MainActor.assumeIsolated {
    try leading("standard", .standard)
    try leading("tight", .tight)
    try leading("loose", .loose)
    try leading("omitted", nil)
}
