// What to read from the pictures of the parts in CasesParts.swift.
import UIKit

/// The texts under a ring, which SwiftUI draws without labels.
func ringWordProbes(_ view: UIView) -> [String: Probe] {
  let size = view.bounds.size
  var probes: [String: Probe] = ["words.label": .text(CGRect(x: 0, y: 23, width: size.width, height: 22), "Label")]
  if size.height > 50 { probes["words.value"] = .text(CGRect(x: 0, y: 46, width: size.width, height: size.height - 46), "40%") }
  return probes
}

/// The texts over and under a bar, which SwiftUI draws without labels.
func barWordProbes(_ view: UIView) -> [String: Probe] {
  guard let bar = pictureFrames(in: view).first else { return [:] }
  let size = view.bounds.size
  var probes: [String: Probe] = ["words.label": .text(CGRect(x: 0, y: 0, width: size.width, height: bar.minY - 1), "Label")]
  let below = bar.maxY + 1
  if size.height > below { probes["words.value"] = .text(CGRect(x: 0, y: below, width: size.width, height: size.height - below), "40%") }
  return probes
}

/// Two texts side by side, one in each half.
func pairWordProbes(_ view: UIView) -> [String: Probe] {
  let half = CGSize(width: view.bounds.width / 2, height: view.bounds.height)
  return ["words.first": .text(CGRect(origin: .zero, size: half), "One"), "words.second": .text(CGRect(origin: CGPoint(x: half.width, y: 0), size: half), "Two")]
}

/// The page and the inspector beside it.
func inspectorProbes(_ view: UIView) -> [String: Probe] {
  let size = view.bounds.size
  return ["detail": .extent(CGPoint(x: 20, y: size.height / 2)), "inspector": .extent(CGPoint(x: size.width - 20, y: size.height / 2)),
          "sidebar": .faint(CGPoint(x: size.width - 20, y: 40))]
}

/// The glow over a touched button, from its middle to its edge in steps of five points.
func touchProbes(_ view: UIView) -> [String: Probe] {
  let middle = CGPoint(x: view.bounds.midX, y: view.bounds.midY)
  return Dictionary(uniqueKeysWithValues: stride(from: 0, through: 55, by: 5).map { step in
    ("glow.\(step)", .color(CGPoint(x: middle.x, y: middle.y + CGFloat(step))))
  })
}

/// The disc at the end of a field that empties it, and the cross on it.
func clearProbes(_ view: UIView) -> [String: Probe] {
  let (end, middle) = (view.bounds.width, view.bounds.midY)
  return ["clear": .fill(CGRect(x: end - 27, y: middle - 12, width: 24, height: 24), background: CGPoint(x: end - 30, y: middle)),
          "cross": .markOnFill(CGRect(x: end - 20, y: middle - 5, width: 10, height: 10))]
}

/// The bar of a text that finds words in it: its field with the glass around, its icons and the
/// line under it.
func findProbes(_ view: UIView) -> [String: Probe] {
  let width = view.bounds.width
  func mark(_ x: CGFloat, _ width: CGFloat, _ y: CGFloat = 8, _ height: CGFloat = 28) -> Probe {
    .mark(CGRect(x: x, y: y, width: width, height: height), background: CGPoint(x: x, y: 8))
  }
  return [
    "field": .faint(CGPoint(x: 300, y: 22)), "top": .faint(CGPoint(x: 300, y: 4.25)), "corner": .faint(CGPoint(x: 300, y: 9)),
    "line": .faint(CGPoint(x: 300, y: 43.75)), "lineStart": .faint(CGPoint(x: 20, y: 43.75)),
    // The handle of the magnifier ends below the arrow of the menu, so the two are read apart.
    "magnifier": mark(90, 18.5), "handle": mark(100, 12, 26, 8), "menu": mark(109.25, 11, 14, 11.5),
    "clear": .fill(CGRect(x: 374, y: 11, width: 21, height: 22), background: CGPoint(x: 370, y: 22)), "cross": .markOnFill(CGRect(x: 379, y: 16.5, width: 11, height: 11)), "previous": mark(418, 32), "next": mark(462, 32),
  ]
}

/// The height of a letter of an index.
#if targetEnvironment(macCatalyst)
private let letterHeight: CGFloat = 24
#else
private let letterHeight: CGFloat = 14.33
#endif

/// The letters of an index beside a table with four rows.
func indexProbes(_ view: UIView) -> [String: Probe] {
  let size = view.bounds.size
  var probes: [String: Probe] = ["line": .extent(CGPoint(x: 240, y: size.height / 4 - 0.25))]
  for (at, letter) in ["A", "B", "C"].enumerated() {
    probes["words.\(letter)"] = .text(CGRect(x: size.width - 16, y: size.height / 2 + (CGFloat(at) - 1.5) * letterHeight, width: 16, height: letterHeight), letter)
  }
  return probes
}
