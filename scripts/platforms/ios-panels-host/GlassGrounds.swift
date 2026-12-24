// What glass makes of the color behind it: a page of even grounds, five grays and nine colors, each
// with a piece of regular glass over a piece of clear glass.
import UIKit

let glassGrounds: [(red: CGFloat, green: CGFloat, blue: CGFloat)] = [
  (0, 0, 0), (0.25, 0.25, 0.25), (0.5, 0.5, 0.5), (0.75, 0.75, 0.75), (1, 1, 1),
  (1, 0, 0), (0, 1, 0), (0, 0, 1), (0, 1, 1), (1, 0, 1), (1, 1, 0), (0.2, 0.4, 1), (0.5, 0.25, 0), (0.75, 1, 0.75),
]

private final class Grounds: UIViewController {
  /// Two columns of grounds under the status bar.
  private let room = CGSize(width: 201, height: 110)

  override func viewDidLoad() {
    super.viewDidLoad()
    view.backgroundColor = .systemBackground
    for (at, color) in glassGrounds.enumerated() {
      let ground = UIView(frame: CGRect(x: CGFloat(at % 2) * room.width, y: 62 + CGFloat(at / 2) * room.height, width: room.width, height: room.height))
      ground.backgroundColor = UIColor(red: color.red, green: color.green, blue: color.blue, alpha: 1)
      view.addSubview(ground)
      for (row, style) in [UIGlassEffect.Style.regular, .clear].enumerated() {
        let glass = UIVisualEffectView(effect: UIGlassEffect(style: style))
        glass.frame = CGRect(x: 40, y: 8 + CGFloat(row) * 50, width: 120, height: 44)
        glass.cornerConfiguration = .capsule()
        ground.addSubview(glass)
      }
    }
  }
}

@MainActor let glassCases: [PanelCase] = [
  PanelCase(id: "glass-grounds", source: "UIGlassEffect", isFull: true) { Grounds() },
]
