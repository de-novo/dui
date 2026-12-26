import SwiftUI

// Compile twice. Neither build creates a window or presents a controller.
#if targetEnvironment(macCatalyst)
  import UIKit
  typealias Face = UIFont
  typealias Ink = UIColor
#else
  import AppKit
  typealias Face = NSFont
  typealias Ink = NSColor
#endif

let out = URL(fileURLWithPath: CommandLine.arguments[1])
let dims = CommandLine.arguments.dropFirst(2).map { Int($0)! }
let size = CGSize(width: dims[0], height: dims[1])
let scale = CGFloat(dims[2])
let url = URL(fileURLWithPath: "adapters/render-gpui/fonts/DroidSansFallback.ttf")
precondition(CTFontManagerRegisterFontsForURL(url as CFURL, .process, nil))
let fonts = CTFontManagerCreateFontDescriptorsFromURL(url as CFURL) as! [CTFontDescriptor]
let name = CTFontDescriptorCopyAttribute(fonts[0], kCTFontNameAttribute) as! String
let root = Face(name: name, size: 18)!
let local = Face(name: name, size: 23)!
#if targetEnvironment(macCatalyst)
  let blue = UIColor(red: 0, green: 96.0 / 255, blue: 224.0 / 255, alpha: 1)
#else
  let blue = NSColor(srgbRed: 0, green: 96.0 / 255, blue: 224.0 / 255, alpha: 1)
#endif
let bounds = CGRect(origin: .zero, size: size)

func render(_ key: String, _ facts: [String: Any], _ draw: (CGContext) -> Void) throws {
  let width = Int(size.width * scale)
  let height = Int(size.height * scale)
  let ctx = CGContext(
    data: nil, width: width, height: height, bitsPerComponent: 8,
    bytesPerRow: width * 4, space: CGColorSpace(name: CGColorSpace.sRGB)!,
    bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
  ctx.scaleBy(x: scale, y: scale)
  ctx.setFillColor(CGColor(gray: 1, alpha: 1))
  ctx.fill(bounds)
  draw(ctx)
  try NSData(bytes: ctx.data!, length: width * height * 4).compressed(using: .zlib)
    .write(to: out.appendingPathComponent(key + ".deflate"), options: .atomic)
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
    return [position.x + rect.minX, position.y + rect.minY, used.minY, used.width, used.height].map
    { $0 * scale }
  }
}

func sample(_ property: String, _ variant: String, _ amount: Int?, _ color: Ink?, _ key: String)
  throws
{
  let content = property != "fixedGlyphAdvance" ? "港町\n街灯\n夜明け" : "海辺の灯台"
  let paragraph = NSMutableParagraphStyle()
  var face = local
  if let amount {
    if property == "fixedGlyphAdvance" {
      let descriptor = local.fontDescriptor.addingAttributes([.fixedAdvance: CGFloat(amount)])
      #if targetEnvironment(macCatalyst)
        face = UIFont(descriptor: descriptor, size: local.pointSize)
      #else
        face = NSFont(descriptor: descriptor, size: local.pointSize)!
      #endif
      precondition(face.fontDescriptor.object(forKey: .fixedAdvance) as? CGFloat == CGFloat(amount))
    } else if property == "paragraphSpacingBefore" {
      paragraph.paragraphSpacingBefore = CGFloat(amount)
    }
  }
  #if targetEnvironment(macCatalyst)
    if property == "fontLeading", variant != "omitted" {
      let trait: UIFontDescriptor.SymbolicTraits =
        variant == "tight" ? .traitTightLeading : .traitLooseLeading
      guard let descriptor = local.fontDescriptor.withSymbolicTraits(trait) else {
        print("unavailable leading", variant)
        return
      }
      face = UIFont(descriptor: descriptor, size: local.pointSize)
    }
    let family = face.familyName
  #else
    let family = face.familyName!
  #endif
  precondition(face.fontName == name && face.pointSize == 23)
  var attributes: [NSAttributedString.Key: Any] = [.font: face, .paragraphStyle: paragraph]
  if let color { attributes[.foregroundColor] = color }
  let text = NSAttributedString(string: content, attributes: attributes)
  var inputs: [String: Any] = [
    "text": content, "family": family, "size": face.pointSize,
    "rootSize": root.pointSize, "color": key,
  ]
  if let amount { inputs["amount"] = amount }
  for unit in content.utf16 where unit != 10 {
    var glyph = CGGlyph()
    var code = unit
    precondition(CTFontGetGlyphsForCharacters(face, &code, &glyph, 1) && glyph != 0)
  }
  let info: [String: Any] = [
    "inputs": inputs, "positions": positions(text), "postscript": face.fontName,
  ]
  #if targetEnvironment(macCatalyst)
    if property == "fontLeading" {
      print(variant, face.fontName, face.leading, face.fontDescriptor.symbolicTraits.rawValue)
    }
  #endif
  try render(key + "-" + property + "-" + variant, info) { ctx in
    #if !targetEnvironment(macCatalyst)
      NSGraphicsContext.saveGraphicsState()
    #endif
    ctx.translateBy(x: 0, y: size.height)
    ctx.scaleBy(x: 1, y: -1)
    #if targetEnvironment(macCatalyst)
      UIGraphicsPushContext(ctx)
      defer { UIGraphicsPopContext() }
    #else
      NSGraphicsContext.current = NSGraphicsContext(cgContext: ctx, flipped: true)
      defer { NSGraphicsContext.restoreGraphicsState() }
    #endif
    text.draw(
      with: CGRect(x: 0, y: 0, width: 320, height: 180),
      options: [.usesLineFragmentOrigin, .usesFontLeading], context: nil)
  }
}

#if !targetEnvironment(macCatalyst)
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
    let inputs: [String: Any] = [
      "family": local.familyName!, "size": local.pointSize,
      "rootSize": root.pointSize, "color": "black", "text": text,
    ]
    try render("black-fontLeading-" + key, ["inputs": inputs]) { ctx in
      renderer.render(rasterizationScale: scale) { measured, paint in
        precondition(measured == size)
        paint(ctx)
      }
    }
  }

#endif

for (property, original) in [("fixedGlyphAdvance", 15), ("paragraphSpacingBefore", 10)] {
  for (key, color) in [("black", Ink.black), ("blue", blue), ("default", nil)] {
    if property == "fixedGlyphAdvance" {
      try autoreleasepool { try sample(property, "separated", 24, color, key) }
    }
    for (variant, amount) in [("given", original), ("other", original * 2), ("omitted", nil)] {
      try autoreleasepool { try sample(property, variant, amount, color, key) }
    }
  }
}
#if targetEnvironment(macCatalyst)
  precondition(ProcessInfo.processInfo.isMacCatalystApp)
  for variant in ["tight", "loose", "omitted"] {
    try sample("fontLeading", variant, nil, .black, "black")
  }
#else
  try MainActor.assumeIsolated {
    try leading("standard", .standard)
    try leading("tight", .tight)
    try leading("loose", .loose)
    try leading("omitted", nil)
  }
#endif
