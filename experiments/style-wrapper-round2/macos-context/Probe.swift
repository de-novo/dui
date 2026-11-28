import AppKit
import CryptoKit
import SwiftUI
import UniformTypeIdentifiers

// SwiftUI reads sourceDeclaration.values. AppKit reads plan.fields plus fixed
// geometry the registry dropped. Bitmaps are ImageRenderer and an owned
// NSView context. No window is ordered.

struct ProbeError: Error, CustomStringConvertible {
    var description: String
    init(_ description: String) { self.description = description }
}

@main struct Probe {
    @MainActor static func main() throws {
        if architecture() != "arm64" { throw ProbeError("refusing \(architecture())") }
        let app = NSApplication.shared
        let accessory = app.setActivationPolicy(.accessory)
        if !accessory || app.isActive { throw ProbeError("activation policy accessory=\(accessory) active=\(app.isActive)") }
        let directory = URL(fileURLWithPath: CommandLine.arguments[1], isDirectory: true)
        let document = try JSONSerialization.jsonObject(with: Data(contentsOf: directory.appendingPathComponent("plan.json"))) as! [String: Any]
        let meanings = (document["scope"] as! [String: Any])["meanings"] as! [String]
        if meanings != ["style.default", "length.resolve"] { throw ProbeError("scope \(meanings)") }
        let cases = document["cases"] as! [[String: Any]]
        var records: [[String: Any]] = []
        for item in cases {
            for viewport in document["viewports"] as! [[String: Any]] {
                let size = CGSize(width: number(viewport["width"]!), height: number(viewport["height"]!))
                for pass in ["a", "b"] {
                    let meaning = item["meaning"] as! String
                    let id = item["id"] as! String
                    fputs("capture \(meaning) \(id) \(Int(size.width)) \(pass)\n", stderr)
                    fflush(stderr)
                    records.append(try capture(item: item, directory: directory, size: size, pass: pass))
                }
            }
        }
        let output: [String: Any] = [
            "host": [
                "arch": architecture(),
                "brand": brand(),
                "backingScaleFactor": NSScreen.main.map { Double($0.backingScaleFactor) } ?? -1,
                "locale": Locale.current.identifier,
                "appearance": "NSAppearance.aqua is set and is not the ink carrier",
                "activationPolicy": "accessory",
                "appActive": false,
                "renderScale": 1,
                "windowCreated": false,
                "simulator": "not started",
                "boat": "not used",
                "referenceInput": "sourceDeclaration.values",
                "candidateInput": "plan.fields",
                "bitmap": "SwiftUI.ImageRenderer and owned NSView CGContext",
            ],
            "renders": records,
        ]
        try JSONSerialization.data(withJSONObject: output, options: [.prettyPrinted, .sortedKeys]).write(to: directory.appendingPathComponent("renders.json"))
        fputs("renders \(records.count)\n", stdout)
    }
}

@MainActor func capture(item: [String: Any], directory: URL, size: CGSize, pass: String) throws -> [String: Any] {
    let meaning = item["meaning"] as! String
    let id = item["id"] as! String
    let source = dict(item["sourceDeclaration"])
    let sourceValues = dict(source["values"])
    let sourceOperation = text(source["operation"])
    let plan = dict(item["plan"])
    let planFields = dict(plan["fields"])
    let operation = text(plan["operation"])
    let fixed = dict(item["fixed"])
    let unresolved = item["unresolved"] as? [String: Any]
    let trace = Trace()
    let scene = try swiftScene(meaning: meaning, operation: sourceOperation, values: sourceValues, viewport: size, trace: trace)
    let reference = try renderSwiftUI(scene, size: size, trace: trace)
    try checkSwift(meaning: meaning, values: sourceValues, trace: trace)
    let replay = try renderAppKit(size: size) { root in
        try appkitScene(meaning: meaning, operation: operation, fields: planFields, fixed: fixed, unresolved: unresolved, root: root)
    }
    let stem = "\(meaning)-\(id)-\(Int(size.width))-\(pass)"
    try reference.png.write(to: directory.appendingPathComponent("swiftui-\(stem).png"))
    try replay.png.write(to: directory.appendingPathComponent("appkit-\(stem).png"))
    return [
        "meaning": meaning,
        "id": id,
        "width": size.width,
        "height": size.height,
        "scale": 1,
        "pass": pass,
        "sourceOperation": sourceOperation,
        "planOperation": operation,
        "referenceInput": "sourceDeclaration.values",
        "candidateInput": "plan.fields",
        "swiftui": reference.meta,
        "appkit": replay.meta,
        "swiftuiSha256": sha256Hex(reference.png),
        "appkitSha256": sha256Hex(replay.png),
    ]
}

func checkSwift(meaning: String, values: [String: Any], trace: Trace) throws {
    if meaning == "style.default" {
        for name in ["inherited", "sibling", "nested-child"] {
            if trace.reads[name] != "ProbeInkKey" { throw ProbeError("\(name) did not read ProbeInkKey") }
        }
        let supplied = text(values["policy"]) == "inherit"
        if trace.suppliedParent != supplied { throw ProbeError("parent environment \(trace.suppliedParent) for \(text(values["policy"]))") }
    }
    if meaning == "length.resolve" {
        let parent = dict(values["parent"])
        let parentWidth = number(parent["width"]!)
        if text(values["unit"]) == "multiplier" {
            guard let proposed = trace.proposed as? Double else { throw ProbeError("GeometryReader did not report a proposal") }
            if abs(proposed - parentWidth) > 0.01 { throw ProbeError("proposal \(proposed) is not parent width \(parentWidth)") }
            if abs((trace.resolved as? Double ?? -1) - proposed * number(values["value"]!)) > 0.01 {
                throw ProbeError("GeometryReader width is not the parent proposal times the multiplier")
            }
        }
    }
}

struct Rendered { var png: Data; var meta: [String: Any] }

final class Trace: @unchecked Sendable {
    var probe = "unread"
    var proposed: Any = "not-read"
    var resolved: Any = "not-read"
    var reads: [String: String] = [:]
    var suppliedParent = false
}

func number(_ value: Any) -> Double { (value as! NSNumber).doubleValue }
func text(_ value: Any?) -> String { value as? String ?? "" }
func dict(_ value: Any?) -> [String: Any] { value as? [String: Any] ?? [:] }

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

func hexColor(_ color: NSColor) -> String {
    let rgb = color.usingColorSpace(.sRGB) ?? color
    return String(format: "#%02x%02x%02x", Int((rgb.redComponent * 255).rounded()), Int((rgb.greenComponent * 255).rounded()), Int((rgb.blueComponent * 255).rounded()))
}

func rectDict(_ rect: CGRect) -> [String: Double] {
    ["x": Double(rect.minX), "y": Double(rect.minY), "width": Double(rect.width), "height": Double(rect.height)]
}

func sha256Hex(_ data: Data) -> String { SHA256.hash(data: data).map { String(format: "%02x", $0) }.joined() }

func architecture() -> String {
    var system = utsname()
    uname(&system)
    return withUnsafePointer(to: &system.machine) { $0.withMemoryRebound(to: CChar.self, capacity: 1) { String(cString: $0) } }
}

func brand() -> String {
    var size = 0
    sysctlbyname("machdep.cpu.brand_string", nil, &size, nil, 0)
    var bytes = [CChar](repeating: 0, count: size)
    sysctlbyname("machdep.cpu.brand_string", &bytes, &size, nil, 0)
    return String(cString: bytes)
}

func pngData(_ image: CGImage) throws -> Data {
    let data = NSMutableData()
    guard let destination = CGImageDestinationCreateWithData(data, UTType.png.identifier as CFString, 1, nil) else { throw ProbeError("png") }
    CGImageDestinationAddImage(destination, image, nil)
    if !CGImageDestinationFinalize(destination) { throw ProbeError("png finalize") }
    return data as Data
}

struct ProbeInkKey: EnvironmentKey {
    static let defaultValue = Color(.sRGB, red: 17.0 / 255, green: 17.0 / 255, blue: 17.0 / 255, opacity: 1)
}

extension EnvironmentValues {
    var probeInk: Color {
        get { self[ProbeInkKey.self] }
        set { self[ProbeInkKey.self] = newValue }
    }
}

struct Swatch: View {
    var name: String
    var width: Double
    var height: Double
    var sink: Trace
    @Environment(\.probeInk) private var ink
    var body: some View {
        let _ = { sink.reads[name] = "ProbeInkKey" }()
        Rectangle().fill(ink).frame(width: width, height: height)
    }
}

struct MultiplierBox: View {
    var parentWidth: Double
    var parentHeight: Double
    var childHeight: Double
    var multiplier: Double
    var paper: Color
    var ink: Color
    var sink: Trace
    var body: some View {
        Rectangle().fill(paper)
            .frame(width: parentWidth, height: parentHeight, alignment: .topLeading)
            .overlay(alignment: .topLeading) {
                GeometryReader { proxy in
                    let resolved = proxy.size.width * multiplier
                    let _ = {
                        sink.probe = "GeometryReader"
                        sink.proposed = Double(proxy.size.width)
                        sink.resolved = Double(resolved)
                    }()
                    Rectangle().fill(ink)
                        .frame(width: resolved, height: childHeight, alignment: .topLeading)
                        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
                }
            }
    }
}

struct PointBox: View {
    var parentWidth: Double
    var parentHeight: Double
    var childHeight: Double
    var points: Double
    var paper: Color
    var ink: Color
    var sink: Trace
    var body: some View {
        let _ = {
            sink.probe = "frame-points"
            sink.proposed = "not-read"
            sink.resolved = points
        }()
        ZStack(alignment: .topLeading) {
            Rectangle().fill(paper).frame(width: parentWidth, height: parentHeight)
            Rectangle().fill(ink).frame(width: points, height: childHeight)
        }
    }
}

struct UnresolvedBox: View {
    var parentWidth: Double
    var parentHeight: Double
    var paper: Color
    var sink: Trace
    var body: some View {
        let _ = {
            sink.probe = "unresolved"
            sink.proposed = "not-read"
            sink.resolved = "not-drawn"
        }()
        Rectangle().fill(paper).frame(width: parentWidth, height: parentHeight)
    }
}

func place(_ values: [String: Any], _ index: Int) -> CGPoint {
    let origin = dict(values["origin"])
    let swatch = dict(values["swatch"])
    let step = number(swatch["width"]!) + number(values["gap"]!)
    return CGPoint(x: number(origin["x"]!) + Double(index) * step, y: number(origin["y"]!))
}

@MainActor func swiftScene(meaning: String, operation: String, values: [String: Any], viewport: CGSize, trace: Trace) throws -> AnyView {
    switch meaning {
    case "style.default":
        if operation != "EnvironmentValues" { throw ProbeError(operation) }
        if text(values["initialInk"]) != "#111111" { throw ProbeError("initial ink is not the environment default") }
        let swatch = dict(values["swatch"])
        let width = number(swatch["width"]!)
        let height = number(swatch["height"]!)
        let inheritedAt = place(values, 0)
        let siblingAt = place(values, 1)
        let nestedAt = place(values, 2)
        let tree = ZStack(alignment: .topLeading) {
            Swatch(name: "inherited", width: width, height: height, sink: trace).offset(x: inheritedAt.x, y: inheritedAt.y)
            Swatch(name: "sibling", width: width, height: height, sink: trace)
                .environment(\.probeInk, swiftColor(text(values["explicitSibling"])))
                .offset(x: siblingAt.x, y: siblingAt.y)
            ZStack(alignment: .topLeading) {
                Swatch(name: "nested-child", width: width, height: height, sink: trace)
            }
            .environment(\.probeInk, swiftColor(text(values["nestedOverride"])))
            .offset(x: nestedAt.x, y: nestedAt.y)
        }
        if text(values["policy"]) == "inherit" {
            trace.suppliedParent = true
            return AnyView(tree.environment(\.probeInk, swiftColor(text(values["inheritedValue"]))))
        }
        if text(values["policy"]) == "initial" {
            trace.suppliedParent = false
            return AnyView(tree)
        }
        throw ProbeError("policy \(text(values["policy"]))")
    case "length.resolve":
        if operation != "View.frame" { throw ProbeError(operation) }
        let parent = dict(values["parent"])
        let child = dict(values["child"])
        let unit = text(values["unit"])
        let reference = text(values["reference"])
        let box = AnyView(lengthBox(values: values, parent: parent, child: child, unit: unit, reference: reference, trace: trace))
        return AnyView(box.offset(x: number(parent["x"]!), y: number(parent["y"]!)))
    default:
        throw ProbeError(meaning)
    }
}

func lengthBox(values: [String: Any], parent: [String: Any], child: [String: Any], unit: String, reference: String, trace: Trace) -> AnyView {
    let parentWidth = number(parent["width"]!)
    let parentHeight = number(parent["height"]!)
    let childHeight = number(child["height"]!)
    let paper = swiftColor(text(parent["color"]))
    let ink = swiftColor(text(child["color"]))
    if unit == "multiplier" && reference == "parent.widthAnchor" {
        return AnyView(MultiplierBox(parentWidth: parentWidth, parentHeight: parentHeight, childHeight: childHeight, multiplier: number(values["value"]!), paper: paper, ink: ink, sink: trace))
    }
    if unit == "pt" {
        return AnyView(PointBox(parentWidth: parentWidth, parentHeight: parentHeight, childHeight: childHeight, points: number(values["value"]!), paper: paper, ink: ink, sink: trace))
    }
    return AnyView(UnresolvedBox(parentWidth: parentWidth, parentHeight: parentHeight, paper: paper, sink: trace))
}

@MainActor func renderSwiftUI(_ view: AnyView, size: CGSize, trace: Trace) throws -> Rendered {
    let content = view
        .frame(width: size.width, height: size.height, alignment: .topLeading)
        .background(Color.white)
        .environment(\.colorScheme, .light)
    let renderer = ImageRenderer(content: content)
    renderer.scale = 1
    renderer.isOpaque = true
    renderer.proposedSize = ProposedViewSize(width: size.width, height: size.height)
    guard let image = renderer.cgImage else { throw ProbeError("ImageRenderer") }
    if image.width != Int(size.width) || image.height != Int(size.height) {
        throw ProbeError("swift bitmap \(image.width)x\(image.height)")
    }
    return Rendered(png: try pngData(image), meta: [
        "backend": "SwiftUI.ImageRenderer",
        "input": "sourceDeclaration.values",
        "probe": trace.probe,
        "proposed": trace.proposed,
        "resolved": trace.resolved,
        "reads": trace.reads,
        "suppliedParent": trace.suppliedParent,
        "scale": 1,
        "pixelWidth": image.width,
        "pixelHeight": image.height,
    ])
}

class RootView: NSView {
    var nodeName = ""
    override var isFlipped: Bool { true }
    override func draw(_ dirtyRect: NSRect) {
        NSColor.white.setFill()
        bounds.fill()
    }
}

class FillView: NSView {
    let fill: NSColor
    init(color: NSColor) {
        self.fill = color
        super.init(frame: .zero)
    }
    required init?(coder: NSCoder) { nil }
    override var isFlipped: Bool { true }
    override var intrinsicContentSize: NSSize { NSSize(width: NSView.noIntrinsicMetric, height: NSView.noIntrinsicMetric) }
    override func draw(_ dirtyRect: NSRect) {
        fill.setFill()
        bounds.fill()
    }
}

class InkNode: NSView {
    var nodeName = ""
    var declaredInk: NSColor?
    var declaredFrom = "none"
    var paints = false
    var fallback = kitColor("#111111")
    override var isFlipped: Bool { true }
    override func draw(_ dirtyRect: NSRect) {
        guard paints else { return }
        kitColor(resolve(self).color).setFill()
        bounds.fill()
    }
}

struct Resolution { var chain: [String]; var supplier: String; var color: String; var declaredFrom: String }

func resolve(_ view: NSView) -> Resolution {
    var chain: [String] = []
    var cursor: NSView? = view
    while let current = cursor {
        let name = (current as? InkNode)?.nodeName ?? (current as? RootView)?.nodeName ?? "unnamed"
        chain.append(name)
        if let node = current as? InkNode, let declared = node.declaredInk {
            return Resolution(chain: chain, supplier: name, color: hexColor(declared), declaredFrom: node.declaredFrom)
        }
        cursor = current.superview
    }
    let fallback = (view as? InkNode)?.fallback ?? kitColor("#111111")
    return Resolution(chain: chain + ["initial"], supplier: "initial", color: hexColor(fallback), declaredFrom: "fixed.initialInk")
}

@MainActor func renderAppKit(size: CGSize, build: (NSView) throws -> [String: Any]) throws -> Rendered {
    let root = RootView(frame: NSRect(origin: .zero, size: size))
    root.nodeName = "viewport"
    root.appearance = NSAppearance(named: .aqua)
    let info = try build(root)
    root.layoutSubtreeIfNeeded()
    let pixelsWide = Int(size.width)
    let pixelsHigh = Int(size.height)
    let context = CGContext(
        data: nil, width: pixelsWide, height: pixelsHigh, bitsPerComponent: 8, bytesPerRow: 0,
        space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    context.interpolationQuality = .none
    context.setFillColor(CGColor(srgbRed: 1, green: 1, blue: 1, alpha: 1))
    context.fill(CGRect(x: 0, y: 0, width: size.width, height: size.height))
    context.translateBy(x: 0, y: size.height)
    context.scaleBy(x: 1, y: -1)
    drawTree(root, context)
    guard let image = context.makeImage() else { throw ProbeError("appkit bitmap") }
    if image.width != pixelsWide || image.height != pixelsHigh { throw ProbeError("appkit bitmap size") }
    var meta = info
    meta["input"] = "plan.fields"
    meta["bitmapPath"] = "owned NSView CGContext"
    meta["windowCreated"] = false
    meta["windowOrdered"] = false
    meta["appearanceCarrier"] = false
    meta["scale"] = 1
    meta["pixelWidth"] = image.width
    meta["pixelHeight"] = image.height
    return Rendered(png: try pngData(image), meta: meta)
}

func drawTree(_ view: NSView, _ context: CGContext) {
    context.saveGState()
    if let parent = view.superview {
        let y = parent.isFlipped ? view.frame.minY : parent.bounds.height - view.frame.maxY
        context.translateBy(x: view.frame.minX, y: y)
    }
    context.translateBy(x: -view.bounds.origin.x, y: view.isFlipped ? -view.bounds.origin.y : view.bounds.origin.y)
    context.saveGState()
    context.clip(to: view.bounds)
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = NSGraphicsContext(cgContext: context, flipped: view.isFlipped)
    view.draw(view.bounds)
    NSGraphicsContext.restoreGraphicsState()
    context.restoreGState()
    for subview in view.subviews { drawTree(subview, context) }
    context.restoreGState()
}

func appkitScene(meaning: String, operation: String, fields: [String: Any], fixed: [String: Any], unresolved: [String: Any]?, root: NSView) throws -> [String: Any] {
    switch meaning {
    case "style.default":
        if operation != "resolve-appearance" { throw ProbeError(operation) }
        return placeStyle(fields: fields, fixed: fixed, root: root)
    case "length.resolve":
        if operation != "constrain-points" { throw ProbeError(operation) }
        return try placeLength(fields: fields, fixed: fixed, unresolved: unresolved, root: root)
    default:
        throw ProbeError(meaning)
    }
}

func placeStyle(fields: [String: Any], fixed: [String: Any], root: NSView) -> [String: Any] {
    let origin = dict(fixed["origin"])
    let swatch = dict(fixed["swatch"])
    let width = number(swatch["width"]!)
    let height = number(swatch["height"]!)
    let gap = number(fixed["gap"]!)
    let fallback = kitColor(text(fixed["initialInk"]))
    let policy = text(fields["policy"])
    let parent = InkNode(frame: NSRect(x: number(origin["x"]!), y: number(origin["y"]!), width: width * 3 + gap * 2, height: height))
    parent.nodeName = "parent"
    parent.fallback = fallback
    parent.paints = false
    if policy == "inherit" {
        parent.declaredInk = kitColor(text(fields["inheritedValue"]))
        parent.declaredFrom = "plan.fields.inheritedValue"
    } else if policy == "initial" {
        parent.declaredInk = nil
        parent.declaredFrom = "none"
    } else {
        fatalError("policy \(policy)")
    }
    func node(_ name: String, _ index: Int, _ declared: NSColor?, _ from: String, _ paints: Bool) -> InkNode {
        let view = InkNode(frame: NSRect(x: Double(index) * (width + gap), y: 0, width: width, height: height))
        view.nodeName = name
        view.fallback = fallback
        view.declaredInk = declared
        view.declaredFrom = from
        view.paints = paints
        return view
    }
    let inherited = node("inherited", 0, nil, "none", true)
    let sibling = node("sibling", 1, kitColor(text(fixed["explicitSibling"])), "fixed.explicitSibling", true)
    let nested = node("nested", 2, kitColor(text(fixed["nestedOverride"])), "fixed.nestedOverride", false)
    let nestedChild = node("nested-child", 0, nil, "none", true)
    nested.addSubview(nestedChild)
    parent.addSubview(inherited)
    parent.addSubview(sibling)
    parent.addSubview(nested)
    root.addSubview(parent)
    let walks = [inherited, sibling, nestedChild].map { view -> [String: Any] in
        let found = resolve(view)
        return [
            "id": view.nodeName,
            "leafDeclaredFrom": view.declaredFrom,
            "chain": found.chain,
            "supplier": found.supplier,
            "supplierDeclaredFrom": found.declaredFrom,
            "color": found.color,
        ]
    }
    return [
        "backend": "owned-view-walk",
        "operation": "resolve-appearance",
        "policy": policy,
        "appearanceCarrier": false,
        "walks": walks,
    ]
}

func placeLength(fields: [String: Any], fixed: [String: Any], unresolved: [String: Any]?, root: NSView) throws -> [String: Any] {
    let parentFixed = dict(fixed["parent"])
    let childFixed = dict(fixed["child"])
    let unit = text(fields["unit"])
    let reference = text(fields["reference"])
    let value = number(fields["value"]!)
    let parent = FillView(color: kitColor(text(parentFixed["color"])))
    parent.frame = NSRect(x: number(parentFixed["x"]!), y: number(parentFixed["y"]!), width: number(parentFixed["width"]!), height: number(parentFixed["height"]!))
    root.addSubview(parent)
    let parentRelative = unit == "multiplier" && reference == "parent.widthAnchor"
    let points = unit == "pt"
    if !parentRelative && !points {
        guard let unresolved else { throw ProbeError("missing source diagnostic for \(unit)") }
        let location = dict(unresolved["location"])
        if text(location["fixture"]).isEmpty || text(location["file"]).isEmpty || number(location["line"]!) < 1 {
            throw ProbeError("diagnostic has no source location")
        }
        return [
            "backend": "unresolved",
            "operation": "constrain-points",
            "expression": "unresolved",
            "constraintKind": "none",
            "multiplierUsed": false,
            "formulaWidth": NSNull(),
            "measuredWidth": NSNull(),
            "measuredFrame": NSNull(),
            "unit": unit,
            "reference": reference,
            "diagnostic": unresolved,
            "windowCreated": false,
        ]
    }
    if unresolved != nil { throw ProbeError("resolved length carried an unresolved diagnostic") }
    let child = FillView(color: kitColor(text(childFixed["color"])))
    child.translatesAutoresizingMaskIntoConstraints = false
    parent.addSubview(child)
    let widthConstraint: NSLayoutConstraint
    let kind: String
    let expression: String
    if parentRelative {
        widthConstraint = child.widthAnchor.constraint(equalTo: parent.widthAnchor, multiplier: CGFloat(value))
        kind = "equalTo:multiplier"
        expression = "widthAnchor.constraint(equalTo: parent.widthAnchor, multiplier:)"
    } else {
        widthConstraint = child.widthAnchor.constraint(equalToConstant: CGFloat(value))
        kind = "equalToConstant"
        expression = "widthAnchor.constraint(equalToConstant:)"
    }
    widthConstraint.isActive = true
    child.heightAnchor.constraint(equalToConstant: CGFloat(number(childFixed["height"]!))).isActive = true
    child.leadingAnchor.constraint(equalTo: parent.leadingAnchor).isActive = true
    child.topAnchor.constraint(equalTo: parent.topAnchor).isActive = true
    parent.layoutSubtreeIfNeeded()
    if child.frame.width < 1 || child.frame.height < 1 { throw ProbeError("constraint frame \(child.frame)") }
    return [
        "backend": "NSLayoutConstraint",
        "operation": "constrain-points",
        "expression": expression,
        "constraintKind": kind,
        "multiplierUsed": parentRelative,
        "constraintMultiplier": widthConstraint.multiplier,
        "constraintConstant": widthConstraint.constant,
        "secondItemIsParent": (widthConstraint.secondItem as? NSView) === parent,
        "formulaWidth": NSNull(),
        "measuredWidth": Double(child.frame.width),
        "measuredFrame": rectDict(child.convert(child.bounds, to: root)),
        "unit": unit,
        "reference": reference,
        "windowCreated": false,
    ]
}
