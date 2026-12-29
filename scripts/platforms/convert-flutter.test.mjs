// Inputs of Flutter, GTK, Qt, WinUI, React Native and GPUI. Each expected value comes from
// the reference or source that the comment or the registry's `source` names.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { nativeAliases, nativeBundles, nativeGaps } from "../../adapters/native-map/inputs.mts";
import { convertElement } from "../../adapters/native-map/offline-styles.mts";

const read = (path) => JSON.parse(readFileSync(new URL("../../" + path, import.meta.url), "utf8"));
const registry = read("rules/input/native.v1.json");
const FILES = ["flutter", "desktop", "react-native"].map((name) =>
  read("rules/input/native-inputs/" + name + ".v1.json"),
);
const from = { syntax: "inline", text: "sample", location: { file: "a", line: 1, column: 1, start: 0, end: 6 } };
const RED = [255, 0, 0, 255];
const WHITE = [255, 255, 255, 255];
const dp = (value) => ({ value, unit: "dp" });
const length = (value, unit) => ({ kind: "length", value, unit });
const word = (value) => ({ kind: "keyword", value });
const number = (value) => ({ kind: "number", value });

// `facts` are [path, value, unit, more]. An unordered source has no declaration order.
const convert = (platform, facts, options) =>
  convertElement(
    facts.map(([path, value, unit, more]) => ({ platform, path, value, ...(unit ? { unit } : {}), from, ...more })),
    undefined,
    options,
  );
const styles = ({ style = [] }) => Object.fromEntries(style.map(({ property, value }) => [property, value]));
function resolved(platform, facts, options) {
  const result = convert(platform, facts, options);
  assert.deepEqual(result.unresolvedStyle ?? [], [], platform + " " + JSON.stringify(facts));
  return styles(result);
}
function open(platform, facts, options) {
  const result = convert(platform, facts, options);
  assert.ok(result.unresolvedStyle?.length, platform + " " + JSON.stringify(facts));
  return styles(result);
}
const unordered = { unordered: true };

test("an input that repeats another one gives the same style", () => {
  const samples = new Map();
  for (const sample of read("fixtures/native-styles/samples.json"))
    samples.set(sample.input, [...(samples.get(sample.input) ?? []), sample]);
  const entries = new Map(registry.entries.map((entry) => [entry.input, entry]));
  let compared = 0;
  for (const { platform, aliases = [] } of FILES.flatMap((file) => file.platforms))
    for (const { as, on, state, inputs } of aliases) {
      const entry = entries.get(platform + "/" + as);
      assert.ok(entry, platform + "/" + as);
      for (const { value, unit, with: others = [], parent } of samples.get(entry.input) ?? []) {
        const run = (path) => {
          const fact = [path, value, unit, { direction: "ltr", ...(parent ? { parent } : {}) }];
          const facts = [...others.map(([input, v]) => [input.slice(platform.length + 1), v]), fact];
          // The other facts belong to the part and state the input reaches.
          const outer = [entry.on, state].some(Boolean) || on;
          return outer && others.length ? undefined : convert(platform, facts);
        };
        const expected = run(as);
        if (!expected) continue;
        const target = [on, entry.on].filter(Boolean).join("/") || undefined;
        const defining = entry.on ? expected.parts?.[0] : expected;
        for (const path of inputs) {
          const actual = run(path);
          // The `selection` part is the element's highlight style ([`foldSelection`]).
          const part =
            target === "selectedText"
              ? {
                  on: target,
                  state,
                  style: actual.style.map(({ when: { highlight: _highlight, ...when } = {}, ...item }) =>
                    Object.keys(when).length ? { ...item, when } : item,
                  ),
                }
              : target || state
                ? actual.parts?.[0]
                : actual;
          assert.equal(part?.on, target, platform + "/" + path);
          assert.equal(part?.state, state, platform + "/" + path);
          assert.deepEqual(part.style, defining.style, platform + "/" + path);
          compared += 1;
        }
      }
    }
  assert.ok(compared > 1500, String(compared));
});

test("every assessed gap has one documented reason and every group one source", () => {
  for (const file of FILES)
    for (const { platform, source, unconverted, bundles = [] } of file.platforms) {
      assert.match(source.reference, /^https:\/\//);
      for (const { reason, inputs } of unconverted)
        for (const path of inputs) {
          assert.ok(registry.reasons[reason], path + " " + reason);
          assert.equal(nativeGaps.get(platform + "/" + path).reason, reason);
        }
      for (const { of: type } of bundles) {
        const inputs = [...registry.entries.map((entry) => entry.input), ...nativeAliases.keys(), ...nativeBundles.keys()];
        assert.ok(inputs.some((input) => input.startsWith(platform + "/" + type + ".")), platform + "/" + type);
      }
    }
});

test("a theme object reaches the part and state it styles", () => {
  const theme = { textStyle: { value: { fontSize: dp(17) } } };
  const [text] = convert("Flutter", [["cupertino.CupertinoThemeData.textTheme", theme]]).parts;
  assert.equal(text.on, "Text");
  assert.deepEqual(styles(text), { fontSize: length(17, "dp") });
  const [focused] = convert("Flutter", [["cupertino.CupertinoCheckbox.focusColor", RED]]).parts;
  assert.equal(focused.state, "focused");
  assert.equal(styles(focused).outlineColor.value, "#ff0000ff");
  // GtkCellRendererText paints its background behind the text of the cell.
  const [cell] = convert("GTK", [["CellRendererText.background-rgba", RED]]).parts;
  assert.equal(cell.on, "text");
  assert.equal(styles(cell).background.value, "#ff0000ff");
  assert.deepEqual(resolved("GPUI", [["Style.text", { font_weight: { value: 700 } }]]), { fontWeight: number(700) });
});

test("sides follow the text direction, or stay open without it", () => {
  assert.deepEqual(resolved("Flutter", [["widgets.PositionedDirectional.start", 8, "dp", { direction: "rtl" }]]), {
    position: word("absolute"),
    right: length(8, "dp"),
  });
  assert.deepEqual(open("Flutter", [["widgets.PositionedDirectional.start", 8, "dp"]]), {});
  const left = (direction) => resolved("GTK", [["Gtk.padding-left", 4, "px", { direction }]]);
  assert.deepEqual(left("ltr"), { paddingStart: length(4, "px") });
  assert.deepEqual(left("rtl"), { paddingEnd: length(4, "px") });
});

test("React Native left is the start side unless swapping is off", () => {
  // I18nManager.doLeftAndRightSwapInRTL is on by default.
  const left = (more) => resolved("ReactNative", [["ViewStyle.left", 3, "dp", more]], unordered);
  assert.deepEqual(left({ direction: "ltr" }), { left: length(3, "dp") });
  assert.deepEqual(left({ direction: "rtl" }), { right: length(3, "dp") });
  assert.deepEqual(left({ direction: "rtl", swapSides: false }), { left: length(3, "dp") });
  // The model keeps margins by logical side, so they need no direction.
  assert.deepEqual(resolved("ReactNative", [["ViewStyle.marginLeft", 3, "dp"]], unordered), {
    marginStart: length(3, "dp"),
  });
  // Yoga reads the edge first, then the axis, then all edges.
  const { style } = convert("ReactNative", [["ViewStyle.marginTop", 1, "dp"], ["ViewStyle.margin", 9, "dp"]], unordered);
  assert.deepEqual(styles({ style }).marginTop, length(1, "dp"));
});

test("React Native flex sets three properties as Yoga does", () => {
  // yoga/node/Node.cpp: a positive flex grows from a zero basis, a negative one shrinks.
  const grow = resolved("ReactNative", [["ViewStyle.flex", 2]], unordered);
  assert.deepEqual([grow.grow, grow.shrink, grow.flexBasis], [number(2), number(0), length(0, "dp")]);
  const shrink = resolved("ReactNative", [["ViewStyle.flex", -1]], unordered);
  assert.deepEqual([shrink.grow, shrink.shrink, shrink.flexBasis], [number(0), number(1), word("auto")]);
  const own = resolved("ReactNative", [["ViewStyle.flexShrink", 1], ["ViewStyle.flex", 2]], unordered);
  assert.deepEqual(own.shrink, number(1));
});

test("React Native iOS shadows need an opaque background to be a box shadow", () => {
  const shadow = [
    ["ViewStyle.shadowColor", [0, 0, 0, 255]],
    ["ViewStyle.shadowOffset", { width: dp(0), height: dp(2) }],
    ["ViewStyle.shadowOpacity", 0.25],
    ["ViewStyle.shadowRadius", 4, "dp"],
  ];
  const drawn = resolved("ReactNative", [...shadow, ["ViewStyle.backgroundColor", WHITE]], unordered);
  // The CALayer radius is a standard deviation, half of the CSS blur.
  assert.deepEqual(drawn.boxShadow, word("0px 2px 8px 0px #00000040"));
  assert.equal(open("ReactNative", shadow, unordered).boxShadow, undefined);
});

test("the parent decides what a child alignment or coordinate means", () => {
  const halign = (parent) => resolved("GTK", [["Widget.halign", "center", undefined, { parent }]]);
  assert.deepEqual(halign("vertical"), { alignSelf: word("center") });
  assert.deepEqual(halign("grid"), { justifySelf: word("center") });
  assert.deepEqual(open("GTK", [["Widget.halign", "center"]]), {});
  // A Qt Row or Column sets the coordinate itself; elsewhere it places the item.
  assert.deepEqual(resolved("Qt", [["Item.x", 5, "dp", { parent: "free" }]]), {
    position: word("absolute"),
    left: length(5, "dp"),
  });
  assert.deepEqual(open("Qt", [["Item.x", 5, "dp"]]), {});
});

test("another input of the element selects what an input writes", () => {
  const count = "rendering.SliverGridDelegateWithFixedCrossAxisCount.crossAxisCount";
  const tracks = (axis) => resolved("Flutter", [["widgets.ScrollView.scrollDirection", axis], [count, 2]]);
  assert.ok(tracks("vertical").gridTemplateColumns && !tracks("vertical").gridTemplateRows);
  assert.ok(tracks("horizontal").gridTemplateRows && !tracks("horizontal").gridTemplateColumns);
  const flex = resolved("Flutter", [["widgets.Flex.verticalDirection", "up"], ["widgets.Flex.direction", "vertical"]]);
  assert.deepEqual(flex.direction, word("column-reverse"));
  // GtkEntry draws the invisible character only while `visibility` is off.
  assert.deepEqual(resolved("GTK", [["Entry.invisible-char", "*"], ["Entry.visibility", false]]).textMask, word("\"*\""));
  assert.equal(resolved("GTK", [["Entry.invisible-char", "*"]]).textMask, undefined);
});

test("a Material surface tint blends into the surface color, whatever the order", () => {
  // ElevationOverlay.applySurfaceTint: opacity (4.5 ln(elevation + 1) + 2) / 100, here 8.24%.
  const facts = [
    ["material.Material.surfaceTintColor", [0, 0, 255, 255]],
    ["material.Material.color", WHITE],
    ["material.Material.elevation", 3, "dp"],
  ];
  assert.equal(resolved("Flutter", facts).background.value, "#ebebffff");
  assert.equal(resolved("Flutter", facts.toReversed()).background.value, "#ebebffff");
  assert.equal(open("Flutter", facts.slice(0, 1)).background, undefined);
});

test("an elevation names the light that casts its shadow, unless that light is unknown", () => {
  assert.deepEqual(resolved("Flutter", [["material.Material.elevation", 3, "dp"]]).elevationLight, word("overhead"));
  assert.deepEqual(resolved("ReactNative", [["ViewStyle.elevation", 3, "dp"]], unordered).elevationLight, word("window"));
  const winui = [["UIElement.Shadow", "ThemeShadow"], ["UIElement.Translation", { x: 0, y: 0, z: 32 }]];
  assert.equal(resolved("WinUI", winui).elevationLight, undefined);
});

test("a circle takes the rounded corners of a square box only", () => {
  const box = (width, height) => [
    ["widgets.SizedBox.width", width, "dp"],
    ["widgets.SizedBox.height", height, "dp"],
    ["painting.BoxDecoration.shape", "circle"],
  ];
  assert.deepEqual(resolved("Flutter", box(40, 40)).borderTopLeftRadius, length(50, "percent"));
  assert.equal(open("Flutter", box(40, 20)).borderTopLeftRadius, undefined);
});

test("shadow lists keep their paint order and blur unit", () => {
  const layers = [
    { x: 0, y: 1, blur: 2, spread: 0, color: RED },
    { x: 0, y: 3, blur: 4, spread: 1, color: [0, 0, 0, 255] },
  ];
  // GPUI and Flutter paint a later shadow over an earlier one, CSS the other way round.
  // The GPUI blur is the standard deviation.
  assert.deepEqual(
    resolved("GPUI", [["Style.box_shadow", layers]]).boxShadow,
    word("0px 3px 8px 1px #000000ff, 0px 1px 4px 0px #ff0000ff"),
  );
  // Shadow.convertRadiusToSigma: radius * 0.57735 + 0.5.
  assert.deepEqual(
    resolved("Flutter", [["painting.ShapeDecoration.shadows", layers.slice(0, 1)]]).boxShadow,
    word("0px 1px 3.3094px 0px #ff0000ff"),
  );
  assert.deepEqual(
    resolved("ReactNative", [["ViewStyle.boxShadow", layers.slice(0, 1)]], unordered).boxShadow,
    word("0px 1px 2px 0px #ff0000ff"),
  );
});

test("font axes and features of several inputs form one value", () => {
  assert.deepEqual(resolved("Flutter", [["widgets.Icon.fill", 1], ["widgets.Icon.grade", 200]]).fontVariationAxes.axes, [
    { tag: "FILL", value: 1, origin: "explicit" },
    { tag: "GRAD", value: 200, origin: "explicit" },
  ]);
  // CSS Fonts 4 section 2.3 gives the percentage of each stretch keyword.
  assert.deepEqual(resolved("GTK", [["Gtk.font-stretch", "condensed"]]).fontVariationAxes.axes[0].value, 75);
  assert.deepEqual(resolved("ReactNative", [["TextStyle.fontVariant", ["tabular-nums"]]], unordered).fontFeatures.settings, [
    { tag: "tnum", value: 1 },
  ]);
  open("GTK", [["Gtk.font-stretch", "narrow"]]);
});

test("separate decoration switches draw one set of lines", () => {
  const both = resolved("GTK", [["TextTag.underline", "single"], ["TextTag.strikethrough", true]]);
  assert.deepEqual(both.textDecorationLine, word("underline line-through"));
  assert.deepEqual(resolved("GPUI", [["TextStyle.underline", { thickness: { value: 1, unit: "px" }, color: RED, wavy: true }]]), {
    textDecorationLine: word("underline"),
    textDecorationStyle: word("wavy"),
    textDecorationColor: { kind: "color", value: "#ff0000ff" },
    textDecorationThickness: length(1, "px"),
  });
});

test("filters keep their order, and only matrices that are filter functions convert", () => {
  const filter = (value) => resolved("Flutter", [["widgets.ColorFiltered.colorFilter", value]]).filter.operations;
  // The `invert` matrix of the ColorFilter.matrix documentation, and ColorFilter.saturation(0).
  const invert = [-1, 0, 0, 0, 255, 0, -1, 0, 0, 255, 0, 0, -1, 0, 255, 0, 0, 0, 1, 0];
  const gray = [0.2126, 0.7152, 0.0722, 0, 0];
  assert.deepEqual(filter({ matrix: invert }), [{ kind: "invert", amount: 1 }]);
  assert.deepEqual(filter({ matrix: [...gray, ...gray, ...gray, 0, 0, 0, 1, 0] }), [{ kind: "saturate", amount: 0 }]);
  assert.deepEqual(filter({ matrix: [2, 0, 0, 0, 0, 0, 2, 0, 0, 0, 0, 0, 2, 0, 0, 0, 0, 0, 1, 0] }), [
    { kind: "brightness", amount: 2 },
  ]);
  const swapped = [0, 1, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 1, 0];
  assert.equal(open("Flutter", [["widgets.ColorFiltered.colorFilter", { matrix: swapped }]]).filter, undefined);
  // An engine blur without a tile mode samples transparent pixels outside, other modes do not.
  assert.deepEqual(filter({ sigmaX: 3, sigmaY: 3 }), [{ kind: "blur", radius: { value: 3, unit: "dp" } }]);
  open("Flutter", [["widgets.ImageFiltered.imageFilter", { sigmaX: 3, sigmaY: 3, tileMode: "mirror" }]]);
  open("Flutter", [["widgets.ImageFiltered.imageFilter", { sigmaX: 3, sigmaY: 1 }]]);
  assert.deepEqual(resolved("ReactNative", [["ViewStyle.filter", [{ brightness: 0.5 }, { hueRotate: { value: 90, unit: "deg" } }]]], unordered), {
    filter: { kind: "filters", operations: [{ kind: "brightness", amount: 0.5 }, { kind: "hueRotate", degrees: 90 }] },
  });
});

test("a GTK icon casts its shadow before its filter applies", () => {
  const px = (value) => ({ value, unit: "px" });
  const shadow = { x: px(0), y: px(1), blur: px(2), color: RED };
  const facts = [["Gtk.-gtk-icon-filter", [{ opacity: 0.5 }]], ["Gtk.-gtk-icon-shadow", [shadow]]];
  const [icon] = convert("GTK", facts).parts;
  assert.equal(icon.on, "icon");
  assert.deepEqual(styles(icon).filter.operations.map(({ kind }) => kind), ["dropShadow", "opacity"]);
  const [two] = convert("GTK", [["Gtk.-gtk-icon-shadow", [shadow, shadow]]]).parts;
  assert.deepEqual(two.style, []);
});

test("the GTK border image longhands form one value", () => {
  const gradient = { angle: 90, stops: [{ color: RED }, { color: WHITE }] };
  const sides = (value) => ({ top: value, right: value, bottom: value, left: value });
  const facts = [["Gtk.border-image-source", gradient], ["Gtk.border-image-slice", { ...sides(30), fill: true }]];
  const { borderImage } = resolved("GTK", facts);
  assert.equal(borderImage.source.kind, "linearGradient");
  assert.deepEqual([borderImage.slice, borderImage.fill, borderImage.width, borderImage.outset, borderImage.repeat], [
    sides(30), true, sides(1), sides(0), { x: "stretch", y: "stretch" },
  ]);
  assert.deepEqual(resolved("GTK", [["Gtk.border-image-source", "none"]]).borderImage, word("none"));
  open("GTK", [["Gtk.border-image-source", gradient], ["Gtk.border-image-slice", sides(-1)]]);
});

test("GTK background lists fill one list of layers", () => {
  const { fillLayers, backgroundClip } = resolved("GTK", [
    ["Gtk.background-image", [{ color: RED }, { color: WHITE }]],
    ["Gtk.background-repeat", ["no-repeat"]],
    ["Gtk.background-clip", ["padding-box", "content-box"]],
  ]);
  assert.deepEqual(
    fillLayers.layers.map(({ repeat, clip }) => [repeat.x, clip]),
    [["noRepeat", "paddingBox"], ["noRepeat", "contentBox"]],
  );
  // The color lies under the last layer and takes its box (CSS Backgrounds 3 section 3.7).
  assert.deepEqual(backgroundClip, word("content-box"));
});

test("Pango units become pixels", () => {
  // 1024 Pango units are one point; GTK draws points at 96 dpi.
  assert.deepEqual(resolved("GTK", [["TextTag.size", 9 * 1024]]).fontSize, length(12, "px"));
});

test("Qt anchors with margins place an item, and transforms apply the first one innermost", () => {
  const facts = [
    ["Item.anchors.leftMargin", 2, "dp"],
    ["Item.anchors.fill", "parent"],
    ["Item.anchors.margins", 8, "dp"],
  ];
  const placed = resolved("Qt", facts, unordered);
  assert.deepEqual([placed.top, placed.right, placed.bottom, placed.left], [8, 8, 8, 2].map((v) => length(v, "dp")));
  assert.deepEqual(placed.position, word("absolute"));
  const { transform } = resolved("Qt", [["Item.transform", [{ type: "Rotation", angle: 90 }, { type: "Translate", x: 10, y: 0 }]]]);
  assert.deepEqual(transform.operations[0], { rotate: { degrees: 90 } });
  assert.deepEqual(Object.keys(transform.operations[1]), ["translate"]);
});

test("WinUI transforms keep the pivot that the reference states", () => {
  // RenderTransform turns about the top left; so does Rotation unless CenterPoint moves it.
  const old = resolved("WinUI", [["UIElement.RenderTransform", { type: "RotateTransform", Angle: 90 }]]);
  assert.deepEqual(old.transformOriginX, length(0, "px"));
  assert.deepEqual(old.transform.operations, [{ rotate: { degrees: 90 } }]);
  const facade = resolved("WinUI", [
    ["UIElement.Translation", { x: 1, y: 2, z: 0 }],
    ["UIElement.Rotation", 45],
    ["UIElement.CenterPoint", { x: 5, y: 5, z: 0 }],
  ]);
  assert.deepEqual(facade.transform.operations.map((o) => Object.keys(o)[0]), ["translate", "rotate", "translate", "translate"]);
  // The order of a rotation and an uneven scale is not documented.
  open("WinUI", [["UIElement.Rotation", 45], ["UIElement.Scale", { x: 2, y: 1, z: 1 }]]);
  // A ThemeShadow is as deep as the element is raised.
  assert.deepEqual(
    resolved("WinUI", [["UIElement.Shadow", "ThemeShadow"], ["UIElement.Translation", { x: 0, y: 0, z: 32 }]]).elevation,
    length(32, "dp"),
  );
  assert.deepEqual(resolved("WinUI", [["UIElement.OpacityProperty", 0.5]]), { opacity: number(0.5) });
});

test("web properties without a conversion are those Chrome does not support", () => {
  const { properties } = read("rules/browser-chromium-support.v1.json");
  const known = new Set(Array.isArray(properties) ? properties.map((p) => p.name ?? p) : Object.keys(properties));
  const corners = ["corner", "corner-top", "corner-top-left", "corner-start-start", "corner-block-end", "corner-inline-start"];
  for (const name of corners) assert.ok(known.has(name), name);
  for (const name of ["fit-tolerance", "line-clamp", "mask-border", "hanging-punctuation", "line-grid", "wrap-inside"])
    assert.ok(!known.has(name), name);
});

test("the text cursor and the highlight of selected text convert", () => {
  // Flutter TextField: cursorWidth 2, cursorRadius, BoxHeightStyle and BoxWidthStyle.
  const radius = { x: dp(1), y: dp(1) };
  assert.deepEqual(
    resolved("Flutter", [
      ["widgets.EditableText.cursorColor", RED],
      ["cupertino.CupertinoTextField.cursorWidth", 2, "dp"],
      ["material.TextField.cursorHeight", 18, "dp"],
      ["material.TextField.cursorRadius", radius],
      ["material.TextField.selectionHeightStyle", "includeLineSpacingTop"],
      ["material.TextField.selectionWidthStyle", "max"],
    ]),
    {
      caretColor: { kind: "color", value: "#ff0000ff" },
      caretWidth: length(2, "dp"),
      caretHeight: length(18, "dp"),
      caretCornerRadius: length(1, "dp"),
      selectionHighlightHeight: word("line-from-top"),
      selectionHighlightWidth: word("widest-line"),
    },
  );
  const [error] = convert("Flutter", [["material.TextField.cursorErrorColor", RED]]).parts;
  assert.equal(error.state, "error");
  assert.equal(styles(error).caretColor.value, "#ff0000ff");
});

test("the colour of selected text is a highlight style of the element's own text", () => {
  // `Text.selectionColor` and `TextSelectionThemeData.selectionColor`: the highlight of
  // selected text, `::selection { background }` in the model.
  const result = convert("Flutter", [["widgets.Text.selectionColor", RED]]);
  assert.equal(result.parts, undefined);
  assert.deepEqual(
    result.style.map(({ property, value, when }) => [property, value, when]),
    [["background", { kind: "color", value: "#ff0000ff" }, { highlight: "selection" }]],
  );
});

test("the tick marks of a macOS slider convert with their side", () => {
  // NSSlider.TickMarkPosition: above and leading are the sides before the track.
  const slider = (position) =>
    resolved("macOS", [
      ["AppKit.NSSlider.numberOfTickMarks", 5],
      ["AppKit.NSSliderCell.tickMarkPosition", position],
    ]);
  assert.deepEqual(slider("above"), { tickMarks: number(5), tickMarkSide: word("before") });
  assert.deepEqual(slider("trailing"), { tickMarks: number(5), tickMarkSide: word("after") });
});

test("Flutter wheels, magnifiers, slider marks, image scales and anchored menus follow api.flutter.dev", () => {
  // ListWheelScrollView.diameterRatio: "A ratio between the diameter of the cylinder and the
  // viewport's size in the main axis"; magnification is "the zoomed-in rate of the magnifier,
  // if it is used".
  const W = "widgets.ListWheelScrollView.";
  assert.deepEqual(resolved("Flutter", [[W + "diameterRatio", 1.5]]), { wheelCurvature: number(1.5) });
  // offAxisFraction: "How much the wheel is horizontally off-center, as a fraction of its
  // width"; squeeze: "The angular compactness of the children on the wheel".
  const seen = [[W + "offAxisFraction", -0.3], [W + "squeeze", 1.25], [W + "perspective", 0.002]];
  assert.deepEqual(resolved("Flutter", seen), {
    wheelOffAxis: number(-0.3),
    wheelCompactness: number(1.25),
    wheelPerspective: number(0.002),
  });
  assert.deepEqual(resolved("Flutter", [[W + "useMagnifier", true], [W + "magnification", 1.4]]), {
    lensMagnification: number(1.4),
  });
  assert.deepEqual(resolved("Flutter", [[W + "useMagnifier", false]]), { lensMagnification: number(1) });
  open("Flutter", [[W + "magnification", 1.4]]);
  assert.deepEqual(resolved("Flutter", [["widgets.RawMagnifier.magnificationScale", 2]]), { lensMagnification: number(2) });
  // Slider.divisions: "the number of discrete intervals", so its marks are one more.
  assert.deepEqual(resolved("Flutter", [["material.Slider.divisions", 5]]), { tickMarks: number(6) });
  open("Flutter", [["material.Slider.divisions", 0]]);
  // RawImage.scale: "the linear scale factor for drawing this image at its intended size".
  assert.deepEqual(resolved("Flutter", [["painting.NetworkImage.scale", 2]]), { imageResolution: number(2) });
  // Tooltip.preferBelow, OptionsViewOpenDirection and PopupMenuPosition name the side.
  assert.deepEqual(resolved("Flutter", [["material.Tooltip.preferBelow", false]]), { anchorPlacement: word("top") });
  for (const [direction, side] of [["up", "top"], ["down", "bottom"], ["mostSpace", "auto"]])
    assert.deepEqual(resolved("Flutter", [["material.Autocomplete.optionsViewOpenDirection", direction]]), {
      anchorPlacement: word(side),
    });
  assert.deepEqual(resolved("Flutter", [["material.PopupMenuButton.position", "over"]]), { anchorPlacement: word("over") });
  assert.deepEqual(resolved("Flutter", [["material.Scrollbar.scrollbarOrientation", "left"]]), {
    scrollbarPlacement: word("left"),
  });
  // TextField.showCursor: "Whether to show cursor"; a hidden caret draws nothing.
  const caret = [["material.TextField.cursorColor", RED], ["material.TextField.showCursor", false]];
  assert.deepEqual(resolved("Flutter", caret, unordered), { caretColor: { kind: "color", value: "#00000000" } });
  assert.deepEqual(resolved("Flutter", [["material.TextField.showCursor", true]]), {});
});

test("GTK popovers, menu buttons and carets follow the GTK 4 reference", () => {
  // GtkPopover:position is "how to place the popover, relative to its parent"; a
  // GtkMenuButton direction NONE "will behave as if you passed GTK_ARROW_DOWN".
  assert.deepEqual(resolved("GTK", [["Popover.position", "left"]]).anchorPlacement, word("left"));
  assert.deepEqual(resolved("GTK", [["MenuButton.direction", "up"]]).anchorPlacement, word("top"));
  assert.deepEqual(resolved("GTK", [["MenuButton.direction", "none"]]).anchorPlacement, word("bottom"));
  assert.deepEqual(resolved("GTK", [["Gtk.caret-color", RED]]).caretColor, { kind: "color", value: "#ff0000ff" });
  open("GTK", [["Gtk.-gtk-secondary-caret-color", RED]]);
});

test("a padded tap target is the minimum interactive size, not the button's own size", () => {
  // api.flutter.dev MaterialTapTargetSize: padded grows the button's frame to 48 by 48 and
  // centers the button in it; shrinkWrap adds nothing.
  const target = (value) => resolved("Flutter", [["material.ButtonStyle.tapTargetSize", value]]);
  assert.deepEqual(target("padded"), { minInteractiveSize: length(48, "dp") });
  assert.deepEqual(target("shrinkWrap"), { minInteractiveSize: length(0, "dp") });
});

test("a strut style is the line strut, with the defaults StrutStyle documents", () => {
  const strut = (args, path = "widgets.Text.strutStyle") => [path, args];
  // "Strut is defined independently from any text content or TextStyles": a field left out
  // takes the platform's default family, 14 logical pixels, w400 and normal.
  assert.deepEqual(resolved("Flutter", [strut({ forceStrutHeight: { value: true } })]), {
    fontMetricsRounding: word("line-from-bottom"),
    lineStrutFontFamily: word("system-ui"),
    lineStrutFontSize: length(14, "dp"),
    lineStrutFontWeight: number(400),
    lineStrutFontStyle: word("normal"),
    lineStrutLineHeight: word("normal"),
    lineStrutLeading: word("font"),
    lineStrutMode: word("exact"),
  });
  const given = resolved("Flutter", [
    strut(
      {
        fontFamily: { value: "Roboto" },
        fontSize: dp(20),
        fontStyle: { value: "italic" },
        fontWeight: { value: 700 },
        height: { value: 1.5 },
        leading: { value: 0 },
        leadingDistribution: { value: "even" },
      },
      "widgets.RichText.strutStyle",
    ),
  ]);
  assert.deepEqual(given.lineStrutFontFamily, word('"Roboto"'));
  assert.deepEqual(given.lineStrutFontSize, length(20, "dp"));
  assert.deepEqual(given.lineStrutFontStyle, word("italic"));
  assert.deepEqual(given.lineStrutFontWeight, number(700));
  assert.deepEqual(given.lineStrutLineHeight, number(1.5));
  assert.deepEqual(given.lineStrutLeading, number(0));
  assert.deepEqual(given.lineStrutLeadingDistribution, number(0.5));
  assert.deepEqual(given.lineStrutMode, word("minimum"));
  // A height with a null leadingDistribution defers to the paragraph's text height behavior.
  open("Flutter", [strut({ height: { value: 1.5 } })]);
  // The first installed family of a fallback list needs the installed fonts.
  open("Flutter", [strut({ fontFamilyFallback: { value: ["A", "B"] } })]);
});

test("a decoration image is a picture over the gradient of its box", () => {
  const place = (x, y) => ({ x: { alignment: x }, y: { alignment: y } });
  const paint = { kind: "image", reference: { kind: "project", path: "assets/sea.png" } };
  const once = { x: "noRepeat", y: "noRepeat" };
  const plain = { paint, size: { kind: "scaleDown" }, position: place(0.5, 0.5), repeat: once };
  const picture = (members, more = [], fact = {}) =>
    resolved("Flutter", [
      ["painting.BoxDecoration.image", { image: { value: { path: "assets/sea.png" } }, ...members }, undefined, fact],
      ...more,
    ]).fillLayers.layers;
  assert.deepEqual(picture({}), [plain]);
  assert.deepEqual(picture({ scale: { value: 2 }, fit: { value: "cover" }, repeat: { value: "repeatX" } }), [
    { ...plain, size: { kind: "cover" }, repeat: { x: "repeat", y: "noRepeat" }, resolution: 2 },
  ]);
  const start = { alignment: { value: { start: -1, y: 1 } } };
  assert.deepEqual(picture(start, [], { direction: "rtl" })[0].position, place(1, 1));
  const gradient = { colors: [RED, WHITE], begin: { x: 0, y: -1 }, end: { x: 0, y: 1 } };
  const both = picture({}, [["painting.BoxDecoration.gradient", gradient]]);
  assert.deepEqual([both.length, both[0].paint.kind, both[1]], [2, "linearGradient", plain]);

  // The opacity comes before the color filter and the inversion after it.
  const filter = (members) => picture(members)[0].filter;
  const tint = (blendMode) => ({ colorFilter: { value: { color: [255, 0, 0, 51], blendMode } } });
  const matrix = (values) => ({ kind: "colorMatrix", values });
  const inversion = matrix([-1, 0, 0, 1, 0, 0, -1, 0, 1, 0, 0, 0, -1, 1, 0, 1, 1, 1, 1, 0]);
  const over = matrix([0.8, 0, 0, 0, 0.2, 0, 0.8, 0, 0, 0, 0, 0, 0.8, 0, 0, 0, 0, 0, 1, 0]);
  assert.deepEqual(filter({ opacity: { value: 0.5 }, invertColors: { value: true }, ...tint("srcATop") }), [
    { kind: "opacity", amount: 0.5 },
    over,
    inversion,
  ]);
  assert.deepEqual(filter(tint("srcIn")), [matrix([0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0.2, 0])]);
  const image = { value: { path: "assets/sea.png" } };
  // `multiply` leaves the color where the picture is clear, which no matrix does.
  open("Flutter", [["painting.BoxDecoration.image", { image, ...tint("multiply") }]]);
  open("Flutter", [["painting.BoxDecoration.image", { fit: { value: "cover" } }]]);
});

test("a Flutter height keeps its factor and rounds only the completed line", () => {
  const height = ["painting.TextStyle.height", 1.6];
  const leading = ["painting.TextStyle.leadingDistribution", "even"];
  const expected = { lineHeight: number(1.6), fontMetricsRounding: word("line-from-bottom"), leadingDistribution: number(0.5) };
  assert.deepEqual(resolved("Flutter", [height, leading], unordered), expected);
  assert.deepEqual(open("Flutter", [height]), {});
  const style = { height: { value: 1.6 }, leadingDistribution: { value: "even" } };
  for (const path of ["widgets.Text.style", "widgets.DefaultTextStyle.style"]) {
    assert.deepEqual(resolved("Flutter", [[path, style]]), expected);
    assert.equal(resolved("Flutter", [[path, { fontSize: dp(14) }]]).fontMetricsRounding, undefined);
  }
  assert.deepEqual(open("Flutter", [["widgets.Text.style", { height: style.height }]]), {});
  assert.deepEqual(resolved("Flutter", [["widgets.DefaultTextStyle.style", { height: style.height }]]), {
    ...expected,
    leadingDistribution: word("proportional"),
  });
});

test("a resolved multi-word strut family keeps its own style and weight", () => {
  const strut = (name) => ["widgets.Text.strutStyle", {
    fontFamily: { value: name },
    fontWeight: { value: 700 },
    fontStyle: { value: "italic" },
  }];
  const style = resolved("Flutter", [strut("Dui Strut")]);
  assert.deepEqual(style.lineStrutFontFamily, word('"Dui Strut"'));
  assert.deepEqual(style.lineStrutFontWeight, number(700));
  assert.deepEqual(style.lineStrutFontStyle, word("italic"));
  for (const name of ["O'Brien Sans", "Noto Sans (CJK)", "Mono-2.0", "思源 黑體"])
    assert.deepEqual(resolved("Flutter", [strut(name)]).lineStrutFontFamily, word(`"${name}"`));
  for (const name of ["", " A", "A ", "A\nB", "A\tB", "?font", "@font/name", 'A"B', "A,B", "A\\B", "漢".repeat(85)]) {
    assert.deepEqual(open("Flutter", [strut(name)]), {});
  }
});

test("an empty Flutter strut supplies no defaults and an unknown one stays open", () => {
  assert.deepEqual(resolved("Flutter", []), {});
  for (const path of ["widgets.Text.strutStyle", "widgets.RichText.strutStyle"]) {
    for (const value of [null, {}, { fontStyle: { value: null } }])
      assert.deepEqual(resolved("Flutter", [[path, value]]), {});
    for (const value of [
      undefined, "unknown", false, [],
      { other: { value: null } },
      { fontWeight: {} },
      { fontWeight: undefined },
      { fontStyle: { value: "slanted" } },
      { fontFamily: { value: "Dui Strut", unit: "dp" } },
      { fontSize: dp(20), extra: { value: true } },
      // Flutter's kTextHeightNone is a sentinel, not a zero-height line.
      { height: { value: 0 }, leadingDistribution: { value: "even" } },
      { height: { value: 0 }, leading: { value: 0 } },
    ]) assert.deepEqual(open("Flutter", [[path, value]]), {});
  }
});

test("an explicit text rounding declaration wins over a Flutter strut default in either order", () => {
  const style = ["widgets.Text.style", { height: { value: 1.25 }, leadingDistribution: { value: "even" } }];
  const strut = ["widgets.Text.strutStyle", { fontSize: dp(20) }];
  for (const facts of [[style, strut], [strut, style]]) {
    for (const options of [undefined, unordered]) {
      const inputs = facts.map(([path, value]) => ({ platform: "Flutter", path, value, from: { ...from, text: path } }));
      const result = convertElement(inputs, undefined, options);
      assert.deepEqual(result.unresolvedStyle, []);
      const rounding = result.style.findLast(({ property }) => property === "fontMetricsRounding");
      assert.deepEqual(rounding.value, word("line-from-bottom"));
      assert.equal(rounding.from.text, style[0]);
    }
  }
});

test("a Flutter layer paint supplies the style operator, independently of image tint and drawing calls", () => {
  const path = "dart:ui.Paint.blendMode";
  const modes = {
    srcOver: "normal", clear: "clear", src: "source", dst: "destination", dstOver: "destination-over",
    srcIn: "source-in", dstIn: "destination-in", srcOut: "source-out", dstOut: "destination-out",
    srcATop: "source-atop", dstATop: "destination-atop", xor: "xor", plus: "plus", modulate: "modulate",
  };
  for (const [mode, keyword] of Object.entries(modes)) {
    assert.deepEqual(resolved("Flutter", [[path, mode]]), { blendMode: word(keyword) });
  }
  assert.deepEqual(resolved("Flutter", []), {});
  open("Flutter", [[path, "notAMode"]]);
});

test("Pango descriptions keep original targets, fields, priority and desktop DPI", () => {
  const description = { family: "Noto Sans", weight: "PANGO_WEIGHT_SEMIBOLD", size: 12288, style: 2, stretch: 6, variant: 1 };
  const expected = resolved("GTK", [
    ["TextTag.family", "Noto Sans"], ["TextTag.weight", 600], ["TextTag.size", 12288],
    ["TextTag.style", "italic"], ["TextTag.stretch", "expanded"], ["TextTag.variant", "small-caps"],
  ]);
  for (const path of [
    "CellRendererText.font", "CellRendererText.font-desc", "TextTag.font", "TextTag.font-desc",
    "Settings.gtk-font-name", "FontChooser.font", "FontChooser.font-desc", "FontDialogButton.font-desc",
  ]) {
    const value = path.endsWith("-desc") ? description : "Noto Sans Semi-Bold Italic Expanded Small-Caps 12";
    const result = convert("GTK", [[path, value, undefined, { on: "label", state: "hover" }]]);
    assert.deepEqual(result.style, []);
    assert.equal(result.parts.length, 1);
    const [part] = result.parts;
    assert.equal(part.on, path.startsWith("Font") ? "label/preview" : "label");
    assert.equal(part.state, "hover");
    assert.deepEqual(part.unresolvedStyle, []);
    assert.deepEqual(styles(part), expected, path);
    for (const declaration of part.style) assert.deepEqual(declaration.from, from);
  }
  assert.deepEqual(resolved("GTK", [["TextTag.font-desc", { ...description, set_fields: 9 }]]),
    { fontFamily: word("Noto Sans"), fontWeight: number(600) });
  for (const facts of [
    [["TextTag.weight", 500], ["Settings.gtk-font-name", "Sans Bold 12"]],
    [["Settings.gtk-font-name", "Sans Bold 12"], ["TextTag.weight", 500]],
  ]) {
    assert.deepEqual(resolved("GTK", facts), { fontFamily: word("Sans"), fontSize: length(16, "px"), fontWeight: number(500) });
  }
  assert.deepEqual(resolved("GTK", [["TextTag.font", "Sans 12"], ["Settings.gtk-xft-dpi", 120 * 1024]]).fontSize, length(20, "px"));
  assert.deepEqual(resolved("GTK", [["TextTag.font-desc", { weight: { value: 700 }, style: { value: 2 } }]]),
    { fontWeight: number(700), fontStyle: word("italic") });
  for (const [path, value] of [
    ["TextTag.font", "Sans 15px"], ["TextTag.font-desc", { size: 15360, size_is_absolute: true }],
    ["Label.attributes", [{ type: "absolute-size", value: 15360 }]],
  ]) assert.deepEqual(resolved("GTK", [[path, value], ["Settings.gtk-xft-dpi", 120 * 1024]]).fontSize, length(15, "px"));
  for (const value of ["", "Sans Bold Light 12", "Sans -12px", "Sans 12 @wght=400", "Sans East 12",
    { weight: 1001 }, { set_fields: 9, family: "Sans" }, { size: 15360, size_is_absolute: 1 }, { unknown: 1 }]) {
    open("GTK", [["TextTag.font-desc", value]]);
  }
});

test("only whole, unambiguous Pango attributes reach the element", () => {
  const weight = { type: "PANGO_ATTR_WEIGHT", value: 600, start_index: 0, end_index: 0xffffffff };
  const attributes = [
    weight, { type: "Pango.AttrType.STYLE", value: 2 }, { type: 17, value: 1024 },
    { type: "foreground", value: { red: 65535, green: 32768, blue: 0 } },
    { type: "allow-breaks", value: 0 }, { type: "underline", value: "PANGO_UNDERLINE_DOUBLE" },
  ];
  for (const path of ["Entry.attributes", "Text.attributes", "Inscription.attributes", "Label.attributes", "CellRendererText.attributes"]) {
    assert.deepEqual(resolved("GTK", [[path, attributes]]), {
      fontWeight: number(600), fontStyle: word("italic"), letterSpacing: length(1, "px"),
      color: { kind: "color", value: "#ff8000ff" }, whiteSpace: word("pre"),
      textDecorationLine: word("underline"), textDecorationStyle: word("double"),
    });
    assert.deepEqual(resolved("GTK", [[path, []]]), {});
  }
  for (const value of [
    [{ ...weight, start_index: 1 }], [{ ...weight, end_index: 6 }], [weight, { type: 4, value: 300 }],
    [weight, { type: 99, value: 1 }], [{ type: "PANGO_ATTR_WEIGHT" }],
    [{ type: "size", value: 2048 }, { type: "scale", value: 2 }],
    [{ type: "foreground", value: { red: -1, green: 0, blue: 0 } }],
  ]) assert.deepEqual(open("GTK", [["Label.attributes", value]]), {});
});

test("WinUI qualified and numeric enum values preserve alias, no-effect and failure cases", () => {
  for (const [name, ty, n, member, property, expected] of [
    ["Visibility", "Visibility", 1, "Collapsed", "display", "none"],
    ["CompositeMode", "ElementCompositeMode", 2, "MinBlend", "blendMode", "darken"],
    ["HighContrastAdjustment", "ElementHighContrastAdjustment", 0, "None", "systemColorOverride", "none"],
    ["HighContrastAdjustment", "ElementHighContrastAdjustment", 0xffffffff, "Auto", "systemColorOverride", "auto"],
  ]) {
    for (const suffix of ["", "Property"]) {
      const path = "UIElement." + name + suffix;
      for (const value of [n, ty + "." + member]) assert.deepEqual(resolved("WinUI", [[path, value]]), { [property]: word(expected) });
      for (const value of [0.5, 42, "Other." + member]) open("WinUI", [[path, value]]);
    }
  }
  for (const [name, n] of [["Visibility", 0], ["CompositeMode", 0], ["HighContrastAdjustment", 0x80000000]])
    assert.deepEqual(resolved("WinUI", [["UIElement." + name, n]]), {});
  assert.deepEqual(resolved("WinUI", [["UIElement.UseLayoutRoundingProperty", false]]), { pixelSnapping: word("none") });
});

test("WinUI points, vectors, rectangles and XAML matrix objects preserve their coordinates", () => {
  const win = (path, value) => resolved("WinUI", [["UIElement." + path, value]]);
  assert.deepEqual(win("RenderTransformOriginProperty", { X: 0.25, Y: 1 }),
    { transformOriginX: length(25, "percent"), transformOriginY: length(100, "percent") });
  const clip = { type: "RectangleGeometry", Rect: { X: 1, Y: 0, Width: 10, Height: 20 } };
  assert.deepEqual(win("ClipProperty", clip), win("Clip", { x: 1, y: 0, width: 10, height: 20 }));
  assert.deepEqual(win("Translation", { X: 4, Y: 8, Z: 0 }), win("Translation", { x: 4, y: 8, z: 0 }));
  const Matrix = { M11: 1, M12: 2, M21: 3, M22: 4, OffsetX: 14, OffsetY: 2 };
  const child = { type: "MatrixTransform", Matrix };
  assert.deepEqual(win("RenderTransform", { type: "TransformGroup", Children: [child] }).transform.operations,
    [{ matrix: { a: 1, b: 2, c: 3, d: 4, e: 14, f: 2 } }]);
  open("WinUI", [["UIElement.RenderTransform", { ...child, M11: 2 }]]);
  open("WinUI", [["UIElement.RenderTransform", { ...child, Matrix: { M11: 1 } }]]);
  open("WinUI", [["UIElement.Clip", { ...clip, Transform: child }]]);
  open("WinUI", [["UIElement.Translation", { X: 1, Y: 2 }]]);
});

test("Qt and WinUI name matrix fields in different vector conventions", () => {
  const values = [1, 2, 0, 0, 3, 4, 0, 0, 0, 0, 1, 0, 14, 5, 0, 1];
  const qt = {};
  const win = {};
  for (let i = 0; i < 16; i++) {
    const row = Math.floor(i / 4) + 1;
    const column = i % 4 + 1;
    qt["m" + column + row] = win["M" + row + column] = values[i];
  }
  const item = { type: "Matrix4x4", matrix: qt };
  const result = resolved("Qt", [["Item.transform", [{ type: "Rotation", angle: 90 }, item]]]);
  assert.deepEqual(result.transform.operations, [{ rotate: { degrees: 90 } }, { matrix3d: values }]);
  assert.deepEqual(resolved("WinUI", [["UIElement.TransformMatrix", win]]).transform.operations, [{ matrix3d: values }]);
  assert.deepEqual(resolved("Qt", [["Item.transformOrigin", "Item.BottomRight"]]),
    { transformOriginX: length(100, "percent"), transformOriginY: length(100, "percent") });
  open("Qt", [["Item.transformOrigin", "Other.BottomRight"]]);
  open("Qt", [["Item.transform", { ...item, matrix: { ...qt, m14: "14" } }]]);
  open("Qt", [["Item.transform", { ...item, extra: 5 }]]);
  open("WinUI", [["UIElement.TransformMatrix", qt]]);
});

test("Pango insert-hyphens is an explicit reset distinct from absence and suppressed marks", () => {
  // https://docs.gtk.org/Pango/func.attr_insert_hyphens_new.html
  for (const path of ["CellRendererText.attributes", "Entry.attributes", "Inscription.attributes", "Label.attributes", "Text.attributes"]) {
    const attribute = (value) => ({ type: "PANGO_ATTR_INSERT_HYPHENS", value });
    const source = { ...from, text: path };
    const read = (list) => convert("GTK", [[path, list, undefined, { from: source }]]);
    for (const reset of [true, 1]) {
      const result = read([attribute(reset)]);
      assert.deepEqual(result.style, [{ property: "hyphenationCharacter", value: word("auto"), from: source }]);
      assert.deepEqual(result.unresolvedStyle, []);
    }
    assert.deepEqual(read([]), convert("GTK", []));
    for (const suppress of [false, 0]) {
      const result = read([attribute(suppress), { type: "weight", value: 600 }]);
      assert.deepEqual(styles(result), { fontWeight: number(600) });
      assert.equal(result.unresolvedStyle.length, 1);
      assert.equal(result.unresolvedStyle[0].text, path);
      assert.match(result.unresolvedStyle[0].reason, /empty hyphenation character/);
    }
    for (const bad of [2, null, "true"]) assert.deepEqual(open("GTK", [[path, [attribute(bad)]]]), {});
  }
  for (const value of [false, "false"]) assert.deepEqual(open("GTK", [["TextTag.insert-hyphens", value]]), {});
});
