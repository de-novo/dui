// Complete sample facts for inputs whose value is a structure or needs other facts of the
// element, by input or by value kind. `with` holds those other facts.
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
  "iOS/UIKit.NSParagraphStyle.tabStops": [plain([tab("natural", 28), tab("center", 120)])],
  "iOS/UIKit.NSParagraphStyle.addTabStop(_:)": [plain(tab("center", 40))],
  "iOS/UIKit.NSParagraphStyle.removeTabStop(_:)": [plain(tab("natural", 336))],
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
  "Flutter/widgets.Container.foregroundDecoration": [plain({ color: plain([0, 0, 0, 64]) })],
  "iOS/SwiftUICore.View.glassEffectUnion(id:namespace:)": [
    plain({ id: plain("play"), namespace: plain("bar") }),
  ],
};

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
  return Object.hasOwn(KINDS, kind ?? "") ? KINDS[kind](entry) : undefined;
}
