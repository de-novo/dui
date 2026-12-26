// Compare the public AppKit default and explicit variable configurations.
// Compare coverage directly so that the host's template ink is irrelevant.
import AppKit

typealias Mode = NSImage.SymbolVariableValueMode

func alpha(_ name: String, _ mode: Mode?, _ scale: Int) -> [UInt8] {
  let image = NSImage(systemSymbolName: name, variableValue: 0.4, accessibilityDescription: nil)!
  var setup = NSImage.SymbolConfiguration(pointSize: 100, weight: .regular, scale: .medium)
  if let mode { setup = setup.applying(.init(variableValueMode: mode)) }
  let symbol = image.withSymbolConfiguration(setup)!
  let side = 240 * scale
  let bitmap = NSBitmapImageRep(
    bitmapDataPlanes: nil, pixelsWide: side, pixelsHigh: side, bitsPerSample: 8, samplesPerPixel: 4,
    hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: side * 4,
    bitsPerPixel: 32)!
  bitmap.size = CGSize(width: 240, height: 240)
  let ctx = NSGraphicsContext(bitmapImageRep: bitmap)!
  NSGraphicsContext.saveGraphicsState()
  defer { NSGraphicsContext.restoreGraphicsState() }
  NSGraphicsContext.current = ctx
  ctx.cgContext.clear(CGRect(origin: .zero, size: bitmap.size))
  symbol.draw(
    in: NSRect(
      x: (240 - symbol.size.width) / 2, y: (240 - symbol.size.height) / 2, width: symbol.size.width,
      height: symbol.size.height))
  ctx.flushGraphics()
  let bytes = bitmap.bitmapData!
  let result = (0..<side * side).map { bytes[$0 * 4 + 3] }
  precondition(result.contains(where: { $0 != 0 }))
  return result
}

print("symbol\tscale\tauto-vs-omitted\tauto-vs-color\tauto-vs-draw\tcolor-vs-draw")
NSAppearance(named: .aqua)!.performAsCurrentDrawingAppearance {
  for scale in [1, 2] {
    for name in ["thermometer.high", "thermometer.medium", "wifi", "speaker.wave.3.fill", "pencil"]
    {
      autoreleasepool {
        let plain = alpha(name, nil, scale)
        let automatic = alpha(name, .automatic, scale)
        let color = alpha(name, .color, scale)
        let draw = alpha(name, .draw, scale)
        func diff(_ a: [UInt8], _ b: [UInt8]) -> Int { zip(a, b).filter { $0 != $1 }.count }
        print(
          name, scale, diff(automatic, plain), diff(automatic, color), diff(automatic, draw),
          diff(color, draw), separator: "\t")
      }
    }
  }
}
