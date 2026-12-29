// UIKit, AppKit, SwiftUI, Core Animation and attributed string inputs. Expected values come
// from the SDK headers, from developer.apple.com, or from the values that
// scripts/platforms/apple-values.swift reads from the running system; each group says which.
import assert from "node:assert/strict";
import test from "node:test";
import apple from "../../rules/input/native-inputs/apple.v1.json" with { type: "json" };
import measured from "../../rules/input/native-values/apple-measured.v1.json" with { type: "json" };
import registry from "../../rules/input/native.v1.json" with { type: "json" };
import { definingInput, nativeAliases, nativeBundles, nativeGaps, throughFamilies, problemOf } from "../../adapters/native-map/inputs.mts";
import { nativeValues, resolveValues } from "../../adapters/native-map/native-values.mts";
import { ruleFor } from "../../adapters/native-map/style-facts.mts";
import { convertElement } from "../../adapters/native-map/offline-styles.mts";
import { samples } from "./native-samples.mjs";

const from = {
  syntax: "inline",
  text: "test",
  location: { file: "test", line: 1, column: 1, start: 0, end: 4 },
};
const split = (input) => ({
  platform: input.slice(0, input.indexOf("/")),
  path: input.slice(input.indexOf("/") + 1),
});
const fact = (input, value, unit, more) => ({
  ...split(input),
  value,
  ...(unit ? { unit } : {}),
  ...more,
  from,
});
const v = (value, unit) => (unit ? { value, unit } : { value });
const dp = (value) => v(value, "dp");
const api = (name, args) => ({ api: name, ...(args ? { args } : {}) });
const short = (value) => {
  if (value.kind === "length") return value.value + value.unit;
  if (["keyword", "number", "color"].includes(value.kind)) return value.value;
  return value.operations ?? value;
};
// What a list of facts draws: the last value of each property, or its part and state.
function drawn(facts, { on, state } = {}) {
  const output = convertElement(facts.map((item) => fact(...item)));
  const target = on || state ? output.parts?.find((p) => p.on === on && p.state === state) : output;
  assert(target, "no such part or state");
  assert.deepEqual(
    target.unresolvedStyle.map((item) => item.reason),
    [],
  );
  return Object.fromEntries(target.style.map(({ property, value }) => [property, short(value)]));
}
const reasons = (...facts) =>
  convertElement(facts.map((item) => fact(...item))).unresolvedStyle.map((item) => item.reason);

const V = "iOS/SwiftUICore.View.";
const U = "iOS/UIKit.";
const A = "macOS/AppKit.";
const L = "iOS/QuartzCore.CALayer.";
const K = U + "NSAttributedString.Key.";
const RED = [255, 0, 0, 255];
const light = { environment: { contentSize: "large", colorScheme: "light" } };
const dark = { environment: { contentSize: "large", colorScheme: "dark" } };

test("fonts: system sizes, weights and text styles of the Human Interface Guidelines", () => {
  // https://developer.apple.com/design/human-interface-guidelines/typography#Specifications
  const style = (platform, name) =>
    platform === "iOS"
      ? [
          U + "UILabel.font",
          api("UIKit.UIFont.preferredFont(forTextStyle:)", {
            style: v(api("UIKit.UIFont.TextStyle." + name)),
          }),
          undefined,
          light,
        ]
      : [
          A + "NSControl.font",
          api("AppKit.NSFont.preferredFont(forTextStyle:options:)", {
            style: v(api("AppKit.NSFont.TextStyle." + name)),
          }),
          undefined,
          light,
        ];
  for (const [platform, name, size, weight, line] of [
    ["iOS", "largeTitle", 34, 400, 41],
    ["iOS", "title1", 28, 400, 34],
    ["iOS", "headline", 17, 600, 22],
    ["iOS", "body", 17, 400, 22],
    ["iOS", "callout", 16, 400, 21],
    ["iOS", "footnote", 13, 400, 18],
    ["iOS", "caption2", 11, 400, 13],
    ["macOS", "largeTitle", 26, 400, 32],
    ["macOS", "headline", 13, 700, 16],
    ["macOS", "body", 13, 400, 16],
    ["macOS", "caption1", 10, 400, 13],
  ]) {
    const { fontLeading, ...font } = drawn([style(platform, name)]);
    assert.deepEqual(font, { fontSize: size + "dp", fontFamily: "system-ui", fontWeight: weight }, platform + " " + name);
    // The gap fills the font, 1.1777 of its size high, up to the line height of the guidelines.
    assert.ok(Math.abs(Number.parseFloat(fontLeading) + size * 1.177734 - line) < 0.02, `${platform} ${name}: ${fontLeading}`);
  }
  const system = (name, args) => [U + "UILabel.font", api("UIKit.UIFont." + name, args)];
  assert.equal(
    drawn([
      system("systemFont(ofSize:weight:)", {
        fontSize: dp(20),
        weight: v(api("UIKit.UIFont.Weight.semibold")),
      }),
    ]).fontWeight,
    600,
  );
  assert.equal(
    drawn([
      system("monospacedSystemFont(ofSize:weight:)", {
        fontSize: dp(12),
        weight: v(api("UIKit.UIFont.Weight.regular")),
      }),
    ]).fontFamily,
    "ui-monospace",
  );
  // A size of 0 asks for the platform's default, which the call does not state.
  assert.equal(reasons(system("systemFont(ofSize:)", { fontSize: dp(0) })).length, 1);
  // Without the text size setting a text style has no size.
  assert.match(
    reasons([
      U + "UILabel.font",
      api("UIKit.UIFont.preferredFont(forTextStyle:)", {
        style: v(api("UIKit.UIFont.TextStyle.body")),
      }),
    ])[0],
    /contentSize/,
  );
});

test("a weight modifier wins over the font's weight in either order", () => {
  // Measured with ImageRenderer on macOS 26.5: both orders are as wide as a light font.
  const font = [V + "font(_:)", api("SwiftUICore.Font.title"), undefined, light];
  const weight = [V + "fontWeight(_:)", "light"];
  for (const order of [
    [font, weight],
    [weight, font],
  ])
    assert.equal(drawn(order).fontWeight, 300);
  const bold = [V + "bold(_:)", { isActive: v(true) }];
  assert.equal(drawn([font, bold, weight]).fontWeight, 300);
  assert.equal(drawn([font, weight, bold]).fontWeight, 300);
  // The modifier nearer to the text wins over a later one.
  assert.equal(drawn([[V + "fontWeight(_:)", "semibold"], weight]).fontWeight, 600);
  // `bold()` of a body font is semibold, of a title bold.
  assert.equal(
    drawn([[V + "font(_:)", api("SwiftUICore.Font.body"), undefined, light], bold]).fontWeight,
    600,
  );
  assert.equal(drawn([font, bold]).fontWeight, 700);
  // `italic(false)` does not undo an italic font.
  const italic = [V + "font(_:)", { size: dp(17), italic: v(true) }];
  assert.equal(drawn([italic, [V + "italic(_:)", { isActive: v(false) }]]).fontStyle, "italic");
});

test("colors: appearance variants, color spaces, mixing and alpha", () => {
  const text = (value, more) => drawn([[U + "UILabel.textColor", value, undefined, more]]).color;
  assert.equal(text(api("UIKit.UIColor.systemBlue"), light), "#0088ffff");
  assert.equal(text(api("UIKit.UIColor.systemBlue"), dark), "#0091ffff");
  // UIColor.h: "brownColor: 0.6, 0.4, 0.2 RGB", "orangeColor: 1.0, 0.5, 0.0 RGB".
  assert.equal(text(api("UIKit.UIColor.brown")), "#996633ff");
  assert.equal(text(api("UIKit.UIColor.orange")), "#ff8000ff");
  assert.equal(
    text(
      api("UIKit.UIColor.withAlphaComponent(_:)", {
        self: v(api("UIKit.UIColor.red")),
        alpha: v(0.5),
      }),
    ),
    "#ff000080",
  );
  // Asked of an iPhone with iOS 26.5: a share of the color's own alpha, and for a color of a label
  // another one of a label.
  const prominence = (color, step) => text(api("UIKit.UIColor.withProminence(_:)", { self: v(api(color)), prominence: v(api(`UIKit.UIColor.Prominence.${step}`)) }), light);
  assert.deepEqual(["primary", "secondary", "tertiary", "quaternary"].map((step) => prominence("UIKit.UIColor.red", step)), ["#ff0000ff", "#ff000080", "#ff000040", "#ff00002e"]);
  assert.deepEqual(["primary", "quaternary"].map((step) => prominence("UIKit.UIColor.secondaryLabel", step)), ["#000000ff", "#3c3c432d"]);
  // Read back with `NSColor.usingColorSpace(.sRGB)`.
  assert.equal(
    drawn([
      [
        A + "NSTextField.textColor",
        api("AppKit.NSColor.init(red:green:blue:alpha:)", {
          red: v(0.2),
          green: v(0.5),
          blue: v(0.8),
          alpha: v(1),
        }),
      ],
    ]).color,
    "#3380ccff",
  );
  assert.equal(
    drawn([[A + "NSTextField.textColor", api("AppKit.NSColor.systemBlue"), undefined, light]])
      .color,
    "#0088ffff",
  );
  const ink = (value) => drawn([[V + "foregroundStyle(_:)", { style: v(value) }]]).color;
  // Read with `Color.resolve(in:)`.
  assert.equal(
    ink(
      api("SwiftUICore.Color.init(hue:saturation:brightness:opacity:)", {
        hue: v(0.1),
        saturation: v(0.5),
        brightness: v(0.8),
        opacity: v(1),
      }),
    ),
    "#cca366ff",
  );
  assert.equal(
    ink(
      api("SwiftUICore.Color.mix(with:by:in:)", {
        self: v(RED),
        rhs: v([0, 0, 255, 255]),
        fraction: v(0.5),
      }),
    ),
    "#8c53a2ff",
  );
  // A dynamic color needs the appearance.
  assert.equal(reasons([U + "UILabel.textColor", api("UIKit.UIColor.systemBlue")]).length, 1);
});

test("Core Animation: border, shadow, masked corners and y axis of CALayer.h", () => {
  // "The border is drawn inset from the receiver's bounds"; "borderColor defaults to opaque black".
  assert.deepEqual(drawn([[L + "borderWidth", 2, "dp"]]), {
    outlineColor: "#000000ff",
    outlineStyle: "solid",
    outlineWidth: "2dp",
    outlineOffset: "-2dp",
  });
  assert.equal(
    drawn([
      [L + "borderWidth", 2, "dp"],
      [L + "borderColor", RED],
    ]).outlineColor,
    "#ff0000ff",
  );
  // Defaults: opaque black, offset (0, -3), radius 3. The radius is a standard deviation.
  assert.deepEqual(drawn([[L + "shadowOpacity", 0.5]]).filter, [
    { kind: "dropShadow", x: dp(0), y: dp(-3), blur: dp(6), color: "#00000080" },
  ]);
  const corners = [
    [L + "cornerRadius", 8, "dp"],
    [L + "maskedCorners", ["layerMinXMinYCorner", "layerMaxXMinYCorner"]],
  ];
  const { borderTopLeftRadius, borderTopRightRadius, borderBottomLeftRadius } = drawn(corners);
  assert.deepEqual(
    [borderTopLeftRadius, borderTopRightRadius, borderBottomLeftRadius],
    ["8dp", "8dp", "0dp"],
  );
  // An AppKit layer's y axis points up unless the superview is flipped.
  const mac = L.replace("iOS", "macOS");
  const one = [
    [mac + "cornerRadius", 8, "dp"],
    [mac + "maskedCorners", ["layerMinXMinYCorner"]],
  ];
  assert.equal(reasons(...one).length, 1);
  assert.equal(
    drawn(one.map(([a, b, c]) => [a, b, c, { yAxis: "down" }])).borderTopLeftRadius,
    "8dp",
  );
  // NSView.h: degrees, counterclockwise about the frame's origin.
  const turn = (more) => drawn([[A + "NSView.frameRotation", 30, undefined, more]]);
  assert.deepEqual(turn(), {
    transform: [{ rotate: { degrees: -30 } }],
    transformOriginX: "0percent",
    transformOriginY: "100percent",
  });
  assert.deepEqual(turn({ yAxis: "down" }), {
    transform: [{ rotate: { degrees: 30 } }],
    transformOriginX: "0percent",
    transformOriginY: "0percent",
  });
  assert.equal(drawn([[L + "allowsGroupOpacity", false]]).opacityCompositing, "per-draw");
});

test("matrices follow CGAffineTransform.h and CATransform3D.h", () => {
  const C = "CoreFoundation.CGAffineTransform.";
  const matrix = (value) => drawn([[U + "UIView.transform", value]]).transform[0];
  assert.deepEqual(
    matrix(
      api(C + "init(a:b:c:d:tx:ty:)", { a: v(1), b: v(2), c: v(3), d: v(4), tx: v(5), ty: v(6) }),
    ),
    { matrix: { a: 1, b: 2, c: 3, d: 4, e: 5, f: 6 } },
  );
  // "t' = [ cos(angle) sin(angle) -sin(angle) cos(angle) 0 0 ]"
  assert.deepEqual(
    matrix(api(C + "init(rotationAngle:)", { rotationAngle: v(Math.PI / 2) })).matrix3d,
    [0, 1, 0, 0, -1, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1],
  );
  // "t' = [ 1 0 0 1 tx ty ] * t": the translation is scaled too.
  const scaled = api(C + "init(scaleX:y:)", { scaleX: v(2), y: v(3) });
  assert.deepEqual(
    matrix(api(C + "translatedBy(x:y:)", { self: v(scaled), x: v(5), y: v(7) })).matrix3d.slice(
      12,
      14,
    ),
    [10, 21],
  );
  const undone = api(C + "concatenating(_:)", {
    self: v(scaled),
    t2: v(api(C + "inverted()", { self: v(scaled) })),
  });
  assert.deepEqual(matrix(undone).matrix3d, [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]);
  // A projection keeps x, y and w of a 4 by 4 matrix, about the top leading corner.
  const far = [1, 0, 0, 0.5, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1];
  const m = Object.fromEntries(
    far.map((n, i) => ["m" + (Math.floor(i / 4) + 1) + ((i % 4) + 1), v(n)]),
  );
  const names = Object.keys(m)
    .map((name) => name + ":")
    .join("");
  const projection = api("SwiftUICore.ProjectionTransform.init(_:)", {
    m: v(api("QuartzCore.CATransform3D.init(" + names + ")", m)),
  });
  assert.deepEqual(
    drawn([["iOS/SwiftUI.View.projectionEffect(_:)", { transform: v(projection) }]]),
    {
      transform: [{ matrix3d: far }],
      transformOriginX: "0percent",
      transformOriginY: "0percent",
    },
  );
});

test("SwiftUI filters and shadows match what its renderer draws", () => {
  // SwiftUI adds the brightness: 0.25 of black is 0.25 grey. (x - 0.5) * c + 0.5, then * b.
  const [contrast, brightness] = drawn([[V + "brightness(_:)", 0.25]]).filter;
  const apply = (x) => ((x - 0.5) * contrast.amount + 0.5) * brightness.amount;
  for (const x of [0, 0.3, 0.75]) assert(Math.abs(apply(x) - (x + 0.25)) < 1e-5);
  const down = drawn([[V + "brightness(_:)", -0.25]]).filter;
  assert(Math.abs((0.8 * down[0].amount - 0.5) * down[1].amount + 0.5 - 0.55) < 1e-5);
  // "color: The shadow's color" defaults to black at 33 percent; the radius is a deviation.
  assert.deepEqual(drawn([[V + "shadow(color:radius:x:y:)", { radius: dp(4) }]]).filter, [
    { kind: "dropShadow", x: dp(0), y: dp(0), blur: dp(8), color: "#00000054" },
  ]);
  // Filters join in modifier order.
  assert.deepEqual(
    drawn([
      [V + "saturation(_:)", 0.5],
      [V + "contrast(_:)", 2],
    ]).filter.map((f) => f.kind),
    ["saturate", "contrast"],
  );
});

test("a later modifier that paints outside an effect stays unresolved instead of joining it", () => {
  const background = [V + "background(_:ignoresSafeAreaEdges:)", { style: v(RED) }];
  assert.match(reasons([V + "opacity(_:)", 0.5], background)[0], /wrapper node/);
  assert.deepEqual(drawn([background, [V + "opacity(_:)", 0.5]]), {
    background: "#ff0000ff",
    opacity: 0.5,
    opacityCompositing: "per-draw",
  });
});

test("opacity fades each drawing of a view, and a view that is a group before that as one picture", () => {
  const [faded, group] = [[V + "opacity(_:)", 0.5], [V + "compositingGroup()", {}]];
  const compositing = (...facts) => drawn(facts).opacityCompositing;
  assert.equal(compositing(faded), "per-draw");
  assert.equal(compositing(group, faded), "group");
  assert.equal(compositing(faded, group), "per-draw");
  assert.equal(drawn([group]).isolation, "isolate");
  assert.equal(compositing([V + "drawingGroup(opaque:colorMode:)", { opaque: v(false) }], faded), "group");
  // An opaque group has black where the view is clear.
  assert.equal(reasons([V + "drawingGroup(opaque:colorMode:)", { opaque: v(true) }]).length, 1);
});

test("a layer with a flipped geometry mirrors its content and not itself", () => {
  const flipped = (value) => convertElement([fact("iOS/QuartzCore.CALayer.isGeometryFlipped", value)]);
  const [part] = flipped(true).parts;
  assert.equal(part.on, "content");
  assert.deepEqual(part.style[0].value.operations, [{ scale: { x: 1, y: -1, z: 1 } }]);
  assert.deepEqual(flipped(false).parts, [{ on: "content", style: [], unresolvedStyle: [] }]);
});

test("a mask is the outline of its shape or the opacities of its gradient", () => {
  const mask = (value) => [V + "mask(_:)", { mask: v(value) }];
  const circle = api("SwiftUICore.Circle.init()");
  assert.deepEqual(drawn([mask(circle)]), drawn([[V + "clipShape(_:style:)", { shape: v(circle) }]]));
  const point = (name) => v(api("SwiftUICore.UnitPoint." + name));
  const colors = v([[255, 0, 0, 255], [0, 0, 255, 0]]);
  const fade = api("SwiftUICore.LinearGradient.init(colors:startPoint:endPoint:)", { colors, startPoint: point("leading"), endPoint: point("trailing") });
  const { maskLayers } = drawn([mask(fade)]);
  assert.deepEqual(maskLayers.layers[0].paint.stops, [{ color: "#000000ff" }, { color: "#00000000" }]);
  // A shadow after the mask falls outside it, and so does a background.
  const shadow = [V + "shadow(color:radius:x:y:)", { color: v(RED), radius: dp(4) }];
  assert.match(reasons(mask(fade), shadow)[0], /already clipped/);
  assert.match(reasons(mask(fade), [V + "background(_:ignoresSafeAreaEdges:)", { style: v(RED) }])[0], /wrapper node/);
});

test("the gradient of a color begins lighter when it is dark, and ends darker when it is light", () => {
  // The colors that `ImageRenderer` drew on macOS 26.5 at the two ends, and in the middle of the first.
  const paint = (color, name = "SwiftUICore.Color.gradient") => drawn([[V + "background(_:ignoresSafeAreaEdges:)", { style: v(api(name, { self: v(color) })) }]]).fillLayers.layers[0].paint;
  assert.deepEqual(paint([51, 102, 204, 255]).stops.map(({ color }) => color), ["#5f8de9ff", "#3366ccff", "#3366ccff"]);
  assert.deepEqual(paint([255, 255, 255, 255]).stops.map(({ color }) => color), ["#ffffffff", "#ffffffff", "#e6e6e6ff"]);
});

test("shapes: rounded boxes are corner radii and a clip, circles are inscribed", () => {
  const clip = (shape) => drawn([[V + "clipShape(_:style:)", { shape: v(shape) }]]);
  const rounded = clip(
    api("SwiftUICore.RoundedRectangle.init(cornerRadius:style:)", { cornerRadius: dp(12) }),
  );
  // "style: RoundedCornerStyle = .continuous"
  assert.deepEqual(
    [rounded.borderTopLeftRadius, rounded.cornerTopLeftShape, rounded.overflowX],
    ["12dp", "continuous", "clip"],
  );
  assert.deepEqual(clip(api("SwiftUICore.Circle.init()")).clipShape.clips, [
    { shape: { circle: { radius: "closestSide" } } },
  ]);
  const uneven = api(
    "SwiftUICore.UnevenRoundedRectangle.init(topLeadingRadius:bottomLeadingRadius:bottomTrailingRadius:topTrailingRadius:style:)",
    { topLeadingRadius: dp(9) },
  );
  const on = (direction) =>
    drawn([[V + "clipShape(_:style:)", { shape: v(uneven) }, undefined, { direction }]]);
  assert.deepEqual(
    [on("ltr").borderTopLeftRadius, on("rtl").borderTopRightRadius, on("rtl").borderTopLeftRadius],
    ["9dp", "9dp", "0dp"],
  );
});

test("arguments a call leaves out take the values of the declaration", () => {
  // `init(alignment: VerticalAlignment = .center, spacing: CGFloat? = nil, …)`
  const stack = convertElement([
    fact("iOS/SwiftUICore.HStack.init(alignment:spacing:content:)", {}),
  ]);
  assert.deepEqual(
    stack.style.slice(0, 2).map(({ value }) => value.value),
    ["row", "center"],
  );
  assert.match(stack.unresolvedStyle[0].reason, /platform's own spacing/);
  assert.deepEqual(drawn([["iOS/SwiftUICore.ZStack.init(alignment:content:)", undefined]]), {
    direction: "overlay",
    justifyContent: "center",
    alignItems: "center",
  });
  assert.deepEqual(drawn([[V + "border(_:width:)", { content: v(RED) }]]), {
    outlineStyle: "solid",
    outlineWidth: "1dp",
    outlineOffset: "-1dp",
    outlineColor: "#ff0000ff",
  });
  assert.deepEqual(drawn([[V + "offset(x:y:)", { y: dp(4) }]]).transform, [
    { translate: { x: dp(0), y: dp(4) } },
  ]);
  // "The default shape is Capsule": Applying Liquid Glass to custom views.
  assert.equal(drawn([[V + "glassEffect(_:in:)", undefined]]).borderTopLeftRadius, "9999dp");
  // A default never replaces a given argument.
  assert.equal(
    drawn([
      [
        "iOS/SwiftUICore.VStack.init(alignment:spacing:content:)",
        { alignment: v("leading"), spacing: dp(4) },
      ],
    ]).alignItems,
    "start",
  );
});

test("attributed strings and paragraph styles", () => {
  // NSAttributedString.h: a pattern alone draws nothing; strokeWidth is a percentage of the
  // font size, "negative values for stroke and fill".
  assert.deepEqual(drawn([[K + "underlineStyle", ["single", "patternDash"]]]), {
    textDecorationLine: "underline",
    textDecorationStyle: "dashed",
  });
  assert.equal(drawn([[K + "underlineStyle", ["patternDash"]]]).textDecorationLine, "none");
  // NSAttributedString.h: `byWord` draws the line only under the words. A label, a drawn
  // string and TextKit 2 draw it through the spaces too (measured, `text-underlined-words`).
  for (const key of ["underlineStyle", "strikethroughStyle"]) {
    const owned = (owner) => convertElement([{ platform: "iOS", path: `UIKit.NSAttributedString.Key.${key}`, value: ["single", "byWord"], owner, from }]);
    const skips = (owner) => owned(owner).style.some(({ property }) => property === "textDecorationSkipSpaces");
    assert.deepEqual([skips("NSLayoutManager"), skips("UILabel"), skips(undefined)], [true, false, false]);
  }
  // NSFontDescriptor.h: "Glyph advancement"; 0 leaves the advances of the font.
  assert.deepEqual(drawn([[U + "UIFontDescriptor.AttributeName.fixedAdvance", 9, "dp"]]), {
    fixedGlyphAdvance: "9dp",
  });
  assert.deepEqual(drawn([[U + "UIFontDescriptor.AttributeName.fixedAdvance", 0, "dp"]]), {
    fixedGlyphAdvance: "none",
  });
  assert.deepEqual(drawn([[K + "strokeWidth", -3]]), {
    textStrokeWidth: "0.03em",
    textFillColor: "currentcolor",
  });
  assert.equal(drawn([[K + "strokeWidth", 3]]).textFillColor, "#00000000");
  // NSParagraphStyle.h: a maximum of 0 is no limit; an indent of 0 or less counts from the
  // trailing margin; the first line has an indent of its own.
  const P = U + "NSMutableParagraphStyle.";
  assert.deepEqual(
    drawn([
      [P + "minimumLineHeight", 20, "dp"],
      [P + "maximumLineHeight", 0, "dp"],
    ]),
    { minLineBoxHeight: "20dp", leadingDistribution: 1, maxLineBoxHeight: "none" },
  );
  assert.deepEqual(
    drawn([
      [P + "firstLineHeadIndent", 4, "dp"],
      [P + "headIndent", 10, "dp"],
      [P + "tailIndent", -6, "dp"],
    ]),
    { textIndent: "-6dp", paddingStart: "10dp", paddingEnd: "6dp" },
  );
  assert.equal(reasons([P + "tailIndent", 200, "dp"]).length, 1);
});

test("hidden views leave a stack and keep their place elsewhere", () => {
  // UIStackView: "the stack view … removes hidden views from the layout".
  assert.deepEqual(drawn([[U + "UIView.isHidden", true, undefined, { parent: "row" }]]), {
    display: "none",
  });
  assert.equal(reasons([U + "UIView.isHidden", true]).length, 1);
});

test("setters name the state and the part they set", () => {
  const color = (value, state) => [
    U + "UIButton.setTitleColor(_:for:)",
    { color: v(value), state: v(state) },
  ];
  const facts = [color(RED, "highlighted"), color([0, 0, 255, 255], "normal")];
  assert.deepEqual(drawn(facts, { on: "title" }), { color: "#0000ffff" });
  assert.deepEqual(drawn(facts, { on: "title", state: "highlighted" }), { color: "#ff0000ff" });
  // A state that is not known must not read as the usual one.
  const unknown = convertElement([
    fact(U + "UIButton.setTitleColor(_:for:)", { color: v(RED), state: v(null) }),
  ]);
  assert.equal(JSON.stringify(unknown).includes("#ff0000ff"), false);
});

test("the appearance of a bar item holds in its own state", () => {
  const text = (color) => v({ titleTextAttributes: v({ foregroundColor: v(color) }) });
  const bars = [
    ["UITabBarAppearance.stackedLayoutAppearance", "item/title", ["selected", "focused"]],
    ["UINavigationBarAppearance.buttonAppearance", "button/title", ["highlighted", "focused"]],
  ];
  for (const [path, on, states] of bars)
    for (const state of states) {
      const facts = [[U + path, { normal: text([0, 0, 255, 255]), [state]: text(RED) }]];
      assert.deepEqual(drawn(facts, { on }), { color: "#0000ffff" });
      assert.deepEqual(drawn(facts, { on, state }), { color: "#ff0000ff" });
    }
});

test("members of a shared type mean the same on both platforms", () => {
  assert.equal(
    definingInput(A + "NSMutableParagraphStyle.lineSpacing"),
    U + "NSParagraphStyle.lineSpacing",
  );
  assert.equal(definingInput("macOS/SwiftUICore.Text.kerning(_:)"), V + "kerning(_:)");
  assert.equal(drawn([[A + "NSMutableParagraphStyle.lineSpacing", 4, "dp"]]).lineSpacing, "4dp");
  for (const { from: home, types } of apple.families)
    for (const type of types) {
      const name = throughFamilies(type + ".member", (input) => input.startsWith(home + "."));
      assert(name.startsWith(home + "."), type);
    }
});

// Structures that a sample spells member by member.
const WHOLE = {
  stroke: {
    value: api(
      "SwiftUICore.StrokeStyle.init(lineWidth:lineCap:lineJoin:miterLimit:dash:dashPhase:)",
      { lineWidth: dp(3) },
    ),
  },
  angle: { value: api("SwiftUICore.Angle.degrees(_:)", { degrees: v(45) }) },
  anchor: { value: api("SwiftUICore.UnitPoint.topLeading") },
  transform: { value: [2, 0, 0, 2, 5, 6] },
  content: { value: RED },
  fill: { value: api("SwiftUICore.FillStyle.init(eoFill:antialiased:)", { eoFill: v(true) }) },
  alignment: { value: api("SwiftUICore.Alignment.topLeading") },
  insets: {
    value: api("SwiftUICore.EdgeInsets.init(top:leading:bottom:trailing:)", {
      top: dp(1),
      leading: dp(2),
      bottom: dp(3),
      trailing: dp(4),
    }),
  },
};
// Builds a value in the form an alias takes from the defining entry's sample.
function inForm(form, value, unit, as) {
  if (!form) return { value, unit };
  if (form.is !== undefined) return {};
  // A sample of a member of an argument that this name leaves out does not apply to it.
  if (Object.keys(form.given ?? {}).some((name) => Object.keys(value ?? {}).some((key) => key.startsWith(name + ".")))) return;
  let args = value;
  if (form.arg) {
    const only =
      value?.[form.arg] ??
      WHOLE[form.arg === "style" ? (/Shape\.(stroke|fill)/.exec(as)?.[1] ?? "content") : form.arg];
    if (!only) return;
    return only;
  }
  if (form.take) args = { [form.take]: { value, ...(unit ? { unit } : {}) } };
  else if (form.rename) {
    const back = Object.fromEntries(
      Object.entries(form.rename).map(([mine, theirs]) => [theirs, mine]),
    );
    args = Object.fromEntries(
      Object.entries(value).map(([name, arg]) => [back[name] ?? name, arg]),
    );
  }
  for (const name of form.drop ?? []) args = { ...args, [name]: { value: null } };
  for (const [name, allowed] of Object.entries(form.only ?? {}))
    args = { ...args, [name]: { value: allowed[0] } };
  if (form.stateFrom) args = { ...args, [form.stateFrom]: { value: "normal" } };
  if (form.onFrom) args = { ...args, [form.onFrom]: { value: "slot" } };
  return { value: args, unit: form.take || form.rename ? undefined : unit };
}

/** The value of the defining entry with the arguments that the other name leaves out. */
function withGiven(form, value) {
  if (!form?.given || form.arg) return value;
  const given = Object.entries(form.given).map(([name, item]) => [name, { value: item }]);
  return { ...Object.fromEntries(given), ...value };
}

// The facts of the same element without which the entry is not drawn.
const companions = (rule, all) =>
  [
    ...(rule.context ?? []).filter((c) => c.when === "missing").map((c) => [c.input].flat()[0]),
    ...(rule.inherit?.inputs ?? []).slice(0, 1),
  ].map((input) => {
    const { value, unit } = all.get(input)[0];
    return rule.inherit
      ? fact(V + "font(_:)", api("SwiftUICore.Font.body"), undefined, light)
      : fact(input, value, unit);
  });

test("every alias converts like the entry that defines it", () => {
  const all = new Map();
  for (const sample of samples()) all.set(sample.input, [...(all.get(sample.input) ?? []), sample]);
  let compared = 0;
  const silent = [];
  for (const { platform, aliases } of apple.platforms)
    for (const { as, from: home = platform, value: form, inputs, on, part } of aliases) {
      const rule = ruleFor(home + "/" + as);
      assert(rule, as);
      const flipped = { yAxis: "down", direction: "ltr" };
      const mine = all.get(home + "/" + as) ?? [];
      for (const path of inputs) {
        const input = platform + "/" + path;
        assert.equal(definingInput(input), home + "/" + as, input);
        let resolved = rule.part !== undefined;
        for (const sample of form?.is === undefined ? mine : [{ value: form.is }]) {
          const given = inForm(form, sample.value, sample.unit, as);
          if (!given) continue;
          const extra = { ...flipped, ...(sample.parent ? { parent: sample.parent } : {}) };
          const others = [
            ...(sample.with ?? []).map(([name, value]) => fact(name, value)),
            ...companions(rule, all),
          ];
          const direct = convertElement(
            [
              ...others,
              { ...fact(home + "/" + as, withGiven(form, sample.value), sample.unit, extra), platform },
            ].map((f) => ({ ...f, ...(f.path === as ? { platform: home } : {}) })),
          );
          const output = convertElement([...others, fact(input, given.value, given.unit, extra)]);
          const styles = (o) =>
            [o, ...(o.parts ?? [])]
              .flatMap((p) => p.style)
              .map(({ property, value }) => [property, value]);
          const [expected, actual] = [styles(direct), styles(output)];
          if (!form?.arg) assert.deepEqual(actual, expected, input + " as " + as);
          else
            for (const [property, value] of actual)
              assert(value.kind === "unresolved" || property, input);
          if (actual.length) {
            resolved = true;
            if (on || part || (rule.on && part === undefined) || form?.onFrom)
              assert(output.parts?.length, input);
          }
        }
        if (rule.noEffect && !rule.writes?.length) resolved = true;
        if (!resolved) silent.push(input);
        compared++;
      }
    }
  assert.deepEqual(silent, []);
  assert.equal(
    compared,
    [...nativeAliases.keys()].filter((name) => /^(iOS|macOS)\//.test(name)).length,
  );
});

test("every bundle opens into inputs that are known", () => {
  for (const [input, { type }] of nativeBundles) {
    if (!/^(iOS|macOS)\//.test(input)) continue;
    const members = [
      ...registry.entries.map((e) => e.input),
      ...nativeAliases.keys(),
      ...nativeGaps.keys(),
    ];
    const homes = [
      type,
      ...apple.families.filter((f) => f.types.includes(type)).map((f) => f.from),
    ];
    assert(
      members.some((name) => homes.some((home) => name.startsWith(home + "."))),
      input + " of " + type,
    );
  }
});

test("every constant and color of the value table resolves", () => {
  let resolved = 0;
  for (const [input, entry] of nativeValues) {
    if (entry.make) continue;
    const { platform, path } = split(input);
    for (const colorScheme of ["light", "dark"]) {
      const environment = { colorScheme, contentSize: "large", accentColor: "multicolor" };
      const [{ value }] = resolveValues([{ platform, path: "x", value: api(path), environment }]);
      if (entry.constant === null) assert.equal(value, null, input);
      else
        assert(
          value !== undefined && problemOf(value) === undefined,
          input + ": " + problemOf(value),
        );
      resolved++;
    }
  }
  assert(resolved > 1000, String(resolved));
});

test("what does not convert says why, and names an input that exists", () => {
  const known = new Set([
    ...registry.entries.map((e) => e.input),
    ...registry.unconverted.map((e) => e.input),
    ...nativeAliases.keys(),
    ...nativeBundles.keys(),
    ...nativeGaps.keys(),
    ...nativeValues.keys(),
  ]);
  for (const { platform, unconverted } of apple.platforms)
    for (const { reason, needs, inputs } of unconverted) {
      assert(Object.hasOwn(registry.reasons, reason), reason);
      assert(needs, reason);
      if (reason === "component")
        assert(known.has(throughFamilies(needs, (name) => known.has(name))), needs);
      const [path] = inputs;
      const result = convertElement([fact(platform + "/" + path, 1)]);
      assert.deepEqual(result.style, [], path);
      const says = reason === "surroundings" ? /^It depends on / : /^Not converted: /;
      assert.match(result.unresolvedStyle[0].reason, says);
    }
  assert.equal(measured.schemaVersion, 1);
});

test("one path with two overloads takes a plain length, a structure or its members", () => {
  const PADDING = "iOS/SwiftUICore.View.padding(_:)";
  const dp = (value) => ({ value, unit: "dp" });
  const sides = { top: dp(1), leading: dp(2), bottom: dp(3), trailing: dp(4) };
  const insets = { api: "SwiftUICore.EdgeInsets.init(top:leading:bottom:trailing:)", args: sides };
  const each = { paddingTop: "1dp", paddingBottom: "3dp", paddingStart: "2dp", paddingEnd: "4dp" };
  assert.deepEqual(drawn([[PADDING, 16, "dp"]]), {
    paddingTop: "16dp",
    paddingBottom: "16dp",
    paddingStart: "16dp",
    paddingEnd: "16dp",
  });
  for (const value of [insets, { insets: { value: insets } }, { insets: { value: sides } }])
    assert.deepEqual(drawn([[PADDING, value]]), each);
  // The call with a set of edges is another overload, so a lone length is not read as it.
  assert.deepEqual(reasons(["iOS/SwiftUICore.View.padding(_:_:)", 16, "dp"]), [
    "Unresolved native style value or unit",
  ]);
  const scale = (value) =>
    convertElement([fact("iOS/SwiftUICore.View.scaleEffect(_:anchor:)", { scale: { value } })])
      .style[0].value.operations;
  assert.deepEqual(scale(2), [{ scale: { x: 2, y: 2 } }]);
  assert.deepEqual(scale({ width: { value: 2 }, height: { value: 3 } }), [
    { scale: { x: 2, y: 3 } },
  ]);
});

test("insets grow by the larger one of the two corners on each side", () => {
  const dp = (value) => ({ value, unit: "dp" });
  const corner = (width, height) => ({ value: { width, height } });
  const insets = (top, leading, bottom, trailing) => ({ api: "SwiftUICore.EdgeInsets.init(top:leading:bottom:trailing:)", args: { top: dp(top), leading: dp(leading), bottom: dp(bottom), trailing: dp(trailing) } });
  const grown = (self, by, edges) => {
    const value = { api: "SwiftUICore.EdgeInsets.inset(by:edges:)", args: { self: { value: self }, by: { value: by }, ...(edges ? { edges: { value: edges } } : {}) } };
    const { paddingTop, paddingStart, paddingBottom, paddingEnd } = drawn([["macOS/SwiftUICore.View.padding(_:)", value]]);
    return [paddingTop, paddingStart, paddingBottom, paddingEnd].map(parseFloat);
  };
  // Measured on macOS 26.5 and under Mac Catalyst.
  const buttons = { topLeading: corner(70, 30), topTrailing: corner(20, 44) };
  assert.deepEqual(grown(insets(10, 10, 10, 10), buttons), [54, 80, 10, 30]);
  assert.deepEqual(grown(insets(4, 50, 0, 6), buttons, "horizontal"), [4, 120, 0, 26]);
  const below = { bottomLeading: corner(9, 33), bottomTrailing: corner(25, 18) };
  assert.deepEqual(grown(insets(0, 0, 0, 0), below, ["top", "trailing"]), [0, 0, 0, 25]);
  assert.deepEqual(grown(insets(0, 0, 0, 0), below), [0, 9, 33, 25]);
});

test("a popover keeps to the room beside its source unless it may overlap it", () => {
  // dui-layout's `popover_room_layout` compares these sizes with an iPad's popovers.
  const overlap = U + "UIPopoverPresentationController.canOverlapSourceViewRect";
  const convert = (value) => drawn([[overlap, value]]);
  const none = "none";
  assert.deepEqual(convert(true), { maxWidth: none, maxHeight: none });
  const room = (...more) => ({
    kind: "lengthExpression",
    expression: {
      kind: "sum",
      terms: [
        { kind: "dimension", value: 100, unit: "percent" },
        { kind: "dimension", value: -13, unit: "px" },
        ...more,
      ],
    },
  });
  const half = {
    kind: "product",
    factors: [
      { kind: "number", value: 0.5 },
      { kind: "anchor", size: true, side: "width" },
    ],
  };
  assert.deepEqual(convert(false), { maxWidth: room(half), maxHeight: room() });
  assert.equal(reasons([overlap, "yes"]).length, 1);
});

test("replicator copies, tick marks and image scales follow the SDK headers", () => {
  // CAReplicatorLayer.h: the transform makes instance k from instance k-1 around the center;
  // the color offsets are added once per instance.
  const R = "iOS/QuartzCore.CAReplicatorLayer.";
  const [cos, sin] = [Math.cos(Math.PI / 6) * 2, Math.sin(Math.PI / 6) * 2];
  const turned = [cos, sin, 0, 0, -sin, cos, 0, 0, 0, 0, 1, 0, 12, -4, 0, 1];
  const step = {
    repeatedCopyOffsetX: "12dp",
    repeatedCopyOffsetY: "-4dp",
    repeatedCopyTurn: 30,
    repeatedCopyScale: 2,
  };
  assert.deepEqual(drawn([[R + "instanceTransform", turned]]), step);
  // A layer whose y axis points up turns and moves the other way on screen.
  const mac = R.replace("iOS", "macOS") + "instanceTransform";
  assert.deepEqual(drawn([[mac, turned]]), {
    ...step,
    repeatedCopyOffsetY: "4dp",
    repeatedCopyTurn: -30,
  });
  const skewed = [1, 0, 0, 0, 0.5, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1];
  const deep = [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 5, 1];
  for (const matrix of [skewed, deep])
    assert.equal(reasons([R + "instanceTransform", matrix]).length, 1);
  assert.deepEqual(
    drawn([
      [R + "instanceCount", 6],
      [R + "instanceAlphaOffset", -0.2],
    ]),
    { repeatedCopies: 6, repeatedCopyOpacityStep: -0.2 },
  );
  // CAReplicatorLayer.h: instanceDelay is in seconds.
  assert.deepEqual(drawn([[R + "instanceDelay", 0.25]]), { repeatedCopyDelay: 250 });
  assert.equal(reasons([R + "instanceRedOffset", 1.5]).length, 1);
  assert.equal(reasons([R + "instanceCount", 0]).length, 1);
  // NSSliderCell.h: leading is above and trailing is below; below is the default side.
  const S = A + "NSSlider.";
  for (const [side, expected] of [
    ["below", "after"],
    ["above", "before"],
    ["leading", "before"],
    ["trailing", "after"],
  ])
    assert.equal(drawn([[S + "tickMarkPosition", side]]).tickMarkSide, expected);
  assert.equal(drawn([[S + "numberOfTickMarks", 11]]).tickMarks, 11);
  assert.equal(drawn([[A + "NSLevelIndicator.numberOfTickMarks", 5]]).tickMarks, 5);
  const ticks =
    U +
    "UISlider.TrackConfiguration.init(allowsTickValuesOnly:neutralValue:enabledRange:numberOfTicks:)";
  assert.equal(
    drawn([[ticks, { numberOfTicks: v(5), allowsTickValuesOnly: v(false) }]]).tickMarks,
    5,
  );
  // A neutral value fills the track from another point, which the model does not hold.
  assert.equal(reasons([ticks, { numberOfTicks: v(5), neutralValue: v(0.5) }]).length, 1);
  // The scale of an image made from pixels is the pixels per point of its natural size.
  const image = U + "UIImage.init(cgImage:scale:orientation:)";
  assert.equal(
    drawn([[image, { cgImage: v("photo"), scale: v(2), orientation: v("up") }]]).imageResolution,
    2,
  );
  assert.equal(
    reasons([image, { cgImage: v("photo"), scale: v(2), orientation: v("sideways") }]).length,
    1,
  );
  assert.equal(
    drawn([
      [
        V.replace("View.", "Image.") + "init(decorative:scale:orientation:)",
        { cgImage: v("photo"), scale: v(3) },
      ],
    ]).imageResolution,
    3,
  );
  assert.equal(drawn([[L + "contentsScale", 2]]).imageResolution, 2);
  // CAReplicatorLayer.h: instanceColor is "the color to multiply the first instance by".
  assert.equal(drawn([[R + "instanceColor", RED]]).repeatedCopyColor, "#ff0000ff");
});

test("ignoresSafeArea names its regions, then its edges, both .all by default", () => {
  // SwiftUICore.swiftinterface: `ignoresSafeArea(_ regions: SafeAreaRegions = .all,
  // edges: Edge.Set = .all)`.
  const call = V + "ignoresSafeArea(_:edges:)";
  assert.equal(drawn([[call, {}]]).safeAreaInsets, "all");
  assert.equal(drawn([[call, { regions: v("keyboard") }]]).safeAreaInsets, "keyboard");
  assert.equal(
    drawn([[call, { regions: v("container"), edges: v("vertical") }]]).safeAreaInsets,
    "container top bottom",
  );
  assert.equal(drawn([[call, { edges: v(["leading", "top"]) }]]).safeAreaInsets, "all top start");
  assert.equal(reasons([call, { regions: v("everything") }]).length, 1);
  // The older modifier leaves out the safe area of the screen, not that of the keyboard.
  assert.equal(drawn([[V + "edgesIgnoringSafeArea(_:)", "all"]]).safeAreaInsets, "container");
});

test("a permitted popover arrow direction names the arrow edge and the side of the source", () => {
  // UIPopoverArrowDirection: `.up` is "an arrow that points upward", so the arrow is on the
  // top edge of the popover, which sits below its source; `.any` leaves the choice to UIKit.
  const permitted = U + "UIPopoverPresentationController.permittedArrowDirections";
  assert.deepEqual(drawn([[permitted, "up"]]), {
    anchorPlacement: "bottom",
    popoverArrowEdge: "top",
    placementFallbacks: "none",
  });
  assert.deepEqual(drawn([[permitted, "left"]]), {
    anchorPlacement: "right",
    popoverArrowEdge: "left",
    placementFallbacks: "none",
  });
  assert.deepEqual(drawn([[permitted, "any"]]), {
    anchorPlacement: "auto",
    popoverArrowEdge: "auto",
    placementFallbacks: "none",
  });
  assert.equal(reasons([permitted, ["up", "down"]]).length, 1);
});

test("a popover keeps the height of its arrow to its source, and takes the size its content asks for", () => {
  const permitted = U + "UIPopoverPresentationController.permittedArrowDirections";
  const height = U + "UIPopoverBackgroundViewMethods.arrowHeight()";
  const margins = (direction) => Object.entries(drawn([[height, 18, "dp", { direction: "ltr" }], [permitted, direction]])).filter(([name]) => name.startsWith("margin"));
  assert.deepEqual(["up", "down", "left", "right", "any"].map((one) => margins(one).map(([name]) => name)), [["marginTop"], ["marginBottom"], ["marginStart"], ["marginEnd"], []]);
  const size = [U + "UIViewController.preferredContentSize", { width: { value: 120, unit: "dp" }, height: { value: 60, unit: "dp" } }];
  assert.equal(drawn([size, [permitted, "up"]]).boxSizing, "content-box");
  assert.match(reasons(size)[0], /Only a popover/);
});

test("an image paint repeats a part of its image from where SwiftUI begins", () => {
  // Measured with ImageRenderer on macOS 26.5: a quarter into an image of 24 by 16 pixels at
  // two pixels a point, a tile begins 5.75 and 3.75 pixels from the corner of the shape.
  const image = { path: "tile.png", width: 24, height: 16, scale: 2 };
  const paint = (args) => ({
    style: v({ api: "SwiftUICore.ImagePaint.init(image:sourceRect:scale:)", args }),
  });
  const background = V + "background(_:ignoresSafeAreaEdges:)";
  const part = { x: 0.25, y: 0.25, width: 0.5, height: 0.5 };
  const given = { image: v(image), sourceRect: v(part), scale: v(1) };
  const [layer] = drawn([[background, paint(given)]]).fillLayers.layers;
  assert.deepEqual(layer.paint.part, [0.25, 0.25, 0.5, 0.5]);
  assert.deepEqual([layer.size.width.value, layer.size.height.value], [6, 4]);
  const { x, y } = layer.position;
  assert.deepEqual([x.offset.value, y.offset.value], [2.875, 1.875]);
  const [whole] = drawn([[background, paint({ image: v(image) })]]).fillLayers.layers;
  assert.deepEqual([whole.paint.part, whole.position.x.offset], [undefined, undefined]);
  const named = v({ api: "SwiftUICore.ShapeStyle.image(_:sourceRect:scale:)", args: { _: given.image, sourceRect: given.sourceRect, scale: given.scale } });
  assert.deepEqual(drawn([[background, { style: named }]]).fillLayers.layers, [layer]);
  // Without its pixels an image has no size.
  assert.equal(reasons([background, paint({ image: v({ path: "tile.png" }) })]).length, 1);
});

test("contentsRect and contentsCenter are unit rectangles of the contents image", () => {
  // CALayer.h: contentsRect is "a rectangle, in the unit coordinate space, that defines the
  // portion of the layer's contents that should be used"; contentsCenter "defines how the
  // layer contents are scaled": its outside keeps its size while the inside stretches.
  const one = (path, value, more) => convertElement([fact(path, value, undefined, more)]);
  const pct = (value) => ({ value, unit: "percent" });
  const crop = one(L + "contentsRect", { x: 0.5, y: 0, width: 0.5, height: 0.25 }).style[0].value;
  assert.deepEqual(crop, {
    kind: "clipShape",
    clips: [{ shape: { xywh: { x: pct(50), y: pct(0), width: pct(50), height: pct(25) } } }],
  });
  const center = one(L + "contentsCenter", { x: 0.25, y: 0.5, width: 0.5, height: 0 }).style[0]
    .value;
  assert.deepEqual(center, {
    kind: "imageSlice",
    slice: { top: pct(50), right: pct(25), bottom: pct(50), left: pct(25) },
    repeat: { x: "stretch", y: "stretch" },
  });
  // The whole image, the default, cuts nothing.
  assert.deepEqual(drawn([[L + "contentsCenter", { x: 0, y: 0, width: 1, height: 1 }]]), {
    imageSlice: "none",
  });
  // On macOS the unit space has its origin at the bottom unless the geometry is flipped.
  const mac = (yAxis) =>
    one("macOS/QuartzCore.CALayer.contentsRect", { x: 0, y: 0, width: 1, height: 0.25 }, { yAxis });
  assert.deepEqual(mac(undefined).style[0].value.clips[0].shape.xywh.y, pct(75));
  assert.deepEqual(mac("down").style[0].value.clips[0].shape.xywh.y, pct(0));
  // A rectangle outside the image, or a cut the gravity does not stretch, stays unresolved.
  assert.equal(reasons([L + "contentsRect", { x: 0.5, y: 0, width: 1, height: 1 }]).length, 1);
  assert.equal(
    reasons(
      [L + "contentsCenter", { x: 0.25, y: 0.25, width: 0.5, height: 0.5 }],
      [L + "contentsGravity", "center"],
    ).length,
    1,
  );
});

test("scroll indicator and alignment rectangle insets are the model's side insets", () => {
  // UIScrollView: scrollIndicatorInsets is "the distance the scroll indicators are inset from
  // the edge of the scroll view"; UIView: alignmentRectInsets are "the insets from the view's
  // frame that define its alignment rectangle". Left and right are physical sides.
  const edges = { top: dp(4), left: dp(2), bottom: dp(6), right: dp(2) };
  assert.deepEqual(drawn([[U + "UIScrollView.scrollIndicatorInsets", edges]]), {
    scrollbarInsetTop: "4dp",
    scrollbarInsetBottom: "6dp",
    scrollbarInsetStart: "2dp",
    scrollbarInsetEnd: "2dp",
  });
  assert.equal(drawn([[U + "UIView.alignmentRectInsets", edges]]).opticalInsetBottom, "6dp");
  assert.equal(drawn([[A + "NSScrollView.scrollerInsets", edges]]).scrollbarInsetTop, "4dp");
  // Unequal physical sides need the text direction.
  const uneven = { ...edges, right: dp(8) };
  assert.equal(
    drawn([[U + "UIView.alignmentRectInsets", uneven, undefined, { direction: "rtl" }]])
      .opticalInsetStart,
    "8dp",
  );
  assert.ok(reasons([U + "UIView.alignmentRectInsets", uneven]).length >= 1);
});

test("SwiftUI line heights: a multiple of the point size, a fixed total, or the font's own", () => {
  const LH = "Foundation.AttributedString.LineHeight.";
  for (const on of [V, "macOS/SwiftUICore.View."]) {
    const line = (value) => [on + "lineHeight(_:)", value];
    assert.deepEqual(drawn([line(api(LH + "multiple(factor:)", { factor: v(1.5) }))]), {
      lineHeight: 1.5,
    });
    assert.deepEqual(drawn([line(api(LH + "exact(points:)", { points: v(22) }))]), {
      lineHeight: "22dp",
    });
    assert.deepEqual(drawn([line(api(LH + "variable"))]), { lineHeight: "normal" });
    // The reference gives no amounts for these, so they stay unresolved.
    for (const open of [
      api(LH + "loose"),
      api(LH + "tight"),
      api(LH + "leading(increase:)", { increase: v(4) }),
    ])
      assert.equal(reasons(line(open)).length, 1);
  }
});

test("NSParagraphStyle lineHeightMultiple: a multiple of the font's natural line height, 0 for none", () => {
  // TextKit adds all of the extra height above the glyphs (measured, `text-line-multiple`).
  for (const on of [
    U + "NSMutableParagraphStyle.",
    U + "NSParagraphStyle.",
    A + "NSParagraphStyle.",
  ]) {
    assert.deepEqual(drawn([[on + "lineHeightMultiple", 1.5]]), { lineHeightMultiple: 1.5, leadingDistribution: 1 });
    // "The default value of this property is 0.0": the natural line height.
    assert.deepEqual(drawn([[on + "lineHeightMultiple", 0]]), { lineHeightMultiple: "none", leadingDistribution: 1 });
    // "(if positive)": another factor leaves it too.
    assert.deepEqual(drawn([[on + "lineHeightMultiple", -1]]), { lineHeightMultiple: "none", leadingDistribution: 1 });
  }
});

test("a line that is too long wraps, runs on or starts at the left edge by its owner", () => {
  // Measured with scripts/platforms/value-cases (`text-clipped-…`, `text-wrapped-…`).
  const placed = (type, mode, lines, platform = "iOS", limit = "numberOfLines") => {
    const facts = [[`${platform}/${type}.lineBreakMode`, mode]];
    if (lines !== undefined) facts.push([`${platform}/${type}.${limit}`, lines]);
    const { whiteSpace, overlongLineAlign, truncationPosition } = drawn(facts);
    return [whiteSpace, overlongLineAlign, truncationPosition];
  };
  const oneLine = ["pre", "left"];
  // One line is what a label has when nothing says otherwise. A list text has no limit.
  assert.deepEqual(placed("UIKit.UILabel", "byClipping"), [...oneLine, "end-filled"]);
  assert.deepEqual(placed("UIKit.UILabel", "byWordWrapping", 1), [...oneLine, undefined]);
  for (const lines of [0, 2])
    assert.deepEqual(placed("UIKit.UILabel", "byClipping", lines), [undefined, "aligned", "end-filled"]);
  assert.deepEqual(placed("UIKit.UILabel", "byWordWrapping", 2), [undefined, undefined, undefined]);
  const list = "UIKit.UIListContentConfiguration.TextProperties";
  assert.deepEqual(placed(list, "byClipping"), [undefined, "aligned", "end-filled"]);
  assert.deepEqual(placed("UIKit.NSTextContainer", "byClipping", 2, "iOS", "maximumNumberOfLines"), [undefined, "left", "end-filled"]);
  for (const [platform, type] of [["iOS", "UIKit.NSParagraphStyle"], ["macOS", "AppKit.NSParagraphStyle"], ["macOS", "AppKit.NSCell"]]) {
    assert.deepEqual(placed(type, "byClipping", undefined, platform), [...oneLine, undefined]);
    assert.deepEqual(placed(type, "byTruncatingTail", undefined, platform), ["pre", undefined, "end-filled"]);
    assert.deepEqual(placed(type, "byWordWrapping", undefined, platform), [undefined, undefined, undefined]);
  }
});

test("macOS alternating row backgrounds preserve an explicit reset and diagnose unknown values", () => {
  const setter = "macOS/AppKit.NSTableView.usesAlternatingRowBackgroundColors";
  const modifier = "macOS/SwiftUI.View.alternatingRowBackgrounds(_:)";
  for (const [input, on, off] of [[setter, true, false], [modifier, "enabled", "disabled"]]) {
    assert.deepEqual(drawn([[input, on]]), { rowStripeColor: "auto" });
    assert.deepEqual(drawn([[input, off]]), { rowStripeColor: "none" });
    const invalid = convertElement([fact(input, "not-a-stripe")]);
    assert.ok(invalid.unresolvedStyle.length > 0);
    assert.ok(!invalid.style.some(({ value }) => value.kind === "keyword"));
  }
  const reset = convertElement([fact(setter, true), fact(setter, false)]);
  assert.deepEqual(reset.unresolvedStyle, []);
  assert.deepEqual(reset.style.map(({ value }) => value.value), ["auto", "none"]);
});
