// What to read from the pictures of a navigation bar or a toolbar.
import UIKit

/// The capsules inside a bar, from left to right: the views with round ends as high as a button.
func glassFrames(in view: UIView) -> [CGRect] {
  var found: [CGRect] = []
  func walk(_ one: UIView) {
    for child in one.subviews {
      let frame = child.convert(child.bounds, to: view)
      if child.layer.cornerRadius > 0, frame.height > 30, frame.width < view.bounds.width { found.append(frame) } else { walk(child) }
    }
  }
  walk(view)
  return found.sorted { $0.minX < $1.minX }
}

/// The glass of each capsule, read left of what it holds and on its top row, the text or the
/// picture in it, and what the bar draws by itself.
func glassBarProbes(_ view: UIView) -> [String: Probe] {
  var probes: [String: Probe] = [:]
  for (at, frame) in glassFrames(in: view).enumerated() {
    probes["fill.\(at)"] = .color(CGPoint(x: frame.minX + 3, y: frame.midY))
    probes["edge.\(at)"] = .color(CGPoint(x: frame.midX, y: frame.minY + 0.25))
    probes["dot.\(at)"] = .extent(CGPoint(x: frame.maxX - 6.5, y: frame.minY + 6.5))
    probes["words.\(at)"] = .markOnFill(frame.insetBy(dx: 5, dy: 9))
  }
  for (at, frame) in pictureFrames(in: view).enumerated() { probes["icon.\(at)"] = .color(CGPoint(x: frame.midX, y: frame.midY)) }
  for (label, frame) in labelViews(in: view) where label.alpha > 0 {
    guard let text = label.text, frame.width > 0 else { continue }
    // A bar with a large title keeps the small one too, hidden: the second goes by its size. The
    // words of a disabled button are only a few steps from the glass.
    let name = probes["ink.\(text)"] == nil ? "ink.\(text)" : "ink.\(text).\(Int(label.font.pointSize))"
    probes[name] = .markOnFill(frame.insetBy(dx: -1, dy: 0), least: 6)
    if text == "3" || text == "New" { badge(frame, &probes) }
    if text == "Title" { probes["menu"] = .faint(CGPoint(x: frame.maxX + 12, y: frame.midY)); probes["arrow"] = .markOnFill(CGRect(x: frame.maxX + 11.5, y: frame.midY - 4, width: 12, height: 9)) }
  }
  return probes
}

/// The badge around a text of its own.
private func badge(_ frame: CGRect, _ probes: inout [String: Probe]) {
  probes["badge"] = .extent(CGPoint(x: frame.minX - 1, y: frame.midY))
  probes["badgeTop"] = .extent(CGPoint(x: frame.midX, y: frame.minY + 0.25))
}
