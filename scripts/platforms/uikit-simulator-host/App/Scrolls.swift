// Scroll views: the bars that flash, a zoom of the app, and what a finger does past the edge.
import UIKit

@MainActor private final class Zoomed: NSObject, UIScrollViewDelegate {
  let content = UIView()
  /// The speed in points a millisecond that UIKit goes on with after the finger is gone.
  var thrown: [Double] = []
  func viewForZooming(in scrollView: UIScrollView) -> UIView? { content }
  func scrollViewWillEndDragging(_ scrollView: UIScrollView, withVelocity velocity: CGPoint, targetContentOffset: UnsafeMutablePointer<CGPoint>) { thrown = [velocity.x, velocity.y].map(rounded) }
}

@MainActor private func scrollView(_ root: UIViewController, _ frame: CGRect, _ content: CGSize, _ delegate: Zoomed) -> UIScrollView {
  let view = UIScrollView(frame: frame)
  view.contentInsetAdjustmentBehavior = .never
  view.delegate = delegate
  delegate.content.frame = CGRect(origin: .zero, size: content)
  delegate.content.backgroundColor = .orange
  view.addSubview(delegate.content)
  view.contentSize = content
  root.view.addSubview(view)
  return view
}

@MainActor func flash(_ root: UIViewController) async {
  let owner = Zoomed()
  let view = scrollView(root, CGRect(x: 20, y: 150, width: 300, height: 300), CGSize(width: 300, height: 1200), owner)
  await pause(2.5)
  var steps: [[Double]] = []
  view.flashScrollIndicators()
  await Frames.during(2) { time in
    let bars = view.subviews.filter { $0 !== owner.content && $0.frame.height > $0.frame.width }
    guard let bar = bars.first, let shown = bar.layer.presentation() else { return }
    steps.append([rounded(time), rounded(CGFloat(shown.opacity)), rounded(bar.frame.minX), rounded(bar.frame.minY), rounded(bar.frame.width), rounded(bar.frame.height)])
  }
  Record.shared.write("flash", steps)
  view.removeFromSuperview()
}

@MainActor func zooms(_ root: UIViewController) async {
  let owner = Zoomed()
  let view = scrollView(root, CGRect(x: 20, y: 150, width: 300, height: 400), CGSize(width: 600, height: 800), owner)
  (view.minimumZoomScale, view.maximumZoomScale) = (0.1, 10)
  await pause(0.3)
  var found: [Facts] = []
  for scale in [2, 3, 1, 1.1, 5, 0.5] as [CGFloat] {
    let from = view.zoomScale
    view.setZoomScale(scale, animated: true)
    found.append(["from": rounded(from), "to": rounded(scale), "animations": animations(of: owner.content.layer)])
    await pause(0.6)
  }
  let from = view.zoomScale
  view.zoom(to: CGRect(x: 150, y: 100, width: 100, height: 100), animated: true)
  found.append(["from": rounded(from), "to": rounded(view.zoomScale), "rect": true, "animations": animations(of: owner.content.layer)])
  await pause(0.6)
  Record.shared.write("zooms", found)
  view.removeFromSuperview()
}

/// A scroll view for the finger of Touch.swift. A tap on "next" ends the steps of one drag, and
/// the next one begins with the scroll view as its place in this list says.
private let drags: [(height: CGFloat, offset: CGFloat)] = [400, 400, 400, 400, 400, 400, 400, 400, 200, 600].map { ($0, 0) } + [(400, 150), (400, 150), (400, 150), (400, 0), (400, 0)]

@MainActor func touched(_ root: UIViewController) {
  let owner = Zoomed()
  let view = scrollView(root, CGRect(x: 20, y: 150, width: 300, height: drags[0].height), CGSize(width: 300, height: 1200), owner)
  view.alwaysBounceHorizontal = true
  (view.minimumZoomScale, view.maximumZoomScale) = (1, 2)
  view.accessibilityIdentifier = "scroll"
  let next = UIButton(frame: CGRect(x: 20, y: 80, width: 100, height: 44), primaryAction: UIAction(title: "next") { _ in })
  next.accessibilityIdentifier = "next"
  root.view.addSubview(next)
  var (all, steps, released): ([Facts], [[Double]], [Facts]) = ([], [], [])
  let frames = Frames()
  next.addAction(UIAction { _ in
    all.append(["height": view.frame.height, "thrown": owner.thrown, "steps": steps, "released": released])
    Record.shared.write("touches", all)
    (steps, released, owner.thrown) = ([], [], [])
    let given = drags[min(all.count, drags.count - 1)]
    view.frame.size.height = given.height
    view.setZoomScale(1, animated: false)
    view.setContentOffset(CGPoint(x: 0, y: given.offset), animated: false)
  }, for: .touchUpInside)
  frames.begin { time in
    let moved = view.panGestureRecognizer.translation(in: view)
    let speed = view.panGestureRecognizer.velocity(in: view)
    let scale = owner.content.layer.presentation()?.value(forKeyPath: "transform.scale.x") as? CGFloat ?? 1
    let row = [rounded(time), rounded(view.contentOffset.x), rounded(view.contentOffset.y), view.isTracking ? 1 : 0, view.isDecelerating ? 1 : 0] + [moved.x, moved.y, speed.x, speed.y, view.zoomScale, view.pinchGestureRecognizer?.scale ?? 1, scale].map(rounded)
    if released.isEmpty { released = animations(of: owner.content.layer) }
    if let last = steps.last, last.dropFirst().elementsEqual(row.dropFirst()) { return }
    steps.append(row)
  }
}
