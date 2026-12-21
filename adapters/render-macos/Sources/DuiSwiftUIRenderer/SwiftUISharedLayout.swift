import DuiMacModel
import SwiftUI

/// SwiftUI adapter shell for the shared-layout paint path. The shared tree owns
/// geometry; SwiftUI only hosts the exact-position painter and does not re-layout it.
public struct SwiftUISharedLayoutView: NSViewRepresentable {
    public let model: SourceModel
    public let tree: SharedLayoutTree
    public let environment: RenderEnvironment
    public let unresolvedLabels: Bool
    public let diagnosticsStore: DuiDiagnosticStore?

    public init(
        model: SourceModel,
        tree: SharedLayoutTree,
        environment: RenderEnvironment,
        unresolvedLabels: Bool = true,
        diagnosticsStore: DuiDiagnosticStore? = nil
    ) {
        self.model = model
        self.tree = tree
        self.environment = environment
        self.unresolvedLabels = unresolvedLabels
        self.diagnosticsStore = diagnosticsStore
    }

    public func makeNSView(context: Context) -> SharedLayoutView {
        SharedLayoutView(
            model: model,
            tree: tree,
            environment: environment,
            unresolvedLabels: unresolvedLabels,
            diagnosticsStore: diagnosticsStore
        )
    }

    public func updateNSView(_ nsView: SharedLayoutView, context: Context) {}
}
