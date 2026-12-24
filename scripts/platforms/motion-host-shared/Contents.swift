// Transitions of SwiftUI at a chosen point: an animation that stays at one share of its way
// shows that moment for as long as it is looked at.
import SwiftUI

/// An animation that goes `share` of the way and stays there.
private struct Held: CustomAnimation {
  let share: Double
  func animate<Value: VectorArithmetic>(value: Value, time: TimeInterval, context: inout AnimationContext<Value>) -> Value? {
    value.scaled(by: share)
  }
}

@Observable private final class Presence { var isThere = false }

private let box = CGSize(width: 200, height: 120)
private let space = CGSize(width: 400, height: 400)

private struct Changing: View {
  let presence: Presence
  let transition: BlurReplaceTransition
  var body: some View {
    ZStack {
      if presence.isThere { Color.red.frame(width: box.width, height: box.height).transition(transition) }
    }
    .frame(width: space.width, height: space.height)
  }
}

/// How opaque the pixels in the middle row and in the middle column are, from 0 to 1.
struct Cross {
  let row: [Double]
  let column: [Double]
  init(_ window: Window) {
    let picture = picture(window, 2)
    row = (0..<picture.width).map { Double(picture.alpha($0, picture.height / 2)) / 255 }
    column = (0..<picture.height).map { Double(picture.alpha(picture.width / 2, $0)) / 255 }
  }
}

/// Where the edge before the middle lies, from the middle in points, and how wide its rise is
/// as a standard deviation.
private func edge(_ line: [Double]) -> (place: Double, spread: Double) {
  let half = line.prefix(line.count / 2)
  let rises = zip(half.dropFirst(), half).map { $0 - $1 }
  let sum = rises.reduce(0, +)
  let mean = zip(rises, 1...).reduce(0) { $0 + $1.0 * Double($1.1) } / sum
  let square = zip(rises, 1...).reduce(0) { $0 + $1.0 * pow(Double($1.1) - mean, 2) } / sum
  return ((Double(line.count / 2) - mean) / 2, max(square, 0).squareRoot() / 2)
}

/// The radius of SwiftUI's own blur whose edge is as wide as `spread` at this scale.
private func blur(_ spread: Double, _ scale: Double) -> Double {
  let candidates = stride(from: 0, through: 10, by: 0.25).map { radius -> (Double, Double) in
    let still = Color.red.frame(width: box.width, height: box.height).blur(radius: radius).scaleEffect(scale).frame(width: space.width, height: space.height)
    return (radius, abs(edge(Cross(window(still, space)).row).spread - spread))
  }
  return candidates.min { $0.1 < $1.1 }!.0
}

private func moment(_ transition: BlurReplaceTransition, enters: Bool, share: Double) -> Facts {
  let presence = Presence()
  presence.isThere = !enters
  let window = window(Changing(presence: presence, transition: transition), space)
  _ = Cross(window)
  withAnimation(Animation(Held(share: share))) { presence.isThere = enters }
  for _ in 0..<4 {
    wait(0.03)
    layOut(window)
  }
  let cross = Cross(window)
  let (row, column) = (edge(cross.row), edge(cross.column))
  let (x, y) = (rounded(row.place), rounded(column.place))
  let radius = blurRadius(window) ?? blur(row.spread, row.place * 2 / box.width)
  return ["opacity": rounded(cross.row.max()!), "shade": 0, "corners": [[-x, -y], [x, -y], [x, y], [-x, y]], "blur": radius]
}

/// The case gives an animation of a second, so its times are the shares of the way.
func contents(_ given: Facts) throws -> Facts {
  let call = (given["facts"] as! [Facts])[0]["transition"] as! Facts
  let configuration = (call["arguments"] as! Facts)["configuration"] as! String
  let transition = BlurReplaceTransition(configuration: configuration.hasSuffix("upUp") ? .upUp : .downUp)
  let rows = (given["times"] as! [Double]).map { time -> [Any] in
    [time, moment(transition, enters: given["phase"] as! String == "enter", share: time / 1000)]
  }
  return ["name": given["name"]!, "at": rows]
}
