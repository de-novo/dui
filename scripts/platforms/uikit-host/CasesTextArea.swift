// The area of several lines of text: `UITextView` and `TextEditor`. A field with the keyboard is
// not drawn, because the host never takes the focus.
import SwiftUI
import UIKit

private let area = CGSize(width: 160, height: 80)
private let words = "Alpha\nBeta"

private func textView(_ adjust: (UITextView) -> Void = { _ in }) -> UIView {
  let view = UITextView(frame: CGRect(origin: .zero, size: area))
  view.text = words
  adjust(view)
  return view
}

/// What `NSAttributedString.Key.font` draws text in that names no font. The text view answers no
/// font for it, so its line has to be as wide as the words in this one.
private func unnamedFont(_ lines: [Facts]) -> UIFont? {
  guard let font = UIFont(name: "Helvetica", size: 12), let first = words.split(separator: "\n").first,
        let frame = lines.first?["frame"] as? Facts, let width = frame["width"] as? NSNumber else { return nil }
  let own = (String(first) as NSString).size(withAttributes: [.font: font]).width
  return abs(own - CGFloat(width.doubleValue)) < 0.01 ? font : nil
}

/// The font and the color of a text view, the room around its words, and the box of each line in the view.
func textAreaFacts(_ view: UITextView) -> Facts {
  var lines: [Facts] = []
  if let manager = view.textLayoutManager {
    manager.ensureLayout(for: manager.documentRange)
    manager.enumerateTextLayoutFragments(from: nil, options: []) { fragment in
      let at = fragment.layoutFragmentFrame.offsetBy(dx: view.textContainerInset.left, dy: view.textContainerInset.top)
      for line in fragment.textLineFragments {
        let text = line.attributedString.string.trimmingCharacters(in: .newlines)
        if !text.isEmpty { lines.append(["frame": rect(line.typographicBounds.offsetBy(dx: at.minX, dy: at.minY)), "text": text]) }
      }
      return true
    }
  }
  let inset = view.textContainerInset
  return [
    "font": (view.font ?? unnamedFont(lines)).map(describe) ?? [:], "padding": number(view.textContainer.lineFragmentPadding), "lines": lines,
    "color": view.textColor.map(schemes) ?? [:],
    "inset": ["top": number(inset.top), "left": number(inset.left), "bottom": number(inset.bottom), "right": number(inset.right)],
  ]
}

private func areaSpec(_ variant: String?, _ example: String?, _ source: String, fontSize: Double? = nil, lineHeight: Double? = nil, _ make: @escaping () -> UIView) -> Spec {
  Spec(kind: "text-area", variant: variant, example: example, source: source, frame: area,
       ownProbes: { _ in ["ground": .color(CGPoint(x: 150, y: 70))] }, slots: ["text": [words]], fontSize: fontSize, lineHeight: lineHeight, make: make)
}

let textAreaSpecs: [Spec] = [
  areaSpec(nil, nil, "UITextView") { textView() },
  areaSpec(nil, "body", "UITextView.font", fontSize: 17, lineHeight: 22) { textView { $0.font = .preferredFont(forTextStyle: .body) } },
  areaSpec(nil, "system", "UITextView.font", fontSize: 15) { textView { $0.font = .systemFont(ofSize: 15) } },
  areaSpec(nil, "standard-scale", "UITextView.usesStandardTextScaling", fontSize: 17, lineHeight: 22) { textView { ($0.font, $0.usesStandardTextScaling) = (.preferredFont(forTextStyle: .body), true) } },
  areaSpec("borderless", nil, "SwiftUI.TextEditor.init(text:)") { hosted(TextEditor(text: .constant(words)), size: area) },
  areaSpec("borderless", "plain", "SwiftUI.TextEditorStyle.plain") { hosted(TextEditor(text: .constant(words)).textEditorStyle(.plain), size: area) },
]
