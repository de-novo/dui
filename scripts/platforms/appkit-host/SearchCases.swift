// A search field with words in it, which has a button that clears it at its end.
import AppKit

func clearButton(_ view: NSView) -> [String: Probe] {
  guard let field = view as? NSSearchField, !field.stringValue.isEmpty, let cell = field.cell as? NSSearchFieldCell else { return [:] }
  let button = cell.cancelButtonRect(forBounds: field.bounds)
  let from = cell.searchTextRect(forBounds: field.bounds).maxX
  let size = field.frame.size
  return [
    "clear": .mark(NSRect(x: from, y: 2, width: size.width - from - 2, height: size.height - 4), background: nil),
    "cross": .markOnFill(NSRect(x: button.midX - size.height / 8, y: size.height * 3 / 8, width: size.height / 4, height: size.height / 4)),
  ]
}

let searchSpecs: [Spec] = [
  Spec(
    kind: "search-field", variant: nil, source: "NSSearchField()", sizes: allSizes, states: [[], ["disabled"]], part: "text", width: 160,
    make: { let field = NSSearchField(); field.stringValue = "milk"; return field })
]
