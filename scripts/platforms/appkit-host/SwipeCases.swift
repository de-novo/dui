// The actions of a table row, which a swipe over the row uncovers. The host sends the table a scroll
// of two fingers in a transparent window, so AppKit asks for the actions and makes their buttons.
// The hidden window does not go on with the swipe, so the host then gives the group of buttons the
// width they ask for, and AppKit lays them out in it.
import AppKit

private struct Action {
  let title: String
  var destructive = false
  var icon = false

  var given: Facts {
    var slots: Facts = ["label": [title]]
    if icon { slots["icon"] = [blockIcon] }
    var facts: Facts = ["kind": "swipe-action", "slots": slots]
    if destructive { facts["variant"] = "destructive" }
    return facts
  }
}

private struct SwipeCase {
  var name: String? = nil
  var height: CGFloat = 24
  let actions: [Action]
  /// The actions stand at the start of the row.
  var leading = false
}

private final class SwipedRows: NSObject, NSTableViewDataSource, NSTableViewDelegate {
  let actions: [Action]
  init(_ actions: [Action]) { self.actions = actions }
  func numberOfRows(in table: NSTableView) -> Int { 1 }
  func tableView(_ table: NSTableView, viewFor column: NSTableColumn?, row: Int) -> NSView? { NSTextField(labelWithString: "Notes") }
  func tableView(_ table: NSTableView, rowActionsForRow row: Int, edge: NSTableView.RowActionEdge) -> [NSTableViewRowAction] {
    actions.map { one in
      let action = NSTableViewRowAction(style: one.destructive ? .destructive : .regular, title: one.title) { _, _ in }
      if one.icon { action.image = blockImage(16) }
      return action
    }
  }
}

/// An event of a scroll sideways over the middle of a view.
private func fingers(over view: NSView, _ phase: CGScrollPhase, by distance: Int32 = 0) -> NSEvent {
  guard let event = CGEvent(scrollWheelEvent2Source: nil, units: .pixel, wheelCount: 2, wheel1: 0, wheel2: distance, wheel3: 0),
    let window = view.window, let screen = NSScreen.screens.first
  else { stop("no scroll event") }
  event.setIntegerValueField(.scrollWheelEventIsContinuous, value: 1)
  event.setIntegerValueField(.scrollWheelEventScrollPhase, value: Int64(phase.rawValue))
  let point = window.convertPoint(toScreen: view.convert(NSPoint(x: view.bounds.midX, y: view.bounds.midY), to: nil))
  event.location = CGPoint(x: point.x, y: screen.frame.height - point.y)
  guard let made = NSEvent(cgEvent: event) else { stop("no scroll event") }
  return made
}

private func openActions(_ one: SwipeCase, in scene: Scene) -> Staged {
  keepWindowsUnseen()
  let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 500, height: 200), styleMask: [.titled], backing: .buffered, defer: false)
  window.isReleasedWhenClosed = false
  window.appearance = scene.appearance
  let table = NSTableView(frame: NSRect(x: 0, y: 0, width: 500, height: 200))
  let source = SwipedRows(one.actions)
  let column = NSTableColumn(identifier: .init("Name"))
  column.width = 460
  table.addTableColumn(column)
  table.headerView = nil
  table.rowHeight = one.height
  (table.dataSource, table.delegate) = (source, source)
  let scroll = NSScrollView(frame: table.frame)
  scroll.documentView = table
  scroll.drawsBackground = false
  table.backgroundColor = .clear
  window.contentView?.addSubview(scroll)
  table.reloadData()
  window.orderBack(nil)
  RunLoop.current.run(until: Date(timeIntervalSinceNow: 0.05))
  guard let row = table.rowView(atRow: 0, makeIfNecessary: true) else { stop("the table has no row") }
  // AppKit follows the fingers in a loop of its own, which ends with the host's reading.
  var open: Staged?
  let read = Timer(timeInterval: 0.05, repeats: true) { timer in
    guard uncovered(row, one) else { return }
    timer.invalidate()
    open = readActions(of: row, in: scroll, one, scene)
    app.postEvent(fingers(over: row, .ended), atStart: false)
  }
  for mode in [RunLoop.Mode.default, .eventTracking] { RunLoop.current.add(read, forMode: mode) }
  table.scrollWheel(with: fingers(over: row, .began, by: one.leading ? -12 : 12))
  let limit = Date(timeIntervalSinceNow: 2)
  while open == nil && Date() < limit { RunLoop.current.run(until: Date(timeIntervalSinceNow: 0.02)) }
  window.close()
  guard let open else { stop("the actions of the row did not open") }
  return withExtendedLifetime(source) { open }
}

/// The view that AppKit put over the row for its actions, one button for each.
private func group(of row: NSView, _ one: SwipeCase) -> NSView {
  guard let group = row.subviews.first(where: { $0.subviews.count == one.actions.count && !($0 is NSControl) }) else { stop("the row has no actions") }
  return group
}

/// Gives the buttons their width, and answers whether they stand there. AppKit lets each one grow past
/// its size and back while it appears.
private func uncovered(_ row: NSView, _ one: SwipeCase) -> Bool {
  let group = group(of: row, one)
  let width = group.subviews.map(\.frame.width).reduce(0, +)
  if group.frame.width == 0 {
    group.frame = NSRect(x: one.leading ? group.frame.minX : group.frame.maxX - width, y: 0, width: width, height: row.bounds.height)
    group.needsLayout = true
    return false
  }
  let layers = group.subviews.compactMap(\.layer)
  guard layers.allSatisfy({ $0.opacity == 1 && CATransform3DIsIdentity($0.transform) }) else { return false }
  layers.forEach { $0.removeAllAnimations() }
  return true
}

/// The actions alone: the rest of the row is the application's. They are drawn with the views around
/// them, because a table counts its rows from the top and AppKit fills their layers for that.
private func readActions(of row: NSView, in table: NSView, _ one: SwipeCase, _ scene: Scene) -> Staged {
  let group = group(of: row, one)
  guard let window = row.window, window.alphaValue == 0 else { stop("the window of the table is not hidden") }
  for view in row.subviews where view !== group { view.isHidden = true }
  for label in group.subviews.flatMap(\.subviews) { label.needsDisplay = true }
  window.displayIfNeeded()
  CATransaction.flush()
  var staged = Staged(window: window, frame: group, layers: [table])
  var facts: [String: [Facts]] = [:]
  for button in group.subviews.sorted(by: { $0.frame.minX < $1.frame.minX }) {
    let inside = { (view: NSView) in rect(place(view, in: group)) }
    guard let pill = button.subviews.first(where: { !($0 is NSTextField) }), let label = button.subviews.lazy.compactMap({ $0 as? NSTextField }).first, let font = label.font else { stop("an action has no label") }
    facts["pills", default: []].append(inside(pill))
    facts["labels", default: []].append(["text": label.stringValue, "frame": inside(label), "font": describe(font)])
    facts["images", default: []] += pill.subviews.filter { $0.bounds.width > 0 }.map { ["frame": inside($0)] }
  }
  let edge = one.leading ? group.frame.minX : row.bounds.width - group.frame.maxX
  let pictures = Dictionary(uniqueKeysWithValues: scales.compactMap { scale in (try? layerPicture(staged, scene: scene, scale: scale)).map { (scale, $0) } })
  staged.taken = Taken(parts: (facts as Facts).merging(["edge": number(edge)]) { $1 }, pictures: pictures)
  return staged
}

private let two = [Action(title: "Delete", destructive: true), Action(title: "Flag")]
private let pictured = [Action(title: "Delete", destructive: true, icon: true), Action(title: "Flag", icon: true)]

private let swipeCases: [SwipeCase] = [
  SwipeCase(actions: [Action(title: "Archive")]),
  SwipeCase(name: "two", actions: two),
  SwipeCase(name: "leading", actions: two.reversed(), leading: true),
  SwipeCase(name: "low", height: 17, actions: two),
  SwipeCase(name: "high", height: 32, actions: two),
  SwipeCase(name: "higher", height: 60, actions: two),
  SwipeCase(name: "icon", actions: pictured),
  SwipeCase(name: "icon-high", height: 32, actions: pictured),
  SwipeCase(name: "icon-higher", height: 50, actions: pictured),
  SwipeCase(name: "icon-below", height: 51, actions: pictured),
  SwipeCase(name: "icon-short", height: 60, actions: [Action(title: "A", icon: true)]),
]

/// The fill of the last action, the picture in it, and its words where they stand under it.
private func actionProbes(_ one: SwipeCase) -> (NSView) -> [String: Probe] {
  { group in
    let last = group.subviews.max { $0.frame.minX < $1.frame.minX }
    guard let last, let pill = last.subviews.first(where: { !($0 is NSTextField) }), let label = last.subviews.first(where: { $0 is NSTextField }) else { return [:] }
    let (fill, words) = (place(pill, in: group), place(label, in: group))
    var probes: [String: Probe] = ["fill": .color(fill.minX + 5, fill.midY)]
    if let picture = pill.subviews.first(where: { $0.bounds.width > 0 }) {
      let area = place(picture, in: group)
      probes["picture"] = .extent(area.midX, area.midY)
    }
    if words.minY > fill.maxY { probes["words"] = .mark(words.insetBy(dx: 2, dy: 0), background: nil) }
    return probes
  }
}

let swipeSpecs: [Spec] = swipeCases.map { one in
  Spec(
    kind: "swipe-actions", variant: nil, source: "NSTableViewDelegate.tableView(_:rowActionsForRow:edge:)", part: one.name,
    probes: actionProbes(one), given: ["content": one.actions.map(\.given)],
    counts: ["row-height": number(one.height)], stage: { openActions(one, in: $0) }, make: { NSView() })
}
