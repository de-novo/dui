// Complete sample facts for inputs whose value is a structure or needs other facts of the
// element, by input or by value kind. `with` holds those other facts.
import { openFacts } from "./open-samples.mjs";

const dp = (value) => ({ value, unit: "dp" });
const plain = (value) => ({ value });
const api = (name, args) => ({ api: name, ...(args ? { args } : {}) });
const named = (input, value, unit) => ({
  platform: input.slice(0, input.indexOf("/")),
  path: input.slice(input.indexOf("/") + 1),
  value,
  unit,
});
const ink = [0, 1, 254, 255];

const TAB = "UIKit.NSTextTab.init(textAlignment:location:options:)";
const tab = (alignment, at) =>
  api(TAB, { textAlignment: plain(api("UIKit.NSTextAlignment." + alignment)), location: dp(at) });
const triangle = "M0 0H12L6 8Z";
const vector = (input) =>
  input.replace(/(Width|Height)$/, (side) => (side === "Width" ? "Height" : "Width"));

const INPUTS = {
  "macOS/SwiftUICore._ForegroundLayerColorMatrixEffect.background": [{ value: { matrix: { value: { r1: 0.5 } }, marked: { value: false } } }],
  "macOS/SwiftUICore._ForegroundLayerColorMatrixEffect.foreground": [{ value: { matrix: { value: { r1: 0.5 } }, marked: { value: true } } }],
  "iOS/UIKit.NSParagraphStyle.tabStops": [plain([tab("natural", 28), tab("center", 120)])],
  "iOS/UIKit.NSMutableParagraphStyle.addTabStop(_:)": [plain(tab("center", 40))],
  "iOS/UIKit.NSMutableParagraphStyle.removeTabStop(_:)": [plain(tab("natural", 336))],
  "GTK/TextView.tabs": [
    plain({ positionsInPixels: true, tabs: [{ alignment: "decimal", location: 64 }] }),
  ],
  "Android/R.attr.foreground": [plain([0, 0, 0, 128])],
  "Android/R.attr.foregroundTint": [
    { value: ink, with: [named("Android/R.attr.foreground", [0, 0, 0, 128])] },
  ],
  "Android/R.attr.foregroundTintMode": [
    {
      value: "src_over",
      with: [
        named("Android/R.attr.foreground", [0, 0, 0, 128]),
        named("Android/R.attr.foregroundTint", [255, 0, 0, 128]),
      ],
    },
  ],
  "Android/R.attr.foregroundGravity": [
    {
      value: "center",
      with: [named("Android/R.attr.foreground", { drawable: "image", path: "res/drawable/a.png" })],
    },
  ],
  // Flutter 3.50.4, packages/flutter/lib/src/rendering/list_wheel_viewport.dart:168-169,193
  // and widgets/list_wheel_scroll_view.dart:604-605,640-641,1032-1033.
  // Keep the generic positive sample as a control above the SDK limit.
  "Flutter/rendering.RenderListWheelViewport.perspective": [plain(0.003), plain(1.5)],
  "Flutter/widgets.ListWheelScrollView.perspective": [plain(0.003), plain(1.5)],
  "Flutter/widgets.ListWheelViewport.perspective": [plain(0.003), plain(1.5)],
  "Flutter/widgets.Container.foregroundDecoration": [plain({ color: plain([0, 0, 0, 64]) })],
  "iOS/SwiftUICore.View.glassEffectUnion(id:namespace:)": [
    plain({ id: plain("play"), namespace: plain("bar") }),
  ],
};
const ltr = (value) => [{ value, direction: "ltr" }];
const point = { x: 0, y: 1 };
const offset = { dx: 8, dy: 4 };
Object.assign(INPUTS, {
  "Android/R.attr.keyPreviewOffset": [dp(-12)],
  "Android/R.attr.dropDownVerticalOffset": [dp(4)],
  "Android/R.attr.dropDownHorizontalOffset": [dp(8)],
  "Flutter/rendering.RenderFollowerLayer.leaderAnchor": [plain(point)],
  "Flutter/rendering.RenderFollowerLayer.followerAnchor": [plain(point)],
  "Flutter/rendering.RenderFollowerLayer.offset": [plain(offset)],
  "Flutter/rendering.RenderFollowerLayer.showWhenUnlinked": [plain(false)],
  "Flutter/rendering.FollowerLayer.linkedOffset": [plain(offset)],
  "Flutter/rendering.FollowerLayer.unlinkedOffset": [plain(offset)],
  "Flutter/material.PopupMenuButton.offset": ltr(offset),
  "Flutter/material.MenuStyle.alignment": ltr({ start: 1, y: -1 }),
  "Flutter/material.MenuAnchor.alignmentOffset": ltr(offset),
  "Flutter/material.SubmenuButton.alignmentOffset": ltr(offset),
  "Flutter/material.MenuAnchor.reservedPadding": [plain({ left: 8, top: 8, right: 8, bottom: 8 })],
  "Flutter/material.Badge.alignment": ltr({ start: 1, y: -1 }),
  "Flutter/material.Badge.offset": ltr(offset),
  "Flutter/material.Tooltip.verticalOffset": [plain(24)],
  "Compose/androidx.compose.material3.ExposedDropdownMenuBoxScope.exposedDropdownSize": [
    plain({ matchAnchorWidth: plain(true) }),
  ],
});

Object.assign(INPUTS, {
  "iOS/UIKit.UIView.setContentHuggingPriority(_:for:)": [plain({ priority: plain(251), axis: plain("horizontal") })],
  "iOS/UIKit.UIView.setContentCompressionResistancePriority(_:for:)": [plain({ priority: plain(749), axis: plain("vertical") })],
});

const KINDS = {
  presence: () => [plain("Component")],
  pathOutline: () => [plain({ data: triangle, fillType: "nonzero" })],
  composeForeground: () => [plain(ink)],
  safeAreaRegions: () => [plain(["container"])],
  extendedEdges: () => [plain(["top", "bottom"])],
  vectorViewport: ({ input }) => [{ value: 24, with: [named(vector(input), 24)] }],
};

/** The sample facts of one entry, or nothing for an entry the other tables cover. */
export function moreFacts(entry) {
  if (Object.hasOwn(INPUTS, entry.input)) return structuredClone(INPUTS[entry.input]);
  const kind = entry.kind ?? entry.writes?.[0]?.kind;
  return Object.hasOwn(KINDS, kind ?? "") ? KINDS[kind](entry) : openFacts(entry);
}
