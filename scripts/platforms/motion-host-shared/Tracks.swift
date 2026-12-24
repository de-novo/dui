// Keyframe tracks of SwiftUI: `KeyframeTimeline` gives the value of a track at any time.
import SwiftUI

private let curves: [String: UnitCurve] = ["linear": .linear, "easeIn": .easeIn, "easeOut": .easeOut, "easeInOut": .easeInOut]

private func spring(_ call: Any?) -> Spring {
  guard let given = (call as? Facts)?["arguments"] as? [String: Double] else { return Spring() }
  if let stiffness = given["stiffness"] { return Spring(mass: given["mass"]!, stiffness: stiffness, damping: given["damping"]!) }
  return Spring(duration: given["duration"]!, bounce: given["bounce"]!)
}

/// Two values that one track moves together.
private struct Pair: Animatable {
  var first: Double
  var second: Double
  var animatableData: AnimatableValues<Double, Double> {
    get { AnimatableValues(first, second) }
    set { (first, second) = newValue.value }
  }
}

/// The same keyframe of each value of a track, and what `make` joins those values to.
private struct Step<Value> {
  let calls: [Facts]
  let make: ([Double]) -> Value

  func value(_ name: String) -> Value? {
    let given = calls.compactMap { ($0["arguments"] as! Facts)[name] as? Double }
    return given.count == calls.count ? make(given) : nil
  }
}

@KeyframeTrackContentBuilder<Value>
private func keyframe<Value: Animatable>(_ step: Step<Value>) -> some KeyframeTrackContent<Value> {
  let given = step.calls[0]["arguments"] as! Facts
  let to = step.value("to")!
  let duration = given["duration"] as? Double
  let (start, end) = (step.value("startVelocity"), step.value("endVelocity"))
  switch step.calls[0]["type"] as! String {
  case "CubicKeyframe": CubicKeyframe(to, duration: duration!, startVelocity: start, endVelocity: end)
  case "SpringKeyframe": SpringKeyframe(to, duration: duration, spring: spring(given["spring"]), startVelocity: start)
  case "MoveKeyframe": MoveKeyframe(to)
  default: LinearKeyframe(to, duration: duration!, timingCurve: curves[(given["timingCurve"] as? String)?.components(separatedBy: ".").last ?? "linear"]!)
  }
}

@KeyframeTrackContentBuilder<Value>
private func joined<Value: Animatable>(_ first: some KeyframeTrackContent<Value>, _ second: some KeyframeTrackContent<Value>) -> some KeyframeTrackContent<Value> {
  first
  second
}

/// The timeline of `content` and then the `rest`. The builder takes no loop, so each call adds one.
private func timeline<Value: Animatable>(_ start: Value, _ content: some KeyframeTrackContent<Value>, _ rest: ArraySlice<Step<Value>>) -> KeyframeTimeline<Value> {
  guard let next = rest.first else { return KeyframeTimeline(initialValue: start) { KeyframeTrack { content } } }
  return timeline(start, joined(content, keyframe(next)), rest.dropFirst())
}

/// Moments of the whole track, which lie between the keyframes and not on them.
private let moments = 23

/// The place at each moment of one track that moves the values of all `specs`.
private func places<Value: Animatable>(_ specs: [Facts], make: @escaping ([Double]) -> Value, place: (Value) -> [Double]) -> [[Any]] {
  let calls = specs.map { $0["keyframes"] as! [Facts] }
  let steps = calls[0].indices.map { index in Step(calls: calls.map { $0[index] }, make: make) }
  let timeline = timeline(make(specs.map { $0["initialValue"] as! Double }), keyframe(steps[0]), steps.dropFirst())
  return (0..<moments).map { index in
    let time = rounded((Double(index) + 0.37) * timeline.duration * 1000 / Double(moments))
    return [time, ["matrix": [1, 0, 0, 1] + place(timeline.value(time: time / 1000)).map { rounded($0, 1e5) }]]
  }
}

func tracks(_ given: Facts) throws -> Facts {
  let specs = (given["facts"] as! [Facts]).map { ($0["spec"] as! Facts)["arguments"] as! Facts }
  let rows =
    specs.count == 1
    ? places(specs, make: { $0[0] }, place: { [$0, 0] })
    : places(specs, make: { Pair(first: $0[0], second: $0[1]) }, place: { [$0.first, $0.second] })
  return ["name": given["name"]!, "at": rows]
}
