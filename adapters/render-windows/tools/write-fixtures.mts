// Writes compact, hand-authored source-model fixtures used by the Windows renderers.
// The fixtures are synthetic evidence inputs for the renderer harness; they are not
// official-renderer pixel proof by themselves.

import { createHash } from "node:crypto";
import { writeFileSync } from "node:fs";
import { join, resolve } from "node:path";

const root = resolve(import.meta.dirname, "../../..");
const outDir = join(root, "adapters/render-windows/fixtures");

type Json = Record<string, any>;

const sourcePath = (name: string): string => `src/${name}.json`;
const location = (name: string): Json => ({
  file: sourcePath(name),
  line: 1,
  column: 1,
  start: 0,
  end: 1,
});
const source = (name: string, text: string): Json => ({
  syntax: "inline",
  text,
  location: location(name),
});
const declaration = (name: string, property: string, value: unknown, when?: unknown): Json => ({
  property,
  value,
  ...(when === undefined ? {} : { when }),
  from: source(name, `${property}: fixture`),
});
const length = (value: number, unit = "px"): Json => ({ kind: "length", value, unit });
const bareLength = (value: number, unit = "px"): Json => ({ value, unit });
const number = (value: number): Json => ({ kind: "number", value });
const color = (value: string): Json => ({ kind: "color", value });
const keyword = (value: string): Json => ({ kind: "keyword", value });
const literal = (value: unknown): Json => ({ kind: "literal", value });

const element = (name: string, id: string, tag: string, options: Json = {}): Json => ({
  kind: "element",
  id,
  tag,
  ...(options.role === undefined ? {} : { role: options.role }),
  ...(options.props === undefined ? {} : { props: options.props }),
  ...(options.style === undefined ? {} : { style: options.style }),
  ...(options.children === undefined ? {} : { children: options.children }),
  location: location(name),
});
const textNode = (name: string, id: string, text: string): Json => ({
  kind: "text",
  id,
  parts: [literal(text)],
  location: location(name),
});
const textElement = (
  name: string,
  id: string,
  text: string,
  style: Json[] = [],
  role = "text",
): Json =>
  element(name, id, "span", {
    role,
    style,
    children: [textNode(name, `${id}/text`, text)],
  });
const layer = (
  name: string,
  id: string,
  style: Json[],
  child: Json,
  modifier = "layer fixture",
): Json => ({
  kind: "layer",
  id,
  style,
  from: { syntax: "modifier", text: modifier, location: location(name) },
  children: [child],
  location: location(name),
});

const model = (name: string, rootNode: Json, extra: Json = {}): Json => {
  const path = sourcePath(name);
  const sha256 = createHash("sha256").update(`dui render-windows fixture ${name}\n`).digest("hex");
  return {
    schemaVersion: 1,
    extractor: {
      name: "dui render-windows synthetic fixture",
      version: "1.0.0",
    },
    files: [{ path, language: "json", sha256 }],
    screens: [
      {
        id: `screen:${name}`,
        name,
        route: "/",
        component: `component:${name}`,
        origin: "syntax",
        location: location(name),
      },
    ],
    components: [
      {
        id: `component:${name}`,
        name,
        location: location(name),
        root: rootNode,
      },
    ],
    ...extra,
  };
};

const write = (name: string, document: Json): void => {
  writeFileSync(join(outDir, `${name}.fixture.json`), `${JSON.stringify(document, null, 2)}\n`);
};

const layoutName = "layout";
const layoutChildA = textElement(layoutName, "layout/child-a", "flex child", [
  declaration(layoutName, "order", number(2)),
  declaration(layoutName, "grow", number(1)),
  declaration(layoutName, "shrink", number(0.5)),
  declaration(layoutName, "flexBasis", length(96)),
  declaration(layoutName, "marginStart", length(-4)),
  declaration(layoutName, "marginEnd", keyword("auto")),
  declaration(layoutName, "position", keyword("relative")),
  declaration(layoutName, "top", length(3)),
  declaration(layoutName, "left", length(5)),
  declaration(layoutName, "zIndex", number(2)),
  declaration(layoutName, "isolation", keyword("isolate")),
]);
const layoutChildB = textElement(layoutName, "layout/child-b", "absolutely positioned", [
  declaration(layoutName, "position", keyword("absolute")),
  declaration(layoutName, "right", length(8)),
  declaration(layoutName, "bottom", length(10)),
  declaration(layoutName, "width", {
    kind: "clamp",
    min: bareLength(80),
    preferred: bareLength(40, "percent"),
    max: bareLength(180),
  }),
  declaration(layoutName, "height", keyword("fit")),
  declaration(layoutName, "overflowX", keyword("hidden")),
  declaration(layoutName, "overflowY", keyword("scroll")),
]);
write(
  layoutName,
  model(
    layoutName,
    element(layoutName, "layout/root", "main", {
      role: "container",
      style: [
        declaration(layoutName, "display", keyword("flex")),
        declaration(layoutName, "direction", keyword("row")),
        declaration(layoutName, "wrap", keyword("wrap")),
        declaration(layoutName, "alignItems", keyword("center")),
        declaration(layoutName, "justifyContent", keyword("spaceBetween")),
        declaration(layoutName, "rowGap", length(6)),
        declaration(layoutName, "columnGap", length(8)),
        declaration(layoutName, "width", length(360)),
        declaration(layoutName, "height", length(640)),
        declaration(layoutName, "minWidth", length(240)),
        declaration(layoutName, "maxWidth", length(480)),
        declaration(layoutName, "boxSizing", keyword("border-box")),
        declaration(layoutName, "writingDirection", keyword("rtl")),
        declaration(layoutName, "paddingTop", length(10)),
        declaration(layoutName, "paddingBottom", length(12)),
        declaration(layoutName, "paddingStart", length(14)),
        declaration(layoutName, "paddingEnd", length(16)),
      ],
      children: [layoutChildA, layoutChildB],
    }),
  ),
);

const gridName = "grid";
const gridChildren = ["a", "b", "c", "d"].map((letter, index) =>
  textElement(gridName, `grid/${letter}`, `cell ${letter}`, [
    declaration(gridName, "gridColumnStart", index === 0 ? keyword("auto") : number(index + 1)),
    declaration(gridName, "gridColumnSpan", number(index === 0 ? 2 : 1)),
    declaration(gridName, "gridRowStart", number(index + 1)),
    declaration(gridName, "gridRowSpan", number(1)),
  ]),
);
write(
  gridName,
  model(
    gridName,
    element(gridName, "grid/root", "section", {
      role: "container",
      style: [
        declaration(gridName, "display", keyword("grid")),
        declaration(gridName, "width", length(390)),
        declaration(gridName, "height", length(300)),
        declaration(gridName, "gridTemplateColumns", {
          kind: "tracks",
          tracks: [
            bareLength(72),
            { fr: 1 },
            "auto",
            "min-content",
            "max-content",
            { min: bareLength(24), max: { fr: 2 } },
          ],
        }),
        declaration(gridName, "gridTemplateRows", {
          kind: "tracks",
          tracks: [{ min: keyword("auto").value, max: { fr: 1 } }, bareLength(48)],
        }),
        declaration(gridName, "gap", length(4)),
      ],
      children: gridChildren,
    }),
  ),
);

const typeName = "typography";
const typeLines: [string, string, Json[]][] = [
  [
    "family",
    "Fallback family sample",
    [
      declaration(typeName, "fontFamily", keyword("Segoe UI Variable Text, Segoe UI, sans-serif")),
      declaration(typeName, "fontSize", length(18)),
      declaration(typeName, "fontWeight", number(600)),
      declaration(typeName, "fontOpticalSize", keyword("auto")),
    ],
  ],
  [
    "italic",
    "Italic underline sample",
    [
      declaration(typeName, "fontStyle", keyword("italic")),
      declaration(typeName, "textDecorationLine", keyword("underline")),
      declaration(typeName, "letterSpacing", length(0.4)),
    ],
  ],
  [
    "metrics",
    "Line metrics sample",
    [
      declaration(typeName, "lineHeight", number(1.25)),
      declaration(typeName, "lineSpacing", length(2)),
      declaration(typeName, "textAlign", keyword("center")),
      declaration(typeName, "verticalAlign", keyword("baseline")),
    ],
  ],
  [
    "pre",
    "preformatted  text",
    [
      declaration(typeName, "whiteSpace", keyword("pre-wrap")),
      declaration(typeName, "textTransform", keyword("uppercase")),
    ],
  ],
];
write(
  typeName,
  model(
    typeName,
    element(typeName, "typography/root", "main", {
      role: "container",
      style: [
        declaration(typeName, "direction", keyword("column")),
        declaration(typeName, "gap", length(12)),
        declaration(typeName, "width", length(390)),
      ],
      children: typeLines.map(([id, text, style]) =>
        textElement(typeName, `typography/${id}`, text, style),
      ),
    }),
  ),
);

const paintName = "paint";
write(
  paintName,
  model(
    paintName,
    element(paintName, "paint/root", "main", {
      role: "container",
      style: [
        declaration(paintName, "width", length(240)),
        declaration(paintName, "height", length(180)),
        declaration(paintName, "background", color("#102030")),
        declaration(paintName, "color", color("#f0f8ff")),
        declaration(paintName, "opacity", number(0.96)),
        declaration(paintName, "borderWidth", length(3)),
        declaration(paintName, "borderStyle", keyword("solid")),
        declaration(paintName, "borderColor", color("#80c0ff")),
        declaration(paintName, "borderRadius", length(12)),
        declaration(paintName, "borderTopLeftRadius", length(4)),
        declaration(paintName, "borderTopWidth", length(2)),
        declaration(paintName, "borderRightColor", color("#4080c0")),
        declaration(paintName, "borderBottomStyle", keyword("dashed")),
        declaration(paintName, "borderLeftWidth", length(1)),
        declaration(paintName, "boxShadow", keyword("2px 4px 8px #00000080")),
        declaration(paintName, "dotRadius", length(1.5)),
        declaration(paintName, "dotColor", color("#ffffff80")),
        declaration(paintName, "tileWidth", length(16)),
        declaration(paintName, "tileHeight", length(16)),
        declaration(paintName, "backdropBlur", length(6)),
        declaration(paintName, "transform", {
          kind: "transforms",
          operations: [
            { translate: { x: bareLength(2), y: bareLength(3) } },
            { scale: { x: 1.02, y: 1.02 } },
            { rotate: { degrees: 1.5 } },
          ],
        }),
        declaration(paintName, "transformOriginX", length(50, "percent")),
        declaration(paintName, "transformOriginY", length(50, "percent")),
      ],
      children: [textElement(paintName, "paint/text", "paint surface")],
    }),
  ),
);

const rolesName = "roles-layer-motion";
const roleNodes = [
  element(rolesName, "roles/container", "div", {
    role: "container",
    children: [textNode(rolesName, "roles/container/text", "container")],
  }),
  textElement(rolesName, "roles/text", "text role"),
  element(rolesName, "roles/image", "img", {
    role: "image",
    props: { src: literal("image.png"), alt: literal("image role") },
  }),
  element(rolesName, "roles/button", "button", {
    role: "button",
    children: [textNode(rolesName, "roles/button/text", "button")],
  }),
  element(rolesName, "roles/text-field", "input", {
    role: "textField",
    props: { value: literal("text field") },
  }),
  element(rolesName, "roles/list", "ul", {
    role: "list",
    children: [
      element(rolesName, "roles/list-item", "li", {
        role: "listItem",
        children: [textNode(rolesName, "roles/list-item/text", "list item")],
      }),
    ],
  }),
  element(rolesName, "roles/scroll", "div", {
    role: "scroll",
    style: [
      declaration(rolesName, "height", length(80)),
      declaration(rolesName, "overflowY", keyword("scroll")),
    ],
    children: [textNode(rolesName, "roles/scroll/text", "scroll content")],
  }),
  element(rolesName, "roles/link", "a", {
    role: "link",
    props: { href: literal("/target") },
    children: [textNode(rolesName, "roles/link/text", "link")],
  }),
];
const layered = layer(
  rolesName,
  "roles/layer-outer",
  [declaration(rolesName, "paddingTop", length(4))],
  layer(
    rolesName,
    "roles/layer-inner",
    [declaration(rolesName, "background", color("#202020"))],
    textElement(rolesName, "roles/layered-text", "ordered layer"),
    "background",
  ),
  "padding",
);
const motionTarget = "roles/container";
const motionAt = location(rolesName);
const motion = (id: string, trigger: unknown, easing: unknown): Json => ({
  id,
  target: motionTarget,
  property: "width",
  trigger,
  from: length(100),
  to: length(160, "sp"),
  durationMs: 240,
  delayMs: 0,
  easing,
  iterations: 1,
  reducedMotion: { kind: "replacement", value: length(120) },
  location: motionAt,
});
write(
  rolesName,
  model(
    rolesName,
    element(rolesName, "roles/root", "main", {
      role: "container",
      style: [
        declaration(rolesName, "direction", keyword("column")),
        declaration(rolesName, "gap", length(8)),
      ],
      children: [...roleNodes, layered],
    }),
    {
      motion: [
        motion(
          "motion-01-state",
          { kind: "state", condition: { expr: literal(true), equals: true } },
          { kind: "linear" },
        ),
        motion("motion-02-presence-enter", { kind: "presence", phase: "enter" }, { kind: "ease" }),
        motion("motion-03-presence-exit", { kind: "presence", phase: "exit" }, { kind: "ease-in" }),
        motion("motion-04-gesture", { kind: "gesture" }, { kind: "ease-out" }),
        motion("motion-05-scroll", { kind: "scroll" }, { kind: "ease-in-out" }),
        motion(
          "motion-06-bezier",
          { kind: "gesture" },
          { kind: "cubicBezier", points: [0.2, 0, 0, 1] },
        ),
      ],
    },
  ),
);

const conditionsName = "conditions-tokens";
const conditionLocation = location(conditionsName);
const token = (id: string, group: string, value: unknown): Json => ({
  id,
  name: id,
  group,
  value,
  syntax: "theme",
  location: conditionLocation,
});
write(
  conditionsName,
  model(
    conditionsName,
    element(conditionsName, "conditions/root", "main", {
      role: "container",
      style: [
        declaration(conditionsName, "width", length(200), { minWidth: bareLength(320) }),
        declaration(conditionsName, "width", length(100), { maxWidth: bareLength(500) }),
        declaration(conditionsName, "background", color("#000000"), { colorScheme: "dark" }),
        declaration(conditionsName, "background", color("#ffffff"), { interaction: "hover" }),
        declaration(conditionsName, "opacity", number(0.5), {
          expr: literal(true),
          equals: true,
        }),
        declaration(conditionsName, "color", {
          kind: "token",
          token: "token-color",
          resolved: color("#112233"),
        }),
        declaration(conditionsName, "paddingTop", {
          kind: "token",
          token: "token-space",
          resolved: length(9),
        }),
        declaration(conditionsName, "height", {
          kind: "unresolved",
          text: "height: calc(10px + 1%)",
          reason: "synthetic unresolved value",
          refinement: length(20),
        }),
      ],
      children: [
        textElement(conditionsName, "conditions/inherit", "inherits color", [
          declaration(conditionsName, "color", keyword("inherit")),
        ]),
      ],
    }),
    {
      tokens: [
        token("token-color", "color", color("#112233")),
        token("token-space", "spacing", length(9)),
      ],
    },
  ),
);

console.log("wrote render-windows fixtures");
