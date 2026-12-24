// The colors that the materials of UIKit and SwiftUI give even grounds, how far they blur an
// edge, and what vibrancy makes of white content. The pixels are those of the window, in sRGB.
import SwiftUI
import UIKit

/// Even grounds in sRGB: greys for the color that a material adds, the others for how much
/// more saturated it makes them, and full ones for its limits.
private let grounds: [[Double]] = [
  [0, 0, 0], [64, 64, 64], [128, 128, 128], [192, 192, 192], [255, 255, 255], [204, 77, 51], [51, 102, 179], [32, 144, 72],
  [255, 0, 0], [0, 255, 0], [0, 0, 255], [255, 255, 0],
]
private let blurs: [(String, UIBlurEffect.Style)] = [
  ("systemUltraThinMaterial", .systemUltraThinMaterial), ("systemThinMaterial", .systemThinMaterial), ("systemMaterial", .systemMaterial),
  ("systemThickMaterial", .systemThickMaterial), ("systemChromeMaterial", .systemChromeMaterial),
]
private let materials: [(String, Material)] = [
  ("ultraThinMaterial", .ultraThinMaterial), ("thinMaterial", .thinMaterial), ("regularMaterial", .regularMaterial), ("thickMaterial", .thickMaterial),
  ("ultraThickMaterial", .ultraThickMaterial), ("bar", .bar),
]
private let vibrancies: [(String, UIVibrancyEffectStyle)] = [
  ("label", .label), ("secondaryLabel", .secondaryLabel), ("tertiaryLabel", .tertiaryLabel), ("quaternaryLabel", .quaternaryLabel),
  ("fill", .fill), ("secondaryFill", .secondaryFill), ("tertiaryFill", .tertiaryFill), ("separator", .separator),
]
/// How far one band is below the one before, its height, and where its own color is read.
private let (pitch, height, plain) = (CGFloat(58), CGFloat(48), CGFloat(30))

private func color(_ parts: [Double]) -> UIColor { UIColor(red: parts[0] / 255, green: parts[1] / 255, blue: parts[2] / 255, alpha: 1) }

/// The pixels of a window as the system draws it.
private struct Shot {
  let (bytes, width): ([UInt8], Int)
  let scale: CGFloat

  @MainActor init(_ window: UIWindow) {
    let format = UIGraphicsImageRendererFormat()
    format.scale = window.screen.scale
    format.preferredRange = .standard
    let image = UIGraphicsImageRenderer(bounds: window.bounds, format: format).image { _ in window.drawHierarchy(in: window.bounds, afterScreenUpdates: true) }.cgImage!
    var bytes = [UInt8](repeating: 0, count: image.width * image.height * 4)
    let context = CGContext(
      data: &bytes, width: image.width, height: image.height, bitsPerComponent: 8, bytesPerRow: image.width * 4,
      space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    context.draw(image, in: CGRect(x: 0, y: 0, width: image.width, height: image.height))
    (self.bytes, width, scale) = (bytes, image.width, format.scale)
  }

  func at(_ x: CGFloat, _ y: CGFloat) -> [Int] {
    let start = (Int(y * scale) * width + Int(x * scale)) * 4
    return bytes[start..<start + 3].map(Int.init)
  }
}

@MainActor private func vibrant(_ blur: UIBlurEffect, _ style: UIVibrancyEffectStyle, at x: CGFloat) -> UIView {
  let view = UIVisualEffectView(effect: UIVibrancyEffect(blurEffect: blur, style: style))
  view.frame = CGRect(x: x, y: 9, width: 30, height: 30)
  let inside = UIView(frame: view.bounds)
  inside.backgroundColor = .white
  view.contentView.addSubview(inside)
  return view
}

private func vibrantAt(_ index: Int) -> CGFloat { 60 + CGFloat(index) * 38 }

/// One band for each material, from the top.
@MainActor private func bands(in root: UIViewController) -> [UIView] {
  let all: [UIView] = blurs.map { _, style in
    let blur = UIBlurEffect(style: style)
    let view = UIVisualEffectView(effect: blur)
    for (index, one) in vibrancies.enumerated() { view.contentView.addSubview(vibrant(blur, one.1, at: vibrantAt(index))) }
    return view
  } + materials.map { _, material in
    let host = UIHostingController(rootView: Rectangle().fill(material).ignoresSafeArea())
    host.view.backgroundColor = .clear
    root.addChild(host)
    return host.view
  }
  for (index, view) in all.enumerated() {
    view.frame = CGRect(x: 0, y: 64 + CGFloat(index) * pitch, width: root.view.bounds.width, height: height)
    root.view.addSubview(view)
  }
  return all
}

@MainActor func materials(_ root: UIViewController) async {
  let window = root.view.window!
  let ground = UIView(frame: root.view.bounds)
  let half = UIView(frame: CGRect(x: ground.bounds.midX.rounded(), y: 0, width: ground.bounds.width, height: ground.bounds.height))
  root.view.addSubview(ground)
  ground.addSubview(half)
  let all = bands(in: root)
  let names = blurs.map(\.0) + materials.map(\.0)
  var found: [Facts] = []
  for dark in [false, true] {
    window.overrideUserInterfaceStyle = dark ? .dark : .light
    var even = names.map { _ in [Facts]() }
    half.isHidden = true
    for parts in grounds {
      ground.backgroundColor = color(parts)
      await pause(0.25)
      let shot = Shot(window)
      for (index, view) in all.enumerated() {
        var one: Facts = ["ground": parts, "shown": shot.at(plain, view.frame.midY)]
        if index < blurs.count { one["vibrant"] = vibrancies.indices.map { shot.at(vibrantAt($0) + 15, view.frame.midY) } }
        even[index].append(one)
      }
    }
    // Vibrant squares would be in the way of the edge.
    for view in all { (view as? UIVisualEffectView)?.contentView.subviews.forEach { $0.isHidden = true } }
    ground.backgroundColor = .black
    half.backgroundColor = .white
    half.isHidden = false
    await pause(0.25)
    let shot = Shot(window)
    for (index, view) in all.enumerated() {
      let across = stride(from: CGFloat(0), to: ground.bounds.width, by: 3).map { shot.at($0, view.frame.midY)[1] }
      found.append(["material": names[index], "dark": dark, "even": even[index], "edgeAt": half.frame.minX, "edge": across])
    }
    for view in all { (view as? UIVisualEffectView)?.contentView.subviews.forEach { $0.isHidden = false } }
  }
  Record.shared.write("vibrancies", vibrancies.map(\.0))
  Record.shared.write("materials", found)
  window.overrideUserInterfaceStyle = .unspecified
  (all + [ground]).forEach { $0.removeFromSuperview() }
}

/// Whether a switch takes the color that an app gives its knob: the middle of the knob without
/// a color and with one, off and on.
@MainActor func knobs(_ root: UIViewController) async {
  var found: [Facts] = []
  for (on, tint) in [(false, nil), (true, nil), (false, UIColor.red), (true, UIColor.red)] as [(Bool, UIColor?)] {
    let view = UISwitch()
    view.isOn = on
    view.thumbTintColor = tint
    view.frame.origin = CGPoint(x: 100, y: 200)
    root.view.addSubview(view)
    await pause(0.5)
    let shot = Shot(root.view.window!)
    let across = stride(from: CGFloat(0), to: view.frame.width, by: 3).map { shot.at(view.frame.minX + $0, view.frame.midY) }
    found.append(["on": on, "tinted": tint != nil, "size": [view.frame.width, view.frame.height], "across": across])
    view.removeFromSuperview()
  }
  Record.shared.write("knobs", found)
}
