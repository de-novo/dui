// The sheets and the alerts that iOS puts over the page of an application. What the application
// puts on a sheet is a plain block at its corner, so that the sheet itself shows.
import SwiftUI
import UIKit

private typealias Detent = UISheetPresentationController.Detent
private let blue = UIColor(red: 0.2, green: 0.4, blue: 1, alpha: 1)

/// A sheet of the application. Without a color of its own the page shows what iOS puts under it.
@MainActor private func sheet(_ detents: [Detent] = [.large()], fill: UIColor? = nil, _ change: (UISheetPresentationController) -> Void = { _ in }) -> UIViewController {
  let page = UIViewController()
  page.view.backgroundColor = fill
  let block = UIView(frame: CGRect(x: 40, y: 60, width: 20, height: 20))
  block.backgroundColor = .black
  page.view.addSubview(block)
  if let sheet = page.sheetPresentationController {
    sheet.detents = detents
    change(sheet)
  }
  return page
}

@MainActor private func colored(_ color: UIColor) -> UIViewController {
  let page = UIViewController()
  page.view.backgroundColor = color
  return page
}

/// A page of SwiftUI that has opened a sheet.
private struct Opener<Page: View>: View {
  @ViewBuilder let page: Page
  @State private var isOpen = false
  var body: some View {
    Color.white.ignoresSafeArea().onAppear {
      var plain = Transaction()
      plain.disablesAnimations = true
      withTransaction(plain) { isOpen = true }
    }.sheet(isPresented: $isOpen) { page }
  }
}
@MainActor private func opened(@ViewBuilder _ page: () -> some View) -> UIViewController { UIHostingController(rootView: Opener(page: page)) }
private var square: some View { Color.black.frame(width: 120, height: 80) }

@MainActor private func alert(
  _ style: UIAlertController.Style, _ actions: [(String, UIAlertAction.Style)], message: String? = "Message", preferred: Int? = nil, enabled: Bool = true, field: Bool = false
) -> UIViewController {
  let alert = UIAlertController(title: "Title", message: message, preferredStyle: style)
  for (title, style) in actions { alert.addAction(UIAlertAction(title: title, style: style)) }
  alert.actions.forEach { $0.isEnabled = enabled }
  if let preferred { alert.preferredAction = alert.actions[preferred] }
  if field { alert.addTextField { $0.placeholder = "Name" } }
  return alert
}

/// A page of SwiftUI with a button in its middle that has opened a question.
private struct Asking: View {
  var cancels = false
  @State private var isOpen = false
  var body: some View {
    Color.white.ignoresSafeArea().overlay {
      Color(uiColor: blue).frame(width: 60, height: 30).confirmationDialog("Title", isPresented: $isOpen, titleVisibility: .visible) {
        Button("One") {}
        Button("Delete", role: .destructive) {}
        if cancels { Button("Cancel", role: .cancel) {} }
      } message: { Text("Message") }
    }.onAppear {
      var plain = Transaction()
      plain.disablesAnimations = true
      withTransaction(plain) { isOpen = true }
    }
  }
}

@MainActor let sheetCases: [PanelCase] = [
  PanelCase(id: "sheet-large", source: "UISheetPresentationController.Detent.large()") { sheet() },
  PanelCase(id: "sheet-medium", source: "UISheetPresentationController.Detent.medium()") { sheet([.medium()]) },
  PanelCase(id: "sheet-both", source: "UISheetPresentationController.detents") { sheet([.medium(), .large()]) },
  PanelCase(id: "sheet-height", source: "UISheetPresentationController.Detent.custom(identifier:resolver:)") { sheet([.custom { _ in 300 }]) },
  PanelCase(id: "sheet-height-low", source: "UISheetPresentationController.Detent.custom(identifier:resolver:)") { sheet([.custom { _ in 120 }]) },
  PanelCase(id: "sheet-height-half", source: "UISheetPresentationController.Detent.custom(identifier:resolver:)") { sheet([.custom { _ in 500 }]) },
  PanelCase(id: "sheet-height-tall", source: "UISheetPresentationController.Detent.custom(identifier:resolver:)") { sheet([.custom { _ in 620 }]) },
  PanelCase(id: "sheet-fraction", source: "UISheetPresentationController.Detent.custom(identifier:resolver:)") { sheet([.custom { 0.25 * $0.maximumDetentValue }]) },
  PanelCase(id: "sheet-grabber", source: "UISheetPresentationController.prefersGrabberVisible") { sheet([.medium()]) { $0.prefersGrabberVisible = true } },
  PanelCase(id: "sheet-large-grabber", source: "UISheetPresentationController.prefersGrabberVisible") { sheet { $0.prefersGrabberVisible = true } },
  PanelCase(id: "sheet-filled", source: "UIViewController.view") { sheet([.medium()], fill: blue) { $0.prefersGrabberVisible = true } },
  PanelCase(id: "sheet-corner", source: "UISheetPresentationController.preferredCornerRadius") { sheet([.medium()], fill: blue) { $0.preferredCornerRadius = 10 } },
  PanelCase(id: "sheet-undimmed", source: "UISheetPresentationController.largestUndimmedDetentIdentifier") { sheet([.medium()]) { $0.largestUndimmedDetentIdentifier = .medium } },
  PanelCase(id: "sheet-page", source: "UISheetPresentationController.prefersPageSizing") { sheet { $0.prefersPageSizing = false } },
  PanelCase(id: "sheet-usual", source: "UIViewController.present(_:animated:completion:)") { UIViewController() },
  PanelCase(id: "sheet-usual-white", source: "UIViewController.present(_:animated:completion:)") { colored(.systemBackground) },
  PanelCase(id: "sheet-usual-full", source: "UIViewController.present(_:animated:completion:)", isFull: true) { UIHostingController(rootView: Opener { Color.clear }) },
  PanelCase(id: "sheet-hosted", source: "UIHostingController") { UIHostingController(rootView: square) },
  PanelCase(id: "sheet-swiftui", source: "SwiftUI.View.sheet(isPresented:onDismiss:content:)", isFull: true) { opened { square } },
  PanelCase(id: "sheet-swiftui-medium", source: "SwiftUI.PresentationDetent.medium", isFull: true) { opened { square.presentationDetents([.medium]) } },
  PanelCase(id: "sheet-swiftui-both", source: "SwiftUI.View.presentationDetents(_:)", isFull: true) { opened { square.presentationDetents([.medium, .large]) } },
  PanelCase(id: "sheet-swiftui-fraction", source: "SwiftUI.PresentationDetent.fraction(_:)", isFull: true) { opened { square.presentationDetents([.fraction(0.25)]) } },
  PanelCase(id: "sheet-swiftui-height", source: "SwiftUI.PresentationDetent.height(_:)", isFull: true) { opened { square.presentationDetents([.height(300)]) } },
  PanelCase(id: "sheet-swiftui-fitted", source: "SwiftUI.PresentationSizing.fitted", isFull: true) { opened { square.presentationSizing(.fitted) } },
  PanelCase(id: "sheet-swiftui-form", source: "SwiftUI.PresentationSizing.form", isFull: true) { opened { square.presentationSizing(.form) } },
  PanelCase(id: "sheet-swiftui-page", source: "SwiftUI.PresentationSizing.page", isFull: true) { opened { square.presentationSizing(.page) } },
  PanelCase(id: "sheet-swiftui-sticky", source: "SwiftUI.PresentationSizing.sticky(horizontal:vertical:)", isFull: true) { opened { square.presentationSizing(.page.sticky(horizontal: true, vertical: true)) } },
  PanelCase(id: "sheet-swiftui-background", source: "SwiftUI.View.presentationBackground(alignment:content:)", isFull: true) {
    opened { square.presentationDetents([.medium]).presentationBackground(alignment: .bottomTrailing) { Color(uiColor: blue).frame(width: 200, height: 100) } }
  },
  PanelCase(id: "alert", source: "UIAlertController") { alert(.alert, [("Cancel", .cancel), ("OK", .default)]) },
  PanelCase(id: "alert-destructive", source: "UIAlertAction.Style.destructive") { alert(.alert, [("Cancel", .cancel), ("Delete", .destructive)]) },
  PanelCase(id: "alert-preferred", source: "UIAlertController.preferredAction") { alert(.alert, [("Cancel", .cancel), ("OK", .default)], preferred: 1) },
  PanelCase(id: "alert-many", source: "UIAlertController") { alert(.alert, [("One", .default), ("Two", .default), ("Delete", .destructive)]) },
  PanelCase(id: "alert-order", source: "UIAlertController.addAction(_:)") { alert(.alert, [("OK", .default), ("Cancel", .cancel)]) },
  PanelCase(id: "alert-many-order", source: "UIAlertController.addAction(_:)") { alert(.alert, [("Cancel", .cancel), ("One", .default), ("Two", .default)]) },
  PanelCase(id: "action-sheet-order", source: "UIAlertController.addAction(_:)") { alert(.actionSheet, [("Cancel", .cancel), ("One", .default), ("Two", .default)]) },
  PanelCase(id: "action-sheet", source: "UIAlertController.Style.actionSheet") { alert(.actionSheet, [("One", .default), ("Delete", .destructive), ("Cancel", .cancel)]) },
  PanelCase(id: "alert-disabled", source: "UIAlertAction.isEnabled") { alert(.alert, [("Cancel", .cancel), ("Delete", .destructive)], enabled: false) },
  PanelCase(id: "alert-preferred-disabled", source: "UIAlertAction.isEnabled") { alert(.alert, [("Cancel", .cancel), ("OK", .default)], preferred: 1, enabled: false) },
  PanelCase(id: "alert-title", source: "UIAlertController.message") { alert(.alert, [("OK", .default)], message: nil) },
  PanelCase(id: "alert-long", source: "UIAlertController") { alert(.alert, [("Cancel", .cancel), ("Delete All of Them", .default)]) },
  PanelCase(id: "alert-field", source: "UIAlertController.addTextField(configurationHandler:)") { alert(.alert, [("Cancel", .cancel), ("OK", .default)], field: true) },
  PanelCase(id: "confirmation-dialog", source: "SwiftUI.View.confirmationDialog(_:isPresented:titleVisibility:actions:message:)", isFull: true) { UIHostingController(rootView: Asking()) },
  PanelCase(id: "confirmation-dialog-cancel", source: "SwiftUICore.ButtonRole.cancel", isFull: true) { UIHostingController(rootView: Asking(cancels: true)) },
]
