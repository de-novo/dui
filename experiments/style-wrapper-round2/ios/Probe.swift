import SwiftUI
import UIKit

// SwiftUI is the reference and reads `authored`. UIKit replays `plan.operation`
// and `plan.fields`. ImageRenderer covers pure SwiftUI. List, scroll, text
// fields, buttons and navigation use a hosting view plus layer.render because
// ImageRenderer draws a placeholder or nothing for those. drawHierarchy is
// black under simctl spawn. layer.render ignores CALayer.zPosition, so the
// order-layers handler also reorders subviews by the plan depth.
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
            let source = ((item["fact"] as! [String: Any])["source"] as! [String: Any])["operation"] as! String
            let capture = item["capture"] as! [String: Any]
            for viewport in viewports {
                let width = number(viewport["width"]!)
                let height = number(viewport["height"]!)
                let size = CGSize(width: width, height: height)
                for pass in ["a", "b"] {
                    print("render \(item["id"] as! String) \(Int(width)) \(pass)")
                    fflush(stdout)
                    let reference = try renderReference(item: item, source: source, viewport: size, capture: capture["swiftui"] as! String)
                    let replay = try renderReplay(item: item, operation: operation, viewport: size)
                    let stem = "\(item["id"] as! String)-\(Int(width))-\(pass)"
                    try reference.png.write(to: directory.appendingPathComponent("swiftui-\(stem).png"))
                    try replay.png.write(to: directory.appendingPathComponent("uikit-\(stem).png"))
                    records.append([
                        "id": item["id"] as! String,
                        "meaning": item["meaning"] as! String,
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

struct Rendered {
    var png: Data
    var meta: [String: Any]
}

func number(_ value: Any) -> Double { (value as! NSNumber).doubleValue }
func integer(_ value: Any) -> Int { (value as! NSNumber).intValue }
func flag(_ value: Any) -> Bool {
    if let value = value as? Bool { return value }
    return (value as! NSNumber).boolValue
}
func strings(_ value: Any) -> [String] { value as! [String] }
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

func pinScale(_ view: UIView) {
    view.contentScaleFactor = 1
    view.layer.contentsScale = 1
    view.subviews.forEach(pinScale)
}

func renderLayer(_ view: UIView, size: CGSize) -> UIImage {
    view.frame = CGRect(origin: .zero, size: size)
    view.backgroundColor = view.backgroundColor ?? .white
    pinScale(view)
    view.layoutIfNeeded()
    let format = UIGraphicsImageRendererFormat()
    format.scale = 1
    format.opaque = true
    format.preferredRange = .standard
    return UIGraphicsImageRenderer(size: size, format: format).image { context in
        UIColor.white.setFill()
        context.fill(CGRect(origin: .zero, size: size))
        view.layer.render(in: context.cgContext)
    }
}

func packaged(_ image: UIImage, kind: String, semantic: [String: Any], viewport: CGSize) throws -> Rendered {
    if image.scale != 1 || image.size != viewport { throw CocoaError(.coderInvalidValue) }
    guard let png = image.pngData() else { throw CocoaError(.fileWriteUnknown) }
    return Rendered(png: png, meta: [
        "kind": kind,
        "pointWidth": image.size.width,
        "pointHeight": image.size.height,
        "scale": image.scale,
        "pixelWidth": image.size.width * image.scale,
        "pixelHeight": image.size.height * image.scale,
        "semantic": semantic,
    ])
}

func canvas<V: View>(_ view: V, viewport: CGSize) -> some View {
    view
        .frame(width: viewport.width, height: viewport.height, alignment: .topLeading)
        .background(Color.white)
        .environment(\.colorScheme, .light)
        .environment(\.dynamicTypeSize, .large)
        .environment(\.locale, Locale(identifier: "en_US"))
}

@MainActor func imageRender<V: View>(_ view: V, viewport: CGSize, kind: String, semantic: [String: Any]) throws -> Rendered {
    let renderer = ImageRenderer(content: canvas(view, viewport: viewport))
    renderer.scale = 1
    renderer.isOpaque = true
    guard let image = renderer.uiImage else { throw CocoaError(.fileWriteUnknown) }
    return try packaged(image, kind: kind, semantic: semantic, viewport: viewport)
}

@MainActor func hostRender<V: View>(_ view: V, viewport: CGSize, kind: String, settle: (UIView) -> [String: Any]) throws -> Rendered {
    let host = UIHostingController(rootView: canvas(view, viewport: viewport))
    host.safeAreaRegions = []
    let window = UIWindow(frame: CGRect(origin: .zero, size: viewport))
    window.backgroundColor = .white
    window.rootViewController = host
    window.makeKeyAndVisible()
    host.view.frame = window.bounds
    host.view.backgroundColor = .white
    RunLoop.current.run(until: Date().addingTimeInterval(0.2))
    host.view.layoutIfNeeded()
    var semantic = settle(host.view)
    RunLoop.current.run(until: Date().addingTimeInterval(0.08))
    semantic["capture"] = "hosting-layer"
    let image = renderLayer(host.view, size: viewport)
    window.isHidden = true
    return try packaged(image, kind: kind, semantic: semantic, viewport: viewport)
}

func findAll<T: UIView>(_ root: UIView, _ type: T.Type, into list: inout [T]) {
    if let found = root as? T { list.append(found) }
    root.subviews.forEach { findAll($0, type, into: &list) }
}

func labels(in root: UIView) -> [String] {
    var found: [String] = []
    func walk(_ view: UIView) {
        if let label = view as? UILabel, let text = label.text, !text.isEmpty { found.append(text) }
        view.subviews.forEach(walk)
    }
    walk(root)
    return found
}

struct BoxSpec {
    var width, height: Double
    var color: String
}

func boxSpec(_ value: [String: Any]) -> BoxSpec {
    BoxSpec(width: number(value["width"]!), height: number(value["height"]!), color: value["color"] as! String)
}

func placed(_ names: [String], boxes: [String: Any], spacing: Double, vertical: Bool, origin: CGPoint) -> some View {
    let stack = names.map { name -> (String, BoxSpec) in
        (name, boxSpec(boxes[name] as! [String: Any]))
    }
    return Group {
        if vertical {
            VStack(alignment: .leading, spacing: spacing) {
                ForEach(stack, id: \.0) { entry in
                    Rectangle().fill(swiftColor(entry.1.color)).frame(width: entry.1.width, height: entry.1.height)
                }
            }
        } else {
            HStack(alignment: .top, spacing: spacing) {
                ForEach(stack, id: \.0) { entry in
                    Rectangle().fill(swiftColor(entry.1.color)).frame(width: entry.1.width, height: entry.1.height)
                }
            }
        }
    }
    .padding(.leading, origin.x)
    .padding(.top, origin.y)
}

func kitStack(names: [String], boxes: [String: Any], spacing: Double, vertical: Bool, origin: CGPoint, viewport: CGSize) -> UIView {
    let root = UIView(frame: CGRect(origin: .zero, size: viewport))
    root.backgroundColor = .white
    let stack = UIStackView()
    stack.axis = vertical ? .vertical : .horizontal
    stack.spacing = CGFloat(spacing)
    stack.alignment = vertical ? .leading : .top
    stack.distribution = .fill
    stack.translatesAutoresizingMaskIntoConstraints = false
    for name in names {
        let spec = boxSpec(boxes[name] as! [String: Any])
        let view = UIView()
        view.backgroundColor = kitColor(spec.color)
        view.translatesAutoresizingMaskIntoConstraints = false
        view.widthAnchor.constraint(equalToConstant: spec.width).isActive = true
        view.heightAnchor.constraint(equalToConstant: spec.height).isActive = true
        stack.addArrangedSubview(view)
    }
    root.addSubview(stack)
    NSLayoutConstraint.activate([
        stack.leadingAnchor.constraint(equalTo: root.leadingAnchor, constant: origin.x),
        stack.topAnchor.constraint(equalTo: root.topAnchor, constant: origin.y),
    ])
    return root
}

struct GridCell: Identifiable {
    var id: String
    var span: Int
    var width: Double
    var color: String
}

func gridRows(tracks: [Double], items: [String], spans: [String: Any], colors: [String: Any], rowHeight: Double) -> [[GridCell]] {
    var rows: [[GridCell]] = []
    var row: [GridCell] = []
    var column = 0
    for item in items {
        let span = spans[item] == nil ? 1 : integer(spans[item]!)
        if column + span > tracks.count {
            rows.append(row)
            row = []
            column = 0
        }
        let width = tracks[column..<(column + span)].reduce(0, +)
        row.append(GridCell(id: item, span: span, width: width, color: colors[item] as! String))
        column += span
        if column == tracks.count {
            rows.append(row)
            row = []
            column = 0
        }
    }
    if !row.isEmpty { rows.append(row) }
    return rows
}

func gridFrames(tracks: [Double], items: [String], spans: [String: Any], rowHeight: Double) -> [CGRect] {
    var frames: [CGRect] = []
    var column = 0
    var row = 0
    for item in items {
        let span = spans[item] == nil ? 1 : integer(spans[item]!)
        if column + span > tracks.count {
            row += 1
            column = 0
        }
        let x = tracks[0..<column].reduce(0, +)
        let width = tracks[column..<(column + span)].reduce(0, +)
        frames.append(CGRect(x: x, y: Double(row) * rowHeight, width: width, height: rowHeight))
        column += span
        if column == tracks.count {
            row += 1
            column = 0
        }
    }
    return frames
}

final class GridSource: NSObject, UICollectionViewDataSource {
    let colors: [UIColor]
    init(_ colors: [UIColor]) { self.colors = colors }
    func collectionView(_ collectionView: UICollectionView, numberOfItemsInSection section: Int) -> Int { colors.count }
    func collectionView(_ collectionView: UICollectionView, cellForItemAt indexPath: IndexPath) -> UICollectionViewCell {
        let cell = collectionView.dequeueReusableCell(withReuseIdentifier: "cell", for: indexPath)
        cell.backgroundColor = colors[indexPath.item]
        cell.contentView.backgroundColor = colors[indexPath.item]
        return cell
    }
}

final class FrameLayout: UICollectionViewLayout {
    var frames: [CGRect] = []
    override var collectionViewContentSize: CGSize {
        frames.reduce(CGSize.zero) { CGSize(width: max($0.width, $1.maxX), height: max($0.height, $1.maxY)) }
    }
    override func layoutAttributesForElements(in rect: CGRect) -> [UICollectionViewLayoutAttributes]? {
        frames.enumerated().compactMap { index, frame in
            guard frame.intersects(rect.insetBy(dx: -1, dy: -1)) else { return nil }
            let attributes = UICollectionViewLayoutAttributes(forCellWith: IndexPath(item: index, section: 0))
            attributes.frame = frame
            return attributes
        }
    }
    override func layoutAttributesForItem(at indexPath: IndexPath) -> UICollectionViewLayoutAttributes? {
        let attributes = UICollectionViewLayoutAttributes(forCellWith: indexPath)
        attributes.frame = frames[indexPath.item]
        return attributes
    }
}

private struct ProbeInkKey: EnvironmentKey {
    static let defaultValue = "#000000"
}

extension EnvironmentValues {
    var probeInk: String {
        get { self[ProbeInkKey.self] }
        set { self[ProbeInkKey.self] = newValue }
    }
}

final class ProbeSink {
    var probe = "unread"
    var resolved: Any = "unread"
    var proposed: Any = "unread"
}

struct InkReader: View {
    @Environment(\.probeInk) private var ink
    var sink: ProbeSink
    var width: Double
    var height: Double
    var body: some View {
        let _ = {
            sink.probe = "ProbeInkKey"
            sink.resolved = ink
        }()
        Rectangle().fill(swiftColor(ink)).frame(width: width, height: height)
    }
}

struct ProposalFraction: View {
    var fraction: Double
    var height: Double
    var color: String
    var sink: ProbeSink
    var body: some View {
        GeometryReader { proxy in
            let resolved = proxy.size.width * fraction
            let _ = {
                sink.probe = "GeometryReader"
                sink.proposed = Double(proxy.size.width)
                sink.resolved = Double(resolved)
            }()
            Rectangle()
                .fill(swiftColor(color))
                .frame(width: resolved, height: height, alignment: .topLeading)
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        }
    }
}

final class MarkerBox { static var order: [String] = [] }

struct KeyMarker: UIViewRepresentable {
    var key: String
    func makeUIView(context: Context) -> UIView {
        MarkerBox.order.append(key)
        let view = UIView(frame: .zero)
        view.backgroundColor = .clear
        view.accessibilityIdentifier = key
        return view
    }
    func updateUIView(_ uiView: UIView, context: Context) {}
}

final class EnabledBox { var value: Bool? }

struct EnabledReader: View {
    var box: EnabledBox
    @Environment(\.isEnabled) private var enabled
    var body: some View {
        Color.clear.frame(width: 1, height: 1).onAppear { box.value = enabled }
    }
}

final class PathBox: ObservableObject { @Published var path: [String] = [] }

struct ScreenMarker: UIViewRepresentable {
    var token: String
    func makeUIView(context: Context) -> UIView {
        let view = UIView(frame: CGRect(x: 0, y: 0, width: 4, height: 4))
        view.backgroundColor = .clear
        view.isOpaque = false
        view.accessibilityIdentifier = token
        return view
    }
    func updateUIView(_ uiView: UIView, context: Context) {
        uiView.backgroundColor = .clear
        uiView.isOpaque = false
        uiView.accessibilityIdentifier = token
    }
}

struct NavReference: View {
    @ObservedObject var box: PathBox
    var root: String
    var detail: String
    var body: some View {
        NavigationStack(path: $box.path) {
            ZStack(alignment: .topLeading) {
                swiftColor(root)
                Text("ROOT").font(.system(size: 17)).padding(12)
                ScreenMarker(token: "ROOT").frame(width: 4, height: 4)
            }
            .navigationDestination(for: String.self) { value in
                ZStack(alignment: .topLeading) {
                    swiftColor(detail)
                    Text(value).font(.system(size: 17)).foregroundStyle(.white).padding(12)
                    ScreenMarker(token: value).frame(width: 4, height: 4)
                }
            }
        }
    }
}

func navigationController(from root: UIView) -> UINavigationController? {
    var responder: UIResponder? = root
    var host: UIViewController?
    while let current = responder {
        if let controller = current as? UIViewController {
            host = controller
            break
        }
        responder = current.next
    }
    guard let host else { return nil }
    func search(_ controller: UIViewController) -> UINavigationController? {
        if let navigation = controller as? UINavigationController { return navigation }
        for child in controller.children {
            if let found = search(child) { return found }
        }
        return nil
    }
    return search(host)
}

func observedScreen(in root: UIView, argument: String) -> (name: String, tokens: [String], scope: String) {
    let scopeView: UIView
    let scope: String
    if let navigation = navigationController(from: root), let top = navigation.topViewController, let view = top.view {
        scopeView = view
        scope = "navigation-top"
    } else {
        scopeView = root
        scope = "host"
    }
    var found: [(token: String, depth: Int, order: Int)] = []
    var order = 0
    func walk(_ view: UIView, depth: Int, hidden: Bool) {
        let covered = hidden || view.isHidden || view.alpha < 0.01
        if let token = view.accessibilityIdentifier, (token == "ROOT" || token == argument), !covered {
            found.append((token, depth, order))
            order += 1
        }
        for child in view.subviews { walk(child, depth: depth + 1, hidden: covered) }
    }
    walk(scopeView, depth: 0, hidden: false)
    let front = found.max { lhs, rhs in
        if lhs.depth == rhs.depth { return lhs.order < rhs.order }
        return lhs.depth < rhs.depth
    }?.token
    let name = front == argument ? "detail" : front == "ROOT" ? "root" : "unknown"
    return (name, found.map(\.token), scope)
}

@MainActor func renderReference(item: [String: Any], source: String, viewport: CGSize, capture: String) throws -> Rendered {
    let authored = item["authored"] as! [String: Any]
    switch source {
    case "VStack":
        let origin = point(authored["origin"] as! [String: Any])
        return try imageRender(placed(strings(authored["children"]!), boxes: authored["boxes"] as! [String: Any], spacing: number(authored["spacing"]!), vertical: true, origin: origin), viewport: viewport, kind: "swiftui-image-renderer", semantic: ["operation": source])
    case "HStack":
        let origin = point(authored["origin"] as! [String: Any])
        let vertical = (authored["axis"] as! String) == "vertical"
        return try imageRender(placed(strings(authored["children"]!), boxes: authored["boxes"] as! [String: Any], spacing: number(authored["spacing"]!), vertical: vertical, origin: origin), viewport: viewport, kind: "swiftui-image-renderer", semantic: ["operation": source, "axis": authored["axis"] as! String])
    case "Text.concatenated":
        let runs = authored["runs"] as! [[String: Any]]
        let box = authored["box"] as! [String: Any]
        let rtl = (authored["direction"] as! String) == "rtl"
        let row = HStack(spacing: 0) {
            ForEach(0..<runs.count, id: \.self) { index in
                Text(runs[index]["text"] as! String)
                    .font(.system(size: number(authored["fontSize"]!), weight: (runs[index]["weight"] as! String) == "bold" ? .bold : .regular))
                    .foregroundStyle(swiftColor(runs[index]["color"] as! String))
            }
        }
        .environment(\.layoutDirection, rtl ? .rightToLeft : .leftToRight)
        .frame(width: number(box["width"]!), height: number(box["height"]!), alignment: rtl ? .trailing : .leading)
        .padding(.leading, number(box["x"]!))
        .padding(.top, number(box["y"]!))
        return try imageRender(row, viewport: viewport, kind: "swiftui-image-renderer", semantic: ["operation": source, "direction": authored["direction"] as! String])
    case "Grid":
        let tracks = (authored["tracks"] as! [Any]).map(number)
        let rows = gridRows(tracks: tracks, items: strings(authored["items"]!), spans: authored["spans"] as! [String: Any], colors: authored["colors"] as! [String: Any], rowHeight: number(authored["rowHeight"]!))
        let origin = point(authored["origin"] as! [String: Any])
        let grid = Grid(alignment: .topLeading, horizontalSpacing: 0, verticalSpacing: 0) {
            ForEach(Array(rows.enumerated()), id: \.offset) { _, row in
                GridRow {
                    ForEach(row) { cell in
                        Rectangle().fill(swiftColor(cell.color)).frame(width: cell.width, height: number(authored["rowHeight"]!)).gridCellColumns(cell.span)
                    }
                }
            }
        }
        .padding(.leading, origin.x)
        .padding(.top, origin.y)
        return try imageRender(grid, viewport: viewport, kind: "swiftui-image-renderer", semantic: ["operation": source])
    case "ZStack":
        let parent = authored["parent"] as! [String: Any]
        let child = authored["child"] as! [String: Any]
        let scene = ZStack(alignment: .topLeading) {
            Rectangle().fill(swiftColor(parent["color"] as! String)).frame(width: number(parent["width"]!), height: number(parent["height"]!))
            Rectangle().fill(swiftColor(child["color"] as! String)).frame(width: number(child["width"]!), height: number(child["height"]!))
                .offset(x: number(child["x"]!), y: number(child["y"]!))
        }
        .frame(width: number(parent["width"]!), height: number(parent["height"]!), alignment: .topLeading)
        .offset(x: number(parent["x"]!), y: number(parent["y"]!))
        return try imageRender(scene, viewport: viewport, kind: "swiftui-image-renderer", semantic: ["operation": source])
    case "Text":
        let font = authored["font"] as! [String: Any]
        let box = authored["box"] as! [String: Any]
        let text = Text(authored["text"] as! String)
            .font(.system(size: number(font["size"]!)))
            .foregroundStyle(swiftColor(authored["color"] as! String))
            .frame(width: number(box["width"]!), alignment: .leading)
            .fixedSize(horizontal: false, vertical: true)
            .padding(.leading, number(box["x"]!))
            .padding(.top, number(box["y"]!))
        return try imageRender(text, viewport: viewport, kind: "swiftui-image-renderer", semantic: ["operation": source, "text": authored["text"] as! String])
    case "Image":
        let box = authored["box"] as! [String: Any]
        guard let data = Data(base64Encoded: authored["png"] as! String), let uiImage = UIImage(data: data) else { throw CocoaError(.coderInvalidValue) }
        let mode: ContentMode = (authored["fit"] as! String) == "cover" ? .fill : .fit
        let image = Image(uiImage: uiImage).resizable().aspectRatio(contentMode: mode)
            .frame(width: number(box["width"]!), height: number(box["height"]!))
            .clipped()
            .padding(.leading, number(box["x"]!))
            .padding(.top, number(box["y"]!))
        return try imageRender(image, viewport: viewport, kind: "swiftui-image-renderer", semantic: ["operation": source, "fit": authored["fit"] as! String])
    case "TextField":
        let box = authored["box"] as! [String: Any]
        let field = TextField(authored["hint"] as! String, text: .constant(authored["value"] as! String))
            .font(.system(size: number(authored["fontSize"]!)))
            .textFieldStyle(.roundedBorder)
            .disabled(!flag(authored["enabled"]!))
            .frame(width: number(box["width"]!))
            .padding(.leading, number(box["x"]!))
            .padding(.top, number(box["y"]!))
        return try hostRender(field, viewport: viewport, kind: "swiftui-hosting-layer") { root in
            var fields: [UITextField] = []
            findAll(root, UITextField.self, into: &fields)
            return ["operation": source, "text": fields.first?.text ?? "missing", "placeholder": fields.first?.placeholder ?? "missing", "enabled": fields.first?.isEnabled ?? false]
        }
    case "Button":
        let box = authored["box"] as! [String: Any]
        let enabled = EnabledBox()
        let button = Button(action: {}) {
            Text(authored["label"] as! String).font(.system(size: 17)).background(EnabledReader(box: enabled))
        }
        .buttonStyle(.bordered)
        .disabled(!flag(authored["enabled"]!))
        .padding(.leading, number(box["x"]!))
        .padding(.top, number(box["y"]!))
        return try hostRender(button, viewport: viewport, kind: "swiftui-hosting-layer") { _ in
            ["operation": source, "enabled": enabled.value as Any? ?? "missing", "label": authored["label"] as! String, "action": "not-invoked"]
        }
    case "List":
        MarkerBox.order = []
        let items = authored["items"] as! [[String: Any]]
        let chips = authored["chips"] as! [String: Any]
        let origin = point(authored["origin"] as! [String: Any])
        let list = List {
            ForEach(0..<items.count, id: \.self) { index in
                let key = items[index]["key"] as! String
                HStack(spacing: 8) {
                    RoundedRectangle(cornerRadius: 1).fill(swiftColor(chips[key] as! String)).frame(width: 12, height: 12)
                    Text(items[index]["title"] as! String).font(.system(size: 17))
                    KeyMarker(key: key).frame(width: 0, height: 0)
                }
                .accessibilityIdentifier(key)
            }
        }
        .listStyle(.plain)
        .scrollContentBackground(.hidden)
        .environment(\.defaultMinListRowHeight, number(authored["rowHeight"]!))
        .frame(width: 240, height: CGFloat(items.count) * number(authored["rowHeight"]!) + 8, alignment: .topLeading)
        .padding(.leading, origin.x)
        .padding(.top, origin.y)
        return try hostRender(list, viewport: viewport, kind: "swiftui-hosting-layer") { root in
            ["operation": source, "order": MarkerBox.order, "labels": labels(in: root)]
        }
    case "ScrollView":
        let port = authored["viewport"] as! [String: Any]
        let bands = authored["bands"] as! [[String: Any]]
        let content = authored["content"] as! [String: Any]
        let scroll = ScrollView(.vertical) {
            ZStack(alignment: .topLeading) {
                ForEach(0..<bands.count, id: \.self) { index in
                    Rectangle().fill(swiftColor(bands[index]["color"] as! String))
                        .frame(width: number(content["width"]!), height: number(bands[index]["height"]!))
                        .offset(y: number(bands[index]["y"]!))
                }
            }
            .frame(width: number(content["width"]!), height: number(content["height"]!), alignment: .topLeading)
        }
        .scrollIndicators(.hidden)
        .frame(width: number(port["width"]!), height: number(port["height"]!))
        .padding(.leading, number(port["x"]!))
        .padding(.top, number(port["y"]!))
        let offset = number(authored["offset"]!)
        return try hostRender(scroll, viewport: viewport, kind: "swiftui-hosting-layer") { root in
            var scrolls: [UIScrollView] = []
            findAll(root, UIScrollView.self, into: &scrolls)
            let portWidth = number(port["width"]!)
            guard let view = scrolls.first(where: { abs($0.bounds.width - portWidth) < 2 }) ?? scrolls.first else {
                return ["operation": source, "scrolls": 0]
            }
            view.contentInsetAdjustmentBehavior = .never
            view.contentInset = .zero
            view.showsVerticalScrollIndicator = false
            view.setContentOffset(CGPoint(x: 0, y: offset), animated: false)
            view.layoutIfNeeded()
            return ["operation": source, "offset": view.contentOffset.y, "contentHeight": view.contentSize.height]
        }
    case "NavigationLink":
        let box = PathBox()
        let argument = (authored["arguments"] as! [String: Any])["id"] as! String
        let view = NavReference(box: box, root: authored["rootColor"] as! String, detail: authored["detailColor"] as! String)
        let script = strings(authored["trace"]!)
        return try hostRender(view, viewport: viewport, kind: "swiftui-hosting-layer") { root in
            func read() -> (name: String, tokens: [String], scope: String) {
                root.layoutIfNeeded()
                return observedScreen(in: root, argument: argument)
            }
            let first = read()
            var trace = [first.name]
            var last = first
            for step in script.dropFirst() {
                var transaction = Transaction()
                transaction.disablesAnimations = true
                withTransaction(transaction) {
                    box.path = step == "detail" ? [argument] : []
                }
                RunLoop.current.run(until: Date().addingTimeInterval(0.35))
                last = read()
                trace.append(last.name)
            }
            return ["operation": source, "visible": trace.last ?? "unknown", "trace": trace, "labels": last.tokens, "scope": last.scope]
        }
    case "modifier-chain":
        let content = authored["content"] as! [String: Any]
        let origin = point(authored["origin"] as! [String: Any])
        var view = AnyView(Rectangle().fill(swiftColor(content["color"] as! String)).frame(width: number(content["width"]!), height: number(content["height"]!)))
        for declaration in authored["declarations"] as! [[String: Any]] {
            if (declaration["property"] as! String) == "padding" {
                view = AnyView(view.padding(number(declaration["value"]!)))
            } else {
                view = AnyView(view.background(swiftColor(declaration["color"] as! String)))
            }
        }
        return try imageRender(view.padding(.leading, origin.x).padding(.top, origin.y), viewport: viewport, kind: "swiftui-image-renderer", semantic: ["operation": source])
    case "EnvironmentValues":
        let box = authored["box"] as! [String: Any]
        let sink = ProbeSink()
        let reader = InkReader(sink: sink, width: number(box["width"]!), height: number(box["height"]!))
            .padding(.leading, number(box["x"]!))
            .padding(.top, number(box["y"]!))
        let supplied = (authored["policy"] as! String) == "inherit"
        let content = supplied
            ? AnyView(reader.environment(\.probeInk, authored["inheritedValue"] as! String))
            : AnyView(reader)
        var rendered = try imageRender(content, viewport: viewport, kind: "swiftui-image-renderer", semantic: [:])
        var semantic = rendered.meta["semantic"] as! [String: Any]
        semantic["operation"] = source
        semantic["probe"] = sink.probe
        semantic["resolved"] = sink.resolved
        semantic["supplied"] = supplied
        semantic["backend"] = "image-renderer"
        semantic["defaultValue"] = ProbeInkKey.defaultValue
        rendered.meta["semantic"] = semantic
        return rendered
    case "frame.dimension":
        let parent = authored["parent"] as! [String: Any]
        let child = authored["child"] as! [String: Any]
        let sink = ProbeSink()
        let unit = authored["unit"] as! String
        let value = number(authored["value"]!)
        let parentWidth = number(parent["width"]!)
        let childHeight = number(child["height"]!)
        let gap = number(child["y"]!) - number(parent["y"]!) - number(parent["height"]!)
        let childView: AnyView
        if unit == "%" {
            if (authored["reference"] as! String) != "parent-content-width" { throw CocoaError(.coderInvalidValue) }
            childView = AnyView(
                ProposalFraction(fraction: value / 100, height: childHeight, color: child["color"] as! String, sink: sink)
                    .frame(width: parentWidth, height: childHeight, alignment: .topLeading)
            )
        } else if unit == "pt" {
            sink.probe = "frame-points"
            sink.proposed = "not-read"
            sink.resolved = value
            childView = AnyView(
                Rectangle().fill(swiftColor(child["color"] as! String))
                    .frame(width: value, height: childHeight, alignment: .topLeading)
            )
        } else {
            throw CocoaError(.coderInvalidValue)
        }
        let scene = VStack(alignment: .leading, spacing: 0) {
            Rectangle().fill(swiftColor(parent["color"] as! String)).frame(width: parentWidth, height: number(parent["height"]!))
            childView.padding(.top, gap)
        }
        .padding(.leading, number(parent["x"]!))
        .padding(.top, number(parent["y"]!))
        var rendered = try imageRender(scene, viewport: viewport, kind: "swiftui-image-renderer", semantic: [:])
        var semantic = rendered.meta["semantic"] as! [String: Any]
        semantic["operation"] = source
        semantic["probe"] = sink.probe
        semantic["resolved"] = sink.resolved
        semantic["proposed"] = sink.proposed
        semantic["backend"] = "image-renderer"
        rendered.meta["semantic"] = semantic
        return rendered
    case "zIndex":
        let rects = authored["rects"] as! [String: Any]
        let depth = authored["depth"] as! [String: Any]
        let stack = ZStack(alignment: .topLeading) {
            ForEach(strings(authored["children"]!), id: \.self) { name in
                let rect = rects[name] as! [String: Any]
                Rectangle().fill(swiftColor(rect["color"] as! String))
                    .frame(width: number(rect["width"]!), height: number(rect["height"]!))
                    .offset(x: number(rect["x"]!), y: number(rect["y"]!))
                    .zIndex(number(depth[name]!))
            }
        }
        return try imageRender(stack, viewport: viewport, kind: "swiftui-image-renderer", semantic: ["operation": source])
    default:
        throw CocoaError(.coderInvalidValue)
    }
}

@MainActor func renderReplay(item: [String: Any], operation: String, viewport: CGSize) throws -> Rendered {
    let plan = item["plan"] as! [String: Any]
    let fields = plan["fields"] as! [String: Any]
    let authored = item["authored"] as! [String: Any]
    let root = UIView(frame: CGRect(origin: .zero, size: viewport))
    root.backgroundColor = .white
    var semantic: [String: Any] = ["operation": operation, "capture": "layer-render"]
    switch operation {
    case "vertical-stack", "stack-layout":
        let names = strings(fields["children"]!)
        let vertical = operation == "vertical-stack" || (fields["axis"] as! String) == "vertical"
        let built = kitStack(names: names, boxes: authored["boxes"] as! [String: Any], spacing: number(fields["spacing"]!), vertical: vertical, origin: point(authored["origin"] as! [String: Any]), viewport: viewport)
        return try packaged(renderLayer(built, size: viewport), kind: "uikit-layer-render", semantic: semantic, viewport: viewport)
    case "attributed-text":
        let runs = fields["runs"] as! [[String: Any]]
        let paint = authored["runs"] as! [[String: Any]]
        let box = authored["box"] as! [String: Any]
        let rtl = (fields["direction"] as! String) == "rtl"
        let stack = UIStackView()
        stack.axis = .horizontal
        stack.spacing = 0
        stack.semanticContentAttribute = rtl ? .forceRightToLeft : .forceLeftToRight
        for (index, run) in runs.enumerated() {
            let label = UILabel()
            label.text = run["text"] as? String
            label.font = .systemFont(ofSize: number(authored["fontSize"]!), weight: (paint[index]["weight"] as! String) == "bold" ? .bold : .regular)
            label.textColor = kitColor(paint[index]["color"] as! String)
            label.sizeToFit()
            stack.addArrangedSubview(label)
        }
        let width = number(box["width"]!)
        let height = number(box["height"]!)
        stack.frame = CGRect(x: 0, y: 0, width: width, height: height)
        stack.layoutIfNeeded()
        let fitted = stack.systemLayoutSizeFitting(UIView.layoutFittingCompressedSize)
        let x = number(box["x"]!) + (rtl ? width - fitted.width : 0)
        stack.frame = CGRect(x: x, y: number(box["y"]!), width: fitted.width, height: max(fitted.height, height))
        root.addSubview(stack)
        semantic["direction"] = fields["direction"] as! String
    case "collection-layout":
        let tracks = (fields["tracks"] as! [Any]).map(number)
        let items = strings(fields["items"]!)
        let spans = fields["spans"] as! [String: Any]
        let colors = authored["colors"] as! [String: Any]
        let rowHeight = number(authored["rowHeight"]!)
        let layout = FrameLayout()
        layout.frames = gridFrames(tracks: tracks, items: items, spans: spans, rowHeight: rowHeight)
        let origin = point(authored["origin"] as! [String: Any])
        let collection = UICollectionView(frame: CGRect(origin: origin, size: layout.collectionViewContentSize), collectionViewLayout: layout)
        collection.backgroundColor = .clear
        collection.register(UICollectionViewCell.self, forCellWithReuseIdentifier: "cell")
        let source = GridSource(items.map { kitColor(colors[$0] as! String) })
        collection.dataSource = source
        root.addSubview(collection)
        let window = UIWindow(frame: CGRect(origin: .zero, size: viewport))
        let controller = UIViewController()
        window.rootViewController = controller
        window.makeKeyAndVisible()
        controller.view.addSubview(root)
        root.frame = window.bounds
        collection.reloadData()
        collection.layoutIfNeeded()
        RunLoop.current.run(until: Date().addingTimeInterval(0.1))
        let image = renderLayer(root, size: viewport)
        window.isHidden = true
        semantic["cells"] = collection.numberOfItems(inSection: 0)
        return try packaged(image, kind: "uikit-layer-render", semantic: semantic, viewport: viewport)
    case "layered-views":
        let offsets = fields["offsets"] as! [String: Any]
        let parentOffset = point(offsets["parent"] as! [String: Any])
        let childOffset = point(offsets["child"] as! [String: Any])
        let parent = authored["parent"] as! [String: Any]
        let child = authored["child"] as! [String: Any]
        let parentView = UIView(frame: CGRect(x: parentOffset.x, y: parentOffset.y, width: number(parent["width"]!), height: number(parent["height"]!)))
        parentView.backgroundColor = kitColor(parent["color"] as! String)
        parentView.clipsToBounds = false
        let childView = UIView(frame: CGRect(x: childOffset.x, y: childOffset.y, width: number(child["width"]!), height: number(child["height"]!)))
        childView.backgroundColor = kitColor(child["color"] as! String)
        parentView.addSubview(childView)
        root.addSubview(parentView)
        root.clipsToBounds = false
        semantic["parent"] = ["x": parentView.frame.minX, "y": parentView.frame.minY, "width": parentView.frame.width, "height": parentView.frame.height]
        semantic["child"] = ["x": childOffset.x, "y": childOffset.y]
    case "label-text":
        let font = fields["font"] as! [String: Any]
        let box = authored["box"] as! [String: Any]
        let label = UILabel()
        label.font = .systemFont(ofSize: number(font["size"]!))
        label.textColor = kitColor(authored["color"] as! String)
        label.numberOfLines = 0
        label.lineBreakMode = .byWordWrapping
        label.text = fields["text"] as? String
        label.frame = CGRect(x: number(box["x"]!), y: number(box["y"]!), width: number(box["width"]!), height: 10)
        label.sizeToFit()
        label.frame.size.width = number(box["width"]!)
        root.addSubview(label)
        semantic["text"] = label.text ?? ""
        semantic["height"] = label.frame.height
    case "image-content-mode":
        let box = authored["box"] as! [String: Any]
        guard let data = Data(base64Encoded: authored["png"] as! String), let uiImage = UIImage(data: data) else { throw CocoaError(.coderInvalidValue) }
        let view = UIImageView(frame: CGRect(x: number(box["x"]!), y: number(box["y"]!), width: number(box["width"]!), height: number(box["height"]!)))
        view.image = uiImage
        view.clipsToBounds = true
        view.backgroundColor = .white
        let fit = fields["fit"] as! String
        view.contentMode = fit == "cover" ? .scaleAspectFill : .scaleAspectFit
        root.addSubview(view)
        semantic["fit"] = fit
    case "text-field":
        let box = authored["box"] as! [String: Any]
        let field = UITextField(frame: CGRect(x: number(box["x"]!), y: number(box["y"]!), width: number(box["width"]!), height: number(box["height"]!)))
        field.font = .systemFont(ofSize: number(authored["fontSize"]!))
        field.borderStyle = .roundedRect
        field.placeholder = fields["hint"] as? String
        field.text = fields["value"] as? String
        field.isEnabled = flag(fields["enabled"]!)
        root.addSubview(field)
        semantic["text"] = field.text ?? ""
        semantic["placeholder"] = field.placeholder ?? ""
        semantic["enabled"] = field.isEnabled
    case "button":
        let box = authored["box"] as! [String: Any]
        let button = UIButton(type: .system)
        button.setTitle(fields["label"] as? String, for: .normal)
        button.titleLabel?.font = .systemFont(ofSize: 17)
        button.isEnabled = flag(fields["enabled"]!)
        button.frame = CGRect(x: number(box["x"]!), y: number(box["y"]!), width: number(box["width"]!), height: number(box["height"]!))
        root.addSubview(button)
        semantic["enabled"] = button.isEnabled
        semantic["label"] = button.title(for: .normal) ?? ""
        semantic["action"] = "not-invoked"
    case "table-rows":
        let items = fields["items"] as! [[String: Any]]
        var titles: [String: String] = [:]
        for row in items { titles[row["key"] as! String] = row["title"] as? String }
        let keys = strings(fields["keys"]!)
        let chips = authored["chips"] as! [String: Any]
        let origin = point(authored["origin"] as! [String: Any])
        let rowHeight = number(authored["rowHeight"]!)
        let table = UITableView(frame: CGRect(x: origin.x, y: origin.y, width: 240, height: CGFloat(keys.count) * rowHeight + 8), style: .plain)
        table.separatorInset = .zero
        table.rowHeight = rowHeight
        table.register(UITableViewCell.self, forCellReuseIdentifier: "row")
        let source = RowSource(keys.map { ($0, titles[$0] ?? "", kitColor(chips[$0] as! String)) })
        table.dataSource = source
        root.addSubview(table)
        table.reloadData()
        table.layoutIfNeeded()
        var order: [String] = []
        for row in 0..<keys.count {
            let index = IndexPath(row: row, section: 0)
            let cell = table.cellForRow(at: index) ?? source.tableView(table, cellForRowAt: index)
            order.append(cell.accessibilityIdentifier ?? "")
        }
        semantic["order"] = order
        return try packaged(renderLayer(root, size: viewport), kind: "uikit-layer-render", semantic: semantic, viewport: viewport)
    case "scroll-container":
        let port = authored["viewport"] as! [String: Any]
        let content = fields["content"] as! [String: Any]
        let bands = authored["bands"] as! [[String: Any]]
        let scroll = UIScrollView(frame: CGRect(x: number(port["x"]!), y: number(port["y"]!), width: number(port["width"]!), height: number(port["height"]!)))
        scroll.backgroundColor = .white
        scroll.clipsToBounds = true
        scroll.showsVerticalScrollIndicator = false
        scroll.contentInsetAdjustmentBehavior = .never
        let contentView = UIView(frame: CGRect(x: 0, y: 0, width: number(content["width"]!), height: number(content["height"]!)))
        for band in bands {
            let view = UIView(frame: CGRect(x: 0, y: number(band["y"]!), width: number(content["width"]!), height: number(band["height"]!)))
            view.backgroundColor = kitColor(band["color"] as! String)
            contentView.addSubview(view)
        }
        scroll.addSubview(contentView)
        scroll.contentSize = contentView.frame.size
        scroll.contentOffset = CGPoint(x: 0, y: number(fields["offset"]!))
        root.addSubview(scroll)
        semantic["offset"] = scroll.contentOffset.y
    case "push-controller":
        let destination = fields["destination"] as! String
        let argument = (fields["arguments"] as! [String: Any])["id"] as! String
        let script = strings(authored["trace"]!)
        if script.last != destination { throw CocoaError(.coderInvalidValue) }
        let rootController = UIViewController()
        rootController.view.backgroundColor = kitColor(authored["rootColor"] as! String)
        rootController.title = "ROOT"
        let title = UILabel(frame: CGRect(x: 12, y: 12, width: 120, height: 24))
        title.text = "ROOT"
        title.font = .systemFont(ofSize: 17)
        rootController.view.addSubview(title)
        let navigation = UINavigationController(rootViewController: rootController)
        navigation.view.frame = CGRect(origin: .zero, size: viewport)
        var trace = ["root"]
        for step in script.dropFirst() {
            if step == "detail" {
                let detail = UIViewController()
                detail.view.backgroundColor = kitColor(authored["detailColor"] as! String)
                detail.title = argument
                let label = UILabel(frame: CGRect(x: 12, y: 12, width: 120, height: 24))
                label.text = argument
                label.textColor = .white
                label.font = .systemFont(ofSize: 17)
                detail.view.addSubview(label)
                navigation.pushViewController(detail, animated: false)
            } else {
                navigation.popViewController(animated: false)
            }
            let title = navigation.topViewController?.title ?? ""
            trace.append(title == argument ? "detail" : title == "ROOT" ? "root" : "unknown")
        }
        navigation.view.layoutIfNeeded()
        semantic["visible"] = trace.last ?? "unknown"
        semantic["trace"] = trace
        root.addSubview(navigation.view)
    case "apply-setter":
        let content = authored["content"] as! [String: Any]
        let origin = point(authored["origin"] as! [String: Any])
        var node = UIView(frame: CGRect(x: 0, y: 0, width: number(content["width"]!), height: number(content["height"]!)))
        node.backgroundColor = kitColor(content["color"] as! String)
        var contentView: UIView? = node
        for declaration in fields["declarations"] as! [[String: Any]] {
            if (declaration["property"] as! String) == "padding" {
                let pad = number(declaration["value"]!)
                let wrap = UIView(frame: node.frame.insetBy(dx: -pad, dy: -pad))
                wrap.backgroundColor = .clear
                node.frame.origin = CGPoint(x: pad, y: pad)
                wrap.addSubview(node)
                node = wrap
            } else if contentView === node {
                let wrap = UIView(frame: node.frame)
                wrap.backgroundColor = kitColor(declaration["color"] as! String)
                node.frame.origin = .zero
                wrap.addSubview(node)
                node = wrap
                contentView = nil
            } else {
                node.backgroundColor = kitColor(declaration["color"] as! String)
            }
        }
        node.frame.origin = origin
        root.addSubview(node)
    case "resolve-trait":
        let box = authored["box"] as! [String: Any]
        let policy = fields["policy"] as! String
        let resolved: String
        if policy == "inherit" {
            resolved = fields["inheritedValue"] as! String
        } else if policy == "initial" {
            resolved = authored["initial"] as! String
        } else {
            throw CocoaError(.coderInvalidValue)
        }
        let swatch = UIView(frame: CGRect(x: number(box["x"]!), y: number(box["y"]!), width: number(box["width"]!), height: number(box["height"]!)))
        swatch.backgroundColor = kitColor(resolved)
        root.addSubview(swatch)
        semantic["probe"] = "resolve-trait"
        semantic["resolved"] = resolved
        semantic["backend"] = "layer-render"
    case "constrain-points":
        let parent = authored["parent"] as! [String: Any]
        let child = authored["child"] as! [String: Any]
        let value = number(fields["value"]!)
        let unit = fields["unit"] as! String
        let reference = fields["reference"] as! String
        let parentWidth = number(parent["width"]!)
        let width: Double
        let proposed: Any
        if unit == "%" {
            if reference != "parent-content-width" { throw CocoaError(.coderInvalidValue) }
            width = value / 100.0 * parentWidth
            proposed = parentWidth
        } else if unit == "pt" {
            width = value
            proposed = "not-read"
        } else {
            throw CocoaError(.coderInvalidValue)
        }
        let parentView = UIView(frame: CGRect(x: number(parent["x"]!), y: number(parent["y"]!), width: parentWidth, height: number(parent["height"]!)))
        parentView.backgroundColor = kitColor(parent["color"] as! String)
        let childView = UIView(frame: CGRect(x: number(parent["x"]!), y: number(child["y"]!), width: width, height: number(child["height"]!)))
        childView.backgroundColor = kitColor(child["color"] as! String)
        childView.translatesAutoresizingMaskIntoConstraints = false
        root.addSubview(parentView)
        root.addSubview(childView)
        childView.widthAnchor.constraint(equalToConstant: width).isActive = true
        childView.heightAnchor.constraint(equalToConstant: number(child["height"]!)).isActive = true
        childView.leadingAnchor.constraint(equalTo: root.leadingAnchor, constant: number(parent["x"]!)).isActive = true
        childView.topAnchor.constraint(equalTo: root.topAnchor, constant: number(child["y"]!)).isActive = true
        semantic["probe"] = "constrain-points"
        semantic["resolved"] = width
        semantic["proposed"] = proposed
        semantic["backend"] = "layer-render"
    case "order-layers":
        let rects = authored["rects"] as! [String: Any]
        let depth = fields["depth"] as! [String: Any]
        var views: [UIView] = []
        for name in strings(fields["children"]!) {
            let rect = rects[name] as! [String: Any]
            let view = UIView(frame: CGRect(x: number(rect["x"]!), y: number(rect["y"]!), width: number(rect["width"]!), height: number(rect["height"]!)))
            view.backgroundColor = kitColor(rect["color"] as! String)
            view.layer.zPosition = number(depth[name]!)
            root.addSubview(view)
            views.append(view)
        }
        for view in views.sorted(by: { $0.layer.zPosition < $1.layer.zPosition }) {
            root.bringSubviewToFront(view)
        }
        semantic["depth"] = depth
    default:
        throw CocoaError(.coderInvalidValue)
    }
    return try packaged(renderLayer(root, size: viewport), kind: "uikit-layer-render", semantic: semantic, viewport: viewport)
}

final class RowSource: NSObject, UITableViewDataSource {
    let rows: [(key: String, title: String, color: UIColor)]
    init(_ rows: [(String, String, UIColor)]) { self.rows = rows }
    func tableView(_ tableView: UITableView, numberOfRowsInSection section: Int) -> Int { rows.count }
    func tableView(_ tableView: UITableView, cellForRowAt indexPath: IndexPath) -> UITableViewCell {
        let cell = tableView.dequeueReusableCell(withIdentifier: "row", for: indexPath)
        let row = rows[indexPath.row]
        cell.accessibilityIdentifier = row.key
        var content = cell.defaultContentConfiguration()
        content.text = row.title
        content.image = UIImage.chip(row.color)
        content.textProperties.font = .systemFont(ofSize: 17)
        cell.contentConfiguration = content
        return cell
    }
}

extension UIImage {
    static func chip(_ color: UIColor) -> UIImage {
        let format = UIGraphicsImageRendererFormat()
        format.scale = 1
        format.opaque = true
        return UIGraphicsImageRenderer(size: CGSize(width: 12, height: 12), format: format).image { context in
            color.setFill()
            context.fill(CGRect(x: 0, y: 0, width: 12, height: 12))
        }
    }
}
