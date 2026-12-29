// Android and Compose inputs that found their place in the model in the round of the open
// rows. Each group names the document or source file its expected values come from.
import assert from "node:assert/strict";
import test from "node:test";
import { sdkTheme } from "../../adapters/native-map/inputs.mts";
import { convertElement } from "../../adapters/native-map/offline-styles.mts";

const from = {
  syntax: "inline",
  text: "test",
  location: { file: "test", line: 1, column: 1, start: 0, end: 4 },
};
const A = "Android/R.attr.";
const C = "Compose/androidx.compose.";
const fact = ([input, value, unit, more]) => ({
  platform: input.slice(0, input.indexOf("/")),
  path: input.slice(input.indexOf("/") + 1),
  value,
  ...(unit ? { unit } : {}),
  ...more,
  from,
});
const v = (value, unit) => (unit ? { value, unit } : { value });
const dp = (value) => v(value, "dp");
const em = (value) => v(value, "em");
const at = (x, y) => v({ x: dp(x), y: dp(y) });
const api = (name, args) => ({ api: "androidx.compose." + name, args });
const convert = (...facts) =>
  convertElement(facts.map(fact), undefined, {
    unordered: facts[0][0].startsWith("Android"),
    values: sdkTheme("Compose", "light"),
  });
const short = (value) =>
  value.kind === "length" ? value.value + value.unit : (value.operations ?? value.value ?? value);
function drawn(...facts) {
  const { style, unresolvedStyle, parts = [] } = convert(...facts);
  const missing = [unresolvedStyle, ...parts.map((part) => part.unresolvedStyle)].flat();
  assert.deepEqual(
    missing.map((item) => item.reason),
    [],
  );
  const all = [style, ...parts.map((part) => part.style)].flat();
  return Object.fromEntries(all.map(({ property, value }) => [property, short(value)]));
}
const open = (...facts) => {
  const { unresolvedStyle, parts = [] } = convert(...facts);
  assert.ok([unresolvedStyle, ...parts.map((part) => part.unresolvedStyle)].flat().length > 0);
};
const quoted = (value) => JSON.parse(value);

test("Android text sizes, line spacing and ink follow R.attr and TextView", () => {
  const sizes = drawn([A + "autoSizePresetSizes", [v(24, "sp"), v(12, "sp"), v(12, "sp")]]);
  assert.equal(quoted(sizes.textFitSizes), "12 24");
  open([A + "autoSizePresetSizes", [v(0, "sp")]]);
  assert.deepEqual(drawn([A + "lineSpacingMultiplier", 1.5]), { lineHeightMultiple: 1.5, lineHeightMode: "between" });
  // "Whether to shift the drawing offset … when useBoundsForWidth is true".
  const shift = [A + "shiftDrawingOffsetForStartOverhang", true];
  assert.deepEqual(drawn([A + "useBoundsForWidth", true], shift), { textWidthMeasure: "ink-shifted" });
  assert.deepEqual(drawn([A + "useBoundsForWidth", true]), { textWidthMeasure: "ink" });
  assert.deepEqual(drawn(shift), {});
});

test("Android scroll indicators and optical insets need the text direction for one side", () => {
  const edges = (value, direction) =>
    drawn([A + "scrollIndicators", value, undefined, { direction }]).scrollEdgeLine;
  assert.equal(edges(["bottom", "top"]), "top bottom");
  assert.equal(edges(["left"], "rtl"), "end");
  assert.equal(edges(["left", "right"]), "start end");
  open([A + "scrollIndicators", ["left"]]);
  const left = [A + "opticalInsetLeft", 3, "dp"];
  open(left);
  assert.deepEqual(drawn(left, [A + "opticalInsetRight", 3, "dp"]), {
    opticalInsetStart: "3dp",
    opticalInsetEnd: "3dp",
  });
});

test("the theme's shadow alphas weaken the two parts of an elevation shadow", () => {
  // The platform draws the ambient part with 0.039 and the spot part with 0.19 of black.
  assert.deepEqual(drawn([A + "ambientShadowAlpha", 0.0195]), { elevationAmbientColor: "#00000080" });
  assert.deepEqual(drawn([A + "spotShadowAlpha", 0.19]), { elevationSpotColor: "#000000ff" });
  open([A + "spotShadowAlpha", 0.5]);
  open([A + "spotShadowAlpha", 0.1], [A + "outlineSpotShadowColor", [255, 0, 0, 255]]);
});

test("a Compose corner is a share of the smaller side, shrunk with the corner next to it", () => {
  const shape = (corners) => [
    C + "foundation.style.AppearanceScope.shape",
    { shape: "RoundedCornerShape", corners },
    undefined,
    { direction: "ltr" },
  ];
  const corner = (start, end) => ({ topStart: start, bottomStart: start, topEnd: end, bottomEnd: end });
  const share = (value) => v(value, "percent");
  const mixed = drawn(shape(corner(share(100), dp(8))));
  assert.equal(mixed.borderTopLeftRadius, "50percent");
  assert.equal(mixed.borderTopRightRadius, "8dp");
  assert.equal(mixed.cornerRadiusBasis, "short-side");
  assert.equal(drawn(shape(corner(dp(4), dp(8)))).cornerRadiusBasis, undefined);
  open(shape({ ...corner(share(20), dp(8)), topStart: share(80), bottomStart: dp(8) }));
  const segment = (index, baseShape) => [
    C + "foundation.style.AppearanceScope.shape",
    api("material3.SegmentedButtonDefaults.itemShape", { index: v(index), count: v(3), ...baseShape }),
    undefined,
    { direction: "ltr" },
  ];
  assert.equal(drawn(segment(0)).borderTopRightRadius, "0dp");
  assert.equal(drawn(segment(0)).borderTopLeftRadius, "50percent");
  assert.equal(drawn(segment(1)).borderTopLeftRadius, "0dp");
  open(segment(0, { baseShape: v("RectangleShape") }));
});

test("a progressive blur is a ramp of standard deviations", () => {
  const S = "ui.graphics.blur.BlurRadiusSpec.Companion.";
  const ramp = (name, args) => {
    const style = drawn([C + "ui.draw.BlurScope.blurRadiusSpec", api(S + name, args)]);
    assert.equal(style.filter, undefined);
    return quoted(style.blurRamp);
  };
  const ends = { startRadius: dp(0), endRadius: dp(12) };
  assert.equal(ramp("verticalGradient", ends), "linear 0 0 0 1, 0 0, 1 6");
  assert.equal(ramp("radialGradient", ends), "radial 0.5 0.5 auto, 0 0, 1 6");
  assert.equal(
    ramp("linearGradient", { start: at(0, 10), end: at(40, 10), ...ends }),
    "linear 0px 10px 40px 10px, 0 0, 1 6",
  );
  // "Accepts stops in any order and sorts them stably".
  const stops = v([{ fraction: 1, radius: dp(0) }, { fraction: 0.5, radius: dp(8) }]);
  assert.equal(ramp("horizontalGradient", { stops }), "linear 0 0 1 0, 0.5 4, 1 0");
  const behind = drawn([
    C + "ui.draw.BackdropBlurKt.backdropBlur",
    { blurRadiusSpec: v(api(S + "verticalGradient", ends)) },
  ]);
  assert.equal(quoted(behind.blurRamp), "backdrop linear 0 0 0 1, 0 0, 1 6");
  assert.equal(behind.backdropBlur, undefined);
  assert.ok(drawn([C + "ui.draw.BlurScope.blurRadiusSpec", api(S + "uniform", { radius: dp(8) })]).filter);
});

test("Compose lights, materials and reliefs follow their constructors", () => {
  const L = "ui.lighting.";
  const ink = v([255, 0, 0, 255]);
  const place = api(L + "LightPosition.Local", { offset: at(10, 20) });
  const lights = (...list) =>
    quoted(drawn([C + L + "IlluminationScope.lights", list.map(([name, args]) => api(L + name, args))]).surfaceLighting);
  // `fromAngles`: the direction is (cos e · cos p, cos e · sin p, sin e).
  const flat = { color: ink, planeAngleDegrees: v(90), elevationDegrees: v(0), intensity: v(1) };
  assert.equal(
    lights(["DirectionalLight.Companion.fromAngles", flat]),
    "distant 0 1 0 color #ff0000ff intensity 1",
  );
  const spot = {
    color: ink,
    position: v(place),
    elevation: dp(40),
    falloffRadius: dp(200),
    coneAngleDegrees: v(30),
    intensity: v(1),
  };
  // At 45 degrees the target lies as far aside as the light is high, opposite the angle.
  assert.match(
    lights(["SpotLight.Companion.fromAngles", { ...spot, planeAngleDegrees: v(90), elevationDegrees: v(45) }]),
    /at local 10 20 40 falloff 200 to 0 -40 cone 30 penumbra 0$/,
  );
  const S = L + "SurfaceMaterial.";
  const diffuse = v(api(S + "Companion.diffuse", { color: ink }));
  const shiny = api(S + "specular", { receiver: diffuse, color: ink, shininess: v(20) });
  const material = drawn([C + L + "IlluminationScope.surfaceMaterial", shiny]);
  assert.equal(quoted(material.surfaceReflection), "diffuse #ff0000ff, specular #ff0000ff 20");
  const relief = api(L + "SurfaceGeometrySpec.Companion.convex", {
    shape: v("CircleShape"),
    thickness: dp(4),
    bevelWidth: dp(6),
  });
  const surface = drawn([C + L + "IlluminationScope.surfaceGeometrySpec", relief]);
  assert.equal(quoted(surface.surfaceRelief), "convex 4 6");
  assert.equal(surface.borderTopLeftRadius, "9999dp");
});

test("Compose bullets and text motion", () => {
  const B = C + "ui.text.AnnotatedString.Builder.";
  // `Bullet.Default`: a circle of 0.25em, 0.25em before the text, in an indentation of 1em.
  assert.deepEqual(drawn([B + "withBulletList", {}]), {
    display: "list-item",
    listStyleType: "disc",
    listMarkerSize: "0.25em",
    listMarkerGap: "0.25em",
    paddingStart: "1em",
  });
  const bullet = (more) => ({
    "bullet.shape": v("RectangleShape"),
    "bullet.width": em(0.5),
    "bullet.height": em(0.5),
    "bullet.padding": em(0.3),
    ...more,
  });
  assert.equal(drawn([B + "pushBullet", bullet()]).listStyleType, "square");
  open([B + "pushBullet", bullet({ "bullet.height": em(0.25) })]);
  open([B + "pushBullet", bullet({ "bullet.brush": v([255, 0, 0, 255]) })]);
  const T = C + "ui.text.";
  // `TextMotion.android.kt`: Static puts glyphs on whole pixels, Animated between them. The
  // hinting that Static turns on rounds the advances and changes no picture (measured).
  assert.deepEqual(drawn([T + "TextStyle.textMotion", "Static"]), {
    glyphPlacement: "pixel",
    glyphAdvanceRounding: "device-pixel",
  });
  assert.deepEqual(drawn([T + "TextStyle.textMotion", "Animated"]), {
    glyphPlacement: "subpixel",
    glyphAdvanceRounding: "none",
  });
});

const annotation = C + "ui.text.BackgroundAnnotation.";
const spread = (value, direction) => [annotation + "spread", value, undefined, { direction }];
const sides = { left: dp(2), top: dp(-1), right: dp(4), bottom: dp(0) };

test("Compose spread alone sets line height for the background, independently of ink", () => {
  // Compose's fillRangeBoundingBoxes uses the line top and bottom. SpreadValues
  // adds physical edges to that box. An equal pair needs no direction.
  const ink = [annotation + "color", [20, 40, 80, 128]];
  assert.deepEqual(drawn(ink), { background: "#14285080" });
  for (const [direction, right, start, end] of [
    [undefined, 2, 2, 2],
    ["ltr", 4, 2, 4],
    ["rtl", 4, 4, 2],
  ]) {
    const input = spread({ ...sides, right: dp(right) }, direction);
    const expected = {
      textBackgroundHeight: "line",
      textBackgroundSpreadTop: "-1dp",
      textBackgroundSpreadBottom: "0dp",
      textBackgroundSpreadStart: start + "dp",
      textBackgroundSpreadEnd: end + "dp",
    };
    assert.deepEqual(drawn(input), expected);
    for (const pair of [[input, ink], [ink, input]])
      assert.deepEqual(drawn(...pair), { ...expected, background: "#14285080" });
  }
});

test("Compose spread and mergeLines share a single background height in either order", () => {
  const input = spread(sides, "ltr");
  for (const merged of [false, true]) {
    const join = [annotation + "mergeLines", merged];
    const expected = { textBackgroundJoin: merged ? "merged" : "separate", textBackgroundHeight: "line" };
    assert.deepEqual(drawn(join), expected);
    for (const pair of [[join, input], [input, join]]) {
      const { style, unresolvedStyle } = convert(...pair);
      assert.deepEqual(unresolvedStyle, []);
      assert.equal(style.filter((item) => item.property === "textBackgroundHeight").length, 1);
      assert.deepEqual(drawn(...pair), { ...drawn(input), ...expected });
    }
  }
});

test("only supplied spread edges contribute and failed calls write no constants", () => {
  assert.deepEqual(drawn(spread({})), {});
  for (const [edge, suffix] of [["top", "Top"], ["bottom", "Bottom"], ["left", "End"], ["right", "Start"]])
    assert.deepEqual(drawn(spread({ [edge]: dp(3) }, "rtl")), {
      textBackgroundHeight: "line",
      ["textBackgroundSpread" + suffix]: "3dp",
    });
  for (const bad of [
    spread(null), spread(undefined), spread(sides), spread(sides, "unknown"),
    spread({ left: dp(3) }), spread({ ...sides, top: em(2) }, "ltr"),
    spread({ ...sides, right: dp(null) }, "rtl"), spread({ ...sides, extra: dp(1) }, "ltr"),
  ]) {
    const { style, unresolvedStyle } = convert(bad);
    assert.deepEqual(style, []);
    assert.equal(unresolvedStyle.length, 1);
  }
  const join = [annotation + "mergeLines", false];
  const invalid = spread({ top: em(3) });
  for (const pair of [[join, invalid], [invalid, join]]) {
    const { style, unresolvedStyle } = convert(...pair);
    assert.deepEqual(style, convert(join).style);
    assert.equal(unresolvedStyle.length, 1);
  }
});

test("Compose color matrices, offsets and image fits", () => {
  const G = C + "ui.graphics.GraphicsLayerScope.";
  const matrix = [1, 0, 0, 0, 51, 0, 1, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 1, 0];
  const filter = api("ui.graphics.ColorFilter.Companion.colorMatrix", { colorMatrix: v(matrix) });
  const [operation] = drawn([G + "colorFilter", filter]).filter;
  assert.equal(operation.kind, "colorMatrix");
  assert.equal(operation.values[4], 0.2);
  const offset = api("ui.graphics.RenderEffectKt.OffsetEffect", { offsetX: v(4), offsetY: v(8) });
  assert.deepEqual(drawn([G + "renderEffect", offset]).transform, [
    { translate: { x: v(4, "px"), y: v(8, "px") } },
  ]);
  const image = drawn([C + "foundation.ImageKt.Image", { contentScale: v("FillWidth") }]);
  assert.equal(image.replacedContentFit, "fit-width");
});

test("the parts of a transition that wait for a gesture are those of a layer", () => {
  const T = C + "animation.TransformScope.";
  const { opacity, transform, transformOriginX, transformOriginY } = drawn(
    [T + "alpha", 0.5],
    [T + "scale", 0.8],
    [T + "offset", { x: 0, y: -40 }],
    [T + "transformOrigin", { pivotFractionX: v(0.5), pivotFractionY: v(1) }],
  );
  assert.equal(opacity, 0.5);
  assert.deepEqual(transform, [
    { scale: { x: 0.8, y: 0.8 } },
    { translate: { x: v(0, "px"), y: v(-40, "px") } },
  ]);
  assert.deepEqual([transformOriginX, transformOriginY], ["50percent", "100percent"]);
  open([T + "offset", { x: 0.5, y: 1 }]);
});
