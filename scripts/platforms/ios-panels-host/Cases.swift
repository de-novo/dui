// The panels that iOS itself lays out, each as an application opens it. What an application puts
// in a panel is a plain block or a short text.
import AVFoundation
import PhotosUI
import SwiftUI
import UIKit
import UniformTypeIdentifiers

struct PanelCase {
  let id: String
  /// The class or the function that opens the panel.
  let source: String
  /// A panel over the whole screen instead of a sheet.
  var isFull = false
  let make: @MainActor () -> UIViewController
}

@MainActor private func block(_ width: CGFloat, _ height: CGFloat) -> UIView {
  let view = UIView(frame: CGRect(x: 0, y: 0, width: width, height: height))
  view.backgroundColor = UIColor(red: 0, green: 128 / 255, blue: 128 / 255, alpha: 1)
  return view
}
@MainActor private let blockImage = UIGraphicsImageRenderer(size: CGSize(width: 20, height: 20)).image { context in
  UIColor.black.setFill()
  context.fill(CGRect(x: 0, y: 0, width: 20, height: 20))
}
@MainActor private func set<T: UIViewController>(_ panel: T, _ change: (T) -> Void) -> UIViewController {
  change(panel)
  return panel
}

@MainActor private func format(_ groups: [[UITextFormattingViewController.Component]], isMarked: Bool = false) -> UIViewController {
  let configuration = UITextFormattingViewController.Configuration(groups: groups.map { UITextFormattingViewController.ComponentGroup(components: $0) })
  configuration.formattingStyles = [
    .init(styleKey: "title", title: "Title", attributes: [.font: UIFont.boldSystemFont(ofSize: 28)]),
    .init(styleKey: "body", title: "Body", attributes: [.font: UIFont.systemFont(ofSize: 17)]),
  ]
  let panel = UITextFormattingViewController(configuration: configuration)
  if isMarked { panel.formattingDescriptor = marked }
  return panel
}
/// Bold, underlined text in the middle, as a list with discs.
@MainActor private var marked: UITextFormattingViewController.FormattingDescriptor {
  var descriptor = UITextFormattingViewController.FormattingDescriptor()
  descriptor.fonts = [UIFont.boldSystemFont(ofSize: 17)]
  descriptor.textColors = [UIColor(red: 1, green: 0, blue: 0, alpha: 1)]
  descriptor.underlinePresent = true
  descriptor.textAlignments = [.center]
  descriptor.textLists = [.disc]
  descriptor.formattingStyleKey = "body"
  return descriptor
}

/// Something the application itself does with what is shared.
private final class Stamp: UIActivity {
  override class var activityCategory: UIActivity.Category { .action }
  override var activityType: UIActivity.ActivityType? { UIActivity.ActivityType("dui.reference.stamp") }
  override var activityTitle: String? { "Stamp" }
  override var activityImage: UIImage? { MainActor.assumeIsolated { blockImage } }
  override func canPerform(withActivityItems activityItems: [Any]) -> Bool { true }
}

/// A film of one plain color, one second long.
@MainActor private func film() -> String {
  let url = FileManager.default.temporaryDirectory.appendingPathComponent("film.mov")
  try? FileManager.default.removeItem(at: url)
  guard let writer = try? AVAssetWriter(outputURL: url, fileType: .mov) else { return url.path }
  let input = AVAssetWriterInput(mediaType: .video, outputSettings: [AVVideoCodecKey: AVVideoCodecType.h264, AVVideoWidthKey: 320, AVVideoHeightKey: 240])
  let frames = AVAssetWriterInputPixelBufferAdaptor(assetWriterInput: input, sourcePixelBufferAttributes: nil)
  writer.add(input)
  writer.startWriting()
  writer.startSession(atSourceTime: .zero)
  for frame in 0...40 {
    var buffer: CVPixelBuffer?
    CVPixelBufferCreate(nil, 320, 240, kCVPixelFormatType_32BGRA, nil, &buffer)
    guard let buffer else { continue }
    CVPixelBufferLockBaseAddress(buffer, [])
    memset(CVPixelBufferGetBaseAddress(buffer), 0x80, CVPixelBufferGetDataSize(buffer))
    CVPixelBufferUnlockBaseAddress(buffer, [])
    while !input.isReadyForMoreMediaData { usleep(1000) }
    frames.append(buffer, withPresentationTime: CMTime(value: CMTimeValue(frame), timescale: 10))
  }
  input.markAsFinished()
  let done = DispatchSemaphore(value: 0)
  writer.finishWriting { done.signal() }
  done.wait()
  return url.path
}

private struct Page: FileDocument {
  static var readableContentTypes: [UTType] { [.plainText] }
  init() {}
  init(configuration: ReadConfiguration) {}
  func fileWrapper(configuration: WriteConfiguration) throws -> FileWrapper { FileWrapper(regularFileWithContents: Data()) }
}
private let teal = Color(.sRGB, red: 0, green: 128 / 255, blue: 128 / 255)
private struct Launch: View {
  var hasMore = false
  var body: some View {
    if hasMore {
      DocumentLaunchView("Notes", for: [.plainText]) {
        NewDocumentButton("Start Writing", for: Page.self) { Page() }
        Button("Choose a Template") {}
      } onDocumentOpen: { _ in Text("Open")
      } background: { Color(.sRGB, red: 0.8, green: 0.9, blue: 1)
      } backgroundAccessoryView: { geometry in
        teal.frame(width: 40, height: 40).position(x: geometry.titleViewFrame.minX, y: geometry.titleViewFrame.minY)
      } overlayAccessoryView: { geometry in
        teal.frame(width: 40, height: 40).position(x: geometry.titleViewFrame.maxX, y: geometry.titleViewFrame.maxY)
      }
    } else {
      DocumentLaunchView("Notes", for: [.plainText]) {
        NewDocumentButton("Start Writing", for: Page.self) { Page() }
      } onDocumentOpen: { _ in Text("Open") }
    }
  }
}
private final class Paper: UIDocument {}
@MainActor private func launch(hasMore: Bool) -> UIViewController {
  let controller = UIDocumentViewController(document: nil)
  controller.launchOptions.title = "Notes"
  controller.launchOptions.browserViewController = UIDocumentBrowserViewController(forOpening: [.plainText])
  if hasMore {
    controller.launchOptions.foregroundAccessoryView = block(40, 40)
    controller.launchOptions.backgroundAccessoryView = block(80, 80)
  }
  return UINavigationController(rootViewController: controller)
}
@MainActor private func browser(hasMore: Bool) -> UIViewController {
  let browser = UIDocumentBrowserViewController(forOpening: [.plainText])
  if hasMore {
    browser.additionalLeadingNavigationBarButtonItems = [UIBarButtonItem(title: "First", style: .plain, target: nil, action: nil)]
    browser.additionalTrailingNavigationBarButtonItems = [UIBarButtonItem(image: blockImage, style: .plain, target: nil, action: nil)]
    browser.localizedCreateDocumentActionTitle = "New Note"
  }
  return browser
}

@MainActor let panelCases: [PanelCase] = [
  PanelCase(id: "text-format-panel", source: "UITextFormattingViewController") { UITextFormattingViewController() },
  PanelCase(id: "text-format-panel-marked", source: "UITextFormattingViewController") {
    set(UITextFormattingViewController()) { $0.formattingDescriptor = marked }
  },
  PanelCase(id: "text-format-panel-styles", source: "UITextFormattingViewController") {
    format([[.init(componentKey: .formattingStyles, preferredSize: .automatic)], [.init(componentKey: .fontAttributes, preferredSize: .small), .init(componentKey: .fontSize, preferredSize: .small)]], isMarked: true)
  },
  PanelCase(id: "text-format-panel-others", source: "UITextFormattingViewController") {
    format([[.init(componentKey: .textAlignmentAndJustification, preferredSize: .regular), .init(componentKey: .textIndentation, preferredSize: .small)], [.init(componentKey: .lineHeight, preferredSize: .regular), .init(componentKey: .fontPointSize, preferredSize: .small)], [.init(componentKey: .highlight, preferredSize: .regular), .init(componentKey: .highlightPicker, preferredSize: .small)]])
  },
  PanelCase(id: "color-picker", source: "UIColorPickerViewController") { UIColorPickerViewController() },
  PanelCase(id: "color-picker-chosen", source: "UIColorPickerViewController") {
    set(UIColorPickerViewController()) { $0.selectedColor = UIColor(red: 1, green: 64 / 255, blue: 19 / 255, alpha: 0.5) }
  },
  PanelCase(id: "color-picker-opaque", source: "UIColorPickerViewController") {
    set(UIColorPickerViewController()) { $0.supportsAlpha = false; $0.selectedColor = UIColor(red: 0, green: 0.5, blue: 0.5, alpha: 1) }
  },
  PanelCase(id: "font-picker", source: "UIFontPickerViewController") { UIFontPickerViewController() },
  PanelCase(id: "share-sheet", source: "UIActivityViewController") { UIActivityViewController(activityItems: ["Hello"], applicationActivities: nil) },
  PanelCase(id: "share-sheet-link", source: "UIActivityViewController") {
    UIActivityViewController(activityItems: [URL(string: "https://example.com/")!], applicationActivities: nil)
  },
  PanelCase(id: "share-sheet-activity", source: "UIActivityViewController") { UIActivityViewController(activityItems: ["Hello"], applicationActivities: [Stamp()]) },
  PanelCase(id: "share-sheet-configuration", source: "UIActivityViewController") {
    UIActivityViewController(activityItemsConfiguration: UIActivityItemsConfiguration(objects: ["Hello" as NSString]))
  },
  PanelCase(id: "dictionary-panel", source: "UIReferenceLibraryViewController") { UIReferenceLibraryViewController(term: "apple") },
  PanelCase(id: "file-picker", source: "UIDocumentPickerViewController") { UIDocumentPickerViewController(forOpeningContentTypes: [.plainText]) },
  PanelCase(id: "file-browser", source: "UIDocumentBrowserViewController", isFull: true) { browser(hasMore: false) },
  PanelCase(id: "file-browser-items", source: "UIDocumentBrowserViewController", isFull: true) { browser(hasMore: true) },
  PanelCase(id: "document-launch-screen", source: "SwiftUI.DocumentLaunchView", isFull: true) { UIHostingController(rootView: Launch()) },
  PanelCase(id: "document-launch-screen-accessories", source: "SwiftUI.DocumentLaunchView", isFull: true) { UIHostingController(rootView: Launch(hasMore: true)) },
  PanelCase(id: "document-launch-screen-uikit", source: "UIDocumentViewController", isFull: true) { launch(hasMore: false) },
  PanelCase(id: "document-launch-screen-uikit-accessories", source: "UIDocumentViewController", isFull: true) { launch(hasMore: true) },
  PanelCase(id: "photo-picker", source: "UIImagePickerController") { UIImagePickerController() },
  PanelCase(id: "video-editor", source: "UIVideoEditorController", isFull: true) {
    let path = film()
    guard UIVideoEditorController.canEditVideo(atPath: path) else {
      NSException(name: .invalidArgumentException, reason: "this device edits no video: \(path)").raise()
      return UIViewController()
    }
    return set(UIVideoEditorController()) { $0.videoPath = path }
  },
]
