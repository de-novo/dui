// The outlines of composed SwiftUI shapes. fixtures/native-corners/swiftui-shapes.json holds what
// SwiftUI's own `path(in:)` gives (scripts/platforms/swiftui-shapes.swift).
import assert from "node:assert/strict";
import test from "node:test";
import recorded from "../../fixtures/native-corners/swiftui-shapes.json" with { type: "json" };
import { flattenSegments, subpaths } from "../../adapters/native-map/drawing.mts";
import { convertNativeStyles } from "../../adapters/native-map/style-facts.mts";
import { convertElement } from "../../adapters/native-map/offline-styles.mts";

const from = { syntax: "inline", text: "test", location: { file: "test", line: 1, column: 1, start: 0, end: 4 } };
const S = "SwiftUICore.";
const v = (value) => ({ value });
const dp = (value) => ({ value, unit: "dp" });
const api = (name, args) => v({ api: S + name, ...(args ? { args } : {}) });
const converted = (path, value, more) => convertElement([{ platform: "iOS", path: S + path, value, ...more, from }]);
const styleOf = (made, property) => made.style.find((entry) => entry.property === property)?.value;

const on = (self, name, args) => api(name, { self, ...args });
const inset = (self, type, by) => on(self, `${type}.inset(by:)`, { amount: dp(by) });
const anchor = (name) => api(`UnitPoint.${name}`);
const degrees = (value) => api("Angle.degrees(_:)", { degrees: v(value) });
const sides = (width, height) => v({ width: dp(width), height: dp(height) });

const rectangle = api("Rectangle.init()");
const circle = api("Circle.init()");
const ellipse = api("Ellipse.init()");
const capsule = api("Capsule.init(style:)");
const rounded = (radius, style) => api("RoundedRectangle.init(cornerRadius:style:)", { cornerRadius: dp(radius), ...(style ? { style: v(style) } : {}) });
const [round, soft] = [rounded(10, "circular"), rounded(10)];
const uneven = api("UnevenRoundedRectangle.init(topLeadingRadius:bottomLeadingRadius:bottomTrailingRadius:topTrailingRadius:style:)", {
  topLeadingRadius: dp(10), bottomLeadingRadius: dp(0), bottomTrailingRadius: dp(20), topTrailingRadius: dp(5), style: v("circular"),
});
const moved = on(rectangle, "Shape.offset(x:y:)", { x: dp(3), y: dp(4) });
const slanted = api("CGAffineTransform.init(a:b:c:d:tx:ty:)", { a: v(1), b: v(0.5), c: v(0), d: v(1), tx: v(2), ty: v(3) });
slanted.value.api = "CoreFoundation.CGAffineTransform.init(a:b:c:d:tx:ty:)";
const small = on(capsule, "Shape.size(width:height:)", { width: dp(40), height: dp(20) });

const SHAPES = {
  rectangle, circle, ellipse, capsule,
  "round capsule": api("Capsule.init(style:)", { style: v("circular") }),
  "round corners": round,
  "soft corners": soft,
  "softer corners": rounded(25),
  "corners without room": rounded(40),
  "uneven corners": uneven,
  glass: api("DefaultGlassEffectShape.init()"),
  "rectangle inset": inset(rectangle, "Rectangle", 5),
  "circle inset": inset(circle, "Circle", 5),
  "ellipse inset": inset(ellipse, "Ellipse", 5),
  "capsule inset": inset(capsule, "Capsule", 5),
  "round corners inset": inset(round, "RoundedRectangle", 4),
  "round corners inset past the radius": inset(round, "RoundedRectangle", 12),
  "round corners outset": inset(round, "InsettableShape", -4),
  "soft corners inset": inset(soft, "RoundedRectangle", 4),
  "uneven corners inset": inset(uneven, "UnevenRoundedRectangle", 6),
  "uneven corners outset": inset(uneven, "UnevenRoundedRectangle", -6),
  "inset twice": inset(inset(soft, "RoundedRectangle", 2), "RoundedRectangle", 3),
  offset: on(round, "Shape.offset(x:y:)", { x: dp(3), y: dp(4) }),
  "offset by a size": on(round, "Shape.offset(_:)", { offset: sides(3, 4) }),
  "offset inset": inset(moved, "OffsetShape", 5),
  rotation: on(rectangle, "Shape.rotation(_:anchor:)", { angle: degrees(30) }),
  "rotation about a corner": on(rectangle, "Shape.rotation(_:anchor:)", { angle: degrees(30), anchor: anchor("topLeading") }),
  "rotation inset": inset(on(rectangle, "Shape.rotation(_:anchor:)", { angle: degrees(90) }), "RotatedShape", 5),
  scale: on(soft, "Shape.scale(_:anchor:)", { scale: v(0.5) }),
  "scale about a corner": on(rectangle, "Shape.scale(x:y:anchor:)", { x: v(0.5), y: v(2), anchor: anchor("topLeading") }),
  transform: on(rectangle, "Shape.transform(_:)", { transform: slanted }),
  size: on(circle, "Shape.size(_:)", { size: sides(40, 20) }),
  "size in the middle": on(rectangle, "Shape.size(width:height:anchor:)", { width: dp(40), height: dp(20), anchor: anchor("center") }),
  "size at a corner": on(rectangle, "Shape.size(_:anchor:)", { size: sides(40, 20), anchor: anchor("bottomTrailing") }),
  "scale of a size": on(small, "Shape.scale(_:anchor:)", { scale: v(2), anchor: anchor("topLeading") }),
};

const NAMES = { move: ["x", "y"], line: ["x", "y"], cubic: ["x1", "y1", "x2", "y2", "x", "y"], close: [] };
const segment = ([kind, ...numbers]) => ({ kind, ...Object.fromEntries(NAMES[kind].map((name, at) => [name, numbers[at]])) });
/** The lines of a closed outline, its curves as short ones. */
function linesOf(segments) {
  return subpaths(flattenSegments(segments, 0.001)).flatMap(({ start, parts }) => {
    const points = [start, ...parts, start];
    return points.slice(1).map((to, at) => [points[at], to]);
  });
}
function distance({ x, y }, [a, b]) {
  const [dx, dy] = [b.x - a.x, b.y - a.y];
  const share = Math.min(1, Math.max(0, ((x - a.x) * dx + (y - a.y) * dy) / (dx * dx + dy * dy || 1)));
  return Math.hypot(x - a.x - share * dx, y - a.y - share * dy);
}
/** How far the points of one outline are from the lines of the other, at most. */
const farthest = (one, two) => Math.max(...one.map(([point]) => Math.min(...two.map((line) => distance(point, line)))));
function near(segments, expected, name) {
  const [one, two] = [segments, expected].map(linesOf);
  const most = Math.max(farthest(one, two), farthest(two, one));
  assert.ok(most < 0.02, `${name}: ${most} points apart`);
}

const drawnPath = (self, rect = v({ x: 0, y: 0, width: 100, height: 60 }), more) => styleOf(converted("Shape.path(in:)", { self, rect }, more), "pathData")?.clips[0].shape.path.segments;
const percent = (segments, width, height) =>
  segments.map(({ kind, ...rest }) => ({ kind, ...Object.fromEntries(Object.entries(rest).map(([name, { value }]) => [name, (value / 100) * (name.startsWith("x") ? width : height)])) }));

test("path(in:) of every shape is the one SwiftUI gives", () => {
  assert.deepEqual(recorded.cases.map(({ name }) => name).sort(), Object.keys(SHAPES).sort());
  for (const { name, path } of recorded.cases) {
    const segments = drawnPath(SHAPES[name], undefined, { direction: "ltr" });
    assert.ok(segments, name);
    // A trimmed outline shows from where the path begins.
    const [begin, start] = [segments[0], segment(path[0])];
    assert.ok(Math.hypot(begin.x - start.x, begin.y - start.y) < 0.01, `${name} starts elsewhere`);
    near(segments, path.map(segment), name);
  }
});

test("a clip to a composed shape is its outline in shares of the box", () => {
  const clips = (shape, more) => styleOf(converted("View.clipShape(_:style:)", { shape }, more), "clipShape")?.clips;
  const size = { width: 100, height: 60 };
  for (const name of ["capsule inset", "scale", "transform", "size at a corner"]) {
    const expected = recorded.cases.find((one) => one.name === name).path.map(segment);
    near(percent(clips(SHAPES[name], { size })[0].shape.boxPath.segments, 100, 60), expected, name);
  }
  // The points follow from the laid-out size, so without it the shape stays open.
  assert.equal(clips(SHAPES.scale), undefined);
  assert.match(converted("View.clipShape(_:style:)", { shape: SHAPES.scale }).unresolvedStyle[0].reason, /laid-out size/);
  const background = converted("View.background(_:in:fillStyle:)", { style: v([255, 0, 0, 255]), shape: SHAPES["circle inset"] }, { size });
  assert.equal(styleOf(background, "boxShape").clips.length, 1);
});

test("the other makers of a composed shape say the same", () => {
  const same = (one, two) => assert.deepEqual(drawnPath(one), drawnPath(two));
  const shape = soft;
  same(api("OffsetShape.init(shape:offset:)", { shape, offset: sides(3, 4) }), on(soft, "Shape.offset(x:y:)", { x: dp(3), y: dp(4) }));
  same(api("RotatedShape.init(shape:angle:anchor:)", { shape, angle: degrees(30) }), on(soft, "Shape.rotation(_:anchor:)", { angle: degrees(30) }));
  same(api("ScaledShape.init(shape:scale:anchor:)", { shape, scale: v({ width: v(0.5), height: v(0.5) }) }), SHAPES.scale);
  same(api("TransformedShape.init(shape:transform:)", { shape: rectangle, transform: slanted }), SHAPES.transform);
  same(api("AnyShape.init(_:)", { shape }), soft);
});

test("a shape that is not known says so", () => {
  for (const [path, value] of [["View.clipShape(_:style:)", {}], ["View.background(_:in:fillStyle:)", { style: v([255, 0, 0, 255]) }]]) {
    const { unresolvedStyle } = converted(path, { ...value, shape: api("SomeShape.init()") });
    assert.match(unresolvedStyle[0].reason, /Unknown SDK value SwiftUICore.SomeShape/);
  }
});

test("two shapes combine in one path, or in two clips for what both cover", () => {
  const size = { width: 100, height: 60 };
  const left = on(rectangle, "Shape.size(width:height:)", { width: dp(60), height: dp(60) });
  const clips = (name, other, more) => styleOf(converted("View.clipShape(_:style:)", { shape: on(left, `Shape.${name}(_:eoFill:)`, { other, ...more }) }, { size }), "clipShape")?.clips;
  assert.equal(clips("intersection", circle).length, 2);
  const [union] = clips("union", circle);
  assert.equal(union.shape.boxPath.fillRule, undefined);
  assert.equal(union.shape.boxPath.segments.filter(({ kind }) => kind === "move").length, 2);
  const [either] = clips("symmetricDifference", circle);
  assert.equal(either.shape.boxPath.fillRule, "evenodd");
  // A path that runs the other way round is turned, so that nothing cancels out.
  const line = (x, y) => ({ op: "lineTo", x, y });
  const given = (points) => api("Path.path(in:)", { path: v({ segments: [{ op: "moveTo", ...points[0] }, ...points.slice(1).map(({ x, y }) => line(x, y)), { op: "close" }] }) });
  const corners = [{ x: 40, y: 0 }, { x: 40, y: 60 }, { x: 100, y: 60 }, { x: 100, y: 0 }];
  const turn = (points) => {
    const segments = percent(clips("union", given(points))[0].shape.boxPath.segments, 100, 60);
    return subpaths(segments).map(({ start, parts }) => Math.sign([start, ...parts].reduce((sum, { x, y }, at, all) => sum + x * all[(at + 1) % all.length].y - all[(at + 1) % all.length].x * y, 0)));
  };
  assert.deepEqual([turn(corners), turn([...corners].reverse())], [[1, 1], [1, 1]]);
  const [, rest] = clips("subtracting", circle);
  assert.equal(rest.shape.boxPath.fillRule, "evenodd");
  assert.equal(rest.shape.boxPath.segments.filter(({ kind }) => kind === "move").length, 2);
  // An outline that crosses itself has two sides, so side by side would say something else.
  const bow = given([corners[0], corners[2], corners[1], corners[3]]);
  assert.equal(clips("union", bow), undefined);
  assert.equal(clips("intersection", bow, { eoFill: v(true) })[1].shape.boxPath.fillRule, "evenodd");
});

// ImageRenderer, macOS 26.5: `UnevenRoundedRectangle(topLeadingRadius: 30).offset(x: 20)` from
// right to left is the whole picture mirrored, while `Rectangle().offset(x: 20)` moves right.
test("a shape with a leading side is mirrored as a whole", () => {
  const box = (self, direction) => {
    const lines = linesOf(drawnPath(self, undefined, { direction })).flat();
    return [Math.min(...lines.map(({ x }) => x)), Math.max(...lines.map(({ x }) => x))].map(Math.round);
  };
  const [plain, leading] = [rectangle, uneven].map((shape) => on(shape, "Shape.offset(x:y:)", { x: dp(20) }));
  assert.deepEqual([box(plain, "ltr"), box(plain, "rtl")], [[20, 120], [20, 120]]);
  assert.deepEqual([box(leading, "ltr"), box(leading, "rtl")], [[20, 120], [-20, 80]]);
  assert.equal(drawnPath(leading), undefined);
});

test("a path that the code of the app returned is drawn as it is", () => {
  const line = v({ segments: [{ op: "moveTo", x: 10, y: 10 }, { op: "lineTo", x: 60, y: 10 }] });
  assert.deepEqual(drawnPath(api("Shape.path(in:)", { path: line })), [{ kind: "move", x: 10, y: 10 }, { kind: "line", x: 60, y: 10 }]);
});

test("a trimmed shape is the part of its path between two shares of its length", () => {
  const half = drawnPath(on(rectangle, "Shape.trim(from:to:)", { startFraction: v(0), endFraction: v(0.5) }));
  assert.deepEqual(half.map(({ x, y }) => [x, y]), [[0, 0], [100, 0], [100, 60]]);
});

// ImageRenderer, macOS 26.5: `.buttonBorder` clips to a capsule by itself and in a button, and to
// the shape that `buttonBorderShape(_:)` sets around it.
test("the border shape of a button comes from around it", () => {
  const clip = (buttonBorderShape) => converted("View.clipShape(_:style:)", { shape: v({ api: "SwiftUI.Shape.buttonBorder" }) }, { environment: { buttonBorderShape } });
  assert.equal(styleOf(clip(null), "borderTopLeftRadius").value, 9999);
  assert.equal(styleOf(clip(rounded(8).value), "borderTopLeftRadius").value, 8);
  assert.match(clip(undefined).unresolvedStyle[0].reason, /buttonBorderShape/);
  // `ButtonBorderShape.roundedRectangle` has corners of 7 points on macOS at every control size.
  const shape = v({ api: "SwiftUI.ButtonBorderShape.roundedRectangle" });
  const made = convertElement([{ platform: "macOS", path: S + "View.clipShape(_:style:)", value: { shape }, from }]);
  assert.equal(styleOf(made, "borderTopLeftRadius").value, 7);
});

// ImageRenderer, macOS 26.5: the same pictures as `RoundedRectangle(cornerRadius: radius - distance)`
// for the smallest distance to the container's edges, and as `Rectangle` without a container shape.
test("a container relative shape follows the shape of its container", () => {
  const radius = (containerShape) => {
    const made = converted("View.clipShape(_:style:)", { shape: api("ContainerRelativeShape.init()") }, { environment: { containerShape } });
    return styleOf(made, "borderTopLeftRadius")?.value ?? made.unresolvedStyle[0].reason;
  };
  assert.equal(radius({ cornerRadius: dp(24), distance: dp(5) }), 19);
  assert.equal(radius({ cornerRadius: dp(24), distance: dp(30) }), 0);
  assert.equal(radius(null), 0);
  assert.match(radius(undefined), /containerShape/);
});

// The SDK probe in .github/pr-evidence/apple-path-inputs uses these same
// arguments. A call contributes both declarations at the call site.
test("a Bezier dash changes both properties in source order and an explicit clear removes the pattern", () => {
  for (const [platform, base] of [["macOS", "AppKit.NSBezierPath."], ["iOS", "UIKit.UIBezierPath."]]) {
    const call = (pattern, count, phase, text) => ({
      platform, path: base + "setLineDash(_:count:phase:)",
      value: { pattern: dp(pattern), count: v(count), phase: dp(phase) },
      from: { ...from, text },
    });
    const first = call([3, 4, 9], 2, 6, "prefix");
    const second = call([2, 5, 3], 3, -1, "odd");
    const off = call([], 0, 0, "clear");
    const width = { platform, path: base + "lineWidth", ...dp(3), from };
    const cases = [
      [[first, width, second], second, [2, 5, 3], -1],
      [[second, width, first], first, [3, 4], 6],
      [[first, width, off], off, [], 0],
      [[first, width], first, [3, 4], 6],
    ];
    for (const [facts, winner, pattern, phase] of cases) {
      const converted = convertElement(facts);
      assert.deepEqual(converted.unresolvedStyle, []);
      const last = (name) => converted.style.findLast(({ property }) => property === name);
      const array = last("strokeDashArray");
      assert.equal(array.from.text, winner.from.text);
      assert.equal(last("strokeDashOffset").from.text, winner.from.text);
      assert.equal(last("strokeDashOffset").value.value, phase);
      assert.equal(last("strokeWidth").value.value, 3);
      if (pattern.length) assert.deepEqual(array.value.dashes, pattern.map(dp));
      else assert.deepEqual(array.value, { kind: "keyword", value: "none" });
    }
    const writes = convertNativeStyles([first, second]);
    assert.equal(writes.length, 4);
    for (const [index, write] of writes.entries()) assert.equal(write.style.from, index < 2 ? first.from : second.from);
    assert.deepEqual(convertElement([width]).style.map((s) => s.property), ["strokeWidth"]);
    for (const bad of [call([3], 2, 1, "short"), call([1, -1], 2, 0, "negative"), call([1], 1, 0, "missing")]) {
      if (bad.from.text === "missing") delete bad.value.phase;
      const result = convertElement([bad]);
      assert.ok(result.unresolvedStyle.length);
      assert.ok(result.style.every(({ value }) => value.kind === "unresolved"));
    }
  }
});

test("trim fractions and a concrete path have independent provenance and no implicit arguments", () => {
  const shape = { platform: "iOS", path: S + "Path.init(ellipseIn:)", value: { rect: v({ x: 3, y: 4, width: 40, height: 32 }) }, from };
  const trim = { platform: "iOS", path: S + "Path.trimmedPath(from:to:)", value: { from: v(0.25), to: v(0.75) }, from: { ...from, text: "trim" } };
  for (const facts of [[shape, trim], [trim, shape]]) {
    const result = convertElement(facts);
    assert.deepEqual(result.unresolvedStyle, []);
    assert.equal(styleOf(result, "pathTrimStart").value, 0.25);
    assert.equal(styleOf(result, "pathTrimEnd").value, 0.75);
    assert.equal(styleOf(result, "pathData").clips[0].shape.path.segments[0].x, 43);
    for (const style of result.style) assert.equal(style.from.text, style.property === "pathData" ? "test" : "trim");
  }
  assert.deepEqual(convertElement([shape]).style.map((s) => s.property), ["pathData"]);
  for (const value of [{}, { from: v(0.2) }, { to: v(0.7) }, { from: dp(0), to: v(1) }])
    assert.ok(convertElement([{ ...trim, value }]).unresolvedStyle.length);
});

test("an AppKit path needs a known axis and keeps the SDK winding and join names separate", () => {
  const fact = (name, value) => ({ platform: "macOS", path: "AppKit.NSBezierPath." + name, value, from });
  const path = fact("init(rect:)", { rect: v({ x: 3, y: 4, width: 40, height: 32 }) });
  assert.ok(convertElement([path]).unresolvedStyle.length);
  const key = (name) => ({ api: "AppKit.NSBezierPath." + name });
  const result = convertElement([
    { ...path, yAxis: "down" },
    fact("windingRule", key("WindingRule.evenOdd")),
    fact("lineJoinStyle", key("LineJoinStyle.bevel")),
    fact("lineCapStyle", key("LineCapStyle.square")),
    fact("miterLimit", 6),
  ]);
  assert.deepEqual(result.unresolvedStyle, []);
  assert.equal(styleOf(result, "fillRule").value, "evenodd");
  assert.equal(styleOf(result, "strokeLineCap").value, "square");
  assert.equal(styleOf(result, "strokeLineJoin").value, "bevel");
  assert.equal(styleOf(result, "strokeMiterlimit").value, 6);
  assert.equal(styleOf(result, "pathData").clips[0].shape.path.segments.length, 5);
});

const contextCall = (platform, filter, extra = {}) => ({
  platform, path: S + "GraphicsContext.addFilter(_:options:)",
  value: { filter, ...extra }, from: { ...from, text: "context.addFilter" },
});

test("a context filter belongs to its drawing call, with the same meaning under both SDK spellings", () => {
  for (const [platform, prefix] of [["iOS", "GraphicsContext.Filter."], ["macOS", "GraphicsContext."]]) {
    const opacity = { platform, path: S + "GraphicsContext.opacity", value: 0.75, from };
    for (const [name, args, expected] of [
      ["alphaThreshold(min:max:color:)", { min: v(0.25) }, [{ kind: "alphaThreshold", min: 0.25, max: 1, color: "#000000ff" }]],
      ["contrast(_:)", { amount: v(1.25) }, [{ kind: "contrast", amount: 1.25 }]],
      ["saturation(_:)", { amount: v(1.25) }, [{ kind: "saturate", amount: 1.25 }]],
      ["brightness(_:)", { amount: v(-0.25) }, [{ kind: "brightness", amount: 0.666667 }, { kind: "contrast", amount: 1.5 }]],
      ["grayscale(_:)", { amount: v(0.25) }, [{ kind: "grayscale", amount: 0.25 }]],
      ["colorInvert(_:)", {}, [{ kind: "invert", amount: 1 }]],
      ["hueRotation(_:)", { angle: degrees(-15) }, [{ kind: "hueRotate", degrees: -15 }]],
      ["blur(radius:options:)", { radius: dp(3), options: v([]) }, [{ kind: "blur", radius: dp(3) }]],
    ]) {
      const filter = api(prefix + name, args);
      for (const supplied of [{}, { options: v([]) }]) {
        const owner = contextCall(platform, filter, supplied);
        const result = convertElement([opacity, owner]);
        assert.deepEqual(result.unresolvedStyle, []);
        assert.deepEqual(styleOf(result, "filter"), { kind: "filters", operations: expected });
        assert.equal(result.style.find((s) => s.property === "filter").from.text, owner.from.text);
        assert.deepEqual(styleOf(result, "opacity"), styleOf(convertElement([opacity]), "opacity"));
      }
      const detached = { platform, path: S + prefix + name, value: args, from };
      assert.equal(styleOf(convertElement([opacity, detached]), "filter")?.operations, undefined);
    }
    assert.equal(styleOf(convertElement([opacity]), "filter"), undefined);
  }
});

// Context filters run last-added first. Until a single declaration can
// represent the stack, keep both sources unresolved in either order.
test("repeated addFilter calls cannot overwrite one another", () => {
  const call = (name) => ({
    ...contextCall("iOS", api("GraphicsContext.Filter." + name + "(_:)", { amount: v(0.3) })),
    from: { ...from, text: name },
  });
  const a = call("contrast");
  const b = call("brightness");
  for (const facts of [[a, b], [b, a]]) {
    const result = convertElement(facts);
    assert.equal(result.style.length, 0);
    assert.deepEqual(result.unresolvedStyle.map((s) => s.text), facts.map((f) => f.from.text));
    assert.equal(styleOf(convertElement(facts.slice(1)), "filter").kind, "filters");
  }
});

test("context options, filter options and constructor identity cannot be discarded", () => {
  const make = (name, args) => api("GraphicsContext.Filter." + name, args);
  const cast = (extra) => make("shadow(color:radius:x:y:blendMode:options:)", {
    color: v([20, 30, 40, 128]), radius: dp(3), y: dp(-2), ...extra,
  });
  const good = cast({ blendMode: api("GraphicsContext.BlendMode.normal"), options: v([]) });
  const owner = (filter, extra) => contextCall("iOS", filter, extra);
  const result = convertElement([owner(good)]);
  assert.deepEqual(result.unresolvedStyle, []);
  assert.deepEqual(styleOf(result, "filter").operations, [
    { kind: "dropShadow", x: dp(0), y: dp(-2), blur: dp(6), color: "#141e2880" },
  ]);
  for (const invalid of [
    { ...owner(good), value: {} },
    owner(good, { options: v(["linearColor"]) }),
    owner(good, { options: dp([]) }),
    owner(good, { options: v(null) }),
    owner(good, { extra: v(true) }),
    owner(v({ amount: v(0.25), sdkType: "contextContrast" })),
    owner(v({ amount: v(0.25) })),
    owner(api("Angle.degrees(_:)", { degrees: v(45) })),
    owner(make("contrast(_:)", {})),
    owner(make("contrast(_:)", { amount: dp(1) })),
    owner(make("grayscale(_:)", { amount: v(1.01) })),
    owner(make("blur(radius:options:)", { radius: dp(2), options: v(["opaque"]) })),
    owner(cast({ options: v(["shadowAbove"]) })),
    owner(cast({ blendMode: api("GraphicsContext.BlendMode.multiply") })),
  ]) {
    const rejected = convertElement([invalid]);
    assert.ok(rejected.unresolvedStyle.length, JSON.stringify(invalid));
    assert.equal(styleOf(rejected, "filter")?.operations, undefined);
  }
});

test("AppKit context assignments retain independent sources and disappear independently", () => {
  const set = (name, value) => ({
    platform: "macOS", path: "AppKit.NSGraphicsContext." + name,
    value: { api: "AppKit." + value }, from: { ...from, text: name },
  });
  const composite = set("compositingOperation", "NSCompositingOperation.sourceAtop");
  const sampling = set("imageInterpolation", "NSImageInterpolation.high");
  for (const [owner, property, value, other] of [
    [composite, "blendMode", "source-atop", sampling],
    [sampling, "imageSampling", "high-quality", composite],
  ]) {
    const result = convertElement([other, owner]);
    assert.deepEqual(result.unresolvedStyle, []);
    assert.deepEqual(styleOf(result, property), { kind: "keyword", value });
    assert.equal(result.style.find((s) => s.property === property).from.text, owner.from.text);
    assert.equal(styleOf(convertElement([other]), property), undefined);
    for (const bad of [other.value, { api: owner.value.api + "Unknown" }, 123, null]) {
      const rejected = convertElement([{ ...owner, value: bad }]);
      assert.ok(rejected.unresolvedStyle.length);
      assert.notEqual(styleOf(rejected, property)?.kind, "keyword");
    }
  }
});
