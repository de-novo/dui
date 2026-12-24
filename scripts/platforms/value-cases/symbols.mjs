// Values of Apple's own symbols: their form, their size, and how their layers take colors.
import { BLUE, GREEN, RED, view } from "./given.mjs";

const VIEW = "SwiftUICore.View";
const SIZE = 40;

/// A symbol in SwiftUI, with modifiers from the inner one to the outer one.
const symbol = (name, modifiers, value) => ({
  size: [72, 72],
  root: view("SwiftUI", [0, 0, 72, 72], [], {
    children: [{ view: "Image", symbol: { name, value }, facts: [["font(_:)", { size: { value: SIZE, unit: "dp" } }], ...modifiers].map(([path, given]) => [`${VIEW}.${path}`, given]) }],
  }),
});
const ink = (color) => ["foregroundStyle(_:)", { "style.color": { value: color } }];
const inks = (...colors) => [
  `foregroundStyle(${"_:".repeat(colors.length)})`,
  Object.fromEntries(colors.map((color, at) => [`${["primary", "secondary", "tertiary"][at]}.color`, { value: color }])),
];
const mode = (name) => ["symbolRenderingMode(_:)", name];

const FORMS = Object.fromEntries(
  [["circle"], ["square"], ["fill"], ["slash"], ["circle", "fill"], ["square", "fill"], ["circle", "fill", "slash"]].map((forms) => [
    `symbol-form-${forms.join("-")}`,
    symbol(forms.includes("slash") ? "bell" : "heart", [ink(BLUE), ["symbolVariant(_:)", forms]]),
  ]),
);
const SCALES = Object.fromEntries(["small", "medium", "large"].map((scale) => [`symbol-scale-${scale}`, symbol("star.fill", [ink(BLUE), ["imageScale(_:)", scale]])]));

export const symbols = {
  ...FORMS,
  ...SCALES,
  "symbol-monochrome": symbol("exclamationmark.triangle.fill", [ink(RED), mode("monochrome")]),
  "symbol-hierarchical": symbol("person.3.sequence.fill", [ink(BLUE), mode("hierarchical")]),
  "symbol-multicolor": symbol("externaldrive.fill.badge.plus", [ink(BLUE), mode("multicolor")]),
  "symbol-palette": symbol("person.crop.circle.badge.plus", [inks(RED, BLUE), mode("palette")]),
  "symbol-palette-three": symbol("person.3.sequence.fill", [inks(RED, BLUE, GREEN), mode("palette")]),
  "symbol-flat": symbol("circle.fill", [ink(BLUE), ["symbolColorRenderingMode(_:)", "flat"]]),
  "symbol-gradient": symbol("circle.fill", [ink(BLUE), ["symbolColorRenderingMode(_:)", "gradient"]]),
  "symbol-value-color": symbol("wifi", [ink(BLUE), ["symbolVariableValueMode(_:)", "color"]], 0.4),
  "symbol-value-draw": symbol("thermometer.high", [ink(BLUE), ["symbolVariableValueMode(_:)", "draw"]], 0.4),
};
