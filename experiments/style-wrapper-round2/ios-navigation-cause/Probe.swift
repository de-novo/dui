import SwiftUI
import UIKit

// SwiftUI reads authored destination, arguments, colors, and probe.
// UIKit reads plan.fields and plan.probe. Colors stay on authored because
// the lowered plan has none. safeAreaRegions stays empty on every arm.
// The matrix stack matches the neutral-matrix NavigationStack. Install
// `initial` builds the stack already at the destination and does not push.
@main struct Probe {
    @MainActor static func main() throws {
        let directory = URL(fileURLWithPath: CommandLine.arguments[1], isDirectory: true)
        let data = try Data(contentsOf: directory.appendingPathComponent("plan.json"))
        let document = try JSONSerialization.jsonObject(with: data) as! [String: Any]
        let viewports = document["viewports"] as! [[String: Any]]
        let arms = document["arms"] as! [[String: Any]]
        var records: [[String: Any]] = []
        for item in arms {
            let authored = item["authored"] as! [String: Any]
            let plan = item["plan"] as! [String: Any]
            let sourceProbe = authored["probe"] as! [String: Any]
            let planProbe = plan["probe"] as! [String: Any]
            let fields = plan["fields"] as! [String: Any]
            if (plan["operation"] as! String) != "push-controller" { throw CocoaError(.coderInvalidValue) }
            if (authored["rootColor"] as! String) != "#e7e1d6" { throw CocoaError(.coderInvalidValue) }
            if (authored["detailColor"] as! String) != "#123a73" { throw CocoaError(.coderInvalidValue) }
            let sourceArgument = ((authored["arguments"] as! [String: Any])["id"] as! String)
            let planArgument = ((fields["arguments"] as! [String: Any])["id"] as! String)
            if sourceArgument != "oak" || planArgument != "oak" { throw CocoaError(.coderInvalidValue) }
            for viewport in viewports {
                let width = number(viewport["width"]!)
                let height = number(viewport["height"]!)
                let size = CGSize(width: width, height: height)
                for pass in ["a", "b"] {
                    print("render \(item["id"] as! String) \(Int(width)) \(pass)")
                    fflush(stdout)
                    let reference = try renderReference(
                        destination: authored["destination"] as! String,
                        argument: sourceArgument,
                        rootColor: authored["rootColor"] as! String,
                        detailColor: authored["detailColor"] as! String,
                        bar: sourceProbe["bar"] as! String,
                        underlap: sourceProbe["underlap"] as! String,
                        install: sourceProbe["install"] as! String,
                        viewport: size
                    )
                    let replay = try renderReplay(
                        destination: fields["destination"] as! String,
                        argument: planArgument,
                        rootColor: authored["rootColor"] as! String,
                        detailColor: authored["detailColor"] as! String,
                        bar: planProbe["bar"] as! String,
                        underlap: planProbe["underlap"] as! String,
                        install: planProbe["install"] as! String,
                        hosted: flag(planProbe["hosted"]!),
                        viewport: size
                    )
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
        try JSONSerialization.data(withJSONObject: ["renders": records], options: [.prettyPrinted, .sortedKeys])
            .write(to: directory.appendingPathComponent("renders.json"))
    }
}

struct Rendered {
    var png: Data
    var meta: [String: Any]
}

func number(_ value: Any) -> Double { (value as! NSNumber).doubleValue }
func flag(_ value: Any) -> Bool {
    if let value = value as? Bool { return value }
    return (value as! NSNumber).boolValue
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

@MainActor func hostRender<V: View>(_ view: V, viewport: CGSize, kind: String, settle: @MainActor (UIView) -> [String: Any]) throws -> Rendered {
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
    semantic["safeAreaRegions"] = host.safeAreaRegions.rawValue
    let image = renderLayer(host.view, size: viewport)
    window.isHidden = true
    return try packaged(image, kind: kind, semantic: semantic, viewport: viewport)
}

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

final class PathBox: ObservableObject {
    @Published var path: [String]
    init(path: [String]) { self.path = path }
}

struct MatrixStack: View {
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

struct BarStack: View {
    @ObservedObject var box: PathBox
    var root: String
    var detail: String
    var hidden: Bool
    var body: some View {
        NavigationStack(path: $box.path) {
            matrixRoot(root)
                .toolbar(hidden ? .hidden : .visible, for: .navigationBar)
                .navigationDestination(for: String.self) { value in
                    matrixDetail(detail, value)
                        .toolbar(hidden ? .hidden : .visible, for: .navigationBar)
                }
        }
    }
}

struct UnderlapStack: View {
    @ObservedObject var box: PathBox
    var root: String
    var detail: String
    var body: some View {
        NavigationStack(path: $box.path) {
            ZStack(alignment: .topLeading) {
                Text("ROOT").font(.system(size: 17)).padding(12)
                ScreenMarker(token: "ROOT").frame(width: 4, height: 4)
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
            .background(swiftColor(root).ignoresSafeArea())
            .navigationDestination(for: String.self) { value in
                ZStack(alignment: .topLeading) {
                    Text(value).font(.system(size: 17)).foregroundStyle(.white).padding(12)
                    ScreenMarker(token: value).frame(width: 4, height: 4)
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
                .background(swiftColor(detail).ignoresSafeArea())
            }
        }
    }
}

struct RespectStack: View {
    @ObservedObject var box: PathBox
    var root: String
    var detail: String
    var canvas: String
    var body: some View {
        NavigationStack(path: $box.path) {
            matrixRoot(root)
                .toolbarBackground(swiftColor(canvas), for: .navigationBar)
                .toolbarBackground(.visible, for: .navigationBar)
                .navigationDestination(for: String.self) { value in
                    matrixDetail(detail, value)
                        .toolbarBackground(swiftColor(canvas), for: .navigationBar)
                        .toolbarBackground(.visible, for: .navigationBar)
                }
        }
    }
}

func matrixRoot(_ root: String) -> some View {
    ZStack(alignment: .topLeading) {
        swiftColor(root)
        Text("ROOT").font(.system(size: 17)).padding(12)
        ScreenMarker(token: "ROOT").frame(width: 4, height: 4)
    }
}

func matrixDetail(_ detail: String, _ value: String) -> some View {
    ZStack(alignment: .topLeading) {
        swiftColor(detail)
        Text(value).font(.system(size: 17)).foregroundStyle(.white).padding(12)
        ScreenMarker(token: value).frame(width: 4, height: 4)
    }
}

func rectJSON(_ rect: CGRect) -> [String: Double] {
    ["x": Double(rect.minX), "y": Double(rect.minY), "width": Double(rect.width), "height": Double(rect.height)]
}

func insetsJSON(_ insets: UIEdgeInsets) -> [String: Double] {
    ["top": Double(insets.top), "left": Double(insets.left), "bottom": Double(insets.bottom), "right": Double(insets.right)]
}

func sizeClass(_ value: UIUserInterfaceSizeClass) -> String {
    switch value {
    case .compact: return "compact"
    case .regular: return "regular"
    default: return "unspecified"
    }
}

func interfaceStyle(_ value: UIUserInterfaceStyle) -> String {
    switch value {
    case .light: return "light"
    case .dark: return "dark"
    default: return "unspecified"
    }
}

func edgeNames(_ edge: UIRectEdge) -> [String] {
    if edge == .all { return ["all"] }
    var names: [String] = []
    if edge.contains(.top) { names.append("top") }
    if edge.contains(.left) { names.append("left") }
    if edge.contains(.bottom) { names.append("bottom") }
    if edge.contains(.right) { names.append("right") }
    return names.isEmpty ? ["none"] : names
}

func colorJSON(_ color: UIColor?, traits: UITraitCollection) -> String {
    guard let color else { return "none" }
    let resolved = color.resolvedColor(with: traits)
    var red: CGFloat = 0, green: CGFloat = 0, blue: CGFloat = 0, alpha: CGFloat = 0
    if resolved.getRed(&red, green: &green, blue: &blue, alpha: &alpha) {
        return String(format: "#%02x%02x%02x@%.2f", Int((red * 255).rounded()), Int((green * 255).rounded()), Int((blue * 255).rounded()), Double(alpha))
    }
    return "unresolved"
}

func navigationController(from root: UIView) -> UINavigationController? {
    var queue = [root]
    var seen = 0
    while !queue.isEmpty && seen < 800 {
        let view = queue.removeFirst()
        seen += 1
        var responder: UIResponder? = view
        var hops = 0
        while let current = responder, hops < 24 {
            if let navigation = current as? UINavigationController { return navigation }
            responder = current.next
            hops += 1
        }
        queue.append(contentsOf: view.subviews)
    }
    return nil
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

func geometry(of host: UIView, argument: String) -> [String: Any] {
    var result: [String: Any] = [
        "frame": rectJSON(host.bounds),
        "hostSafeArea": insetsJSON(host.safeAreaInsets),
    ]
    if let window = host.window {
        result["window"] = [
            "x": Double(window.bounds.minX),
            "y": Double(window.bounds.minY),
            "width": Double(window.bounds.width),
            "height": Double(window.bounds.height),
            "safeArea": insetsJSON(window.safeAreaInsets),
            "horizontalSizeClass": sizeClass(window.traitCollection.horizontalSizeClass),
            "verticalSizeClass": sizeClass(window.traitCollection.verticalSizeClass),
            "style": interfaceStyle(window.traitCollection.userInterfaceStyle),
        ]
    } else {
        result["window"] = "none"
    }
    guard let navigation = navigationController(from: host) else {
        result["navigation"] = "missing"
        result["bar"] = ["present": false, "hidden": true, "translucent": false, "x": 0, "y": 0, "width": 0, "height": 0, "background": "none"]
        return result
    }
    let bar = navigation.navigationBar
    let barFrame = bar.convert(bar.bounds, to: host)
    result["navigation"] = NSStringFromClass(type(of: navigation))
    result["navigationView"] = rectJSON(navigation.view.convert(navigation.view.bounds, to: host))
    result["bar"] = [
        "present": true,
        "hidden": bar.isHidden,
        "translucent": bar.isTranslucent,
        "x": Double(barFrame.minX),
        "y": Double(barFrame.minY),
        "width": Double(barFrame.width),
        "height": Double(barFrame.height),
        "background": colorJSON(bar.standardAppearance.backgroundColor, traits: bar.traitCollection),
    ]
    if let top = navigation.topViewController, let view = top.view {
        let frame = view.convert(view.bounds, to: host)
        result["topView"] = [
            "x": Double(frame.minX),
            "y": Double(frame.minY),
            "width": Double(frame.width),
            "height": Double(frame.height),
            "safeArea": insetsJSON(view.safeAreaInsets),
            "additionalSafeArea": insetsJSON(top.additionalSafeAreaInsets),
            "edges": edgeNames(top.edgesForExtendedLayout),
            "extendedOpaqueBars": top.extendedLayoutIncludesOpaqueBars,
            "class": NSStringFromClass(type(of: view)),
        ]
        result["titles"] = navigation.viewControllers.map { $0.title ?? "" }
        var chain: [[String: Any]] = []
        var cursor: UIView? = view
        var hops = 0
        while let current = cursor, hops < 8 {
            let ancestor = current.convert(current.bounds, to: host)
            chain.append([
                "class": NSStringFromClass(type(of: current)),
                "x": Double(ancestor.minX),
                "y": Double(ancestor.minY),
                "width": Double(ancestor.width),
                "height": Double(ancestor.height),
            ])
            if current === host { break }
            cursor = current.superview
            hops += 1
        }
        result["ancestors"] = chain
    }
    return result
}

func installName(_ install: String, destination: String) -> String {
    if install == "initial" { return "initial-path" }
    return destination == "detail" ? "push-after-appear" : "no-push"
}

@MainActor func renderReference(destination: String, argument: String, rootColor: String, detailColor: String, bar: String, underlap: String, install: String, viewport: CGSize) throws -> Rendered {
    let initial = install == "initial" && destination == "detail"
    let box = PathBox(path: initial ? [argument] : [])
    let view: AnyView
    if bar == "default" && underlap == "default" {
        view = AnyView(MatrixStack(box: box, root: rootColor, detail: detailColor))
    } else if underlap == "background" {
        view = AnyView(UnderlapStack(box: box, root: rootColor, detail: detailColor))
    } else if underlap == "respect" {
        view = AnyView(RespectStack(box: box, root: rootColor, detail: detailColor, canvas: "#ffffff"))
    } else if bar == "hidden" || bar == "visible" {
        view = AnyView(BarStack(box: box, root: rootColor, detail: detailColor, hidden: bar == "hidden"))
    } else {
        throw CocoaError(.coderInvalidValue)
    }
    return try hostRender(view, viewport: viewport, kind: "swiftui-hosting-layer") { root in
        root.layoutIfNeeded()
        let first = observedScreen(in: root, argument: argument)
        var readings = [first.name]
        var pushed = false
        var last = first
        if install == "initial" {
            RunLoop.current.run(until: Date().addingTimeInterval(0.35))
            root.layoutIfNeeded()
            last = observedScreen(in: root, argument: argument)
            readings.append(last.name)
        } else if destination == "detail" {
            var transaction = Transaction()
            transaction.disablesAnimations = true
            withTransaction(transaction) { box.path = [argument] }
            pushed = true
            RunLoop.current.run(until: Date().addingTimeInterval(0.35))
            root.layoutIfNeeded()
            last = observedScreen(in: root, argument: argument)
            readings.append(last.name)
        }
        var semantic: [String: Any] = [
            "operation": "NavigationLink",
            "native": "NavigationStack",
            "destination": destination,
            "argument": argument,
            "probeBar": bar,
            "probeUnderlap": underlap,
            "probeInstall": install,
            "install": installName(install, destination: destination),
            "pushed": pushed,
            "visible": readings.last ?? "unknown",
            "readings": readings,
            "labels": last.tokens,
            "scope": last.scope,
        ]
        semantic["geometry"] = geometry(of: root, argument: argument)
        return semantic
    }
}

func screenController(color: String, title: String, token: String, lightText: Bool) -> UIViewController {
    let controller = UIViewController()
    controller.view.backgroundColor = kitColor(color)
    controller.view.accessibilityIdentifier = token
    controller.title = title
    let label = UILabel(frame: CGRect(x: 12, y: 12, width: 120, height: 24))
    label.text = title
    label.font = .systemFont(ofSize: 17)
    if lightText { label.textColor = .white }
    controller.view.addSubview(label)
    return controller
}

func applyChrome(_ navigation: UINavigationController, bar: String, underlap: String) {
    switch bar {
    case "hidden":
        navigation.setNavigationBarHidden(true, animated: false)
    case "visible":
        navigation.setNavigationBarHidden(false, animated: false)
    default:
        break
    }
    switch underlap {
    case "extend":
        navigation.navigationBar.isTranslucent = true
        let appearance = UINavigationBarAppearance()
        appearance.configureWithTransparentBackground()
        navigation.navigationBar.standardAppearance = appearance
        navigation.navigationBar.scrollEdgeAppearance = appearance
        navigation.navigationBar.compactAppearance = appearance
        navigation.navigationBar.compactScrollEdgeAppearance = appearance
        for controller in navigation.viewControllers {
            controller.edgesForExtendedLayout = .all
            controller.extendedLayoutIncludesOpaqueBars = true
        }
    case "respect":
        navigation.navigationBar.isTranslucent = false
        let appearance = UINavigationBarAppearance()
        appearance.configureWithOpaqueBackground()
        appearance.backgroundColor = .white
        appearance.shadowColor = .clear
        navigation.navigationBar.standardAppearance = appearance
        navigation.navigationBar.scrollEdgeAppearance = appearance
        navigation.navigationBar.compactAppearance = appearance
        navigation.navigationBar.compactScrollEdgeAppearance = appearance
        for controller in navigation.viewControllers {
            controller.edgesForExtendedLayout = []
            controller.extendedLayoutIncludesOpaqueBars = false
        }
    default:
        break
    }
}

@MainActor func renderReplay(destination: String, argument: String, rootColor: String, detailColor: String, bar: String, underlap: String, install: String, hosted: Bool, viewport: CGSize) throws -> Rendered {
    let rootController = screenController(color: rootColor, title: "ROOT", token: "ROOT", lightText: false)
    let detailController = screenController(color: detailColor, title: argument, token: argument, lightText: true)
    let navigation: UINavigationController
    var readings: [String] = []
    var pushed = false
    if install == "initial" && destination == "detail" {
        navigation = UINavigationController()
        navigation.setViewControllers([rootController, detailController], animated: false)
    } else {
        navigation = UINavigationController(rootViewController: rootController)
    }
    navigation.view.frame = CGRect(origin: .zero, size: viewport)
    applyChrome(navigation, bar: bar, underlap: underlap)

    let wrapper = UIView(frame: CGRect(origin: .zero, size: viewport))
    wrapper.backgroundColor = .white
    var window: UIWindow?
    let rendered: UIView
    if hosted {
        let hostWindow = UIWindow(frame: CGRect(origin: .zero, size: viewport))
        hostWindow.backgroundColor = .white
        hostWindow.rootViewController = navigation
        hostWindow.makeKeyAndVisible()
        navigation.view.frame = hostWindow.bounds
        window = hostWindow
        rendered = navigation.view
        RunLoop.current.run(until: Date().addingTimeInterval(0.2))
    } else {
        wrapper.addSubview(navigation.view)
        rendered = wrapper
    }
    rendered.layoutIfNeeded()

    func currentName() -> String {
        let title = navigation.topViewController?.title ?? ""
        let observed = observedScreen(in: rendered, argument: argument)
        if observed.name != "unknown" { return observed.name }
        return title == argument ? "detail" : title == "ROOT" ? "root" : "unknown"
    }

    if install == "initial" {
        readings.append(currentName())
        if hosted { RunLoop.current.run(until: Date().addingTimeInterval(0.35)) }
        readings.append(currentName())
    } else if destination == "detail" {
        readings.append(currentName())
        navigation.pushViewController(detailController, animated: false)
        pushed = true
        applyChrome(navigation, bar: bar, underlap: underlap)
        if hosted { RunLoop.current.run(until: Date().addingTimeInterval(0.35)) }
        navigation.view.layoutIfNeeded()
        readings.append(currentName())
    } else {
        readings.append(currentName())
    }

    let observed = observedScreen(in: rendered, argument: argument)
    let semantic: [String: Any] = [
        "operation": "push-controller",
        "native": "UINavigationController",
        "destination": destination,
        "argument": argument,
        "probeBar": bar,
        "probeUnderlap": underlap,
        "probeInstall": install,
        "probeHosted": hosted,
        "install": installName(install, destination: destination),
        "pushed": pushed,
        "visible": readings.last ?? "unknown",
        "readings": readings,
        "labels": observed.tokens,
        "scope": observed.scope,
        "titles": navigation.viewControllers.map { $0.title ?? "" },
        "capture": hosted ? "window-layer" : "layer-render",
        "geometry": geometry(of: rendered, argument: argument),
    ]
    let image = renderLayer(rendered, size: viewport)
    window?.isHidden = true
    return try packaged(image, kind: "uikit-layer-render", semantic: semantic, viewport: viewport)
}
