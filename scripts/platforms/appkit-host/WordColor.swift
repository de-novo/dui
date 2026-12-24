// The color a control draws its words in. Thin glyphs never reach it: their pixels mix with
// the ground, and each rasterizer mixes them in its own way. So the control is drawn once more
// with full blocks in place of its letters, whose pixels have the color itself.
import AppKit

private let block: Character = "\u{2588}"

/// Puts blocks in place of the words of a control, about as wide as they are. False for a
/// control whose words AppKit does not let an app replace one by one.
private func fillWords(of control: NSControl) -> Bool {
  let blocks = { (words: String) in String(repeating: block, count: max(1, words.count / 2)) }
  switch control {
  case is NSPopUpButton, is NSSecureTextField, is NSSearchField, is NSComboBox, is NSTokenField, is NSPathControl:
    return false
  case let button as NSButton where !button.title.isEmpty:
    button.title = blocks(button.title)
  case let field as NSTextField where !field.stringValue.isEmpty:
    field.stringValue = blocks(field.stringValue)
  case let field as NSTextField:
    guard let words = field.placeholderString, !words.isEmpty else { return false }
    field.placeholderString = blocks(words)
  default:
    return false
  }
  return true
}

/// The color of the words of a control that nothing has drawn yet: the most common color on the
/// middle row of the title rect that AppKit answers, but for the ground. The columns where two
/// blocks overlap are painted twice.
func wordColor(_ stage: Staged, scene: Scene) throws -> String? {
  guard let control = stage.frame as? NSControl, let cell = control.cell, fillWords(of: control) else { return nil }
  settle(stage.window, control)
  stage.window.displayIfNeeded()
  let title = cell.titleRect(forBounds: control.bounds).intersection(control.bounds)
  let rep = try layerPicture(stage, scene: scene, scale: 1)
  let (left, right, middle) = (Int(title.minX + margin), Int(title.maxX + margin), Int(title.midY + margin))
  guard left < right else { return nil }
  let ground = pixel(rep, left, Int(title.minY + margin))
  return furthestColor((left..<right).map { pixel(rep, $0, middle) }, from: ground)
}

/// The most frequent of the colors that are more than half as far from the ground as the furthest.
func furthestColor(_ colors: [[Int]], from ground: [Int]) -> String? {
  let away = { (color: [Int]) in zip(color, ground).map { abs($0 - $1) }.max()! }
  guard let furthest = colors.map(away).max(), furthest > 0 else { return nil }
  let counts = Dictionary(grouping: colors.filter { away($0) * 2 > furthest }) { $0 }.mapValues(\.count)
  return counts.max { ($0.value, away($0.key)) < ($1.value, away($1.key)) }.map { hex($0.key) }
}
