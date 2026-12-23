// The bullets of a secure field: a shape of its own, not the bullet of its font, so where they
// stand and how large they are comes from the picture.
import AppKit

/// Reads the bullets inside the title rect of a secure field.
func bullets(_ view: NSView) -> [String: Probe] {
  guard let cell = (view as? NSSecureTextField)?.cell else { return [:] }
  return ["bullets": .fineMark(cell.titleRect(forBounds: view.bounds).insetBy(dx: 1, dy: 1))]
}

/// The bullet of the system font in the size that puts as much ink on the window as one bullet of
/// the field, which has one for each character: the smoothing of text makes a glyph wider than
/// its outline. In points; `width` is that of the field's bullet, `left` where the glyph starts,
/// `middle` how high its middle lies over the baseline, `centre` how high the middle of the line.
func fontBullet(_ measured: Facts, count: Int, scale: CGFloat) -> Facts? {
  guard let mark = measured["bullets"] as? Facts, let covered = mark["area"] as? Double, count > 1 else { return nil }
  let area = covered / Double(count)
  var size: CGFloat = 20
  for _ in 0..<12 {
    let bullet = NSAttributedString(string: "\u{2022}", attributes: [.font: NSFont.systemFont(ofSize: size)])
    guard let ink = drawnAlone(bullet, scale: scale)?.ink?.2 else { return nil }
    size *= CGFloat((area / ink).squareRoot()) * scale
  }
  guard let glyph = bulletGlyph(size) else { return nil }
  let width = 2 * (area / .pi).squareRoot()
  return [
    "width": number(width), "fontSize": number(size), "advance": number(glyph.advance),
    "left": number(glyph.box.midX - width / 2), "middle": number(glyph.box.midY),
    "centre": number((glyph.font.ascender + glyph.font.descender) / 2),
  ]
}

private func bulletGlyph(_ size: CGFloat) -> (font: NSFont, box: NSRect, advance: CGFloat)? {
  let font = NSFont.systemFont(ofSize: size)
  var (character, glyph) = (UniChar(0x2022), CGGlyph(0))
  guard CTFontGetGlyphsForCharacters(font, &character, &glyph, 1) else { return nil }
  return (font, font.boundingRect(forCGGlyph: glyph), font.advancement(forCGGlyph: glyph).width)
}
