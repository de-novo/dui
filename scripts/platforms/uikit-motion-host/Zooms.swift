// Screens that grow out of an element and go back into it. UIKit and SwiftUI move these themselves,
// frame by frame, so the clock runs and every frame is written down with its time.
import SwiftUI
import UIKit

private let screen = CGSize(width: 400, height: 800)
private let red = UIColor(red: 1, green: 0, blue: 0, alpha: 1)
private let green = UIColor(red: 0, green: 1, blue: 0, alpha: 1)
private let blue = UIColor(red: 0, green: 0, blue: 1, alpha: 1)
/// One in so many frames is written down.
private let kept = 3

private func rect(_ given: Facts) -> CGRect {
  CGRect(x: given["x"] as! Double, y: given["y"] as! Double, width: given["width"] as! Double, height: given["height"] as! Double)
}

private func color(_ hex: String) -> UIColor {
  let value = UInt64(hex.dropFirst().padding(toLength: 8, withPad: "f", startingAt: 0), radix: 16)!
  let part = { (shift: UInt64) in CGFloat((value >> shift) & 255) / 255 }
  return UIColor(red: part(24), green: part(16), blue: part(8), alpha: part(0))
}

private let styles: [String: UIBlurEffect.Style] = ["extraLight": .extraLight, "light": .light, "dark": .dark, "regular": .regular, "prominent": .prominent]

/// What an effect does to what is behind it and how much of its own color it lays over that:
/// `[blur, saturation, share of the color]`. Only its filters and its last layer say so.
private func effect(_ shade: CALayer) -> [Double]? {
  let own = (shade.sublayers ?? []).map { $0.presentation() ?? $0 }
  let filters = own.flatMap { ($0.filters ?? []) as! [NSObject] }
  let given = { (type: String, name: String) in filters.first { $0.value(forKey: "type") as? String == type }?.value(forKey: name) as? Double }
  guard let blur = given("gaussianBlur", "inputRadius"), let saturation = given("colorSaturate", "inputAmount"), let tint = own.last else { return nil }
  return [blur, saturation, Double(tint.opacity)].map { rounded($0) }
}

/// The layers of the views with this class name, in the order in which they are drawn.
private func named(_ name: String, _ layer: CALayer) -> [CALayer] {
  let own = layer.delegate.map { String(describing: type(of: $0)) } == name ? [layer] : []
  return own + (layer.sublayers ?? []).flatMap { named(name, $0) }
}

private final class Frames: NSObject {
  private let window: UIWindow
  private var link: CADisplayLink!
  private(set) var rows: [[Any]] = []
  init(_ window: UIWindow) {
    self.window = window
    super.init()
    link = CADisplayLink(target: self, selector: #selector(look))
    link.add(to: .main, forMode: .common)
  }

  func stop() { link.invalidate() }

  @objc private func look() {
    let boxes = named("_UIMagicMorphView", window.layer)
    let contents = named("_UIMagicMorphTransformView", window.layer)
    guard boxes.count == 2, contents.count == 2, let shade = named("UIVisualEffectView", window.layer).first else { return }
    let (outer, clip) = (boxes[0].presentation() ?? boxes[0], boxes[1].sublayers![0])
    let scale = outer.frame.width / outer.bounds.width
    let ground = clip.presentation() ?? clip
    // The width and the height of the ellipse at each corner.
    var radii = [Double](repeating: 0, count: 8)
    (ground.value(forKey: "cornerRadii") as! NSValue).getValue(&radii, size: 64)
    // The place, the width and the opacity of a content; its only child shows the view itself.
    let content = { (layer: CALayer) -> [Double] in
      let now = layer.presentation() ?? layer
      let size = now.frame.width / now.bounds.width
      return [outer.frame.minX + now.frame.minX * scale, outer.frame.minY + now.frame.minY * scale, layer.sublayers![0].frame.width * size * scale].map { rounded(Double($0), 1e3) } + [rounded(Double(now.opacity))]
    }
    let parts = { (color: CGColor?) in (color?.components ?? []).map { rounded(Double($0)) } }
    let box = [outer.frame.minX, outer.frame.minY, outer.frame.width, outer.frame.height, radii[0] * scale].map { rounded(Double($0), 1e3) }
    let behind = effect(shade).map { ["effect": $0] } ?? [:]
    rows.append([link.timestamp, ["box": box, "under": content(contents[0]), "over": content(contents[1]), "shade": parts((shade.presentation() ?? shade).backgroundColor), "ground": parts(ground.backgroundColor)].merging(behind) { $1 }])
  }
}

private func uikit(_ fact: Facts, enters: Bool) -> (UIWindow, () -> Void) {
  let (below, above) = (UIViewController(), UIViewController())
  let window = stage(screen, below)
  let source = fact["source"] as! Facts
  let element = UIView(frame: rect(source))
  element.backgroundColor = green
  element.layer.cornerRadius = source["cornerRadius"] as? Double ?? 0
  below.view.backgroundColor = red
  below.view.addSubview(element)
  above.view.backgroundColor = blue
  if let radius = fact["cornerRadius"] as? Double {
    above.view.layer.cornerRadius = radius
    above.view.clipsToBounds = true
  }
  let given = (fact["transition"] as? Facts)?["arguments"] as? Facts ?? [:]
  let options = UIViewController.Transition.ZoomOptions()
  if let shade = given["dimmingColor"] as? String { options.dimmingColor = color(shade) }
  if let effect = (given["dimmingVisualEffect"] as? Facts)?["arguments"] as? Facts {
    options.dimmingVisualEffect = UIBlurEffect(style: styles[(effect["style"] as! String).components(separatedBy: ".").last!]!)
  }
  if let area = given["alignmentRectProvider"] as? Facts { options.alignmentRectProvider = { _ in rect(area) } }
  above.modalPresentationStyle = .fullScreen
  above.preferredTransition = .zoom(options: options) { _ in element }
  if !enters { below.present(above, animated: false) }
  return (window, { enters ? below.present(above, animated: true) : below.dismiss(animated: true) })
}

private final class Shown: ObservableObject { @Published var above = false }

private struct Screen: View {
  @ObservedObject var shown: Shown
  let source: Facts
  @Namespace private var names
  var body: some View {
    let place = rect(source)
    ZStack(alignment: .topLeading) {
      Color(red)
      Color(green).frame(width: place.width, height: place.height)
        .matchedTransitionSource(id: "element", in: names) {
          $0.background(Color(green)).clipShape(RoundedRectangle(cornerRadius: source["cornerRadius"] as? Double ?? 0))
        }
        .offset(x: place.minX, y: place.minY)
    }
    .ignoresSafeArea()
    .fullScreenCover(isPresented: $shown.above) {
      Color(blue).ignoresSafeArea().presentationBackground(Color(blue)).navigationTransition(.zoom(sourceID: "element", in: names))
    }
  }
}

private func swiftui(_ fact: Facts, enters: Bool) -> (UIWindow, () -> Void) {
  let shown = Shown()
  let window = stage(screen, UIHostingController(rootView: Screen(shown: shown, source: fact["source"] as! Facts)))
  wait(0.3)
  if !enters {
    shown.above = true
    wait(1)
  }
  return (window, { shown.above = enters })
}

func zooms(_ given: Facts) throws -> Facts {
  let fact = (given["facts"] as! [Facts])[0]
  let call = fact["transition"] as! Facts
  let isSwiftUI = (call["type"] as! String).hasPrefix("NavigationTransition")
  let (window, start) = (isSwiftUI ? swiftui : uikit)(fact, given["phase"] as! String == "enter")
  wait(0.3)
  let frames = Frames(window)
  start()
  wait(1.2)
  frames.stop()
  let box = { (row: [Any]) in (row[1] as! Facts)["box"] as! [Double] }
  let moving = frames.rows.drop { box($0) == box(frames.rows[0]) }
  guard let first = moving.first?[0] as? Double else { throw HostError("UIKit moved nothing for \(given["name"]!)") }
  let rows = moving.map { [rounded(($0[0] as! Double - first) * 1000, 100), $0[1]] }
  return ["name": given["name"]!, "at": rows.enumerated().filter { $0.offset % kept == 0 && $0.offset < 24 }.map(\.element)]
}
