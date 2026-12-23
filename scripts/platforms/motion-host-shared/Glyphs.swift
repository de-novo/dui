// A text of SwiftUI whose glyphs change (`contentTransition`), at chosen times. Three blocks have a
// color each, so that the picture tells where each one is, how large, how opaque and how sharp.
// Every other glyph is there but has no color.
import CoreText
import SwiftUI

private let space = CGSize(width: 240, height: 160)
private let blocks: [Character: Color] = ["█": Color(red: 0, green: 0, blue: 1), "▇": Color(red: 0, green: 1, blue: 0), "▆": Color(red: 1, green: 0, blue: 0)]
private let order: [Character] = ["▆", "▇", "█"]
private let scale = 2
/// How long the display shows a frame, in milliseconds.
private let frame = 1000.0 / 60
/// A time that no picture shows, in seconds.
private let instant = 1e-6
/// Fainter pixels are the rounding of the picture.
private let seen = 1

@Observable private final class Content {
  var text: String
  /// The number that `numericText(value:)` gets with the text.
  var number: Double?
  var frame = CGRect.zero
  init(_ text: String, _ number: Double?) { (self.text, self.number) = (text, number) }
}

private func colored(_ text: String) -> AttributedString {
  text.reduce(into: AttributedString()) { whole, character in
    var one = AttributedString(String(character))
    one.foregroundColor = blocks[character] ?? .clear
    whole += one
  }
}

private struct Changing: View {
  let content: Content
  let size: CGFloat
  let transition: ContentTransition
  var chosen: ContentTransition { content.number.map { .numericText(value: $0) } ?? transition }
  var body: some View {
    Text(colored(content.text)).font(.system(size: size)).contentTransition(chosen)
      .onGeometryChange(for: CGRect.self) { $0.frame(in: .global) } action: { content.frame = $0 }
      .frame(width: space.width, height: space.height)
  }
}

/// SwiftUI reads the clock in AppKit and the display link in UIKit.
private let linksFollow: Void = {
  let now: @convention(block) (AnyObject) -> CFTimeInterval = { _ in CACurrentMediaTime() }
  for name in ["timestamp", "targetTimestamp"] {
    method_setImplementation(class_getInstanceMethod(CADisplayLink.self, Selector(name))!, imp_implementationWithBlock(now))
  }
}()

/// Holds the time that SwiftUI reads. The library with this function is there only where asked for.
private func hold(_ seconds: Double) throws {
  guard let found = dlsym(UnsafeMutableRawPointer(bitPattern: -2), "motion_hold_time") else { throw HostError("the clock of the host is not loaded") }
  _ = linksFollow
  unsafeBitCast(found, to: (@convention(c) (Double) -> Void).self)(seconds)
}

/// Each glyph as the text lays it out: the box of a text that has only this glyph, and its ink.
private func glyphs(_ text: String, _ size: Double, at origin: CGPoint) -> [Facts] {
  let font = CTFontCreateUIFontForLanguage(.system, size, nil)!
  let colored = text.enumerated().reduce(into: NSMutableAttributedString()) { whole, one in
    // Characters of one color share a font where the system font lacks them, so each block is a run.
    let run = blocks[one.element] == nil ? -1 : one.offset
    let attributes: [String: Any] = [kCTFontAttributeName as String: font, "run": run]
    whole.append(NSAttributedString(string: String(one.element), attributes: Dictionary(uniqueKeysWithValues: attributes.map { (NSAttributedString.Key($0), $1) })))
  }
  let line = CTLineCreateWithAttributedString(colored)
  let (ascent, descent) = (CTFontGetAscent(font), CTFontGetDescent(font))
  let sides = { (box: CGRect) -> Facts in ["x": rounded(box.minX, 1e3), "y": rounded(box.minY, 1e3), "width": rounded(box.width, 1e3), "height": rounded(box.height, 1e3)] }
  return (CTLineGetGlyphRuns(line) as! [CTRun]).flatMap { run -> [Facts] in
    let own = (CTRunGetAttributes(run) as! Facts)[kCTFontAttributeName as String] as! CTFont
    return (0..<CTRunGetGlyphCount(run)).map { index in
      let one = CFRange(location: index, length: 1)
      var (glyph, place, advance, character) = (CGGlyph(), CGPoint.zero, CGSize.zero, CFIndex())
      CTRunGetGlyphs(run, one, &glyph)
      CTRunGetPositions(run, one, &place)
      CTRunGetAdvances(run, one, &advance)
      CTRunGetStringIndices(run, one, &character)
      let ink = CTFontGetBoundingRectsForGlyphs(own, .horizontal, &glyph, nil, 1)
      let (x, base) = (origin.x + place.x, origin.y + ascent)
      let box = sides(CGRect(x: x, y: origin.y, width: advance.width, height: ascent + descent))
      return box.merging(["text": (text as NSString).substring(with: NSRange(location: character, length: 1)), "ink": sides(CGRect(x: x + ink.minX, y: base - ink.maxY, width: ink.width, height: ink.height))]) { $1 }
    }
  }
}

/// The sum of one color, its middle and how far it spreads from there, all in points. The spread of
/// a blurred box adds up from that of the box and that of the blur.
private func spot(_ picture: Picture, _ channel: Int) -> Any {
  var (sum, x, y, across, down) = (0.0, 0.0, 0.0, 0.0, 0.0)
  for row in 0..<picture.height {
    for column in 0..<picture.width where picture.value(column, row, channel) > seen {
      let (share, left, top) = (Double(picture.value(column, row, channel)) / 255, Double(column) + 0.5, Double(row) + 0.5)
      sum += share
      x += share * left
      y += share * top
      across += share * left * left
      down += share * top * top
    }
  }
  guard sum > 4 else { return NSNull() }
  (x, y) = (x / sum, y / sum)
  let points = Double(scale)
  return [sum / points / points, x / points, y / points, (across / sum - x * x).squareRoot() / points, (down / sum - y * y).squareRoot() / points].map { rounded($0, 100) }
}

private func transition(_ given: Facts) throws -> ContentTransition {
  switch given["type"] as! String {
  case "ContentTransition.interpolate": return .interpolate
  case "ContentTransition.numericText": return .numericText(countsDown: (given["arguments"] as? Facts)?["countsDown"] as? Bool ?? false)
  default: throw HostError("no such transition")
  }
}

/// The application's own animation is a straight line, so that its share of the way is the time.
func texts(_ given: Facts) throws -> Facts {
  let (before, after) = (given["before"] as! String, given["after"] as! String)
  let size = given["fontSize"] as! Double
  let numbers = given["numbers"] as? [Double]
  let content = Content(before, numbers?[0])
  let window = window(Changing(content: content, size: size, transition: try transition(given["transition"] as! Facts)), space)
  layOut(window)
  wait(0.05)
  let start = CACurrentMediaTime()
  try hold(start)
  showFrame(window)
  // On a Mac the first change of a view counts from 0 and not from the number before.
  for step in numbers == nil ? [] : [1.0, 0] {
    content.number = numbers![0] + step
    showFrame(window)
  }
  let old = glyphs(before, size, at: content.frame.origin)
  withAnimation(.linear(duration: given["duration"] as! Double / 1000)) { (content.text, content.number) = (after, numbers?[1]) }
  // In UIKit an animation begins with the first frame that is later than the change.
  let begin = start + instant
  var now = 0.0
  let at = try (given["times"] as! [Double]).map { time -> [Any] in
    // Glyphs start anew where a frame takes much longer than one of a display.
    let frames = max(1, ((time - now) / frame).rounded(.up))
    for index in stride(from: 1, through: frames, by: 1) {
      try hold(begin + (now + (time - now) * index / frames) / 1000)
      showFrame(window)
    }
    now = time
    let picture = picture(window, CGFloat(scale))
    return [time] + order.indices.map { spot(picture, $0) }
  }
  let new = glyphs(after, size, at: content.frame.origin)
  try hold(-1)
  return ["name": given["name"]!, "glyphs": ["before": old, "after": new], "at": at]
}
