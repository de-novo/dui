// Where texts that share a bar stand, for the controls whose segments AppKit does not answer.
import AppKit

/// The room of each label in a bar of segments that fills `area`: AppKit gives every segment
/// the width of its label and an equal share of what is left. A picture of `pictures` stands
/// before the label at that place in the list and takes that much of it. A bar beside its page
/// runs down.
func segmentWords(_ labels: [String], size: NSControl.ControlSize, in area: NSRect, pictures: [Int: CGFloat] = [:]) -> [NSRect] {
  let font = NSFont.systemFont(ofSize: NSFont.systemFontSize(for: size))
  let isDown = area.height > area.width
  let own = labels.enumerated().map { ceil(NSAttributedString(string: $1, attributes: [.font: font]).size().width) + (pictures[$0] ?? 0) }
  let share = ((isDown ? area.height : area.width) - own.reduce(0, +)) / CGFloat(labels.count)
  let (inset, thick): (CGFloat, CGFloat) = (min(share / 2 - 1, 5), 14)
  var start = isDown ? area.minY : area.minX
  return own.enumerated().map { at, width in
    let before = pictures[at] ?? 0
    let (from, length) = (start + inset + before, width - before + share - 2 * inset)
    start += width + share
    return isDown
      ? NSRect(x: area.midX - thick / 2, y: from, width: thick, height: length)
      : NSRect(x: from, y: area.midY - thick / 2, width: length, height: thick)
  }
}

/// How long AppKit makes a bar of segments with these labels.
func segmentedLength(_ labels: [String], size: NSControl.ControlSize) -> CGFloat {
  let control = NSSegmentedControl(labels: labels, trackingMode: .selectOne, target: nil, action: nil)
  resize(control, to: size)
  return control.intrinsicContentSize.width.rounded(.up)
}
