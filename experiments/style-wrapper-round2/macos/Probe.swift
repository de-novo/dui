import AppKit
import CryptoKit
import SwiftUI
import UniformTypeIdentifiers

// SwiftUI ImageRenderer reads sourceDeclaration.values only. AppKit reads
// plan.fields plus fixed inputs the registry dropped. The two dictionaries
// are not recomputed from each other. AppKit bitmaps are a custom NSView
// CGContext traversal, not an NSWindow compositor. Navigation is a simulated
// static selection, not a history stack.
// Root views are flipped so frame origin is top-left. Coordinate controls
// opt out. Bitmaps use the requested scale, not the screen backing scale.

@main struct Probe {
    @MainActor static func main() throws {
        let directory = URL(fileURLWithPath: CommandLine.arguments[1], isDirectory: true)
        let document = try JSONSerialization.jsonObject(with: Data(contentsOf: directory.appendingPathComponent("plan.json"))) as! [String: Any]
        let asset = loadCG(directory.appendingPathComponent("asset-marks.png"))
        let viewports = document["viewports"] as! [[String: Any]]
        let cases = document["cases"] as! [[String: Any]]
        let scaleControl = document["scaleControl"] as! [String: Any]
        var records: [[String: Any]] = []
        for item in cases {
            for viewport in viewports {
                let size = CGSize(width: number(viewport["width"]!), height: number(viewport["height"]!))
                for pass in ["a", "b"] {
                    let meaning = item["meaning"] as! String
                    let id = item["id"] as! String
                    fputs("capture \(meaning) \(id) \(Int(size.width)) \(pass)\n", stderr)
                    fflush(stderr)
                    records.append(try capture(item: item, directory: directory, asset: asset, size: size, scale: 1, pass: pass))
                }
            }
        }
        let scaleViewport = scaleControl["viewport"] as! [String: Any]
        let scaleSize = CGSize(width: number(scaleViewport["width"]!), height: number(scaleViewport["height"]!))
        let scale = number(scaleControl["scale"]!)
        let base = cases.first { ($0["meaning"] as! String) == "layout.overlay" && ($0["id"] as! String) == "positive" }!
        var scaleItem = base
        scaleItem["id"] = "scale2"
        scaleItem["role"] = "scale"
        for pass in ["a", "b"] {
            records.append(try capture(item: scaleItem, directory: directory, asset: asset, size: scaleSize, scale: scale, pass: pass))
        }
        let independence = try candidateSpacingMutation(cases: cases, directory: directory, asset: asset, viewports: viewports, records: &records)
        let output: [String: Any] = [
            "host": [
                "arch": architecture(),
                "backingScaleFactor": NSScreen.main.map { Double($0.backingScaleFactor) } ?? -1,
                "locale": Locale.current.identifier,
                "appearance": "NSAppearance.aqua / SwiftUI colorScheme light",
                "renderScale": 1,
                "coordinate": "appkit root isFlipped true except coordinate controls",
                "referenceInput": "sourceDeclaration.values",
                "candidateInput": "plan.fields",
                "appkitBitmap": "custom NSView CGContext traversal",
                "windowCompositor": "not used",
                "navigationEvidence": "simulated static selection",
                "navigationHistory": "not captured",
            ],
            "independence": independence,
            "renders": records,
        ]
        try JSONSerialization.data(withJSONObject: output, options: [.prettyPrinted, .sortedKeys]).write(to: directory.appendingPathComponent("renders.json"))
        try JSONSerialization.data(withJSONObject: independence, options: [.prettyPrinted, .sortedKeys]).write(to: directory.appendingPathComponent("independence.json"))
        fputs("renders \(records.count)\n", stdout)
    }
}

@MainActor func capture(item: [String: Any], directory: URL, asset: CGImage, size: CGSize, scale: Double, pass: String) throws -> [String: Any] {
    let meaning = item["meaning"] as! String
    let id = item["id"] as! String
    let plan = item["plan"] as! [String: Any]
    let operation = plan["operation"] as! String
    let planFields = plan["fields"] as! [String: Any]
    let sourceValues = dict(dict(item["sourceDeclaration"])["values"])
    let fixed = item["fixed"] as! [String: Any]
    let flipped = (fixed["appkitFlipped"] as? Bool) ?? true
    let scene = try swiftScene(meaning: meaning, values: sourceValues, fixed: fixed, viewport: size, asset: asset)
    let reference = try renderSwiftUI(scene, size: size, scale: scale)
    let replay = try renderAppKit(size: size, scale: scale, flipped: flipped) { root in
        try appkitScene(meaning: meaning, operation: operation, fields: planFields, fixed: fixed, root: root, asset: asset)
    }
    let stem = "\(meaning)-\(id)-\(Int(size.width))-\(pass)"
    try reference.png.write(to: directory.appendingPathComponent("swiftui-\(stem).png"))
    try replay.png.write(to: directory.appendingPathComponent("appkit-\(stem).png"))
    return [
        "meaning": meaning,
        "id": id,
        "width": size.width,
        "height": size.height,
        "scale": scale,
        "pass": pass,
        "operation": operation,
        "referenceInput": "sourceDeclaration.values",
        "candidateInput": "plan.fields",
        "swiftui": reference.meta,
        "appkit": replay.meta,
    ]
}

func sha256Hex(_ data: Data) -> String {
    SHA256.hash(data: data).map { String(format: "%02x", $0) }.joined()
}

@MainActor func candidateSpacingMutation(cases: [[String: Any]], directory: URL, asset: CGImage, viewports: [[String: Any]], records: inout [[String: Any]]) throws -> [String: Any] {
    guard var item = cases.first(where: { ($0["meaning"] as? String) == "flow.block" && ($0["id"] as? String) == "positive" }) else {
        throw CocoaError(.coderInvalidValue)
    }
    var plan = item["plan"] as! [String: Any]
    var fields = plan["fields"] as! [String: Any]
    let authored = number(dict(dict(item["sourceDeclaration"])["values"])["spacing"]!)
    fields["spacing"] = authored + 36
    plan["fields"] = fields
    item["plan"] = plan
    item["id"] = "candidate-spacing"
    item["role"] = "candidate-only-mutation"
    var checks: [[String: Any]] = []
    for viewport in viewports {
        let size = CGSize(width: number(viewport["width"]!), height: number(viewport["height"]!))
        fputs("capture flow.block candidate-spacing \(Int(size.width)) a\n", stderr)
        fflush(stderr)
        let mutated = try capture(item: item, directory: directory, asset: asset, size: size, scale: 1, pass: "a")
        records.append(mutated)
        let width = Int(size.width)
        let referenceURL = directory.appendingPathComponent("swiftui-flow.block-positive-\(width)-a.png")
        let mutatedReferenceURL = directory.appendingPathComponent("swiftui-flow.block-candidate-spacing-\(width)-a.png")
        let candidateURL = directory.appendingPathComponent("appkit-flow.block-positive-\(width)-a.png")
        let mutatedCandidateURL = directory.appendingPathComponent("appkit-flow.block-candidate-spacing-\(width)-a.png")
        let referenceHash = sha256Hex(try Data(contentsOf: referenceURL))
        let mutatedReferenceHash = sha256Hex(try Data(contentsOf: mutatedReferenceURL))
        let candidateHash = sha256Hex(try Data(contentsOf: candidateURL))
        let mutatedCandidateHash = sha256Hex(try Data(contentsOf: mutatedCandidateURL))
        if mutatedReferenceHash != referenceHash {
            throw CocoaError(.coderInvalidValue)
        }
        if mutatedCandidateHash == candidateHash {
            throw CocoaError(.coderInvalidValue)
        }
        checks.append([
            "width": width,
            "mutatedField": "plan.fields.spacing",
            "authoredSpacing": authored,
            "candidateSpacing": authored + 36,
            "swiftuiSha256": referenceHash,
            "swiftuiUnchanged": true,
            "appkitSha256": candidateHash,
            "appkitMutatedSha256": mutatedCandidateHash,
            "appkitChanged": true,
        ])
    }
    return [
        "case": "flow.block/positive",
        "note": "Candidate spacing is plan.fields only. sourceDeclaration.values is not rewritten.",
        "checks": checks,
    ]
}

struct Rendered {
    var png: Data
    var meta: [String: Any]
}

func number(_ value: Any) -> Double { (value as! NSNumber).doubleValue }
func text(_ value: Any?) -> String { value as? String ?? "" }
func dict(_ value: Any?) -> [String: Any] { value as? [String: Any] ?? [:] }
func list(_ value: Any?) -> [Any] { value as? [Any] ?? [] }
func point(_ value: [String: Any]) -> CGPoint {
    guard let x = value["x"], let y = value["y"] else {
        fatalError("point missing x or y; keys=\(Array(value.keys))")
    }
    return CGPoint(x: number(x), y: number(y))
}
func sizeOf(_ value: [String: Any]) -> CGSize { CGSize(width: number(value["width"]!), height: number(value["height"]!)) }
func frameOf(_ value: [String: Any]) -> CGRect { CGRect(origin: point(value), size: sizeOf(value)) }

func channels(_ hex: String) -> (CGFloat, CGFloat, CGFloat) {
    var value: UInt64 = 0
    Scanner(string: String(hex.dropFirst())).scanHexInt64(&value)
    return (CGFloat((value >> 16) & 0xff) / 255, CGFloat((value >> 8) & 0xff) / 255, CGFloat(value & 0xff) / 255)
}

func swiftColor(_ hex: String) -> Color {
    let (red, green, blue) = channels(hex)
    return Color(.sRGB, red: Double(red), green: Double(green), blue: Double(blue), opacity: 1)
}

func kitColor(_ hex: String) -> NSColor {
    let (red, green, blue) = channels(hex)
    return NSColor(srgbRed: red, green: green, blue: blue, alpha: 1)
}

func rectDict(_ rect: CGRect) -> [String: Double] {
    ["x": rect.minX, "y": rect.minY, "width": rect.width, "height": rect.height]
}

func loadCG(_ url: URL) -> CGImage {
    let source = CGImageSourceCreateWithURL(url as CFURL, nil)!
    return CGImageSourceCreateImageAtIndex(source, 0, nil)!
}

func pngData(_ image: CGImage) throws -> Data {
    let data = NSMutableData()
    guard let destination = CGImageDestinationCreateWithData(data, UTType.png.identifier as CFString, 1, nil) else {
        throw CocoaError(.fileWriteUnknown)
    }
    CGImageDestinationAddImage(destination, image, nil)
    if !CGImageDestinationFinalize(destination) { throw CocoaError(.fileWriteUnknown) }
    return data as Data
}

func architecture() -> String {
    var system = utsname()
    uname(&system)
    return withUnsafePointer(to: &system.machine) {
        $0.withMemoryRebound(to: CChar.self, capacity: 1) { String(cString: $0) }
    }
}

func resolveLength(value: Double, unit: String, parentWidth: Double) -> Double {
    if unit == "%" { return value / 100 * parentWidth }
    if unit == "pt" { return value }
    fatalError("unsupported unit \(unit)")
}

class RootView: NSView {
    let usesFlippedCoordinates: Bool
    init(frame: NSRect, flipped: Bool) {
        self.usesFlippedCoordinates = flipped
        super.init(frame: frame)
    }
    required init?(coder: NSCoder) { nil }
    override var isFlipped: Bool { usesFlippedCoordinates }
    override func draw(_ dirtyRect: NSRect) {
        NSColor.white.setFill()
        bounds.fill()
    }
}

class ColorView: NSView {
    let fill: NSColor
    let fixed: NSSize
    var clipsChildren = false
    init(color: NSColor, size: NSSize) {
        self.fill = color
        self.fixed = size
        super.init(frame: NSRect(origin: .zero, size: size))
    }
    required init?(coder: NSCoder) { nil }
    override var isFlipped: Bool { true }
    override var intrinsicContentSize: NSSize { fixed }
    override func draw(_ dirtyRect: NSRect) {
        fill.setFill()
        bounds.fill()
    }
}

func pin(_ view: NSView) {
    view.setContentHuggingPriority(.required, for: .horizontal)
    view.setContentHuggingPriority(.required, for: .vertical)
    view.setContentCompressionResistancePriority(.required, for: .horizontal)
    view.setContentCompressionResistancePriority(.required, for: .vertical)
}

struct Stage<Content: View>: View {
    var viewport: CGSize
    var content: Content
    var body: some View {
        content
            .frame(width: viewport.width, height: viewport.height, alignment: .topLeading)
            .background(Color.white)
            .environment(\.colorScheme, .light)
    }
}

struct InkKey: EnvironmentKey {
    static let defaultValue = Color(.sRGB, red: 17.0 / 255, green: 17.0 / 255, blue: 17.0 / 255, opacity: 1)
}

extension EnvironmentValues {
    var probeInk: Color {
        get { self[InkKey.self] }
        set { self[InkKey.self] = newValue }
    }
}

struct InheritSwatch: View {
    var rect: CGRect
    @Environment(\.probeInk) private var ink
    var body: some View {
        Rectangle().fill(ink).frame(width: rect.width, height: rect.height)
            .offset(x: rect.minX, y: rect.minY)
    }
}

@MainActor func renderSwiftUI(_ view: AnyView, size: CGSize, scale: Double) throws -> Rendered {
    let renderer = ImageRenderer(content: view)
    renderer.scale = scale
    renderer.isOpaque = true
    renderer.proposedSize = ProposedViewSize(width: size.width, height: size.height)
    guard let image = renderer.cgImage else { throw CocoaError(.fileWriteUnknown) }
    return Rendered(png: try pngData(image), meta: [
        "backend": "SwiftUI.ImageRenderer",
        "input": "sourceDeclaration.values",
        "scale": scale,
        "pixelWidth": image.width,
        "pixelHeight": image.height,
        "logicalWidth": size.width,
        "logicalHeight": size.height,
    ])
}

@MainActor func renderAppKit(size: CGSize, scale: Double, flipped: Bool, build: (NSView) throws -> [String: Any]) throws -> Rendered {
    let root = RootView(frame: NSRect(origin: .zero, size: size), flipped: flipped)
    root.appearance = NSAppearance(named: .aqua)
    let info = try build(root)
    root.layoutSubtreeIfNeeded()
    let pixelsWide = Int((size.width * scale).rounded())
    let pixelsHigh = Int((size.height * scale).rounded())
    let context = CGContext(
        data: nil, width: pixelsWide, height: pixelsHigh, bitsPerComponent: 8, bytesPerRow: 0,
        space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    context.interpolationQuality = .none
    context.setFillColor(CGColor(srgbRed: 1, green: 1, blue: 1, alpha: 1))
    context.fill(CGRect(x: 0, y: 0, width: pixelsWide, height: pixelsHigh))
    context.scaleBy(x: scale, y: scale)
    context.translateBy(x: 0, y: size.height)
    context.scaleBy(x: 1, y: -1)
    drawTree(root, context)
    guard let image = context.makeImage() else { throw CocoaError(.fileWriteUnknown) }
    var meta = info
    meta["backendDetail"] = info["backend"] ?? "NSView"
    meta["backend"] = "AppKit.\(info["backend"] as? String ?? "NSView")"
    meta["input"] = "plan.fields"
    meta["bitmapPath"] = "custom NSView CGContext traversal"
    meta["windowCompositor"] = "not used"
    meta["isFlipped"] = flipped
    meta["scale"] = scale
    meta["pixelWidth"] = image.width
    meta["pixelHeight"] = image.height
    meta["logicalWidth"] = size.width
    meta["logicalHeight"] = size.height
    return Rendered(png: try pngData(image), meta: meta)
}

func drawTree(_ view: NSView, _ context: CGContext) {
    context.saveGState()
    if let parent = view.superview {
        let y = parent.isFlipped ? view.frame.minY : parent.bounds.height - view.frame.maxY
        context.translateBy(x: view.frame.minX, y: y)
    }
    context.translateBy(x: -view.bounds.origin.x, y: view.isFlipped ? -view.bounds.origin.y : view.bounds.origin.y)
    // Clip this view's own pixels. Children stay outside those bounds unless the
    // view is a scroll clip or the fixture asked for child clipping.
    let clipChildren = (view as? ColorView)?.clipsChildren == true || view is NSClipView || view is NSScrollView
    context.saveGState()
    context.clip(to: view.bounds)
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = NSGraphicsContext(cgContext: context, flipped: view.isFlipped)
    if let control = view as? NSControl, let cell = control.cell, !(view is NSImageView) {
        cell.draw(withFrame: view.bounds, in: view)
    } else {
        view.draw(view.bounds)
    }
    NSGraphicsContext.restoreGraphicsState()
    context.restoreGState()
    if clipChildren { context.clip(to: view.bounds) }
    if !(view is NSTextField) && !(view is NSButton) {
        for subview in view.subviews { drawTree(subview, context) }
    }
    context.restoreGState()
}

func declaredFont(_ values: [String: Any]) -> Font {
    let font = dict(values["font"])
    return .custom(text(font["name"]), size: number(font["size"]!))
}

@MainActor func swiftScene(meaning: String, values: [String: Any], fixed: [String: Any], viewport: CGSize, asset: CGImage) throws -> AnyView {
    // `fixed` is consulted only for paint the declaration does not carry:
    // scroll bands, and the split chrome around a declared destination.
    switch meaning {
    case "flow.block":
        return AnyView(Stage(viewport: viewport, content: stackColumn(values: values, vertical: true)))
    case "layout.axis":
        return AnyView(Stage(viewport: viewport, content: stackColumn(values: values, vertical: false)))
    case "flow.inline":
        let runs = list(values["runs"]).map { dict($0) }
        let direction = text(values["direction"])
        var line = Text("")
        for run in runs {
            line = line + Text(text(run["text"])).foregroundStyle(swiftColor(text(run["color"])))
        }
        let origin = point(dict(values["origin"]))
        return AnyView(Stage(viewport: viewport, content: line.font(declaredFont(values))
            .environment(\.layoutDirection, direction == "rtl" ? .rightToLeft : .leftToRight)
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
            .padding(.leading, origin.x).padding(.top, origin.y)
            .frame(width: viewport.width, height: viewport.height, alignment: .topLeading)))
    case "layout.grid":
        return AnyView(Stage(viewport: viewport, content: gridView(values: values)))
    case "layout.overlay":
        return AnyView(Stage(viewport: viewport, content: overlayView(values: values)))
    case "text.run":
        let origin = point(dict(values["origin"]))
        return AnyView(Stage(viewport: viewport, content: Text(text(values["text"]))
            .font(declaredFont(values))
            .foregroundStyle(swiftColor(text(values["color"])))
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
            .padding(.leading, origin.x).padding(.top, origin.y)
            .frame(width: viewport.width, height: viewport.height, alignment: .topLeading)))
    case "image.fit":
        let box = frameOf(dict(values["box"]))
        let intrinsic = dict(values["intrinsicSize"])
        let fit = text(values["fit"])
        let image = Image(decorative: asset, scale: 1)
        let placed: AnyView
        if fit == "fill" {
            placed = AnyView(image.resizable().interpolation(.none).frame(width: box.width, height: box.height))
        } else {
            placed = AnyView(image.interpolation(.none)
                .frame(width: number(intrinsic["width"]!), height: number(intrinsic["height"]!), alignment: .topLeading)
                .frame(width: box.width, height: box.height, alignment: .topLeading)
                .clipped())
        }
        return AnyView(Stage(viewport: viewport, content: placed.offset(x: box.minX, y: box.minY)))
    case "control.edit":
        let frame = frameOf(dict(values["frame"]))
        return AnyView(Stage(viewport: viewport, content: TextField(text(values["hint"]), text: .constant(text(values["value"])))
            .disabled(!(values["enabled"] as! Bool))
            .textFieldStyle(.roundedBorder)
            .font(.custom("Helvetica", size: number(fixed["fontSize"]!)))
            .frame(width: frame.width, height: frame.height)
            .offset(x: frame.minX, y: frame.minY)))
    case "control.action":
        let frame = frameOf(dict(values["frame"]))
        return AnyView(Stage(viewport: viewport, content: Button(text(values["label"])) {}
            .buttonStyle(.bordered)
            .disabled(!(values["enabled"] as! Bool))
            .frame(width: frame.width, height: frame.height)
            .offset(x: frame.minX, y: frame.minY)))
    case "list.items":
        let frame = frameOf(dict(values["frame"]))
        let rowHeight = number(values["rowHeight"]!)
        let items = list(values["items"]).map { dict($0) }
        return AnyView(Stage(viewport: viewport, content: List {
            ForEach(items, id: \.selfKey) { item in
                Rectangle().fill(swiftColor(text(item["color"]))).frame(height: rowHeight)
                    .listRowInsets(EdgeInsets()).listRowSeparator(.hidden).listRowBackground(Color.white)
            }
        }
        .listStyle(.plain)
        .scrollContentBackground(.hidden)
        .environment(\.defaultMinListRowHeight, rowHeight)
        .frame(width: frame.width, height: frame.height)
        .offset(x: frame.minX, y: frame.minY)))
    case "scroll.axis":
        return AnyView(Stage(viewport: viewport, content: scrollView(values: values, bands: list(fixed["bands"]))))
    case "navigation.destination":
        return AnyView(Stage(viewport: viewport, content: splitColumn(values: values, fixed: fixed)))
    case "style.winner":
        return AnyView(Stage(viewport: viewport, content: winnerView(values: values)))
    case "style.default":
        let rect = frameOf(dict(values["rect"]))
        let swatch = InheritSwatch(rect: rect)
        if text(values["policy"]) == "inherit" {
            return AnyView(Stage(viewport: viewport, content: swatch.environment(\.probeInk, swiftColor(text(values["inheritedValue"])))))
        }
        return AnyView(Stage(viewport: viewport, content: swatch.environment(\.probeInk, swiftColor(text(values["initialValue"])))))
    case "length.resolve":
        let parent = dict(values["parent"])
        let child = dict(values["child"])
        let unit = text(values["unit"])
        let resolved = unit == "pt" ? number(values["value"]!) : nil
        return AnyView(Stage(viewport: viewport, content: ZStack(alignment: .topLeading) {
            Rectangle().fill(swiftColor(text(parent["color"]))).frame(width: number(parent["width"]!), height: number(parent["height"]!))
            if let resolved {
                Rectangle().fill(swiftColor(text(child["color"]))).frame(width: resolved, height: number(child["height"]!))
            }
        }.offset(x: number(parent["x"]!), y: number(parent["y"]!))))
    case "paint.order":
        return AnyView(Stage(viewport: viewport, content: paintView(values: values)))
    default:
        throw CocoaError(.coderInvalidValue)
    }
}

extension Dictionary where Key == String, Value == Any {
    var selfKey: String { text(self["key"]) }
}

func stackColumn(values: [String: Any], vertical: Bool) -> some View {
    let origin = point(dict(values["origin"]))
    let spacing = number(values["spacing"]!)
    let children = list(values["paint"]).map { dict($0) }
    let stack = ZStack(alignment: .topLeading) {
        if vertical {
            VStack(alignment: .leading, spacing: spacing) {
                ForEach(Array(children.enumerated()), id: \.offset) { _, child in
                    Rectangle().fill(swiftColor(text(child["color"]))).frame(width: number(child["width"]!), height: number(child["height"]!))
                }
            }
        } else {
            HStack(alignment: .top, spacing: spacing) {
                ForEach(Array(children.enumerated()), id: \.offset) { _, child in
                    Rectangle().fill(swiftColor(text(child["color"]))).frame(width: number(child["width"]!), height: number(child["height"]!))
                }
            }
        }
    }
    return stack.offset(x: origin.x, y: origin.y)
}

func gridView(values: [String: Any]) -> some View {
    let origin = point(dict(values["origin"]))
    let tracks = list(values["tracks"]).map { number($0) }
    let spans = list(values["spans"]).map { Int(number($0)) }
    let colors = list(values["colors"]).map { text($0) }
    let gap = number(values["gap"]!)
    let rowHeight = number(values["rowHeight"]!)
    let span = spans.count > 2 ? spans[2] : 1
    let spanWidth = span == 2 ? tracks[0] + gap + tracks[1] : tracks[0]
    return Grid(alignment: .topLeading, horizontalSpacing: gap, verticalSpacing: gap) {
        GridRow {
            Rectangle().fill(swiftColor(colors[0])).frame(width: tracks[0], height: rowHeight).gridCellColumns(spans[0])
            Rectangle().fill(swiftColor(colors[1])).frame(width: tracks[1], height: rowHeight).gridCellColumns(spans[1])
        }
        GridRow {
            Rectangle().fill(swiftColor(colors[2])).frame(width: spanWidth, height: rowHeight).gridCellColumns(span)
        }
    }.offset(x: origin.x, y: origin.y)
}

func overlayView(values: [String: Any]) -> some View {
    let offsets = dict(values["offsets"])
    let parentOffset = point(dict(offsets["parent"]))
    let childOffset = point(dict(offsets["child"]))
    let paint = dict(values["paint"])
    let parent = dict(paint["parent"])
    let child = dict(paint["child"])
    let clip = text(values["childClip"]) == "bounds"
    return ZStack(alignment: .topLeading) {
        Rectangle().fill(swiftColor(text(parent["color"]))).frame(width: number(parent["width"]!), height: number(parent["height"]!))
        Rectangle().fill(swiftColor(text(child["color"]))).frame(width: number(child["width"]!), height: number(child["height"]!))
            .offset(x: childOffset.x, y: childOffset.y)
    }
    .frame(width: number(parent["width"]!), height: number(parent["height"]!), alignment: .topLeading)
    .modifier(ClipIfNeeded(enabled: clip))
    .offset(x: parentOffset.x, y: parentOffset.y)
}

struct ClipIfNeeded: ViewModifier {
    var enabled: Bool
    func body(content: Content) -> some View {
        if enabled { content.clipped() } else { content }
    }
}

func splitColumn(values: [String: Any], fixed: [String: Any]) -> some View {
    let selection = text(values["destination"])
    let destinations = dict(fixed["destinations"])
    let chosen = dict(destinations[selection])
    let split = dict(fixed["split"])
    return NavigationSplitView {
        List(["detail", "other"], id: \.self, selection: .constant(selection)) { name in
            Text(name)
        }
        .navigationSplitViewColumnWidth(number(split["sidebar"]!))
    } detail: {
        VStack(alignment: .leading, spacing: 8) {
            Text(text(chosen["title"])).font(.custom("Helvetica", size: 17))
            Rectangle().fill(swiftColor(text(chosen["color"]))).frame(width: 100, height: 40)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .padding(12)
    }
    .navigationSplitViewStyle(.balanced)
    .frame(width: number(split["sidebar"]!) + number(split["detail"]!), height: number(split["height"]!))
    .offset(x: number(split["x"]!), y: number(split["y"]!))
}

func scrollView(values: [String: Any], bands bandValues: [Any]) -> some View {
    let frame = frameOf(dict(values["frame"]))
    let content = dict(values["content"])
    let offset = dict(values["offset"])
    let bands = bandValues.map { dict($0) }
    return ScrollView(.vertical) {
        VStack(spacing: 0) {
            ForEach(Array(bands.enumerated()), id: \.offset) { _, band in
                Rectangle().fill(swiftColor(text(band["color"])))
                    .frame(width: number(content["width"]!), height: number(band["height"]!))
            }
        }
    }
    .scrollPosition(.constant(ScrollPosition(y: number(offset["y"]!))))
    .scrollIndicators(.hidden)
    .frame(width: frame.width, height: frame.height)
    .clipped()
    .offset(x: frame.minX, y: frame.minY)
}

func winnerView(values: [String: Any]) -> some View {
    let content = dict(values["content"])
    let origin = point(dict(values["origin"]))
    let declarations = list(values["declarations"]).map { text(dict($0)["property"]) }
    let background = text(dict(list(values["declarations"]).first { text(dict($0)["property"]) == "background" })["value"])
    let padding = number(dict(list(values["declarations"]).first { text(dict($0)["property"]) == "padding" })["value"]!)
    let core = Rectangle().fill(swiftColor(text(content["color"]))).frame(width: number(content["width"]!), height: number(content["height"]!))
    let wrapped: AnyView
    if declarations == ["padding", "background"] {
        wrapped = AnyView(core.padding(padding).background(swiftColor(background)))
    } else if declarations == ["background", "padding"] {
        wrapped = AnyView(core.background(swiftColor(background)).padding(padding))
    } else {
        wrapped = AnyView(core)
    }
    return wrapped.offset(x: origin.x, y: origin.y)
}

func paintView(values: [String: Any]) -> some View {
    let depth = dict(values["depth"])
    let paint = dict(values["paint"])
    let names = list(values["children"]).map { text($0) }.sorted { number(depth[$0]!) < number(depth[$1]!) }
    return ZStack(alignment: .topLeading) {
        ForEach(names, id: \.self) { name in
            let box = dict(paint[name])
            Rectangle().fill(swiftColor(text(box["color"])))
                .frame(width: number(box["width"]!), height: number(box["height"]!))
                .offset(x: number(box["x"]!), y: number(box["y"]!))
        }
    }
}

@MainActor func appkitScene(meaning: String, operation: String, fields: [String: Any], fixed: [String: Any], root: NSView, asset: CGImage) throws -> [String: Any] {
    switch meaning {
    case "flow.block":
        if operation != "vertical-stack" { throw CocoaError(.coderInvalidValue) }
        return placeStack(root: root, vertical: true, spacing: number(fields["spacing"]!), fixed: fixed)
    case "layout.axis":
        if operation != "stack-layout" { throw CocoaError(.coderInvalidValue) }
        return placeStack(root: root, vertical: false, spacing: number(fields["spacing"]!), fixed: fixed)
    case "flow.inline":
        if operation != "attributed-text" { throw CocoaError(.coderInvalidValue) }
        return placeText(root: root, fields: fields, fixed: fixed, runs: list(fields["runs"]).map { dict($0) })
    case "text.run":
        if operation != "field-text" { throw CocoaError(.coderInvalidValue) }
        return placeFieldText(root: root, fields: fields, fixed: fixed)
    case "layout.grid":
        if operation != "grid-cells" { throw CocoaError(.coderInvalidValue) }
        return placeGrid(root: root, fields: fields, fixed: fixed)
    case "layout.overlay":
        if operation != "layered-views" { throw CocoaError(.coderInvalidValue) }
        return placeOverlay(root: root, fields: fields, fixed: fixed)
    case "image.fit":
        if operation != "image-content-mode" { throw CocoaError(.coderInvalidValue) }
        return placeImage(root: root, fields: fields, fixed: fixed, asset: asset)
    case "control.edit":
        if operation != "text-field" { throw CocoaError(.coderInvalidValue) }
        return placeField(root: root, fields: fields, fixed: fixed)
    case "control.action":
        if operation != "button" { throw CocoaError(.coderInvalidValue) }
        return placeButton(root: root, fields: fields, fixed: fixed)
    case "list.items":
        if operation != "table-rows" { throw CocoaError(.coderInvalidValue) }
        return placeTable(root: root, fields: fields, fixed: fixed)
    case "scroll.axis":
        if operation != "scroll-container" { throw CocoaError(.coderInvalidValue) }
        return placeScroll(root: root, fields: fields, fixed: fixed)
    case "navigation.destination":
        if operation != "split-items" { throw CocoaError(.coderInvalidValue) }
        return placeDestination(root: root, fields: fields, fixed: fixed)
    case "style.winner":
        if operation != "apply-setter" { throw CocoaError(.coderInvalidValue) }
        return placeWinner(root: root, fields: fields, fixed: fixed)
    case "style.default":
        if operation != "resolve-appearance" { throw CocoaError(.coderInvalidValue) }
        return placeDefault(root: root, fields: fields, fixed: fixed)
    case "length.resolve":
        if operation != "constrain-points" { throw CocoaError(.coderInvalidValue) }
        return placeLength(root: root, fields: fields, fixed: fixed)
    case "paint.order":
        if operation != "order-subviews" { throw CocoaError(.coderInvalidValue) }
        return placePaint(root: root, fields: fields, fixed: fixed)
    default:
        throw CocoaError(.coderInvalidValue)
    }
}

func placeStack(root: NSView, vertical: Bool, spacing: Double, fixed: [String: Any]) -> [String: Any] {
    let stack = NSStackView()
    stack.orientation = vertical ? .vertical : .horizontal
    // Horizontal alignment is the cross-axis. .leading is valid for a vertical stack only.
    stack.alignment = vertical ? .leading : .top
    stack.distribution = .gravityAreas
    stack.spacing = spacing
    stack.edgeInsets = NSEdgeInsets()
    stack.setHuggingPriority(.required, for: .horizontal)
    stack.setHuggingPriority(.required, for: .vertical)
    let children = list(fixed["children"]).map { dict($0) }
    var views: [ColorView] = []
    for child in children {
        let view = ColorView(color: kitColor(text(child["color"])), size: NSSize(width: number(child["width"]!), height: number(child["height"]!)))
        pin(view)
        stack.addArrangedSubview(view)
        views.append(view)
    }
    let origin = point(dict(fixed["origin"]))
    stack.frame.size = stack.fittingSize
    stack.frame.origin = origin
    root.addSubview(stack)
    stack.layoutSubtreeIfNeeded()
    let frames = views.map { rectDict($0.convert($0.bounds, to: root)) }
    return ["backend": "NSStackView", "stackFlipped": stack.isFlipped, "frames": frames, "stackFrame": rectDict(stack.frame)]
}

func placeText(root: NSView, fields: [String: Any], fixed: [String: Any], runs: [[String: Any]]) -> [String: Any] {
    let origin = point(dict(fixed["origin"]))
    let direction = text(fields["direction"])
    let view = TextDraw(frame: root.bounds, runs: runs, origin: origin, direction: direction)
    root.addSubview(view)
    return ["backend": "NSAttributedString.draw", "origin": ["x": origin.x, "y": origin.y], "direction": direction, "loss": "draw(at:) uses the baseline; SwiftUI top-aligns the line box"]
}

class TextDraw: NSView {
    let runs: [[String: Any]]
    let origin: CGPoint
    let direction: String
    init(frame: NSRect, runs: [[String: Any]], origin: CGPoint, direction: String) {
        self.runs = runs
        self.origin = origin
        self.direction = direction
        super.init(frame: frame)
    }
    required init?(coder: NSCoder) { nil }
    override var isFlipped: Bool { true }
    override func draw(_ dirtyRect: NSRect) {
        let style = NSMutableParagraphStyle()
        style.baseWritingDirection = direction == "rtl" ? .rightToLeft : .leftToRight
        let string = NSMutableAttributedString()
        for run in runs {
            var attributes: [NSAttributedString.Key: Any] = [
                .font: NSFont(name: "Helvetica", size: 21)!,
                .foregroundColor: kitColor(text(run["color"])),
                .paragraphStyle: style,
            ]
            if direction == "rtl" { attributes[.writingDirection] = [NSWritingDirection.rightToLeft.rawValue] }
            string.append(NSAttributedString(string: text(run["text"]), attributes: attributes))
        }
        string.draw(at: origin)
    }
}

func placeGrid(root: NSView, fields: [String: Any], fixed: [String: Any]) -> [String: Any] {
    let tracks = list(fields["tracks"]).map { number($0) }
    let spans = list(fields["spans"]).map { Int(number($0)) }
    let colors = list(fixed["colors"]).map { text($0) }
    let gap = number(fixed["gap"]!)
    let rowHeight = number(fixed["rowHeight"]!)
    let origin = point(dict(fixed["origin"]))
    let span = spans.count > 2 ? spans[2] : 1
    let grid = NSGridView(numberOfColumns: 2, rows: 2)
    grid.translatesAutoresizingMaskIntoConstraints = true
    grid.xPlacement = .fill
    grid.yPlacement = .fill
    grid.columnSpacing = gap
    grid.rowSpacing = gap
    grid.column(at: 0).width = tracks[0]
    grid.column(at: 1).width = tracks[1]
    grid.row(at: 0).height = rowHeight
    grid.row(at: 1).height = rowHeight
    grid.cell(atColumnIndex: 0, rowIndex: 0).contentView = ColorView(color: kitColor(colors[0]), size: NSSize(width: tracks[0], height: rowHeight))
    grid.cell(atColumnIndex: 1, rowIndex: 0).contentView = ColorView(color: kitColor(colors[1]), size: NSSize(width: tracks[1], height: rowHeight))
    let spanWidth = span == 2 ? tracks[0] + gap + tracks[1] : tracks[0]
    grid.cell(atColumnIndex: 0, rowIndex: 1).contentView = ColorView(color: kitColor(colors[2]), size: NSSize(width: spanWidth, height: rowHeight))
    if span == 2 {
        grid.mergeCells(inHorizontalRange: NSRange(location: 0, length: 2), verticalRange: NSRange(location: 1, length: 1))
    }
    grid.frame = NSRect(origin: origin, size: grid.fittingSize)
    root.addSubview(grid)
    grid.layoutSubtreeIfNeeded()
    let cells = (0..<2).flatMap { row in
        (0..<2).compactMap { column -> [String: Any]? in
            guard let content = grid.cell(atColumnIndex: column, rowIndex: row).contentView else { return nil }
            return ["column": column, "row": row, "frame": rectDict(content.convert(content.bounds, to: root))]
        }
    }
    return ["backend": "NSGridView", "gridFlipped": grid.isFlipped, "cells": cells, "gridFrame": rectDict(grid.frame)]
}

func placeOverlay(root: NSView, fields: [String: Any], fixed: [String: Any]) -> [String: Any] {
    let offsets = dict(fields["offsets"])
    let parentOffset = point(dict(offsets["parent"]))
    let childOffset = point(dict(offsets["child"]))
    let parent = dict(fixed["parent"])
    let child = dict(fixed["child"])
    let parentView = ColorView(color: kitColor(text(parent["color"])), size: NSSize(width: number(parent["width"]!), height: number(parent["height"]!)))
    parentView.frame.origin = parentOffset
    parentView.clipsChildren = text(fields["childClip"]) == "bounds"
    let childView = ColorView(color: kitColor(text(child["color"])), size: NSSize(width: number(child["width"]!), height: number(child["height"]!)))
    childView.frame.origin = childOffset
    parentView.addSubview(childView)
    root.addSubview(parentView)
    return [
        "backend": "NSView subviews",
        "childClip": text(fields["childClip"]),
        "parent": rectDict(parentView.convert(parentView.bounds, to: root)),
        "child": rectDict(childView.convert(childView.bounds, to: root)),
    ]
}

func placeFieldText(root: NSView, fields: [String: Any], fixed: [String: Any]) -> [String: Any] {
    let origin = point(dict(fixed["origin"]))
    let field = NSTextField(labelWithString: text(fields["text"]))
    field.font = NSFont(name: "Helvetica", size: 21)
    field.textColor = kitColor(text(fixed["color"]))
    field.alignment = .left
    field.frame = NSRect(x: origin.x, y: origin.y, width: 220, height: 32)
    root.addSubview(field)
    return [
        "backend": "NSTextField.stringValue",
        "stringValue": field.stringValue,
        "frame": rectDict(field.frame),
        "loss": "Field cell insets and baseline are not the SwiftUI line box",
    ]
}

func placeImage(root: NSView, fields: [String: Any], fixed: [String: Any], asset: CGImage) -> [String: Any] {
    let box = frameOf(dict(fixed["box"]))
    let intrinsic = dict(fields["intrinsicSize"])
    let fit = text(fields["fit"])
    let image = NSImage(cgImage: asset, size: NSSize(width: number(intrinsic["width"]!), height: number(intrinsic["height"]!)))
    let view = NSImageView(frame: box)
    view.image = image
    view.imageScaling = fit == "fill" ? .scaleAxesIndependently : .scaleNone
    view.imageAlignment = .alignTopLeft
    view.imageFrameStyle = .none
    view.animates = false
    root.addSubview(view)
    return [
        "backend": "NSImageView.imageScaling",
        "imageScaling": fit == "fill" ? "scaleAxesIndependently" : "scaleNone",
        "frame": rectDict(view.frame),
        "unsupported": "NSImageView.imageScaling has no aspect-fill crop. scaleAxesIndependently stretches.",
    ]
}

func placeField(root: NSView, fields: [String: Any], fixed: [String: Any]) -> [String: Any] {
    let field = NSTextField(string: text(fields["value"]))
    field.placeholderString = text(fields["hint"])
    field.isEditable = true
    field.isBezeled = true
    field.isEnabled = fields["enabled"] as! Bool
    field.font = NSFont(name: "Helvetica", size: number(fixed["fontSize"]!))
    field.frame = frameOf(dict(fixed["frame"]))
    root.addSubview(field)
    return [
        "backend": "NSTextField",
        "stringValue": field.stringValue,
        "placeholder": field.placeholderString ?? "",
        "enabled": field.isEnabled,
        "frame": rectDict(field.frame),
        "unverified": "IME and focus ring were not exercised",
    ]
}

func placeButton(root: NSView, fields: [String: Any], fixed: [String: Any]) -> [String: Any] {
    let button = NSButton(title: text(fields["label"]), target: nil, action: nil)
    button.bezelStyle = .rounded
    button.isEnabled = fields["enabled"] as! Bool
    button.frame = frameOf(dict(fixed["frame"]))
    root.addSubview(button)
    return [
        "backend": "NSButton",
        "title": button.title,
        "enabled": button.isEnabled,
        "actionInvoked": false,
        "frame": rectDict(button.frame),
        "unverified": "The action was not sent. Offscreen cell drawing produced an empty bitmap in the preflight.",
    ]
}

final class RowSource: NSObject, NSTableViewDataSource, NSTableViewDelegate {
    let items: [[String: Any]]
    let rowHeight: Double
    init(items: [[String: Any]], rowHeight: Double) {
        self.items = items
        self.rowHeight = rowHeight
    }
    func numberOfRows(in tableView: NSTableView) -> Int { items.count }
    func tableView(_ tableView: NSTableView, viewFor tableColumn: NSTableColumn?, row: Int) -> NSView? {
        let item = items[row]
        return ColorView(color: kitColor(text(item["color"])), size: NSSize(width: tableView.bounds.width, height: rowHeight))
    }
}

func placeTable(root: NSView, fields: [String: Any], fixed: [String: Any]) -> [String: Any] {
    let frame = frameOf(dict(fixed["frame"]))
    let rowHeight = number(fixed["rowHeight"]!)
    let items = list(fields["items"]).map { dict($0) }
    let scroll = NSScrollView(frame: frame)
    scroll.hasVerticalScroller = false
    scroll.hasHorizontalScroller = false
    scroll.drawsBackground = false
    scroll.borderType = .noBorder
    let table = NSTableView(frame: NSRect(origin: .zero, size: frame.size))
    let column = NSTableColumn(identifier: NSUserInterfaceItemIdentifier("items"))
    column.width = frame.width
    table.addTableColumn(column)
    table.headerView = nil
    table.rowHeight = rowHeight
    table.intercellSpacing = NSSize(width: 0, height: 0)
    table.backgroundColor = .white
    let source = RowSource(items: items, rowHeight: rowHeight)
    table.dataSource = source
    table.delegate = source
    scroll.documentView = table
    root.addSubview(scroll)
    table.reloadData()
    table.layoutSubtreeIfNeeded()
    var rects: [[String: Any]] = []
    for row in 0..<table.numberOfRows {
        let rowRect = table.rect(ofRow: row)
        rects.append(["key": text(items[row]["key"]), "rect": rectDict(rowRect)])
        let swatch = ColorView(color: kitColor(text(items[row]["color"])), size: rowRect.size)
        swatch.frame = rowRect.offsetBy(dx: frame.minX, dy: frame.minY)
        root.addSubview(swatch)
    }
    objc_setAssociatedObject(table, "source", source, .OBJC_ASSOCIATION_RETAIN)
    return [
        "backend": "NSTableView.rect(ofRow:) with delegate colors composited at those rects",
        "keys": fields["keys"] as Any,
        "rowRects": rects,
        "unverified": "Cell reuse and key identity across mutation are not visible. The table view itself did not draw offscreen in the preflight.",
    ]
}

func placeScroll(root: NSView, fields: [String: Any], fixed: [String: Any]) -> [String: Any] {
    let frame = frameOf(dict(fixed["frame"]))
    let content = dict(fields["content"])
    let offset = dict(fields["offset"])
    let documentFlipped = (fixed["appkitFlipped"] as? Bool) ?? true
    let scroll = NSScrollView(frame: frame)
    scroll.drawsBackground = false
    scroll.hasVerticalScroller = false
    scroll.hasHorizontalScroller = false
    scroll.borderType = .noBorder
    scroll.automaticallyAdjustsContentInsets = false
    scroll.contentInsets = NSEdgeInsets()
    let document = RootView(frame: NSRect(x: 0, y: 0, width: number(content["width"]!), height: number(content["height"]!)), flipped: documentFlipped)
    for band in list(fixed["bands"]) {
        let item = dict(band)
        let swatch = ColorView(color: kitColor(text(item["color"])), size: NSSize(width: number(content["width"]!), height: number(item["height"]!)))
        swatch.frame.origin = NSPoint(x: 0, y: number(item["y"]!))
        document.addSubview(swatch)
    }
    scroll.documentView = document
    scroll.contentView.scroll(to: NSPoint(x: number(offset["x"]!), y: number(offset["y"]!)))
    scroll.reflectScrolledClipView(scroll.contentView)
    root.addSubview(scroll)
    return [
        "backend": "NSScrollView",
        "documentFlipped": document.isFlipped,
        "clipFlipped": scroll.contentView.isFlipped,
        "visible": rectDict(scroll.contentView.bounds),
        "scroller": "hidden",
        "unverified": "Safe area and scroller chrome were not drawn",
    ]
}

func placeDestination(root: NSView, fields: [String: Any], fixed: [String: Any]) -> [String: Any] {
    let destination = text(fields["destination"])
    let chosen = dict(dict(fixed["destinations"])[destination])
    let splitFrame = dict(fixed["split"])
    let sidebarWidth = number(splitFrame["sidebar"]!)
    let detailWidth = number(splitFrame["detail"]!)
    let height = number(splitFrame["height"]!)
    let split = NSSplitViewController()
    let sidebar = NSViewController()
    let sidebarView = RootView(frame: NSRect(x: 0, y: 0, width: sidebarWidth, height: height), flipped: true)
    for (index, name) in ["detail", "other"].enumerated() {
        let label = NSTextField(labelWithString: name)
        label.frame = NSRect(x: 8, y: 12 + CGFloat(index) * 28, width: sidebarWidth - 16, height: 22)
        label.font = NSFont(name: "Helvetica", size: 13)
        if name == destination { label.textColor = kitColor(text(chosen["color"])) }
        sidebarView.addSubview(label)
    }
    sidebar.view = sidebarView
    sidebar.representedObject = destination
    let detail = NSViewController()
    let detailView = RootView(frame: NSRect(x: 0, y: 0, width: detailWidth, height: height), flipped: true)
    let title = NSTextField(labelWithString: text(chosen["title"]))
    title.frame = NSRect(x: 12, y: 12, width: detailWidth - 24, height: 22)
    title.font = NSFont(name: "Helvetica", size: 17)
    let plate = ColorView(color: kitColor(text(chosen["color"])), size: NSSize(width: 100, height: 40))
    plate.frame.origin = NSPoint(x: 12, y: 40)
    detailView.addSubview(title)
    detailView.addSubview(plate)
    detail.view = detailView
    detail.representedObject = destination
    let sidebarItem = NSSplitViewItem(sidebarWithViewController: sidebar)
    sidebarItem.minimumThickness = sidebarWidth
    sidebarItem.canCollapse = false
    split.addSplitViewItem(sidebarItem)
    split.addSplitViewItem(NSSplitViewItem(viewController: detail))
    split.view.frame = NSRect(x: number(splitFrame["x"]!), y: number(splitFrame["y"]!), width: sidebarWidth + detailWidth, height: height)
    root.addSubview(split.view)
    objc_setAssociatedObject(split.view, &splitRetainKey, split, .OBJC_ASSOCIATION_RETAIN)
    return [
        "backend": "NSSplitViewController",
        "selection": destination,
        "detailRepresentedObject": text(detail.representedObject as? String),
        "splitItemCount": split.splitViewItems.count,
        "argumentsApplied": false,
        "arguments": fields["arguments"] as Any,
        "navigationEvidence": "simulated static selection",
        "navigationHistory": "not captured",
        "windowCompositor": "not used",
        "unsupported": "No bound path and no route-argument object. Selection was set on the detail controller; a click was not sent. This is not navigation history and not an NSWindow compositor.",
    ]
}

private var splitRetainKey: UInt8 = 0

func placeWinner(root: NSView, fields: [String: Any], fixed: [String: Any]) -> [String: Any] {
    let content = dict(fixed["content"])
    var fill = kitColor(text(content["color"]))
    var last = "content"
    for declaration in list(fields["declarations"]) {
        let item = dict(declaration)
        last = text(item["property"])
        if last == "background" { fill = kitColor(text(item["value"])) }
        if last == "padding" { fill = kitColor(text(content["color"])) }
    }
    let view = ColorView(color: fill, size: NSSize(width: number(content["width"]!), height: number(content["height"]!)))
    view.frame.origin = point(dict(fixed["origin"]))
    root.addSubview(view)
    return [
        "backend": "NSView last property setter",
        "lastSetter": last,
        "frame": rectDict(view.frame),
        "unsupported": "A setter does not wrap the previous modifier. Padding does not grow the view.",
    ]
}

func placeDefault(root: NSView, fields: [String: Any], fixed: [String: Any]) -> [String: Any] {
    let rect = frameOf(dict(fixed["rect"]))
    let color = text(fields["policy"]) == "inherit" ? text(fields["inheritedValue"]) : text(fixed["initialValue"])
    let swatch = ColorView(color: kitColor(color), size: rect.size)
    swatch.frame.origin = rect.origin
    root.addSubview(swatch)
    return [
        "backend": "resolved plan color",
        "policy": text(fields["policy"]),
        "painted": color,
        "unsupported": "NSAppearance does not carry this color. The replay paints the resolved neutral value.",
    ]
}

func placeLength(root: NSView, fields: [String: Any], fixed: [String: Any]) -> [String: Any] {
    let parentFixed = dict(fixed["parent"])
    let childFixed = dict(fixed["child"])
    let parent = ColorView(color: kitColor(text(parentFixed["color"])), size: NSSize(width: number(parentFixed["width"]!), height: number(parentFixed["height"]!)))
    parent.frame.origin = point(parentFixed)
    let unit = text(fields["unit"])
    let value = number(fields["value"]!)
    if unit != "pt" {
        root.addSubview(parent)
        return [
            "backend": "unresolved",
            "unit": unit,
            "unsupported": "NSLayoutConstraint.constant is points. A multiplier was not used as a percentage.",
            "reference": text(fields["reference"]),
            "formulaWidth": NSNull(),
        ]
    }
    let child = ColorView(color: kitColor(text(childFixed["color"])), size: NSSize(width: 1, height: number(childFixed["height"]!)))
    child.translatesAutoresizingMaskIntoConstraints = false
    parent.addSubview(child)
    let width = child.widthAnchor.constraint(equalToConstant: value)
    width.isActive = true
    child.heightAnchor.constraint(equalToConstant: number(childFixed["height"]!)).isActive = true
    child.leadingAnchor.constraint(equalTo: parent.leadingAnchor).isActive = true
    child.topAnchor.constraint(equalTo: parent.topAnchor).isActive = true
    root.addSubview(parent)
    parent.layoutSubtreeIfNeeded()
    if child.frame.width < 1 {
        let window = NSWindow(contentRect: root.frame, styleMask: [.borderless], backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
        window.contentView = root
        parent.layoutSubtreeIfNeeded()
        objc_setAssociatedObject(root, &splitRetainKey, window, .OBJC_ASSOCIATION_RETAIN)
    }
    let formula = resolveLength(value: value, unit: unit, parentWidth: number(parentFixed["width"]!))
    return [
        "backend": "NSLayoutConstraint",
        "unit": unit,
        "constraintFrame": rectDict(child.convert(child.bounds, to: root)),
        "formulaWidth": formula,
        "reference": text(fields["reference"]),
    ]
}

func placePaint(root: NSView, fields: [String: Any], fixed: [String: Any]) -> [String: Any] {
    let depth = dict(fields["depth"])
    let names = list(fields["children"]).map { text($0) }.sorted { number(depth[$0]!) < number(depth[$1]!) }
    var frames: [[String: Any]] = []
    for name in names {
        let box = dict(fixed[name])
        let view = ColorView(color: kitColor(text(box["color"])), size: NSSize(width: number(box["width"]!), height: number(box["height"]!)))
        view.frame.origin = point(box)
        root.addSubview(view)
        frames.append(["name": name, "depth": number(depth[name]!), "frame": rectDict(view.frame)])
    }
    return ["backend": "subview order", "order": frames, "unused": "CALayer.zPosition was not applied"]
}
