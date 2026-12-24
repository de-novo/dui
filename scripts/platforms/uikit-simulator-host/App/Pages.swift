// The pages of a `UIPageViewController` that scrolls: where both are in each frame.
import UIKit

@MainActor private func turn(_ root: UIViewController, _ axis: UIPageViewController.NavigationOrientation, _ way: UIPageViewController.NavigationDirection, _ space: CGFloat) async -> [[Any]] {
  let controller = UIPageViewController(transitionStyle: .scroll, navigationOrientation: axis, options: [.interPageSpacing: space])
  let pages = [UIColor.red, .blue].map { color in
    let page = UIViewController()
    page.view.backgroundColor = color
    return page
  }
  root.addChild(controller)
  controller.view.frame = CGRect(x: 20, y: 150, width: 300, height: 400)
  root.view.addSubview(controller.view)
  controller.setViewControllers([pages[0]], direction: .forward, animated: false)
  await pause(0.4)
  var steps: [[Any]] = []
  controller.setViewControllers([pages[1]], direction: way, animated: true)
  await Frames.during(0.6) { time in
    let places = pages.map { page -> [Double] in
      guard page.view.window != nil, let shown = page.view.layer.presentation(), let frame = controller.view.layer.presentation() else { return [] }
      let place = shown.convert(CGPoint.zero, to: frame)
      return [place.x, place.y].map(rounded)
    }
    steps.append([rounded(time)] + places)
  }
  controller.view.removeFromSuperview()
  controller.removeFromParent()
  return steps
}

@MainActor func pages(_ root: UIViewController, _ name: String) async {
  // The first page of an app comes late, while UIKit loads what it needs.
  _ = await turn(root, .horizontal, .forward, 20)
  var found: Facts = ["rightToLeft": root.view.effectiveUserInterfaceLayoutDirection == .rightToLeft]
  found["horizontal forward"] = await turn(root, .horizontal, .forward, 20)
  found["horizontal reverse"] = await turn(root, .horizontal, .reverse, 20)
  found["vertical forward"] = await turn(root, .vertical, .forward, 20)
  found["vertical reverse"] = await turn(root, .vertical, .reverse, 0)
  Record.shared.write(name, found)
}
