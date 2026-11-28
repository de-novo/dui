import AppKit
import CryptoKit
import ImageIO
import SwiftUI
import UniformTypeIdentifiers

// Diagnoses the matrix NSImageView red mark. SwiftUI reads sourceDeclaration
// values. AppKit imageScaling reads plan.fields.fit. The box stays in fixed.
// The probe does not bring a window forward or make one key. A window is
// created only when cacheDisplay is blank, and only if it stays offscreen.

struct RGBA {
    var r, g, b, a: UInt8
}

struct Bitmap {
    var width, height: Int
    var pixels: [RGBA]
    func at(_ x: Int, _ y: Int) -> RGBA? {
        guard x >= 0, y >= 0, x < width, y < height else { return nil }
        return pixels[y * width + x]
    }
}

enum ReaderMode { case direct, yDown }
enum CompositeMode { case yDown, bottomLeft }

struct Arm {
    var id: String
    var label: String
    var kind: String
    var sourceFit: String
    var planFit: String?
    var hostFlipped: Bool
    var representation: String
    var capture: String
    var wrongFlip: Bool
    var viewFlipped: Bool
}

final class FocusState {
    var appActiveAtStart = false
    var appActiveAtEnd = false
    var activationPolicy = "unset"
    var activationPolicyAccepted = false
    var windowAttempts = 0
    var windowVisible = false
    var windowKey = false
    var activationChanged = false
    var windowStopped = false
}

@main struct Probe {
    @MainActor static func main() throws {
        precondition(MemoryLayout<RGBA>.stride == 4)
        let directory = URL(fileURLWithPath: CommandLine.arguments[1], isDirectory: true)
        let document = try JSONSerialization.jsonObject(with: Data(contentsOf: directory.appendingPathComponent("plan.json"))) as! [String: Any]
        let assetURL = directory.appendingPathComponent("asset-marks.png")
        let asset = loadCG(assetURL)
        let focus = FocusState()
        let app = NSApplication.shared
        focus.appActiveAtStart = app.isActive
        focus.activationPolicyAccepted = app.setActivationPolicy(.prohibited)
        focus.activationPolicy = "prohibited"
        let reader = try bindReader(asset)
        let composite = try bindComposite(asset, reader: reader.mode)
        let properties = imageProperties(assetURL)
        var records: [[String: Any]] = []
        let cases = document["cases"] as! [[String: Any]]
        let viewports = document["viewports"] as! [[String: Any]]
        for viewport in viewports {
            let size = CGSize(width: number(viewport["width"]!), height: number(viewport["height"]!))
            for pass in ["a", "b"] {
                var swiftuiFiles: [String: String] = [:]
                var swiftuiHash: [String: String] = [:]
                for fit in ["none", "fill"] {
                    let item = caseItem(cases, fit)
                    let values = dict(dict(item["sourceDeclaration"])["values"])
                    let scene = swiftScene(values: values, viewport: size, asset: asset)
                    let rendered = try renderSwiftUI(scene, size: size)
                    let name = "swiftui-\(fit)-\(Int(size.width))-\(pass).png"
                    let url = directory.appendingPathComponent(name)
                    try rendered.png.write(to: url)
                    swiftuiFiles[fit] = name
                    swiftuiHash[fit] = sha256Hex(rendered.png)
                    note("swiftui \(fit) \(Int(size.width)) \(pass) \(summarize(readPixels(loadCG(url), reader.mode)))")
                }
                for arm in arms {
                    let record = try captureArm(
                        arm, cases: cases, directory: directory, asset: asset, assetURL: assetURL,
                        size: size, pass: pass, reader: reader.mode, composite: composite.mode,
                        swiftuiFiles: swiftuiFiles, swiftuiHash: swiftuiHash, focus: focus)
                    records.append(record)
                }
            }
        }
        focus.appActiveAtEnd = app.isActive
        if focus.appActiveAtStart != focus.appActiveAtEnd { focus.activationChanged = true }
        let output: [String: Any] = [
            "host": hostRecord(reader: reader, composite: composite, properties: properties, focus: focus),
            "renders": records,
        ]
        try JSONSerialization.data(withJSONObject: output, options: [.prettyPrinted, .sortedKeys]).write(to: directory.appendingPathComponent("renders.json"))
        appendEnvironment(directory, focus: focus, reader: reader.mode, composite: composite.mode)
        note("renders \(records.count) windows=\(focus.windowAttempts) visible=\(focus.windowVisible) key=\(focus.windowKey) active=\(focus.appActiveAtStart)->\(focus.appActiveAtEnd)")
    }
}

let arms: [Arm] = [
    Arm(id: "traversal-flipped-cgimage-none", label: "trav flip none", kind: "nsimageview", sourceFit: "none", planFit: nil, hostFlipped: true, representation: "cgimage", capture: "traversal", wrongFlip: false, viewFlipped: false),
    Arm(id: "cache-flipped-cgimage-none", label: "cache flip none", kind: "nsimageview", sourceFit: "none", planFit: nil, hostFlipped: true, representation: "cgimage", capture: "cache", wrongFlip: false, viewFlipped: false),
    Arm(id: "wrongflip-cache-flipped-cgimage-none", label: "wrongflip cache", kind: "nsimageview", sourceFit: "none", planFit: nil, hostFlipped: true, representation: "cgimage", capture: "cache", wrongFlip: true, viewFlipped: false),
    Arm(id: "wrongflip-traversal-flipped-cgimage-none", label: "wrongflip trav", kind: "nsimageview", sourceFit: "none", planFit: nil, hostFlipped: true, representation: "cgimage", capture: "traversal", wrongFlip: true, viewFlipped: false),
    Arm(id: "traversal-unflipped-cgimage-none", label: "trav unflip none", kind: "nsimageview", sourceFit: "none", planFit: nil, hostFlipped: false, representation: "cgimage", capture: "traversal", wrongFlip: false, viewFlipped: false),
    Arm(id: "cache-unflipped-cgimage-none", label: "cache unflip none", kind: "nsimageview", sourceFit: "none", planFit: nil, hostFlipped: false, representation: "cgimage", capture: "cache", wrongFlip: false, viewFlipped: false),
    Arm(id: "traversal-flipped-file-none", label: "trav file", kind: "nsimageview", sourceFit: "none", planFit: nil, hostFlipped: true, representation: "file", capture: "traversal", wrongFlip: false, viewFlipped: false),
    Arm(id: "cache-flipped-file-none", label: "cache file", kind: "nsimageview", sourceFit: "none", planFit: nil, hostFlipped: true, representation: "file", capture: "cache", wrongFlip: false, viewFlipped: false),
    Arm(id: "traversal-flipped-bitmap-none", label: "trav bitmap", kind: "nsimageview", sourceFit: "none", planFit: nil, hostFlipped: true, representation: "bitmap", capture: "traversal", wrongFlip: false, viewFlipped: false),
    Arm(id: "cache-flipped-bitmap-none", label: "cache bitmap", kind: "nsimageview", sourceFit: "none", planFit: nil, hostFlipped: true, representation: "bitmap", capture: "cache", wrongFlip: false, viewFlipped: false),
    Arm(id: "traversal-flipped-cgimage-fill", label: "trav fill", kind: "nsimageview", sourceFit: "fill", planFit: nil, hostFlipped: true, representation: "cgimage", capture: "traversal", wrongFlip: false, viewFlipped: false),
    Arm(id: "cache-flipped-cgimage-fill", label: "cache fill", kind: "nsimageview", sourceFit: "fill", planFit: nil, hostFlipped: true, representation: "cgimage", capture: "cache", wrongFlip: false, viewFlipped: false),
    Arm(id: "plan-fill-source-none", label: "plan fill src none", kind: "nsimageview", sourceFit: "none", planFit: "fill", hostFlipped: true, representation: "cgimage", capture: "traversal", wrongFlip: false, viewFlipped: false),
    Arm(id: "plan-none-source-fill", label: "plan none src fill", kind: "nsimageview", sourceFit: "fill", planFit: "none", hostFlipped: true, representation: "cgimage", capture: "traversal", wrongFlip: false, viewFlipped: false),
    Arm(id: "color-flipped-traversal", label: "color flipped trav", kind: "color", sourceFit: "none", planFit: nil, hostFlipped: true, representation: "none", capture: "traversal", wrongFlip: false, viewFlipped: true),
    Arm(id: "color-unflipped-traversal", label: "color unflipped trav", kind: "color", sourceFit: "none", planFit: nil, hostFlipped: true, representation: "none", capture: "traversal", wrongFlip: false, viewFlipped: false),
    Arm(id: "color-unflipped-cache", label: "color unflipped cache", kind: "color", sourceFit: "none", planFit: nil, hostFlipped: true, representation: "none", capture: "cache", wrongFlip: false, viewFlipped: false),
    Arm(id: "cgimage-draw-traversal", label: "cgimage draw", kind: "cgimage", sourceFit: "none", planFit: nil, hostFlipped: true, representation: "cgimage", capture: "traversal", wrongFlip: false, viewFlipped: false),
    Arm(id: "cgimage-draw-wrongflip-traversal", label: "cgimage wrongflip", kind: "cgimage", sourceFit: "none", planFit: nil, hostFlipped: true, representation: "cgimage", capture: "traversal", wrongFlip: true, viewFlipped: false),
]

@MainActor func captureArm(
    _ arm: Arm, cases: [[String: Any]], directory: URL, asset: CGImage, assetURL: URL, size: CGSize, pass: String,
    reader: ReaderMode, composite: CompositeMode, swiftuiFiles: [String: String], swiftuiHash: [String: String], focus: FocusState
) throws -> [String: Any] {
    let item = caseItem(cases, arm.sourceFit)
    let plan = item["plan"] as! [String: Any]
    var fields = plan["fields"] as! [String: Any]
    let authoredFit = text(fields["fit"])
    if authoredFit != arm.sourceFit { throw CocoaError(.coderInvalidValue) }
    if plan["operation"] as? String != "image-content-mode" { throw CocoaError(.coderInvalidValue) }
    let usedFit = arm.planFit ?? authoredFit
    fields["fit"] = usedFit
    let fixed = item["fixed"] as! [String: Any]
    let box = frameOf(dict(fixed["box"]))
    let intrinsic = dict(fields["intrinsicSize"])
    let pointSize = NSSize(width: number(intrinsic["width"]!), height: number(intrinsic["height"]!))
    let subject = arm.kind == "nsimageview" ? box : CGRect(x: box.minX, y: box.minY, width: pointSize.width, height: pointSize.height)
    var imageInfo: [String: Any] = ["representation": arm.representation]
    var captureMeta: [String: Any] = ["requested": arm.capture]
    let root = RootView(frame: NSRect(origin: .zero, size: size), flipped: arm.hostFlipped)
    root.appearance = NSAppearance(named: .aqua)
    let view: NSView
    if arm.kind == "nsimageview" {
        let made = try makeImage(arm.representation, asset: asset, url: assetURL, pointSize: pointSize)
        imageInfo = made.1
        let imageView: NSImageView
        if arm.wrongFlip && arm.capture == "cache" {
            imageView = FlippedDrawImageView(frame: subject)
            captureMeta["drawOverride"] = "cacheDisplay only. Overriding draw changes the traversal path, so the traversal arms use NSImageView unchanged."
            captureMeta["flipIsNativeDraw"] = true
        } else {
            imageView = NSImageView(frame: subject)
            captureMeta["drawOverride"] = "none"
        }
        configure(imageView, image: made.0, fit: usedFit)
        view = imageView
        captureMeta["imageScaling"] = usedFit == "fill" ? "scaleAxesIndependently" : "scaleNone"
        captureMeta["imageAlignment"] = "alignTopLeft"
        captureMeta["viewIsFlipped"] = imageView.isFlipped
    } else if arm.kind == "color" {
        let marks = MarkView(frame: subject, viewFlipped: arm.viewFlipped)
        view = marks
        captureMeta["viewIsFlipped"] = marks.isFlipped
        imageInfo["note"] = "NSView color marks, not NSImageView"
    } else {
        let drawn = CGDrawView(frame: subject, image: asset, flipExtra: arm.wrongFlip)
        view = drawn
        captureMeta["viewIsFlipped"] = drawn.isFlipped
        imageInfo["note"] = "CGContext.draw of the asset CGImage, not NSImageView"
    }
    root.addSubview(view)
    root.layoutSubtreeIfNeeded()
    let placed = visualRect(view, root: root)
    var rendered: CGImage
    if arm.capture == "traversal" {
        rendered = try drawTraversal(root, size: size)
        captureMeta["bitmapPath"] = "custom NSView CGContext traversal"
        captureMeta["window"] = "not used"
        if arm.wrongFlip && arm.kind == "nsimageview" {
            rendered = try flipRect(rendered, rect: placed, viewport: size, reader: reader)
            captureMeta["bitmapPath"] = "plain NSImageView traversal, then a vertical flip of placedRect"
            captureMeta["flipIsNativeDraw"] = false
        }
    } else {
        let cached = try cacheView(view, viewport: size, placed: placed, composite: composite, reader: reader, focus: focus, directory: directory, arm: arm, pass: pass, width: Int(size.width))
        rendered = cached.0
        captureMeta.merge(cached.1) { _, new in new }
    }
    let png = try pngData(rendered)
    let name = "appkit-\(arm.id)-\(Int(size.width))-\(pass).png"
    let url = directory.appendingPathComponent(name)
    try png.write(to: url)
    var swiftuiName = swiftuiFiles[arm.sourceFit]!
    var swiftuiMatches = true
    if let override = arm.planFit, override != authoredFit {
        let values = dict(dict(item["sourceDeclaration"])["values"])
        let scene = swiftScene(values: values, viewport: size, asset: asset)
        let again = try renderSwiftUI(scene, size: size)
        swiftuiName = "swiftui-\(arm.id)-\(Int(size.width))-\(pass).png"
        try again.png.write(to: directory.appendingPathComponent(swiftuiName))
        swiftuiMatches = sha256Hex(again.png) == swiftuiHash[arm.sourceFit]
        if !swiftuiMatches { throw CocoaError(.coderInvalidValue) }
    }
    let summary = summarize(readPixels(loadCG(url), reader))
    note("\(arm.id) \(Int(size.width)) \(pass) \(summary)")
    return [
        "arm": arm.id,
        "label": arm.label,
        "kind": arm.kind,
        "width": size.width,
        "height": size.height,
        "pass": pass,
        "sourceFit": arm.sourceFit,
        "authoredPlanFit": authoredFit,
        "planFit": usedFit,
        "planFitSource": arm.planFit == nil ? "plan.fields" : "plan.fields override",
        "hostFlipped": arm.hostFlipped,
        "representation": arm.representation,
        "capture": captureMeta["capturePath"] as? String ?? arm.capture,
        "wrongVerticalFlip": arm.wrongFlip,
        "swiftuiFile": swiftuiName,
        "appkitFile": name,
        "swiftuiSha256": swiftuiHash[arm.sourceFit]!,
        "swiftuiMatchesAuthoredFit": swiftuiMatches,
        "appkitSha256": sha256Hex(png),
        "viewFrame": rectDict(view.frame),
        "placedRect": rectDict(placed),
        "image": imageInfo,
        "captureMeta": captureMeta,
        "quick": summary,
    ]
}

@MainActor func configure(_ view: NSImageView, image: NSImage, fit: String) {
    if fit != "none" && fit != "fill" { fatalError("unexpected fit \(fit)") }
    view.image = image
    view.imageScaling = fit == "fill" ? .scaleAxesIndependently : .scaleNone
    view.imageAlignment = .alignTopLeft
    view.imageFrameStyle = .none
    view.animates = false
}

@MainActor func makeImage(_ kind: String, asset: CGImage, url: URL, pointSize: NSSize) throws -> (NSImage, [String: Any]) {
    switch kind {
    case "cgimage":
        let image = NSImage(cgImage: asset, size: pointSize)
        return (image, describe(image, source: "NSImage(cgImage:size:)"))
    case "file":
        guard let image = NSImage(contentsOf: url) else { throw CocoaError(.fileReadCorruptFile) }
        let before = image.size
        image.size = pointSize
        var meta = describe(image, source: "NSImage(contentsOf:)")
        meta["sizeBefore"] = ["width": Double(before.width), "height": Double(before.height)]
        return (image, meta)
    case "bitmap":
        let rep = NSBitmapImageRep(cgImage: asset)
        let image = NSImage(size: pointSize)
        image.addRepresentation(rep)
        return (image, describe(image, source: "NSBitmapImageRep(cgImage:) added to NSImage"))
    default:
        throw CocoaError(.coderInvalidValue)
    }
}

func describe(_ image: NSImage, source: String) -> [String: Any] {
    let reps: [[String: Any]] = image.representations.map { rep in
        var info: [String: Any] = [
            "class": String(describing: type(of: rep)),
            "pixelsWide": rep.pixelsWide,
            "pixelsHigh": rep.pixelsHigh,
            "size": ["width": Double(rep.size.width), "height": Double(rep.size.height)],
        ]
        if let bitmap = rep as? NSBitmapImageRep {
            info["bitsPerPixel"] = bitmap.bitsPerPixel
            info["bytesPerRow"] = bitmap.bytesPerRow
            info["samplesPerPixel"] = bitmap.samplesPerPixel
            info["colorSpaceName"] = bitmap.colorSpaceName.rawValue
        }
        return info
    }
    let alignment = image.alignmentRect
    return [
        "source": source,
        "size": ["width": Double(image.size.width), "height": Double(image.size.height)],
        "alignmentRect": ["x": Double(alignment.minX), "y": Double(alignment.minY), "width": Double(alignment.width), "height": Double(alignment.height)],
        "representations": reps,
        "isTemplate": image.isTemplate,
    ]
}

final class FlippedDrawImageView: NSImageView {
    override func draw(_ dirtyRect: NSRect) {
        guard let context = NSGraphicsContext.current?.cgContext else {
            super.draw(dirtyRect)
            return
        }
        context.saveGState()
        context.translateBy(x: 0, y: bounds.height)
        context.scaleBy(x: 1, y: -1)
        super.draw(dirtyRect)
        context.restoreGState()
    }
}

final class MarkView: NSView {
    let viewFlipped: Bool
    init(frame: NSRect, viewFlipped: Bool) {
        self.viewFlipped = viewFlipped
        super.init(frame: frame)
    }
    required init?(coder: NSCoder) { nil }
    override var isFlipped: Bool { viewFlipped }
    override func draw(_ dirtyRect: NSRect) {
        NSColor(srgbRed: 244.0 / 255, green: 240.0 / 255, blue: 230.0 / 255, alpha: 1).setFill()
        bounds.fill()
        let red = NSColor(srgbRed: 1, green: 0, blue: 0, alpha: 1)
        let green = NSColor(srgbRed: 0, green: 170.0 / 255, blue: 0, alpha: 1)
        if viewFlipped {
            red.setFill()
            NSRect(x: 0, y: 0, width: 6, height: 6).fill()
            green.setFill()
            NSRect(x: 0, y: bounds.height - 6, width: 6, height: 6).fill()
        } else {
            red.setFill()
            NSRect(x: 0, y: bounds.height - 6, width: 6, height: 6).fill()
            green.setFill()
            NSRect(x: 0, y: 0, width: 6, height: 6).fill()
        }
    }
}

final class CGDrawView: NSView {
    let image: CGImage
    let flipExtra: Bool
    init(frame: NSRect, image: CGImage, flipExtra: Bool) {
        self.image = image
        self.flipExtra = flipExtra
        super.init(frame: frame)
    }
    required init?(coder: NSCoder) { nil }
    override var isFlipped: Bool { false }
    override func draw(_ dirtyRect: NSRect) {
        guard let context = NSGraphicsContext.current?.cgContext else { return }
        context.saveGState()
        if flipExtra {
            context.translateBy(x: 0, y: bounds.height)
            context.scaleBy(x: 1, y: -1)
        }
        context.interpolationQuality = .none
        context.draw(image, in: bounds)
        context.restoreGState()
    }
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

func visualRect(_ view: NSView, root: NSView) -> CGRect {
    let frame = view.convert(view.bounds, to: root)
    let y = root.isFlipped ? frame.minY : root.bounds.height - frame.maxY
    return CGRect(x: frame.minX, y: y, width: frame.width, height: frame.height)
}

@MainActor func drawTraversal(_ root: NSView, size: CGSize) throws -> CGImage {
    let pixelsWide = Int(size.width.rounded())
    let pixelsHigh = Int(size.height.rounded())
    let context = CGContext(
        data: nil, width: pixelsWide, height: pixelsHigh, bitsPerComponent: 8, bytesPerRow: 0,
        space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    context.interpolationQuality = .none
    context.setFillColor(CGColor(srgbRed: 1, green: 1, blue: 1, alpha: 1))
    context.fill(CGRect(x: 0, y: 0, width: pixelsWide, height: pixelsHigh))
    context.translateBy(x: 0, y: size.height)
    context.scaleBy(x: 1, y: -1)
    drawTree(root, context)
    guard let image = context.makeImage() else { throw CocoaError(.fileWriteUnknown) }
    return image
}

func drawTree(_ view: NSView, _ context: CGContext) {
    context.saveGState()
    if let parent = view.superview {
        let y = parent.isFlipped ? view.frame.minY : parent.bounds.height - view.frame.maxY
        context.translateBy(x: view.frame.minX, y: y)
    }
    context.translateBy(x: -view.bounds.origin.x, y: view.isFlipped ? -view.bounds.origin.y : view.bounds.origin.y)
    let clipChildren = view is NSClipView || view is NSScrollView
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

func hasChroma(_ image: Bitmap) -> Bool {
    image.pixels.contains { max($0.r, $0.g, $0.b) - min($0.r, $0.g, $0.b) > 20 }
}

@MainActor func snapshotCache(_ view: NSView, label: String, reader: ReaderMode, directory: URL, arm: Arm, pass: String, width: Int) -> (CGImage?, [String: Any]) {
    let pixelsWide = Int(view.bounds.width.rounded())
    let pixelsHigh = Int(view.bounds.height.rounded())
    guard let rep = NSBitmapImageRep(
        bitmapDataPlanes: nil, pixelsWide: pixelsWide, pixelsHigh: pixelsHigh,
        bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false,
        colorSpaceName: .deviceRGB, bytesPerRow: pixelsWide * 4, bitsPerPixel: 32
    ) else { return (nil, ["error": "bitmap rep unavailable"]) }
    clear(rep, size: view.bounds.size)
    view.cacheDisplay(in: view.bounds, to: rep)
    guard let image = rep.cgImage else { return (nil, ["error": "cache cgImage unavailable"]) }
    let pixels = readPixels(image, reader)
    var meta = repMeta(rep, pixels: pixels, label: label)
    meta["nonblank"] = nonblank(pixels)
    meta["chroma"] = hasChroma(pixels)
    if let recommended = view.bitmapImageRepForCachingDisplay(in: view.bounds) {
        meta["recommendedPixels"] = [recommended.pixelsWide, recommended.pixelsHigh]
        if pass == "a" && (recommended.pixelsWide != pixelsWide || recommended.pixelsHigh != pixelsHigh) {
            clear(recommended, size: view.bounds.size)
            view.cacheDisplay(in: view.bounds, to: recommended)
            if let scaled = recommended.cgImage {
                meta["recommendedOrientation"] = summarize(readPixels(scaled, reader))
                if arm.id == "cache-flipped-cgimage-none" {
                    let rawName = "raw-recommended-\(arm.id)-\(width)-a.png"
                    try? pngData(scaled).write(to: directory.appendingPathComponent(rawName))
                    meta["recommendedFile"] = rawName
                }
            }
        }
    }
    return (image, meta)
}

@MainActor func cacheView(
    _ view: NSView, viewport: CGSize, placed: CGRect, composite: CompositeMode, reader: ReaderMode,
    focus: FocusState, directory: URL, arm: Arm, pass: String, width: Int
) throws -> (CGImage, [String: Any]) {
    var (image, meta) = snapshotCache(view, label: "offscreen", reader: reader, directory: directory, arm: arm, pass: pass, width: width)
    var path = "cacheDisplay"
    let offscreenDrew = image.map { hasChroma(readPixels($0, reader)) } ?? false
    if !offscreenDrew {
        if focus.windowStopped {
            meta["windowSkipped"] = "an earlier window became visible, key, or activated the app"
        } else {
            let savedFrame = view.frame
            let attached = try cacheInUnorderedWindow(view, viewport: viewport, savedFrame: savedFrame, focus: focus, reader: reader, directory: directory, arm: arm, pass: pass, width: width)
            meta["window"] = attached.meta
            if let retry = attached.image {
                meta["inWindow"] = attached.snapshot
                image = retry
                path = "cacheDisplay-unordered-window"
            }
        }
    }
    guard let captured = image else { throw CocoaError(.fileWriteUnknown) }
    if pass == "a" {
        let rawName = "raw-\(arm.id)-\(width)-a.png"
        try pngData(captured).write(to: directory.appendingPathComponent(rawName))
        meta["rawFile"] = rawName
    }
    let full = try compositeImage(captured, at: placed, viewport: viewport, mode: composite)
    meta["capturePath"] = path
    meta["clearedToWhite"] = true
    meta["placedBy"] = "view frame converted to top-left bitmap coordinates"
    return (full, meta)
}

@MainActor func clear(_ rep: NSBitmapImageRep, size: NSSize) {
    guard let context = NSGraphicsContext(bitmapImageRep: rep) else { return }
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = context
    NSColor.white.setFill()
    NSRect(origin: .zero, size: size).fill()
    NSGraphicsContext.restoreGraphicsState()
}

func repMeta(_ rep: NSBitmapImageRep, pixels: Bitmap, label: String) -> [String: Any] {
    var bufferTop: [Int] = []
    var bufferBottom: [Int] = []
    if let data = rep.bitmapData {
        bufferTop = [Int(data[0]), Int(data[1]), Int(data[2]), Int(data[3])]
        let last = max(0, rep.pixelsHigh - 1) * rep.bytesPerRow
        bufferBottom = [Int(data[last]), Int(data[last + 1]), Int(data[last + 2]), Int(data[last + 3])]
    }
    return [
        "label": label,
        "pixelsWide": rep.pixelsWide,
        "pixelsHigh": rep.pixelsHigh,
        "bytesPerRow": rep.bytesPerRow,
        "colorSpaceName": rep.colorSpaceName.rawValue,
        "bufferRow0": bufferTop,
        "bufferLastRow": bufferBottom,
        "pngRow0": sample(pixels, 0, 0),
        "pngLastRow": sample(pixels, 0, pixels.height - 1),
    ]
}

@MainActor func cacheInUnorderedWindow(
    _ view: NSView, viewport: CGSize, savedFrame: CGRect, focus: FocusState, reader: ReaderMode,
    directory: URL, arm: Arm, pass: String, width: Int
) throws -> (image: CGImage?, snapshot: [String: Any], meta: [String: Any]) {
    focus.windowAttempts += 1
    let activeBefore = NSApp.isActive
    let window = NSWindow(
        contentRect: NSRect(origin: .zero, size: viewport),
        styleMask: [.borderless], backing: .buffered, defer: false)
    window.isReleasedWhenClosed = false
    window.isExcludedFromWindowsMenu = true
    window.ignoresMouseEvents = true
    let visibleAtInit = window.isVisible
    let keyAtInit = window.isKeyWindow
    let root = view.superview
    if !visibleAtInit && !keyAtInit {
        window.contentView = root
        root?.frame = NSRect(origin: .zero, size: viewport)
        view.frame = savedFrame
    }
    let visibleAfter = window.isVisible
    let keyAfter = window.isKeyWindow
    let activeAfter = NSApp.isActive
    let usable = !visibleAtInit && !keyAtInit && !visibleAfter && !keyAfter && activeBefore == activeAfter && !activeAfter
    if visibleAtInit || keyAtInit || visibleAfter || keyAfter {
        focus.windowVisible = focus.windowVisible || visibleAtInit || visibleAfter
        focus.windowKey = focus.windowKey || keyAtInit || keyAfter
        focus.windowStopped = true
    }
    if activeBefore != activeAfter {
        focus.activationChanged = true
        focus.windowStopped = true
    }
    var image: CGImage?
    var snapshot: [String: Any] = [:]
    if usable {
        let shot = snapshotCache(view, label: "unordered-window", reader: reader, directory: directory, arm: arm, pass: pass, width: width)
        if let shotImage = shot.0, hasChroma(readPixels(shotImage, reader)) {
            image = shotImage
            snapshot = shot.1
        } else {
            snapshot = shot.1
            snapshot["chroma"] = false
        }
    }
    window.close()
    if let root, view.superview !== root { root.addSubview(view) }
    view.frame = savedFrame
    return (image, snapshot, [
        "usable": usable,
        "defer": false,
        "ordered": false,
        "visibleAtInit": visibleAtInit,
        "keyAtInit": keyAtInit,
        "visibleAfterContent": visibleAfter,
        "keyAfterContent": keyAfter,
        "appActiveBefore": activeBefore,
        "appActiveAfter": activeAfter,
    ])
}

func bindReader(_ asset: CGImage) throws -> (mode: ReaderMode, detail: [String: Any]) {
    let direct = readPixels(asset, .direct)
    let flipped = readPixels(asset, .yDown)
    let directOK = isRed(direct, 0, 0) && isGreen(direct, 0, 18) && isBlue(direct, 26, 0)
    let flippedOK = isRed(flipped, 0, 0) && isGreen(flipped, 0, 18) && isBlue(flipped, 26, 0)
    let detail: [String: Any] = [
        "directTopLeft": sample(direct, 0, 0),
        "yDownTopLeft": sample(flipped, 0, 0),
        "directPassesAsset": directOK,
        "yDownPassesAsset": flippedOK,
    ]
    if directOK { return (.direct, detail) }
    if flippedOK { return (.yDown, detail) }
    throw CocoaError(.fileReadCorruptFile)
}

func bindComposite(_ asset: CGImage, reader: ReaderMode) throws -> (mode: CompositeMode, detail: [String: Any]) {
    let viewport = CGSize(width: 80, height: 60)
    let top = CGRect(x: 18, y: 16, width: 32, height: 24)
    func check(_ mode: CompositeMode) throws -> (Bool, [String: Any]) {
        let image = try compositeImage(asset, at: top, viewport: viewport, mode: mode)
        let direct = readPixels(image, reader)
        let temporary = URL(fileURLWithPath: NSTemporaryDirectory()).appendingPathComponent("orient-calibration-\(mode == .yDown ? "ydown" : "bottom").png")
        try pngData(image).write(to: temporary)
        let stored = readPixels(loadCG(temporary), reader)
        let directOK = isRed(direct, 18, 16) && isGreen(direct, 18, 34)
        let storedOK = isRed(stored, 18, 16) && isGreen(stored, 18, 34)
        return (directOK && storedOK, [
            "directRed": sample(direct, 18, 16),
            "storedRed": sample(stored, 18, 16),
            "storedGreen": sample(stored, 18, 34),
            "passes": directOK && storedOK,
        ])
    }
    let down = try check(.yDown)
    let bottom = try check(.bottomLeft)
    let detail: [String: Any] = [
        "inputRect": "top-left (18, 16, 32, 24)",
        "yDown": down.1,
        "bottomLeft": bottom.1,
        "chosen": down.0 ? "yDown" : bottom.0 ? "bottomLeft" : "none",
    ]
    if down.0 { return (.yDown, detail) }
    if bottom.0 { return (.bottomLeft, detail) }
    throw CocoaError(.fileWriteUnknown)
}

func flipRect(_ image: CGImage, rect: CGRect, viewport: CGSize, reader: ReaderMode) throws -> CGImage {
    var bitmap = readPixels(image, reader)
    let x0 = Int(rect.minX.rounded())
    let y0 = Int(rect.minY.rounded())
    let width = Int(rect.width.rounded())
    let height = Int(rect.height.rounded())
    guard x0 >= 0, y0 >= 0, x0 + width <= bitmap.width, y0 + height <= bitmap.height, height > 1 else {
        throw CocoaError(.coderInvalidValue)
    }
    for y in 0..<(height / 2) {
        for x in 0..<width {
            let above = (y0 + y) * bitmap.width + (x0 + x)
            let below = (y0 + height - 1 - y) * bitmap.width + (x0 + x)
            bitmap.pixels.swapAt(above, below)
        }
    }
    let flipped = try imageFromTopLeft(bitmap, reader: reader)
    let check = readPixels(flipped, reader)
    if sample(check, x0, y0) != sample(bitmap, x0, y0) { throw CocoaError(.fileWriteUnknown) }
    return flipped
}

func imageFromTopLeft(_ bitmap: Bitmap, reader: ReaderMode) throws -> CGImage {
    func make(_ pixels: [RGBA]) throws -> CGImage {
        var copy = pixels
        let context = CGContext(
            data: &copy, width: bitmap.width, height: bitmap.height, bitsPerComponent: 8, bytesPerRow: bitmap.width * 4,
            space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
        guard let image = context.makeImage() else { throw CocoaError(.fileWriteUnknown) }
        return image
    }
    let upright = try make(bitmap.pixels)
    if sample(readPixels(upright, reader), 0, 0) == sample(bitmap, 0, 0) { return upright }
    var reversed = bitmap.pixels
    let width = bitmap.width
    for y in 0..<(bitmap.height / 2) {
        for x in 0..<width {
            reversed.swapAt(y * width + x, (bitmap.height - 1 - y) * width + x)
        }
    }
    let flipped = try make(reversed)
    if sample(readPixels(flipped, reader), 0, 0) == sample(bitmap, 0, 0) { return flipped }
    throw CocoaError(.fileWriteUnknown)
}

func compositeImage(_ image: CGImage, at rect: CGRect, viewport: CGSize, mode: CompositeMode) throws -> CGImage {
    let pixelsWide = Int(viewport.width.rounded())
    let pixelsHigh = Int(viewport.height.rounded())
    let context = CGContext(
        data: nil, width: pixelsWide, height: pixelsHigh, bitsPerComponent: 8, bytesPerRow: 0,
        space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    context.interpolationQuality = .none
    context.setFillColor(CGColor(srgbRed: 1, green: 1, blue: 1, alpha: 1))
    let drawRect: CGRect
    if mode == .yDown {
        context.translateBy(x: 0, y: viewport.height)
        context.scaleBy(x: 1, y: -1)
        drawRect = rect
    } else {
        drawRect = CGRect(x: rect.minX, y: viewport.height - rect.maxY, width: rect.width, height: rect.height)
    }
    context.fill(CGRect(x: 0, y: 0, width: viewport.width, height: viewport.height))
    context.draw(image, in: drawRect)
    guard let result = context.makeImage() else { throw CocoaError(.fileWriteUnknown) }
    return result
}

func readPixels(_ image: CGImage, _ mode: ReaderMode) -> Bitmap {
    let width = image.width
    let height = image.height
    var pixels = [RGBA](repeating: RGBA(r: 0, g: 0, b: 0, a: 0), count: width * height)
    let context = CGContext(
        data: &pixels, width: width, height: height, bitsPerComponent: 8, bytesPerRow: width * 4,
        space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    if mode == .yDown {
        context.translateBy(x: 0, y: CGFloat(height))
        context.scaleBy(x: 1, y: -1)
    }
    context.draw(image, in: CGRect(x: 0, y: 0, width: width, height: height))
    return Bitmap(width: width, height: height, pixels: pixels)
}

func isRed(_ image: Bitmap, _ x: Int, _ y: Int) -> Bool {
    guard let pixel = image.at(x, y) else { return false }
    return pixel.r == 255 && pixel.g == 0 && pixel.b == 0
}

func isGreen(_ image: Bitmap, _ x: Int, _ y: Int) -> Bool {
    guard let pixel = image.at(x, y) else { return false }
    return pixel.r == 0 && pixel.g == 170 && pixel.b == 0
}

func isBlue(_ image: Bitmap, _ x: Int, _ y: Int) -> Bool {
    guard let pixel = image.at(x, y) else { return false }
    return pixel.r == 0 && pixel.g == 0 && pixel.b == 255
}

func nonblank(_ image: Bitmap) -> Int {
    image.pixels.reduce(0) { $0 + (($1.r < 250 || $1.g < 250 || $1.b < 250) ? 1 : 0) }
}

func sample(_ image: Bitmap, _ x: Int, _ y: Int) -> [Int] {
    guard let pixel = image.at(x, y) else { return [] }
    return [Int(pixel.r), Int(pixel.g), Int(pixel.b), Int(pixel.a)]
}

func summarize(_ image: Bitmap) -> [String: Any] {
    func first(_ match: (RGBA) -> Bool) -> [String: Int] {
        for y in 0..<image.height {
            for x in 0..<image.width where match(image.pixels[y * image.width + x]) {
                return ["x": x, "y": y]
            }
        }
        return [:]
    }
    return [
        "red": first { $0.r == 255 && $0.g == 0 && $0.b == 0 },
        "green": first { $0.r == 0 && $0.g == 170 && $0.b == 0 },
        "nonblank": nonblank(image),
    ]
}

func imageProperties(_ url: URL) -> [String: Any] {
    guard let source = CGImageSourceCreateWithURL(url as CFURL, nil) else { return ["error": "unreadable"] }
    let props = CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [String: Any] ?? [:]
    let tiff = props[kCGImagePropertyTIFFDictionary as String] as? [String: Any] ?? [:]
    return [
        "keys": props.keys.sorted(),
        "orientation": props[kCGImagePropertyOrientation as String] ?? "absent",
        "tiffOrientation": tiff["Orientation"] ?? "absent",
        "pixelWidth": props[kCGImagePropertyPixelWidth as String] ?? 0,
        "pixelHeight": props[kCGImagePropertyPixelHeight as String] ?? 0,
    ]
}

func hostRecord(reader: (mode: ReaderMode, detail: [String: Any]), composite: (mode: CompositeMode, detail: [String: Any]), properties: [String: Any], focus: FocusState) -> [String: Any] {
    [
        "arch": architecture(),
        "backingScaleFactor": NSScreen.main.map { Double($0.backingScaleFactor) } ?? -1,
        "locale": Locale.current.identifier,
        "appearance": "NSAppearance.aqua / SwiftUI colorScheme light",
        "renderScale": 1,
        "pixelReader": reader.mode == .direct ? "direct" : "yDown",
        "pixelReaderCheck": reader.detail,
        "composite": composite.mode == .yDown ? "yDown" : "bottomLeft",
        "compositeCheck": composite.detail,
        "assetProperties": properties,
        "referenceInput": "sourceDeclaration.values",
        "candidateFit": "plan.fields.fit",
        "focus": [
            "activationPolicy": focus.activationPolicy,
            "activationPolicyAccepted": focus.activationPolicyAccepted,
            "appActiveAtStart": focus.appActiveAtStart,
            "appActiveAtEnd": focus.appActiveAtEnd,
            "activationChanged": focus.activationChanged,
            "windowAttempts": focus.windowAttempts,
            "windowVisible": focus.windowVisible,
            "windowKey": focus.windowKey,
            "windowStopped": focus.windowStopped,
            "foregroundOrder": "not called",
            "keyWindowRequest": "not called",
        ],
    ]
}

func appendEnvironment(_ directory: URL, focus: FocusState, reader: ReaderMode, composite: CompositeMode) {
    let lines = [
        "pixelReader=\(reader == .direct ? "direct" : "yDown")",
        "composite=\(composite == .yDown ? "yDown" : "bottomLeft")",
        "activationPolicy=\(focus.activationPolicy)",
        "activationPolicyAccepted=\(focus.activationPolicyAccepted)",
        "appActiveAtStart=\(focus.appActiveAtStart)",
        "appActiveAtEnd=\(focus.appActiveAtEnd)",
        "activationChanged=\(focus.activationChanged)",
        "windowAttempts=\(focus.windowAttempts)",
        "windowVisible=\(focus.windowVisible)",
        "windowKey=\(focus.windowKey)",
        "windowStopped=\(focus.windowStopped)",
        "foregroundOrder=not called",
        "keyWindowRequest=not called",
    ]
    let url = directory.appendingPathComponent("environment.txt")
    let prior = (try? String(contentsOf: url, encoding: .utf8)) ?? ""
    try? (prior + lines.joined(separator: "\n") + "\n").write(to: url, atomically: true, encoding: .utf8)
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

func swiftScene(values: [String: Any], viewport: CGSize, asset: CGImage) -> AnyView {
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
}

struct Rendered {
    var png: Data
    var meta: [String: Any]
}

@MainActor func renderSwiftUI(_ view: AnyView, size: CGSize) throws -> Rendered {
    let renderer = ImageRenderer(content: view)
    renderer.scale = 1
    renderer.isOpaque = true
    renderer.proposedSize = ProposedViewSize(width: size.width, height: size.height)
    guard let image = renderer.cgImage else { throw CocoaError(.fileWriteUnknown) }
    return Rendered(png: try pngData(image), meta: [
        "backend": "SwiftUI.ImageRenderer",
        "input": "sourceDeclaration.values",
        "pixelWidth": image.width,
        "pixelHeight": image.height,
    ])
}

func caseItem(_ cases: [[String: Any]], _ fit: String) -> [String: Any] {
    cases.first { ($0["id"] as? String) == fit }!
}

func sha256Hex(_ data: Data) -> String {
    SHA256.hash(data: data).map { String(format: "%02x", $0) }.joined()
}

func number(_ value: Any) -> Double { (value as! NSNumber).doubleValue }
func text(_ value: Any?) -> String { value as? String ?? "" }
func dict(_ value: Any?) -> [String: Any] { value as? [String: Any] ?? [:] }
func frameOf(_ value: [String: Any]) -> CGRect {
    CGRect(x: number(value["x"]!), y: number(value["y"]!), width: number(value["width"]!), height: number(value["height"]!))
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

func note(_ text: String) {
    fputs(text + "\n", stderr)
    fflush(stderr)
}
