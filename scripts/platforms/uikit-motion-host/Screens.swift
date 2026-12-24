// Screens and table rows that UIKit itself brings and takes away. UIKit starts the animations;
// then the clock of the window stops, and every moment is looked at by itself.
import UIKit

private let screen = CGSize(width: 400, height: 400)
private let red = UIColor(red: 1, green: 0, blue: 0, alpha: 1)

private final class Rows: NSObject, UITableViewDataSource {
  var count = 5
  func tableView(_ table: UITableView, numberOfRowsInSection section: Int) -> Int { count }
  func tableView(_ table: UITableView, cellForRowAt path: IndexPath) -> UITableViewCell { UITableViewCell() }
}

/// When the last of the animations begins: UIKit starts what goes with a movement before it.
private func begin(_ layer: CALayer) -> Double? {
  let own = (layer.animationKeys() ?? []).compactMap { layer.animation(forKey: $0)?.beginTime }.filter { $0 > 0 }
  return (own + (layer.sublayers ?? []).compactMap(begin)).max()
}

/// Stops the clock of the window when UIKit has started its animations, and says when that was.
private func stopped(_ window: UIWindow, _ name: Any) throws -> Double {
  for _ in 0..<100 {
    if let time = begin(window.layer) {
      window.layer.speed = 0
      return time
    }
    wait(0.02)
  }
  throw HostError("UIKit started no animation for \(name)")
}

private let styles: [String: UIModalTransitionStyle] = [
  "coverVertical": .coverVertical, "crossDissolve": .crossDissolve, "flipHorizontal": .flipHorizontal,
]
private let changes: [String: UITableView.RowAnimation] = [
  "fade": .fade, "left": .left, "right": .right, "top": .top, "bottom": .bottom, "middle": .middle, "automatic": .automatic,
]

/// Shows or takes away a screen. The one that is looked at is red and the other is clear.
private func present(_ style: UIModalTransitionStyle, looksAtPresenting: Bool, enters: Bool) -> (UIWindow, UIView) {
  let (below, above) = (UIViewController(), UIViewController())
  let window = stage(screen, below)
  window.backgroundColor = .clear
  let looked = looksAtPresenting ? below : above
  looked.view.backgroundColor = red
  above.modalPresentationStyle = .fullScreen
  above.modalTransitionStyle = style
  let presents = enters != looksAtPresenting
  // The one below has come before the other one does.
  wait(0.05)
  var isThere = false
  below.present(above, animated: presents) { isThere = true }
  if !presents {
    for _ in 0..<250 where !isThere { wait(0.02) }
    above.dismiss(animated: true)
  }
  return (window, looked.view)
}

private func change(_ animation: UITableView.RowAnimation, enters: Bool) -> (UIWindow, UIView) {
  let window = stage(screen)
  let table = UITableView(frame: window.bounds)
  let rows = Rows()
  let path = IndexPath(row: 1, section: 0)
  table.dataSource = rows
  table.rowHeight = 40
  // The window may have a bar at its top.
  table.contentInsetAdjustmentBehavior = .never
  window.addSubview(table)
  table.layoutIfNeeded()
  wait(0.05)
  let old = table.cellForRow(at: path)!
  rows.count += enters ? 1 : -1
  if enters { table.insertRows(at: [path], with: animation) } else { table.deleteRows(at: [path], with: animation) }
  // The table holds its source weakly.
  objc_setAssociatedObject(table, "rows", rows, .OBJC_ASSOCIATION_RETAIN)
  return (window, enters ? table.cellForRow(at: path)! : old)
}

/// The corners and the opacity of a layer now, from the middle of the place where it is at rest.
private func shown(_ layer: CALayer, _ window: UIWindow, at rest: CGPoint) -> Facts {
  let now = layer.presentation() ?? layer
  let frame = now.convert(now.bounds, to: window.layer.presentation() ?? window.layer)
  var opacity: Float = 1
  var next: CALayer? = layer
  while let one = next {
    opacity *= (one.presentation() ?? one).opacity
    next = one.superlayer
  }
  let corner = { (x: CGFloat, y: CGFloat) in [rounded(Double(x - rest.x)), rounded(Double(y - rest.y))] }
  let corners = [corner(frame.minX, frame.minY), corner(frame.maxX, frame.minY), corner(frame.maxX, frame.maxY), corner(frame.minX, frame.maxY)]
  return ["corners": corners, "opacity": rounded(Double(opacity)), "shade": 0]
}

func screens(_ given: Facts) throws -> Facts {
  let names = ((given["facts"] as! [Facts])[0]["transition"] as! String).components(separatedBy: ".")
  let enters = given["phase"] as! String == "enter"
  let isRow = names[1] == "RowAnimation"
  let name = names[isRow ? 2 : 1]
  let (window, view) =
    isRow
    ? change(changes[name]!, enters: enters)
    : present(styles[name]!, looksAtPresenting: names.last == "presenting", enters: enters)
  let start = try stopped(window, given["name"]!)
  let rest = isRow ? CGPoint(x: screen.width / 2, y: 60) : CGPoint(x: screen.width / 2, y: screen.height / 2)
  let rows = (given["times"] as! [Double]).map { time -> [Any] in
    window.layer.timeOffset = start + time / 1000
    CATransaction.flush()
    if name == "flipHorizontal" { return [time, seen(window, upright: true) ?? ["opacity": 0]] }
    return [time, shown(view.layer, window, at: rest)]
  }
  return ["name": given["name"]!, "at": rows]
}
