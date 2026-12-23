// The suggestions under a text field that is being edited. AppKit shows them in a window of the
// field's own application, so the host edits a field in a transparent window and reads that window.
import AppKit
import SwiftUI

/// The field answers that its window is the key one, without the host ever becoming active.
private final class KeyWindow: NSWindow {
  override var isKeyWindow: Bool { true }
}

private struct Suggestion {
  var title: String
  var second: String? = nil
  var icon = false

  func given(highlighted: Bool) -> Facts {
    var slots: Facts = ["label": [title]]
    if let second { slots["subtitle"] = [second] }
    if icon { slots["icon"] = [blockIcon] }
    var facts: Facts = ["kind": "suggestion", "slots": slots]
    if highlighted { facts["states"] = ["hovered"] }
    return facts
  }
}

private struct SuggestionCase {
  let name: String?
  var title: String? = nil
  let items: [Suggestion]
  var highlight = 0
  var width: CGFloat = 200
  var searches = false

  var given: Facts {
    var slots: Facts = ["content": items.enumerated().map { $1.given(highlighted: $0 + 1 == highlight) }]
    if let title { slots["title"] = [title] }
    return ["kind": "suggestion-section", "slots": slots]
  }
}

private final class Suggestions: NSObject, NSTextSuggestionsDelegate {
  typealias SuggestionItemType = Int
  let shown: SuggestionCase
  init(_ shown: SuggestionCase) { self.shown = shown }

  func textField(_ textField: NSTextField, provideUpdatedSuggestions responseHandler: @escaping (ItemResponse) -> Void) {
    let items = shown.items.enumerated().map { at, one in
      var item = Item(representedValue: at, title: one.title)
      item.secondaryTitle = one.second
      if one.icon { item.image = blockImage(16) }
      return item
    }
    var response = ItemResponse(itemSections: [ItemSection(title: shown.title, items: items)])
    response.phase = .final
    responseHandler(response)
  }
}

private func openSuggestions(_ one: SuggestionCase, size: NSControl.ControlSize, in scene: Scene) -> Staged {
  keepWindowsUnseen()
  let owner = KeyWindow(contentRect: NSRect(x: 0, y: 0, width: 400, height: 400), styleMask: [.borderless], backing: .buffered, defer: false)
  owner.isReleasedWhenClosed = false
  owner.appearance = scene.appearance
  let field = one.searches ? NSSearchField() : NSTextField()
  resize(field, to: size)
  field.frame = NSRect(x: 40, y: 350, width: one.width, height: field.intrinsicContentSize.height)
  owner.contentView?.addSubview(field)
  let suggestions = MainActor.assumeIsolated { Suggestions(one) }
  field.suggestionsDelegate = suggestions
  owner.orderBack(nil)
  owner.makeFirstResponder(field)
  let editor = field.currentEditor() as? NSTextView
  editor?.insertText("T", replacementRange: NSRange(location: 0, length: 0))
  for _ in 0..<one.highlight { editor?.doCommand(by: #selector(NSResponder.moveDown(_:))) }
  return withExtendedLifetime(suggestions) { read(under: field, in: owner, scene) }
}

/// The list that opened under a field, and how far it reaches past the sides of the field and stands
/// below it.
private func read(under field: NSView, in owner: NSWindow, _ scene: Scene) -> Staged {
  RunLoop.current.run(until: Date(timeIntervalSinceNow: 0.1))
  guard let window = app.windows.first(where: { $0.isVisible && $0 !== owner }) else { stop("the suggestions did not open") }
  var open = unseen(window, in: scene)
  let around = owner.convertToScreen(field.convert(field.bounds, to: nil))
  let place: Facts = ["side": number(around.minX - window.frame.minX), "width": number(window.frame.width - around.width), "below": number(around.minY - window.frame.maxY)]
  open.taken = open.taken.map { Taken(parts: $0.parts.merging(["field": place]) { $1 }, pictures: $0.pictures) }
  window.close()
  owner.close()
  return open
}

/// The page of SwiftUI whose bar holds the search field.
private struct SearchPage: View {
  let shown: SuggestionCase
  @State var text = ""
  @State var isOpen = true

  @ViewBuilder private var rows: some View {
    ForEach(shown.items, id: \.title) { one in
      if one.icon {
        Label { Text(one.title) } icon: { Image(nsImage: blockImage(16)) }.searchCompletion(one.title)
      } else {
        Text(one.title).searchCompletion(one.title)
      }
    }
  }

  var body: some View {
    NavigationStack {
      Text("P").navigationTitle("Notes").searchable(text: $text, isPresented: $isOpen).searchSuggestions {
        if let title = shown.title { SwiftUI.Section(title) { rows } } else { rows }
      }
    }.frame(width: 600, height: 300)
  }
}

private func openPageSuggestions(_ one: SuggestionCase, in scene: Scene) -> Staged {
  keepWindowsUnseen()
  let owner = KeyWindow(contentRect: NSRect(x: 0, y: 0, width: 600, height: 300), styleMask: [.titled, .closable, .resizable, .fullSizeContentView], backing: .buffered, defer: false)
  owner.isReleasedWhenClosed = false
  owner.appearance = scene.appearance
  owner.contentViewController = NSHostingController(rootView: SearchPage(shown: one))
  owner.orderBack(nil)
  RunLoop.current.run(until: Date(timeIntervalSinceNow: 0.3))
  func field(in view: NSView) -> NSSearchField? { view as? NSSearchField ?? view.subviews.lazy.compactMap(field).first }
  guard let frame = owner.contentView?.superview, let field = field(in: frame) else { stop("the page has no search field") }
  owner.makeFirstResponder(field)
  let editor = field.currentEditor() as? NSTextView
  editor?.insertText("T", replacementRange: NSRange(location: 0, length: 0))
  RunLoop.current.run(until: Date(timeIntervalSinceNow: 0.2))
  for _ in 0..<one.highlight { editor?.doCommand(by: #selector(NSResponder.moveDown(_:))) }
  return read(under: field, in: owner, scene)
}

private let pageSuggestionCases: [SuggestionCase] = [
  SuggestionCase(name: nil, items: [Suggestion(title: "Tea"), Suggestion(title: "Teapot")]),
  SuggestionCase(name: "header", title: "Recent", items: [Suggestion(title: "Tea")]),
  SuggestionCase(name: "icon", items: [Suggestion(title: "Tea", icon: true), Suggestion(title: "Teapot")]),
  SuggestionCase(name: "highlighted", items: [Suggestion(title: "Tea"), Suggestion(title: "Teapot")], highlight: 1),
]

private let suggestionCases: [SuggestionCase] = [
  SuggestionCase(name: nil, items: [Suggestion(title: "Tea"), Suggestion(title: "Teapot")]),
  SuggestionCase(name: "wide", items: [Suggestion(title: "Tea")], width: 260),
  SuggestionCase(name: "header", title: "Recent", items: [Suggestion(title: "Tea")]),
  SuggestionCase(name: "icon", items: [Suggestion(title: "Tea", icon: true), Suggestion(title: "Teapot")]),
  SuggestionCase(name: "second", items: [Suggestion(title: "Tea", second: "A drink"), Suggestion(title: "Teapot")]),
  SuggestionCase(name: "second-icon", items: [Suggestion(title: "Tea", second: "A drink", icon: true), Suggestion(title: "Teapot")]),
  SuggestionCase(name: "highlighted", items: [Suggestion(title: "Tea", second: "A drink"), Suggestion(title: "Teapot")], highlight: 1),
  SuggestionCase(name: "search", items: [Suggestion(title: "Tea")], searches: true),
]

private func suggestionProbes(_ one: SuggestionCase) -> (NSView) -> [String: Probe] {
  { view in
    let size = view.bounds.size
    var probes = glassEdge(size)
    probes["fill"] = .color(size.width / 2, 3)
    // The colors of the words, which shine through as those of a menu do.
    let words = { (top: CGFloat, height: CGFloat) in NSRect(x: 35, y: top, width: 40, height: height) }
    if one.title != nil { probes["title"] = .mark(words(10, 14).offsetBy(dx: -23, dy: 0), background: nil) }
    probes["words"] = .mark(words(size.height - 26, 16).offsetBy(dx: -23, dy: 0), background: nil)
    if one.items[0].second != nil && one.highlight == 0 { probes["second"] = .mark(words(26, 14).offsetBy(dx: -23, dy: 0), background: nil) }
    if one.highlight > 0 {
      probes["chosenWords"] = .markOnFill(words(9, 17).offsetBy(dx: -23, dy: 0))
      probes["highlight"] = .fill(NSRect(x: 1, y: 2, width: size.width - 2, height: one.items[0].second == nil ? 29 : 42), background: (size.width / 2, 3))
            probes["highlightFill"] = .color(size.width - 20, 24)
    }
    return probes
  }
}

/// AppKit has one list for the two smaller sizes of a field and one for the others.
let suggestionSpecs: [Spec] = suggestionCases.flatMap { one in
  [NSControl.ControlSize.regular, .small].map { size in
    Spec(
      kind: "suggestion-list", variant: nil, source: "NSTextField.suggestionsDelegate", sizes: [size], part: one.name, probes: suggestionProbes(one),
      given: ["content": [one.given]], stage: { openSuggestions(one, size: size, in: $0) }, make: { NSView() })
  }
} + pageSuggestionCases.map { one in
  Spec(
    kind: "suggestion-list", variant: "toolbar", source: "SwiftUI.View.searchSuggestions(_:)", part: one.name, probes: suggestionProbes(one),
    limits: ["*": "the background is a material over what is behind the window, which a hidden window does not have"],
    given: ["content": [one.given]], stage: { openPageSuggestions(one, in: $0) }, make: { NSView() })
}
