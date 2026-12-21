import SwiftUI
import UIKit

final class RenderController: ObservableObject {
    @Published var model: SourceModel?
    @Published var sharedTree: SharedLayoutTree?
    @Published var environment = RenderEnvironment()
    @Published var unresolvedLabels = true
    @Published var frameExport = false
    let frameStore = DuiFrameStore()
    let sharedDiagnostics = IOSSharedLayoutDiagnostics()
    private var measuredMissingGlyphCount = 0
    private var measuredProbeWidth = 0.0
    private var measuredProbeHeight = 0.0
    private var measuredProbeAscent = 0.0
    private var nonce = -1
    private var timer: Timer?

    func start() {
        timer?.invalidate()
        timer = Timer.scheduledTimer(withTimeInterval: 0.04, repeats: true) { [weak self] _ in
            self?.poll()
        }
    }

    var documents: URL {
        FileManager.default.urls(for: .documentDirectory, in: .userDomainMask)[0]
    }

    func writeAtomic(_ data: Data, to url: URL) {
        try? data.write(to: url, options: .atomic)
    }

    func poll() {
        let controlURL = documents.appendingPathComponent("control.json")
        guard let data = try? Data(contentsOf: controlURL),
              let control = try? JSONDecoder().decode(RenderControl.self, from: data),
              control.nonce != nonce else { return }
        nonce = control.nonce
        let fixtureURL = documents.appendingPathComponent("fixtures").appendingPathComponent(control.fixture)
        do {
            let fixtureData = try Data(contentsOf: fixtureURL)
            let decoded = try JSONDecoder().decode(SourceModel.self, from: fixtureData)
            var decodedTree: SharedLayoutTree?
            if let layoutTree = control.layoutTree {
                let treeData = try Data(contentsOf: documents.appendingPathComponent("fixtures").appendingPathComponent(layoutTree))
                decodedTree = try JSONDecoder().decode(SharedLayoutTree.self, from: treeData)
            }
            sharedTree = decodedTree
            measuredMissingGlyphCount = 0
            if control.glyphCoverageProbe == true {
                let probe = CoreTextMeasure.measureLayoutText(
                    text: "한국어 中文 😀",
                    family: "Dui Missing Family 31e6f42d, system-ui, sans-serif",
                    size: 24,
                    weight: 400,
                    italic: false,
                    letterSpacing: 0,
                    lineHeight: nil,
                    whiteSpace: "nowrap",
                    availableWidth: 360
                )
                measuredMissingGlyphCount = probe.missingGlyphs
                measuredProbeWidth = probe.width
                measuredProbeHeight = probe.height
                measuredProbeAscent = probe.ascent
            }
            let input = control.environment
            var nextEnvironment = RenderEnvironment(
                viewportWidth: input?.viewportWidth ?? 390,
                viewportHeight: input?.viewportHeight ?? 844,
                fontScale: input?.fontScale ?? 1,
                colorScheme: "light",
                interaction: input?.interaction,
                motionTimeMs: input?.motionTimeMs ?? 0,
                gestureProgress: input?.gestureProgress ?? 0,
                scrollProgress: input?.scrollProgress ?? 0
            )
            let scheme = resolvedDocumentColorScheme(
                model: decoded,
                explicit: input?.colorScheme,
                viewportWidth: nextEnvironment.viewportWidth,
                viewportHeight: nextEnvironment.viewportHeight,
                initialFontSize: 16
            )
            nextEnvironment.colorScheme = scheme.scheme
            nextEnvironment.colorSchemeUnproven = scheme.unproven
            environment = nextEnvironment
            unresolvedLabels = control.unresolvedLabels ?? true
            frameExport = control.frameExport ?? false
            frameStore.clear()
            sharedDiagnostics.paintedMissingGlyphCount = 0
            sharedDiagnostics.issues = [:]
            model = decoded
        } catch {
            writeReady(control, ok: false, error: "fixture decode failed: \(error)")
            return
        }
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.28) { [weak self] in
            self?.writeFrames(control)
            self?.writeReady(control, ok: true, error: nil)
        }
    }

    func writeFrames(_ control: RenderControl) {
        guard frameExport else { return }
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
        let data: Data?
        if let sharedTree {
            data = try? encoder.encode(SharedLayoutFlatten.boxes(sharedTree))
        } else {
            data = try? encoder.encode(frameStore.snapshot())
        }
        guard let data else { return }
        writeAtomic(data, to: documents.appendingPathComponent("frames.json"))
    }

    func writeReady(_ control: RenderControl, ok: Bool, error: String?) {
        var payload: [String: Any] = ["nonce": control.nonce, "cell": control.cell, "ok": ok, "error": error as Any]
        if sharedTree != nil {
            payload["paintedMissingGlyphs"] = sharedDiagnostics.paintedMissingGlyphCount
            payload["issues"] = sharedDiagnostics.issues
        }
        if control.glyphCoverageProbe == true {
            payload["measuredMissingGlyphs"] = measuredMissingGlyphCount
            payload["measuredProbeWidth"] = measuredProbeWidth
            payload["measuredProbeHeight"] = measuredProbeHeight
            payload["measuredProbeAscent"] = measuredProbeAscent
        }
        guard let data = try? JSONSerialization.data(withJSONObject: payload) else { return }
        writeAtomic(data, to: documents.appendingPathComponent("ready.json"))
    }
}

struct RootView: View {
    @StateObject private var controller = RenderController()

    var body: some View {
        Group {
            if let model = controller.model, let tree = controller.sharedTree {
                IOSSharedLayoutRepresentable(
                    model: model,
                    tree: tree,
                    environment: controller.environment,
                    diagnostics: controller.sharedDiagnostics,
                    unresolvedLabels: controller.unresolvedLabels
                )
                .frame(width: tree.viewport.width, height: tree.viewport.height, alignment: .topLeading)
            } else if let model = controller.model {
                SwiftUINativeModelView(
                    model: model,
                    environment: controller.environment,
                    unresolvedLabels: controller.unresolvedLabels,
                    frameStore: controller.frameExport ? controller.frameStore : nil
                )
            } else {
                Color.white.frame(width: 390, height: 844, alignment: .topLeading)
            }
        }
        .frame(width: 390, height: 844, alignment: .topLeading)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .background(Color.white)
        .ignoresSafeArea()
        .statusBarHidden(true)
        .persistentSystemOverlays(.hidden)
        .onAppear { controller.start() }
    }
}

@main
struct DuiRenderIosApp: App {
    var body: some Scene {
        WindowGroup { RootView() }
    }
}
