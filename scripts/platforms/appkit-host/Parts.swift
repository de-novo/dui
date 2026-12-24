// The rects of a control's parts where AppKit publishes them.
import AppKit

func parts(_ view: NSView) -> Facts {
  switch view {
  case let slider as NSSlider: return sliderParts(slider)
  case let progress as NSProgressIndicator where progress.style == .bar: return barParts(progress)
  case let scroller as NSScroller:
    return ["knob": rect(scroller.rect(for: .knob)), "knobSlot": rect(scroller.rect(for: .knobSlot))]
  case let search as NSSearchField:
    guard let cell = search.cell as? NSSearchFieldCell else { return [:] }
    let bounds = search.bounds
    return [
      "searchButtonRect": rect(cell.searchButtonRect(forBounds: bounds)),
      "searchTextRect": rect(cell.searchTextRect(forBounds: bounds)),
      "cancelButtonRect": rect(cell.cancelButtonRect(forBounds: bounds)),
    ]
  case let tabs as NSTabView:
    return ["contentRect": rect(tabs.contentRect), "minimumSize": size(tabs.minimumSize)]
  case let box as NSBox:
    // The title from the top left, where a picture has it; the other rects are AppKit's own.
    let title = box.titleRect
    let top = box.isFlipped ? title.minY : box.bounds.height - title.maxY
    return ["borderRect": rect(box.borderRect), "titleRect": rect(title),
            "titleFrame": rect(NSRect(x: title.minX, y: top, width: title.width, height: title.height)),
            "contentViewMargins": size(box.contentViewMargins),
            "titleFont": describe(box.titleFont)]
  case let row as NSTableRowView:
    // The label the host puts in the row, which an app lays out itself: its alignment rect,
    // where its text is drawn, so that a comparison places the row's content there.
    guard let label = row.subviews.compactMap({ $0 as? NSTextField }).first else { return [:] }
    return ["contentFrame": rect(label.alignmentRect(forFrame: label.frame))]
  case let scroll as NSScrollView: return tableParts(scroll)
  case let gauge as NSLevelIndicator:
    guard let cell = gauge.cell as? NSLevelIndicatorCell, gauge.numberOfTickMarks > 0 else {
      return [:]
    }
    return ["tick0": rect(cell.rectOfTickMark(at: 0))]
  default:
    return textAreaParts(view).merging(tableOfColumnsParts(view)) { $1 }
  }
}

/// The layers of a bar: the track, and the filled part, which a layer around it cuts at the
/// track's shape.
func barParts(_ bar: NSProgressIndicator) -> Facts {
  guard let all = bar.layer?.sublayers?.first, let layers = all.sublayers, layers.count > 1 else { return [:] }
  var facts: Facts = ["track": rect(layers[0].frame.offsetBy(dx: all.frame.minX, dy: all.frame.minY)), "radius": number(layers[0].cornerRadius)]
  if let filled = layers[1].sublayers?.last, !filled.isHidden { facts["filled"] = rect(filled.frame) }
  return facts
}

func sliderParts(_ slider: NSSlider) -> Facts {
  guard let cell = slider.cell as? NSSliderCell else { return [:] }
  var facts: Facts = [
    "knobRect": rect(cell.knobRect(flipped: slider.isFlipped)),
    "barRect": rect(cell.barRect(flipped: slider.isFlipped)),
    "trackRect": rect(cell.trackRect),
    "knobThickness": number(slider.knobThickness),
  ]
  if slider.numberOfTickMarks > 0 {
    facts["tickMarks"] = (0..<slider.numberOfTickMarks).map { rect(slider.rectOfTickMark(at: $0)) }
  }
  return facts
}
