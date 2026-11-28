import SwiftUI
import UIKit

// SwiftUI ImageRenderer is the reference. UIKit replays plan.operation
// "layered-views": parent frame at plan.fields.offsets.parent, child subview
// frame at plan.fields.offsets.child when alignment is topLeading.
// Width, height and color are not in the lowered plan. Both sides paint the
// frozen authored fixture. clipsToBounds stays at the UIKit default.
@main struct Probe {
    @MainActor static func main() throws {
        let directory = URL(fileURLWithPath: CommandLine.arguments[1], isDirectory: true)
        let data = try Data(contentsOf: directory.appendingPathComponent("plan.json"))
        let document = try JSONSerialization.jsonObject(with: data) as! [String: Any]
        let viewports = document["viewports"] as! [[String: Any]]
        let cases = document["cases"] as! [[String: Any]]
        var records: [[String: Any]] = []
        for item in cases {
            let plan = item["plan"] as! [String: Any]
            let operation = plan["operation"] as! String
            if operation != "layered-views" { throw CocoaError(.coderInvalidValue) }
            let fields = plan["fields"] as! [String: Any]
            let alignment = fields["alignment"] as! String
            if alignment != "topLeading" { throw CocoaError(.coderInvalidValue) }
            let offsets = fields["offsets"] as! [String: Any]
            let parentOffset = point(offsets["parent"] as! [String: Any])
            let childOffset = point(offsets["child"] as! [String: Any])
            let authored = item["authored"] as! [String: Any]
            let parentPaint = box(authored["parent"] as! [String: Any])
            let childPaint = box(authored["child"] as! [String: Any])
            for viewport in viewports {
                let width = number(viewport["width"]!)
                let height = number(viewport["height"]!)
                let size = CGSize(width: width, height: height)
                for pass in ["a", "b"] {
                    let reference = try renderSwiftUI(
                        viewport: size, parent: parentPaint, child: childPaint,
                        parentOffset: parentOffset, childOffset: childOffset)
                    let replay = renderUIKit(
                        viewport: size, parent: parentPaint, child: childPaint,
                        parentOffset: parentOffset, childOffset: childOffset)
                    let stem = "\(item["id"] as! String)-\(Int(width))-\(pass)"
                    try reference.png.write(to: directory.appendingPathComponent("swiftui-\(stem).png"))
                    try replay.png.write(to: directory.appendingPathComponent("uikit-\(stem).png"))
                    records.append([
                        "id": item["id"] as! String,
                        "width": width,
                        "height": height,
                        "pass": pass,
                        "swiftui": reference.meta,
                        "uikit": replay.meta,
                    ])
                }
            }
        }
        let output: [String: Any] = ["renders": records]
        try JSONSerialization.data(withJSONObject: output, options: [.prettyPrinted, .sortedKeys])
            .write(to: directory.appendingPathComponent("renders.json"))
    }
}

struct PaintBox {
    var x, y, width, height: Double
    var color: String
}

struct Rendered {
    var png: Data
    var meta: [String: Any]
}

func number(_ value: Any) -> Double {
    (value as! NSNumber).doubleValue
}

func point(_ value: [String: Any]) -> CGPoint {
    CGPoint(x: number(value["x"]!), y: number(value["y"]!))
}

func box(_ value: [String: Any]) -> PaintBox {
    PaintBox(x: number(value["x"]!), y: number(value["y"]!), width: number(value["width"]!),
             height: number(value["height"]!), color: value["color"] as! String)
}

func channels(_ hex: String) -> (CGFloat, CGFloat, CGFloat) {
    var value: UInt64 = 0
    Scanner(string: String(hex.dropFirst())).scanHexInt64(&value)
    return (CGFloat((value >> 16) & 0xff) / 255, CGFloat((value >> 8) & 0xff) / 255, CGFloat(value & 0xff) / 255)
}

func swiftColor(_ hex: String) -> Color {
    let (red, green, blue) = channels(hex)
    return Color(.sRGB, red: Double(red), green: Double(green), blue: Double(blue), opacity: 1)
}

func kitColor(_ hex: String) -> UIColor {
    let (red, green, blue) = channels(hex)
    return UIColor(cgColor: CGColor(colorSpace: CGColorSpace(name: CGColorSpace.sRGB)!,
                                     components: [red, green, blue, 1])!)
}

struct ReferenceScene: View {
    var viewport: CGSize
    var parent: PaintBox
    var child: PaintBox
    var parentOffset: CGPoint
    var childOffset: CGPoint

    var body: some View {
        ZStack(alignment: .topLeading) {
            Rectangle().fill(swiftColor(parent.color))
                .frame(width: parent.width, height: parent.height)
            Rectangle().fill(swiftColor(child.color))
                .frame(width: child.width, height: child.height)
                .offset(x: childOffset.x, y: childOffset.y)
        }
        .frame(width: parent.width, height: parent.height, alignment: .topLeading)
        .offset(x: parentOffset.x, y: parentOffset.y)
        .frame(width: viewport.width, height: viewport.height, alignment: .topLeading)
        .background(Color.white)
        .environment(\.colorScheme, .light)
    }
}

@MainActor func renderSwiftUI(viewport: CGSize, parent: PaintBox, child: PaintBox, parentOffset: CGPoint, childOffset: CGPoint) throws -> Rendered {
    let scene = ReferenceScene(viewport: viewport, parent: parent, child: child,
                               parentOffset: parentOffset, childOffset: childOffset)
    let renderer = ImageRenderer(content: scene)
    renderer.scale = 1
    renderer.isOpaque = true
    guard let image = renderer.uiImage, let png = image.pngData() else { throw CocoaError(.fileWriteUnknown) }
    return Rendered(png: png, meta: imageMeta(image, kind: "swiftui-image-renderer"))
}

func renderUIKit(viewport: CGSize, parent: PaintBox, child: PaintBox, parentOffset: CGPoint, childOffset: CGPoint) -> Rendered {
    let root = UIView(frame: CGRect(origin: .zero, size: viewport))
    root.backgroundColor = .white
    root.clipsToBounds = false
    let parentView = UIView(frame: CGRect(x: parentOffset.x, y: parentOffset.y, width: parent.width, height: parent.height))
    parentView.backgroundColor = kitColor(parent.color)
    parentView.clipsToBounds = false
    let childView = UIView(frame: CGRect(x: childOffset.x, y: childOffset.y, width: child.width, height: child.height))
    childView.backgroundColor = kitColor(child.color)
    parentView.addSubview(childView)
    root.addSubview(parentView)
    for view in [root, parentView, childView] {
        view.contentScaleFactor = 1
        view.layer.contentsScale = 1
    }
    root.layoutIfNeeded()
    let format = UIGraphicsImageRendererFormat()
    format.scale = 1
    format.opaque = true
    format.preferredRange = .standard
    let image = UIGraphicsImageRenderer(size: viewport, format: format).image { context in
        UIColor.white.setFill()
        context.fill(CGRect(origin: .zero, size: viewport))
        root.layer.render(in: context.cgContext)
    }
    let parentFrame = parentView.convert(parentView.bounds, to: root)
    let childFrame = childView.convert(childView.bounds, to: root)
    var meta = imageMeta(image, kind: "uikit-layer-render")
    meta["layout"] = [
        "parent": rectDict(parentFrame),
        "child": rectDict(childFrame),
        "clipsToBounds": parentView.clipsToBounds,
    ]
    return Rendered(png: image.pngData()!, meta: meta)
}

func imageMeta(_ image: UIImage, kind: String) -> [String: Any] {
    [
        "kind": kind,
        "pointWidth": image.size.width,
        "pointHeight": image.size.height,
        "scale": image.scale,
        "pixelWidth": image.size.width * image.scale,
        "pixelHeight": image.size.height * image.scale,
    ]
}

func rectDict(_ rect: CGRect) -> [String: Double] {
    ["x": rect.minX, "y": rect.minY, "width": rect.width, "height": rect.height]
}
