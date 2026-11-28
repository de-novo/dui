import CoreText
import SwiftUI
import UIKit

// Each record occupies its own 48-point strip. Leave space above and below the ink.
@main struct Probe {
    @MainActor static func main() throws {
        let out = URL(fileURLWithPath: CommandLine.arguments[1])
        let modes = ["system", "ui-default", "point-size", "21", "28"]
        let sizes = [13, 16, 20, 28]
        let samples = ["Settings Alerts Enabled", "Notifications arrive today."]
        var records: [[String: Any]] = []
        for mode in modes {
            var lines: [AnyView] = []
            for size in sizes {
                let base = UIFont.systemFont(ofSize: CGFloat(size)) as CTFont
                let descriptor = CTFontCopyFontDescriptor(base)
                let opticalTag = NSNumber(value: 0x6f70737a)
                let value = mode == "point-size" ? size : Int(mode)
                let chosen: CTFont
                if let value {
                    let variations = [opticalTag: NSNumber(value: value)]
                    let attributes = [kCTFontVariationAttribute: variations] as CFDictionary
                    chosen = CTFontCreateWithFontDescriptor(
                        CTFontDescriptorCreateCopyWithAttributes(descriptor, attributes), CGFloat(size), nil)
                } else {
                    chosen = base
                }
                let axes = CTFontCopyVariation(chosen) as? [NSNumber: NSNumber]
                var row: [String: Any] = ["mode": mode, "size": size, "name": CTFontCopyPostScriptName(chosen) as String]
                row["reportedOpsz"] = axes?[opticalTag] ?? NSNull() as Any
                records.append(row)
                let font = mode == "system" ? Font.system(size: CGFloat(size)) : Font(chosen)
                for sample in samples {
                    lines.append(AnyView(Text(verbatim: sample).font(font).fixedSize()
                        .frame(width: 370, height: 48, alignment: .leading)))
                }
            }
            for (width, height) in [(390, 844), (1440, 920)] {
                let image = VStack(alignment: .leading, spacing: 0) {
                    ForEach(lines.indices, id: \.self) { lines[$0] }
                }.frame(width: CGFloat(width), height: CGFloat(height))
                    .foregroundStyle(.black).background(.white).environment(\.colorScheme, .light)
                let renderer = ImageRenderer(content: image)
                renderer.scale = 1
                guard let bytes = renderer.uiImage?.pngData() else { throw CocoaError(.fileWriteUnknown) }
                try bytes.write(to: out.appendingPathComponent("\(mode)-\(width).png"))
            }
        }
        try JSONSerialization.data(withJSONObject: records, options: [.prettyPrinted, .sortedKeys])
            .write(to: out.appendingPathComponent("descriptor.json"))
    }
}
