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
let lines = "Harbour\nLights\nAt dawn"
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

func textKit(_ advance: Bool, _ variant: String, _ amount: CGFloat?) throws {
    let property = advance ? "fixedGlyphAdvance" : "paragraphSpacingBefore"
    let content = advance ? "海辺の灯台" : "港町\n街灯\n夜明け"
    for unit in content.utf16 where unit != 10 {
        var glyph = CGGlyph(), code = unit
        precondition(CTFontGetGlyphsForCharacters(local, &code, &glyph, 1) && glyph != 0)
    }
    let paragraph = NSMutableParagraphStyle()
    var face = local
    if let amount {
        if advance {
            let descriptor = local.fontDescriptor.addingAttributes([.fixedAdvance: amount])
            face = NSFont(descriptor: descriptor, size: local.pointSize)!
            precondition(face.fontDescriptor.object(forKey: .fixedAdvance) as? CGFloat == amount)
        } else {
            paragraph.paragraphSpacingBefore = amount
        }
    }
    precondition(face.fontName == name && face.pointSize == 23)
    let string = NSAttributedString(string: content, attributes: [
        .font: face, .paragraphStyle: paragraph, .foregroundColor: blue
    ])
    var facts: [String: Any] = ["family": face.familyName!, "pointSize": face.pointSize,
        "rootSize": root.pointSize, "text": content, "property": property]
    if let amount { facts["amount"] = amount }
    try render(property + "-" + variant, facts) { ctx in
        NSGraphicsContext.saveGraphicsState()
        ctx.translateBy(x: 0, y: size.height)
        ctx.scaleBy(x: 1, y: -1)
        NSGraphicsContext.current = NSGraphicsContext(cgContext: ctx, flipped: true)
        string.draw(with: CGRect(x: 0, y: 0, width: 320, height: 180),
                    options: [.usesLineFragmentOrigin, .usesFontLeading])
        NSGraphicsContext.restoreGraphicsState()
    }
}

@MainActor
func title(_ variant: String, _ leading: Font.Leading?) throws {
    let font = leading.map { Font.title.leading($0) } ?? .title
    let content = Text(lines).font(font).foregroundStyle(Color(nsColor: blue))
        .frame(width: size.width, height: size.height, alignment: .topLeading)
        .background(Color.white).environment(\.colorScheme, .light)
    let renderer = ImageRenderer(content: content)
    renderer.scale = scale
    try render("fontLeading-" + variant, ["variant": variant, "text": lines]) { ctx in
        // Draw into the same sRGB destination as TextKit. Converting
        // an intermediate cgImage varied low bits at glyph edges.
        renderer.render(rasterizationScale: scale) { measured, paint in
            precondition(measured == size)
            paint(ctx)
        }
    }
}

for advance in [false, true] {
    let original: CGFloat = advance ? 15 : 10
    try textKit(advance, "given", original)
    try textKit(advance, "other", original*2)
    try textKit(advance, "omitted", nil)
}
try MainActor.assumeIsolated {
    try title("standard", .standard)
    try title("tight", .tight)
    try title("loose", .loose)
    try title("omitted", nil)
}
