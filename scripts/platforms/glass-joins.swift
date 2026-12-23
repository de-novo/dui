// The outlines of glass pieces that stand close together, as UIKit and SwiftUI draw them under
// Mac Catalyst, and AppKit's by the same renderer (docs/en/source-model.md, materialUnionDistance).
// White glass on white differs by 6 of 255 in its body, which is enough to read how much of a
// pixel it covers.
import SwiftUI
import UIKit

let window = CGSize(width: 320, height: 200)

struct Piece { let frame: CGRect; let radius: CGFloat }
struct Case { let name: String; let spacing: CGFloat?; let pieces: [Piece]; var union = false; var isSwiftUI = false }

func circle(_ x: CGFloat, _ y: CGFloat, _ width: CGFloat) -> Piece { Piece(frame: CGRect(x: x, y: y, width: width, height: width), radius: width / 2) }
func box(_ x: CGFloat, _ y: CGFloat, _ width: CGFloat, _ height: CGFloat, _ radius: CGFloat) -> Piece {
  Piece(frame: CGRect(x: x, y: y, width: width, height: height), radius: radius)
}
let pair = { (gap: CGFloat) in [circle(60, 60, 60), circle(120 + gap, 60, 60)] }

let cases: [Case] =
  [0, 10, 20, 30].map { Case(name: "circles 40 apart by \(Int($0))", spacing: 40, pieces: pair($0)) }
  + [0, 5].map { Case(name: "circles 0 apart by \(Int($0))", spacing: 0, pieces: pair($0)) }
  + [Case(name: "circles of two sizes", spacing: 40, pieces: [circle(60, 60, 60), circle(125, 75, 30)]),
     Case(name: "a corner", spacing: 40, pieces: [box(20, 120, 280, 60, 4), box(150, 20, 100, 160, 4)]),
     Case(name: "boxes", spacing: 40, pieces: [box(40, 100, 160, 60, 2), box(120, 30, 160, 60, 2)])]
  + [0, 3, 5].map { Case(name: "SwiftUI without a spacing, apart by \(Int($0))", spacing: nil, pieces: pair($0), isSwiftUI: true) }
  + [Case(name: "SwiftUI 40 apart by 10", spacing: 40, pieces: pair(10), isSwiftUI: true),
     Case(name: "SwiftUI union", spacing: 0, pieces: [box(60, 60, 60, 60, 10), box(140, 45, 60, 90, 10), box(220, 90, 40, 30, 10)], union: true, isSwiftUI: true)]

private struct Page: View {
  let one: Case
  @Namespace private var space
  var body: some View {
    GlassEffectContainer(spacing: one.spacing) {
      ZStack(alignment: .topLeading) {
        ForEach(one.pieces.indices, id: \.self) { at in
          let piece = one.pieces[at]
          let glass = Color.clear.frame(width: piece.frame.width, height: piece.frame.height)
            .glassEffect(.regular, in: RoundedRectangle(cornerRadius: piece.radius, style: .circular))
          Group { if one.union { glass.glassEffectUnion(id: 0, namespace: space) } else { glass } }
            .offset(x: piece.frame.minX, y: piece.frame.minY)
        }
      }
      .frame(width: window.width, height: window.height, alignment: .topLeading)
    }
  }
}

@MainActor func controller(_ one: Case) -> UIViewController {
  if one.isSwiftUI {
    let controller = UIHostingController(rootView: Page(one: one))
    controller.safeAreaRegions = []
    return controller
  }
  let (controller, effect) = (UIViewController(), UIGlassContainerEffect())
  effect.spacing = one.spacing ?? 0
  let container = UIVisualEffectView(effect: effect)
  container.frame.size = window
  for piece in one.pieces {
    let view = UIVisualEffectView(effect: UIGlassEffect(style: .regular))
    view.frame = piece.frame
    view.cornerConfiguration = .corners(radius: .fixed(piece.radius))
    container.contentView.addSubview(view)
  }
  controller.view.addSubview(container)
  return controller
}

/// How far from the top the glass begins in every fourth column of pixels, at 2 pixels a point.
@MainActor func outline(_ one: Case) -> [[Double]] {
  let host = UIWindow(frame: CGRect(origin: .zero, size: window))
  host.overrideUserInterfaceStyle = .light
  host.rootViewController = controller(one)
  host.rootViewController?.view.backgroundColor = .white
  host.isHidden = false
  host.layoutIfNeeded()
  RunLoop.main.run(until: .now + 0.15)
  let format = UIGraphicsImageRendererFormat()
  (format.scale, format.preferredRange) = (2, .standard)
  let picture = UIGraphicsImageRenderer(size: window, format: format).image { _ in host.drawHierarchy(in: host.bounds, afterScreenUpdates: true) }
  host.isHidden = true
  let (width, height) = (Int(window.width) * 2, Int(window.height) * 2)
  var bytes = [UInt8](repeating: 0, count: width * height * 4)
  let space = CGColorSpace(name: CGColorSpace.sRGB)!
  let context = CGContext(data: &bytes, width: width, height: height, bitsPerComponent: 8, bytesPerRow: width * 4, space: space, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
  context.draw(picture.cgImage!, in: CGRect(x: 0, y: 0, width: width, height: height))
  let value = { (x: Int, y: Int) in Double(bytes[(y * width + x) * 4]) }
  let (ground, body) = (value(2, 2), value(Int(one.pieces[0].frame.midX) * 2, Int(one.pieces[0].frame.midY) * 2))
  return stride(from: 2, to: width, by: 4).compactMap { x in
    // A steep edge covers part of several pixels of a column, one below the other.
    guard let first = (0..<height).first(where: { value(x, $0) < ground }),
      let full = (first..<height).first(where: { value(x, $0) <= body })
    else { return nil }
    let covered = (first..<full).reduce(0) { $0 + (ground - value(x, $1)) / (ground - body) }
    return [(Double(x) + 0.5) / 2, ((Double(full) - covered) / 2 * 100).rounded() / 100]
  }
}

final class Delegate: UIResponder, UIApplicationDelegate {
  func application(_ application: UIApplication, didFinishLaunchingWithOptions options: [UIApplication.LaunchOptionsKey: Any]? = nil) -> Bool {
    let found = cases.map { one -> [String: Any] in
      var facts: [String: Any] = ["name": one.name, "pieces": one.pieces.map { [$0.frame.minX, $0.frame.minY, $0.frame.width, $0.frame.height, $0.radius].map(Double.init) }, "outline": outline(one)]
      if let spacing = one.spacing { facts["spacing"] = Double(spacing) }
      if one.union { facts["union"] = true }
      return facts
    }
    FileHandle.standardOutput.write(try! JSONSerialization.data(withJSONObject: found, options: [.sortedKeys]))
    exit(0)
  }
}

UIApplicationMain(CommandLine.argc, CommandLine.unsafeArgv, nil, NSStringFromClass(Delegate.self))
