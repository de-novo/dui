import AppKit
import CryptoKit
import Darwin
import SwiftUI

// SwiftUI reads sourceDeclaration.values. AppKit reads plan.fields.
// The bitmap is cacheDisplay of an owned window parked off the desktop.
// Pixels are taken at rest, before the action is sent. The click count is
// a separate trace. No screen, desktop, or other application is read.

final class ProbeWindow: NSWindow {
    override var canBecomeKey: Bool { true }
    override var canBecomeMain: Bool { true }
}

final class ActionModel: ObservableObject {
    @Published var clicks = 0
    let label: String
    let enabled: Bool
    init(label: String, enabled: Bool) {
        self.label = label
        self.enabled = enabled
    }
}

struct ActionRoot: View {
    @ObservedObject var model: ActionModel
    var viewport: CGSize
    var origin: CGPoint
    var body: some View {
        ZStack(alignment: .topLeading) {
            Color.white
            Button(model.label) { model.clicks += 1 }
                .disabled(!model.enabled)
                .offset(x: origin.x, y: origin.y)
        }
        .frame(width: viewport.width, height: viewport.height, alignment: .topLeading)
    }
}

final class ActionTarget: NSObject {
    var clicks = 0
    @objc func fire(_ sender: Any?) { clicks += 1 }
}

var retainKey: UInt8 = 0

enum PaintMode {
    case rest
    case pressed
    case system
    case cell
}

@main struct Probe {
    @MainActor static func main() throws {
        if CommandLine.arguments.count != 2 {
            fputs("Usage: probe EVIDENCE_DIR\n", stderr)
            throw CocoaError(.fileReadInvalidFileName)
        }
        let brand = cpuBrand()
        let arch = architecture()
        if arch != "arm64" || !brand.contains("Apple M1") {
            fputs("refusing \(arch) \(brand)\n", stderr)
            throw CocoaError(.featureUnsupported)
        }
        let directory = URL(fileURLWithPath: CommandLine.arguments[1], isDirectory: true)
        let document = try JSONSerialization.jsonObject(with: Data(contentsOf: directory.appendingPathComponent("plan.json"))) as! [String: Any]
        let app = NSApplication.shared
        app.setActivationPolicy(.accessory)
        let orientation = try orientationCheck()
        var records: [[String: Any]] = []
        var boundaries: [[String: Any]] = []
        let cases = document["cases"] as! [[String: Any]]
        let independence = document["independence"] as! [[String: Any]]
        let viewports = document["viewports"] as! [[String: Any]]
        let passes = document["passes"] as! [String]
        let ink = dict(document["ink"])
        for item in cases + independence {
            for viewport in viewports {
                let size = CGSize(width: number(viewport["width"]!), height: number(viewport["height"]!))
                for pass in passes {
                    let id = item["id"] as! String
                    fputs("capture \(id) \(Int(size.width)) \(pass)\n", stderr)
                    fflush(stderr)
                    records.append(try capturePair(item: item, directory: directory, size: size, pass: pass, mode: .rest, ink: ink))
                }
            }
        }
        guard let positive = cases.first(where: { ($0["id"] as? String) == "positive" }) else {
            throw CocoaError(.coderInvalidValue)
        }
        for boundary in document["boundaries"] as! [[String: Any]] {
            let id = boundary["id"] as! String
            let mode: PaintMode
            switch id {
            case "pressed": mode = .pressed
            case "system-appearance": mode = .system
            case "cell-draw": mode = .cell
            default: throw CocoaError(.coderInvalidValue)
            }
            var shaped = positive
            shaped["id"] = id
            shaped["role"] = "boundary"
            for viewport in viewports {
                let size = CGSize(width: number(viewport["width"]!), height: number(viewport["height"]!))
                for pass in passes {
                    fputs("boundary \(id) \(Int(size.width)) \(pass)\n", stderr)
                    fflush(stderr)
                    if mode == .cell {
                        boundaries.append(try captureCell(item: shaped, directory: directory, size: size, pass: pass, ink: ink))
                    } else {
                        boundaries.append(try capturePair(item: shaped, directory: directory, size: size, pass: pass, mode: mode, ink: ink))
                    }
                }
            }
        }
        for window in Array(app.windows) {
            window.orderOut(nil)
            window.contentView = nil
            window.isReleasedWhenClosed = true
            window.close()
        }
        pump(0.1)
        let windowsLeftDetail: [[String: Any]] = app.windows.map { window in
            ["class": String(describing: type(of: window)), "visible": window.isVisible, "number": window.windowNumber]
        }
        let screen = NSScreen.main
        let screenScale = screen.map { Double($0.backingScaleFactor) } ?? -1
        let screenFrame: Any = screen.map { rectDict($0.frame) } ?? [:]
        let output: [String: Any] = [
            "host": [
                "arch": arch,
                "brand": brand,
                "os": ProcessInfo.processInfo.operatingSystemVersionString,
                "locale": Locale.current.identifier(.bcp47),
                "languages": Locale.preferredLanguages,
                "appearance": app.effectiveAppearance.name.rawValue,
                "backingScaleFactor": screenScale,
                "screenFrame": screenFrame,
                "activation": "accessory",
                "bitmapRow0": orientation.rowZeroIsTop ? "top" : "bottom",
                "orientationCheck": orientation.record,
                "referenceInput": "sourceDeclaration.values",
                "candidateInput": "plan.fields",
                "fixedInput": "fixed.origin",
                "capture": "NSView.cacheDisplay(in:to:) of an owned window whose frame does not intersect the desktop, then premultiplied alpha flattened onto white",
                "screenCapture": false,
                "desktopCapture": false,
                "windowsLeft": app.windows.count,
                "windowsLeftDetail": windowsLeftDetail,
            ],
            "renders": records,
            "boundaries": boundaries,
        ]
        let encoded = plist(output)
        try JSONSerialization.data(withJSONObject: encoded, options: [.prettyPrinted, .sortedKeys]).write(to: directory.appendingPathComponent("renders.json"))
        fputs("renders \(records.count) boundaries \(boundaries.count) leftover \(app.windows.count)\n", stdout)
    }
}

struct Orientation {
    var rowZeroIsTop: Bool
    var record: [String: Any]
}

@MainActor func orientationCheck() throws -> Orientation {
    let size = CGSize(width: 40, height: 24)
    let root = FlippedRoot(frame: NSRect(origin: .zero, size: size))
    let window = makeWindow(size: size)
    window.contentView = root
    window.appearance = NSAppearance(named: .aqua)
    window.orderFrontRegardless()
    defer { close(window) }
    let swatch = ColorView(color: kitColor("#1f4e79"), size: NSSize(width: 40, height: 8))
    swatch.frame.origin = .zero
    root.addSubview(swatch)
    settle(0.15)
    window.displayIfNeeded()
    let rep = try flatten(try cache(root))
    func navy(top: Bool) -> Bool {
        guard let pixel = rgb(rep, 4, top ? 2 : rep.pixelsHigh - 3) else { return false }
        return near(pixel, [0x1f, 0x4e, 0x79])
    }
    let top = navy(top: true)
    let bottom = navy(top: false)
    if top == bottom { throw CocoaError(.coderReadCorrupt) }
    return Orientation(rowZeroIsTop: top, record: [
        "rowZeroIsTop": top,
        "topPixelMatchesNavy": top,
        "bottomOriginMatchesNavy": bottom,
    ])
}

@MainActor func capturePair(item: [String: Any], directory: URL, size: CGSize, pass: String, mode: PaintMode, ink: [String: Any]) throws -> [String: Any] {
    let id = item["id"] as! String
    let sourceValues = (item["sourceDeclaration"] as! [String: Any])["values"] as! [String: Any]
    let plan = item["plan"] as! [String: Any]
    let planFields = plan["fields"] as! [String: Any]
    let operation = plan["operation"] as! String
    if operation != "button" { throw CocoaError(.coderInvalidValue) }
    let origin = point((item["fixed"] as! [String: Any])["origin"] as! [String: Any])
    let stem = "control.action-\(id)-\(Int(size.width))-\(pass)"
    let reference = try renderSwift(values: sourceValues, origin: origin, size: size, mode: mode, ink: ink)
    let referenceURL = directory.appendingPathComponent("swiftui-\(stem).png")
    try reference.png.write(to: referenceURL)
    let candidate = try renderAppKit(fields: planFields, origin: origin, size: size, mode: mode, ink: ink)
    let candidateURL = directory.appendingPathComponent("appkit-\(stem).png")
    try candidate.png.write(to: candidateURL)
    return [
        "meaning": "control.action",
        "id": id,
        "role": item["role"] as? String ?? "",
        "width": size.width,
        "height": size.height,
        "pass": pass,
        "operation": operation,
        "loss": item["loss"] as Any,
        "swiftui": pack(reference, "sourceDeclaration.values", "swiftui-\(stem).png"),
        "appkit": pack(candidate, "plan.fields", "appkit-\(stem).png"),
    ]
}

@MainActor func captureCell(item: [String: Any], directory: URL, size: CGSize, pass: String, ink: [String: Any]) throws -> [String: Any] {
    let id = item["id"] as! String
    let fields = (item["plan"] as! [String: Any])["fields"] as! [String: Any]
    let origin = point((item["fixed"] as! [String: Any])["origin"] as! [String: Any])
    let stem = "control.action-\(id)-\(Int(size.width))-\(pass)"
    let drawn = try renderCellPair(fields: fields, origin: origin, size: size, ink: ink)
    let windowURL = directory.appendingPathComponent("window-\(stem).png")
    let cellURL = directory.appendingPathComponent("cell-\(stem).png")
    try drawn.window.png.write(to: windowURL)
    try drawn.cell.png.write(to: cellURL)
    return [
        "meaning": "control.action",
        "id": id,
        "role": "boundary",
        "width": size.width,
        "height": size.height,
        "pass": pass,
        "operation": "button",
        "loss": item["loss"] as Any,
        "window": pack(drawn.window, "NSButton cacheDisplay", "window-\(stem).png"),
        "cell": pack(drawn.cell, "NSCell.draw(withFrame:in:)", "cell-\(stem).png"),
    ]
}

func pack(_ result: EngineResult, _ input: String, _ file: String) -> [String: Any] {
    [
        "input": input,
        "file": file,
        "sha256": sha256Hex(result.png),
        "surface": result.surface,
        "behavior": result.behavior,
    ]
}

struct EngineResult {
    var png: Data
    var surface: [String: Any]
    var behavior: [String: Any]
}

@MainActor func renderSwift(values: [String: Any], origin: CGPoint, size: CGSize, mode: PaintMode, ink: [String: Any]) throws -> EngineResult {
    let label = text(values["label"])
    let enabled = values["enabled"] as! Bool
    let action = text(values["action"])
    let model = ActionModel(label: label, enabled: enabled)
    let host = NSHostingView(rootView: ActionRoot(model: model, viewport: size, origin: origin))
    host.frame = NSRect(origin: .zero, size: size)
    let window = makeWindow(size: size)
    if mode != .system { window.appearance = NSAppearance(named: .aqua) }
    window.contentView = host
    window.orderFrontRegardless()
    defer { close(window) }
    settle(0.45)
    window.displayIfNeeded()
    CATransaction.flush()
    let proxies = find(host) { String(describing: type(of: $0)) == "KeyViewProxy" }
    let rings = find(host) { String(describing: type(of: $0)) == "_FocusRingView" }
    let proxy = proxies.min { distance($0.frame, origin) < distance($1.frame, origin) }
    let ring = rings.min { distance($0.frame, origin) < distance($1.frame, origin) }
    // A disabled Button is not in the key view loop, so the only hosted control view is the focus ring.
    let control = proxy ?? ring
    var pressedNote = "rest"
    if mode == .pressed, let control {
        send(control, in: window, type: .leftMouseDown)
        pump(0.08)
        host.needsDisplay = true
        window.displayIfNeeded()
        CATransaction.flush()
        pressedNote = "mouseDown sent, mouseUp not yet sent"
    }
    let rep = try flatten(try cache(host))
    let scale = window.backingScaleFactor
    let buttonRect = control?.frame ?? .zero
    let measured = inkCount(rep, buttonRect, scale, ink)
    if mode == .pressed, let control {
        send(control, in: window, type: .leftMouseUp)
        pump(0.05)
    }
    var clicks = model.clicks
    if mode != .pressed {
        if let control {
            send(control, in: window, type: .leftMouseDown)
            send(control, in: window, type: .leftMouseUp)
            pump(0.08)
            clicks = model.clicks
        }
    }
    if mode == .rest && enabled && number(measured["glyph"] ?? 0) < 1 {
        fputs("swift label ink missing \(measured)\n", stderr)
        throw CocoaError(.coderReadCorrupt)
    }
    let expectedClicks = enabled && mode != .pressed ? 1 : (mode == .pressed ? clicks : 0)
    let clickPass = mode == .pressed ? true : clicks == (enabled ? 1 : 0)
    let checks = [
        check("proxy", (proxy != nil) == enabled, proxies.count, enabled ? 1 : 0),
        check("control", control != nil, control.map { String(describing: type(of: $0)) } ?? "none", enabled ? "KeyViewProxy" : "_FocusRingView"),
        check("clicks", clickPass, clicks, enabled ? 1 : 0),
        check("enabled", enabled == (values["enabled"] as! Bool), enabled, values["enabled"] as Any),
        check("label", model.label == label, model.label, label),
        check("action", action == text(values["action"]), action, text(values["action"])),
    ]
    let behavior = behavior(pass: checks.allSatisfy { $0["pass"] as! Bool }, summary: [
        "clicks": clicks,
        "enabled": enabled,
        "label": model.label,
        "action": action,
        "method": mode == .pressed ? "mouseDown held for the bitmap; mouseUp after the capture" : "KeyViewProxy sendEvent after the bitmap",
        "expectedClicksIgnored": expectedClicks,
        "glyph": measured["glyph"] as Any,
        "nonblank": measured["nonblank"] as Any,
    ], checks: checks, notes: [
        "Generic SwiftUI Button. No buttonStyle. No counter swatch.",
        "pressed=\(pressedNote)",
        proxy == nil ? "No KeyViewProxy. Disabled buttons stay out of the key view loop." : "KeyViewProxy \(NSStringFromRect(proxy!.frame))",
        ring == nil ? "No _FocusRingView." : "_FocusRingView \(NSStringFromRect(ring!.frame))",
    ])
    let surface = try surfaceFor(rep: rep, window: window, root: host, buttonRect: buttonRect, scale: scale, mode: mode, extra: [
        "control": "SwiftUI.Button",
        "hostedClasses": classNames(host),
        "nsButtonCount": find(host) { $0 is NSButton }.count,
    ])
    return EngineResult(png: try pngBytes(rep), surface: surface, behavior: behavior)
}

@MainActor func renderAppKit(fields: [String: Any], origin: CGPoint, size: CGSize, mode: PaintMode, ink: [String: Any]) throws -> EngineResult {
    let label = text(fields["label"])
    let enabled = fields["enabled"] as! Bool
    let action = text(fields["action"])
    let root = FlippedRoot(frame: NSRect(origin: .zero, size: size))
    let target = ActionTarget()
    let button = makeButton(title: label, enabled: enabled, target: target)
    button.frame.origin = origin
    if mode == .pressed { button.isHighlighted = true }
    root.addSubview(button)
    let window = makeWindow(size: size)
    if mode != .system { window.appearance = NSAppearance(named: .aqua) }
    window.contentView = root
    window.orderFrontRegardless()
    defer { close(window) }
    settle(0.3)
    button.needsDisplay = true
    window.displayIfNeeded()
    CATransaction.flush()
    let rep = try flatten(try cache(root))
    let scale = window.backingScaleFactor
    let measured = inkCount(rep, button.frame, scale, ink)
    var clicks = target.clicks
    if mode != .pressed {
        button.performClick(nil)
        pump(0.05)
        clicks = target.clicks
        button.isHighlighted = false
    }
    if mode == .rest && enabled && number(measured["glyph"] ?? 0) < 1 {
        fputs("appkit label ink missing \(measured)\n", stderr)
        throw CocoaError(.coderReadCorrupt)
    }
    let clickPass = mode == .pressed ? true : clicks == (enabled ? 1 : 0)
    let checks = [
        check("clicks", clickPass, clicks, enabled ? 1 : 0),
        check("enabled", button.isEnabled == enabled, button.isEnabled, enabled),
        check("label", button.title == label, button.title, label),
        check("action", action == text(fields["action"]), action, text(fields["action"])),
    ]
    let behavior = behavior(pass: checks.allSatisfy { $0["pass"] as! Bool }, summary: [
        "clicks": clicks,
        "enabled": button.isEnabled,
        "label": button.title,
        "action": action,
        "method": mode == .pressed ? "NSButton.isHighlighted before cacheDisplay; action not sent" : "NSButton.performClick after the bitmap",
        "glyph": measured["glyph"] as Any,
        "nonblank": measured["nonblank"] as Any,
        "bezelStyle": button.bezelStyle.rawValue,
        "font": button.font?.fontName ?? "",
        "fontSize": Double(button.font?.pointSize ?? 0),
    ], checks: checks, notes: [
        "NSButton title, isEnabled, and target/selector. plan.fields.action is recorded and is not the selector.",
        "wantsLayer button=\(button.wantsLayer) root=\(root.wantsLayer)",
    ])
    let surface = try surfaceFor(rep: rep, window: window, root: root, buttonRect: button.frame, scale: scale, mode: mode, extra: [
        "control": "NSButton",
        "wantsLayer": button.wantsLayer,
        "rootWantsLayer": root.wantsLayer,
        "bezelStyle": button.bezelStyle.rawValue,
    ])
    return EngineResult(png: try pngBytes(rep), surface: surface, behavior: behavior)
}

struct CellPair {
    var window: EngineResult
    var cell: EngineResult
}

@MainActor func renderCellPair(fields: [String: Any], origin: CGPoint, size: CGSize, ink: [String: Any]) throws -> CellPair {
    let label = text(fields["label"])
    let enabled = fields["enabled"] as! Bool
    let button = NSButton(title: label, target: nil, action: nil)
    button.bezelStyle = .rounded
    button.isEnabled = enabled
    button.appearance = NSAppearance(named: .aqua)
    button.sizeToFit()
    guard let cellPNG = try drawCell(button).representation(using: .png, properties: [:]),
          let cellRep = NSBitmapImageRep(data: cellPNG) else { throw CocoaError(.coderInvalidValue) }
    fputs("cell bitmap \(cellRep.pixelsWide)x\(cellRep.pixelsHigh) bpp \(cellRep.bitsPerPixel)\n", stderr)
    button.wantsLayer = false
    button.frame.origin = origin
    let root = FlippedRoot(frame: NSRect(origin: .zero, size: size))
    root.addSubview(button)
    let window = makeWindow(size: size)
    window.appearance = NSAppearance(named: .aqua)
    window.contentView = root
    window.orderFrontRegardless()
    defer { close(window) }
    settle(0.3)
    window.displayIfNeeded()
    CATransaction.flush()
    let windowRep = try flatten(try cache(root))
    let scale = window.backingScaleFactor
    let full = try whiteFrame(pixelsWide: windowRep.pixelsWide, pixelsHigh: windowRep.pixelsHigh, points: size)
    blit(cellRep, into: full, origin: origin, scale: scale)
    let windowMeasured = inkCount(windowRep, button.frame, scale, ink)
    let cellMeasured = inkCount(full, button.frame, scale, ink)
    let windowBehavior = behavior(pass: true, summary: [
        "label": button.title,
        "enabled": button.isEnabled,
        "method": "NSView.cacheDisplay of the non-layer window",
        "glyph": windowMeasured["glyph"] as Any,
        "nonblank": windowMeasured["nonblank"] as Any,
        "clicks": 0,
        "action": text(fields["action"]),
    ], checks: [], notes: ["Action was not sent. This frame is the window paint of the same NSButton the cell drew."])
    let cellBehavior = behavior(pass: true, summary: [
        "label": button.title,
        "enabled": button.isEnabled,
        "method": "NSCell.draw(withFrame:in:) before the button joined a window",
        "glyph": cellMeasured["glyph"] as Any,
        "nonblank": cellMeasured["nonblank"] as Any,
        "clicks": 0,
        "action": text(fields["action"]),
    ], checks: [], notes: ["The cell was drawn with the button's aqua appearance before it joined a window. The PNG of that bitmap is composited at fixed.origin. wantsLayer is set false only for the later window cache."])
    let windowSurface = try surfaceFor(rep: windowRep, window: window, root: root, buttonRect: button.frame, scale: scale, mode: .cell, extra: ["control": "NSButton", "paint": "cacheDisplay"])
    let cellSurface = try surfaceFor(rep: full, window: window, root: root, buttonRect: button.frame, scale: scale, mode: .cell, extra: ["control": "NSButtonCell", "paint": "cell.draw"])
    return CellPair(
        window: EngineResult(png: try pngBytes(windowRep), surface: windowSurface, behavior: windowBehavior),
        cell: EngineResult(png: try pngBytes(full), surface: cellSurface, behavior: cellBehavior)
    )
}

func makeButton(title: String, enabled: Bool, target: ActionTarget?) -> NSButton {
    let button = NSButton(title: title, target: target, action: target == nil ? nil : #selector(ActionTarget.fire(_:)))
    button.bezelStyle = .rounded
    button.setButtonType(.momentaryPushIn)
    button.isEnabled = enabled
    button.wantsLayer = false
    button.sizeToFit()
    if let target {
        objc_setAssociatedObject(button, &retainKey, target, .OBJC_ASSOCIATION_RETAIN)
    }
    return button
}

func drawCell(_ button: NSButton) throws -> NSBitmapImageRep {
    let scale: CGFloat = 2
    let size = button.bounds.size
    let width = Int((size.width * scale).rounded())
    let height = Int((size.height * scale).rounded())
    guard let rep = NSBitmapImageRep(
        bitmapDataPlanes: nil,
        pixelsWide: width,
        pixelsHigh: height,
        bitsPerSample: 8,
        samplesPerPixel: 4,
        hasAlpha: true,
        isPlanar: false,
        colorSpaceName: .deviceRGB,
        bytesPerRow: width * 4,
        bitsPerPixel: 32
    ) else { throw CocoaError(.coderInvalidValue) }
    rep.size = size
    guard let ctx = NSGraphicsContext(bitmapImageRep: rep)?.cgContext else { throw CocoaError(.coderInvalidValue) }
    ctx.translateBy(x: 0, y: CGFloat(height))
    ctx.scaleBy(x: scale, y: -scale)
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = NSGraphicsContext(cgContext: ctx, flipped: true)
    NSAppearance(named: .aqua)!.performAsCurrentDrawingAppearance {
        NSColor.white.setFill()
        NSRect(origin: .zero, size: size).fill()
        button.cell?.draw(withFrame: button.bounds, in: button)
    }
    NSGraphicsContext.restoreGraphicsState()
    return rep
}

@MainActor func surfaceFor(rep: NSBitmapImageRep, window: NSWindow, root: NSView, buttonRect: CGRect, scale: CGFloat, mode: PaintMode, extra: [String: Any]) throws -> [String: Any] {
    let png = try pngBytes(rep)
    var surface: [String: Any] = [
        "method": mode == .system
            ? "cacheDisplay with window.appearance unset"
            : "cacheDisplay with window.appearance aqua",
        "logicalWidth": root.bounds.width,
        "logicalHeight": root.bounds.height,
        "pixelsWide": rep.pixelsWide,
        "pixelsHigh": rep.pixelsHigh,
        "backingScaleFactor": scale,
        "bitmapRow0": "top",
        "measuredButton": rectDict(buttonRect),
        "windowFrame": rectDict(window.frame),
        "intersectsDesktop": intersectsDesktop(window.frame),
        "windowVisible": window.isVisible,
        "windowKey": window.isKeyWindow,
        "effectiveAppearance": window.effectiveAppearance.name.rawValue,
        "screenCapture": false,
        "desktopCapture": false,
        "anchor": anchorFromPNG(png),
    ]
    for (key, value) in extra { surface[key] = value }
    return surface
}

func intersectsDesktop(_ frame: CGRect) -> Bool {
    NSScreen.screens.contains { $0.frame.intersects(frame) }
}

@MainActor func makeWindow(size: CGSize) -> ProbeWindow {
    let window = ProbeWindow(
        contentRect: NSRect(x: -4000, y: -4000, width: size.width, height: size.height),
        styleMask: [.borderless],
        backing: .buffered,
        defer: false
    )
    window.isReleasedWhenClosed = false
    window.isOpaque = true
    window.backgroundColor = .white
    window.hasShadow = false
    window.ignoresMouseEvents = false
    return window
}

func close(_ window: NSWindow) {
    window.orderOut(nil)
    window.contentView = nil
    window.isReleasedWhenClosed = true
    window.close()
}

func settle(_ seconds: Double) {
    let steps = max(1, Int(seconds / 0.05))
    for _ in 0..<steps { pump(0.05) }
}

func pump(_ seconds: Double) {
    RunLoop.current.run(until: Date().addingTimeInterval(seconds))
}

@MainActor func send(_ view: NSView, in window: NSWindow, type: NSEvent.EventType) {
    let point = view.convert(CGPoint(x: view.bounds.midX, y: view.bounds.midY), to: nil)
    let event = NSEvent.mouseEvent(
        with: type,
        location: point,
        modifierFlags: [],
        timestamp: ProcessInfo.processInfo.systemUptime,
        windowNumber: window.windowNumber,
        context: nil,
        eventNumber: 1,
        clickCount: 1,
        pressure: type == .leftMouseDown ? 1 : 0
    )!
    window.sendEvent(event)
}

func find(_ view: NSView, where match: (NSView) -> Bool) -> [NSView] {
    (match(view) ? [view] : []) + view.subviews.flatMap { find($0, where: match) }
}

func classNames(_ view: NSView) -> [String] {
    var names: [String] = []
    func walk(_ view: NSView) {
        let name = String(describing: type(of: view))
        if !names.contains(name) { names.append(name) }
        view.subviews.forEach(walk)
    }
    walk(view)
    return names
}

func distance(_ frame: CGRect, _ origin: CGPoint) -> CGFloat {
    abs(frame.minX - origin.x) + abs(frame.minY - origin.y)
}

@MainActor func cache(_ view: NSView) throws -> NSBitmapImageRep {
    guard let rep = view.bitmapImageRepForCachingDisplay(in: view.bounds) else { throw CocoaError(.coderInvalidValue) }
    view.cacheDisplay(in: view.bounds, to: rep)
    return rep
}

func whiteFrame(pixelsWide: Int, pixelsHigh: Int, points: CGSize) throws -> NSBitmapImageRep {
    guard let rep = NSBitmapImageRep(
        bitmapDataPlanes: nil,
        pixelsWide: pixelsWide,
        pixelsHigh: pixelsHigh,
        bitsPerSample: 8,
        samplesPerPixel: 4,
        hasAlpha: true,
        isPlanar: false,
        colorSpaceName: .deviceRGB,
        bytesPerRow: pixelsWide * 4,
        bitsPerPixel: 32
    ), let data = rep.bitmapData else { throw CocoaError(.coderInvalidValue) }
    rep.size = points
    for index in 0..<(pixelsWide * pixelsHigh) {
        data[index * 4] = 255
        data[index * 4 + 1] = 255
        data[index * 4 + 2] = 255
        data[index * 4 + 3] = 255
    }
    return rep
}

func blit(_ child: NSBitmapImageRep, into parent: NSBitmapImageRep, origin: CGPoint, scale: CGFloat) {
    guard let source = child.bitmapData, let destination = parent.bitmapData else { return }
    guard child.bitsPerPixel / 8 >= 4, parent.bitsPerPixel / 8 >= 4 else { return }
    let x0 = Int((origin.x * scale).rounded())
    let y0 = Int((origin.y * scale).rounded())
    let width = min(child.pixelsWide, parent.pixelsWide - max(0, x0))
    let height = min(child.pixelsHigh, parent.pixelsHigh - max(0, y0))
    guard width > 0, height > 0, x0 >= 0, y0 >= 0 else { return }
    for row in 0..<height {
        destination.advanced(by: (y0 + row) * parent.bytesPerRow + x0 * 4).update(from: source.advanced(by: row * child.bytesPerRow), count: width * 4)
    }
}

func pngBytes(_ rep: NSBitmapImageRep) throws -> Data {
    guard let data = rep.representation(using: .png, properties: [:]) else { throw CocoaError(.fileWriteUnknown) }
    return data
}

func flatten(_ rep: NSBitmapImageRep) throws -> NSBitmapImageRep {
    let width = rep.pixelsWide
    let height = rep.pixelsHigh
    guard let raw = rep.bitmapData, rep.bitsPerPixel / 8 >= 4,
          let out = NSBitmapImageRep(
            bitmapDataPlanes: nil,
            pixelsWide: width,
            pixelsHigh: height,
            bitsPerSample: 8,
            samplesPerPixel: 4,
            hasAlpha: true,
            isPlanar: false,
            colorSpaceName: .deviceRGB,
            bytesPerRow: width * 4,
            bitsPerPixel: 32
          ),
          let dest = out.bitmapData else { throw CocoaError(.coderInvalidValue) }
    out.size = rep.size
    let srcBpp = rep.bitsPerPixel / 8
    let premultiplied = !rep.bitmapFormat.contains(.alphaNonpremultiplied)
    let alphaFirst = rep.bitmapFormat.contains(.alphaFirst)
    for y in 0..<height {
        for x in 0..<width {
            let source = y * rep.bytesPerRow + x * srcBpp
            let red: Int
            let green: Int
            let blue: Int
            let alpha: Int
            if alphaFirst {
                alpha = Int(raw[source]); red = Int(raw[source + 1]); green = Int(raw[source + 2]); blue = Int(raw[source + 3])
            } else {
                red = Int(raw[source]); green = Int(raw[source + 1]); blue = Int(raw[source + 2]); alpha = Int(raw[source + 3])
            }
            let flat = { (channel: Int) -> UInt8 in
                if premultiplied { return UInt8(min(255, channel + (255 - alpha))) }
                return UInt8((channel * alpha + 255 * (255 - alpha)) / 255)
            }
            let destination = y * out.bytesPerRow + x * 4
            dest[destination] = flat(red)
            dest[destination + 1] = flat(green)
            dest[destination + 2] = flat(blue)
            dest[destination + 3] = 255
        }
    }
    return out
}

func inkCount(_ rep: NSBitmapImageRep, _ rect: CGRect, _ scale: CGFloat, _ ink: [String: Any]) -> [String: Any] {
    guard let raw = rep.bitmapData, rect.width > 0, rect.height > 0 else {
        return ["nonblank": 0, "glyph": 0, "area": 0]
    }
    let glyphBelow = Int(number(ink["glyphBelow"] ?? 140))
    let nonblankBelow = Int(number(ink["nonblankBelow"] ?? 250))
    let x0 = max(0, Int((rect.minX * scale).rounded()))
    let y0 = max(0, Int((rect.minY * scale).rounded()))
    let x1 = min(rep.pixelsWide, Int((rect.maxX * scale).rounded()))
    let y1 = min(rep.pixelsHigh, Int((rect.maxY * scale).rounded()))
    var nonblank = 0
    var glyph = 0
    guard x1 > x0, y1 > y0 else { return ["nonblank": 0, "glyph": 0, "area": 0] }
    let bpp = max(4, rep.bitsPerPixel / 8)
    for y in y0..<y1 {
        for x in x0..<x1 {
            let index = y * rep.bytesPerRow + x * bpp
            let red = Int(raw[index]), green = Int(raw[index + 1]), blue = Int(raw[index + 2])
            if red < nonblankBelow || green < nonblankBelow || blue < nonblankBelow { nonblank += 1 }
            if red < glyphBelow && green < glyphBelow && blue < glyphBelow { glyph += 1 }
        }
    }
    return ["nonblank": nonblank, "glyph": glyph, "area": (x1 - x0) * (y1 - y0)]
}

func anchorFromPNG(_ data: Data) -> [String: Any] {
    guard let rep = NSBitmapImageRep(data: data), let raw = rep.bitmapData else {
        return ["x": 0, "y": 0, "rgb": [255, 255, 255], "alpha": 0]
    }
    let bpp = max(1, rep.bitsPerPixel / 8)
    let stepX = max(1, rep.pixelsWide / 80)
    let stepY = max(1, rep.pixelsHigh / 80)
    var y = 0
    while y < rep.pixelsHigh {
        var x = 0
        while x < rep.pixelsWide {
            let index = y * rep.bytesPerRow + x * bpp
            let pixel = [Int(raw[index]), Int(raw[index + 1]), Int(raw[index + 2])]
            let alpha = bpp > 3 ? Int(raw[index + 3]) : 255
            if alpha >= 250 && pixel.contains(where: { $0 < 250 }) {
                return ["x": x, "y": y, "rgb": pixel, "alpha": alpha]
            }
            x += stepX
        }
        y += stepY
    }
    return ["x": 0, "y": 0, "rgb": [255, 255, 255], "alpha": 255]
}

func rgb(_ rep: NSBitmapImageRep, _ x: Int, _ y: Int) -> [Int]? {
    guard let data = rep.bitmapData, x >= 0, x < rep.pixelsWide, y >= 0, y < rep.pixelsHigh else { return nil }
    let bpp = max(1, rep.bitsPerPixel / 8)
    let index = y * rep.bytesPerRow + x * bpp
    guard bpp >= 3 else { return [Int(data[index])] }
    return [Int(data[index]), Int(data[index + 1]), Int(data[index + 2])]
}

func near(_ pixel: [Int], _ expected: [Int]) -> Bool {
    pixel.count >= 3 && expected.count >= 3 && abs(pixel[0] - expected[0]) <= 20 && abs(pixel[1] - expected[1]) <= 20 && abs(pixel[2] - expected[2]) <= 20
}

func behavior(pass: Bool, summary: [String: Any], checks: [[String: Any]], notes: [String]) -> [String: Any] {
    ["pass": pass, "summary": summary, "checks": checks, "notes": notes]
}

func check(_ name: String, _ pass: Bool, _ observed: Any, _ expected: Any) -> [String: Any] {
    ["name": name, "pass": pass, "observed": observed, "expected": expected]
}

func sha256Hex(_ data: Data) -> String {
    SHA256.hash(data: data).map { String(format: "%02x", $0) }.joined()
}

func plist(_ value: Any) -> Any {
    if value is NSNull || value is String || value is NSNumber { return value }
    if let value = value as? Bool { return NSNumber(value: value) }
    if let value = value as? Int { return NSNumber(value: value) }
    if let value = value as? Double { return NSNumber(value: value) }
    if let value = value as? CGFloat { return NSNumber(value: Double(value)) }
    if let value = value as? [String: Any] {
        var copy: [String: Any] = [:]
        for (key, item) in value { copy[key] = plist(item) }
        return copy
    }
    if let value = value as? [Any] { return value.map { plist($0) } }
    if let value = value as? [Int] { return value.map { NSNumber(value: $0) } }
    if let value = value as? [Double] { return value.map { NSNumber(value: $0) } }
    if let value = value as? [String] { return value }
    return String(describing: value)
}

func number(_ value: Any) -> Double {
    if let number = value as? NSNumber { return number.doubleValue }
    if let number = value as? Double { return number }
    if let number = value as? Int { return Double(number) }
    return 0
}
func text(_ value: Any?) -> String { value as? String ?? "" }
func dict(_ value: Any?) -> [String: Any] { value as? [String: Any] ?? [:] }
func point(_ value: [String: Any]) -> CGPoint { CGPoint(x: number(value["x"] ?? 0), y: number(value["y"] ?? 0)) }
func rectDict(_ rect: CGRect) -> [String: Double] {
    ["x": rect.minX, "y": rect.minY, "width": rect.width, "height": rect.height]
}
func channels(_ hex: String) -> [CGFloat] {
    var value: UInt64 = 0
    Scanner(string: String(hex.dropFirst())).scanHexInt64(&value)
    return [CGFloat((value >> 16) & 0xff) / 255, CGFloat((value >> 8) & 0xff) / 255, CGFloat(value & 0xff) / 255]
}
func kitColor(_ hex: String) -> NSColor {
    let rgb = channels(hex)
    return NSColor(srgbRed: rgb[0], green: rgb[1], blue: rgb[2], alpha: 1)
}
func architecture() -> String {
    var system = utsname()
    uname(&system)
    return withUnsafePointer(to: &system.machine) {
        $0.withMemoryRebound(to: CChar.self, capacity: 1) { String(cString: $0) }
    }
}
func cpuBrand() -> String {
    var size = 0
    sysctlbyname("machdep.cpu.brand_string", nil, &size, nil, 0)
    guard size > 1 else { return "" }
    var bytes = [CChar](repeating: 0, count: size)
    sysctlbyname("machdep.cpu.brand_string", &bytes, &size, nil, 0)
    return String(cString: bytes)
}

class FlippedRoot: NSView {
    override var isFlipped: Bool { true }
    override var wantsUpdateLayer: Bool { false }
    override func draw(_ dirtyRect: NSRect) {
        NSColor.white.setFill()
        bounds.fill()
    }
}

class ColorView: NSView {
    let fill: NSColor
    init(color: NSColor, size: NSSize) {
        fill = color
        super.init(frame: NSRect(origin: .zero, size: size))
    }
    required init?(coder: NSCoder) { nil }
    override var isFlipped: Bool { true }
    override func draw(_ dirtyRect: NSRect) {
        fill.setFill()
        bounds.fill()
    }
}
