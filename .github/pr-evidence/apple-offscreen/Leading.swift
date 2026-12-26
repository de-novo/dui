import UIKit

let url = URL(fileURLWithPath: "adapters/render-gpui/fonts/DroidSansFallback.ttf")
precondition(CTFontManagerRegisterFontsForURL(url as CFURL, .process, nil))
for (kind, font) in [
  ("custom", UIFont(name: "DroidSansFallback", size: 23)!),
  ("system", UIFont.systemFont(ofSize: 23)), ("title", UIFont.preferredFont(forTextStyle: .title1)),
  ("body", UIFont.preferredFont(forTextStyle: .body)),
  ("regular", UIFont(name: "Helvetica Neue", size: 23)!),
] {
  for (variant, trait) in [
    ("original", UIFontDescriptor.SymbolicTraits()), ("tight", .traitTightLeading),
    ("loose", .traitLooseLeading),
  ] {
    guard let desc = font.fontDescriptor.withSymbolicTraits(trait) else {
      print("unavailable", kind, variant)
      continue
    }
    let face = variant == "original" ? font : UIFont(descriptor: desc, size: font.pointSize)
    let manager = NSLayoutManager()
    let text = NSTextStorage(string: kind == "custom" ? "灯\n港" : "a\nb", attributes: [.font: face])
    let box = NSTextContainer(size: CGSize(width: 320, height: 180))
    box.lineFragmentPadding = 0
    text.addLayoutManager(manager)
    manager.addTextContainer(box)
    manager.ensureLayout(for: box)
    let first = manager.lineFragmentRect(forGlyphAt: 0, effectiveRange: nil)
    let last = manager.lineFragmentRect(forGlyphAt: 2, effectiveRange: nil)
    print(
      kind, variant, face.fontName, face.pointSize, face.leading, face.lineHeight, first.height,
      last.minY, face.fontDescriptor.symbolicTraits.contains(trait))
  }
}
