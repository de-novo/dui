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

private func configuration(_ call: Any) -> ScrollTransitionConfiguration {
  guard let given = (call as? Facts)?["arguments"] as? Facts else { return .interactive }
  let made = given["timingCurve"] as? String == "UnitCurve.easeIn" ? ScrollTransitionConfiguration.interactive(timingCurve: .easeIn) : .interactive
  if let visible = ((given["threshold"] as? Facts)?["arguments"] as? Facts)?["amount"] as? Double { return made.threshold(.visible(visible)) }
  return given["threshold"] as? String == "centered" ? made.threshold(.centered) : made
}

private func scrollView(_ view: UIView) -> UIScrollView? {
  (view as? UIScrollView) ?? view.subviews.lazy.compactMap(scrollView).first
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
  guard let scroll = scrollView(window) else { throw HostError("the scroll view is not there") }
  let rows = (given["times"] as! [Double]).map { time -> [Any] in
    scroll.contentOffset.y = (size + viewport) * time / 1000
    for _ in 0..<3 {
      _ = Cross(window)
      wait(0.03)
    }
    return [time, ["opacity": rounded(Cross(window).column.max()!)]]
  }
  return ["name": given["name"]!, "at": rows]
}
