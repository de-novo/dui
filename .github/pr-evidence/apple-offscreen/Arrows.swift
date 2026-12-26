// Use the application's actual background, independently of presentation.
// Do not call present(_:animated:), make a window or start UIApplication.
import UIKit

@main @MainActor
struct Arrows {
    static let out = URL(fileURLWithPath: CommandLine.arguments[1])
    static let dimensions = CommandLine.arguments.dropFirst(2).map { Int($0)! }
    static let size = CGSize(width: dimensions[0], height: dimensions[1])
    static let scale = CGFloat(dimensions[2])
    static let blue = UIColor(red: 0, green: 96.0/255, blue: 224.0/255, alpha: 1)
    static let body = CGRect(x: 40, y: 64, width: 132, height: 72)
    static let source = UIView(frame: CGRect(x: 86, y: 16, width: 40, height: 20))

    static func main() throws {
        precondition(ProcessInfo.processInfo.isMacCatalystApp)
        let page = UIView(frame: CGRect(origin: .zero, size: size))
        page.addSubview(source)
        try margins(page)
        for (property, original, other) in [
            ("Width", 30, 20), ("Height", 18, 8), ("Offset", 14, -18)
        ] {
            for (name, value) in [("given", original), ("other", other), ("omitted", nil)] {
                let width = property == "Width" ? value : 30
                let height = property == "Height" ? value : 18
                let offset = property == "Offset" ? value : nil
                try autoreleasepool {
                    try capture(property + "-" + name, width, height, offset)
                }
            }
        }
    }

    // The same source and one margin at a time, with the actual SDK default
    // for the omitted case. There is no placement to score without a container.
    static func margins(_ page: UIView) throws {
        var rows = [String]()
        for (side, path) in [("Left", \UIEdgeInsets.left), ("Right", \.right),
                             ("Top", \.top), ("Bottom", \.bottom)] {
            for (name, value) in [("given", 40), ("other", 60), ("omitted", nil)] {
                let content = UIViewController()
                content.modalPresentationStyle = .popover
                content.preferredContentSize = CGSize(width: 120, height: 60)
                let p = content.popoverPresentationController!
                p.sourceView = source
                p.sourceRect = source.bounds
                p.permittedArrowDirections = .up
                p.popoverBackgroundViewClass = PopoverBackground.self
                if let value {
                    var margins = p.popoverLayoutMargins
                    margins[keyPath: path] = CGFloat(value)
                    p.popoverLayoutMargins = margins
                    precondition(p.popoverLayoutMargins == margins)
                }
                page.layoutIfNeeded()
                precondition(p.sourceView === source && source.window == nil && content.viewIfLoaded?.window == nil)
                let actual = p.popoverLayoutMargins[keyPath: path]
                rows.append("\(side)-\(name)\t\(actual)\t\(p.containerView != nil)\t\(p.arrowDirection != .unknown)")
            }
        }
        try (rows.joined(separator: "\n") + "\n").write(to: out.appendingPathComponent("margins.tsv"), atomically: true, encoding: .utf8)
    }

    static func capture(_ key: String, _ base: Int?, _ height: Int?, _ offset: Int?) throws {
        let defaults = (PopoverBackground.base, PopoverBackground.height)
        defer { (PopoverBackground.base, PopoverBackground.height) = defaults }
        PopoverBackground.fill = blue
        if let base { PopoverBackground.base = CGFloat(base) }
        if let height { PopoverBackground.height = CGFloat(height) }
        let h = PopoverBackground.arrowHeight()
        let view = PopoverBackground(frame: body.union(CGRect(x: body.minX, y: body.minY - h, width: body.width, height: h)))
        view.arrowDirection = .up
        if let offset { view.arrowOffset = CGFloat(offset) }
        view.contentScaleFactor = scale
        view.layoutIfNeeded()
        precondition(view.window == nil && view.arrowDirection == .up)
        let format = UIGraphicsImageRendererFormat()
        format.scale = scale
        format.opaque = true
        format.preferredRange = .standard
        let image = UIGraphicsImageRenderer(size: size, format: format).image { context in
            UIColor.white.setFill()
            context.fill(CGRect(origin: .zero, size: size))
            context.cgContext.translateBy(x: view.frame.minX, y: view.frame.minY)
            view.draw(view.bounds)
        }
        let values: [String: Any] = [
            "base": PopoverBackground.arrowBase(), "height": h, "offset": view.arrowOffset,
            "body": [body.minX,body.minY,body.width,body.height]
        ]
        try JSONSerialization.data(withJSONObject: values, options: [.sortedKeys])
            .write(to: out.appendingPathComponent(key + ".json"))
        try image.pngData()!.write(to: out.appendingPathComponent(key + "-sdk.png"))
    }
}
