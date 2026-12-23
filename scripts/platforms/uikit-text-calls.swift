// What the calls of TextKit 1 draw, for the drawing converters (docs/en/source-model.md,
// Drawings): each case draws a text through `NSLayoutManager`, writes the runs of glyphs, boxes
// and lines that the layout manager then has, and draws those again one by one. The two pictures
// are the same when the written facts are enough.
// `node scripts/platforms/drawing-measures.mjs textkit` runs it as a Mac Catalyst app.
import UIKit

typealias Facts = [String: Any]

let size = CGSize(width: 200, height: 120)
let format: UIGraphicsImageRendererFormat = {
  let format = UIGraphicsImageRendererFormat()
  format.scale = 2
  return format
}()

func picture(_ draw: (CGContext) -> Void) -> [UInt8] {
  let image = UIGraphicsImageRenderer(size: size, format: format).image { draw($0.cgContext) }.cgImage!
  var bytes = [UInt8](repeating: 0, count: image.width * image.height * 4)
  let onto = CGContext(
    data: &bytes, width: image.width, height: image.height, bitsPerComponent: 8, bytesPerRow: image.width * 4,
    space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
  onto.draw(image, in: CGRect(x: 0, y: 0, width: image.width, height: image.height))
  return bytes
}

func off(_ one: [UInt8], _ other: [UInt8]) -> Int { zip(one, other).map { abs(Int($0) - Int($1)) }.max()! }
func rounded(_ value: CGFloat) -> Double { (Double(value) * 1e4).rounded() / 1e4 }
func rect(_ box: CGRect) -> Facts { ["left": rounded(box.minX), "top": rounded(box.minY), "right": rounded(box.maxX), "bottom": rounded(box.maxY)] }
func color(_ value: UIColor) -> [Int] {
  var (r, g, b, a) = (CGFloat(0), CGFloat(0), CGFloat(0), CGFloat(0))
  value.getRed(&r, green: &g, blue: &b, alpha: &a)
  return [r, g, b, a].map { Int(($0 * 255).rounded()) }
}

/// The boxes of one color that a call draws: edges of whole pixels, or as far into the outer pixels
/// as those are covered.
func drawnBoxes(_ draw: () -> Void) -> [CGRect] {
  let (bytes, width) = (picture { _ in draw() }, Int(size.width * 2))
  let alpha = { (x: Int, y: Int) in CGFloat(bytes[(y * width + x) * 4 + 3]) / 255 }
  var open: [[CGFloat]: CGRect] = [:]
  var found: [CGRect] = []
  for y in 0...Int(size.height * 2) {
    var row: [[CGFloat]] = []
    var x = 0
    while y < Int(size.height * 2), x < width {
      guard alpha(x, y) > 0 else { x += 1; continue }
      let first = x
      while x < width, alpha(x, y) > 0 { x += 1 }
      row.append([CGFloat(first) + 1 - alpha(first, y), CGFloat(x) - 1 + alpha(x - 1, y)])
    }
    for (ends, box) in open where !row.contains(ends) {
      found.append(box)
      open[ends] = nil
    }
    for ends in row { open[ends] = CGRect(x: ends[0] / 2, y: open[ends]?.minY ?? CGFloat(y) / 2, width: (ends[1] - ends[0]) / 2, height: (open[ends]?.height ?? 0) + 0.5) }
  }
  return found.sorted { ($0.minY, $0.minX) < ($1.minY, $1.minX) }
}

/// Keeps what the layout manager hands to its own drawing methods. The color of a line is that of its text.
final class Watched: NSLayoutManager {
  /// Backgrounds, whose edges are not smoothed.
  var boxes: [(CGRect, UIColor)] = []
  /// What lies under, over or through the text.
  var lines: [(CGRect, UIColor)] = []
  var glyphs: [(CGGlyph, CGPoint, UIFont)] = []
  func forget() { (boxes, lines, glyphs) = ([], [], []) }
  var moves: (CGPoint) -> CGPoint = { $0 }

  override func fillBackgroundRectArray(_ rects: UnsafePointer<CGRect>, count: Int, forCharacterRange characters: NSRange, color: UIColor) {
    for index in 0..<count { boxes.append((rects[index], color)) }
    super.fillBackgroundRectArray(rects, count: count, forCharacterRange: characters, color: color)
  }

  private func line(_ glyphs: NSRange, _ draw: () -> Void) {
    let color = textStorage!.attribute(.foregroundColor, at: characterIndexForGlyph(at: glyphs.location), effectiveRange: nil) as! UIColor
    lines += drawnBoxes { color.set(); draw() }.map { ($0, color) }
    draw()
  }

  override func drawUnderline(forGlyphRange glyphs: NSRange, underlineType: NSUnderlineStyle, baselineOffset: CGFloat, lineFragmentRect: CGRect, lineFragmentGlyphRange: NSRange, containerOrigin: CGPoint) {
    line(glyphs) { super.drawUnderline(forGlyphRange: glyphs, underlineType: underlineType, baselineOffset: baselineOffset, lineFragmentRect: lineFragmentRect, lineFragmentGlyphRange: lineFragmentGlyphRange, containerOrigin: containerOrigin) }
  }

  override func drawStrikethrough(forGlyphRange glyphs: NSRange, strikethroughType: NSUnderlineStyle, baselineOffset: CGFloat, lineFragmentRect: CGRect, lineFragmentGlyphRange: NSRange, containerOrigin: CGPoint) {
    line(glyphs) { super.drawStrikethrough(forGlyphRange: glyphs, strikethroughType: strikethroughType, baselineOffset: baselineOffset, lineFragmentRect: lineFragmentRect, lineFragmentGlyphRange: lineFragmentGlyphRange, containerOrigin: containerOrigin) }
  }

  override func showCGGlyphs(_ shown: UnsafePointer<CGGlyph>, positions: UnsafePointer<CGPoint>, count: Int, font: UIFont, textMatrix: CGAffineTransform, attributes: [NSAttributedString.Key: Any] = [:], in context: CGContext) {
    let places = (0..<count).map { moves(positions[$0]) }
    let onto = context.ctm.concatenating(CGAffineTransform(a: 0.5, b: 0, c: 0, d: -0.5, tx: 0, ty: size.height))
    glyphs += (0..<count).map { (shown[$0], places[$0].applying(onto), font) }
    super.showCGGlyphs(shown, positions: places, count: count, font: font, textMatrix: textMatrix, attributes: attributes, in: context)
  }
}

/// Puts the glyph of a Z in place of the first one.
final class Swap: NSObject, NSLayoutManagerDelegate {
  func layoutManager(_ manager: NSLayoutManager, shouldGenerateGlyphs glyphs: UnsafePointer<CGGlyph>, properties: UnsafePointer<NSLayoutManager.GlyphProperty>, characterIndexes: UnsafePointer<Int>, font: UIFont, forGlyphRange range: NSRange) -> Int {
    var own = (0..<range.length).map { glyphs[$0] }
    if range.location == 0 { CTFontGetGlyphsForCharacters(font, [UniChar(90)], &own, 1) }
    manager.setGlyphs(own, properties: properties, characterIndexes: characterIndexes, font: font, forGlyphRange: range)
    return range.length
  }
}
let swapping = Swap()

struct Laid {
  let storage: NSTextStorage
  let manager = Watched()
  let container = NSTextContainer(size: CGSize(width: 160, height: 1000))
  let origin = CGPoint(x: 10, y: 8)

  init(_ text: NSAttributedString) {
    storage = NSTextStorage(attributedString: text)
    container.lineFragmentPadding = 0
    manager.addTextContainer(container)
    storage.addLayoutManager(manager)
    manager.ensureLayout(for: container)
  }
  /// The pictures in the text, each with the box that the layout manager gives it, at whole pixels.
  func pictures() -> [(UIImage, CGRect)] {
    (0..<manager.numberOfGlyphs).compactMap { glyph in
      guard let found = storage.attribute(.attachment, at: manager.characterIndexForGlyph(at: glyph), effectiveRange: nil) as? NSTextAttachment else { return nil }
      let (fragment, place, size) = (manager.lineFragmentRect(forGlyphAt: glyph, effectiveRange: nil), manager.location(forGlyphAt: glyph), manager.attachmentSize(forGlyphAt: glyph))
      return (found.image!, CGRect(x: ((origin.x + fragment.minX + place.x) * 2).rounded() / 2, y: origin.y + fragment.minY + place.y - size.height, width: size.width, height: size.height))
    }
  }

  func swap() {
    manager.delegate = swapping
    let all = NSRange(location: 0, length: storage.length)
    manager.invalidateGlyphs(forCharacterRange: all, changeInLength: 0, actualCharacterRange: nil)
    manager.invalidateLayout(forCharacterRange: all, actualCharacterRange: nil)
    manager.ensureLayout(for: container)
  }
  var glyphs: NSRange { manager.glyphRange(for: container) }

  /// The glyphs that stand side by side with one look, each with the start of its baseline.
  func runs(_ range: NSRange) -> [(NSAttributedString, CGPoint)] {
    var found: [(NSRange, CGPoint)] = []
    var next: (glyph: Int, x: CGFloat) = (-1, 0)
    for glyph in range.location..<NSMaxRange(range) where !manager.notShownAttribute(forGlyphAt: glyph) {
      let character = manager.characterIndexForGlyph(at: glyph)
      let (fragment, place) = (manager.lineFragmentRect(forGlyphAt: glyph, effectiveRange: nil), manager.location(forGlyphAt: glyph))
      let start = CGPoint(x: origin.x + fragment.minX + place.x, y: origin.y + fragment.minY + place.y)
      var same = NSRange()
      _ = storage.attributes(at: character, longestEffectiveRange: &same, in: NSRange(location: 0, length: storage.length))
      if let (last, at) = found.last, next.glyph == glyph, at.y == start.y, NSMaxRange(last) == character, same.location <= last.location,
        abs(at.x + width(storage.attributedSubstring(from: last)) - start.x) < 0.01 {
        found[found.count - 1].0.length += 1
      } else {
        found.append((NSRange(location: character, length: 1), start))
      }
      next.glyph = glyph + 1
    }
    return found.map { (storage.attributedSubstring(from: $0.0), $0.1) }
  }
}

func width(_ text: NSAttributedString) -> CGFloat { CGFloat(CTLineGetTypographicBounds(CTLineCreateWithAttributedString(text), nil, nil, nil)) }

func again(_ text: NSAttributedString, _ at: CGPoint, _ context: CGContext) {
  let bare = NSMutableAttributedString(attributedString: text)
  for name in [NSAttributedString.Key.underlineStyle, .strikethroughStyle, .backgroundColor] { bare.removeAttribute(name, range: NSRange(location: 0, length: bare.length)) }
  context.saveGState()
  context.textMatrix = .identity
  context.translateBy(x: at.x, y: at.y)
  context.scaleBy(x: 1, y: -1)
  context.textPosition = .zero
  CTLineDraw(CTLineCreateWithAttributedString(bare), context)
  context.restoreGState()
}

func again(_ glyph: CGGlyph, _ at: CGPoint, _ font: UIFont, _ context: CGContext) {
  var (one, zero) = (glyph, CGPoint.zero)
  ink.setFill()
  context.saveGState()
  context.textMatrix = .identity
  context.translateBy(x: at.x, y: at.y)
  context.scaleBy(x: 1, y: -1)
  CTFontDrawGlyphs(font, &one, &zero, 1, context)
  context.restoreGState()
}

func fact(_ text: String, _ at: CGPoint, _ font: UIFont, _ paint: UIColor) -> Facts {
  ["text": text, "x": rounded(at.x), "y": rounded(at.y), "font": ["families": [font.familyName], "size": rounded(font.pointSize)], "paint": ["color": color(paint)]]
}

/// The character that a font shows as this glyph.
func character(_ glyph: CGGlyph, _ font: UIFont) -> String {
  let found = (32..<127 as Range<UniChar>).first { code in
    var (one, shown) = (code, CGGlyph(0))
    return CTFontGetGlyphsForCharacters(font, &one, &shown, 1) && shown == glyph
  }
  return String(UnicodeScalar(UInt8(found!)))
}

let plain: [NSAttributedString.Key: Any] = [.font: UIFont(name: "Helvetica", size: 17)!, .foregroundColor: UIColor(red: 0, green: 0, blue: 0.5, alpha: 1)]
func text(_ string: String, _ more: [NSAttributedString.Key: Any] = [:], _ range: NSRange? = nil) -> NSMutableAttributedString {
  let made = NSMutableAttributedString(string: string, attributes: plain)
  made.addAttributes(more, range: range ?? NSRange(location: 0, length: made.length))
  return made
}
let ink = plain[.foregroundColor] as! UIColor
let words = "Some words that go\nover three lines here"

/// A text around a red picture of 24 × 12 points.
func attached(_ words: String = "one two") -> NSAttributedString {
  let (made, picture) = (text(words), NSTextAttachment())
  picture.image = UIGraphicsImageRenderer(size: CGSize(width: 24, height: 12), format: format).image { UIColor.red.setFill(); $0.fill(CGRect(x: 0, y: 0, width: 24, height: 12)) }
  made.insert(NSAttributedString(attachment: picture), at: 3)
  made.addAttributes(plain, range: NSRange(location: 3, length: 1))
  return made
}

typealias Case = (name: String, text: NSAttributedString, change: (Laid) -> Void, range: NSRange?)
let cases: [Case] = [
  ("drawGlyphs", text(words), { _ in }, nil),
  ("drawGlyphs of a range", text(words), { _ in }, NSRange(location: 5, length: 21)),
  ("two looks", text(words, [.foregroundColor: UIColor.red, .font: UIFont(name: "Helvetica", size: 23)!], NSRange(location: 5, length: 5)), { _ in }, nil),
  ("drawBackground", text(words, [.backgroundColor: UIColor.yellow], NSRange(location: 5, length: 21)), { _ in }, nil),
  ("drawBackground of letters", text(words, [.backgroundColor: UIColor.yellow], NSRange(location: 1, length: 1)), { _ in }, nil),
  ("drawBackground of more letters", text(words, [.backgroundColor: UIColor.yellow], NSRange(location: 3, length: 4)), { _ in }, nil),
  ("drawBackground that lets through", text(words, [.backgroundColor: UIColor.yellow.withAlphaComponent(0.5)], NSRange(location: 2, length: 24)), { _ in }, nil),
  ("underline", text(words, [.underlineStyle: NSUnderlineStyle.single.rawValue], NSRange(location: 5, length: 5)), { _ in }, nil),
  ("thick underline", text(words, [.underlineStyle: NSUnderlineStyle.thick.rawValue], NSRange(location: 0, length: 4)), { _ in }, nil),
  ("double underline", text(words, [.underlineStyle: NSUnderlineStyle.double.rawValue], NSRange(location: 0, length: 4)), { _ in }, nil),
  ("strikethrough", text(words, [.strikethroughStyle: NSUnderlineStyle.single.rawValue], NSRange(location: 5, length: 5)), { _ in }, nil),
  ("setLocation", text(words), { $0.manager.setLocation(CGPoint(x: 70, y: 9), forStartOfGlyphRange: NSRange(location: 5, length: 5)) }, nil),
  ("setLineFragmentRect", text(words), { $0.manager.setLineFragmentRect(CGRect(x: 12, y: 5, width: 160, height: 30), forGlyphRange: NSRange(location: 0, length: 19), usedRect: CGRect(x: 12, y: 5, width: 150, height: 30)) }, nil),
  ("setNotShownAttribute", text(words), { $0.manager.setNotShownAttribute(true, forGlyphAt: 2) }, nil),
  ("setDrawsOutsideLineFragment", text(words), { $0.manager.setDrawsOutsideLineFragment(true, forGlyphAt: 2) }, nil),
  ("showCGGlyphs", text(words), { $0.manager.moves = { CGPoint(x: $0.x * 1.2, y: $0.y + 3) } }, nil),
  ("setGlyphs", text(words), { $0.swap() }, nil),
  ("an attachment", attached(), { _ in }, nil),
  ("an attachment after other letters", attached("all two"), { _ in }, nil),
  ("an attachment after more letters", attached("two two"), { _ in }, nil),
  ("an attachment after wide letters", attached("mow two"), { _ in }, nil),
  ("setAttachmentSize", attached(), { $0.manager.setAttachmentSize(CGSize(width: 12, height: 6), forGlyphRange: NSRange(location: 3, length: 1)) }, nil),
  ("setExtraLineFragmentRect", text(words), { $0.manager.setExtraLineFragmentRect(CGRect(x: 0, y: 60, width: 160, height: 20), usedRect: CGRect(x: 0, y: 60, width: 9, height: 20), textContainer: $0.container) }, nil),
]

@main struct Main {
  @MainActor static func main() throws {
    let rows = cases.map { name, text, change, range -> Facts in
      let laid = Laid(text)
      let manager = laid.manager
      let all = { (part: NSRange) in
        manager.drawBackground(forGlyphRange: part, at: laid.origin)
        manager.drawGlyphs(forGlyphRange: part, at: laid.origin)
      }
      let bare = picture { _ in all(laid.glyphs) }
      change(laid)
      manager.forget()
      let part = range ?? laid.glyphs
      let shown = picture { _ in all(part) }
      // Glyphs that the application moves or replaces are written one by one.
      let single = ["showCGGlyphs", "setGlyphs"].contains(name) ? manager.glyphs : nil
      let runs = single == nil ? laid.runs(part) : []
      let redrawn = picture { context in
        context.setShouldAntialias(false)
        for (box, fill) in manager.boxes { fill.setFill(); context.fill(box) }
        context.setShouldAntialias(true)
        for (run, at) in runs { again(run, at, context) }
        for (image, box) in laid.pictures() { image.draw(in: box) }
        for (glyph, at, font) in single ?? [] { again(glyph, at, font, context) }
        for (box, fill) in manager.lines { fill.setFill(); context.fill(box) }
      }
      let written = runs.map { run, at in fact(run.string, at, run.attribute(.font, at: 0, effectiveRange: nil) as! UIFont, run.attribute(.foregroundColor, at: 0, effectiveRange: nil) as! UIColor) }
      return [
        "name": name, "changes": off(bare, shown), "off": off(shown, redrawn),
        "value": [
          "boxes": manager.boxes.map { ["rect": rect($0), "paint": ["color": color($1), "antialias": false]] as Facts },
          "runs": written + (single ?? []).map { glyph, at, font in fact(character(glyph, font), at, font, ink) },
          "pictures": laid.pictures().map { ["asset": "picture", "rect": rect($1)] as Facts },
          "lines": manager.lines.map { ["rect": rect($0), "paint": ["color": color($1)]] as Facts },
        ],
      ]
    }
    let data = try JSONSerialization.data(withJSONObject: ["system": UIDevice.current.systemVersion, "rows": rows], options: [.sortedKeys, .prettyPrinted])
    FileHandle.standardOutput.write(data)
  }
}
