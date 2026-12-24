// The areas of several lines of text the host draws: AppKit's text view and SwiftUI's editor,
// which holds one.
import AppKit
import SwiftUI

private let lines = ["Alpha", "Beta"]
private let size = NSSize(width: 160, height: 60)

private func textView(in view: NSView) -> NSTextView? {
  if let text = view as? NSTextView { return text }
  if let scroll = view as? NSScrollView { return scroll.documentView as? NSTextView }
  return view.subviews.lazy.compactMap(textView).first
}

/// The rects that the layout gives the lines, from the top left of the view.
private func lineRects(_ view: NSView) -> [NSRect] {
  guard let text = textView(in: view), let layout = text.layoutManager, let container = text.textContainer else { return [] }
  layout.ensureLayout(for: container)
  var rects: [NSRect] = []
  layout.enumerateLineFragments(forGlyphRange: layout.glyphRange(for: container)) { _, used, _, _, _ in
    let area = used.offsetBy(dx: text.textContainerOrigin.x, dy: text.textContainerOrigin.y)
    rects.append(text.convert(area, to: view))
  }
  return rects.map { view.isFlipped ? $0 : NSRect(x: $0.minX, y: view.bounds.height - $0.maxY, width: $0.width, height: $0.height) }
}

/// Where the lines stand, their font and the room around them.
func textAreaParts(_ view: NSView) -> Facts {
  guard let text = textView(in: view) else { return [:] }
  var facts: Facts = ["lines": lineRects(view).map(rect), "padding": number(text.textContainer?.lineFragmentPadding ?? 0), "inset": size(text.textContainerInset)]
  if let font = text.font { facts["font"] = describe(font) }
  return facts
}

private func probes(_ view: NSView) -> [String: Probe] {
  ["view": .color(view.bounds.width - 4, view.bounds.height - 4), "ink": .mark(NSRect(x: 2, y: 1, width: 60, height: 30), background: nil)]
}

private func area(_ change: (NSTextView) -> Void = { _ in }) -> NSTextView {
  let view = NSTextView(frame: NSRect(origin: .zero, size: size))
  view.string = lines.joined(separator: "\n")
  change(view)
  return view
}

private func editor(_ font: Font? = nil) -> NSView {
  let view = NSHostingView(rootView: TextEditor(text: .constant(lines.joined(separator: "\n"))).font(font).frame(width: size.width, height: size.height))
  view.frame = NSRect(origin: .zero, size: size)
  return view
}

private func spec(_ variant: String?, _ source: String, part: String? = nil, fontSize: CGFloat? = nil, _ make: @escaping () -> NSView) -> Spec {
  Spec(
    kind: "text-area", variant: variant, source: source, part: part, probes: probes, given: ["text": [["text": lines.joined(separator: "\n")] as Facts]],
    fontSize: fontSize, words: lineRects, stage: { stagedLayers(make(), in: $0) }, make: { NSView() })
}

let textAreaSpecs: [Spec] = [
  spec(nil, "NSTextView") { area() },
  spec(nil, "NSTextView", part: "locked") { area { $0.isEditable = false; $0.isSelectable = false } },
  spec(nil, "NSTextView", part: "larger", fontSize: 20) { area { $0.font = .systemFont(ofSize: 20) } },
  spec("borderless", "SwiftUI.TextEditor") { editor() },
  spec("borderless", "SwiftUI.TextEditor", part: "body", fontSize: 13) { editor(.body) },
  spec("borderless", "SwiftUI.TextEditor", part: "larger", fontSize: 20) { editor(.system(size: 20)) },
]
