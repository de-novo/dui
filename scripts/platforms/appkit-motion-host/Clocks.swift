// What AppKit shows by the time of the machine: the flash of a scroller and the pictures of an
// animated image.
import AppKit
import UniformTypeIdentifiers

/// The knob of an overlay scroller after `flashScrollers`.
private func flash(_ given: Facts) -> [[Any]] {
  let scroll = NSScrollView()
  scroll.hasVerticalScroller = true
  scroll.scrollerStyle = .overlay
  scroll.documentView = NSView(frame: CGRect(x: 0, y: 0, width: 90, height: 900))
  let window = Window(scroll, CGSize(width: 100, height: 100))
  // It is shown once as it appears.
  wait(1.6)
  let knob = scroll.verticalScroller!.layer!.sublayers!.last!
  scroll.flashScrollers()
  wait(0.001)
  let start = CACurrentMediaTime()
  let now = { (CACurrentMediaTime() - start) * 1000 }
  return withExtendedLifetime(window) {
    (given["times"] as! [Double]).map { time in
      while now() < time { wait(0.001) }
      return [rounded(now(), 10), ["opacity": rounded(Double((knob.presentation() ?? knob).opacity))]]
    }
  }
}

private func animatedImage(_ seconds: [Double], loops: Int) -> NSImage {
  let data = NSMutableData()
  let target = CGImageDestinationCreateWithData(data, UTType.gif.identifier as CFString, seconds.count, nil)!
  CGImageDestinationSetProperties(target, [kCGImagePropertyGIFDictionary: [kCGImagePropertyGIFLoopCount: loops]] as CFDictionary)
  for (index, time) in seconds.enumerated() {
    let context = CGContext(
      data: nil, width: 4, height: 4, bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpace(name: CGColorSpace.sRGB)!,
      bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue)!
    context.setFillColor(CGColor(srgbRed: Double(index) / Double(seconds.count), green: 0, blue: 0, alpha: 1))
    context.fill(CGRect(x: 0, y: 0, width: 4, height: 4))
    CGImageDestinationAddImage(target, context.makeImage()!, [kCGImagePropertyGIFDictionary: [kCGImagePropertyGIFUnclampedDelayTime: time]] as CFDictionary)
  }
  CGImageDestinationFinalize(target)
  return NSImage(data: data as Data)!
}

/// How long the picture of each index is there, the middle of all rounds, in milliseconds, and
/// how many pictures were shown at all.
private func pictures(_ given: Facts) -> [[Any]] {
  let fact = (given["facts"] as! [Facts])[0]
  let arguments = (fact["spec"] as! Facts)["arguments"] as! Facts
  let view = NSImageView(image: animatedImage(given["file"] as! [Double], loops: arguments["loopCount"] as! Int))
  let image = view.image!.representations[0] as! NSBitmapImageRep
  let shown = { image.value(forProperty: .currentFrame) as! Int }
  let window = Window(view, CGSize(width: 40, height: 40))
  var (last, since, times) = (shown(), CACurrentMediaTime(), [Int: [Double]]())
  let end = since + (given["seconds"] as! Double)
  while CACurrentMediaTime() < end {
    RunLoop.main.run(mode: .default, before: Date(timeIntervalSinceNow: 0.0005))
    let (index, now) = (shown(), CACurrentMediaTime())
    if index == last { continue }
    times[last, default: []].append((now - since) * 1000)
    (last, since) = (index, now)
  }
  return withExtendedLifetime(window) {
    times.keys.sorted().map { [$0, rounded(times[$0]!.sorted()[times[$0]!.count / 2], 10), times[$0]!.count] } + [["last", last]]
  }
}

func clocks(_ given: Facts) throws -> Facts {
  let fact = (given["facts"] as! [Facts])[0]
  return ["name": given["name"]!, "at": fact["motion"] as! String == "pictures" ? pictures(given) : flash(given)]
}
