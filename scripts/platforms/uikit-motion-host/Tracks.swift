// Keyframe tracks of SwiftUI: `KeyframeTimeline` gives the value of a track at any time.
import SwiftUI

private let curves: [String: UnitCurve] = ["linear": .linear, "easeIn": .easeIn, "easeOut": .easeOut, "easeInOut": .easeInOut]

private func spring(_ call: Any?) -> Spring {
  guard let given = (call as? Facts)?["arguments"] as? [String: Double] else { return Spring() }
  if let stiffness = given["stiffness"] { return Spring(mass: given["mass"]!, stiffness: stiffness, damping: given["damping"]!) }
  return Spring(duration: given["duration"]!, bounce: given["bounce"]!)
}

@KeyframeTrackContentBuilder<Double>
private func keyframe(_ call: Facts) -> some KeyframeTrackContent<Double> {
  let given = call["arguments"] as! Facts
  let to = given["to"] as! Double
  let duration = given["duration"] as? Double
  let (start, end) = (given["startVelocity"] as? Double, given["endVelocity"] as? Double)
  switch call["type"] as! String {
  case "CubicKeyframe": CubicKeyframe(to, duration: duration!, startVelocity: start, endVelocity: end)
  case "SpringKeyframe": SpringKeyframe(to, duration: duration, spring: spring(given["spring"]), startVelocity: start)
  case "MoveKeyframe": MoveKeyframe(to)
  default: LinearKeyframe(to, duration: duration!, timingCurve: curves[(given["timingCurve"] as? String)?.components(separatedBy: ".").last ?? "linear"]!)
  }
}

@KeyframeTrackContentBuilder<Double>
private func joined(_ first: some KeyframeTrackContent<Double>, _ second: some KeyframeTrackContent<Double>) -> some KeyframeTrackContent<Double> {
  first
  second
}

/// The timeline of `content` and then the `rest`. The builder takes no loop, so each call adds one.
private func timeline(_ start: Double, _ content: some KeyframeTrackContent<Double>, _ rest: ArraySlice<Facts>) -> KeyframeTimeline<Double> {
  guard let next = rest.first else { return KeyframeTimeline(initialValue: start) { KeyframeTrack { content } } }
  return timeline(start, joined(content, keyframe(next)), rest.dropFirst())
}

/// Moments of the whole track, which lie between the keyframes and not on them.
private let moments = 23

func tracks(_ given: Facts) throws -> Facts {
  let spec = (given["facts"] as! [Facts])[0]["spec"] as! Facts
  let arguments = spec["arguments"] as! Facts
  let calls = arguments["keyframes"] as! [Facts]
  let timeline = timeline(arguments["initialValue"] as! Double, keyframe(calls[0]), calls.dropFirst())
  let rows = (0..<moments).map { index -> [Any] in
    let time = rounded((Double(index) + 0.37) * timeline.duration * 1000 / Double(moments))
    return [time, ["matrix": [1, 0, 0, 1, rounded(timeline.value(time: time / 1000), 1e5), 0]]]
  }
  return ["name": given["name"]!, "at": rows]
}
