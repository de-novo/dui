import SwiftUI
import UIKit

final class RenderController: ObservableObject {
    @Published var model: SourceModel?
    @Published var environment = RenderEnvironment()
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
        guard let data = try? Data(contentsOf: controlURL), let control = try? JSONDecoder().decode(RenderControl.self, from: data), control.nonce != nonce else { return }
        nonce = control.nonce
        let fixtureURL = documents.appendingPathComponent("fixtures").appendingPathComponent(control.fixture)
        do {
            let fixtureData = try Data(contentsOf: fixtureURL)
            let decoded = try JSONDecoder().decode(SourceModel.self, from: fixtureData)
            environment = control.environment ?? RenderEnvironment()
            model = decoded
        } catch {
            writeReady(control, ok: false, error: "fixture decode failed: \(error)")
            return
        }
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.22) { [weak self] in
            self?.writeReady(control, ok: true, error: nil)
        }
    }

    func writeReady(_ control: RenderControl, ok: Bool, error: String?) {
        let payload: [String: Any] = ["nonce": control.nonce, "cell": control.cell, "ok": ok, "error": error as Any]
        guard let data = try? JSONSerialization.data(withJSONObject: payload) else { return }
        writeAtomic(data, to: documents.appendingPathComponent("ready.json"))
    }
}

struct RendererRepresentable: UIViewRepresentable {
    @ObservedObject var controller: RenderController

    func makeUIView(context: Context) -> ModelRenderView {
        let view = ModelRenderView()
        view.backgroundColor = .white
        view.isOpaque = true
        return view
    }

    func updateUIView(_ view: ModelRenderView, context: Context) {
        view.model = controller.model
        view.environment = controller.environment
    }
}

struct RootView: View {
    @StateObject private var controller = RenderController()

    var body: some View {
        RendererRepresentable(controller: controller)
            .frame(width: 390, height: 844)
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
