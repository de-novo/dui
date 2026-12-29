// Apple inputs that had no place in the model before: values, joined inputs and refusals.
import assert from "node:assert/strict";
import test from "node:test";
import { convertElement } from "../../adapters/native-map/offline-styles.mts";

const from = {
  syntax: "inline",
  text: "test",
  location: { file: "test", line: 1, column: 1, start: 0, end: 4 },
};
const fact = (input, value, more = {}) => ({
  platform: input.slice(0, input.indexOf("/")),
  path: input.slice(input.indexOf("/") + 1),
  value,
  from,
  ...more,
});
const dp = (value) => ({ value, unit: "dp" });
const bare = (value) => (value.kind === "keyword" || value.kind === "number" ? value.value : value);
const drawn = (...facts) => {
  const { style, parts = [] } = convertElement(facts);
  const all = [...style, ...parts.flatMap((part) => part.style)];
  return Object.fromEntries(all.map(({ property, value }) => [property, bare(value)]));
};
const operations = (...facts) => drawn(...facts).filter?.operations;
const S = "iOS/SwiftUICore.";
const U = "iOS/UIKit.";
const LAYER = "QuartzCore.CALayer.";

test("a foreground layer color matrix takes the paint it is for", () => {
  const half = { r1: 0.5, g2: 0.5, b3: 0.5, a4: 1 };
  const on = (name, marked) => {
    const value = { matrix: { value: half }, ...(marked === undefined ? {} : { marked: { value: marked } }) };
    const { style, unresolvedStyle = [] } = convertElement([
      fact(`macOS/SwiftUICore._ForegroundLayerColorMatrixEffect.${name}`, value),
    ]);
    return [style.map(({ value: { operations: [first] } }) => first.values.filter((_, at) => at % 6 === 0)), unresolvedStyle.length];
  };
  const taken = [[[0.5, 0.5, 0.5, 1]], 0];
  assert.deepEqual([on("foreground", true), on("background", false)], [taken, taken]);
  assert.deepEqual([on("foreground", false), on("background", true)], [[[], 0], [[], 0]]);
  // Whether the app marked the paint is a fact of the app and not guessed.
  assert.deepEqual([on("foreground"), on("background")], [[[], 1], [[], 1]]);
});

test("SwiftUI color effects give the pixels that ImageRenderer draws", () => {
  // Measured on macOS 26 with sRGB (51, 128, 204): what each effect gives, of 255.
  const pixel = [51, 128, 204, 255];
  const channel = (cells) =>
    cells.reduce((sum, cell, at) => sum + cell * (at === 4 ? 1 : pixel[at] / 255), 0);
  const apply = ([{ values }]) =>
    [0, 5, 10, 15].map((row) => Math.round(255 * Math.min(1, channel(values.slice(row, row + 5)))));
  const near = (given, expected) =>
    given.forEach((n, at) => assert(Math.abs(n - expected[at]) <= 1, given + " for " + expected));
  near(apply(operations(fact(S + "View.luminanceToAlpha()", {}))), [0, 0, 0, 117]);
  near(apply(operations(fact(S + "View.colorMultiply(_:)", [128, 64, 255, 128]))), [26, 32, 204, 128]);
  const mono = (part, value) => fact("macOS/SwiftUICore._ColorMonochromeEffect." + part, value);
  const tint = mono("color", [255, 128, 0, 255]);
  near(apply(operations(tint)), [117, 58, 0, 255]);
  near(apply(operations(tint, mono("amount", 0.5))), [84, 93, 102, 255]);
  near(apply(operations(tint, mono("amount", 0.5), mono("bias", 0.2))), [109, 106, 102, 255]);
  assert.equal(operations(mono("amount", 0.5)), undefined);
});

test("a shadow style falls under the shape or lies inside it", () => {
  const style = (type) =>
    fact(S + "ShapeStyle.shadow(_:)", { type: { value: type }, radius: dp(3), x: dp(1), y: dp(2) });
  const shadow = { x: dp(1), y: dp(2), blur: dp(6) };
  assert.deepEqual(operations(style("drop")), [{ kind: "dropShadow", ...shadow, color: "#00000054" }]);
  assert.equal(drawn(style("inner")).boxShadow, "inset 1px 2px 6px 0px #0000008c");
});

test("a turn in depth is seen from the longer side of the box", () => {
  // crates/dui-layout checks these operations against the places that SwiftUI draws.
  const turn = (more, input = S + "View.rotation3DEffect(_:axis:anchor:anchorZ:perspective:)") =>
    drawn(fact(input, { "angle.degrees": { value: 40 }, "axis.y": { value: 1 }, ...more }));
  const rotate3d = { x: 0, y: 1, z: 0, degrees: 40 };
  assert.deepEqual(turn({}).transform.operations, [{ rotate3d }, { perspective: { longerSides: 1 } }]);
  const near = turn({ anchorZ: dp(30), perspective: { value: 0.5 }, "anchor.x": { value: 0 } });
  const zero = { value: 0, unit: "px" };
  assert.deepEqual(near.transform.operations, [
    { translate: { x: zero, y: zero, z: dp(-30) } },
    { rotate3d },
    { perspective: { longerSides: 2 } },
  ]);
  assert.equal(near.transformOriginX.value, 0);
  const flat = { perspective: { value: 0 } };
  assert.deepEqual(turn(flat).transform.operations, [{ rotate3d }]);
  for (const owner of ["View", "VisualEffect"]) {
    const input = `macOS/SwiftUICore.${owner}.rotation3DEffect(_:axis:y:z:)`;
    assert.deepEqual(turn(flat, input), turn(flat));
  }
});

test("a second turn in depth starts from the flat picture of the first", () => {
  const turn = fact(S + "View.rotation3DEffect(_:axis:anchor:anchorZ:perspective:)", {
    "angle.degrees": { value: 40 },
    "axis.y": { value: 1 },
  });
  const once = drawn(turn).transform.operations;
  const flat = { scale: { x: 1, y: 1, z: 1e-6 } };
  assert.deepEqual(drawn(turn, turn).transform.operations, [...once, flat, ...once]);
});

test("a style blends as the view it fills does", () => {
  for (const platform of ["iOS", "macOS"]) {
    const blend = (mode) => drawn(fact(platform + "/SwiftUICore.ShapeStyle.blendMode(_:)", mode));
    assert.equal(blend("multiply").blendMode, "multiply");
    assert.equal(blend("plusLighter").blendMode, "plus-lighter");
  }
  // Under content it blends without that content, which one element cannot say.
  const fill = { "style.color": { value: [255, 0, 0, 255] } };
  const { style, unresolvedStyle } = convertElement([
    fact(S + "View.background(_:ignoresSafeAreaEdges:)", fill),
    fact(S + "ShapeStyle.blendMode(_:)", "multiply"),
  ]);
  assert.deepEqual(style.map(({ property }) => property), ["background"]);
  assert.match(unresolvedStyle[0].reason, /blends the paint/);
});

test("a sublayer transform converts only as a viewer distance", () => {
  const matrix = (m34, m11 = 1) =>
    fact("iOS/" + LAYER + "sublayerTransform", [m11, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, m34, 0, 0, 0, 1]);
  assert.deepEqual(drawn(matrix(-1 / 400)).perspectiveDistance, { kind: "length", ...dp(400) });
  assert.equal(drawn(matrix(0)).perspectiveDistance, "none");
  assert.deepEqual(drawn(matrix(-1 / 400, 2)), {});
});

test("the bottom edge of an antialiasing mask is the one of the least y", () => {
  const edges = ["layerBottomEdge", "layerLeftEdge"];
  const mask = (platform, more) =>
    drawn(fact(platform + "/" + LAYER + "edgeAntialiasingMask", edges, more)).edgeAntialiasing;
  // Measured with UIKit (`edges-*`): a layer that is not told to smooth its edges smooths none.
  assert.equal(mask("iOS"), "none");
  const allowed = (value, ...more) => drawn(fact("iOS/" + LAYER + "allowsEdgeAntialiasing", value), ...more).edgeAntialiasing;
  const given = fact("iOS/" + LAYER + "edgeAntialiasingMask", edges);
  assert.deepEqual([allowed(true, given), allowed(false, given), allowed(true)], ["top left", "none", "top right bottom left"]);
  assert.equal(mask("macOS"), "bottom left");
  assert.equal(mask("macOS", { yAxis: "down" }), "top left");
});

test("a path casts the shadow of its layer in place of what the layer draws", () => {
  const cast = (...more) => Object.keys(drawn(fact("iOS/" + LAYER + "shadowOpacity", 0.5), ...more)).sort();
  assert.deepEqual(cast(), ["filter"]);
  const path = fact("iOS/" + LAYER + "shadowPath", { data: "M0 0H12L6 8Z", fillType: "evenOdd" });
  assert.deepEqual(cast(path), ["shadowBlur", "shadowColor", "shadowOutline", "shadowSpread", "shadowX", "shadowY"]);
});

const layerShadow = (part, value, more) => fact("iOS/" + LAYER + "shadow" + part, value, more);
const uiShadow = (part, value, more) => fact(U + "UIShadowProperties." + part, value, more);
const triangle = { data: "M0 0H12L6 8Z", fillType: "nonzero" };
const offset = (x, y) => ({ width: dp(x), height: dp(y) });

test("UIKit casts from view bounds, CALayer from composited alpha without a path", () => {
  const visible = uiShadow("opacity", 0.5);
  const zero = [uiShadow("offset", offset(0, 0)), uiShadow("radius", 0, { unit: "dp" })];
  const clear = fact("iOS/" + LAYER + "backgroundColor", [12, 34, 56, 0]);
  const bounds = drawn(visible);
  assert.deepEqual(bounds, drawn(...zero, visible));
  assert.equal(bounds.shadowY.value, 0);
  assert.equal(bounds.shadowBlur.value, 0);
  assert.equal(bounds.shadowColor.value, "#00000080");
  assert.equal(bounds.filter, undefined);
  const tinted = drawn(visible, clear, uiShadow("color", [15, 90, 200, 128]), uiShadow("offset", offset(-4, 9)), uiShadow("radius", 5, { unit: "dp" }));
  assert.deepEqual([tinted.shadowX.value, tinted.shadowY.value, tinted.shadowBlur.value, tinted.shadowColor.value], [-4, 9, 10, "#0f5ac840"]);
  assert.equal(tinted.background.value, "#0c223800");
  assert.equal(tinted.shadowOutline, undefined);
  assert.equal(tinted.filter, undefined);
  const cast = drawn(clear, layerShadow("Opacity", 0.5));
  assert.equal(cast.filter.operations[0].kind, "dropShadow");
  assert.equal(cast.shadowY, undefined);
  assert.equal(drawn(...zero).shadowColor, undefined);
  assert.equal(drawn(visible, uiShadow("opacity", 0)).shadowColor, undefined);
});

test("nullable shadow paths clear and replace an earlier path in declaration order", () => {
  for (const [opacity, path, clear] of [
    [uiShadow("opacity", 0.5), uiShadow("path", triangle), uiShadow("path", null)],
    [layerShadow("Opacity", 0.5), layerShadow("Path", triangle), layerShadow("Path", null)],
  ]) {
    const ui = opacity.path.startsWith("UIKit.");
    const normal = drawn(opacity);
    for (const list of [[clear], [path, clear]]) {
      assert.deepEqual(convertElement([opacity, ...list]).unresolvedStyle, []);
      assert.deepEqual(drawn(opacity, ...list), { ...normal, shadowOutline: "none" });
    }
    for (const list of [[path], [clear, path]]) {
      assert.deepEqual(convertElement([...list, opacity]).unresolvedStyle, []);
      const cast = drawn(...list, opacity);
      assert.equal(cast.shadowOutline.kind, "clipShape");
      assert.equal(cast.shadowY.value, ui ? 0 : -3);
      assert.equal(cast.shadowBlur.value, ui ? 0 : 6);
      assert.equal(cast.filter, undefined);
    }
  }
});

test("resetting a shadow path preserves other filters in declaration order", () => {
  const contrast = fact(S + "View.contrast(_:)", 1.5);
  const [effect] = operations(contrast);
  const [shadow] = operations(layerShadow("Opacity", 0.5));
  for (const ui of [false, true]) {
    const path = (value) => ui ? uiShadow("path", value) : layerShadow("Path", value);
    for (const opacity of [0, 0.5]) {
      const alpha = ui ? uiShadow("opacity", opacity) : layerShadow("Opacity", opacity);
      const extra = ui || !opacity ? [] : [shadow];
      for (const paths of [[], [path(null)], [path(triangle), path(null)]]) {
        for (const first of [false, true]) {
          const facts = first ? [contrast, alpha, ...paths] : [alpha, ...paths, contrast];
          const { style, unresolvedStyle } = convertElement(facts);
          assert.deepEqual(unresolvedStyle, []);
          const filters = style.filter((s) => s.property === "filter");
          assert.deepEqual(filters.map((s) => s.value.operations), [first ? [effect, ...extra] : [...extra, effect]]);
        }
      }
      assert.deepEqual(operations(contrast, alpha, path(triangle)), [effect]);
    }
  }
});

test("gradient contents do not change how either SDK selects its shadow", () => {
  const colors = (alpha) => fact("iOS/QuartzCore.CAGradientLayer.colors", [[9, 8, 7, alpha], [1, 2, 3, 255]]);
  for (const opacity of [uiShadow("opacity", 1), layerShadow("Opacity", 1)]) {
    const shadow = drawn(opacity);
    const { fillLayers, ...rest } = drawn(colors(255), opacity);
    assert.ok(fillLayers);
    assert.deepEqual(rest, shadow);
    // A translucent gradient remains unconverted, independently of the shadow.
    assert.equal(convertElement([colors(0), opacity]).unresolvedStyle.length, 1);
    assert.deepEqual(drawn(colors(0), opacity), shadow);
  }
});

test("an unreadable shadow path cannot claim a bounds or alpha shadow", () => {
  const ink = fact("iOS/" + LAYER + "backgroundColor", [1, 2, 3, 255]);
  for (const value of [false, 0, "", { data: "bad" }, undefined, { api: "unknown" }]) {
    for (const [opacity, path] of [
      [uiShadow("opacity", 1), uiShadow("path", value)],
      [layerShadow("Opacity", 1), layerShadow("Path", value)],
    ]) {
      const { style, unresolvedStyle } = convertElement([ink, opacity, path]);
      assert.equal(unresolvedStyle.length, 2);
      assert.match(unresolvedStyle[0].reason, /shadow/i);
      assert.match(unresolvedStyle[1].reason, /unresolved|unknown/i);
      assert.deepEqual(style.map((s) => s.property), ["background"]);
    }
  }
});

test("a background configuration preserves an explicit reset and a failed path read", () => {
  const bundle = (path) => fact(U + "UIBackgroundConfiguration.shadowProperties", {
    opacity: { value: 0.5 },
    path,
  });
  const previous = uiShadow("path", triangle);
  const reset = bundle({ value: null });
  assert.deepEqual(drawn(previous, reset), { ...drawn(uiShadow("opacity", 0.5)), shadowOutline: "none" });
  assert.deepEqual(convertElement([previous, reset]).unresolvedStyle, []);
  const unknown = bundle({ value: null, problem: "Path is dynamic" });
  const result = convertElement([unknown]);
  assert.deepEqual(result.style, []);
  assert.ok(result.unresolvedStyle.some((s) => s.reason === "Path is dynamic"));
});

test("bad shadow members cannot use defaults or discard a valid sibling", () => {
  const ink = fact(U + "UIView.backgroundColor", [20, 30, 40, 255]);
  for (const bad of [
    uiShadow("color", { api: "unknown" }),
    uiShadow("color", [1, 2, 3, 4], { unit: "dp" }),
    uiShadow("offset", { width: dp(1) }),
    uiShadow("radius", -1, { unit: "dp" }),
    uiShadow("opacity", 2),
    layerShadow("Radius", 2, { unit: "dp" }),
  ]) {
    const result = convertElement([ink, uiShadow("opacity", 0.5), bad]);
    assert.ok(result.unresolvedStyle.length, bad.path);
    assert.deepEqual(result.style.map((s) => s.property), ["background"], bad.path);
  }
  assert.ok(convertElement([uiShadow("radius", -1, { unit: "dp" })]).unresolvedStyle.length);
  assert.deepEqual(drawn(uiShadow("opacity", 0)), {});
});

test("ticks are shares of the range of the slider", () => {
  const slider =
    "iOS/SwiftUI.Slider.init(value:in:neutralValue:enabledBounds:label:currentValueLabel:minimumValueLabel:maximumValueLabel:ticks:onEditingChanged:)";
  const ticks = (values, [low, high] = [0, 100]) =>
    drawn(
      fact(slider, {
        ticks: { value: values },
        "in.lowerBound": { value: low },
        "in.upperBound": { value: high },
      }),
    ).tickMarkPositions;
  assert.equal(ticks([20, 50]), '"0.2 0.5"');
  assert.equal(ticks([20, 50], [10, 50]), '"0.25 1"');
  assert.equal(ticks([120]), undefined);
});

test("list markers keep their format, and the marker of the list around them", () => {
  const lists = (...values) => drawn(fact(U + "NSParagraphStyle.textLists", values)).listMarkerFormat;
  const list = (markerFormat, listOptions = []) => ({ markerFormat, listOptions });
  assert.equal(lists(list("lowercaseAlpha")), '"{lower-alpha}"');
  const nested = list("{decimal}.", ["prependEnclosingMarker"]);
  assert.equal(lists(list("{decimal}"), nested), '"{enclosing}{decimal}."');
  assert.equal(lists(), "auto");
  assert.equal(lists(list("{klingon}")), undefined);
});

test("a list counts from its start number, and a list inside another from the start of that one", () => {
  for (const type of [U, "macOS/AppKit."]) {
    const lists = (...values) => drawn(fact(type + "NSParagraphStyle.textLists", values)).listMarkerFormat;
    const list = (markerFormat, startingItemNumber) => ({ markerFormat, listOptions: [], startingItemNumber });
    assert.equal(lists(list("{decimal}.", 5)), '"{decimal}." 5');
    assert.equal(lists(list("{decimal}.", 0)), '"{decimal}."');
    assert.equal(lists(list("{decimal}.", 2), list("{decimal})", 5)), '"{decimal})" 2');
    assert.equal(lists(list("{decimal}."), list("{decimal})", 5), list("({decimal})", 9)), '"({decimal})" 5');
  }
});

test("the two switches of a layout manager join into one set of marks", () => {
  const shows = (name, value) => fact(U + "NSLayoutManager.shows" + name, value);
  const marks = (...facts) => drawn(...facts).invisibleCharacterMarks;
  assert.equal(
    marks(shows("InvisibleCharacters", true), shows("ControlCharacters", true)),
    "spaces controls",
  );
  assert.equal(marks(shows("InvisibleCharacters", true)), "spaces");
  assert.equal(marks(shows("ControlCharacters", true)), "controls");
  assert.equal(marks(shows("InvisibleCharacters", false)), "none");
});

test("two scroll indicators share an edge only when they agree on it", () => {
  const insets = (bar, bottom) => {
    const value = { top: dp(1), left: dp(2), bottom: dp(bottom), right: dp(4) };
    return fact(U + "UIScrollView." + bar + "ScrollIndicatorInsets", value, { direction: "rtl" });
  };
  const both = drawn(insets("vertical", 3), insets("horizontal", 3));
  const sides = ["Start", "End", "Bottom"].map((side) => both["scrollbarInset" + side].value);
  assert.deepEqual(sides, [4, 2, 3]);
  assert.deepEqual(drawn(insets("vertical", 3), insets("horizontal", 5)), {});
});

test("a section header is pinned at the edge its section reaches", () => {
  const zero = { kind: "length", ...dp(0) };
  const pinned = { position: "sticky", top: zero, bottom: zero };
  const item = U + "NSCollectionLayoutBoundarySupplementaryItem.pinToVisibleBounds";
  const flow = "macOS/AppKit.NSCollectionViewFlowLayout.sectionHeadersPinToVisibleBounds";
  assert.deepEqual(drawn(fact(item, true)), pinned);
  assert.deepEqual(drawn(fact(flow, true)), pinned);
  assert.deepEqual(drawn(fact("macOS/AppKit.NSTableView.floatsGroupRows", false)), {});
});

test("content priorities name the axis they hold for", () => {
  const set = (name, priority, axis) =>
    fact(U + `UIView.setContent${name}Priority(_:for:)`, {
      priority: { value: priority },
      axis: { value: axis },
    });
  assert.deepEqual(
    drawn(set("Hugging", 251, "horizontal"), set("CompressionResistance", 749, "vertical")),
    { contentHuggingX: 251, contentResistanceY: 749 },
  );
});

test("a text style carries its leading to the text that takes it", () => {
  const tight = (font) => ({
    api: "SwiftUICore.Font.leading(_:)",
    args: { self: { value: font }, leading: { value: { api: "SwiftUICore.Font.Leading.tight" } } },
  });
  const reader = { environment: { contentSize: "large" } };
  const title = tight({ api: "SwiftUICore.Font.title2" });
  const style = drawn(fact(S + "View.font(_:)", title, reader));
  // 28 points from line to line, of which the font fills 25.91; two less when it is tight.
  assert.equal(style.fontLeading.value, 0.0899);
  // A font of a given size has one leading (measured with NSFont on macOS 26).
  const fixed = { api: "SwiftUICore.Font.system(size:weight:design:)", args: { size: dp(17) } };
  const plain = drawn(fact(S + "View.font(_:)", tight(fixed)));
  assert.equal(plain.fontLeading, undefined);
  assert.equal(plain.fontSize.value, 17);
});

test("a step of a superscript is four tenths of the line of the font", () => {
  // `NSLayoutManager` raised by 94 points in a system font of 200, whose line is 235.5 points high.
  const raised = (steps) => drawn(fact("macOS/AppKit.Foundation.AttributeScopes.superscript", steps)).verticalAlign;
  assert.deepEqual(raised(1), { kind: "length", value: 40, unit: "percent" });
  assert.deepEqual(raised(-2), { kind: "length", value: -80, unit: "percent" });
});

test("one shadow cannot mix UIKit and CALayer assignments, even to the same member", () => {
  const ink = fact(U + "UIView.backgroundColor", [20, 30, 40, 255]);
  for (const pair of [
    [uiShadow("opacity", 0.5), layerShadow("Opacity", 1)],
    [uiShadow("opacity", 1), layerShadow("Path", triangle)],
    [uiShadow("path", null), layerShadow("Path", triangle)],
    [uiShadow("radius", 3, { unit: "dp" }), layerShadow("Opacity", 1)],
  ]) {
    for (const facts of [pair, pair.toReversed()]) {
      const { style, unresolvedStyle } = convertElement([ink, ...facts]);
      assert.deepEqual(style.map((s) => s.property), ["background"]);
      assert.equal(unresolvedStyle.length, 2);
      assert.match(unresolvedStyle[0].reason, /UIKit.*CALayer/);
    }
  }
  assert.deepEqual(drawn(uiShadow("path", triangle), uiShadow("path", null)), { shadowOutline: "none" });
  assert.deepEqual(drawn(layerShadow("Path", null)), { shadowOutline: "none" });
});

test("independent filters compose on either side of one layer shadow", () => {
  const contrast = fact(S + "View.contrast(_:)", 1.5);
  const gray = fact(S + "View.grayscale(_:)", 0.5);
  const opacity = layerShadow("Opacity", 0.5);
  const invert = fact(S + "View.colorInvert()", {});
  const a = operations(contrast)[0], b = operations(gray)[0], s = operations(opacity)[0];
  for (const [list, expected] of [
    [[opacity, contrast, gray], [s, a, b]],
    [[gray, contrast, opacity], [b, a, s]],
    [[contrast, opacity, gray], [a, s, b]],
    [[contrast, invert, opacity, gray], [a, ...operations(invert), s, b]],
    [[opacity, contrast, opacity, gray], [a, s, b]],
    [[gray, opacity, layerShadow("Path", triangle), layerShadow("Path", null), contrast], [b, s, a]],
    [[contrast, layerShadow("Opacity", 0), gray], [a, b]],
  ]) {
    const { style, unresolvedStyle } = convertElement(list);
    assert.deepEqual(unresolvedStyle, []);
    assert.deepEqual(style.filter((s) => s.property === "filter").map((s) => s.value.operations), [expected]);
  }
});

test("a layer shadow cannot silently cross another effect or hide a failed filter", () => {
  const ink = fact(U + "UIView.backgroundColor", [20, 30, 40, 255]);
  const opacity = layerShadow("Opacity", 0.5);
  const contrast = fact(S + "View.contrast(_:)", 1.5);
  for (const facts of [
    [opacity, contrast, layerShadow("Radius", 4, { unit: "dp" })],
    [opacity, fact(S + "View.opacity(_:)", 0.7), contrast],
    [contrast, fact(S + "View.opacity(_:)", 0.7), opacity],
    [contrast, opacity, fact(S + "View.grayscale(_:)", -1)],
  ]) {
    const { style, unresolvedStyle } = convertElement([ink, ...facts]);
    assert.ok(unresolvedStyle.length);
    assert.ok(style.some((s) => s.property === "background"));
    assert.ok(!style.some((s) => s.property === "filter"));
  }
  const unordered = convertElement([opacity, contrast], undefined, { unordered: true });
  assert.ok(unordered.unresolvedStyle.length);
  assert.deepEqual(unordered.style, []);
});

test("filter assignments need a single owner and a valid position", () => {
  const multiply = fact(S + "GraphicsContext.Filter.colorMultiply(_:)", [0, 35, 80, 255]);
  const luma = fact(S + "GraphicsContext.Filter.luminanceToAlpha", true);
  const opacity = layerShadow("Opacity", 0.7);
  for (const filter of [multiply, luma]) {
    assert.equal(operations(filter).length, 1);
    for (const pair of [[opacity, filter], [filter, opacity]]) {
      assert.deepEqual(operations(...pair), pair.flatMap((f) => operations(f)));
    }
  }
  for (const list of [[multiply, opacity, luma], [opacity, luma, multiply]]) {
    const result = convertElement(list);
    assert.deepEqual(result.style, []);
    assert.equal(result.unresolvedStyle.length, 3);
    assert.match(result.unresolvedStyle[0].reason, /Competing filter assignments/);
  }
});
