// The screen of files in the style that an application gives it, and with an action of its own.
import UIKit
import UniformTypeIdentifiers

@MainActor private func browser(_ change: (UIDocumentBrowserViewController) -> Void) -> UIViewController {
  let browser = UIDocumentBrowserViewController(forOpening: [.plainText])
  change(browser)
  return browser
}

@MainActor private func action() -> UIDocumentBrowserAction {
  let action = UIDocumentBrowserAction(identifier: "dui.reference.mark", localizedTitle: "Mark", availability: [.menu, .navigationBar]) { _ in }
  action.image = UIImage(systemName: "star.fill")
  action.supportsMultipleItems = true
  return action
}

@MainActor let fileCases: [PanelCase] = [
  PanelCase(id: "file-menu", source: "UIDocumentMenuViewController") { UIDocumentMenuViewController(documentTypes: ["public.plain-text"], in: .import) },
  PanelCase(id: "file-browser-dark", source: "UIDocumentBrowserViewController.browserUserInterfaceStyle", isFull: true) { browser { $0.browserUserInterfaceStyle = .dark } },
  PanelCase(id: "file-browser-light", source: "UIDocumentBrowserViewController.browserUserInterfaceStyle", isFull: true) { browser { $0.browserUserInterfaceStyle = .light } },
  PanelCase(id: "file-browser-create", source: "UIDocumentBrowserViewController.localizedCreateDocumentActionTitle", isFull: true) { browser { $0.localizedCreateDocumentActionTitle = "New Note" } },
  PanelCase(id: "file-browser-action", source: "UIDocumentBrowserAction.image", isFull: true) { browser { $0.customActions = [action()] } },
]
