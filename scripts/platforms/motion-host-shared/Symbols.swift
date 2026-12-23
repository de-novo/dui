// The effects of symbols. They follow the display link and no clock of a layer, so the links of
// this process tell a time that the host sets, a frame after the other, and a picture of each
// frame gives the place, size, angle and opacity of every part of the symbol.
import QuartzCore
import Symbols

nonisolated(unsafe) private var heldTime = 0.0
/// The links that asked for the time since it last went on.
nonisolated(unsafe) private var asked: Set<ObjectIdentifier> = []

/// Every display link tells `heldTime` while there is one.
private let holdLinks: Void = {
  typealias Told = @convention(c) (AnyObject, Selector) -> Double
  for name in ["timestamp", "targetTimestamp"].map({ Selector($0) }) {
    let method = class_getInstanceMethod(CADisplayLink.self, name)!
    let told = unsafeBitCast(method_getImplementation(method), to: Told.self)
    let held: @convention(block) (AnyObject) -> Double = {
      asked.insert(ObjectIdentifier($0))
      return heldTime > 0 ? heldTime : told($0, name)
    }
    method_setImplementation(method, imp_implementationWithBlock(held))
  }
}()

private let frame = 1.0 / 60
private let side = 100.0
private let scale = 3.0
/// Some links ask for the time only 20 times a second, and on a busy machine much later. One that
/// has ended does not ask, so the wait is shorter after a frame at which none did.
private let patience = (running: 250, ended: 60)

/// The sums over the pixels of one part of the picture, each as opaque as it is.
private struct Part {
  var mass = 0.0, x = 0.0, y = 0.0, xx = 0.0, xy = 0.0, yy = 0.0

  mutating func add(_ alpha: Double, _ atX: Double, _ atY: Double) {
    mass += alpha
    x += alpha * atX
    y += alpha * atY
    xx += alpha * atX * atX
    xy += alpha * atX * atY
    yy += alpha * atY * atY
  }

  var middle: (x: Double, y: Double) { (x / mass, y / mass) }
  private var spread: (Double, Double, Double) {
    (xx / mass - middle.x * middle.x, xy / mass - middle.x * middle.y, yy / mass - middle.y * middle.y)
  }
  var size: Double {
    let (a, b, c) = spread
    return ((a + c) / 2 + (((a - c) / 2) * ((a - c) / 2) + b * b).squareRoot()).squareRoot()
  }
  /// The angle of the longer side.
  var degrees: Double {
    let (a, b, c) = spread
    return atan2(2 * b, a - c) / 2 * 180 / .pi
  }
}

private func columns(_ window: Window) -> [Part] {
  let picture = picture(window, scale)
  return (0..<picture.width).map { column in
    var part = Part()
    for row in 0..<picture.height {
      let alpha = Double(picture.alpha(column, row)) / 255
      if alpha > 0 { part.add(alpha, (Double(column) + 0.5) / scale, (Double(row) + 0.5) / scale) }
    }
    return part
  }
}

/// The columns of the picture put together between the `edges`.
private func parts(_ all: [Part], _ edges: [Int]) -> [Part] {
  zip([0] + edges, edges + [all.count]).map { from, to in
    all[from..<to].reduce(into: Part()) { sum, one in
      sum.mass += one.mass
      sum.x += one.x
      sum.y += one.y
      sum.xx += one.xx
      sum.xy += one.xy
      sum.yy += one.yy
    }
  }
}

/// The middle of every empty stretch between two parts of the symbol.
private func gaps(_ all: [Part]) -> [Int] {
  let filled = all.indices.filter { all[$0].mass > 0 }
  return zip(filled, filled.dropFirst()).filter { $1 > $0 + 1 }.map { ($0 + $1 + 1) / 2 }
}

private func shown(_ part: Part, _ rest: Part) -> Any {
  guard part.mass > 0 else { return ["opacity": 0] }
  let size = part.size / rest.size
  var turned = (part.degrees - rest.degrees).truncatingRemainder(dividingBy: 180)
  if turned < 0 { turned += 180 }
  return [
    "scale": rounded(size), "x": rounded(part.middle.x - rest.middle.x, 1e3), "y": rounded(part.middle.y - rest.middle.y, 1e3),
    "degrees": rounded(turned, 100), "opacity": rounded(part.mass / rest.mass / size / size, 1e3),
  ]
}

/// A symbol in a window with the calls that make it move.
private struct Subject {
  let window: Window
  var before: (() -> Void)?
  let start: () throws -> Void
}

/// The symbol in the image view of the platform.
private func imageSubject(_ given: Facts, _ effect: SymbolCase, _ points: Double) throws -> Subject {
  let symbol = try symbolImage(given["symbol"] as! String, points)
  let speck = try symbolImage("circle.fill", 1)
  let window = stage(CGSize(width: side, height: side))
  let view = symbolView(symbol, in: window)
  window.addSubview(view)
  let before = effect.before.map { before in { before(view) } }
  return Subject(window: window, before: effect.isEntering ? { view.image = speck } : before) {
    try effect.start(view, new: effect.isEntering ? symbol : speck)
  }
}

/// The symbol in SwiftUI, where a switch (`isActive`) or a new value (`value`) starts the effect.
@MainActor
private func viewSubject(_ given: Facts, _ effect: SymbolCase, _ points: Double, _ api: String) throws -> Subject {
  let state = SymbolState()
  let view = try effect.view(given["symbol"] as! String, points, state, counts: api == "value")
  let window = window(view, CGSize(width: side, height: side))
  let ends = effect.before != nil
  return Subject(window: window, before: ends ? { state.isActive = true } : nil) {
    if api == "value" { state.count += 1 } else { state.isActive = !ends }
  }
}

/// Whether the pictures differ. The display link of a window that nobody sees sometimes sleeps
/// through a whole effect.
private func moves(_ rows: [[Any]]) -> Bool {
  rows.contains { !($0[1] as! NSArray).isEqual(rows[0][1] as! NSArray) }
}

func symbols(_ given: Facts) throws -> Facts {
  _ = holdLinks
  var rows = try recorded(given)
  for _ in 0..<4 where !moves(rows) { rows = try recorded(given) }
  return ["name": given["name"]!, "at": rows]
}

private func recorded(_ given: Facts) throws -> [[Any]] {
  let fact = (given["facts"] as! [Facts])[0]
  let effect = SymbolCase(fact)
  let points = fact["pointSize"] as? Double ?? 40
  let subject = try (given["api"] as? String).map { api in try MainActor.assumeIsolated { try viewSubject(given, effect, points, api) } } ?? imageSubject(given, effect, points)
  let window = subject.window
  wait(0.05)
  let whole = columns(window)
  let edges = given["whole"] == nil ? gaps(whole) : []
  let rest = parts(whole, edges)
  let seen = { zip(parts(columns(window), edges), rest).map(shown) }
  let frames = given["frames"] as! [Int]
  let rows = given["api"] == nil && !symbolsGoByMachine ? try held(subject, frames, seen) : try running(subject, frames, seen)
  window.isHidden = true
  return rows
}

/// Views of SwiftUI and AppKit go by the time of the machine, so each row says at which frame it was taken.
private func running(_ subject: Subject, _ frames: [Int], _ seen: () -> [Any]) throws -> [[Any]] {
  func turn() {
    wait(0.002)
    layOut(subject.window)
  }
  func pass(_ seconds: Double) {
    let end = CACurrentMediaTime() + seconds
    while CACurrentMediaTime() < end { turn() }
  }
  if let before = subject.before {
    before()
    pass(0.6)
  }
  try subject.start()
  turn()
  let start = CACurrentMediaTime()
  return frames.map { wanted in
    while CACurrentMediaTime() < start + Double(wanted) * frame { turn() }
    layOut(subject.window)
    let now = CACurrentMediaTime()
    return [rounded((now - start) / frame, 100), seen()]
  }
}

/// UIKit goes by the display link, which tells the time of each frame here.
private func held(_ subject: Subject, _ frames: [Int], _ seen: () -> [Any]) throws -> [[Any]] {
  var time = CACurrentMediaTime()
  var links: Set<ObjectIdentifier> = []
  var isRunning = true
  /// Waits until every link that runs has seen the time.
  func tick() {
    asked = []
    for _ in 0..<(isRunning ? patience.running : patience.ended) where asked.isEmpty || !links.isSubset(of: asked) { wait(0.004) }
    links = asked
    isRunning = !asked.isEmpty
  }
  /// Runs `count` frames, as the effect allows no longer ones.
  func run(_ count: Int) {
    for _ in 0..<count {
      time += frame
      heldTime = time
      tick()
    }
  }
  heldTime = time
  if let before = subject.before {
    before()
    wait(0.05)
    run(20)
    wait(0.05)
  }
  time = max(time, CACurrentMediaTime())
  heldTime = time
  isRunning = true
  try subject.start()
  wait(0.01)
  var now = 0
  defer { heldTime = 0 }
  return frames.map { wanted in
    run(wanted - now)
    now = wanted
    // The picture is of a later turn of the loop than the values.
    tick()
    wait(0.02)
    return [wanted, seen()]
  }
}
