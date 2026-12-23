// Transitions between two contents of a view, with a clock that stands still. One content is
// empty and the other a red box, so every picture shows one of the two alone: where its corners
// are, how opaque it is and how dark a shade lies over it.
import UIKit

private let box = CGRect(x: 150, y: 180, width: 100, height: 40)
private let detail: CGFloat = 8

/// The pixels of the window as `red` and `alpha` between 0 and 1.
private struct Drawing {
  let width: Int
  private let bytes: [UInt8]
  init(_ window: UIWindow) {
    let format = UIGraphicsImageRendererFormat()
    format.scale = detail
    format.preferredRange = .standard
    format.opaque = false
    let image = UIGraphicsImageRenderer(bounds: window.bounds, format: format).image { _ in
      window.drawHierarchy(in: window.bounds, afterScreenUpdates: true)
    }.cgImage!
    width = image.width
    var bytes = [UInt8](repeating: 0, count: image.width * image.height * 4)
    let context = CGContext(
      data: &bytes, width: image.width, height: image.height, bitsPerComponent: 8, bytesPerRow: image.width * 4,
      space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    context.draw(image, in: CGRect(x: 0, y: 0, width: image.width, height: image.height))
    self.bytes = bytes
  }
  func alpha(_ x: Int, _ y: Int) -> Int { Int(bytes[(y * width + x) * 4 + 3]) }
  func red(_ x: Int, _ y: Int) -> Int { Int(bytes[(y * width + x) * 4]) }
}

/// What a picture shows of the box, or nothing where it is not seen.
func seen(_ window: UIWindow, upright: Bool) -> Facts? {
  let drawing = Drawing(window)
  let all = 0..<drawing.width
  // Along the way of the movement first, then across at both ends of it.
  let alpha = { (along: Int, across: Int) in upright ? drawing.alpha(along, across) : drawing.alpha(across, along) }
  let middle = drawing.width / 2
  guard let most = all.map({ alpha($0, middle) }).max(), most > 2 else { return nil }
  let covered = { (value: Int) in value * 2 > most }
  let along = all.filter { covered(alpha($0, middle)) }
  let ends = [along.first!, along.last!]
  let edges = ends.map { end -> [Int] in
    let across = all.filter { covered(alpha(end, $0)) }
    return [across.first ?? middle, (across.last ?? middle) + 1]
  }
  let center = Double(middle) / Double(detail)
  let points = { (pixel: Int) in rounded(Double(pixel) / Double(detail) - center) }
  let (start, end) = (points(ends[0]), points(ends[1] + 1))
  let corner = { (index: Int, side: Int) in points(edges[index][side]) }
  let corners =
    upright
    ? [[start, corner(0, 0)], [end, corner(1, 0)], [end, corner(1, 1)], [start, corner(0, 1)]]
    : [[corner(0, 0), start], [corner(0, 1), start], [corner(1, 1), end], [corner(1, 0), end]]
  let inside = (ends[0] + ends[1]) / 2
  let red = upright ? drawing.red(inside, middle) : drawing.red(middle, inside)
  return ["corners": corners, "opacity": rounded(Double(most) / 255), "shade": rounded(1 - Double(red) / Double(most))]
}

private let options: [String: UIView.AnimationOptions] = [
  "transitionFlipFromLeft": .transitionFlipFromLeft, "transitionFlipFromRight": .transitionFlipFromRight,
  "transitionFlipFromTop": .transitionFlipFromTop, "transitionFlipFromBottom": .transitionFlipFromBottom, "curveLinear": .curveLinear,
]

private func run(_ fact: Facts, on view: UIView, _ change: @escaping () -> Void) throws {
  let call = fact["transition"] as! Facts
  let given = call["arguments"] as! Facts
  let name = call["type"] as! String
  if name == "UIView.transition" {
    let chosen = try (given["options"] as! [String]).map { option -> UIView.AnimationOptions in
      guard let found = options[option] else { throw HostError("no such option: \(option)") }
      return found
    }
    return UIView.transition(with: view, duration: given["duration"] as! Double, options: UIView.AnimationOptions(chosen), animations: change)
  }
  let transition = CATransition()
  transition.type = CATransitionType(rawValue: String(name.dropFirst("CATransition.".count)))
  transition.subtype = (given["subtype"] as? String).map(CATransitionSubtype.init(rawValue:))
  transition.duration = (fact["spec"] as! Facts)["arguments"].map { ($0 as! Facts)["duration"] as! Double }!
  transition.startProgress = (given["startProgress"] as? NSNumber)?.floatValue ?? 0
  transition.endProgress = (given["endProgress"] as? NSNumber)?.floatValue ?? 1
  change()
  view.layer.add(transition, forKey: "transition")
}

func transitions(_ given: Facts) throws -> Facts {
  let window = stage(CGSize(width: 400, height: 400))
  window.backgroundColor = .clear
  let view = UIView(frame: box)
  let content = UIView(frame: view.bounds)
  content.backgroundColor = UIColor(red: 1, green: 0, blue: 0, alpha: 1)
  let leaves = given["phase"] as! String == "exit"
  if leaves { view.addSubview(content) }
  window.addSubview(view)
  wait(0.05)
  view.layer.speed = 0
  let fact = (given["facts"] as! [Facts])[0]
  try run(fact, on: view) { leaves ? content.removeFromSuperview() : view.addSubview(content) }
  CATransaction.flush()
  let upright = given["axis"] as? String != "y"
  let rows = (given["times"] as! [Double]).map { time -> [Any] in
    view.layer.timeOffset = time / 1000
    CATransaction.flush()
    return [time, seen(window, upright: upright) ?? ["opacity": 0]]
  }
  return ["name": given["name"]!, "at": rows]
}
