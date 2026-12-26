// Measure transfer and accumulation separately, in an offscreen sRGB context.
import AppKit

let out = URL(fileURLWithPath: CommandLine.arguments[1])
let url = URL(fileURLWithPath: "adapters/render-gpui/fonts/DroidSansFallback.ttf")
precondition(CTFontManagerRegisterFontsForURL(url as CFURL, .process, nil))
let base = NSFont(name: "DroidSansFallback", size: 23)!
let text = "海辺の灯台"
let white = NSColor(srgbRed: 1, green: 1, blue: 1, alpha: 1)
let paper = NSColor(srgbRed: 221.0 / 255, green: 187.0 / 255, blue: 145.0 / 255, alpha: 1)
let black = NSColor(srgbRed: 0, green: 0, blue: 0, alpha: 1)
let blue = NSColor(srgbRed: 0, green: 96.0 / 255, blue: 224.0 / 255, alpha: 1)
let red = NSColor(srgbRed: 215.0 / 255, green: 45.0 / 255, blue: 46.0 / 255, alpha: 1)
let green = NSColor(srgbRed: 0, green: 160.0 / 255, blue: 100.0 / 255, alpha: 1)
let colors: [(String, [NSColor])] = [
  ("implicit", []), ("black", [black]), ("blue", [blue]),
  ("half", [blue.withAlphaComponent(128.0 / 255)]),
  ("mixed", [blue, red, green, black, red.withAlphaComponent(128.0 / 255)]),
]
let sizes = [(390, 844), (1440, 920)]
let characters = Array(text.utf16)
var glyphs = [CGGlyph](repeating: 0, count: characters.count)
precondition(CTFontGetGlyphsForCharacters(base, characters, &glyphs, characters.count))

struct Trial {
  let width: Int
  let height: Int
  let scale: Int
  let background: NSColor
  let smooth: Bool
  let ink: [NSColor]
  let face: NSFont
  let attributed: NSAttributedString
  let origins: [CGPoint]
  init(
    _ size: (Int, Int), _ factor: Int, _ paper: NSColor, _ smoothing: Bool, _ colors: [NSColor],
    _ spacing: Int
  ) {
    width = size.0
    height = size.1
    scale = factor
    background = paper
    smooth = smoothing
    ink = colors
    let font = NSFont(
      descriptor: base.fontDescriptor.addingAttributes([.fixedAdvance: CGFloat(spacing)]),
      size: base.pointSize)!
    face = font
    let string = NSTextStorage(string: text, attributes: [.font: font])
    for i in characters.indices where !colors.isEmpty {
      string.addAttribute(
        .foregroundColor, value: colors[i % colors.count], range: NSRange(location: i, length: 1))
    }
    let manager = NSLayoutManager()
    let container = NSTextContainer(size: CGSize(width: 320, height: 180))
    container.lineFragmentPadding = 0
    string.addLayoutManager(manager)
    manager.addTextContainer(container)
    manager.ensureLayout(for: container)
    precondition(manager.numberOfGlyphs == characters.count)
    origins = characters.indices.map { i in
      let p = manager.location(forGlyphAt: i)
      precondition(manager.glyph(at: i) == glyphs[i])
      return CGPoint(x: p.x, y: CGFloat(size.1) - p.y)
    }
    attributed = NSAttributedString(attributedString: string)
  }
  enum Mode { case attributed, run, separate, layer, denied, disabled }
  func draw(_ mode: Mode) -> Data {
    let stride = width * scale * 4
    let ctx = CGContext(
      data: nil, width: width * scale, height: height * scale, bitsPerComponent: 8,
      bytesPerRow: stride,
      space: CGColorSpace(name: CGColorSpace.sRGB)!,
      bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    ctx.scaleBy(x: CGFloat(scale), y: CGFloat(scale))
    ctx.setFillColor(background.cgColor)
    ctx.fill(CGRect(x: 0, y: 0, width: width, height: height))
    ctx.setAllowsFontSmoothing(mode == .denied ? false : mode == .disabled || smooth)
    ctx.setShouldSmoothFonts(mode == .disabled ? false : mode == .denied || smooth)
    if mode == .layer {
      ctx.beginTransparencyLayer(auxiliaryInfo: nil)
    }
    if mode != .run && mode != .separate {
      NSGraphicsContext.saveGraphicsState()
      ctx.translateBy(x: 0, y: CGFloat(height))
      ctx.scaleBy(x: 1, y: -1)
      NSGraphicsContext.current = NSGraphicsContext(cgContext: ctx, flipped: true)
      attributed.draw(
        with: CGRect(x: 0, y: 0, width: 320, height: 180),
        options: [.usesLineFragmentOrigin, .usesFontLeading])
      NSGraphicsContext.restoreGraphicsState()
    } else {
      for start in characters.indices {
        if mode == .run && ink.count <= 1 && start > 0 { break }
        let count = mode == .run && ink.count <= 1 ? glyphs.count : 1
        ctx.setFillColor((ink.isEmpty ? black : ink[start % ink.count]).cgColor)
        CTFontDrawGlyphs(
          face, Array(glyphs[start..<(start + count)]), Array(origins[start..<(start + count)]),
          count, ctx)
      }
    }
    if mode == .layer { ctx.endTransparencyLayer() }
    return Data(bytes: ctx.data!, count: stride * height * scale)
  }
}
func difference(_ lhs: Data, _ rhs: Data) -> Int {
  precondition(lhs.count == rhs.count)
  if lhs == rhs { return 0 }
  return lhs.withUnsafeBytes { (l: UnsafeRawBufferPointer) in
    rhs.withUnsafeBytes { (r: UnsafeRawBufferPointer) in
      let a = l.bindMemory(to: UInt32.self)
      let b = r.bindMemory(to: UInt32.self)
      var n = 0
      for i in a.indices where a[i] != b[i] { n += 1 }
      return n
    }
  }
}
// Red is zero for both black and blue, so over the same opaque ground
// equal coverage must give equal red. No inversion or tolerance is needed.
func redDifferences(_ a: Data, _ b: Data) -> Int {
  precondition(a.count == b.count)
  return a.withUnsafeBytes { (l: UnsafeRawBufferPointer) in
    b.withUnsafeBytes { (r: UnsafeRawBufferPointer) in
      var n = 0
      for i in stride(from: 0, to: l.count, by: 4) where l[i] != r[i] { n += 1 }
      return n
    }
  }
}
for size in sizes {
  for factor in [1, 2] {
    for (name, paper) in [("white", white), ("paper", paper)] {
      for (key, inks) in colors {
        for step in [30, 15] {
          var reference: Data?
          for smoothed in [true, false] {
            let trial = Trial(size, factor, paper, smoothed, inks, step)
            let a = trial.draw(.attributed)
            let file = "\(size.0)-\(factor)-\(name)-\(key)-\(step)-\(smoothed).deflate"
            try (a as NSData).compressed(using: .zlib).write(
              to: out.appendingPathComponent(file), options: .atomic)
            let run = trial.draw(.run)
            let separate = trial.draw(.separate)
            let transfer =
              key == "blue"
              ? String(
                redDifferences(
                  a, Trial(size, factor, paper, smoothed, [black], step).draw(.attributed))) : "-"
            let layerDifference = difference(a, trial.draw(.layer))
            if !smoothed {
              precondition(trial.draw(.denied) == a && trial.draw(.disabled) == a)
            }
            print(
              "\(size.0)-\(factor)", name, key, step, smoothed, difference(a, run),
              difference(a, separate), difference(run, separate), difference(a, reference ?? a),
              transfer, layerDifference, separator: "\t")
            reference = a
          }
        }
      }
    }
  }
}
