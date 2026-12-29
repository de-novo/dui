// TextKit on Mac Catalyst. Nothing is presented or read from a display.
import UIKit

precondition(ProcessInfo.processInfo.isMacCatalystApp)
let out = URL(fileURLWithPath: CommandLine.arguments[1])
let dims = CommandLine.arguments.dropFirst(2).map { Int($0)! }
let size = CGSize(width: dims[0], height: dims[1])
let scale = CGFloat(dims[2])
let url = URL(fileURLWithPath: "adapters/render-gpui/fonts/DroidSansFallback.ttf")
precondition(CTFontManagerRegisterFontsForURL(url as CFURL, .process, nil))
let fonts = CTFontManagerCreateFontDescriptorsFromURL(url as CFURL) as! [CTFontDescriptor]
let name = CTFontDescriptorCopyAttribute(fonts[0], kCTFontNameAttribute) as! String
let root = UIFont(name: name, size: 18)!
let local = UIFont(name: name, size: 23)!
let blue = UIColor(red: 0, green: 96.0 / 255, blue: 224.0 / 255, alpha: 1)
let bounds = CGRect(origin: .zero, size: size)
let frame = CGRect(x: 0, y: 0, width: 320, height: 180)
func box(_ rect: CGRect) -> [CGFloat] { [rect.minX, rect.minY, rect.width, rect.height] }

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
  let container = NSTextContainer(size: frame.size)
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

func sample(_ property: String, _ variant: String, _ amount: Int?, _ color: UIColor, _ key: String)
  throws
{
  let content = property == "paragraphSpacingBefore" ? "港町\n街灯\n夜明け" : "海辺の灯台"
  let paragraph = NSMutableParagraphStyle()
  var face = local
  if let amount {
    if property == "fixedGlyphAdvance" {
      let descriptor = local.fontDescriptor.addingAttributes([.fixedAdvance: CGFloat(amount)])
      face = UIFont(descriptor: descriptor, size: local.pointSize)
      precondition(face.fontDescriptor.object(forKey: .fixedAdvance) as? CGFloat == CGFloat(amount))
    } else if property == "paragraphSpacingBefore" {
      paragraph.paragraphSpacingBefore = CGFloat(amount)
    }
  }
  let family = face.familyName
  precondition(face.fontName == name && face.pointSize == 23)
  var attributes: [NSAttributedString.Key: Any] = [.font: face, .paragraphStyle: paragraph]
  attributes[.foregroundColor] = color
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
    "inputs": inputs, "canvas": box(bounds), "frame": box(frame), "positions": positions(text),
    "postscript": face.fontName,
  ]
  try render(key + "-" + property + "-" + variant, info) { ctx in
    ctx.translateBy(x: 0, y: size.height)
    ctx.scaleBy(x: 1, y: -1)
    UIGraphicsPushContext(ctx)
    defer { UIGraphicsPopContext() }
    text.draw(
      with: frame,
      options: [.usesLineFragmentOrigin, .usesFontLeading], context: nil)
  }
}

for (property, amount) in [("fixedGlyphAdvance", 24), ("paragraphSpacingBefore", 10)] {
  for (variant, value) in [("given", amount), ("other", amount * 2), ("omitted", nil)] {
    try autoreleasepool { try sample(property, variant, value, .black, "black") }
  }
  try sample(property, "omitted", nil, blue, "blue")
}
try sample("fixedGlyphAdvance", "overlap", 15, .black, "black")
try sample("fixedGlyphAdvance", "fractional", 30, .black, "black")
