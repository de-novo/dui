// Run with the RuntimeRoot of an installed iOS SDK runtime. No device or app is started.
// Read the runtime's actual font file, since a font looked up by name would come from macOS.
// The 15, 17 and 18 point readings can also be checked against UIKit's UIFont measurements
// in uikit-phone.v1.json. The other sizes cover system fonts and the large title styles.
import CoreText
import Foundation

let root = URL(fileURLWithPath: CommandLine.arguments[1])
let system = root.appendingPathComponent("System/Library")
let plist = system.appendingPathComponent("CoreServices/SystemVersion.plist")
let file = system.appendingPathComponent("Fonts/Core/SFUI.ttf")
guard let info = try PropertyListSerialization.propertyList(from: Data(contentsOf: plist), format: nil) as? [String: Any],
      info["ProductName"] as? String == "iPhone OS",
      let version = info["ProductVersion"] as? String, let build = info["ProductBuildVersion"] as? String,
      let provider = CGDataProvider(url: file as CFURL), let face = CGFont(provider) else {
  fatalError("Expected the iOS runtime's version and system font")
}

let sizes = [15.0, 17.0, 18.0, 20.0, 28.0, 34.0]
let metrics = sizes.map { size -> [String: Double] in
  let font = CTFontCreateWithGraphicsFont(face, size, nil, nil)
  let traits = CTFontCopyTraits(font) as NSDictionary
  precondition(CTFontCopyPostScriptName(font) as String == ".SFUI-Regular")
  precondition(traits[kCTFontWeightTrait] as? Double == 0 && CTFontGetLeading(font) == 0)
  return ["pointSize": size, "ascender": CTFontGetAscent(font), "descender": -CTFontGetDescent(font)]
}
let record: [String: Any] = [
  "schemaVersion": 1, "source": "scripts/platforms/apple-system-font.swift, CoreText on Fonts/Core/SFUI.ttf",
  "platform": "iOS", "idiom": "phone", "os": "Version \(version) (Build \(build))", "catalyst": false,
  "design": "default", "weight": "regular", "postScriptName": ".SFUI-Regular", "metrics": metrics,
]
let json = try JSONSerialization.data(withJSONObject: record, options: [.prettyPrinted, .sortedKeys, .withoutEscapingSlashes])
print(String(decoding: json, as: UTF8.self))
