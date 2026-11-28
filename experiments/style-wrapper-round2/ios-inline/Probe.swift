import CoreText
import CryptoKit
import SwiftUI
import UIKit

// SwiftUI reads sourceDeclaration.values and builds one concatenated Text.
// UIKit reads plan.fields.runs and plan.fields.direction, and copies fontSize,
// origin, and width from the fixed authored paint context. One UILabel holds
// one NSAttributedString. HStack and UIStackView are not used. Bitmaps stay
// at the requested scale. Nothing is translated after capture.

@main struct Probe {
    @MainActor static func main() throws {
        let directory = URL(fileURLWithPath: CommandLine.arguments[1], isDirectory: true)
        let document = try JSONSerialization.jsonObject(with: Data(contentsOf: directory.appendingPathComponent("plan.json"))) as! [String: Any]
        let viewports = document["viewports"] as! [[String: Any]]
        let cases = document["cases"] as! [[String: Any]]
        let scaleControl = document["scaleControl"] as! [String: Any]
        var records: [[String: Any]] = []
        for item in cases {
            for viewport in viewports {
                let size = CGSize(width: number(viewport["width"]!), height: number(viewport["height"]!))
                for pass in ["a", "b"] {
                    let id = item["id"] as! String
                    print("render \(id) \(Int(size.width)) \(pass)")
                    fflush(stdout)
                    records.append(try capture(item: item, directory: directory, size: size, scale: 1, pass: pass, stemID: id))
                }
            }
        }
        let scaleViewport = scaleControl["viewport"] as! [String: Any]
        let scaleSize = CGSize(width: number(scaleViewport["width"]!), height: number(scaleViewport["height"]!))
        let scale = number(scaleControl["scale"]!)
        let base = cases.first { ($0["id"] as! String) == (scaleControl["id"] as! String) }!
        for pass in ["a", "b"] {
            print("render scale2 \(Int(scaleSize.width)) \(pass)")
            fflush(stdout)
            records.append(try capture(item: base, directory: directory, size: scaleSize, scale: scale, pass: pass, stemID: "scale2"))
        }
        let screenScale = UIScreen.main.scale
        let output: [String: Any] = [
            "host": [
                "arch": "arm64",
                "screenScale": screenScale,
                "renderScale": 1,
                "locale": Locale.current.identifier,
                "swiftuiLocale": "en_US",
                "dynamicType": "large",
                "colorScheme": "light",
                "referenceInput": "sourceDeclaration.values",
                "candidateInput": "plan.fields plus fixed paint context",
                "swiftuiConstruction": "Text.+",
                "uikitConstruction": "UILabel.attributedText",
                "surrogate": "not used",
                "imagesShifted": false,
            ],
            "renders": records,
        ]
        try JSONSerialization.data(withJSONObject: output, options: [.prettyPrinted, .sortedKeys]).write(to: directory.appendingPathComponent("renders.json"))
        print("renders \(records.count)")
    }
}

struct Rendered {
    var png: Data
    var meta: [String: Any]
}

func number(_ value: Any) -> Double { (value as! NSNumber).doubleValue }
func text(_ value: Any?) -> String { value as! String }
func dict(_ value: Any?) -> [String: Any] { value as! [String: Any] }
func list(_ value: Any?) -> [Any] { value as! [Any] }
func point(_ value: [String: Any]) -> CGPoint { CGPoint(x: number(value["x"]!), y: number(value["y"]!)) }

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
    return UIColor(cgColor: CGColor(colorSpace: CGColorSpace(name: CGColorSpace.sRGB)!, components: [red, green, blue, 1])!)
}

func sha256Hex(_ data: Data) -> String {
    SHA256.hash(data: data).map { String(format: "%02x", $0) }.joined()
}

func pinScale(_ view: UIView, _ scale: CGFloat) {
    view.contentScaleFactor = scale
    view.layer.contentsScale = scale
    view.subviews.forEach { pinScale($0, scale) }
}

func renderLayer(_ view: UIView, size: CGSize, scale: CGFloat) -> UIImage {
    view.frame = CGRect(origin: .zero, size: size)
    view.backgroundColor = view.backgroundColor ?? .white
    pinScale(view, scale)
    view.layoutIfNeeded()
    let format = UIGraphicsImageRendererFormat()
    format.scale = scale
    format.opaque = true
    format.preferredRange = .standard
    return UIGraphicsImageRenderer(size: size, format: format).image { context in
        UIColor.white.setFill()
        context.fill(CGRect(origin: .zero, size: size))
        view.layer.render(in: context.cgContext)
    }
}

func packaged(_ image: UIImage, kind: String, semantic: [String: Any], viewport: CGSize, scale: CGFloat) throws -> Rendered {
    let pixels = CGSize(width: viewport.width * scale, height: viewport.height * scale)
    if image.scale != scale || image.size != viewport { throw CocoaError(.coderInvalidValue) }
    guard let png = image.pngData() else { throw CocoaError(.fileWriteUnknown) }
    var meta = semantic
    meta["kind"] = kind
    meta["pointWidth"] = viewport.width
    meta["pointHeight"] = viewport.height
    meta["scale"] = scale
    meta["pixelWidth"] = pixels.width
    meta["pixelHeight"] = pixels.height
    return Rendered(png: png, meta: meta)
}

func canvas<V: View>(_ view: V, viewport: CGSize) -> some View {
    view
        .frame(width: viewport.width, height: viewport.height, alignment: .topLeading)
        .background(Color.white)
        .environment(\.colorScheme, .light)
        .environment(\.dynamicTypeSize, .large)
        .environment(\.locale, Locale(identifier: "en_US"))
}

@MainActor func imageRender<V: View>(_ view: V, viewport: CGSize, scale: CGFloat, semantic: [String: Any]) throws -> Rendered {
    let renderer = ImageRenderer(content: canvas(view, viewport: viewport))
    renderer.scale = scale
    renderer.isOpaque = true
    guard let image = renderer.uiImage else { throw CocoaError(.fileWriteUnknown) }
    return try packaged(image, kind: "swiftui-image-renderer", semantic: semantic, viewport: viewport, scale: scale)
}

func weight(_ name: String) -> (Font.Weight, UIFont.Weight) {
    if name == "bold" { return (.bold, .bold) }
    if name == "regular" { return (.regular, .regular) }
    fatalError("unknown weight \(name)")
}

func concatenatedText(_ runs: [[String: Any]], fontSize: CGFloat) -> Text {
    let pieces: [Text] = runs.map { run in
        let face = weight(text(run["weight"])).0
        return Text(text(run["text"]))
            .font(.system(size: fontSize, weight: face))
            .foregroundStyle(swiftColor(text(run["color"])))
    }
    return pieces.dropFirst().reduce(pieces[0], +)
}

func attributedRuns(_ runs: [[String: Any]], direction: String, fontSize: CGFloat) -> NSAttributedString {
    let paragraph = NSMutableParagraphStyle()
    let rtl = direction == "rtl"
    paragraph.baseWritingDirection = rtl ? .rightToLeft : .leftToRight
    paragraph.alignment = rtl ? .right : .left
    paragraph.lineBreakMode = .byWordWrapping
    let string = NSMutableAttributedString()
    for run in runs {
        let face = weight(text(run["weight"])).1
        let attributes: [NSAttributedString.Key: Any] = [
            .font: UIFont.systemFont(ofSize: fontSize, weight: face),
            .foregroundColor: kitColor(text(run["color"])),
            .paragraphStyle: paragraph,
        ]
        string.append(NSAttributedString(string: text(run["text"]), attributes: attributes))
    }
    return string
}

func measureLines(_ string: NSAttributedString, width: CGFloat) -> [String: Any] {
    let framesetter = CTFramesetterCreateWithAttributedString(string)
    var fit = CFRange()
    let suggested = CTFramesetterSuggestFrameSizeWithConstraints(
        framesetter,
        CFRange(location: 0, length: 0),
        nil,
        CGSize(width: width, height: .greatestFiniteMagnitude),
        &fit
    )
    let pathHeight = max(1, ceil(suggested.height))
    let path = CGPath(rect: CGRect(x: 0, y: 0, width: width, height: pathHeight), transform: nil)
    let frame = CTFramesetterCreateFrame(framesetter, CFRange(), path, nil)
    let lines = CTFrameGetLines(frame) as! [CTLine]
    var origins = Array(repeating: CGPoint.zero, count: max(lines.count, 1))
    if !lines.isEmpty { CTFrameGetLineOrigins(frame, CFRange(), &origins) }
    var lineRecords: [[String: Any]] = []
    for (index, line) in lines.enumerated() {
        var ascent: CGFloat = 0
        var descent: CGFloat = 0
        var leading: CGFloat = 0
        let lineWidth = CTLineGetTypographicBounds(line, &ascent, &descent, &leading)
        let baselineFromTop = pathHeight - origins[index].y
        let glyphRuns = CTLineGetGlyphRuns(line) as! [CTRun]
        var runRecords: [[String: Any]] = []
        for glyphRun in glyphRuns {
            let range = CTRunGetStringRange(glyphRun)
            var position = CGPoint.zero
            if CTRunGetGlyphCount(glyphRun) > 0 { CTRunGetPositions(glyphRun, CFRange(location: 0, length: 1), &position) }
            var runAscent: CGFloat = 0
            var runDescent: CGFloat = 0
            var runLeading: CGFloat = 0
            let runWidth = CTRunGetTypographicBounds(glyphRun, CFRange(), &runAscent, &runDescent, &runLeading)
            let piece = (string.string as NSString).substring(with: NSRange(location: range.location, length: range.length))
            runRecords.append([
                "text": piece,
                "x": Double(origins[index].x + position.x),
                "width": Double(runWidth),
                "ascent": Double(runAscent),
                "descent": Double(runDescent),
            ])
        }
        lineRecords.append([
            "index": index,
            "baselineFromTop": Double(baselineFromTop),
            "ascent": Double(ascent),
            "descent": Double(descent),
            "leading": Double(leading),
            "width": Double(lineWidth),
            "originX": Double(origins[index].x),
            "runs": runRecords,
        ])
    }
    return [
        "pathHeight": Double(pathHeight),
        "lineCount": lines.count,
        "suggestedWidth": Double(suggested.width),
        "suggestedHeight": Double(suggested.height),
        "lines": lineRecords,
    ]
}

func runSummary(_ runs: [[String: Any]]) -> [String: Any] {
    [
        "count": runs.count,
        "texts": runs.map { text($0["text"]) },
        "weights": runs.map { text($0["weight"]) },
        "colors": runs.map { text($0["color"]) },
        "logical": runs.map { text($0["text"]) }.joined(),
    ]
}

func referenceView(_ values: [String: Any]) -> (view: AnyView, semantic: [String: Any]) {
    let runs = list(values["runs"]).map { dict($0) }
    let direction = text(values["direction"])
    let fontSize = CGFloat(number(values["fontSize"]!))
    let origin = point(dict(values["origin"]))
    let width = CGFloat(number(values["width"]!))
    let rtl = direction == "rtl"
    let textView = concatenatedText(runs, fontSize: fontSize)
        .multilineTextAlignment(.leading)
        .lineLimit(nil)
        .environment(\.layoutDirection, rtl ? .rightToLeft : .leftToRight)
        .frame(width: width, alignment: .topLeading)
        .fixedSize(horizontal: false, vertical: true)
        .offset(x: origin.x, y: origin.y)
    let string = attributedRuns(runs, direction: direction, fontSize: fontSize)
    var semantic: [String: Any] = [
        "input": "sourceDeclaration.values",
        "construction": "Text.+",
        "direction": direction,
        "runs": runSummary(runs),
        "coreTextPrediction": measureLines(string, width: width),
        "coreTextNote": "Core Text on the source string. It is not the SwiftUI bitmap baseline.",
    ]
    semantic["origin"] = ["x": Double(origin.x), "y": Double(origin.y)]
    semantic["width"] = Double(width)
    semantic["fontSize"] = Double(fontSize)
    return (AnyView(textView), semantic)
}

func findAll<T: UIView>(_ root: UIView, _ type: T.Type, into found: inout [T]) {
    if let match = root as? T { found.append(match) }
    root.subviews.forEach { findAll($0, type, into: &found) }
}

func candidateView(fields: [String: Any], fixed: [String: Any], viewport: CGSize) throws -> (view: UIView, semantic: [String: Any]) {
    if text(fields["direction"]) != "ltr" && text(fields["direction"]) != "rtl" { throw CocoaError(.coderInvalidValue) }
    let runs = list(fields["runs"]).map { dict($0) }
    let direction = text(fields["direction"])
    let fontSize = CGFloat(number(fixed["fontSize"]!))
    let origin = point(dict(fixed["origin"]))
    let width = CGFloat(number(fixed["width"]!))
    let string = attributedRuns(runs, direction: direction, fontSize: fontSize)
    let label = UILabel()
    label.backgroundColor = .clear
    label.numberOfLines = 0
    label.lineBreakMode = .byWordWrapping
    label.attributedText = string
    label.preferredMaxLayoutWidth = width
    let fitted = label.sizeThatFits(CGSize(width: width, height: .greatestFiniteMagnitude))
    if fitted.height < 1 { throw CocoaError(.coderInvalidValue) }
    label.frame = CGRect(x: origin.x, y: origin.y, width: width, height: ceil(fitted.height))
    let root = UIView(frame: CGRect(origin: .zero, size: viewport))
    root.backgroundColor = .white
    root.addSubview(label)
    var stacks: [UIStackView] = []
    var labels: [UILabel] = []
    findAll(root, UIStackView.self, into: &stacks)
    findAll(root, UILabel.self, into: &labels)
    if !stacks.isEmpty || labels.count != 1 { throw CocoaError(.coderInvalidValue) }
    if labels[0].attributedText?.string != string.string { throw CocoaError(.coderInvalidValue) }
    let paragraph = string.attribute(.paragraphStyle, at: 0, effectiveRange: nil) as! NSParagraphStyle
    let semantic: [String: Any] = [
        "input": "plan.fields",
        "paintContext": "fixed fontSize, origin, width",
        "construction": "UILabel.attributedText",
        "labelCount": labels.count,
        "stackCount": stacks.count,
        "direction": direction,
        "textAlignment": direction == "rtl" ? "right" : "left",
        "baseWritingDirection": paragraph.baseWritingDirection == .rightToLeft ? "rtl" : "ltr",
        "numberOfLines": label.numberOfLines,
        "runs": runSummary(runs),
        "frame": [
            "x": Double(label.frame.minX),
            "y": Double(label.frame.minY),
            "width": Double(label.frame.width),
            "height": Double(label.frame.height),
        ],
        "coreText": measureLines(string, width: width),
        "attributedString": string.string,
    ]
    return (root, semantic)
}

@MainActor func capture(item: [String: Any], directory: URL, size: CGSize, scale: Double, pass: String, stemID: String) throws -> [String: Any] {
    let plan = dict(item["plan"])
    let operation = text(plan["operation"])
    if operation != "attributed-text" { throw CocoaError(.coderInvalidValue) }
    let source = dict(item["sourceDeclaration"])
    if text(source["operation"]) != "Text.concatenated" { throw CocoaError(.coderInvalidValue) }
    let sourceValues = dict(source["values"])
    let referenceBuilt = referenceView(sourceValues)
    let reference = try imageRender(referenceBuilt.view, viewport: size, scale: CGFloat(scale), semantic: referenceBuilt.semantic)
    let candidateBuilt = try candidateView(fields: dict(plan["fields"]), fixed: dict(item["fixed"]), viewport: size)
    let image = renderLayer(candidateBuilt.view, size: size, scale: CGFloat(scale))
    let candidate = try packaged(image, kind: "uikit-layer-render", semantic: candidateBuilt.semantic, viewport: size, scale: CGFloat(scale))
    let stem = "\(stemID)-\(Int(size.width))-\(pass)"
    try reference.png.write(to: directory.appendingPathComponent("swiftui-\(stem).png"))
    try candidate.png.write(to: directory.appendingPathComponent("uikit-\(stem).png"))
    return [
        "id": stemID,
        "meaning": text(item["meaning"]),
        "role": text(item["role"]),
        "width": size.width,
        "height": size.height,
        "scale": scale,
        "pass": pass,
        "operation": operation,
        "sourceOperation": text(source["operation"]),
        "swiftuiSha256": sha256Hex(reference.png),
        "uikitSha256": sha256Hex(candidate.png),
        "swiftui": reference.meta,
        "uikit": candidate.meta,
    ]
}
