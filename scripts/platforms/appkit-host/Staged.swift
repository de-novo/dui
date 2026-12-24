// Controls that AppKit lays out in a window of its own, such as an alert, or in the bar of a
// window. The host reads where AppKit put each text, button and picture.
import AppKit

/// What one case shows in one scene: the window that holds it, the view whose bounds are the
/// control's frame, and the views whose layers make the picture.
struct Staged {
  let window: NSWindow
  let frame: NSView
  let layers: [NSView]
  /// Views that take their colors from the display. In the pictures they show what they show on
  /// a display in sRGB.
  var ofDisplay: [NSView] = []
  /// The time to draw, when the control moves.
  var time: CFTimeInterval? = nil
  /// What was read while the window was open, for one that AppKit empties when it closes it.
  var taken: Taken? = nil
}

struct Taken {
  let parts: Facts
  let pictures: [CGFloat: NSBitmapImageRep]
}

/// A plain square, for content that the app gives, such as an icon: a flat color that both
/// sides of a comparison can draw.
let blockColor = NSColor(srgbRed: 0, green: 0.5, blue: 0.5, alpha: 1)
func block(_ width: CGFloat, _ height: CGFloat) -> Facts { ["block": ["width": number(width), "height": number(height), "color": hex([0, 128, 128, 255])]] }
/// The same color over the whole of its place, as an image that the toolkit scales to fit.
let blockIcon: Facts = ["block": ["color": hex([0, 128, 128, 255])]]
func blockImage(_ width: CGFloat, _ height: CGFloat? = nil) -> NSImage {
  NSImage(size: NSSize(width: width, height: height ?? width), flipped: false) { area in
    blockColor.setFill()
    area.fill()
    return true
  }
}
func blockView(_ width: CGFloat, _ height: CGFloat) -> NSView {
  let view = NSBox(frame: NSRect(x: 0, y: 0, width: width, height: height))
  view.boxType = .custom
  view.borderWidth = 0
  view.fillColor = blockColor
  return view
}

/// The rect of a view in the control's frame, from its top left.
func place(_ view: NSView, in frame: NSView, alignment: Bool = false) -> NSRect {
  var own = view.bounds
  if alignment, let around = view.superview {
    own = view.convert(view.alignmentRect(forFrame: view.frame), from: around)
  }
  let rect = view.convert(own, to: frame)
  let top = frame.isFlipped ? rect.minY : frame.bounds.height - rect.maxY
  return NSRect(x: rect.minX - frame.bounds.minX, y: top, width: rect.width, height: rect.height)
}

/// The parts of a text that has more than one font or color, each with its own.
private func wordRuns(_ text: NSAttributedString) -> [Facts] {
  var runs: [Facts] = []
  text.enumerateAttributes(in: NSRange(location: 0, length: text.length)) { attributes, range, _ in
    var run: Facts = ["text": text.attributedSubstring(from: range).string]
    if let font = attributes[.font] as? NSFont { run["font"] = describe(font) }
    if let color = attributes[.foregroundColor] as? NSColor, color.type == .catalog { run["color"] = color.colorNameComponent }
    runs.append(run)
  }
  return runs
}

/// The texts, buttons and pictures AppKit put into `frame`, each where it stands.
func laidOut(_ frame: NSView) -> Facts {
  var (labels, buttons, images): ([Facts], [Facts], [Facts]) = ([], [], [])
  func visit(_ view: NSView) {
    for child in view.subviews where !child.isHidden {
      switch child {
      case let field as NSTextField where !(field is NSSearchField) && !field.stringValue.isEmpty:
        var label: Facts = ["text": field.stringValue, "frame": rect(place(field, in: frame, alignment: true))]
        if let font = field.font { label["font"] = describe(font) }
        if let color = field.textColor, color.type == .catalog { label["color"] = color.colorNameComponent }
        let runs = field.font == nil ? wordRuns(field.attributedStringValue) : []
        if !runs.isEmpty { label["runs"] = runs }
        labels.append(label)
      case let button as NSButton where !button.title.isEmpty || button.image != nil && button.bezelStyle == .toolbar:
        buttons.append(["text": button.title, "frame": rect(place(button, in: frame)), "size": controlSizeName(button.controlSize), "enabled": button.isEnabled])
        if !button.title.isEmpty, let cell = button.cell {
          let title = button.convert(cell.titleRect(forBounds: button.bounds), to: frame)
          let top = frame.isFlipped ? title.minY : frame.bounds.height - title.maxY
          labels.append(["text": button.title, "frame": rect(NSRect(x: title.minX, y: top, width: title.width, height: title.height))])
        }
      case let header as NSTableHeaderView:
        for (at, column) in (header.tableView?.tableColumns ?? []).enumerated() {
          let title = header.convert(column.headerCell.titleRect(forBounds: header.headerRect(ofColumn: at)).insetBy(dx: 6, dy: 5), to: frame)
          labels.append(["text": column.title, "frame": rect(title)])
        }
      case is NSImageView:
        images.append(["frame": rect(place(child, in: frame))])
      default: break
      }
      if !(child is NSControl) || child is NSTableView { visit(child) }
    }
  }
  visit(frame)
  return ["labels": labels, "buttons": buttons, "images": images].filter { !($0.value as! [Facts]).isEmpty }
}
