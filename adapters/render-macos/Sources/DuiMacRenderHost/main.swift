import AppKit
import DuiAppKitRenderer
import DuiMacModel
import DuiSwiftUIRenderer
import Foundation
import ScreenCaptureKit
import SwiftUI

struct Job: Decodable {
    let fixture: String
    let output: String
    let width: Double
    let height: Double
    let fontScale: Double?
    let colorScheme: String?
    let interaction: String?
    let motionTimeMs: Double?
    let unresolvedLabels: Bool?
    let boundsOutput: String?
    let diagnosticsOutput: String?
    let layoutTree: String?
}

struct Manifest: Decodable {
    let jobs: [Job]
}

enum HostError: Error, CustomStringConvertible {
    case usage
    case captureFailed(String, Int32)

    var description: String {
        switch self {
        case .usage: "usage: dui-mac-render --renderer swiftui|appkit --manifest manifest.json"
        case .captureFailed(let output, let code): "screencapture failed for \(output) with exit \(code)"
        }
    }
}

func argumentValue(_ name: String) -> String? {
    guard let index = CommandLine.arguments.firstIndex(of: name), index + 1 < CommandLine.arguments.count else { return nil }
    return CommandLine.arguments[index + 1]
}

guard let renderer = argumentValue("--renderer"), ["swiftui", "appkit"].contains(renderer),
      let manifestPath = argumentValue("--manifest") else {
    FileHandle.standardError.write(Data(HostError.usage.description.utf8))
    exit(2)
}

let manifestURL = URL(fileURLWithPath: manifestPath)
let manifest = try JSONDecoder().decode(Manifest.self, from: Data(contentsOf: manifestURL))

let app = NSApplication.shared
app.setActivationPolicy(.accessory)
let initialFrame = NSRect(x: 24, y: 110, width: 390, height: 844)
let window = NSWindow(contentRect: initialFrame, styleMask: [.borderless], backing: .buffered, defer: false)
window.isOpaque = true
window.hasShadow = false
window.backgroundColor = .white
window.level = NSWindow.Level(rawValue: Int(CGWindowLevelForKey(.floatingWindow)) + 20)
window.collectionBehavior = [.canJoinAllSpaces]
window.orderFrontRegardless()
app.activate(ignoringOtherApps: true)
pumpRunLoop(0.2)
let windowNumber = window.windowNumber
let backingScale = window.screen?.backingScaleFactor ?? NSScreen.main?.backingScaleFactor ?? 2
let scWindow = try? await {
    let content = try await SCShareableContent.excludingDesktopWindows(false, onScreenWindowsOnly: true)
    return content.windows.first(where: { Int($0.windowID) == windowNumber })
}()

func pumpRunLoop(_ seconds: Double) {
    RunLoop.current.run(until: Date(timeIntervalSinceNow: seconds))
}

func captureWithScreenCaptureKit(scWindow: SCWindow, output: String, width: Double, height: Double, scale: Double) async throws {
    let configuration = SCStreamConfiguration()
    configuration.width = max(1, Int((width * scale).rounded()))
    configuration.height = max(1, Int((height * scale).rounded()))
    configuration.showsCursor = false
    configuration.captureResolution = .best
    configuration.colorSpaceName = CGColorSpace.sRGB
    let filter = SCContentFilter(desktopIndependentWindow: scWindow)
    let image = try await SCScreenshotManager.captureImage(contentFilter: filter, configuration: configuration)
    let bitmap = NSBitmapImageRep(cgImage: image)
    guard let png = bitmap.representation(using: .png, properties: [:]) else {
        throw HostError.captureFailed(output, -21)
    }
    try png.write(to: URL(fileURLWithPath: output), options: .atomic)
}

var failures = 0
for (index, job) in manifest.jobs.enumerated() {
    do {
            let modelData = try Data(contentsOf: URL(fileURLWithPath: job.fixture))
            let model = try JSONDecoder().decode(SourceModel.self, from: modelData)
            let scheme = resolvedDocumentColorScheme(model: model, explicit: job.colorScheme)
            let environment = RenderEnvironment(
                viewportWidth: job.width,
                viewportHeight: job.height,
                fontScale: job.fontScale ?? 1,
                colorScheme: scheme.scheme,
                colorSchemeUnproven: scheme.unproven,
                interaction: job.interaction,
                motionTimeMs: job.motionTimeMs ?? 0
            )
            window.setContentSize(NSSize(width: job.width, height: job.height))
            var sharedTree: SharedLayoutTree?
            if let layoutTreePath = job.layoutTree {
                sharedTree = try JSONDecoder().decode(SharedLayoutTree.self, from: Data(contentsOf: URL(fileURLWithPath: layoutTreePath)))
            }
            let useSharedLayout = sharedTree != nil
            let swiftUIFrameStore = renderer == "swiftui" && !useSharedLayout && job.boundsOutput != nil ? DuiSwiftUIRenderer.DuiFrameStore() : nil
            let appKitFrameStore = renderer == "appkit" && !useSharedLayout && job.boundsOutput != nil ? DuiMacModel.DuiMacFrameStore() : nil
            let diagnosticsStore = job.diagnosticsOutput != nil ? DuiMacModel.DuiDiagnosticStore() : nil
            let unresolvedLabels = job.unresolvedLabels ?? true
            if let sharedTree {
                if renderer == "swiftui" {
                    window.contentView = NSHostingView(rootView: SwiftUISharedLayoutView(model: model, tree: sharedTree, environment: environment, unresolvedLabels: unresolvedLabels, diagnosticsStore: diagnosticsStore))
                } else {
                    window.contentView = SharedLayoutView(model: model, tree: sharedTree, environment: environment, unresolvedLabels: unresolvedLabels, diagnosticsStore: diagnosticsStore)
                }
            } else if renderer == "swiftui" {
                window.contentView = NSHostingView(rootView: SwiftUINativeModelView(model: model, environment: environment, unresolvedLabels: unresolvedLabels, frameStore: swiftUIFrameStore, diagnosticsStore: diagnosticsStore))
            } else {
                window.contentView = DuiAppKitNativeRenderer.makeView(model: model, environment: environment, unresolvedLabels: unresolvedLabels, frameStore: appKitFrameStore, diagnosticsStore: diagnosticsStore)
            }
            window.contentView?.needsDisplay = true
            window.displayIfNeeded()
            pumpRunLoop(0.04)
            if let boundsOutput = job.boundsOutput {
                pumpRunLoop(0.08)
                let encoder = JSONEncoder()
                encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
                let data: Data?
                if let sharedTree {
                    data = try encoder.encode(SharedLayoutFlatten.boxes(sharedTree))
                } else if let swiftUIFrameStore {
                    data = try encoder.encode(swiftUIFrameStore.snapshot())
                } else if let appKitFrameStore {
                    if let native = window.contentView as? AppKitNativeModelView { native.publishFrames() }
                    data = try encoder.encode(appKitFrameStore.snapshot())
                } else {
                    data = nil
                }
                if let data {
                    let boundsURL = URL(fileURLWithPath: boundsOutput)
                    try FileManager.default.createDirectory(at: boundsURL.deletingLastPathComponent(), withIntermediateDirectories: true)
                    try data.write(to: boundsURL, options: .atomic)
                }
            }
            if let diagnosticsOutput = job.diagnosticsOutput, let diagnosticsStore {
                let payload: [String: Any] = ["issues": diagnosticsStore.snapshot()]
                let data = try JSONSerialization.data(withJSONObject: payload, options: [.prettyPrinted, .sortedKeys])
                let diagnosticsURL = URL(fileURLWithPath: diagnosticsOutput)
                try FileManager.default.createDirectory(at: diagnosticsURL.deletingLastPathComponent(), withIntermediateDirectories: true)
                try data.write(to: diagnosticsURL, options: .atomic)
            }

            let outputURL = URL(fileURLWithPath: job.output)
            try FileManager.default.createDirectory(at: outputURL.deletingLastPathComponent(), withIntermediateDirectories: true)
            do {
                guard let scWindow else { throw HostError.captureFailed(job.output, -20) }
                try await captureWithScreenCaptureKit(scWindow: scWindow, output: job.output, width: job.width, height: job.height, scale: backingScale)
            } catch {
                FileHandle.standardError.write(Data("screencapturekit fallback for \(job.output): \(error)\n".utf8))
                let process = Process()
                process.executableURL = URL(fileURLWithPath: "/usr/sbin/screencapture")
                process.arguments = ["-x", "-o", "-l", String(windowNumber), job.output]
                try process.run()
                process.waitUntilExit()
                guard process.terminationStatus == 0 else {
                    throw HostError.captureFailed(job.output, process.terminationStatus)
                }
                let conversion = Process()
                conversion.executableURL = URL(fileURLWithPath: "/usr/bin/sips")
                conversion.arguments = ["-m", "/System/Library/ColorSync/Profiles/sRGB Profile.icc", job.output]
                try conversion.run()
                conversion.waitUntilExit()
            }
            let line: [String: Any] = [
                "index": index,
                "fixture": job.fixture,
                "output": job.output,
                "renderer": renderer,
                "windowNumber": windowNumber,
            ]
            if let json = try? JSONSerialization.data(withJSONObject: line),
               let text = String(data: json, encoding: .utf8) {
                print(text)
                fflush(stdout)
            }
        } catch {
            failures += 1
            FileHandle.standardError.write(Data("render job \(index) \(job.fixture): \(error)\n".utf8))
        }
    }
window.orderOut(nil)
exit(failures == 0 ? 0 : 1)
