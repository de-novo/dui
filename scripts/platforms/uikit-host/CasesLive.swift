// What UIKit shows while somebody works with an application and still lays out without one: the text
// cursor, the indicators of a scroll view and the ring of a page that loads anew. Mac Catalyst has a
// cursor of its own, no indicators and no such ring, so only the runtime of an iPhone draws them.
import UIKit

private let cursorSpecs: [Spec] = [("tinted", UIColor(red: 1, green: 0.6, blue: 0, alpha: 1), "#ff9900"), (nil, nil, nil)].map { name, tint, accent in
  Spec(kind: "text-cursor", variant: nil, example: name, source: "UIStandardTextCursorView", ownProbes: { ["ink": .extent(CGPoint(x: $0.bounds.midX, y: $0.bounds.midY)), "top": .extent(CGPoint(x: $0.bounds.midX, y: 0.2))] }, accent: accent,
       make: {
         let cursor = UIStandardTextCursorView()
         cursor.isBlinking = false
         if let tint { cursor.tintColor = tint }
         cursor.frame.size = caret().size
         return cursor
       })
}

/// Where a text view in the font of the body puts its cursor.
private func caret() -> CGRect {
  let view = UITextView()
  view.font = .systemFont(ofSize: 17)
  return view.caretRect(for: view.beginningOfDocument)
}

/// A scroll view shows its indicators for a moment when it is asked to.
final class FlashingScrollView: UIScrollView {
  override func didMoveToWindow() {
    super.didMoveToWindow()
    flashScrollIndicators()
  }
}

/// The indicators of a scroll view: the frame of each and the corner of its bar.
func indicatorFacts(_ view: UIScrollView) -> [Facts] {
  view.subviews.compactMap { one in one.subviews.first.map { ["frame": rect(one.frame), "cornerRadius": number($0.layer.cornerRadius)] } }
}

private func scrolling(_ name: String, _ style: UIScrollView.IndicatorStyle, on ground: String, _ color: UIColor, example: String? = nil, pages: Double = 3) -> Spec {
  Spec(kind: "scrollbar", variant: name == "default" ? nil : name, example: example ?? "on-\(ground)", source: "UIScrollView.IndicatorStyle.\(name)",
       ownProbes: { ["bar": .color(CGPoint(x: $0.bounds.width - 4.5, y: 30))] }, numbers: ["extent": 1 / pages], background: ground == "black" ? "#000000" : "#ffffff", moves: 0.3,
       make: {
         let view = FlashingScrollView(frame: CGRect(x: 0, y: 0, width: 100, height: 200))
         (view.contentSize, view.indicatorStyle, view.backgroundColor) = (CGSize(width: 100, height: 200 * pages), style, color)
         return view
       })
}

private let scrollSpecs: [Spec] = [("default", UIScrollView.IndicatorStyle.default), ("black", .black), ("white", .white)].flatMap { name, style in
  [scrolling(name, style, on: "black", .black), scrolling(name, style, on: "white", .white)]
} + [scrolling("default", .default, on: "white", .white, example: "long", pages: 30)]

/// The room at the top of a page that loads anew.
final class LoadingRoom: UIView {
  let control = UIRefreshControl()
  private let page = UIScrollView()

  init(title: String?) {
    super.init(frame: CGRect(x: 0, y: 0, width: 300, height: 100))
    control.attributedTitle = title.map { NSAttributedString(string: $0) }
    page.frame = bounds
    page.contentSize = CGSize(width: 300, height: 600)
    page.refreshControl = control
    addSubview(page)
    clipsToBounds = true
  }
  required init?(coder: NSCoder) { nil }

  override func didMoveToWindow() {
    super.didMoveToWindow()
    guard window != nil else { return }
    page.layoutIfNeeded()
    control.beginRefreshing()
    frame.size.height = control.frame.height
    page.contentOffset.y = -control.frame.height
  }
}

/// The ring: the middle of it in the control, one bar in a square around that middle, how many there are,
/// how far each is turned from the one before, and how much more of its color it has.
func loadingFacts(_ room: LoadingRoom) -> Facts {
  guard let ring = firstLayer(CAReplicatorLayer.self, in: room.control.layer), let bar = ring.sublayers?.first, let color = ring.instanceColor else { return [:] }
  let middle = room.control.layer.convert(CGPoint(x: ring.bounds.midX, y: ring.bounds.midY), from: ring)
  return [
    "middle": ["x": number(middle.x), "y": number(middle.y)], "square": number(ring.bounds.width), "bar": rect(bar.frame), "cornerRadius": number(bar.cornerRadius),
    "count": ring.instanceCount, "turn": number(atan2(ring.instanceTransform.m12, ring.instanceTransform.m11) * 180 / .pi),
    "first": number(color.alpha), "step": number(CGFloat(ring.instanceAlphaOffset)),
    "color": ["light": barColor(room.control.tintColor, in: .light), "dark": barColor(room.control.tintColor, in: .dark)],
  ]
}

/// The color of the ring, which UIKit chooses once, as the ring begins: that of a bar, black or white, times
/// the tint. So a tint shows in the dark only.
private func barColor(_ tint: UIColor?, in style: UIUserInterfaceStyle) -> String {
  let window = UIWindow(frame: CGRect(x: 0, y: 0, width: 300, height: 100))
  window.overrideUserInterfaceStyle = style
  let room = LoadingRoom(title: nil)
  if let tint { room.control.tintColor = tint }
  window.isHidden = false
  window.addSubview(room)
  RunLoop.main.run(until: .now + 0.3)
  guard let ring = firstLayer(CAReplicatorLayer.self, in: room.control.layer), let tone = ring.instanceColor, let bar = ring.sublayers?.first?.backgroundColor else { return "" }
  let (tints, bars) = (channels(tone), channels(bar))
  return hex(zip(tints, bars).map { Int(($0 * $1 * 255).rounded()) } + [255])
}

/// Red, green and blue in sRGB.
private func channels(_ color: CGColor) -> [CGFloat] {
  let known = CGColorSpace(name: CGColorSpace.sRGB).flatMap { color.converted(to: $0, intent: .relativeColorimetric, options: nil) }
  return Array((known?.components ?? []).prefix(3))
}

private func firstLayer<T: CALayer>(_ type: T.Type, in layer: CALayer) -> T? {
  (layer as? T) ?? (layer.sublayers ?? []).lazy.compactMap { firstLayer(type, in: $0) }.first
}

private func loading(_ example: String?, title: String? = nil, tint: UIColor? = nil, accent: String? = nil) -> Spec {
  Spec(kind: "refresh-indicator", variant: nil, example: example, source: "UIRefreshControl", states: [["indeterminate"]], ownProbes: { _ in title == nil ? [:] : ["words.content": .text(CGRect(x: 100, y: 58, width: 100, height: 18), "Title")] },
       slots: title.map { ["content": [$0]] } ?? [:], accent: accent, moves: 2,
       make: {
         let room = LoadingRoom(title: title)
         if let tint { room.control.tintColor = tint }
         return room
       })
}

let liveSpecs = !standsAlone ? [] : cursorSpecs + scrollSpecs + [loading(nil), loading("titled", title: "Title"), loading("tinted", tint: .red, accent: "#ff0000")]
