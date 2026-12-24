// Draws one view as a SwiftUI app does, without and with shaders of shader-proof.metal, so
// that shader-proof.mjs can compare the app's pictures with those of shader-run.mjs.
//
//   shader-proof LIBRARY.metallib FOLDER
//   shader-proof compare A.png B.png      the largest difference and how many pixels differ
#if os(macOS)
import AppKit
#else
import UIKit
#endif
import SwiftUI

/// Three things painted over each other, or only one of them.
struct Card: View {
  var only: Int?

  func shows(_ item: Int) -> Bool { only == nil || only == item }

  var body: some View {
    ZStack(alignment: .topLeading) {
      if shows(0) {
      RoundedRectangle(cornerRadius: 12).fill(Color(.sRGB, red: 0.12, green: 0.45, blue: 0.85, opacity: 1))
      }
      if shows(1) {
      Circle().fill(Color(.sRGB, red: 0.95, green: 0.7, blue: 0.1, opacity: 1))
        .frame(width: 24, height: 24).offset(x: 10, y: 8)
      }
      if shows(2) {
      Rectangle().fill(Color(.sRGB, red: 1, green: 1, blue: 1, opacity: 0.6))
        .frame(width: 34, height: 6).offset(x: 40, y: 17)
      }
    }
    .frame(width: 84, height: 40, alignment: .topLeading)
  }
}

/// The things of `Card`, each one operation of a canvas.
struct Drawn: View {
  var filter: GraphicsContext.Filter
  var together = false

  func paint(_ context: GraphicsContext) {
    let whole = CGRect(x: 0, y: 0, width: 84, height: 40)
    context.fill(
      Path(roundedRect: whole, cornerRadius: 12, style: .continuous),
      with: .color(Color(.sRGB, red: 0.12, green: 0.45, blue: 0.85, opacity: 1)))
    context.fill(
      Path(ellipseIn: CGRect(x: 10, y: 8, width: 24, height: 24)),
      with: .color(Color(.sRGB, red: 0.95, green: 0.7, blue: 0.1, opacity: 1)))
    context.fill(
      Path(CGRect(x: 40, y: 17, width: 34, height: 6)),
      with: .color(Color(.sRGB, red: 1, green: 1, blue: 1, opacity: 0.6)))
  }

  var body: some View {
    Canvas { context, _ in
      context.addFilter(filter)
      if together { context.drawLayer { paint($0) } } else { paint(context) }
    }
    .frame(width: 84, height: 40)
  }
}

func pixels(_ image: CGImage) -> [UInt8] {
  var bytes = [UInt8](repeating: 0, count: image.width * image.height * 4)
  let context = CGContext(
    data: &bytes, width: image.width, height: image.height, bitsPerComponent: 8,
    bytesPerRow: image.width * 4, space: CGColorSpace(name: CGColorSpace.sRGB)!,
    bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
  context.draw(image, in: CGRect(x: 0, y: 0, width: image.width, height: image.height))
  return bytes
}

func compare(_ paths: ArraySlice<String>) {
  let images = paths.map { path -> CGImage in
    let source = CGImageSourceCreateWithURL(URL(fileURLWithPath: path) as CFURL, nil)!
    return CGImageSourceCreateImageAtIndex(source, 0, nil)!
  }
  guard images[0].width == images[1].width, images[0].height == images[1].height else {
    return print("{\"largest\": 255, \"pixels\": -1}")
  }
  let off = zip(pixels(images[0]), pixels(images[1])).map { abs(Int($0) - Int($1)) }
  let places = stride(from: 0, to: off.count, by: 4).filter { off[$0..<$0 + 4].contains { $0 > 0 } }
  print("{\"largest\": \(off.max() ?? 0), \"pixels\": \(places.count)}")
}

@main struct Proof {
  @MainActor static func main() throws {
    if CommandLine.arguments[1] == "compare" { return compare(CommandLine.arguments[2...]) }
    let library = ShaderLibrary(url: URL(fileURLWithPath: CommandLine.arguments[1]))
    let folder = URL(fileURLWithPath: CommandLine.arguments[2])
    func save(_ name: String, _ view: some View) throws {
      let renderer = ImageRenderer(content: view)
      renderer.scale = 2
      guard let image = renderer.cgImage,
        let context = CGContext(
          data: nil, width: image.width, height: image.height, bitsPerComponent: 8, bytesPerRow: 0,
          space: CGColorSpace(name: CGColorSpace.sRGB)!,
          bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
      else { fatalError("no picture") }
      context.draw(image, in: CGRect(x: 0, y: 0, width: image.width, height: image.height))
      #if os(macOS)
      let png = NSBitmapImageRep(cgImage: context.makeImage()!).representation(using: .png, properties: [:])
      #else
      let png = UIImage(cgImage: context.makeImage()!).pngData()
      #endif
      try png!.write(to: folder.appendingPathComponent("\(name).png"))
    }
    let color = library.duotone(
      .color(Color(.sRGB, red: 0.1, green: 0, blue: 0.3, opacity: 1)),
      .color(Color(.sRGB, red: 1, green: 0.9, blue: 0.6, opacity: 1)))
    let wave = library.wave(.float(0.25), .float2(6, 14))
    let split = library.split(.float(3), .boundingRect)
    try save("whole", Card())
    for item in 0..<3 { try save("item-\(item)", Card(only: item)) }
    try save("app-color", Card().colorEffect(color))
    try save("app-grouped", Card().compositingGroup().colorEffect(color))
    try save(
      "app-distortion",
      Card().distortionEffect(wave, maxSampleOffset: CGSize(width: 6, height: 0)).padding(.horizontal, 6))
    try save(
      "app-layer",
      Card().layerEffect(split, maxSampleOffset: CGSize(width: 3, height: 0)).padding(.horizontal, 3))
    try save(
      "app-chain",
      Card().colorEffect(color).distortionEffect(wave, maxSampleOffset: CGSize(width: 6, height: 0))
        .padding(.horizontal, 6))
    try save("app-canvas-color", Drawn(filter: .colorShader(color)))
    try save("app-canvas-color-layer", Drawn(filter: .colorShader(color), together: true))
    let reach = CGSize(width: 3, height: 0)
    try save("app-canvas-layer", Drawn(filter: .layerShader(split, maxSampleOffset: reach)).padding(.horizontal, 3))
    let far = CGSize(width: 6, height: 0)
    try save("app-canvas-distortion", Drawn(filter: .distortionShader(wave, maxSampleOffset: far)).padding(.horizontal, 6))
    let item = CGImageSourceCreateImageAtIndex(
      CGImageSourceCreateWithURL(folder.appendingPathComponent("item-1.png") as CFURL, nil)!, 0, nil)!
    let stamp = library.stamp(.boundingRect, .image(Image(decorative: item, scale: 1)))
    try save(
      "app-canvas-paint",
      Canvas { context, size in
        context.fill(
          Path(CGRect(origin: .zero, size: size)),
          with: .shader(stamp, bounds: CGRect(x: 20, y: 10, width: 42, height: 20)))
      }.frame(width: 84, height: 40))
    try save("app-image", Rectangle().fill(stamp).frame(width: 84, height: 40))
    var slope = library.slope(.boundingRect)
    slope.dithersColor = true
    try save("app-dithered", Rectangle().fill(slope).frame(width: 84, height: 40))
    try save("app-paint", Rectangle().fill(library.checks(.float(7))).frame(width: 84, height: 40))
  }
}
