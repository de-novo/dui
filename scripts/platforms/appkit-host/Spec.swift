// One standard control, how to make it, and which sizes and states it has.
import AppKit
import SwiftUI

struct Spec {
  /// The model's control kind, and the variant within it.
  let kind: String
  let variant: String?
  /// The public AppKit call that makes it, as the table cites it.
  let source: String
  /// Control sizes it is drawn in. Empty: the control has one size.
  var sizes: [NSControl.ControlSize] = []
  /// State combinations, by the model's state names. `[]` is the plain control.
  var states: [[String]] = [[]]
  /// Names one of several cases that a look draws alike, such as an alert with one button.
  var part: String? = nil
  /// Width for controls that take their width from the layout.
  var width: CGFloat? = nil
  /// What to read from the picture, for the laid-out view. Points are from the frame's
  /// top left.
  var probes: (NSView) -> [String: Probe] = { _ in [:] }
  /// Why the offscreen picture is not what AppKit shows, by state set (`disabled`,
  /// `checked+disabled`) or `*` for every one. Such pictures are kept but not compared.
  var limits: [String: String] = [:]
  /// What the control is given, by slot, so that a comparison can give a look the same: a
  /// text, a plain block, or a control with its label.
  var given: Facts = [:]
  /// The numbers it is given that AppKit does not answer, such as the day a month begins on.
  var counts: Facts = [:]
  /// The color the application chose in it, `#rrggbb` or `#rrggbbaa`.
  var accent: String? = nil
  /// What the application says about the color of everything in the view around it: `tint` or
  /// `accentColor`, `#rrggbb`.
  var said: [String: String] = [:]
  /// The font size the application chose for it, and that its font is the system's.
  var fontSize: CGFloat? = nil
  /// Where the texts stand in a control whose cell answers one title rect for all of itself.
  var words: ((NSView) -> [NSRect])? = nil
  /// What those texts say, in the same order; empty for a place that holds several texts.
  var reads: [String] = []
  /// How many of the texts it is given the control does not show, such as the steps of a path
  /// before the last one in a pop-up.
  var unshown = 0
  /// The scenes in the order they are drawn. A panel of which AppKit has only one keeps the look of
  /// the active window once it had it, so it is drawn inactive first.
  var scenes = Scene.all
  /// For a control that moves by itself: the moment to draw, in milliseconds since it began.
  var moment: Double? = nil
  /// Makes the control in a window that AppKit lays out itself, in place of `make`.
  var stage: ((Scene) -> Staged)? = nil
  let make: () -> NSView

  var name: String { [variant.map { "\(kind).\($0)" } ?? kind, part].compactMap { $0 }.joined(separator: "-") }

  func limit(_ states: [String]) -> String? {
    limits[states.joined(separator: "+")] ?? limits["*"]
  }
}

/// What to measure from the picture where AppKit gives no number.
enum Probe {
  /// The color at a point.
  case color(CGFloat, CGFloat)
  /// The rect of the flat color around a point: how far its color reaches in each
  /// direction before it changes.
  case extent(CGFloat, CGFloat)
  /// Along row `y`, rightwards from `x`, the first point whose color is that at `at`: where
  /// a straight edge begins after a round corner.
  case edgeStart(y: CGFloat, x: CGFloat, at: (CGFloat, CGFloat))
  /// The radius of the top-left corner of the drawn shape whose flat fill lies at `fill`.
  /// The left edge is found along the fill's row, the top edge along `column`, which lies
  /// right of the corner.
  case corner(fill: (CGFloat, CGFloat), column: CGFloat)
  /// A mark drawn in one ink inside a rect, such as a check or a chevron, on the color at
  /// `background`, or at the rect's top left without one.
  case mark(NSRect, background: (CGFloat, CGFloat)?)
  /// A mark of a few pixels, with the box it reaches by coverage.
  case fineMark(NSRect)
  /// A filled shape inside a rect, on the color at `background`: its fill is the most
  /// frequent color there that is not the background. Measured like a mark: its box and
  /// covered area, from which a rounded rect's corner follows. A mark on it counts as
  /// covered.
  case fill(NSRect, background: (CGFloat, CGFloat))
  /// A mark on a filled shape inside a rect, such as the arrow of a combo box's button: the
  /// background is the rect's most frequent color.
  case markOnFill(NSRect)
  /// The color of the words inside a rect: the most frequent one that is far from the ground at
  /// the rect's top left. Words of a normal weight reach it at two pixels per point.
  case ink(NSRect)
  /// The edge of the drawn shape seen from one side of the frame, along the row or column
  /// at a point: its inset, width and color, and the color inside it.
  case edge(Side, along: CGFloat)
  /// The runs of ink down the column at `x`, from `top` to `bottom`.
  case runs(x: CGFloat, top: CGFloat, bottom: CGFloat)
  /// The runs of ink along the row at this height.
  case segments(CGFloat)
  /// A text inside a rect that AppKit answers nothing about: its ink, size, weight and color.
  case text(NSRect, String)
  /// The ticks that hang from a horizontal line whose lower edge is at `top`.
  case ticks(top: CGFloat, bottom: CGFloat)
}

let allSizes: [NSControl.ControlSize] = [.mini, .small, .regular, .large, .extraLarge]

/// Sets a state the model names. Returns false when this control has no such state.
func apply(_ state: String, to view: NSView) -> Bool {
  switch (state, view) {
  case ("disabled", let control as NSControl):
    control.isEnabled = false
  case ("disabled", let host as NSHostingView<AnyView>):
    host.rootView = AnyView(host.rootView.disabled(true))
  // The application gives a view of SwiftUI its value before it is hosted.
  case ("checked", is NSHostingView<AnyView>):
    break
  case ("expanded", let host as NSHostingView<AnyView>):
    host.rootView = AnyView(host.rootView.environment(\.isDisclosed, true))
  case ("pressed", let control as NSControl):
    control.cell?.isHighlighted = true
  case ("checked", let button as NSButton), ("expanded", let button as NSButton):
    button.state = .on
  case ("checked", let toggle as NSSwitch):
    toggle.state = .on
  case ("mixed", let button as NSButton):
    button.allowsMixedState = true
    button.state = .mixed
  case ("selected", let row as NSTableRowView):
    row.isSelected = true
  case ("indeterminate", let progress as NSProgressIndicator):
    progress.isIndeterminate = true
  default:
    return false
  }
  return true
}

private func swiftUISize(_ size: NSControl.ControlSize) -> ControlSize {
  switch size {
  case .mini: .mini
  case .small: .small
  case .large: .large
  case .extraLarge: .extraLarge
  default: .regular
  }
}

/// Gives a control the size and, as Interface Builder and SwiftUI do, the matching font.
func resize(_ view: NSView, to size: NSControl.ControlSize) {
  if let progress = view as? NSProgressIndicator { progress.controlSize = size }
  if let host = view as? NSHostingView<AnyView> { host.rootView = AnyView(host.rootView.controlSize(swiftUISize(size))) }
  guard let control = view as? NSControl else { return }
  control.controlSize = size
  if let scroller = view as? NSScroller {
    let thickness = NSScroller.scrollerWidth(for: size, scrollerStyle: scroller.scrollerStyle)
    let isAcross = scroller.frame.width > scroller.frame.height
    scroller.setFrameSize(isAcross ? NSSize(width: scroller.frame.width, height: thickness) : NSSize(width: thickness, height: scroller.frame.height))
  }
  if control.font != nil {
    control.font = NSFont.systemFont(ofSize: NSFont.systemFontSize(for: size))
  }
}
