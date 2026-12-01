import SwiftUI
import UIKit

final class RenderController: ObservableObject {
    @Published var model: SourceModel?
    @Published var environment = RenderEnvironment()
    @Published var unresolvedLabels = true
    @Published var frameExport = false
    let frameStore = DuiFrameStore()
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
        guard let data = try? encoder.encode(frameStore.snapshot()) else { return }
        writeAtomic(data, to: documents.appendingPathComponent("frames.json"))
    }

    func writeReady(_ control: RenderControl, ok: Bool, error: String?) {
        let payload: [String: Any] = ["nonce": control.nonce, "cell": control.cell, "ok": ok, "error": error as Any]
        guard let data = try? JSONSerialization.data(withJSONObject: payload) else { return }
        writeAtomic(data, to: documents.appendingPathComponent("ready.json"))
    }
}

struct RootView: View {
    @StateObject private var controller = RenderController()

    var body: some View {
        Group {
            if let model = controller.model {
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
