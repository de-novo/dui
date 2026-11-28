import SwiftUI
import UIKit

struct StackExample: View {
  let mode:String
  var body: some View {
    VStack(alignment: .leading, spacing: 8) {
      Text("Settings").font(.system(size: 20))
      HStack(spacing: 12) {
        Text("Alerts")
        Text("Enabled")
      }
      Text("Notifications appear on this device when a reminder is due.")
                .font(mode == "custom" ? .custom(UIFont.systemFont(ofSize:16).fontName, fixedSize:16) : .system(size:16))
                .tracking(mode == "tight" ? -0.6 : 0)
        .frame(width: 180, alignment: .leading)
    }
    .font(.system(size: 16))
    .frame(width: 204, alignment: .leading)
  }
}

@main struct Capture {
  @MainActor static func main() throws {
    for mode in ["system","custom","tight"] {
    for width in [390, 1440] {
      let view = StackExample(mode:mode).frame(width: CGFloat(width), height: width == 390 ? 844 : 920)
        .foregroundStyle(.black).background(.white).environment(\.colorScheme, .light)
      let renderer = ImageRenderer(content: view)
      renderer.scale = 1
      guard let data = renderer.uiImage?.pngData() else { throw CocoaError(.fileWriteUnknown) }
      try data.write(to: URL(fileURLWithPath: CommandLine.arguments[1] + "/ios-\(mode)-\(width).png"))
    }
  }
}
}
