// UIContentUnavailableView: a picture, a title, a text and buttons in the middle of the view,
// and the configuration UIKit gives while content loads.
import UIKit

private func emptyState(_ configuration: UIContentUnavailableConfiguration) -> UIView {
  let view = UIContentUnavailableView(configuration: configuration)
  view.frame.size = CGSize(width: 320, height: 300)
  return view
}

private func whole(_ change: (inout UIContentUnavailableConfiguration) -> Void = { _ in }) -> UIView {
  var configuration = UIContentUnavailableConfiguration.empty()
  configuration.image = blockImage(48, 40)
  configuration.text = "Nothing"
  configuration.secondaryText = "Try again"
  change(&configuration)
  return emptyState(configuration)
}

private func titled(_ title: String) -> UIButton.Configuration {
  var configuration = UIButton.Configuration.plain()
  configuration.title = title
  return configuration
}

private let emptySlots: [String: [Any]] = ["icon": [box(48, 40)], "label": ["Nothing"], "supporting-text": ["Try again"]]

let emptySpecs: [Spec] = [
  Spec(kind: "empty-state", variant: nil, source: "UIContentUnavailableConfiguration.empty()",
       slots: emptySlots, make: { whole() }),
  Spec(kind: "empty-state", variant: nil, example: "actions", source: "UIContentUnavailableConfiguration.empty()",
       slots: emptySlots.merging(["actions": [inner("button", ["label": ["Retry"]]), inner("button", ["label": ["Close"]])]]) { $1 },
       make: {
         whole {
           $0.button = titled("Retry")
           $0.secondaryButton = titled("Close")
         }
       }),
  // The margins of the view around it count unless the configuration leaves them out.
  Spec(kind: "empty-state", variant: nil, example: "own-margins", source: "UIContentUnavailableConfiguration.axesPreservingSuperviewLayoutMargins",
       slots: emptySlots, make: { whole { $0.axesPreservingSuperviewLayoutMargins = [] } }),
  Spec(kind: "empty-state", variant: "loading", source: "UIContentUnavailableConfiguration.loading()",
       slots: ["supporting-text": ["Loading…"]],
       make: {
         var configuration = UIContentUnavailableConfiguration.loading()
         configuration.text = "Loading…"
         return emptyState(configuration)
       }),
]
