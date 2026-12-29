// Mac Catalyst, detached custom UIKit Background. The application provides
// the triangle in Background.draw. This harness directly sets the signed
// arrowOffset. No system placement or stock popover is under test.
// Do not call present(_:animated:), make a window or start UIApplication.
import UIKit

@main @MainActor
struct Arrows {
  static let out = URL(fileURLWithPath: CommandLine.arguments[1])
  static let dimensions = CommandLine.arguments.dropFirst(2).map { Int($0)! }
  static let size = CGSize(width: dimensions[0], height: dimensions[1])
  static let scale = CGFloat(dimensions[2])
  static let blue = UIColor(red: 0, green: 96.0 / 255, blue: 224.0 / 255, alpha: 1)
  static let body = CGRect(x: 40, y: 64, width: 132, height: 72)
  static let source = UIView(frame: CGRect(x: 86, y: 16, width: 40, height: 20))

  static func main() throws {
    precondition(ProcessInfo.processInfo.isMacCatalystApp)
    let page = UIView(frame: CGRect(origin: .zero, size: size))
    page.addSubview(source)
    try margins(page)
    let url = URL(fileURLWithPath: "adapters/render-gpui/fonts/DroidSansFallback.ttf")
    precondition(CTFontManagerRegisterFontsForURL(url as CFURL, .process, nil))
    let descriptors = CTFontManagerCreateFontDescriptorsFromURL(url as CFURL) as! [CTFontDescriptor]
    let face = CTFontDescriptorCopyAttribute(descriptors[0], kCTFontNameAttribute) as! String
    let fonts = [18, 23].map { UIFont(name: face, size: CGFloat($0))! }
    precondition(fonts.allSatisfy { $0.fontName == "DroidSansFallback" })
    let type: [String: Any] = ["family": fonts[0].familyName, "points": fonts.map(\.pointSize)]
    try JSONSerialization.data(withJSONObject: type, options: [.sortedKeys])
      .write(to: out.appendingPathComponent("font.json"))

    for (edge, direction) in [
      ("top", UIPopoverArrowDirection.up), ("bottom", .down), ("left", .left), ("right", .right),
    ] {
      for (variant, offset) in [("given", 14), ("other", -18), ("omitted", nil)] {
        try capture(edge + "-" + variant, 24, 12, offset, direction, .white)
      }
    }
    try capture("edge-omitted", 24, 12, nil, nil, .white)
    let gray = UIColor(white: 192.0 / 255, alpha: 1)
    for (variant, width, height) in [("given", 12, 6), ("other", 48, 24), ("omitted", nil, nil)] {
      try capture("base-" + variant, width, 12, nil, .up, gray)
      try capture("rise-" + variant, 24, height, nil, .up, gray)
    }
    // Cross ink and geometry independently at one fixed offset.
    try capture("white-steep", 30, 18, 14, .up, .white)
    try capture("blue-diagonal", 24, 12, 14, .up, blue)
    // Retain the original non-45-degree, blue-on-white controls.
    for (property, original, other) in [
      ("Width", 30, 20), ("Height", 18, 8), ("Offset", 14, -18),
    ] {
      for (name, value) in [("given", original), ("other", other), ("omitted", nil)] {
        let width = property == "Width" ? value : 30
        let height = property == "Height" ? value : 18
        let offset = property == "Offset" ? value : nil
        try autoreleasepool {
          try capture(property + "-" + name, width, height, offset, .up, blue)
        }
      }
    }
  }

  // The same source and one margin at a time, with the actual SDK default
  // for the omitted case. There is no placement to score without a container.
  static func margins(_ page: UIView) throws {
    var rows = [String]()
    for (side, path) in [
      ("Left", \UIEdgeInsets.left), ("Right", \.right),
      ("Top", \.top), ("Bottom", \.bottom),
    ] {
      for (name, value) in [("given", 40), ("other", 60), ("omitted", nil)] {
        let content = UIViewController()
        content.modalPresentationStyle = .popover
        content.preferredContentSize = CGSize(width: 120, height: 60)
        let p = content.popoverPresentationController!
        p.sourceView = source
        p.sourceRect = source.bounds
        p.permittedArrowDirections = .up
        p.popoverBackgroundViewClass = Background.self
        if let value {
          var margins = p.popoverLayoutMargins
          margins[keyPath: path] = CGFloat(value)
          p.popoverLayoutMargins = margins
          precondition(p.popoverLayoutMargins == margins)
        }
        page.layoutIfNeeded()
        precondition(
          p.sourceView === source && source.window == nil && content.viewIfLoaded?.window == nil)
        let actual = p.popoverLayoutMargins[keyPath: path]
        rows.append(
          "\(side)-\(name)\t\(actual)\t\(p.containerView != nil)\t\(p.arrowDirection != .unknown)")
      }
    }
    try (rows.joined(separator: "\n") + "\n").write(
      to: out.appendingPathComponent("margins.tsv"), atomically: true, encoding: .utf8)
  }

  static func capture(
    _ key: String, _ base: Int?, _ height: Int?, _ offset: Int?,
    _ direction: UIPopoverArrowDirection?, _ ink: UIColor
  ) throws {
    let defaults = (Background.base, Background.height)
    defer { (Background.base, Background.height) = defaults }
    Background.fill = ink
    if let base { Background.base = CGFloat(base) }
    if let height { Background.height = CGFloat(height) }
    let h = Background.arrowHeight()
    let view = Background(frame: body)
    if let direction { view.arrowDirection = direction }
    if let offset { view.arrowOffset = CGFloat(offset) }
    let edge = view.arrowDirection
    let insets = UIEdgeInsets(
      top: edge == .up ? -h : 0, left: edge == .left ? -h : 0,
      bottom: edge == .down ? -h : 0, right: edge == .right ? -h : 0)
    view.frame = body.inset(by: insets)
    view.contentScaleFactor = scale
    view.layoutIfNeeded()
    precondition(view.window == nil && view.arrowDirection == edge)
    let format = UIGraphicsImageRendererFormat()
    format.scale = scale
    format.opaque = true
    format.preferredRange = .standard
    let image = UIGraphicsImageRenderer(size: size, format: format).image { context in
      (ink == blue ? UIColor.white : UIColor.black).setFill()
      context.fill(CGRect(origin: .zero, size: size))
      context.cgContext.translateBy(x: view.frame.minX, y: view.frame.minY)
      view.draw(view.bounds)
    }
    let values: [String: Any] = [
      "base": Background.arrowBase(), "height": h, "offset": view.arrowOffset,
      "edge": edge.rawValue,
      "frame": [view.frame.minX, view.frame.minY, view.frame.width, view.frame.height],
    ]
    try JSONSerialization.data(withJSONObject: values, options: [.sortedKeys])
      .write(to: out.appendingPathComponent(key + ".json"))
    try image.pngData()!.write(to: out.appendingPathComponent(key + "-sdk.png"))
  }
}
