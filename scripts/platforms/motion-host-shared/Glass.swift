// Pieces of glass that come and go in one container, held at shares of their way. The layers tell
// where each piece is and how what lies on it fades and gets sharp.
import SwiftUI

/// An animation that goes `share` of the way and stays there.
private struct Held: CustomAnimation {
  let share: Double
  func animate<Value: VectorArithmetic>(value: Value, time: TimeInterval, context: inout AnimationContext<Value>) -> Value? {
    value.scaled(by: share)
  }
}

private struct Piece: Hashable {
  let frame: CGRect
  let radius: Double
  let id: String?
  init(_ given: Facts) {
    let side = { (name: String) in given[name] as! Double }
    frame = CGRect(x: side("x"), y: side("y"), width: side("width"), height: side("height"))
    radius = side("cornerRadius")
    id = given["id"] as? String
  }
}

@Observable private final class Pieces {
  var shown: [Piece]
  init(_ shown: [Piece]) { self.shown = shown }
}

private let space = CGSize(width: 600, height: 500)
private let mark = CGSize(width: 10, height: 10)

private struct Container: View {
  let pieces: Pieces
  let transition: GlassEffectTransition
  let spacing: CGFloat?
  @Namespace private var names

  var body: some View {
    GlassEffectContainer(spacing: spacing) {
      ZStack(alignment: .topLeading) {
        Color.clear
        ForEach(pieces.shown, id: \.self) { piece in
          Rectangle().fill(.red).frame(width: mark.width, height: mark.height)
            .padding(EdgeInsets(top: 2, leading: 3, bottom: 0, trailing: 0))
            .frame(width: piece.frame.width, height: piece.frame.height, alignment: .topLeading)
            .glassEffect(.regular, in: .rect(cornerRadius: piece.radius))
            .glassEffectID(piece.id, in: names)
            .glassEffectTransition(transition)
            .offset(x: piece.frame.minX, y: piece.frame.minY)
        }
      }
    }
    .frame(width: space.width, height: space.height)
  }
}

private func sides(_ layer: CALayer, in root: CALayer) -> [Double] {
  let frame = layer.convert(layer.bounds, to: root)
  return [frame.minX, frame.minY, frame.width, frame.height].map { rounded($0, 1e3) }
}

/// The shape of each piece is a layer with round corners, and what lies on it is a mark: a layer of
/// 10 points, 3 from the left and 2 from the top. AppKit has no such layer while the content is not seen.
private func layers(_ root: CALayer) -> Facts {
  var (shapes, contents): ([[Double]], [[Double]]) = ([], [])
  func look(_ layer: CALayer, _ opacity: Double, _ blur: Double) {
    let shown = opacity * Double(layer.opacity)
    let radius = (layer.filters?.first as? NSObject).flatMap { "\($0)" == "gaussianBlur" ? $0.value(forKey: "inputRadius") as? Double : nil }
    let blur = radius ?? blur
    if layer.cornerRadius > 0 { shapes.append(sides(layer, in: root) + [rounded(layer.cornerRadius, 1e3)]) }
    if layer.bounds.size == mark, shown > 0 { contents.append(sides(layer, in: root) + [rounded(shown), rounded(blur)]) }
    layer.sublayers?.forEach { look($0, shown, blur) }
  }
  look(root, 1, 0)
  return ["shapes": shapes, "contents": contents]
}

private let transitions: [String: GlassEffectTransition] = ["matchedGeometry": .matchedGeometry, "materialize": .materialize, "identity": .identity]

func glass(_ given: Facts) throws -> Facts {
  let boxes = { (name: String) in (given[name] as! [Facts]).map(Piece.init) }
  let rows = (given["shares"] as! [Double]).map { share -> [Any] in
    let pieces = Pieces(boxes("before"))
    let view = Container(pieces: pieces, transition: transitions[given["transition"] as! String]!, spacing: (given["spacing"] as? Double).map { CGFloat($0) })
    let window = window(view, space)
    layOut(window)
    wait(0.05)
    withAnimation(Animation(Held(share: share))) { pieces.shown = boxes("after") }
    for _ in 0..<3 {
      wait(0.04)
      layOut(window)
    }
    return [share, layers(window.layer)]
  }
  return ["name": given["name"]!, "at": rows]
}
