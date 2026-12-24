// Where a `ScrollView` of SwiftUI is after a transaction that scrolls it to a view, or that changes
// the size of what it holds.
import SwiftUI

@Observable private final class Content {
  var position = ScrollPosition(idType: Int.self)
  var above = 0
}

private struct Rows: View {
  @Bindable var content: Content
  let target: CGFloat
  let anchor: UnitPoint?
  var body: some View {
    let view = ScrollView {
      VStack(spacing: 0) {
        ForEach((0 - content.above)..<20, id: \.self) { row in Color.red.frame(width: 100, height: row == 9 ? target : 50) }
      }
      .scrollTargetLayout()
    }
    .scrollPosition($content.position)
    .frame(width: 100, height: 200)
    if let anchor { view.defaultScrollAnchor(anchor) } else { view }
  }
}

private func point(_ share: Any?) -> UnitPoint? { (share as? Double).map { UnitPoint(x: 0.5, y: $0) } }

private func scrollView(in view: UIView) -> UIScrollView? { view as? UIScrollView ?? view.subviews.lazy.compactMap(scrollView).first }

func places(_ given: Facts) throws -> Facts {
  let values = (given["facts"] as! [Facts])[0]
  let arguments = values["arguments"] as! Facts
  let content = Content()
  let view = Rows(content: content, target: given["height"] as! Double, anchor: point(values["holds"]))
  let window = window(view, CGSize(width: 100, height: 200))
  let settle = { for _ in 0..<6 { wait(0.03); layOut(window) } }
  settle()
  guard let scroll = scrollView(in: window) else { throw HostError("there is no scroll view") }
  if let start = given["start"] as? Double { scroll.contentOffset.y = start }
  settle()
  var transaction = SwiftUI.Transaction()
  if values["target"] != nil {
    transaction.scrollTargetAnchor = point(arguments["scrollTargetAnchor"])
    withTransaction(transaction) { content.position.scrollTo(id: 9) }
  } else {
    transaction.scrollContentOffsetAdjustmentBehavior = (arguments["scrollContentOffsetAdjustmentBehavior"] as! String).hasSuffix("disabled") ? .disabled : .automatic
    withTransaction(transaction) { content.above = 3 }
  }
  settle()
  return ["name": given["name"]!, "at": [[0, rounded(scroll.contentOffset.y)]]]
}
