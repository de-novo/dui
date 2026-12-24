// The launch screens that belong to a whole application: DocumentGroupLaunchScene stands before the
// windows of a DocumentGroup, so each case is an application of its own, which starts in place of
// the one that opens panels. DocumentLaunchView stands beside them in a window of its own, with the
// same arguments. What an application gives is a plain block or a short text.
import SwiftUI
import UIKit
import UniformTypeIdentifiers

struct SceneCase {
  let id: String
  let source: String
  let start: @MainActor () -> Void
}

private struct Note: FileDocument {
  static var readableContentTypes: [UTType] { [.plainText] }
  init() {}
  init(configuration: ReadConfiguration) {}
  func fileWrapper(configuration: WriteConfiguration) throws -> FileWrapper { FileWrapper(regularFileWithContents: Data()) }
}

private let sky = Color(.sRGB, red: 0.8, green: 0.9, blue: 1)
private let teal = Color(.sRGB, red: 0, green: 128 / 255, blue: 128 / 255)
private let plum = Color(.sRGB, red: 128 / 255, green: 0, blue: 128 / 255)

/// What iOS tells an accessory view, and where the view stands.
@MainActor private var told: [String: [Double]] = [:]
private func numbers(_ rect: CGRect) -> [Double] { [rect.minX, rect.minY, rect.width, rect.height].map { (Double($0) * 1000).rounded() / 1000 } }

/// A block of 40 points around a place of the page, in a view that takes all its room.
private struct Accessory: View {
  let name: String
  let geometry: DocumentLaunchGeometryProxy
  let color: Color
  let at: CGPoint
  var body: some View {
    color.frame(width: 40, height: 40).position(at)
      .onGeometryChange(for: CGRect.self) { $0.frame(in: .global) } action: { place in
        told[name] = numbers(place)
        told["frame"] = numbers(geometry.frame)
        told["titleViewFrame"] = numbers(geometry.titleViewFrame)
      }
  }
}
@MainActor private func behind(_ geometry: DocumentLaunchGeometryProxy) -> some View {
  Accessory(name: "behind", geometry: geometry, color: teal, at: CGPoint(x: geometry.titleViewFrame.minX, y: geometry.titleViewFrame.minY))
}
@MainActor private func over(_ geometry: DocumentLaunchGeometryProxy) -> some View {
  Accessory(name: "over", geometry: geometry, color: plum, at: CGPoint(x: geometry.titleViewFrame.maxX, y: geometry.titleViewFrame.minY + 60))
}

@MainActor private func notes() -> some Scene {
  DocumentGroup(newDocument: Note()) { _ in Text("Open") }
}
@ViewBuilder @MainActor private func buttons() -> some View {
  NewDocumentButton("Start Writing")
  Button("Choose a Template") {}
}

private struct GroupPlain: App {
  var body: some Scene {
    notes()
    DocumentGroupLaunchScene("Notes") { NewDocumentButton("Start Writing") }
  }
}
private struct GroupUntitled: App {
  var body: some Scene {
    notes()
    DocumentGroupLaunchScene()
  }
}
private struct GroupStyle: App {
  var body: some Scene {
    notes()
    DocumentGroupLaunchScene("Notes", backgroundStyle: sky) { NewDocumentButton("Start Writing") }
  }
}
/// What the screen makes of a button without a name, of one that deletes and of one that is off.
private struct GroupActions: App {
  var body: some Scene {
    notes()
    DocumentGroupLaunchScene("Notes") {
      NewDocumentButton()
      Button("Delete", role: .destructive) {}
      Button("Off") {}.disabled(true)
    }
  }
}
private struct GroupBackground: App {
  var body: some Scene {
    notes()
    DocumentGroupLaunchScene("Notes") { buttons() } background: { sky } backgroundAccessoryView: { behind($0) } overlayAccessoryView: { over($0) }
  }
}

private struct ViewUntitled: App {
  var body: some Scene {
    WindowGroup {
      DocumentLaunchView(for: [.plainText]) { NewDocumentButton("Start Writing", for: Note.self) } onDocumentOpen: { _ in Text("Open") }
    }
  }
}
private struct ViewStyle: App {
  var body: some Scene {
    WindowGroup {
      DocumentLaunchView("Notes", for: [.plainText], backgroundStyle: sky) { NewDocumentButton("Start Writing", for: Note.self) } onDocumentOpen: { _ in Text("Open") }
    }
  }
}
private struct ViewBackground: App {
  var body: some Scene {
    WindowGroup {
      DocumentLaunchView("Notes", for: [.plainText]) {
        NewDocumentButton("Start Writing", for: Note.self)
        Button("Choose a Template") {}
      } onDocumentOpen: { _ in Text("Open") } background: { sky } backgroundAccessoryView: { behind($0) } overlayAccessoryView: { over($0) }
    }
  }
}

/// Starts an application and writes, once its window stands, what it was told.
@MainActor private func run<Application: App>(_ application: Application.Type, _ one: (id: String, source: String)) {
  DispatchQueue.main.asyncAfter(deadline: .now() + 3) {
    let window = UIApplication.shared.connectedScenes.compactMap { ($0 as? UIWindowScene)?.windows.first }.first
    let frame = window?.bounds ?? .zero
    let facts: [String: Any] = [
      "source": one.source, "labels": [Any](), "geometry": told,
      "frame": ["x": frame.minX, "y": frame.minY, "width": frame.width, "height": frame.height],
    ]
    try? JSONSerialization.data(withJSONObject: facts).write(to: URL(fileURLWithPath: NSHomeDirectory() + "/Documents/\(one.id).json"))
  }
  application.main()
}

private let GROUP = "SwiftUI.DocumentGroupLaunchScene"
private let VIEW = "SwiftUI.DocumentLaunchView"
@MainActor let sceneCases: [SceneCase] = [
  SceneCase(id: "launch-group", source: GROUP) { run(GroupPlain.self, ("launch-group", GROUP)) },
  SceneCase(id: "launch-group-untitled", source: GROUP) { run(GroupUntitled.self, ("launch-group-untitled", GROUP)) },
  SceneCase(id: "launch-group-style", source: GROUP) { run(GroupStyle.self, ("launch-group-style", GROUP)) },
  SceneCase(id: "launch-group-background", source: GROUP) { run(GroupBackground.self, ("launch-group-background", GROUP)) },
  SceneCase(id: "launch-group-actions", source: GROUP) { run(GroupActions.self, ("launch-group-actions", GROUP)) },
  SceneCase(id: "launch-view-untitled", source: VIEW) { run(ViewUntitled.self, ("launch-view-untitled", VIEW)) },
  SceneCase(id: "launch-view-style", source: VIEW) { run(ViewStyle.self, ("launch-view-style", VIEW)) },
  SceneCase(id: "launch-view-background", source: VIEW) { run(ViewBackground.self, ("launch-view-background", VIEW)) },
]
