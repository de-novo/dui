// Items in a scroll view of SwiftUI at chosen scroll positions: how opaque `scrollTransition`
// draws them.
import SwiftUI

private let width: CGFloat = 200

private struct Scrolling: View {
  let configuration: ScrollTransitionConfiguration
  let (size, viewport): (CGFloat, CGFloat)
  let opacities: [Double]
  var body: some View {
    ScrollView {
      VStack(spacing: 0) {
        Color.clear.frame(height: viewport)
        Color.red.frame(width: width, height: size).scrollTransition(configuration) { [opacities] content, phase in
          content.opacity(opacities[phase == .topLeading ? 0 : phase == .identity ? 1 : 2])
        }
        Color.clear.frame(height: viewport)
      }
    }
    .scrollIndicators(.hidden)
  }
}

private func threshold(_ call: Any) -> ScrollTransitionConfiguration.Threshold {
  let given = (call as? Facts)?["arguments"] as? Facts
  switch (call as? String) ?? (call as? Facts)?["type"] as? String {
  case "inset": return threshold(given!["self"]!).inset(by: given!["by"] as! Double)
  case "hidden": return .hidden
  case "centered": return .centered
  default: return (given?["amount"] as? Double).map { .visible($0) } ?? .visible
  }
}

private func configuration(_ call: Any) -> ScrollTransitionConfiguration {
  guard let given = (call as? Facts)?["arguments"] as? Facts else { return .interactive }
  let made = given["timingCurve"] as? String == "UnitCurve.easeIn" ? ScrollTransitionConfiguration.interactive(timingCurve: .easeIn) : .interactive
  return given["threshold"].map { made.threshold(threshold($0)) } ?? made
}

/// The times of a case are thousandths of the item's way through the view.
func scrolls(_ given: Facts) throws -> Facts {
  let fact = (given["facts"] as! [Facts])[0]
  let values = fact["values"] as! [String: Double]
  let (size, viewport) = (fact["size"] as! Double, fact["viewport"] as! Double)
  let view = Scrolling(
    configuration: configuration(fact["configuration"]!), size: size, viewport: viewport,
    opacities: ["topLeading", "identity", "bottomTrailing"].map { values[$0]! })
  let window = window(view, CGSize(width: width, height: viewport))
  let rows = try (given["times"] as! [Double]).map { time -> [Any] in
    try scroll(window, to: (size + viewport) * time / 1000)
    for _ in 0..<3 {
      _ = Cross(window)
      wait(0.03)
    }
    return [time, ["opacity": rounded(Cross(window).column.max()!)]]
  }
  return ["name": given["name"]!, "at": rows]
}
