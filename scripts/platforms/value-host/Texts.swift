// Sets the inputs of text: what a font descriptor, a paragraph style and the attributes of a
// string hold, and draws the string with the call or the text system that the case names.
import UIKit

/// The values of one text. A label, a string and both text systems take the same attributes.
final class TextValues: NSObject {
  var font = UIFontDescriptor(name: "Helvetica Neue", size: 17)
  var weight: UIFont.Weight?
  let paragraph = NSMutableParagraphStyle()
  var attributes: [NSAttributedString.Key: Any] = [:]
  var exclusion: [UIBezierPath] = []
  /// How a text container ends its last line, and the lines it holds.
  var lastLine = NSLineBreakMode.byWordWrapping
  var mostLines = 0
  var spacesShown = false
  var controlsShown = false
  /// Whether a text system keeps the line gap of the font.
  var gaps = true
  var options: NSStringDrawingOptions = [.usesLineFragmentOrigin, .usesFontLeading]

  func string(_ text: String) -> NSAttributedString {
    var all = attributes
    all[.font] = UIFont(descriptor: font, size: 0)
    all[.paragraphStyle] = paragraph
    return NSAttributedString(string: text, attributes: all)
  }
}

private func on(_ set: @escaping (TextValues, Given) throws -> Void) -> Setter {
  { object, value in
    guard let text = object as? TextValues else { throw HostError("\(object) is no text") }
    try set(text, Given(value))
  }
}

private func attribute(_ key: NSAttributedString.Key, _ value: @escaping (Given) throws -> Any) -> Setter {
  on { $0.attributes[key] = try value($1) }
}

private func line(_ given: Given) throws -> Int {
  let styles: [String: NSUnderlineStyle] = ["single": .single, "thick": .thick, "double": .double, "byWord": .byWord]
  return try given.list().reduce(0) { all, name in
    guard let style = styles[try Given(name).text()] else { throw HostError("no line \(name)") }
    return all | style.rawValue
  }
}

private func list(_ given: Any) throws -> NSTextList {
  let list = Given(given)
  let format = NSTextList.MarkerFormat(rawValue: try list.part("markerFormat").text())
  let nested = try list.part("listOptions").list().isEmpty ? 0 : NSTextList.Options.prependEnclosingMarker.rawValue
  return NSTextList(markerFormat: format, options: Int(nested))
}

private func font(_ text: TextValues, _ given: Given) throws {
  if try given.maybe("design")?.text() == "default" { text.font = UIFont.systemFont(ofSize: text.font.pointSize).fontDescriptor }
  if let size = given.maybe("pointSize") { text.font = text.font.withSize(try size.number()) }
  if let family = given.maybe("familyName") { text.font = UIFontDescriptor(name: try family.text(), size: text.font.pointSize) }
}

private func trait(_ trait: UIFontDescriptor.SymbolicTraits) -> Setter {
  on { text, given in
    guard try given.number() != 0 else { return }
    guard let font = text.font.withSymbolicTraits(trait) else { throw HostError("the font has no such trait") }
    text.font = font
  }
}

let alignments: [String: NSTextAlignment] = ["natural": .natural, "left": .left, "right": .right, "center": .center]
let lineBreaks: [String: NSLineBreakMode] = [
  "byTruncatingMiddle": .byTruncatingMiddle, "byTruncatingTail": .byTruncatingTail, "byClipping": .byClipping, "byWordWrapping": .byWordWrapping,
]

private func tab(_ given: Any) throws -> NSTextTab {
  let tab = try Given(given).part("args")
  let alignment = try named(alignments, try tab.part("textAlignment"))
  let ends = try tab.maybe("options.value.columnTerminators")?.text()
  let options = ends.map { [NSTextTab.OptionKey.columnTerminators: CharacterSet(charactersIn: $0)] } ?? [:]
  return NSTextTab(textAlignment: alignment, location: try tab.part("location").number(), options: options)
}

let textSetters: [String: Setter] = [
  "UIKit.UILabel.font": on(font),
  "UIKit.UILabel.textColor": attribute(.foregroundColor) { try $0.color() },
  "UIKit.UIFontDescriptor.AttributeName.fixedAdvance": on { $0.font = $0.font.addingAttributes([.fixedAdvance: try $1.number()]) },
  "UIKit.UIFontDescriptor.SymbolicTraits.traitTightLeading": trait(.traitTightLeading),
  "UIKit.UIFontDescriptor.SymbolicTraits.traitLooseLeading": trait(.traitLooseLeading),
  "UIKit.NSParagraphStyle.paragraphSpacingBefore": on { $0.paragraph.paragraphSpacingBefore = try $1.number() },
  "UIKit.NSParagraphStyle.tabStops": on { $0.paragraph.tabStops = try $1.list().map(tab) },
  "UIKit.NSParagraphStyle.lineHeightMultiple": on { $0.paragraph.lineHeightMultiple = try $1.number() },
  "UIKit.NSParagraphStyle.textLists": on { $0.paragraph.textLists = try $1.list().map(list) },
  "UIKit.NSParagraphStyle.lineBreakMode": on { $0.paragraph.lineBreakMode = try named(lineBreaks, $1) },
  "UIKit.NSParagraphStyle.allowsDefaultTighteningForTruncation": on { $0.paragraph.allowsDefaultTighteningForTruncation = try $1.number() != 0 },
  "UIKit.NSParagraphStyle.alignment": on { $0.paragraph.alignment = try named(alignments, $1) },
  "UIKit.NSParagraphStyle.baseWritingDirection": on {
    $0.paragraph.baseWritingDirection = try named(["leftToRight": .leftToRight, "rightToLeft": .rightToLeft], $1)
  },
  "UIKit.NSAttributedString.Key.underlineStyle": attribute(.underlineStyle, line),
  "UIKit.NSAttributedString.Key.strikethroughStyle": attribute(.strikethroughStyle, line),
  "UIKit.NSAttributedString.Key.textEffect": attribute(.textEffect) { _ in NSAttributedString.TextEffectStyle.letterpressStyle },
  "UIKit.NSStringDrawingOptions.usesFontLeading": on { text, given in
    if try given.number() == 0 { text.options.remove(.usesFontLeading) }
  },
  "UIKit.NSLayoutManager.usesFontLeading": on { $0.gaps = try $1.number() != 0 },
  "UIKit.NSLayoutManager.showsInvisibleCharacters": on { $0.spacesShown = try $1.number() != 0 },
  "UIKit.NSLayoutManager.showsControlCharacters": on { $0.controlsShown = try $1.number() != 0 },
  "UIKit.NSTextContainer.lineBreakMode": on { $0.lastLine = try named(lineBreaks, $1) },
  "UIKit.NSTextContainer.maximumNumberOfLines": on { $0.mostLines = Int(try $1.number()) },
  "UIKit.NSTextContainer.exclusionPaths": on { $0.exclusion = try $1.list().map { try Given($0).path() } },
]

/// A box that draws its text from its top, as `NSAttributedString.draw(with:)`, TextKit 1 or
/// TextKit 2 does.
final class TextBox: UIView {
  var drawText: (CGRect) -> Void = { _ in }

  override init(frame: CGRect) {
    super.init(frame: frame)
    isOpaque = false
    contentMode = .redraw
  }
  required init?(coder: NSCoder) { nil }
  override func draw(_ rect: CGRect) { drawText(bounds) }
}

private func container(_ size: CGSize, _ values: TextValues) -> NSTextContainer {
  let container = NSTextContainer(size: size)
  container.lineFragmentPadding = 0
  container.exclusionPaths = values.exclusion
  container.lineBreakMode = values.lastLine
  container.maximumNumberOfLines = values.mostLines
  return container
}

private let systems: [String: (NSAttributedString, TextValues, CGRect) -> Void] = [
  "NSAttributedString": { $0.draw(with: $2, options: $1.options, context: nil) },
  "NSLayoutManager": { text, values, bounds in
    let storage = NSTextStorage(attributedString: text)
    let manager = NSLayoutManager()
    manager.usesFontLeading = values.gaps
    manager.showsInvisibleCharacters = values.spacesShown
    manager.showsControlCharacters = values.controlsShown
    manager.addTextContainer(container(bounds.size, values))
    storage.addLayoutManager(manager)
    let glyphs = manager.glyphRange(for: manager.textContainers[0])
    manager.drawBackground(forGlyphRange: glyphs, at: .zero)
    manager.drawGlyphs(forGlyphRange: glyphs, at: .zero)
  },
  "NSTextLayoutManager": { text, values, bounds in
    let storage = NSTextContentStorage()
    let manager = NSTextLayoutManager()
    manager.usesFontLeading = values.gaps
    storage.addTextLayoutManager(manager)
    manager.textContainer = container(bounds.size, values)
    storage.attributedString = text
    manager.ensureLayout(for: storage.documentRange)
    manager.enumerateTextLayoutFragments(from: nil, options: [.ensuresLayout]) { fragment in
      fragment.draw(at: fragment.layoutFragmentFrame.origin, in: UIGraphicsGetCurrentContext()!)
      return true
    }
  },
]

/// The view of a node that has a text: a label, or a box that the named text system draws.
func textView(_ node: Node, _ text: String) throws -> UIView {
  let values = TextValues()
  try set(node.facts.filter { textSetters[$0.input] != nil }, on: values)
  let own = node.facts.filter { textSetters[$0.input] == nil }
  let string = values.string(text)
  if let draw = systems[node.view] {
    let box = TextBox()
    box.drawText = { draw(string, values, $0) }
    try set(own, on: box)
    return box
  }
  guard node.view == "UILabel" else { throw HostError("no text in \(node.view)") }
  let label = UILabel()
  label.attributedText = string
  // A string brings a paragraph style of its own; what the label is given after it holds.
  try set(own, on: label)
  return label
}
