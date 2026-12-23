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

export function painterPictures(kit: PainterKit, shaped: Style, notched: Style): void {
  letterCase(kit);
  shapesInGroups(kit, shaped, notched);
  projected(kit);
}
