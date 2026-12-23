// The rule editor: a row of small controls for each condition, a line under each row, and at
// its end the buttons that remove and add a row.
import AppKit

private struct RuleCase {
  var name: String? = nil
  var isEditable = true
  var chosen: Int? = nil
}

private let width: CGFloat = 420

private func editor(_ one: RuleCase) -> NSPredicateEditor {
  let editor = NSPredicateEditor(frame: NSRect(x: 0, y: 0, width: width, height: 96))
  let key = [NSExpression(forKeyPath: "name")]
  let operators = [NSComparisonPredicate.Operator.equalTo, .contains].map { NSNumber(value: $0.rawValue) }
  editor.rowTemplates = [
    NSPredicateEditorRowTemplate(compoundTypes: [NSNumber(value: NSCompoundPredicate.LogicalType.and.rawValue), NSNumber(value: NSCompoundPredicate.LogicalType.or.rawValue)]),
    NSPredicateEditorRowTemplate(leftExpressions: key, rightExpressionAttributeType: .stringAttributeType, modifier: .direct, operators: operators, options: 0),
  ]
  editor.isEditable = one.isEditable
  editor.objectValue = NSPredicate(format: "name == 'x' AND name CONTAINS 'y'")
  if let row = one.chosen { editor.selectRowIndexes([row], byExtendingSelection: false) }
  editor.frame.size.height = CGFloat(editor.numberOfRows) * editor.rowHeight
  return editor
}

private func probes(_ one: RuleCase) -> [String: Probe] {
  var probes: [String: Probe] = ["line": .extent(20, 31.5), "menuInk": .markOnFill(NSRect(x: 14, y: 8, width: 30, height: 16)), "ink": .mark(NSRect(x: 85, y: 6, width: 132, height: 19), background: nil), "indented": .mark(NSRect(x: 36, y: 38, width: 34, height: 20), background: nil)]
  guard one.isEditable else { return probes }
  probes["menuArrows"] = .markOnFill(NSRect(x: 60, y: 8, width: 18, height: 16))
  for (name, x) in [("remove", 346.0), ("add", 379)] as [(String, CGFloat)] {
    probes[name] = .fill(NSRect(x: x - 1, y: 3, width: 33, height: 26), background: (x - 0.5, 4))
    probes["\(name)Mark"] = .markOnFill(NSRect(x: x + 6, y: 8, width: 19, height: 16))
  }
  return probes
}

private func given(_ one: RuleCase) -> Facts {
  let variant = one.isEditable ? "condition" : "condition-fixed"
  let choice = { (title: String, width: CGFloat) in ["given": ["width": width], "kind": "drop-down-list", "size": "small", "variant": variant, "slots": ["content": [title]]] as Facts }
  let field = { (text: String) in ["given": ["width": 160], "kind": "text-field", "size": "small", "variant": "condition", "state": one.isEditable ? [] : ["disabled"], "slots": ["text": [text]]] as Facts }
  let row = { (depth: Int, content: [Any]) in ["kind": "rule-editor-row", "numbers": (one.isEditable ? [:] : ["fixed": 1]).merging(["depth": depth]) { $1 }, "slots": ["content": content]] as Facts }
  let label = { (text: String) in ["kind": "text-label", "size": "small", "variant": "condition", "slots": ["content": [text]]] as Facts }
  return ["content": [
    row(0, [choice("All", 74), label("of the following are true")]), row(1, [label("name"), choice("is", 80), field("x")]), row(1, [label("name"), choice("contains", 102), field("y")]),
  ]]
}

private let words = [
  NSRect(x: 14, y: 6, width: 30, height: 20), NSRect(x: 85, y: 6, width: 132, height: 20), NSRect(x: 36, y: 38, width: 34, height: 20), NSRect(x: 84, y: 38, width: 30, height: 20), NSRect(x: 166, y: 38, width: 16, height: 20),
  NSRect(x: 36, y: 70, width: 34, height: 20), NSRect(x: 84, y: 70, width: 54, height: 20), NSRect(x: 188, y: 70, width: 16, height: 20),
]

let ruleSpecs: [Spec] = [RuleCase(), RuleCase(name: "fixed", isEditable: false), RuleCase(name: "chosen", chosen: 1)].map { one in
  Spec(
    kind: "rule-editor", variant: nil, source: "NSPredicateEditor", part: one.name, probes: { _ in probes(one) }, given: given(one),
    counts: one.isEditable ? [:] : ["fixed": 1], words: { _ in words }, stage: { scene in let view = editor(one); return stagedLayers(view, in: scene, focus: one.chosen == nil ? nil : view) }, make: { NSView() })
}
