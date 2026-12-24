// The dialogs of SwiftUI. SwiftUI presents one as a sheet of the window its view is in; the
// window here takes that sheet and never orders it in, so nothing reaches the screen.
import AppKit
import SwiftUI

private final class SheetTaker: NSWindow {
  var taken: NSWindow?
  override var isKeyWindow: Bool { true }
  // SwiftUI waits with a sheet until its window is visible. This one never is.
  override var isVisible: Bool { true }
  override func beginSheet(
    _ sheet: NSWindow, completionHandler: ((NSApplication.ModalResponse) -> Void)? = nil
  ) { taken = sheet }
}

/// The panel of the dialog that `view` presents, laid out for the scene.
func presented(_ view: some View, _ scene: Scene) -> Staged {
  let window = SheetTaker(
    contentRect: NSRect(x: 0, y: 0, width: 400, height: 300), styleMask: [.titled],
    backing: .buffered, defer: true)
  window.isReleasedWhenClosed = false
  window.appearance = scene.appearance
  window.contentViewController = NSHostingController(rootView: view)
  window.contentView?.layoutSubtreeIfNeeded()
  // SwiftUI presents on a later turn of the run loop.
  let end = Date().addingTimeInterval(5)
  while window.taken == nil && Date() < end {
    RunLoop.main.run(mode: .default, before: Date().addingTimeInterval(0.01))
  }
  guard let panel = window.taken else { fatalError("SwiftUI presents no sheet") }
  panel.appearance = scene.appearance
  keptWindows.append(window)
  let staged = stagedPanel(panel, scene)
  settle(panel)
  return staged
}
/// The window that presents a sheet has to outlive its pictures.
private var keptWindows: [NSWindow] = []

private let message = Text("It cannot be undone.")
private let isShown = Binding.constant(true)

struct DialogCase {
  var name: String
  var given: Facts
  var view: AnyView
}

private func dialog(_ name: String, _ given: Facts, _ view: some View) -> DialogCase {
  DialogCase(name: name, given: given, view: AnyView(view))
}

let dialogCases: [DialogCase] = [
  dialog(
    "swiftui", ["title": ["Erase the disk?"], "text": ["It cannot be undone."],
      "actions": [action("Keep", isDefault: true), action("Erase")]],
    Text("Page").alert("Erase the disk?", isPresented: isShown) {
      Button("Keep") {}
      Button("Erase") {}
    } message: { message }),
  // The first button destroys, so none is the default, and SwiftUI adds the way out.
  dialog(
    "swiftui-destructive", ["title": ["Erase the disk?"], "actions": [action("Erase", isDestructive: true), action("Cancel")]],
    Text("Page").alert("Erase the disk?", isPresented: isShown) {
      Button("Erase", role: .destructive) {}
    }),
  dialog(
    "swiftui-confirmation", ["title": ["Erase the disk?"], "text": ["It cannot be undone."],
      "actions": [action("Keep", isDefault: true), action("Later"), action("Cancel")]],
    Text("Page").confirmationDialog("Erase the disk?", isPresented: isShown, titleVisibility: .hidden) {
      Button("Keep") {}
      Button("Later") {}
    } message: { message }),
]

/// A sheet with an app's own content, which its window takes the size of. SwiftUI draws that
/// content only once the window is on the screen, so the picture shows what stands behind it.
let sheetSpecs: [Spec] = [
  Spec(
    kind: "bottom-sheet", variant: nil, source: "SwiftUI.View.sheet(isPresented:onDismiss:content:)", probes: { _ in ["fill": .color(100, 80)] },
    given: ["content": [["block": ["width": 200, "height": 100, "color": hex([0, 0, 0, 0])]] as Facts]],
    stage: { scene in
      let sheet = presented(Text("Page").sheet(isPresented: isShown) { Color.clear.frame(width: 200, height: 100) }, scene)
      return Staged(window: sheet.window, frame: sheet.window.contentView!, layers: sheet.layers)
    }, make: { NSView() })
]
