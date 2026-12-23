// Pictures of vertical text beyond one writing mode: the vertical forms of characters, inline
// boxes over several lines, boxes with a writing mode of their own, and replaced elements
// that take their size from their picture or their container.
import type { Json } from "./cells.js";
import type { PictureKit } from "./scroll-anchor-pictures.js";

type SceneNode = ReturnType<PictureKit["div"]>;
type Style = NonNullable<Parameters<PictureKit["div"]>[0]>;

export type VerticalKit = {
  picture: (property: string, name: string, children: SceneNode[]) => void;
  div: (style: Style, content?: string | SceneNode[]) => SceneNode;
  el: (tag: string, style: Style, content: string | SceneNode[], props?: Json) => SceneNode;
  /** The attributes of an image. */
  image: Json;
};

const MODES = ["vertical-rl", "vertical-lr"];
const ground = { background: "#ddddff" };
const marked = { background: "#ffdddd" };

/** Characters with a vertical form, in a font that has them and in one that lacks some. */
function forms({ picture, div }: VerticalKit): void {
  for (const [name, fontFamily, wide] of [
    ["hiragino", "Hiragino Sans", "国"],
    ["gothic-neo", "Apple SD Gothic Neo", "가"],
  ] as const)
    for (const verticalGlyphOrientation of ["mixed", "upright"])
      picture("verticalGlyphOrientation", `${verticalGlyphOrientation}-forms-${name}`, [
        div(
          {
            ...ground,
            fontFamily,
            verticalGlyphOrientation,
            height: "150px",
            writingMode: "vertical-rl",
          },
          `「${wide}」、あ。ー（ょ）：〜→…a`,
        ),
      ]);
}

function inlineBoxes({ picture, div, el }: VerticalKit): void {
  const text = (content: string, style: Style = {}) => el("span", style, content);
  for (const writingMode of [...MODES, "sideways-lr"])
    picture("writingMode", `${writingMode}-inline-box`, [
      div({ ...ground, height: "140px", lineHeight: "40px", writingMode }, [
        text("ab "),
        text("cd ef gh ij kl mn", {
          ...marked,
          paddingTop: "3px",
          paddingEnd: "2px",
          paddingBottom: "5px",
          paddingStart: "4px",
          borderLeftWidth: "3px",
          borderTopWidth: "2px",
          borderBottomWidth: "2px",
          borderStyle: "solid",
          // Chrome draws the background under a rounded corner square in a line that reads
          // upwards.
          ...(writingMode === "sideways-lr" ? {} : { borderTopLeftRadius: "6px" }),
        }),
        text(" op"),
      ]),
    ]);
  for (const writingMode of MODES)
    picture("writingMode", `${writingMode}-raised`, [
      div({ ...ground, height: "150px", writingMode }, [
        text("ab"),
        text("cd", { ...marked, verticalAlign: "super" }),
        el(
          "span",
          {
            display: "inline-block",
            width: "10px",
            height: "14px",
            background: "#88cc88",
            verticalAlign: "top",
          },
          [],
        ),
        text("ef", { fontSize: "30px" }),
      ]),
    ]);
}

function nested({ picture, div, el }: VerticalKit): void {
  const words = "one two three four five six seven";
  const outer = (writingMode: string, inside: Style, width?: string) =>
    div({ ...ground, height: "140px", writingMode, ...(width ? { width } : {}) }, [
      div({}, "abc"),
      div({ ...marked, paddingStart: "6px", paddingTop: "3px", ...inside }, words),
      div({}, "def"),
    ]);
  for (const mode of MODES) {
    picture("writingMode", `horizontal-in-${mode}`, [
      outer(mode, { writingMode: "horizontal-tb" }, "150px"),
    ]);
    picture("writingMode", `horizontal-in-${mode}-line`, [
      div({ ...ground, height: "140px", writingMode: mode }, [
        el("span", {}, "ab "),
        el("span", { ...marked, writingMode: "horizontal-tb" }, "12:30"),
        el("span", {}, " cd"),
      ]),
    ]);
  }
  picture("writingMode", "vertical-lr-in-vertical-rl", [
    outer("vertical-rl", { writingMode: "vertical-lr" }),
  ]);
  picture("writingMode", "sideways-lr-in-vertical-rl", [
    outer("vertical-rl", { writingMode: "sideways-lr" }),
  ]);
  picture("writingMode", "vertical-in-horizontal-in-vertical", [
    div({ ...ground, height: "140px", writingMode: "vertical-rl" }, [
      div({}, "abc"),
      div({ ...marked, writingMode: "horizontal-tb" }, [
        div({}, "level"),
        div({ writingMode: "vertical-lr", background: "#ccffcc" }, "down"),
      ]),
    ]),
  ]);
}

function replaced({ picture, div, el, image }: VerticalKit): void {
  const scene = (name: string, tag: string, style: Style, props: Json, own: Style = {}) =>
    picture("writingMode", `vertical-${name}`, [
      div({ ...ground, height: "140px", writingMode: "vertical-rl", ...own }, [
        el("span", {}, "ab"),
        el(tag, style, [], props),
        el("span", {}, "cd"),
      ]),
    ]);
  scene("image-natural", "img", {}, image);
  scene("image-width", "img", { width: "90px" }, image);
  scene("image-percent-height", "img", { height: "50%" }, image);
  scene("image-percent-width", "img", { width: "50%" }, image, {
    width: "160px",
  });
  scene("image-block", "img", { display: "block", height: "50%" }, image);
  scene("canvas-natural", "canvas", { ...marked }, { width: "70", height: "30" });
}

export function verticalPictures(kit: VerticalKit): void {
  forms(kit);
  inlineBoxes(kit);
  nested(kit);
  replaced(kit);
}
