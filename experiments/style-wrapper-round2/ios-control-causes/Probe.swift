import SwiftUI
import UIKit

// SwiftUI reads sourceDeclaration.values. UIKit reads plan.fields and the fixed
// box and fontSize that lowering dropped. Bitmaps are taken before any
// sendActions call. No content inset or corner radius is assigned.
@main struct Probe {
    @MainActor static func main() throws {
        let directory = URL(fileURLWithPath: CommandLine.arguments[1], isDirectory: true)
        let data = try Data(contentsOf: directory.appendingPathComponent("plan.json"))
        let document = try JSONSerialization.jsonObject(with: data) as! [String: Any]
        let viewports = document["viewports"] as! [[String: Any]]
        let cases = document["cases"] as! [[String: Any]]
        var records: [[String: Any]] = []
        for item in cases {
            for viewport in viewports {
                let width = number(viewport["width"]!)
                let height = number(viewport["height"]!)
                let size = CGSize(width: width, height: height)
                for pass in ["a", "b"] {
                    print("render \(item["id"] as! String) \(Int(width)) \(pass)")
                    fflush(stdout)
                    let reference = try renderReference(item: item, viewport: size)
                    let candidate = try renderCandidate(item: item, viewport: size)
                    let stem = "\(item["id"] as! String)-\(Int(width))-\(pass)"
                    try reference.png.write(to: directory.appendingPathComponent("swiftui-\(stem).png"))
                    try candidate.png.write(to: directory.appendingPathComponent("uikit-\(stem).png"))
                    records.append([
                        "id": item["id"] as! String,
                        "meaning": item["meaning"] as! String,
                        "role": item["role"] as! String,
                        "width": Int(width),
                        "height": Int(height),
                        "pass": pass,
                        "swiftui": reference.meta,
                        "uikit": candidate.meta,
                    ])
                }
            }
        }
        let output: [String: Any] = [
            "screen": screenFacts(),
            "simulatedUserTouch": simulatedTouchReport(),
            "renders": records,
        ]
        try JSONSerialization.data(withJSONObject: output, options: [.prettyPrinted, .sortedKeys])
            .write(to: directory.appendingPathComponent("renders.json"))
    }
}

struct Rendered {
    var png: Data
    var meta: [String: Any]
}

final class ProbeBox {
    var enabled: Bool?
    var fires = 0
}

final class FireBox: NSObject {
    var count = 0
    @objc func fire() { count += 1 }
}

struct EnabledReader: View {
    @Environment(\.isEnabled) private var enabled
    let box: ProbeBox
    var body: some View {
        Color.clear.frame(width: 0, height: 0)
            .onAppear { box.enabled = enabled }
            .onChange(of: enabled) { _, newValue in box.enabled = newValue }
    }
}

func number(_ value: Any) -> Double { (value as! NSNumber).doubleValue }
func flag(_ value: Any) -> Bool {
    if let value = value as? Bool { return value }
    return (value as! NSNumber).boolValue
}

func jsonRect(_ rect: CGRect) -> [String: Double] {
    ["x": rect.origin.x, "y": rect.origin.y, "width": rect.size.width, "height": rect.size.height]
}

func edge(_ insets: UIEdgeInsets) -> [String: Double] {
    ["top": insets.top, "left": insets.left, "bottom": insets.bottom, "right": insets.right]
}

func directional(_ insets: NSDirectionalEdgeInsets) -> [String: Double] {
    ["top": insets.top, "leading": insets.leading, "bottom": insets.bottom, "trailing": insets.trailing]
}

func gap(_ inner: CGRect, _ outer: CGRect) -> [String: Double] {
    [
        "top": inner.minY - outer.minY,
        "left": inner.minX - outer.minX,
        "bottom": outer.maxY - inner.maxY,
        "right": outer.maxX - inner.maxX,
    ]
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

func findAll<T: UIView>(_ root: UIView, _ type: T.Type, into list: inout [T]) {
    if let found = root as? T { list.append(found) }
    root.subviews.forEach { findAll($0, type, into: &list) }
}

func describe(_ color: UIColor?, trait: UITraitCollection) -> Any {
    guard let color else { return NSNull() }
    let resolved = color.resolvedColor(with: trait)
    var red: CGFloat = 0, green: CGFloat = 0, blue: CGFloat = 0, alpha: CGFloat = 0
    guard resolved.getRed(&red, green: &green, blue: &blue, alpha: &alpha) else {
        return ["description": resolved.description]
    }
    return ["r": Double(red), "g": Double(green), "b": Double(blue), "a": Double(alpha)]
}

func fontFacts(_ font: UIFont?) -> Any {
    guard let font else { return NSNull() }
    return [
        "name": font.fontName,
        "pointSize": Double(font.pointSize),
        "lineHeight": Double(font.lineHeight),
        "ascender": Double(font.ascender),
        "descender": Double(font.descender),
        "capHeight": Double(font.capHeight),
        "leading": Double(font.leading),
    ]
}

func ancestors(of view: UIView, root: UIView) -> [[String: Any]] {
    var rows: [[String: Any]] = []
    var cursor: UIView? = view
    var depth = 0
    while let current = cursor, rows.count < 8 {
        rows.append([
            "class": String(describing: type(of: current)),
            "depth": depth,
            "frame": jsonRect(current.convert(current.bounds, to: root)),
        ])
        if current === root { break }
        cursor = current.superview
        depth += 1
    }
    return rows
}

func instanceID(_ object: AnyObject) -> String {
    String(UInt(bitPattern: ObjectIdentifier(object)))
}

func screenFacts() -> [String: Any] {
    let screen = UIScreen.main
    return [
        "scale": screen.scale,
        "bounds": jsonRect(screen.bounds),
        "nativeBounds": jsonRect(screen.nativeBounds),
        "locale": Locale.current.identifier,
        "processPreferredContentSize": UIApplication.shared.preferredContentSizeCategory.rawValue,
    ]
}

func simulatedTouchReport() -> [String: Any] {
    let touch = UITouch()
    return [
        "supported": false,
        "method": "public UITouch()",
        "phase": touch.phase.rawValue,
        "viewIsNil": touch.view == nil,
        "windowIsNil": touch.window == nil,
        "sentToControl": false,
        "privateSelectorsInvoked": false,
        "reason": "UITouch has no public initializer that sets a window, view, phase, or location. The default instance was not passed to beginTracking, touchesBegan, touchesEnded, or sendEvent. An XCUITest tap is a separate process.",
    ]
}

func location(of item: [String: Any]) -> Any {
    ((item["fact"] as! [String: Any])["source"] as! [String: Any])["location"] as Any
}

func require(_ condition: Bool, _ message: String) throws {
    if !condition { throw CocoaError(.coderInvalidValue, userInfo: [NSLocalizedDescriptionKey: message]) }
}

@MainActor func hostRender<V: View>(_ view: V, viewport: CGSize, settle: (UIView) -> [String: Any], finish: (UIView) -> [String: Any]) throws -> Rendered {
    let host = UIHostingController(rootView: canvas(view, viewport: viewport))
    host.safeAreaRegions = []
    host.view.backgroundColor = .white
    let window = UIWindow(frame: CGRect(origin: .zero, size: viewport))
    window.overrideUserInterfaceStyle = .light
    window.backgroundColor = .white
    window.rootViewController = host
    window.makeKeyAndVisible()
    host.view.frame = window.bounds
    RunLoop.current.run(until: Date().addingTimeInterval(0.2))
    host.view.layoutIfNeeded()
    pinScale(host.view)
    var semantic = settle(host.view)
    RunLoop.current.run(until: Date().addingTimeInterval(0.08))
    let image = renderLayer(host.view, size: viewport)
    semantic["dispatch"] = finish(host.view)
    semantic["capture"] = "hosting-layer"
    window.isHidden = true
    return try packaged(image, kind: "swiftui-hosting-layer", semantic: semantic, viewport: viewport)
}

@MainActor func kitRender(viewport: CGSize, build: (UIView) -> UIView, settle: (UIView, UIView) -> [String: Any], finish: (UIView) -> [String: Any]) throws -> Rendered {
    let window = UIWindow(frame: CGRect(origin: .zero, size: viewport))
    window.overrideUserInterfaceStyle = .light
    window.backgroundColor = .white
    let root = UIView(frame: window.bounds)
    root.backgroundColor = .white
    root.insetsLayoutMarginsFromSafeArea = false
    window.addSubview(root)
    window.makeKeyAndVisible()
    let control = build(root)
    root.addSubview(control)
    RunLoop.current.run(until: Date().addingTimeInterval(0.05))
    root.layoutIfNeeded()
    pinScale(root)
    var semantic = settle(root, control)
    semantic["rootSafeArea"] = edge(root.safeAreaInsets)
    let image = renderLayer(root, size: viewport)
    semantic["dispatch"] = finish(control)
    semantic["capture"] = "layer-render"
    window.isHidden = true
    return try packaged(image, kind: "uikit-layer-render", semantic: semantic, viewport: viewport)
}

func fieldGeometry(_ field: UITextField, root: UIView, sourceText: String) -> [String: Any] {
    let trait = field.traitCollection
    let font = field.font
    let textRect = field.convert(field.textRect(forBounds: field.bounds), to: root)
    let placeholderRect = field.convert(field.placeholderRect(forBounds: field.bounds), to: root)
    let editingRect = field.convert(field.editingRect(forBounds: field.bounds), to: root)
    let borderRect = field.convert(field.borderRect(forBounds: field.bounds), to: root)
    let control = field.convert(field.bounds, to: root)
    let visible = (field.text ?? "").isEmpty ? placeholderRect : textRect
    let ascender = font?.ascender ?? 0
    let shown = (field.text ?? "").isEmpty ? ((field.placeholder ?? "").isEmpty ? "none" : "placeholder") : "text"
    return [
        "class": String(describing: type(of: field)),
        "instance": instanceID(field),
        "borderStyle": field.borderStyle.rawValue,
        "enabled": field.isEnabled,
        "userInteractionEnabled": field.isUserInteractionEnabled,
        "alpha": Double(field.alpha),
        "firstResponder": field.isFirstResponder,
        "textValue": field.text ?? "",
        "placeholder": field.placeholder ?? "",
        "expectedText": sourceText,
        "font": fontFacts(font),
        "textColor": describe(field.textColor, trait: trait),
        "backgroundColor": describe(field.backgroundColor, trait: trait),
        "alignmentRectInsets": edge(field.alignmentRectInsets),
        "layoutMargins": edge(field.layoutMargins),
        "layerCornerRadius": Double(field.layer.cornerRadius),
        "layerBorderWidth": Double(field.layer.borderWidth),
        "control": jsonRect(control),
        "textRect": jsonRect(textRect),
        "placeholderRect": jsonRect(placeholderRect),
        "editingRect": jsonRect(editingRect),
        "borderRect": jsonRect(borderRect),
        "text": shown == "none" ? jsonRect(placeholderRect) : jsonRect(visible),
        "visibleGlyphSource": shown,
        "baseline": Double(visible.minY + ascender),
        "baselineFromControlTop": Double(visible.minY + ascender - control.minY),
        "textInsetFromControl": gap(visible, control),
        "borderInsetFromControl": gap(borderRect, control),
        "ancestors": ancestors(of: field, root: root),
    ]
}

func buttonGeometry(_ button: UIButton, root: UIView) -> [String: Any] {
    let trait = button.traitCollection
    let control = button.convert(button.bounds, to: root)
    let label = button.titleLabel
    let font = label?.font
    let titleBounds = label.map { $0.textRect(forBounds: $0.bounds, limitedToNumberOfLines: 1) } ?? .zero
    let titleRect = label.map { $0.convert(titleBounds, to: root) } ?? .zero
    let ascender = font?.ascender ?? 0
    var configurationFacts: [String: Any] = ["assigned": button.configuration != nil]
    if let configuration = button.configuration {
        configurationFacts["contentInsets"] = directional(configuration.contentInsets)
        configurationFacts["titlePadding"] = Double(configuration.titlePadding)
        configurationFacts["imagePadding"] = Double(configuration.imagePadding)
        configurationFacts["cornerStyle"] = String(describing: configuration.cornerStyle)
        configurationFacts["buttonSize"] = String(describing: configuration.buttonSize)
        configurationFacts["title"] = configuration.title ?? ""
        configurationFacts["backgroundCornerRadius"] = Double(configuration.background.cornerRadius)
        configurationFacts["backgroundStrokeWidth"] = Double(configuration.background.strokeWidth)
        configurationFacts["backgroundColor"] = describe(configuration.background.backgroundColor, trait: trait)
        configurationFacts["strokeColor"] = describe(configuration.background.strokeColor, trait: trait)
        configurationFacts["baseForegroundColor"] = describe(configuration.baseForegroundColor, trait: trait)
        configurationFacts["baseBackgroundColor"] = describe(configuration.baseBackgroundColor, trait: trait)
    }
    return [
        "class": String(describing: type(of: button)),
        "instance": instanceID(button),
        "buttonType": button.buttonType.rawValue,
        "role": button.role.rawValue,
        "enabled": button.isEnabled,
        "userInteractionEnabled": button.isUserInteractionEnabled,
        "alpha": Double(button.alpha),
        "title": button.title(for: .normal) ?? "",
        "currentTitle": button.currentTitle ?? "",
        "font": fontFacts(font),
        "titleColorNormal": describe(button.titleColor(for: .normal), trait: trait),
        "titleColorDisabled": describe(button.titleColor(for: .disabled), trait: trait),
        "backgroundColor": describe(button.backgroundColor, trait: trait),
        "contentEdgeInsets": edge(button.contentEdgeInsets),
        "titleEdgeInsets": edge(button.titleEdgeInsets),
        "alignmentRectInsets": edge(button.alignmentRectInsets),
        "intrinsicContentSize": ["width": Double(button.intrinsicContentSize.width), "height": Double(button.intrinsicContentSize.height)],
        "configuration": configurationFacts,
        "control": jsonRect(control),
        "titleLabelFrame": (label.map { jsonRect($0.convert($0.bounds, to: root)) } as Any?) ?? NSNull(),
        "text": jsonRect(titleRect),
        "visibleGlyphSource": (button.currentTitle ?? "").isEmpty ? "none" : "title",
        "baseline": Double(titleRect.minY + ascender),
        "baselineFromControlTop": Double(titleRect.minY + ascender - control.minY),
        "textInsetFromControl": gap(titleRect, control),
        "ancestors": ancestors(of: button, root: root),
        "adjustsImageWhenDisabled": button.adjustsImageWhenDisabled,
    ]
}

func hitFacts(_ control: UIView) -> [String: Any] {
    let point = CGPoint(x: control.bounds.midX, y: control.bounds.midY)
    let hit = control.hitTest(point, with: nil)
    return [
        "pointInside": control.point(inside: point, with: nil),
        "hitTestClass": hit.map { String(describing: type(of: $0)) } ?? NSNull(),
        "hitTestIsSelf": hit === control,
    ]
}

func sendActions(on button: UIButton?, closure: ProbeBox?) -> [String: Any] {
    guard let button else {
        return [
            "method": "sendActions",
            "event": "touchUpInside",
            "supported": false,
            "swiftuiClosureFired": 0,
            "reason": "No UIButton in the hosted hierarchy. The SwiftUI action was not called from this process.",
        ]
    }
    let sink = FireBox()
    button.addTarget(sink, action: #selector(FireBox.fire), for: .touchUpInside)
    let closureBefore = closure?.fires ?? 0
    button.sendActions(for: .touchUpInside)
    var result: [String: Any] = [
        "method": "sendActions",
        "event": "touchUpInside",
        "supported": true,
        "enabled": button.isEnabled,
        "userInteractionEnabled": button.isUserInteractionEnabled,
        "alpha": Double(button.alpha),
        "targetFired": sink.count,
        "swiftuiClosureObserved": closure != nil,
        "swiftuiClosureFired": (closure?.fires ?? 0) - closureBefore,
        "actionTokenInvoked": false,
    ]
    result.merge(hitFacts(button)) { _, new in new }
    return result
}

@MainActor func renderReference(item: [String: Any], viewport: CGSize) throws -> Rendered {
    let source = item["sourceDeclaration"] as! [String: Any]
    let values = source["values"] as! [String: Any]
    let operation = source["operation"] as! String
    let whereFrom = location(of: item)
    switch operation {
    case "TextField":
        let box = values["box"] as! [String: Any]
        let expected = values["value"] as! String
        let field = TextField(values["hint"] as! String, text: .constant(expected))
            .font(.system(size: number(values["fontSize"]!)))
            .textFieldStyle(.roundedBorder)
            .disabled(!flag(values["enabled"]!))
            .frame(width: number(box["width"]!))
            .padding(.leading, number(box["x"]!))
            .padding(.top, number(box["y"]!))
        return try hostRender(field, viewport: viewport, settle: { root in
            var fields: [UITextField] = []
            findAll(root, UITextField.self, into: &fields)
            let match = fields.first { ($0.text ?? "") == expected } ?? fields.first
            guard let match else { fatalError("swiftui text field missing") }
            if (match.text ?? "") != expected { fatalError("swiftui text \(match.text ?? "nil") expected \(expected)") }
            if (match.placeholder ?? "") != (values["hint"] as! String) { fatalError("swiftui placeholder \(match.placeholder ?? "nil")") }
            var geometry = fieldGeometry(match, root: root, sourceText: expected)
            geometry["found"] = fields.count
            return ["operation": operation, "location": whereFrom, "input": "sourceDeclaration.values", "geometry": geometry]
        }, finish: { _ in
            ["applicable": false, "reason": "control.edit has no action"]
        })
    case "Button":
        let box = values["box"] as! [String: Any]
        let probe = ProbeBox()
        let button = Button(action: { probe.fires += 1 }) {
            Text(values["label"] as! String).font(.system(size: number(values["fontSize"]!))).background(EnabledReader(box: probe))
        }
        .buttonStyle(.bordered)
        .disabled(!flag(values["enabled"]!))
        .padding(.leading, number(box["x"]!))
        .padding(.top, number(box["y"]!))
        return try hostRender(button, viewport: viewport, settle: { root in
            var buttons: [UIButton] = []
            findAll(root, UIButton.self, into: &buttons)
            let match = buttons.first { $0.currentTitle == values["label"] as? String } ?? buttons.first
            var semantic: [String: Any] = [
                "operation": operation,
                "location": whereFrom,
                "input": "sourceDeclaration.values",
                "enabledEnvironment": probe.enabled as Any? ?? NSNull(),
                "label": values["label"] as! String,
                "actionToken": values["action"] as! String,
                "actionTokenInvoked": false,
                "buttonCount": buttons.count,
            ]
            if let match {
                semantic["geometry"] = buttonGeometry(match, root: root)
            } else {
                semantic["geometry"] = ["found": 0, "ancestors": ancestors(of: root, root: root)]
            }
            if probe.enabled != flag(values["enabled"]!) { fatalError("swiftui enabled \(String(describing: probe.enabled))") }
            return semantic
        }, finish: { root in
            var buttons: [UIButton] = []
            findAll(root, UIButton.self, into: &buttons)
            let match = buttons.first { $0.currentTitle == values["label"] as? String } ?? buttons.first
            return sendActions(on: match, closure: probe)
        })
    default:
        throw CocoaError(.coderInvalidValue)
    }
}

@MainActor func renderCandidate(item: [String: Any], viewport: CGSize) throws -> Rendered {
    let plan = item["plan"] as! [String: Any]
    let fields = plan["fields"] as! [String: Any]
    let fixed = item["fixed"] as! [String: Any]
    let box = fixed["box"] as! [String: Any]
    let frame = CGRect(x: number(box["x"]!), y: number(box["y"]!), width: number(box["width"]!), height: number(box["height"]!))
    let fontSize = number(fixed["fontSize"]!)
    let operation = plan["operation"] as! String
    let whereFrom = location(of: item)
    switch operation {
    case "text-field":
        let expected = fields["value"] as! String
        return try kitRender(viewport: viewport, build: { _ in
            let field = UITextField(frame: frame)
            field.font = .systemFont(ofSize: fontSize)
            field.borderStyle = .roundedRect
            field.placeholder = fields["hint"] as? String
            field.text = expected
            field.isEnabled = flag(fields["enabled"]!)
            return field
        }, settle: { root, control in
            let field = control as! UITextField
            tryRequire(field.text ?? "" == expected, "candidate text \(field.text ?? "")")
            var geometry = fieldGeometry(field, root: root, sourceText: expected)
            geometry["found"] = 1
            return [
                "operation": operation,
                "location": whereFrom,
                "input": "plan.fields",
                "geometry": geometry,
            ]
        }, finish: { _ in
            ["applicable": false, "reason": "control.edit has no action"]
        })
    case "button":
        let model = item["buttonModel"] as! String
        let label = fields["label"] as! String
        return try kitRender(viewport: viewport, build: { _ in
            let button: UIButton
            if model == "legacy-system" {
                let legacy = UIButton(type: .system)
                legacy.setTitle(label, for: .normal)
                legacy.titleLabel?.font = .systemFont(ofSize: fontSize)
                button = legacy
            } else if model == "configuration-bordered" {
                var configuration = UIButton.Configuration.bordered()
                configuration.title = label
                configuration.titleTextAttributesTransformer = UIConfigurationTextAttributesTransformer { incoming in
                    var outgoing = incoming
                    outgoing.font = .systemFont(ofSize: fontSize)
                    return outgoing
                }
                button = UIButton(configuration: configuration)
            } else {
                fatalError(model)
            }
            button.isEnabled = flag(fields["enabled"]!)
            button.frame = frame
            button.setNeedsUpdateConfiguration()
            return button
        }, settle: { root, control in
            let button = control as! UIButton
            button.layoutIfNeeded()
            let legacyTitle = button.title(for: .normal) ?? ""
            let configuredTitle = button.configuration?.title ?? ""
            let visibleTitle = button.currentTitle ?? ""
            let resolved = model == "configuration-bordered" ? (visibleTitle.isEmpty ? configuredTitle : visibleTitle) : legacyTitle
            if resolved != label {
                fatalError("candidate title model \(model) legacy '\(legacyTitle)' configured '\(configuredTitle)' current '\(visibleTitle)'")
            }
            tryRequire(button.isEnabled == flag(fields["enabled"]!), "candidate enabled")
            var geometry = buttonGeometry(button, root: root)
            geometry["buttonModel"] = model
            geometry["frameAssignedFromFixedBox"] = jsonRect(frame)
            return [
                "operation": operation,
                "location": whereFrom,
                "input": "plan.fields",
                "buttonModel": model,
                "actionToken": fields["action"] as! String,
                "actionTokenInvoked": false,
                "geometry": geometry,
            ]
        }, finish: { control in
            sendActions(on: control as? UIButton, closure: nil)
        })
    default:
        throw CocoaError(.coderInvalidValue)
    }
}

func tryRequire(_ condition: Bool, _ message: String) {
    if !condition { fatalError(message) }
}
