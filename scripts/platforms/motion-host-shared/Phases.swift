// Views of SwiftUI that go through phases (`phaseAnimator`), and springs that take over the speed
// of a finger (`Transaction.tracksVelocity`): the number that a view gets for each frame.
import SwiftUI

@Observable private final class Way { var value = 0.0 }
private final class Seen {
  var value = 0.0
  /// When SwiftUI asked for the animation of each phase.
  var asked: [Double] = []
}

/// A view that shows nothing of its number. One that gave it on to another animated view would
/// make SwiftUI wait for that one as well.
private struct Shown: View, Animatable {
  var animatableData: Double
  let seen: Seen
  var body: some View {
    seen.value = animatableData
    return Color.clear
  }
}

private struct Phased: View {
  let phases: [Double]
  let animations: [Animation?]
  /// Counts up for a view that goes through its phases once.
  let trigger: Way?
  let seen: Seen
  var body: some View {
    if let trigger {
      Color.clear.phaseAnimator(phases, trigger: trigger.value, content: content, animation: animation)
    } else {
      Color.clear.phaseAnimator(phases, content: content, animation: animation)
    }
  }
  private func content(_: some View, _ phase: Double) -> Shown { Shown(animatableData: phase, seen: seen) }
  private func animation(_ phase: Double) -> Animation? {
    seen.asked.append(CACurrentMediaTime())
    return animations[phases.firstIndex(of: phase)!]
  }
}

private struct Dragged: View {
  let way: Way
  let seen: Seen
  var body: some View { Shown(animatableData: way.value, seen: seen) }
}

private func animation(_ spec: Facts) throws -> Animation {
  let given = spec["arguments"] as? [String: Double] ?? [:]
  let plain: Animation =
    switch spec["type"] as! String {
    case "Animation.linear": .linear(duration: given["duration"]!)
    case "Animation.easeInOut": .easeInOut(duration: given["duration"]!)
    case "Animation.spring": .spring(duration: given["duration"]!, bounce: given["bounce"]!)
    case "Animation.interpolatingSpring": .interpolatingSpring(mass: given["mass"]!, stiffness: given["stiffness"]!, damping: given["damping"]!)
    case "Animation.default": .default
    default: throw HostError("no such animation: \(spec["type"]!)")
    }
  return plain
}

private let frame = 1.0 / 60

/// The number at each frame for `seconds`, where `change` is called with the frame before it shows.
private func numbers(_ window: Window, _ seen: Seen, for seconds: Double, _ change: (Int) -> Void) throws -> [[Double]] {
  let start = CACurrentMediaTime()
  try hold(start)
  showFrame(window)
  seen.asked = seen.asked.map { _ in start }
  let found = try (0...Int(seconds / frame)).map { count -> [Double] in
    try hold(start + Double(count) * frame)
    change(count)
    // What SwiftUI does at the end of an animation comes after the frame.
    for _ in 0..<2 { showFrame(window) }
    return [rounded(Double(count) * frame * 1000, 1e3), rounded(seen.value)]
  }
  try hold(-1)
  seen.asked = seen.asked.map { rounded(($0 - start) * 1000, 1e3) }
  return found
}

/// A view that goes through its phases for `seconds`.
func phases(_ given: Facts) throws -> Facts {
  let fact = (given["facts"] as! [Facts])[0]
  let (seen, trigger) = (Seen(), fact["once"] == nil ? nil : Way())
  let animations = try (fact["animations"] as! [Any]).map { try ($0 as? Facts).map(animation) }
  let window = window(Phased(phases: fact["phases"] as! [Double], animations: animations, trigger: trigger, seen: seen), CGSize(width: 20, height: 20))
  let found = try numbers(window, seen, for: given["seconds"] as! Double) { count in if count == 1 { trigger?.value += 1 } }
  return ["name": given["name"]!, "begins": seen.asked, "at": found]
}

/// A number follows a finger for 0.4 seconds, then a spring takes it to its end.
func followed(_ given: Facts) throws -> Facts {
  let fact = (given["facts"] as! [Facts])[0]
  let (way, seen, spring) = (Way(), Seen(), try animation(fact["spec"] as! Facts))
  let window = window(Dragged(way: way, seen: seen), CGSize(width: 20, height: 20))
  let (follows, speed) = (24, given["speed"] as! Double)
  let found = try numbers(window, seen, for: 0.4 + (given["seconds"] as! Double)) { count in
    guard count < follows else {
      if count == follows { withAnimation(spring) { way.value = given["end"] as! Double } }
      return
    }
    var transaction = SwiftUI.Transaction()
    transaction.tracksVelocity = given["tracks"] as! Bool
    withTransaction(transaction) { way.value = Double(count) * frame * speed }
  }
  return ["name": given["name"]!, "at": Array(found.dropFirst(follows - 1))]
}
