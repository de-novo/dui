// UIKit writes a disc of its own for every character of a secure field. A look writes the bullet of the
// system font in the size that is as large, so the host says how that one is made.
import UIKit

/// The bullet of the system font at a size from which on it only grows, in points: its box over the
/// baseline, how far the next one stands, and the ascent and descent of the font.
func bulletGlyph() -> Facts? {
  let font = UIFont.systemFont(ofSize: 40)
  var (character, glyph) = (UniChar(0x2022), CGGlyph(0))
  guard CTFontGetGlyphsForCharacters(font, &character, &glyph, 1) else { return nil }
  var advance = CGSize.zero
  CTFontGetAdvancesForGlyphs(font, .horizontal, &glyph, &advance, 1)
  let box = CTFontGetBoundingRectsForGlyphs(font, .horizontal, &glyph, nil, 1)
  return ["fontSize": number(font.pointSize), "box": rect(box), "advance": number(advance.width), "ascent": number(font.ascender), "descent": number(-font.descender)]
}
