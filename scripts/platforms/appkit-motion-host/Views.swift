// Views of AppKit that move by themselves: tabs, pages, table rows and the selection of a
// scrubber. Core Animation moves most of them, so the clock stands still and every time is exact.
import AppKit

final class Flipped: NSView { override var isFlipped: Bool { true } }

private func filled(_ view: NSView = NSView()) -> NSView {
  view.wantsLayer = true
  view.layer!.backgroundColor = .black
  return view
}

private final class Content: NSViewController {
  override func loadView() { view = filled() }
}

/// Where a layer is drawn, next to where it lies at rest, and what cuts and covers it.
private struct Look {
  let window: Window
  let view: NSView
  let rest: CGRect

  init(_ window: Window, _ view: NSView, rest: CGRect) {
    (self.window, self.view, self.rest) = (window, view, rest)
  }

  /// When the view or the one that cuts it begins to move, or else anything of the window.
  var began: Double? {
    [view.layer, view.layer?.superlayer].lazy.compactMap { $0.flatMap(first) }.first ?? begin(window.layer)
  }

  /// A box in the coordinates of the window, with y down.
  private func placed(_ box: CGRect, in layer: CALayer) -> CGRect {
    let place = layer.convert(box, to: window.layer.presentation() ?? window.layer)
    if window.content.isFlipped { return place }
    return CGRect(x: place.minX, y: window.bounds.height - place.maxY, width: place.width, height: place.height)
  }

  var facts: Facts {
    guard let layer = view.layer, let now = layer.presentation() else { return ["opacity": 0] }
    let box = placed(now.bounds, in: now)
    let (x, y) = (box.minX - rest.midX, box.minY - rest.midY)
    var facts: Facts = [
      "corners": [[x, y], [x + box.width, y], [x + box.width, y + box.height], [x, y + box.height]].map { $0.map { rounded($0, 1e3) } }
    ]
    var opacity = Double(now.opacity)
    // A view of AppKit may lie in one of its own that cuts it.
    if let around = layer.superlayer, around.masksToBounds, let outer = around.presentation(), around.bounds.width == layer.bounds.width {
      let shown = placed(outer.bounds, in: outer)
      facts["cut"] = [shown.minY - box.minY, box.maxY - shown.maxY].map { rounded(max($0, 0), 1e3) }
      opacity *= Double(outer.opacity)
    }
    facts["opacity"] = rounded(opacity)
    if let filter = now.filters?.first as? NSObject, let color = filter.value(forKey: "inputColor") {
      let sRGB = CGColorSpace(name: CGColorSpace.sRGB)!
      facts["brightness"] = rounded(Double((color as! CGColor).converted(to: sRGB, intent: .defaultIntent, options: nil)!.components![0]))
    }
    if layer.shadowOpacity > 0 {
      facts["shadow"] = [layer.shadowOffset.width, layer.shadowOffset.height, layer.shadowRadius, CGFloat(layer.shadowOpacity)].map { rounded(Double($0)) }
    }
    if layer.zPosition != 0 { facts["zPosition"] = Double(layer.zPosition) }
    return facts
  }
}

/// Two controllers of which the second takes the place of the first. `leaves` looks at the first.
private func controllers(_ type: String, _ options: NSViewController.TransitionOptions, _ size: CGSize, leaves: Bool) -> (Window, () -> Look) {
  let (old, new) = (Content(), Content())
  if type.hasPrefix("NSTabViewController") {
    let tabs = NSTabViewController()
    tabs.tabStyle = .unspecified
    tabs.transitionOptions = options
    [old, new].forEach(tabs.addChild)
    let window = Window(tabs.view, size)
    return (window, {
      tabs.selectedTabViewItemIndex = 1
      return Look(window, leaves ? old.view : new.view, rest: window.bounds)
    })
  }
  let parent = Content()
  let window = Window(parent.view, size)
  for child in [old, new] {
    parent.addChild(child)
    child.view.frame = window.bounds
  }
  parent.view.addSubview(old.view)
  return (window, {
    parent.transition(from: old, to: new, options: options)
    return Look(window, leaves ? old.view : new.view, rest: window.bounds)
  })
}

private final class Pages: NSObject, NSPageControllerDelegate {
  func pageController(_ controller: NSPageController, identifierFor object: Any) -> NSPageController.ObjectIdentifier { object as! String }
  func pageController(_ controller: NSPageController, viewControllerForIdentifier identifier: NSPageController.ObjectIdentifier) -> NSViewController { Content() }
}

private let pageStyles: [String: NSPageController.TransitionStyle] = [
  "stackHistory": .stackHistory, "stackBook": .stackBook, "horizontalStrip": .horizontalStrip,
]

private func pages(_ names: [String], _ size: CGSize, leaves: Bool, isDark: Bool) throws -> (Window, () -> Look) {
  guard let style = pageStyles[names[0]] else { throw HostError("no such page style: \(names[0])") }
  let (controller, pages) = (NSPageController(), Pages())
  controller.delegate = pages
  controller.view = filled()
  controller.transitionStyle = style
  let window = Window(controller.view, size, isDark: isDark)
  controller.arrangedObjects = ["one", "other"]
  let back = names.last == "back"
  controller.selectedIndex = back ? 1 : 0
  return (window, {
    withExtendedLifetime(pages) { controller.animator().selectedIndex = back ? 0 : 1 }
    // The pages are drawn in views of the controller, the old one first.
    return Look(window, controller.view.subviews[0].subviews[leaves ? 0 : 1], rest: window.bounds)
  })
}

private final class Rows: NSObject, NSTableViewDataSource, NSTableViewDelegate {
  var count = 4
  func numberOfRows(in table: NSTableView) -> Int { count }
  func tableView(_ table: NSTableView, viewFor column: NSTableColumn?, row: Int) -> NSView? { filled() }
}

private let rowOptions: [String: NSTableView.AnimationOptions] = [
  "effectFade": .effectFade, "effectGap": .effectGap, "slideUp": .slideUp, "slideDown": .slideDown, "slideLeft": .slideLeft, "slideRight": .slideRight,
]
private let controllerOptions: [String: NSViewController.TransitionOptions] = [
  "crossfade": .crossfade, "slideUp": .slideUp, "slideDown": .slideDown, "slideLeft": .slideLeft, "slideRight": .slideRight,
  "slideForward": .slideForward, "slideBackward": .slideBackward,
]

/// The second row comes or goes; with `neighbour` the row after it is looked at.
private func rows(_ options: NSTableView.AnimationOptions, _ size: CGSize, leaves: Bool, neighbour: Bool) -> (Window, () -> Look) {
  let (table, rows) = (NSTableView(), Rows())
  table.addTableColumn(NSTableColumn(identifier: .init("column")))
  table.style = .plain
  table.headerView = nil
  table.rowHeight = size.height
  table.intercellSpacing = .zero
  (table.dataSource, table.delegate) = (rows, rows)
  let scroll = NSScrollView()
  scroll.documentView = table
  let window = Window(scroll, CGSize(width: size.width, height: size.height * 6))
  table.reloadData()
  layOut(window)
  return (window, {
    let looked = leaves || neighbour ? table.rowView(atRow: neighbour && leaves ? 2 : 1, makeIfNecessary: true)! : nil
    rows.count += leaves ? -1 : 1
    withExtendedLifetime(rows) {
      leaves ? table.removeRows(at: [1], withAnimation: options) : table.insertRows(at: [1], withAnimation: options)
    }
    layOut(window)
    let place = CGRect(x: 0, y: size.height * (neighbour && !leaves ? 2 : 1), width: size.width, height: size.height)
    return Look(window, looked ?? table.rowView(atRow: 1, makeIfNecessary: true)!, rest: place)
  })
}

private final class Items: NSObject, NSScrubberDataSource {
  func numberOfItems(for scrubber: NSScrubber) -> Int { 5 }
  func scrubber(_ scrubber: NSScrubber, viewForItemAt index: Int) -> NSScrubberItemView { NSScrubberItemView() }
}

/// The mark under the chosen item, which goes from the first item to the fourth.
private func scrubber(_ size: CGSize, floats: Bool, leaves: Bool) -> (Window, () -> Look) {
  let (scrubber, items) = (NSScrubber(), Items())
  scrubber.dataSource = items
  scrubber.floatsSelectionViews = floats
  scrubber.selectionBackgroundStyle = .roundedBackground
  scrubber.mode = .fixed
  let layout = NSScrubberFlowLayout()
  layout.itemSize = size
  scrubber.scrubberLayout = layout
  let window = Window(scrubber, CGSize(width: size.width * 6, height: size.height))
  scrubber.reloadData()
  layOut(window)
  scrubber.selectedIndex = 0
  layOut(window)
  func marks(_ view: NSView) -> [NSView] { view is NSScrubberSelectionView ? [view.superview!] : view.subviews.flatMap(marks) }
  return (window, {
    let old = marks(scrubber)[0]
    withExtendedLifetime(items) { scrubber.animator().selectedIndex = 3 }
    layOut(window)
    let new = marks(scrubber).last { $0 !== old } ?? old
    let place = CGRect(origin: CGPoint(x: leaves ? 0 : 3 * size.width, y: 0), size: size)
    return Look(window, leaves ? old : new, rest: place.insetBy(dx: -1, dy: -1))
  })
}

private func subject(_ given: Facts) throws -> (Window, () -> Look) {
  let fact = (given["facts"] as! [Facts])[0]
  let (call, size) = (fact["transition"] as? Facts ?? fact["spec"] as! Facts, fact["size"] as! [String: Double])
  let type = call["type"] as! String
  let arguments = call["arguments"] as? Facts ?? [:]
  let names = (arguments["options"] ?? arguments["withAnimation"]) as? [String] ?? []
  let box = CGSize(width: size["width"]!, height: size["height"]!)
  let leaves = given["phase"] as? String == "exit"
  if type == "NSScrubber.selection" {
    // The mark is a point larger than its item at every side.
    return scrubber(CGSize(width: box.width - 2, height: box.height - 2), floats: fact["motion"] as! String == "change", leaves: leaves)
  }
  if type.hasPrefix("NSPageController") { return try pages(type.split(separator: ".").dropFirst(2).map(String.init), box, leaves: leaves, isDark: fact["colorScheme"] as? String == "dark") }
  if type.hasPrefix("NSTableView") { return rows(NSTableView.AnimationOptions(names.map { rowOptions[$0]! }), box, leaves: leaves, neighbour: given["neighbour"] != nil) }
  return controllers(type, NSViewController.TransitionOptions(names.map { controllerOptions[$0]! }), box, leaves: leaves)
}

/// When the first animation of this layer begins.
private func first(_ layer: CALayer) -> Double? {
  (layer.animationKeys() ?? []).compactMap { layer.animation(forKey: $0)?.beginTime }.filter { $0 > 0 }.min()
}

/// When something of this layer or under it begins to move.
private func begin(_ layer: CALayer) -> Double? {
  ([first(layer)] + (layer.sublayers ?? []).map(begin)).compactMap { $0 }.min()
}

func views(_ given: Facts) throws -> Facts {
  let (window, start) = try subject(given)
  wait(0.05)
  let look = start()
  CATransaction.flush()
  for _ in 0..<50 where look.began == nil { wait(0.004) }
  // AppKit gives a page its shadow and its place in the order a little later.
  wait(0.03)
  guard let began = look.began else { throw HostError("AppKit moved nothing for \(given["name"]!)") }
  let times = given["times"] as! [Double]
  // A row that slides in from a side is moved by a timer of AppKit.
  if given["timer"] != nil {
    let now = { (CACurrentMediaTime() - began) * 1000 }
    let rows = times.map { time -> [Any] in
      while now() < time { wait(0.001) }
      return [rounded(now(), 10), look.facts]
    }
    return ["name": given["name"]!, "at": rows]
  }
  window.layer.speed = 0
  let rows = times.map { time -> [Any] in
    window.layer.timeOffset = began + time / 1000
    CATransaction.flush()
    return [time, look.facts]
  }
  return ["name": given["name"]!, "at": rows]
}
