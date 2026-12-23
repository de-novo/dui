// The width of one text in the system font at each size, as a JSON object. uikit-controls.mjs
// builds this file for the Mac and for Mac Catalyst: below 20 points UIKit sets the same font
// wider, by the same amount for every letter and weight.
#if canImport(UIKit)
  import UIKit
  typealias SystemFont = UIFont
#else
  import AppKit
  typealias SystemFont = NSFont
#endif

let text = "January 2026"
var widths: [String: Double] = [:]
for size in 9...34 {
  let font = SystemFont.systemFont(ofSize: CGFloat(size))
  let width = (text as NSString).size(withAttributes: [.font: font]).width
  widths[String(size)] = Double(width) / Double(text.count)
}
let data = try JSONSerialization.data(withJSONObject: widths, options: [.sortedKeys])
print(String(decoding: data, as: UTF8.self))
