// Images of the application's in place of the parts of a control: the track and the thumb of a
// slider, the halves of a stepper, the ground of a segment, a field or a button.
import UIKit

private let (red, blue, green) = ("#ff0000", "#0000ff", "#00ff00")

/// A picture of one color. One that is `stretched` fills the width of its part.
private func picture(_ width: CGFloat, _ height: CGFloat, _ color: String, stretched: Bool = false) -> UIImage {
  let size = CGSize(width: width, height: height)
  let image = UIGraphicsImageRenderer(size: size).image { context in
    (color == red ? UIColor(red: 1, green: 0, blue: 0, alpha: 1) : color == blue ? UIColor(red: 0, green: 0, blue: 1, alpha: 1) : UIColor(red: 0, green: 1, blue: 0, alpha: 1)).setFill()
    context.fill(CGRect(origin: .zero, size: size))
  }.withRenderingMode(.alwaysOriginal)
  return stretched ? image.resizableImage(withCapInsets: .zero, resizingMode: .stretch) : image
}

/// The same picture as an entry of a slot, or one as wide as its part.
private func entry(_ width: CGFloat, _ height: CGFloat, _ color: String) -> [Any] { [["block": ["width": Double(width), "height": Double(height), "color": color]] as Facts] }
private func wide(_ height: CGFloat, _ color: String) -> [Any] { [["block": ["height": Double(height), "color": color]] as Facts] }

/// Where each color of the pictures shows on the middle row, and the box of each at a point of it.
private func rows(_ points: [String: CGPoint]) -> (UIView) -> [String: Probe] {
  { view in
    var found = points.mapValues { Probe.extent($0) }
    found["segments"] = .segments(view.bounds.midY)
    return found
  }
}

private func slider(_ change: (UISlider) -> Void) -> UIView {
  let slider = UISlider()
  slider.value = 0.3
  change(slider)
  return slider
}

private let sliderSpecs: [Spec] = [
  Spec(kind: "slider", variant: nil, example: "thumb-image", source: "UISlider.setThumbImage(_:for:)", states: [[], ["disabled"]], frame: CGSize(width: 240, height: 0),
       slots: ["thumb-image": entry(20, 28, red)], make: { slider { $0.setThumbImage(picture(20, 28, red), for: .normal) } }),
  Spec(kind: "slider", variant: nil, example: "track-images", source: "UISlider.setMinimumTrackImage(_:for:)", states: [[], ["disabled"]], frame: CGSize(width: 240, height: 0),
       slots: ["filled-image": wide(10, red), "track-image": wide(10, blue)],
       make: { slider { $0.setMinimumTrackImage(picture(4, 10, red, stretched: true), for: .normal); $0.setMaximumTrackImage(picture(4, 10, blue, stretched: true), for: .normal) } }),
]

private func stepper(_ change: (UIStepper) -> Void) -> UIView {
  let stepper = UIStepper()
  change(stepper)
  return stepper
}

private let stepperSpecs: [Spec] = [
  Spec(kind: "stepper", variant: nil, example: "mark-images", source: "UIStepper.setIncrementImage(_:for:)", states: [[], ["disabled"]],
       ownProbes: rows(["minus": CGPoint(x: 23, y: 16), "plus": CGPoint(x: 70, y: 16)]), slots: ["decrement-image": [box(12, 8)], "increment-image": [box(16, 12)]],
       make: { stepper { $0.setDecrementImage(blockImage(12, 8), for: .normal); $0.setIncrementImage(blockImage(16, 12), for: .normal) } }),
  Spec(kind: "stepper", variant: nil, example: "ground-images", source: "UIStepper.setBackgroundImage(_:for:)",
       ownProbes: rows(["start": CGPoint(x: 6, y: 4), "end": CGPoint(x: 88, y: 4), "divider": CGPoint(x: 47, y: 4)]),
       slots: ["background-image": wide(32, red), "divider-image": entry(4, 32, blue)],
       make: {
         stepper {
           $0.setBackgroundImage(picture(4, 32, red, stretched: true), for: .normal)
           $0.setDividerImage(picture(4, 32, blue), forLeftSegmentState: .normal, rightSegmentState: .normal)
         }
       }),
]

private func segments(_ change: (UISegmentedControl) -> Void) -> UIView {
  let control = UISegmentedControl(items: ["One", "Two", "Three"])
  control.selectedSegmentIndex = 0
  change(control)
  return control
}

/// A segment with a picture behind it.
private func grounded(_ title: String, _ color: String, _ state: [String] = []) -> Facts {
  var facts: Facts = ["kind": "segment", "slots": ["label": [title], "background-image": wide(32, color)] as Facts]
  if !state.isEmpty { facts["state"] = state }
  return facts
}

private let segmentSpecs: [Spec] = [
  Spec(kind: "segmented-control", variant: nil, example: "images", source: "UISegmentedControl.setBackgroundImage(_:for:barMetrics:)",
       ownProbes: { view in rows(["selected": CGPoint(x: 6, y: 3), "ground": CGPoint(x: view.bounds.midX, y: 3), "divider": CGPoint(x: view.bounds.width / 3, y: 3)])(view) },
       slots: ["content": [grounded("One", red, ["selected"]), grounded("Two", green), grounded("Three", green)]], numbers: ["index": 0, "own-grounds": 1, "divider": 4],
       make: {
         segments {
           $0.setBackgroundImage(picture(4, 32, green, stretched: true), for: .normal, barMetrics: .default)
           $0.setBackgroundImage(picture(4, 32, red, stretched: true), for: .selected, barMetrics: .default)
           $0.setDividerImage(picture(4, 32, blue), forLeftSegmentState: .normal, rightSegmentState: .normal, barMetrics: .default)
         }
       }),
]

private func button(_ type: UIButton.ButtonType, _ change: (UIButton) -> Void) -> UIView {
  let button = UIButton(type: type)
  button.setTitle("Button", for: .normal)
  change(button)
  return button
}

private let buttonImageSpecs: [Spec] = [
  Spec(kind: "button", variant: "custom", example: "ground", source: "UIButton.setBackgroundImage(_:for:)", states: pressable, frame: CGSize(width: 120, height: 40),
       ownProbes: { ["ground": .extent(CGPoint(x: 3, y: $0.bounds.midY))] }, slots: ["background-image": wide(40, blue)],
       make: { button(.custom) { $0.setBackgroundImage(picture(4, 40, blue, stretched: true), for: .normal) } }),
  Spec(kind: "button", variant: "custom", example: "icon", source: "UIButton.setImage(_:for:)", states: pressable, ownProbes: { ["segments": .segments($0.bounds.midY)] },
       slots: ["icon": entry(20, 16, blue)], make: { button(.custom) { $0.setImage(picture(20, 16, blue), for: .normal) } }),
  Spec(kind: "button", variant: "system", example: "icon", source: "UIButton.setImage(_:for:)", states: pressable, ownProbes: { ["segments": .segments($0.bounds.midY)] },
       slots: ["icon": [box(20, 16)]], make: { button(.system) { $0.setImage(blockImage(20, 16), for: .normal) } }),
]

private func field(_ change: (UITextField) -> Void) -> UIView {
  let field = UITextField()
  field.text = "Text"
  change(field)
  return field
}

private let otherSpecs: [Spec] = [
  Spec(kind: "text-field", variant: "borderless", example: "ground", source: "UITextField.background", states: [[], ["disabled"]], frame: CGSize(width: 160, height: 36),
       ownProbes: { ["ground": .extent(CGPoint(x: 100, y: $0.bounds.midY))] }, slots: ["background-image": wide(36, green), "disabled-background-image": wide(36, blue)],
       make: { field { $0.background = picture(4, 36, green, stretched: true); $0.disabledBackground = picture(4, 36, blue, stretched: true) } }),
  Spec(kind: "progress-bar", variant: nil, example: "images", source: "UIProgressView.progressImage", frame: CGSize(width: 160, height: 0),
       ownProbes: { view in ["filled": .extent(CGPoint(x: 3, y: view.bounds.midY)), "track": .extent(CGPoint(x: 150, y: view.bounds.midY))] },
       slots: ["filled-image": wide(10, red), "track-image": wide(10, blue)],
       make: {
         let bar = UIProgressView(progressViewStyle: .default)
         bar.progress = 0.4
         bar.progressImage = picture(4, 10, red, stretched: true)
         bar.trackImage = picture(4, 10, blue, stretched: true)
         return bar
       }),
  Spec(kind: "search-field", variant: "bar", example: "ground-images", source: "UISearchBar.backgroundImage",
       ownProbes: { view in ["ground": .extent(CGPoint(x: 3, y: 3)), "field": .extent(CGPoint(x: view.bounds.midX, y: view.bounds.midY))] },
       slots: ["background-image": wide(56, red), "field-image": wide(36, green)], inset: 0,
       make: {
         let bar = UISearchBar()
         bar.placeholder = "Search"
         bar.backgroundImage = picture(4, 56, red, stretched: true)
         bar.setSearchFieldBackgroundImage(picture(4, 36, green, stretched: true), for: .normal)
         bar.frame.size = CGSize(width: 320, height: bar.sizeThatFits(CGSize(width: 320, height: 0)).height)
         return bar
       }),
]

private func dots(_ change: (UIPageControl) -> Void) -> UIView {
  let dots = UIPageControl()
  dots.numberOfPages = 3
  dots.currentPage = 1
  change(dots)
  let holder = UIView(frame: CGRect(origin: .zero, size: dots.size(forNumberOfPages: 3)))
  holder.backgroundColor = .black
  dots.frame = holder.bounds
  holder.addSubview(dots)
  return holder
}

private let pageSpecs: [Spec] = [
  Spec(kind: "page-indicator", variant: nil, example: "current-picture", source: "UIPageControl.preferredCurrentPageIndicatorImage",
       slots: ["current-image": [box(16, 6)]], numbers: ["count": 3, "index": 1], background: "#000000", make: { dots { $0.preferredCurrentPageIndicatorImage = blockImage(16, 6) } }),
  Spec(kind: "page-indicator", variant: nil, example: "one-picture", source: "UIPageControl.setIndicatorImage(_:forPage:)",
       slots: ["image-0": [box(12, 8)]], numbers: ["count": 3, "index": 1], background: "#000000", make: { dots { $0.setIndicatorImage(blockImage(12, 8), forPage: 0) } }),
]

let imageSpecs = sliderSpecs + stepperSpecs + segmentSpecs + buttonImageSpecs + otherSpecs + pageSpecs
