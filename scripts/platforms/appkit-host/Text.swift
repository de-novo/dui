// Where a control draws its words, read from its picture: AppKit answers the title rect but
// not the inset its text system adds inside it. The same attributed string is drawn alone at
// a known origin, and the shift between the ink centres of the two drawings is where the
// control put its text.
import AppKit

/// The words a field shows, as attributes AppKit draws them with, the colour it names for its
/// string, and whether they are the placeholder. A secure field answers none.
func fieldText(_ field: NSTextField) -> (NSAttributedString, String?, Bool)? {
  guard let font = field.font else { return nil }
  let placeholder = field.stringValue.isEmpty
  let words: String
  if placeholder {
    guard let text = field.placeholderString, !text.isEmpty else { return nil }
    words = text
  } else if field is NSSecureTextField {
    // Its bullets are a shape of its own, not a glyph of its font, so no string drawn alone
    // matches them.
    return nil
  } else {
    words = field.stringValue
  }
  let string = NSAttributedString(string: words, attributes: [.font: font])
  // The colour of the string, as the field answers it, even while it shows its placeholder.
  let name = field.textColor.flatMap { $0.type == .catalog ? $0.colorNameComponent : nil }
  return (string, name, placeholder)
}

/// The coverage-weighted centre of the pixels inside `rect` (device pixels) that differ from
/// `background`, and the summed coverage.
func inkCentre(_ rep: NSBitmapImageRep, in rect: (Int, Int, Int, Int), background: [Int])
  -> (Double, Double, Double)?
{
  let (x0, y0, x1, y1) = rect
  var (sum, sx, sy) = (0.0, 0.0, 0.0)
  for y in max(0, y0)..<min(y1, rep.pixelsHigh) {
    for x in max(0, x0)..<min(x1, rep.pixelsWide) {
      let here = pixel(rep, x, y)
      let covered = Double((0..<3).map { abs(here[$0] - background[$0]) }.max()!) / 255
      (sum, sx, sy) = (sum + covered, sx + covered * Double(x), sy + covered * Double(y))
    }
  }
  return sum > 0 ? (sx / sum, sy / sum, sum) : nil
}

/// Where the text of `field` starts and where its baseline lies, in points from the frame's
/// top left, and the colour it is drawn in.
func textPlacement(_ field: NSTextField, in rep: NSBitmapImageRep, scale: CGFloat) -> Facts? {
  guard let (string, color, placeholder) = fieldText(field), let cell = field.cell else { return nil }
  // A large field's title rect reaches past its frame, onto the border drawn outside it.
  let title = cell.titleRect(forBounds: field.bounds).intersection(field.bounds)
  let device = { (value: CGFloat) in Int(((value + margin) * scale).rounded(.down)) }
  let area = (device(title.minX), device(title.minY), device(title.maxX), device(title.maxY))
  let background = pixel(rep, device(title.minX), device(title.minY))
  guard let shown = inkCentre(rep, in: area, background: background) else { return nil }
  // The same words alone, with their origin at a known whole pixel.
  let size = string.size()
  let pad: CGFloat = 4
  let width = Int(((size.width + 2 * pad) * scale).rounded(.up))
  let height = Int(((size.height + 2 * pad) * scale).rounded(.up))
  guard let alone = NSBitmapImageRep(
    bitmapDataPlanes: nil, pixelsWide: width, pixelsHigh: height, bitsPerSample: 8,
    samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB,
    bytesPerRow: 0, bitsPerPixel: 0)
  else { return nil }
  alone.size = NSSize(width: CGFloat(width) / scale, height: CGFloat(height) / scale)
  NSGraphicsContext.saveGraphicsState()
  NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: alone)
  NSColor.white.setFill()
  NSRect(origin: .zero, size: alone.size).fill()
  let black = NSMutableAttributedString(attributedString: string)
  black.addAttribute(
    .foregroundColor, value: NSColor.black, range: NSRange(location: 0, length: black.length))
  // Unflipped: the line box's bottom left is at `pad`, so its top lies `pad + size.height`
  // below the top of the picture.
  black.draw(at: NSPoint(x: pad, y: pad))
  NSGraphicsContext.restoreGraphicsState()
  guard
    let reference = inkCentre(
      alone, in: (0, 0, width, height), background: [255, 255, 255, 255])
  else { return nil }
  let font = string.attribute(.font, at: 0, effectiveRange: nil) as? NSFont ?? field.font
  let ascender = font?.ascender ?? 0
  let x = (shown.0 - reference.0) / Double(scale) + Double(pad) - Double(margin)
  let lineTop = Double(alone.size.height - pad - size.height)
  let top = (shown.1 - reference.1) / Double(scale) + lineTop - Double(margin)
  var facts: Facts = ["x": number(CGFloat(x)), "baseline": number(CGFloat(top) + ascender)]
  facts["color"] = color
  facts["shows"] = placeholder ? "placeholder" : "string"
  return facts
}
