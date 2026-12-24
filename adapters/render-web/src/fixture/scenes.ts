// The scenes of the cells and the artifacts of a prepared scene.
import type { Json } from "../cells.js";
import { baseModel, clone } from "./model.js";
import { referenceHtmlNode } from "./reference-html.js";
import { referenceFamily } from "./text.js";
import {
  FONT_SCALE,
  type SceneDecl,
  type SceneNode,
  type View,
  color,
  decl,
  keyword,
  length,
  number,
} from "./values.js";

export type PreparedScene = {
  scene: SceneNode;
  tokens: Json[];
  input: Json;
};

/** An element's children and then its generated boxes, the nodes a cell's target may be. */
export function sceneChildren(node: SceneNode): SceneNode[] {
  return [...(node.children ?? []), ...Object.values(node.generatedBoxes ?? {})];
}

function collectCellTargets(node: SceneNode, out: SceneNode[] = []): SceneNode[] {
  if (node.target || node.cellTarget) out.push(node);
  for (const child of sceneChildren(node)) collectCellTargets(child, out);
  return out;
}

export function prepareScene(
  scene: SceneNode,
  finalDeclaration: SceneDecl,
  tokens: Json[] = [],
  input: Json = {},
): PreparedScene {
  const copy = clone(scene);
  const targets = collectCellTargets(copy);
  if (!targets.length) throw new Error("scene has no target node");
  for (const target of targets) {
    target.style = [...(target.style ?? []), clone(finalDeclaration)];
  }
  return { scene: copy, tokens, input: { fontScale: FONT_SCALE, ...input } };
}

export function sceneArtifacts(
  prepared: PreparedScene,
  view: View,
): {
  model: Json;
  referenceHtml: string;
  baselineHtml: string;
} {
  const tokens = new Map(prepared.tokens.map((token) => [token.id, token] as const));
  const model = baseModel(prepared.scene, prepared.tokens);
  const ids = collectElementIds(prepared.scene);
  const referenceHtml = scopeIds(
    referenceHtmlNode(prepared.scene, {}, tokens, view),
    ids,
    "reference",
  );
  const baselineScene = clone(prepared.scene);
  for (const target of collectCellTargets(baselineScene)) {
    target.style?.pop();
    target.style = [...(target.style ?? []), ...(target.baselineStyle ?? [])];
  }
  const baselineHtml = scopeIds(
    referenceHtmlNode(baselineScene, {}, tokens, view),
    ids,
    "baseline",
  );
  // The reference loads the test fonts itself, under families of its own.
  const fonts = prepared.scene.fonts ?? [];
  const withFonts = (html: string) =>
    fonts.length
      ? `<style>${fonts
          .map(
            (font) =>
              `@font-face{font-family:${referenceFamily(font.family)};src:url(data:font/ttf;base64,${font.base64}) format("truetype")}`,
          )
          .join("")}</style>` +
        fonts.reduce((out, font) => out.replaceAll(font.family, referenceFamily(font.family)), html)
      : html;
  return { model, referenceHtml: withFonts(referenceHtml), baselineHtml: withFonts(baselineHtml) };
}

function collectElementIds(node: SceneNode, out: Set<string> = new Set()): Set<string> {
  const id = node.props?.id;
  if (typeof id === "string") out.add(id);
  for (const child of node.children ?? []) collectElementIds(child, out);
  return out;
}

/**
 * The target, the reference and the baseline share one page, where `url(#id)` and `#id`
 * name the first element with that id. The reference and the baseline therefore get ids of
 * their own, and so do their references to them.
 */
function scopeIds(html: string, ids: Set<string>, scope: string): string {
  let out = html;
  for (const id of ids) {
    const escaped = id.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
    out = out
      .replace(new RegExp(`(id=")${escaped}(")`, "g"), `$1${id}-${scope}$2`)
      .replace(new RegExp(`(url\\(#)${escaped}(\\))`, "g"), `$1${id}-${scope}$2`)
      .replace(new RegExp(`(href=")#${escaped}(")`, "g"), `$1#${id}-${scope}$2`);
  }
  return out;
}

export function boxScene(
  options: {
    targetStyle?: SceneDecl[];
    targetText?: string;
    child?: boolean;
    targetTag?: string;
    targetRole?: string;
    parentStyle?: SceneDecl[];
  } = {},
): SceneNode {
  return {
    id: "root",
    tag: "div",
    style: [
      decl("width", length(160)),
      decl("height", length(100)),
      decl("background", color("#ffffff")),
      decl("fontSize", length(20)),
      decl("color", color("#111111")),
      decl("position", keyword("relative")),
      ...(options.parentStyle ?? []),
    ],
    children: [
      {
        id: "target",
        tag: options.targetTag ?? "div",
        role: options.targetRole,
        target: true,
        text: options.targetText ?? "Ag\nMoon",
        style: [
          decl("width", length(80)),
          decl("height", length(50)),
          decl("background", color("#dddddd")),
          decl("borderWidth", length(2)),
          decl("borderStyle", keyword("solid")),
          decl("borderColor", color("#111111")),
          ...(options.targetStyle ?? []),
        ],
        children: options.child
          ? [
              {
                id: "target-child",
                tag: "div",
                style: [
                  decl("width", length(18)),
                  decl("height", length(18)),
                  decl("background", color("#ff0000")),
                ],
              },
            ]
          : [],
      },
    ],
  };
}

// A shape scene for SVG 2 section 13 vector paint. The target carries its paint as
// markup presentation attributes, so every cell also proves the cascade winner painted
// from the model overrides the attribute instead of leaking it (SVG 2 section 6.6).
// `openPath` gives line caps visible stroke ends, `corner` gives joins and miter
// limits a sharp corner, and the default rectangle shows fill and stroke uniformly.
export function svgPaintScene(
  kind: "fill" | "stroke" | "cap" | "join" | "dash" = "fill",
): SceneNode {
  const base: Record<string, string> = { fill: "#ff0000" };
  let target: SceneNode;
  if (kind === "cap") {
    target = {
      id: "target",
      tag: "path",
      target: true,
      props: {
        d: "M 20 60 L 100 60",
        fill: "none",
        stroke: "#0000ff",
        "stroke-width": "16",
      },
      style: [],
    };
  } else if (kind === "join") {
    target = {
      id: "target",
      tag: "path",
      target: true,
      props: {
        d: "M 30 90 L 60 30 L 90 90",
        fill: "none",
        stroke: "#0000ff",
        "stroke-width": "14",
        "stroke-linejoin": "miter",
      },
      style: [],
    };
  } else if (kind === "dash" || kind === "stroke") {
    target = {
      id: "target",
      tag: "rect",
      target: true,
      props: {
        x: "20",
        y: "20",
        width: "80",
        height: "60",
        fill: "#ff0000",
        stroke: "#0000ff",
        "stroke-width": "8",
      },
      style: [],
    };
  } else {
    target = {
      id: "target",
      tag: "rect",
      target: true,
      props: { x: "20", y: "20", width: "80", height: "60", ...base },
      style: [],
    };
  }
  return {
    id: "root",
    tag: "div",
    style: [
      decl("width", length(160)),
      decl("height", length(100)),
      decl("background", color("#ffffff")),
      decl("fontSize", length(20)),
      decl("color", color("#111111")),
      decl("position", keyword("relative")),
    ],
    children: [
      {
        id: "icon",
        tag: "svg",
        props: { viewBox: "0 0 120 100" },
        style: [decl("width", length(120)), decl("height", length(100))],
        children: [target],
      },
    ],
  };
}

export function multicolScene(
  targetIsChild = false,
  targetStyle: SceneDecl[] = [],
  breakableTarget = false,
): SceneNode {
  const child = (id: string, height: number, background: string, target = false): SceneNode => ({
    id,
    tag: "div",
    target,
    style: [
      decl("height", length(height)),
      decl("background", color(background)),
      decl("breakInside", keyword("avoid")),
    ],
    children: [],
  });
  const fragmentingTarget: SceneNode = {
    id: "target",
    tag: "div",
    target: true,
    style: [decl("background", color("#0000ff"))],
    children: [
      child("target-part-a", 10, "#0000ff"),
      child("target-part-b", 12, "#0000cc"),
      child("target-part-c", 8, "#000099"),
    ],
  };
  return {
    id: "root",
    tag: "div",
    style: [decl("width", length(176)), decl("height", length(100)), decl("fontSize", length(20))],
    children: [
      {
        id: "inheritance-parent",
        tag: "div",
        style: [decl("display", keyword("contents"))],
        children: [
          {
            id: targetIsChild ? "multicol" : "target",
            tag: "div",
            target: !targetIsChild,
            style: [
              decl("width", length(170)),
              decl("background", color("#eeeeee")),
              decl("columnGap", length(10)),
              ...(targetIsChild ? [decl("columnCount", number(2))] : []),
              ...targetStyle,
            ],
            children: [
              child("a", 28, "#ff0000"),
              ...(breakableTarget && targetIsChild
                ? [fragmentingTarget]
                : [child(targetIsChild ? "target" : "b", 22, "#0000ff", targetIsChild)]),
              child("c", 18, "#008000"),
              child("d", 14, "#ff00ff"),
              child("e", 10, "#000000"),
            ],
          },
        ],
      },
    ],
  };
}

export function flexContainerScene(targetStyle: SceneDecl[] = []): SceneNode {
  return {
    id: "root",
    tag: "div",
    style: [decl("width", length(160)), decl("height", length(100)), decl("fontSize", length(20))],
    children: [
      {
        id: "target",
        tag: "div",
        target: true,
        style: [
          decl("display", keyword("flex")),
          decl("width", length(140)),
          decl("height", length(80)),
          decl("background", color("#eeeeee")),
          ...targetStyle,
        ],
        children: [
          {
            id: "a",
            tag: "div",
            style: [
              decl("width", length(24)),
              decl("height", length(24)),
              decl("background", color("#ff0000")),
            ],
          },
          {
            id: "b",
            tag: "div",
            style: [
              decl("width", length(30)),
              decl("height", length(30)),
              decl("background", color("#0000ff")),
            ],
          },
          {
            id: "c",
            tag: "div",
            style: [
              decl("width", length(20)),
              decl("height", length(20)),
              decl("background", color("#008000")),
            ],
          },
        ],
      },
    ],
  };
}

export function flexChildScene(targetStyle: SceneDecl[] = []): SceneNode {
  return {
    id: "root",
    tag: "div",
    style: [
      decl("display", keyword("flex")),
      decl("width", length(160)),
      decl("height", length(100)),
      decl("fontSize", length(20)),
      decl("background", color("#eeeeee")),
    ],
    children: [
      {
        id: "before",
        tag: "div",
        style: [
          decl("width", length(24)),
          decl("height", length(24)),
          decl("background", color("#ff0000")),
        ],
      },
      {
        id: "target",
        tag: "div",
        target: true,
        text: "Ag",
        style: [
          decl("width", length(30)),
          decl("height", length(30)),
          decl("background", color("#0000ff")),
          ...targetStyle,
        ],
      },
      {
        id: "after",
        tag: "div",
        style: [
          decl("width", length(24)),
          decl("height", length(24)),
          decl("background", color("#008000")),
        ],
      },
    ],
  };
}

export function gridScene(targetStyle: SceneDecl[] = [], targetIsChild = false): SceneNode {
  const containerStyle = [
    decl("display", keyword("grid")),
    decl("width", length(150)),
    decl("height", length(90)),
    decl("background", color("#eeeeee")),
  ];
  const childBase = [
    decl("width", length(24)),
    decl("height", length(20)),
    decl("background", color("#ff0000")),
  ];
  return {
    id: "root",
    tag: "div",
    style: [decl("width", length(160)), decl("height", length(100)), decl("fontSize", length(20))],
    children: [
      {
        id: "grid",
        tag: "div",
        target: !targetIsChild,
        style: [...containerStyle, ...(targetIsChild ? [] : targetStyle)],
        children: [
          {
            id: "target",
            tag: "div",
            target: targetIsChild,
            text: "Ag",
            style: [...childBase, ...(targetIsChild ? targetStyle : [])],
          },
          {
            id: "b",
            tag: "div",
            style: [
              decl("width", length(24)),
              decl("height", length(20)),
              decl("background", color("#0000ff")),
            ],
          },
          {
            id: "c",
            tag: "div",
            style: [
              decl("width", length(24)),
              decl("height", length(20)),
              decl("background", color("#008000")),
            ],
          },
          {
            id: "d",
            tag: "div",
            style: [
              decl("width", length(22)),
              decl("height", length(18)),
              decl("background", color("#aa00aa")),
            ],
          },
          {
            id: "e",
            tag: "div",
            style: [
              decl("width", length(20)),
              decl("height", length(18)),
              decl("background", color("#aa5500")),
            ],
          },
          {
            id: "f",
            tag: "div",
            style: [
              decl("width", length(18)),
              decl("height", length(18)),
              decl("background", color("#008888")),
            ],
          },
        ],
      },
    ],
  };
}

export function overflowScene(targetStyle: SceneDecl[] = []): SceneNode {
  return {
    id: "root",
    tag: "div",
    style: [
      decl("width", length(160)),
      decl("height", length(100)),
      decl("background", color("#ffffff")),
    ],
    children: [
      {
        id: "target",
        tag: "div",
        target: true,
        style: [
          decl("width", length(60)),
          decl("height", length(45)),
          decl("background", color("#dddddd")),
          ...targetStyle,
        ],
        children: [
          {
            id: "wide",
            tag: "div",
            style: [
              decl("width", length(110)),
              decl("height", length(80)),
              decl("background", color("#ff0000")),
            ],
          },
        ],
      },
    ],
  };
}

export function positionScene(targetStyle: SceneDecl[] = []): SceneNode {
  return {
    id: "root",
    tag: "div",
    style: [
      decl("width", length(160)),
      decl("height", length(100)),
      decl("position", keyword("relative")),
      decl("background", color("#eeeeee")),
    ],
    children: [
      {
        id: "position-spacer",
        tag: "div",
        style: [decl("width", length(1)), decl("height", length(30))],
      },
      {
        id: "target",
        tag: "div",
        target: true,
        text: "Ag",
        style: [
          decl("width", length(40)),
          decl("height", length(30)),
          decl("background", color("#0000ff")),
          decl("position", keyword("relative")),
          ...targetStyle,
        ],
      },
      {
        id: "sibling",
        tag: "div",
        style: [
          decl("width", length(40)),
          decl("height", length(30)),
          decl("background", color("#ff0000")),
          decl("position", keyword("absolute")),
          decl("top", length(15)),
          decl("left", length(20)),
        ],
      },
    ],
  };
}

export function textScene(targetStyle: SceneDecl[] = [], text = "Ag jy\nMoon lines"): SceneNode {
  return {
    id: "root",
    tag: "div",
    style: [
      decl("width", length(160)),
      decl("height", length(100)),
      decl("fontSize", length(20)),
      decl("color", color("#111111")),
    ],
    children: [
      {
        id: "target",
        tag: "div",
        target: true,
        text,
        style: [
          decl("width", length(120)),
          decl("background", color("#eeeeee")),
          decl("fontSize", length(20)),
          ...targetStyle,
        ],
      },
    ],
  };
}

export function tableScene(targetStyle: SceneDecl[] = [], targetCell = false): SceneNode {
  const cellStyle = [
    decl("borderWidth", length(2)),
    decl("borderStyle", keyword("solid")),
    decl("borderColor", color("#0000ff")),
    decl("width", length(50)),
    decl("height", length(30)),
    decl("background", color("#eeeeee")),
  ];
  return {
    id: "root",
    tag: "div",
    style: [decl("width", length(160)), decl("height", length(100)), decl("fontSize", length(20))],
    children: [
      {
        id: "table",
        tag: "table",
        target: !targetCell,
        style: [...(targetCell ? [] : targetStyle)],
        children: [
          {
            id: "row",
            tag: "tr",
            children: [
              {
                id: "target",
                tag: "td",
                target: targetCell,
                text: "Ag",
                style: [...cellStyle, ...(targetCell ? targetStyle : [])],
              },
              { id: "other", tag: "td", text: "zz", style: cellStyle },
            ],
          },
        ],
      },
    ],
  };
}

export function listScene(targetStyle: SceneDecl[] = []): SceneNode {
  return {
    id: "root",
    tag: "div",
    style: [
      decl("width", length(160)),
      decl("height", length(100)),
      decl("fontSize", length(20)),
      decl("fontFamily", keyword("serif")),
      decl("color", color("#111111")),
    ],
    children: [
      {
        id: "list",
        tag: "ul",
        style: [
          decl("marginTop", length(0)),
          decl("marginBottom", length(0)),
          decl("paddingStart", length(28)),
        ],
        children: [
          {
            id: "target",
            tag: "li",
            target: true,
            text: "Item",
            style: [decl("background", color("#eeeeee")), ...targetStyle],
          },
          {
            id: "other",
            tag: "li",
            text: "Next",
          },
        ],
      },
    ],
  };
}
