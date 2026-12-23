// UINavigationBar and UIToolbar with what stands in them: titles, buttons on glass, badges.
import UIKit

private func pictureItem(_ width: CGFloat = 20, _ change: (UIBarButtonItem) -> Void = { _ in }) -> UIBarButtonItem {
  let item = UIBarButtonItem(image: blockImage(width, 20), style: .plain, target: nil, action: nil)
  change(item)
  return item
}

private func textItem(_ title: String, _ style: UIBarButtonItem.Style = .plain) -> UIBarButtonItem {
  UIBarButtonItem(title: title, style: style, target: nil, action: nil)
}

private func badged(_ badge: @MainActor () -> UIBarButtonItem.Badge) -> UIBarButtonItem {
  pictureItem { $0.badge = MainActor.assumeIsolated { badge() } }
}

private let block = box(20, 20)
private func button(_ variant: String? = nil, state: [String] = [], _ slots: [String: [Any]] = ["icon": [block]]) -> Facts {
  inner("toolbar-button", variant: variant, state: state, slots)
}
private func labelled(_ text: String, _ variant: String? = nil, state: [String] = []) -> Facts {
  button(variant, state: state, ["label": [text]])
}
/// Buttons that share one piece of glass.
private func group(_ members: [Facts]) -> Facts { inner("button-group", variant: "bar", ["content": members]) }
private let shared = button("shared")

private func navigation(
  _ example: String?, _ api: String, width: CGFloat = 390, height: CGFloat = 54, numbers: Facts = [:],
  _ slots: [String: [Any]], _ change: @escaping (UINavigationItem) -> Void
) -> Spec {
  Spec(kind: "navigation-bar", variant: height > 100 ? "large" : nil, example: example, source: api,
       slots: slots.merging(["title": ["Title"]]) { $1 }, numbers: numbers,
       make: {
         let item = UINavigationItem(title: "Title")
         change(item)
         let bar = UINavigationBar(frame: CGRect(x: 0, y: 0, width: width, height: height))
         bar.prefersLargeTitles = height > 100
         // The margins of a page, which a navigation controller gives its bar.
         bar.directionalLayoutMargins = NSDirectionalEdgeInsets(top: 0, leading: 20, bottom: 0, trailing: 20)
         bar.items = [item]
         return bar
       })
}

private let item = "UINavigationItem."
let navigationSpecs: [Spec] = [
  navigation(nil, item + "leftBarButtonItem", ["leading": [labelled("Left")], "trailing": [button()]]) {
    ($0.leftBarButtonItem, $0.rightBarButtonItem) = (textItem("Left"), pictureItem())
  },
  navigation("group", item + "leftBarButtonItems", ["leading": [group([shared, shared])], "trailing": [button(), labelled("One")]]) {
    $0.leftBarButtonItems = [pictureItem(), pictureItem()]
    $0.rightBarButtonItems = [textItem("One"), pictureItem()]
  },
  navigation("prominent", "UIBarButtonItem.Style.prominent", ["leading": [button(nil, ["icon": [box(48, 20)]])], "trailing": [button("prominent"), labelled("Done", "prominent")]]) {
    $0.leftBarButtonItem = pictureItem(48)
    $0.rightBarButtonItems = [textItem("Done", .prominent), pictureItem { $0.style = .prominent }]
  },
  navigation("disabled", "UIBarButtonItem.isEnabled", ["leading": [button(state: ["disabled"])], "trailing": [labelled("Off", state: ["disabled"])]]) {
    $0.leftBarButtonItem = pictureItem { $0.isEnabled = false }
    $0.rightBarButtonItem = textItem("Off")
    $0.rightBarButtonItem?.isEnabled = false
  },
  navigation("bare", "UIBarButtonItem.hidesSharedBackground", ["leading": [button("bare")]]) {
    $0.leftBarButtonItem = pictureItem { $0.hidesSharedBackground = true }
  },
  navigation("badge", "UIBarButtonItem.badge", ["leading": [button(nil, ["icon": [block], "badge": ["New"]])], "trailing": [button(nil, ["icon": [block], "badge": ["3"]])]]) {
    ($0.leftBarButtonItem, $0.rightBarButtonItem) = (badged { .string("New") }, badged { .count(3) })
  },
  navigation("dot", "UIBarButtonItem.Badge.indicator()", ["trailing": [button(nil, ["icon": [block], "badge": [""]])]]) {
    $0.rightBarButtonItem = badged { .indicator() }
  },
  navigation("back", item + "backAction", ["leading": [inner("back-button", [:])]]) { $0.backAction = UIAction { _ in } },
  navigation("back-text", item + "backAction", ["leading": [inner("back-button", ["label": ["Home"]])]]) {
    $0.backAction = UIAction(title: "Home") { _ in }
  },
  navigation("subtitle", item + "subtitle", ["subtitle": ["Subtitle"]]) { $0.subtitle = "Subtitle" },
  navigation("prompt", item + "prompt", height: 88, ["prompt": ["Prompt"], "trailing": [button()]]) {
    $0.prompt = "Prompt"
    $0.rightBarButtonItem = pictureItem()
  },
  navigation("overflow", item + "additionalOverflowItems", numbers: ["overflow": 1], [:]) {
    $0.additionalOverflowItems = UIDeferredMenuElement { $0([UIAction(title: "More") { _ in }]) }
  },
  navigation("menu", item + "titleMenuProvider", numbers: ["menu": 1], [:]) {
    $0.titleMenuProvider = { _ in UIMenu(children: [UIAction(title: "Rename") { _ in }]) }
  },
  navigation("leading", item + "style", numbers: ["titleFirst": 1], ["leading": [button()], "subtitle": ["Subtitle"]]) {
    $0.style = .editor
    $0.subtitle = "Subtitle"
    $0.leftBarButtonItem = pictureItem()
  },
  navigation("center", item + "centerItemGroups", width: 800, numbers: ["titleFirst": 1], ["center": [group([labelled("Center", "shared"), shared])], "trailing": [button()]]) {
    $0.style = .browser
    $0.centerItemGroups = [UIBarButtonItemGroup.fixedGroup(items: [textItem("Center"), pictureItem()])]
    $0.rightBarButtonItem = pictureItem()
  },
  navigation(nil, item + "largeTitle", height: 106, ["trailing": [button()]]) { $0.rightBarButtonItem = pictureItem() },
  navigation("subtitle", item + "largeSubtitle", height: 126, ["subtitle": ["Subtitle"]]) { $0.largeSubtitle = "Subtitle" },
]

private func toolbar(_ example: String?, _ slots: [Any], _ items: @escaping () -> [UIBarButtonItem]) -> Spec {
  Spec(kind: "toolbar", variant: nil, example: example, source: "UIToolbar.items", slots: ["content": slots],
       make: {
         let bar = UIToolbar(frame: CGRect(x: 0, y: 0, width: 390, height: 44))
         bar.items = items()
         return bar
       })
}

let toolbarSpecs: [Spec] = [
  toolbar(nil, [group([shared, shared]), ["space": true], labelled("Edit")]) {
    [pictureItem(), pictureItem(), .flexibleSpace(), textItem("Edit")]
  },
  toolbar("middle", [button()]) { [pictureItem()] },
  toolbar("mixed", [labelled("One"), group([shared, shared]), button("prominent"), button()]) {
    [textItem("One"), pictureItem(), pictureItem(), pictureItem { $0.style = .prominent }, pictureItem()]
  },
]
