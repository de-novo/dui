// Animations that an application writes itself: `Animation.animate` gives the value of any
// animation at any time, so the host asks SwiftUI for the values and for what a view shows.
import SwiftUI

/// Swings around the end of its way, less and less.
private struct Swing: CustomAnimation {
  let duration = 0.8
  func animate<Value: VectorArithmetic>(value: Value, time: TimeInterval, context: inout AnimationContext<Value>) -> Value? {
    guard time <= duration else { return nil }
    let part = time / duration
    return value.scaled(by: 1 - cos(3.5 * .pi * part) * (1 - part) * (1 - part))
  }
}

/// Goes most of its way at one speed. SwiftUI puts the value at the end when it is over.
private struct Short: CustomAnimation {
  func animate<Value: VectorArithmetic>(value: Value, time: TimeInterval, context: inout AnimationContext<Value>) -> Value? {
    time <= 0.5 ? value.scaled(by: 1.6 * time) : nil
  }
}

/// Another animation, held at one time. One that repeats begins its next round when it sees that the
/// last one is over, so it is asked for each tenth of a millisecond until then.
private struct Held: CustomAnimation {
  let base: Animation
  let time: Double
  func animate<Value: VectorArithmetic>(value: Value, time _: TimeInterval, context: inout AnimationContext<Value>) -> Value? {
    var own = context.withState(AnimationState<Value>())
    for step in 0..<Int(time * 1e4) { _ = base.animate(value: value, time: Double(step) / 1e4, context: &own) }
    return base.animate(value: value, time: time, context: &own) ?? value
  }
}

/// Writes down which part of the way another animation has gone at each step of time.
private struct Sampled: CustomAnimation {
  final class Found: Hashable, @unchecked Sendable {
    var samples: [[Double]] = []
    static func == (one: Found, other: Found) -> Bool { one === other }
    func hash(into hasher: inout Hasher) { hasher.combine(ObjectIdentifier(self)) }
  }
  let base: Animation
  let found: Found
  func animate<Value: VectorArithmetic>(value: Value, time: TimeInterval, context: inout AnimationContext<Value>) -> Value? {
    var own = context.withState(AnimationState<Value>())
    guard found.samples.isEmpty, let whole = value as? Double else { return value }
    for step in 0... {
      let time = Double(step) / 120
      guard let shown = base.animate(value: value, time: time, context: &own) as? Double else { return value }
      found.samples.append([rounded(time, 1e6), rounded(shown / whole, 1e6)])
    }
    return value
  }
}

@Observable private final class Way { var end = 0.0 }
private final class Seen { var value = 0.0 }

private struct Shown: View, Animatable {
  var animatableData: Double
  let seen: Seen
  var body: some View {
    seen.value = animatableData
    return Color.red.opacity(animatableData / 100)
  }
}

private struct Moving: View {
  let way: Way
  let seen: Seen
  var body: some View { Shown(animatableData: way.end, seen: seen) }
}

private func animation(_ spec: Facts, _ custom: Animation) throws -> Animation {
  let given = spec["arguments"] as! Facts
  let of = { try animation(given["animation"] as! Facts, custom) }
  switch spec["type"] as! String {
  case "CustomAnimation": return custom
  case "repeatCount": return try of().repeatCount(given["count"] as! Int, autoreverses: given["autoreverses"] as! Bool)
  case "speed": return try of().speed(given["speed"] as! Double)
  case "delay": return try of().delay(given["delay"] as! Double)
  default: throw HostError("no such animation: \(spec["type"]!)")
  }
}

/// What a view shows of a way from 0 to 100 that `animation` takes.
private func shown(_ animation: Animation) -> Double {
  let (way, seen) = (Way(), Seen())
  let window = window(Moving(way: way, seen: seen), CGSize(width: 20, height: 20))
  layOut(window)
  withAnimation(animation) { way.end = 100 }
  wait(0.02)
  layOut(window)
  return seen.value
}

func customs(_ given: Facts) throws -> Facts {
  let custom = given["custom"] as! String == "swing" ? Animation(Swing()) : Animation(Short())
  let whole = try animation((given["facts"] as! [Facts])[0]["spec"] as! Facts, custom)
  let found = Sampled.Found()
  _ = shown(Animation(Sampled(base: custom, found: found)))
  let rows = (given["times"] as! [Double]).map { time -> [Any] in
    [time, ["matrix": [1, 0, 0, 1, rounded(shown(Animation(Held(base: whole, time: time / 1000)))), 0]]]
  }
  return ["name": given["name"]!, "samples": found.samples, "at": rows]
}
