// Pictures of what the painter does beyond one property at a time: letter case by language,
// boxes with a shape of their own in a faded group, and projected boxes of other proportions
// than a square.
import type { Json } from "./cells.js";
import type { PictureKit } from "./scroll-anchor-pictures.js";

type SceneNode = ReturnType<PictureKit["div"]>;
type Style = NonNullable<Parameters<PictureKit["div"]>[0]>;

export type PainterKit = {
  picture: (property: string, name: string, children: SceneNode[]) => void;
  div: PictureKit["div"];
  span: (style: Style, content: string) => SceneNode;
};

const small = { fontSize: "16px", lineHeight: "24px" };

function letterCase({ picture, div, span }: PainterKit): void {
  const cased = (language: string, textTransform: string, text: string) =>
    div({ ...small, contentLanguage: `"${language}"`, textTransform }, text);
  picture("textTransform", "turkish", [
    cased("tr", "uppercase", "iki ılık"),
    cased("tr", "lowercase", "IĞDIR İKİ"),
    cased("tr", "capitalize", "iki ılık"),
    cased("en", "uppercase", "iki"),
  ]);
  picture("textTransform", "greek", [
    cased("el", "uppercase", "μάιος ρολόι ή ήτοι"),
    cased("el", "uppercase", "πρωΐ άυλος (ή)"),
    cased("en", "uppercase", "μάιος ή"),
  ]);
  picture("textTransform", "dutch", [
    cased("nl", "capitalize", "ijsland bijna ij-ij"),
    cased("en", "capitalize", "ijsland"),
  ]);
  picture("textTransform", "word-starts", [
    cased("en", "capitalize", '"abc" (def) 3x a-b'),
    cased("en", "capitalize", "o’neil don't a.b x·y"),
    cased("en", "capitalize", "foo_bar _foo a1b 1a"),
    div({ ...small, textTransform: "capitalize" }, [
      span({}, "ab"),
      span({ color: "#cc0000" }, "cd (e"),
      span({}, "f)-g"),
    ]),
  ]);
}

function shapesInGroups({ picture, div }: PainterKit, shaped: Style, notched: Style): void {
  const inside = { width: "60px", height: "40px", background: "#ff8000" };
  for (const [name, style] of [
    ["shaped-box", shaped],
    ["notched-box", notched],
  ] as const)
    picture("opacity", name, [
      div({ opacity: 0.6, width: "140px", height: "90px" }, [div(style, [div(inside)])]),
    ]);
}

/** Boxes turned about their upright axis under a near viewer. */
function projected({ picture, div }: PainterKit): void {
  const turned = (width: number): Json => ({
    kind: "transforms",
    operations: [
      { rotate3d: { x: 0, y: 1, z: 0, degrees: 50 } },
      { perspective: { distance: { value: 1.7 * width, unit: "px" } } },
    ],
  });
  for (const [name, width, height] of [
    ["perspective-wide", 120, 40],
    ["perspective-tall", 40, 120],
  ] as const)
    picture("transform", name, [
      div(
        {
          position: "absolute",
          left: "60px",
          top: "20px",
          width: `${width}px`,
          height: `${height}px`,
          background: "#ddddff",
          borderWidth: "2px",
          borderStyle: "solid",
          transform: turned(width),
        },
        "Ag",
      ),
    ]);
}

/** A list of filters over what is behind a box, in their order. */
function filteredBehind({ picture, div }: PainterKit): void {
  const px = (value: number): Json => ({ value, unit: "px" });
  const lists: Record<string, Json[]> = {
    "saturate-blur": [
      { kind: "saturate", amount: 1.8 },
      { kind: "blur", radius: px(6) },
    ],
    "blur-brightness": [
      { kind: "blur", radius: px(4) },
      { kind: "brightness", amount: 1.4 },
    ],
    "invert-then-darker": [
      { kind: "invert", amount: 1 },
      { kind: "brightness", amount: 0.5 },
    ],
    grayscale: [{ kind: "grayscale", amount: 1 }],
    "hue-and-contrast": [
      { kind: "hueRotate", degrees: 90 },
      { kind: "contrast", amount: 0.6 },
    ],
    "half-opacity": [
      { kind: "blur", radius: px(4) },
      { kind: "opacity", amount: 0.5 },
    ],
  };
  const at = (left: number, top: number, width: number, height: number): Style => ({
    position: "absolute",
    left: `${left}px`,
    top: `${top}px`,
    width: `${width}px`,
    height: `${height}px`,
  });
  for (const [name, operations] of Object.entries(lists))
    picture("backdropBlur", name, [
      ...["#ff8000", "#4080c0", "#208040", "#c02060"].map((background, index) =>
        div({ ...at(20 + 40 * index, 10, 24, 120), background }),
      ),
      div({
        ...at(30, 30, 130, 80),
        borderRadius: "16px",
        background: "#ffffff40",
        backdropBlur: { kind: "filters", operations },
      }),
    ]);
}

/** Several background layers in a faded box that paints nothing else. */
function fadedLayers({ picture, div }: PainterKit): void {
  const across = (angle: number, ...colors: string[]): Json => ({
    paint: { kind: "linearGradient", angle, stops: colors.map((color) => ({ color })) },
  });
  const layers = (...list: Json[]): Json => ({ kind: "fillLayers", layers: list });
  const front = across(90, "#ff0000", "#ff000000");
  const box = { opacity: 0.5, width: "120px", height: "60px" };
  for (const [name, style] of [
    ["fill-layers", { fillLayers: layers(across(0, "#0000ff", "#00aa00"), front) }],
    ["fill-layer-on-color", { background: "#ffff00", fillLayers: layers(front) }],
    [
      "rounded-fill-layers",
      { background: "#ffff00", borderRadius: "20px", fillLayers: layers(front) },
    ],
  ] as const)
    picture("opacity", name, [div({ ...box, ...style })]);
}

/** Corner radii that calculate with a share of the box and a length. */
function calculatedRadii({ picture, div }: PainterKit): void {
  const size = (value: number, unit: string): Json => ({ kind: "dimension", value, unit });
  const of = (expression: Json): Json => ({ kind: "lengthExpression", expression });
  const [half, tenth] = [size(50, "percent"), size(10, "percent")];
  const radii: Record<string, Style> = {
    min: { borderRadius: of({ kind: "min", values: [half, size(12, "px")] }) },
    max: { borderRadius: of({ kind: "max", values: [tenth, size(8, "px")] }) },
    clamp: {
      borderRadius: of({
        kind: "clamp",
        min: size(6, "px"),
        preferred: size(20, "percent"),
        max: size(1.5, "em"),
      }),
    },
    sum: { borderRadius: of({ kind: "sum", terms: [tenth, size(6, "px")] }) },
    "axes-apart": {
      borderTopLeftRadius: of({ kind: "min", values: [half, size(30, "px")] }),
      borderTopLeftRadiusY: of({ kind: "sum", terms: [tenth, size(4, "px")] }),
      borderBottomRightRadius: of({ kind: "max", values: [tenth, size(20, "px")] }),
    },
  };
  for (const [name, style] of Object.entries(radii))
    picture("borderRadius", `calculated-${name}`, [
      div({ ...style, width: "140px", height: "60px", background: "#4080c0" }),
      div(
        {
          ...style,
          marginTop: "8px",
          width: "60px",
          height: "40px",
          borderWidth: "4px",
          borderStyle: "solid",
          borderColor: "#c02060",
          overflowX: "hidden",
          overflowY: "hidden",
        },
        [div({ width: "80px", height: "60px", background: "#ffcc00" })],
      ),
    ]);
}

export function painterPictures(kit: PainterKit, shaped: Style, notched: Style): void {
  letterCase(kit);
  shapesInGroups(kit, shaped, notched);
  projected(kit);
  filteredBehind(kit);
  fadedLayers(kit);
  calculatedRadii(kit);
}
