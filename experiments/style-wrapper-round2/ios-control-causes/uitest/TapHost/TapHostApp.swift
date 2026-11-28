import SwiftUI
import UIKit

@MainActor final class Counts: ObservableObject {
    @Published var values: [String: Int] = [
        "swiftui-enabled": 0,
        "swiftui-disabled": 0,
        "uikit-default-enabled": 0,
        "uikit-default-disabled": 0,
        "uikit-config-enabled": 0,
        "uikit-config-disabled": 0,
    ]
    func bump(_ id: String) { values[id, default: 0] += 1 }
}

struct KitButton: UIViewRepresentable {
    let model: String
    let enabled: Bool
    let id: String
    @ObservedObject var counts: Counts

    func makeUIView(context: Context) -> UIButton {
        let button: UIButton
        if model == "legacy-system" {
            let legacy = UIButton(type: .system)
            legacy.setTitle("Save", for: .normal)
            legacy.titleLabel?.font = .systemFont(ofSize: 17)
            button = legacy
        } else {
            var configuration = UIButton.Configuration.bordered()
            configuration.title = "Save"
            configuration.titleTextAttributesTransformer = UIConfigurationTextAttributesTransformer { incoming in
                var outgoing = incoming
                outgoing.font = .systemFont(ofSize: 17)
                return outgoing
            }
            button = UIButton(configuration: configuration)
        }
        button.isEnabled = enabled
        button.accessibilityIdentifier = id
        button.addAction(UIAction { _ in counts.bump(id) }, for: .touchUpInside)
        return button
    }

    func updateUIView(_ button: UIButton, context: Context) {
        button.isEnabled = enabled
    }

    func sizeThatFits(_ proposal: ProposedViewSize, uiView: UIButton, context: Context) -> CGSize? {
        uiView.intrinsicContentSize
    }
}

struct Board: View {
    @StateObject private var counts = Counts()

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            swiftRow("swiftui-enabled", enabled: true)
            swiftRow("swiftui-disabled", enabled: false)
            kitRow("uikit-default-enabled", model: "legacy-system", enabled: true)
            kitRow("uikit-default-disabled", model: "legacy-system", enabled: false)
            kitRow("uikit-config-enabled", model: "configuration-bordered", enabled: true)
            kitRow("uikit-config-disabled", model: "configuration-bordered", enabled: false)
        }
        .padding(16)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .background(Color.white)
    }

    private func swiftRow(_ id: String, enabled: Bool) -> some View {
        HStack {
            Button(action: { counts.bump(id) }) {
                Text("Save").font(.system(size: 17))
            }
            .buttonStyle(.bordered)
            .disabled(!enabled)
            .accessibilityIdentifier(id)
            Text(String(counts.values[id] ?? 0))
                .font(.system(size: 17))
                .accessibilityIdentifier(id + "-count")
        }
    }

    private func kitRow(_ id: String, model: String, enabled: Bool) -> some View {
        HStack {
            KitButton(model: model, enabled: enabled, id: id, counts: counts)
            Text(String(counts.values[id] ?? 0))
                .font(.system(size: 17))
                .accessibilityIdentifier(id + "-count")
        }
    }
}

@main struct TapHostApp: App {
    var body: some Scene {
        WindowGroup { Board().environment(\.colorScheme, .light) }
    }
}
