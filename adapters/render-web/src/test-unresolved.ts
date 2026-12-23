import { settleStyleAnimations } from "./style-animations.js";
import { controlClipping } from "./control-clipping.js";
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { adapterRoot, type Json } from "./cells.js";
import { ChromeCdp, type ChromePage } from "./chrome.js";
import { executedOrigin, MODEL_ASSET_ORIGIN, navigateExecuted } from "./executed-origin.js";
import {
  baseModel,
  decl,
  keyword,
  length,
  sceneHtml,
  type SceneDecl,
  type SceneNode,
} from "./fixturelib.js";
import { decodePng, hexColor, sample } from "./png.js";
import { pageHtml, resolvedRenderColorScheme } from "./render-page.js";

const location = { file: "src/Test.tsx", line: 1, column: 1, start: 0, end: 1 };
const declaration = (property: string, value: Json, when?: Json) => ({
  property,
  value,
  ...(when ? { when } : {}),
  from: { syntax: "inline", text: `${property}: fixture`, location },
});
const text = (id: string, value: string) => ({
  kind: "text",
  id,
  parts: [{ kind: "literal", value }],
  location,
});

function fixtureModel(rootBackground: Json[]): Json {
  return {
    schemaVersion: 1,
    extractor: { name: "render-web-test", version: "0" },
    files: [{ path: "src/Test.tsx", language: "typescript", sha256: "0".repeat(64) }],
    documentStyle: {
      rootFontSize: { value: 13, unit: "px" },
      body: {
        style: [
          declaration("background", {
            kind: "unresolved",
            text: "var(--page-background)",
            reason: "Cannot prove the effective document style from built CSS",
          }),
        ],
      },
    },
    components: [
      {
        id: "root",
        name: "root",
        location,
        root: {
          kind: "element",
          id: "root-node",
          tag: "main",
          style: [
            declaration("width", { kind: "length", value: 120, unit: "px" }),
            declaration("height", { kind: "length", value: 80, unit: "px" }),
            declaration("fillLayers", {
              kind: "fillLayers",
              layers: [
                {
                  paint: {
                    kind: "radialGradient",
                    shape: "ellipse",
                    extent: "farthestCorner",
                    center: { x: { alignment: 0.5 }, y: { alignment: 0.5 } },
                    stops: [
                      { color: "#cecece", start: { value: 0.8, unit: "px" } },
                      { color: "#00000000", start: { value: 0.8, unit: "px" } },
                    ],
                  },
                  size: {
                    kind: "explicit",
                    width: { value: 20, unit: "px" },
                    height: { value: 20, unit: "px" },
                  },
                  position: { x: { alignment: 0 }, y: { alignment: 0 } },
                  repeat: { x: "repeat", y: "repeat" },
                },
              ],
            }),
            ...rootBackground,
          ],
          children: [
            {
              kind: "element",
              id: "target",
              tag: "div",
              generatedText: { before: { text: "◆", location } },
              style: [
                declaration("width", {
                  kind: "unresolved",
                  text: "var(--width)",
                  reason: "Cannot prove the winning built CSS cascade",
                  refinement: { kind: "length", value: 173, unit: "px" },
                }),
                declaration("height", {
                  kind: "unresolved",
                  text: "var(--height)",
                  reason: "Unsupported value",
                }),
              ],
              unresolvedStyle: [
                {
                  syntax: "stylesheet",
                  text: "@container (width > 10px)",
                  reason: "Unsupported at-rule",
                  location,
                },
              ],
              children: [text("content", "content remains visible")],
              location,
            },
            {
              kind: "element",
              id: "transform-contained",
              tag: "div",
              style: [
                declaration("position", { kind: "keyword", value: "absolute" }),
                declaration("maxWidth", {
                  kind: "unresolved",
                  text: "max-width:8px;",
                  reason: "Cannot prove the winning built CSS cascade",
                }),
                declaration("transform", {
                  kind: "transforms",
                  operations: [
                    {
                      translate: {
                        x: { value: -50, unit: "percent" },
                        y: { value: 0, unit: "px" },
                      },
                    },
                  ],
                }),
              ],
              children: [text("transform-contained-text", "contained")],
              location,
            },
            {
              kind: "element",
              id: "transform-proven",
              tag: "div",
              style: [
                declaration("width", { kind: "length", value: 20, unit: "px" }),
                declaration("transform", {
                  kind: "transforms",
                  operations: [
                    {
                      translate: {
                        x: { value: -50, unit: "percent" },
                        y: { value: 0, unit: "px" },
                      },
                    },
                  ],
                }),
              ],
              children: [],
              location,
            },
            {
              kind: "element",
              id: "transform-origin-proven",
              tag: "div",
              style: [
                declaration("width", { kind: "length", value: 20, unit: "px" }),
                declaration("height", { kind: "length", value: 10, unit: "px" }),
                declaration("transform", {
                  kind: "transforms",
                  operations: [{ scale: { x: 2, y: 2 } }],
                }),
                declaration("transformOriginX", { kind: "length", value: 0, unit: "percent" }),
                declaration("transformOriginY", { kind: "length", value: 0, unit: "percent" }),
              ],
              children: [],
              location,
            },
            {
              kind: "element",
              id: "transform-origin-unresolved",
              tag: "div",
              style: [
                declaration("width", { kind: "length", value: 20, unit: "px" }),
                declaration("height", { kind: "length", value: 10, unit: "px" }),
                declaration("transform", {
                  kind: "transforms",
                  operations: [{ scale: { x: 2, y: 2 } }],
                }),
                declaration("transformOriginX", {
                  kind: "unresolved",
                  text: "var(--origin-x)",
                  reason: "Cannot prove the winning built CSS cascade",
                }),
                declaration("transformOriginY", { kind: "length", value: 0, unit: "percent" }),
              ],
              children: [],
              location,
            },
            {
              kind: "element",
              id: "language",
              tag: "select",
              props: { value: { kind: "literal", value: "ko" } },
              style: [
                declaration("borderTopColor", {
                  kind: "unresolved",
                  text: "var(--border)",
                  reason: "Cannot determine style value from built CSS",
                }),
              ],
              children: [text("language-ko", "한국어"), text("language-en", "English")],
              location,
            },
            {
              kind: "element",
              id: "field",
              tag: "input",
              props: { value: { kind: "literal", value: "kept" } },
              style: [
                declaration("borderColor", {
                  kind: "unresolved",
                  text: "var(--border)",
                  reason: "Cannot determine style value from built CSS",
                }),
              ],
              children: [],
              location,
            },
            {
              kind: "element",
              id: "rem-probe",
              tag: "div",
              style: [
                declaration("width", { kind: "length", value: 2, unit: "rem" }),
                declaration("height", { kind: "length", value: 1, unit: "px" }),
              ],
              children: [],
              location,
            },
            {
              kind: "element",
              id: "wide",
              tag: "div",
              style: [
                declaration("width", { kind: "length", value: 500, unit: "px" }),
                declaration("height", { kind: "length", value: 1, unit: "px" }),
              ],
              children: [],
              location,
            },
            {
              kind: "element",
              id: "svg-probe",
              tag: "svg",
              props: {
                viewBox: { kind: "literal", value: "0 0 24 24" },
                width: { kind: "literal", value: 22 },
                height: { kind: "literal", value: 22 },
              },
              children: [
                {
                  kind: "element",
                  id: "svg-circle-probe",
                  tag: "circle",
                  props: {
                    cx: { kind: "literal", value: 12 },
                    cy: { kind: "literal", value: 12 },
                    r: { kind: "literal", value: 8.75 },
                    fill: { kind: "literal", value: "none" },
                    stroke: { kind: "literal", value: "currentColor" },
                    strokeWidth: { kind: "literal", value: 2.5 },
                    strokeLinecap: { kind: "literal", value: "round" },
                    fillOpacity: { kind: "literal", value: 0.5 },
                  },
                  children: [],
                  location,
                },
                {
                  kind: "element",
                  id: "svg-lowered-probe",
                  tag: "path",
                  props: {
                    d: { kind: "literal", value: "m6 9 6 6 6-6" },
                    "stroke-width": { kind: "literal", value: 1.75 },
                  },
                  children: [],
                  location,
                },
                {
                  kind: "element",
                  id: "svg-inline-style-probe",
                  tag: "path",
                  props: {
                    d: { kind: "literal", value: "M2 2h20" },
                    style: {
                      kind: "literal",
                      value: {
                        opacity: 0.72,
                        stroke: "rgb(1, 2, 3)",
                        strokeDasharray: "5 4",
                        strokeWidth: 4,
                      },
                    },
                  },
                  children: [],
                  location,
                },
              ],
              location,
            },
            {
              kind: "element",
              id: "svg-namespace-probe",
              tag: "svg",
              props: {
                viewBox: { kind: "literal", value: "0 0 24 24" },
                width: { kind: "literal", value: 24 },
                height: { kind: "literal", value: 24 },
              },
              children: [
                {
                  kind: "element",
                  id: "svg-symbol-probe",
                  tag: "symbol",
                  props: {
                    id: { kind: "literal", value: "render-web-symbol" },
                  },
                  children: [
                    {
                      kind: "element",
                      id: "svg-symbol-path-probe",
                      tag: "path",
                      props: {
                        d: { kind: "literal", value: "M6 9l6 6 6-6" },
                      },
                      children: [],
                      location,
                    },
                  ],
                  location,
                },
                {
                  kind: "element",
                  id: "svg-use-probe",
                  tag: "use",
                  props: {
                    href: { kind: "literal", value: "#render-web-symbol" },
                  },
                  children: [],
                  location,
                },
                {
                  kind: "element",
                  id: "svg-foreign-object-probe",
                  tag: "foreignObject",
                  props: {
                    width: { kind: "literal", value: 24 },
                    height: { kind: "literal", value: 24 },
                  },
                  children: [
                    {
                      kind: "element",
                      id: "svg-foreign-html-probe",
                      tag: "div",
                      children: [],
                      location,
                    },
                  ],
                  location,
                },
              ],
              location,
            },
            {
              kind: "element",
              id: "grid-alignment",
              tag: "div",
              style: [
                declaration("display", { kind: "keyword", value: "grid" }),
                declaration("width", { kind: "length", value: 100, unit: "px" }),
                declaration("height", { kind: "length", value: 40, unit: "px" }),
                declaration("justifyItems", { kind: "keyword", value: "center" }),
                declaration("alignItems", { kind: "keyword", value: "end" }),
              ],
              children: [
                {
                  kind: "element",
                  id: "grid-default",
                  tag: "div",
                  style: [
                    declaration("width", { kind: "length", value: 10, unit: "px" }),
                    declaration("height", { kind: "length", value: 10, unit: "px" }),
                  ],
                  children: [],
                  location,
                },
                {
                  kind: "element",
                  id: "grid-self",
                  tag: "div",
                  style: [
                    declaration("width", { kind: "length", value: 10, unit: "px" }),
                    declaration("height", { kind: "length", value: 10, unit: "px" }),
                    declaration("justifySelf", { kind: "keyword", value: "end" }),
                    declaration("alignSelf", { kind: "keyword", value: "start" }),
                  ],
                  children: [],
                  location,
                },
              ],
              location,
            },
            {
              kind: "element",
              id: "flex-content",
              tag: "div",
              style: [
                declaration("display", { kind: "keyword", value: "flex" }),
                declaration("direction", { kind: "keyword", value: "row" }),
                declaration("wrap", { kind: "keyword", value: "wrap" }),
                declaration("width", { kind: "length", value: 30, unit: "px" }),
                declaration("height", { kind: "length", value: 60, unit: "px" }),
                declaration("alignContent", { kind: "keyword", value: "spaceBetween" }),
              ],
              children: [0, 1].map((index) => ({
                kind: "element",
                id: `flex-line-${index}`,
                tag: "div",
                style: [
                  declaration("width", { kind: "length", value: 20, unit: "px" }),
                  declaration("height", { kind: "length", value: 10, unit: "px" }),
                ],
                children: [],
                location,
              })),
              location,
            },
            {
              kind: "element",
              id: "flex-column-reverse",
              tag: "div",
              style: [
                declaration("display", { kind: "keyword", value: "flex" }),
                declaration("direction", { kind: "keyword", value: "column-reverse" }),
                declaration("gap", { kind: "length", value: 8, unit: "px" }),
                declaration("width", { kind: "length", value: 200, unit: "px" }),
              ],
              children: [
                {
                  kind: "element",
                  id: "flex-col-rev-a",
                  tag: "div",
                  style: [declaration("height", { kind: "length", value: 32, unit: "px" })],
                  children: [],
                  location,
                },
                {
                  kind: "element",
                  id: "flex-col-rev-b",
                  tag: "div",
                  style: [declaration("height", { kind: "length", value: 32, unit: "px" })],
                  children: [],
                  location,
                },
              ],
              location,
            },
            {
              kind: "element",
              id: "flex-row-reverse",
              tag: "div",
              style: [
                declaration("display", { kind: "keyword", value: "flex" }),
                declaration("direction", { kind: "keyword", value: "row-reverse" }),
                declaration("justifyContent", { kind: "keyword", value: "spaceBetween" }),
                declaration("width", { kind: "length", value: 200, unit: "px" }),
              ],
              children: [
                {
                  kind: "element",
                  id: "flex-row-rev-first",
                  tag: "div",
                  style: [
                    declaration("width", { kind: "length", value: 40, unit: "px" }),
                    declaration("height", { kind: "length", value: 20, unit: "px" }),
                  ],
                  children: [],
                  location,
                },
                {
                  kind: "element",
                  id: "flex-row-rev-second",
                  tag: "div",
                  style: [
                    declaration("width", { kind: "length", value: 50, unit: "px" }),
                    declaration("height", { kind: "length", value: 20, unit: "px" }),
                  ],
                  children: [],
                  location,
                },
              ],
              location,
            },
          ],
          location,
        },
      },
    ],
  };
}

const resolvedBackground = [
  declaration("background", {
    kind: "unresolved",
    text: "var(--background)",
    reason: "Cannot determine style value from built CSS",
  }),
  declaration("background", { kind: "color", value: "#171717" }, { colorScheme: "dark" }),
];
const unresolvedBackground = [
  declaration("background", {
    kind: "unresolved",
    text: "var(--background)",
    reason: "Cannot determine style value from built CSS",
    refinement: { kind: "color", value: "#171717" },
  }),
];

function percentHeightChainModel(): Json {
  const percent = { kind: "length", value: 100, unit: "percent" };
  const zero = { kind: "length", value: 0, unit: "px" };
  const element = (id: string, style: Json[], children: Json[] = []) => ({
    kind: "element",
    id,
    tag: "div",
    style,
    children,
    location,
  });
  return {
    schemaVersion: 1,
    extractor: { name: "render-web-test", version: "0" },
    files: [{ path: "src/Test.tsx", language: "typescript", sha256: "0".repeat(64) }],
    components: [
      {
        id: "root",
        name: "root",
        location,
        root: element(
          "percent-root",
          [
            declaration("display", { kind: "keyword", value: "flex" }),
            declaration("direction", { kind: "keyword", value: "column" }),
            declaration("width", percent),
            declaration("height", percent),
          ],
          [
            element(
              "flex-chain",
              [
                declaration("grow", { kind: "number", value: 1 }),
                declaration("shrink", { kind: "number", value: 1 }),
                declaration("flexBasis", { kind: "length", value: 0, unit: "percent" }),
                declaration("minHeight", zero),
              ],
              [
                element(
                  "flex-percent",
                  [declaration("height", percent)],
                  [
                    element(
                      "grid-chain",
                      [
                        declaration("display", { kind: "keyword", value: "grid" }),
                        declaration("height", percent),
                        declaration("gridTemplateRows", {
                          kind: "tracks",
                          tracks: [{ fr: 1 }, "auto"],
                        }),
                      ],
                      [
                        element(
                          "grid-percent",
                          [
                            declaration("height", percent),
                            declaration("position", { kind: "keyword", value: "relative" }),
                          ],
                          [
                            element("absolute-fill", [
                              declaration("position", { kind: "keyword", value: "absolute" }),
                              declaration("top", zero),
                              declaration("right", zero),
                              declaration("bottom", zero),
                              declaration("left", zero),
                            ]),
                          ],
                        ),
                        element("grid-footer", [
                          declaration("height", { kind: "length", value: 10, unit: "px" }),
                        ]),
                      ],
                    ),
                  ],
                ),
              ],
            ),
          ],
        ),
      },
    ],
  };
}

function documentShellHeightModel(): Json {
  const element = (id: string, tag: string, children: Json[] = [], style?: Json[]) => ({
    kind: "element",
    id,
    tag,
    ...(style ? { style } : {}),
    children,
    location,
  });
  return {
    schemaVersion: 1,
    extractor: { name: "render-web-test", version: "0" },
    files: [{ path: "src/Test.tsx", language: "typescript", sha256: "0".repeat(64) }],
    components: [
      {
        id: "root",
        name: "root",
        location,
        root: element("document-html", "html", [
          element("document-body", "body", [
            element(
              "document-content",
              "div",
              [],
              [declaration("height", { kind: "length", value: 1200, unit: "px" })],
            ),
          ]),
        ]),
      },
    ],
  };
}

function observedControlStateModel(): Json {
  const literal = (value: string) => ({ kind: "literal", value });
  const observed = (field: string, value: string, source = "property") => ({
    [`data-dui-control-${field}`]: literal(value),
    [`data-dui-control-${field}-source`]: literal(source),
  });
  const element = (id: string, tag: string, children: Json[], props: Json = {}) => ({
    kind: "element",
    id,
    tag,
    props,
    children,
    location,
  });
  return {
    schemaVersion: 1,
    extractor: { name: "render-web-test", version: "0" },
    files: [{ path: "src/Test.tsx", language: "typescript", sha256: "0".repeat(64) }],
    components: [
      {
        id: "root",
        name: "root",
        location,
        root: element("control-root", "form", [
          element("control-email", "input", [], {
            type: literal("email"),
            placeholder: literal("you@example.com"),
            ...observed("value", "admin@example.com"),
          }),
          element("control-agree", "input", [], {
            type: literal("checkbox"),
            ...observed("checked", "true"),
            ...observed("indeterminate", "false", "markup"),
          }),
          element("control-mixed", "input", [], {
            type: literal("checkbox"),
            ...observed("checked", "false", "markup"),
            ...observed("indeterminate", "true"),
          }),
          element("control-notes", "textarea", [text("control-notes-text", "markup text")], {
            ...observed("value", "typed text"),
          }),
          element(
            "control-pick",
            "select",
            [
              element("control-pick-a", "option", [text("control-pick-a-text", "a")], {
                ...observed("selected", "false", "markup"),
              }),
              element("control-pick-b", "option", [text("control-pick-b-text", "b")], {
                selected: { kind: "literal", value: true },
                ...observed("selected", "false"),
              }),
              element("control-pick-c", "option", [text("control-pick-c-text", "c")], {
                ...observed("selected", "true"),
              }),
            ],
            observed("selected-index", "2"),
          ),
        ]),
      },
    ],
  };
}

function unresolvedTextModel(): Json {
  const opaque = { kind: "opaque", text: "projectLabel()", reads: [] };
  const diagnostic =
    "pure function() - unproven: the expression cannot be proven from the extracted facts";
  const element = (id: string, tag: string, children: Json[], props?: Json) => ({
    kind: "element",
    id,
    tag,
    ...(props ? { props } : {}),
    children,
    location,
  });
  return {
    schemaVersion: 1,
    extractor: { name: "render-web-test", version: "0" },
    files: [{ path: "src/Test.tsx", language: "typescript", sha256: "0".repeat(64) }],
    components: [
      {
        id: "root",
        name: "root",
        location,
        root: element("unresolved-text-root", "main", [
          element(
            "unresolved-select",
            "select",
            [
              element("select-alpha", "option", [text("select-alpha-text", "Alpha")], {
                value: { kind: "literal", value: "alpha" },
              }),
              element("select-beta", "option", [text("select-beta-text", "Beta")], {
                value: { kind: "literal", value: "beta" },
              }),
            ],
            {
              "aria-label": { kind: "literal", value: "Project" },
              value: opaque,
            },
          ),
          element("unresolved-option-select", "select", [
            element(
              "unresolved-option",
              "option",
              [
                {
                  kind: "placeholder",
                  id: "unresolved-option-placeholder",
                  reason: diagnostic,
                  subject: "function",
                  location,
                },
              ],
              { value: { kind: "literal", value: "unknown" } },
            ),
          ]),
          element("attribute-option-select", "select", [
            element("attribute-option", "option", [], {
              value: { kind: "literal", value: "attribute" },
              label: opaque,
            }),
          ]),
          element("unresolved-text-host", "div", [
            {
              kind: "text",
              id: "unresolved-text-part",
              parts: [
                { kind: "literal", value: "before " },
                opaque,
                { kind: "literal", value: " after" },
              ],
              location,
            },
          ]),
          element("unresolved-button", "button", [text("button-text", "Button")], {
            "aria-label": opaque,
            value: opaque,
          }),
          element("unresolved-input", "input", [], {
            "aria-label": { kind: "literal", value: "Label" },
            placeholder: opaque,
          }),
          element("unresolved-svg", "svg", [
            element(
              "unresolved-svg-text",
              "text",
              [
                {
                  kind: "text",
                  id: "unresolved-svg-text-part",
                  parts: [opaque],
                  location,
                },
              ],
              {
                x: { kind: "literal", value: 0 },
                y: { kind: "literal", value: 10 },
              },
            ),
          ]),
        ]),
      },
    ],
  };
}

function geometryScript(): string {
  return `(() => ({
    scrollX: window.scrollX,
    scrollWidth: document.documentElement.scrollWidth,
    boxes: Array.from(document.querySelectorAll('body *'))
      .filter((element) => !(element instanceof HTMLElement) ||
        (!element.classList.contains('dui-unresolved-label') &&
          !element.classList.contains('dui-unresolved-layer')))
      .map((element, index) => {
        const rect = element.getBoundingClientRect();
        return {
          index,
          tag: element.tagName,
          id: element instanceof HTMLElement ? element.dataset.duiNode ?? element.id : '',
          x: rect.x,
          y: rect.y,
          width: rect.width,
          height: rect.height,
        };
      }),
  }))()`;
}

async function openModel(
  cdp: ChromeCdp,
  scratch: string,
  name: string,
  model: Json,
  input: Json,
): Promise<{ page: ChromePage; path: string }> {
  const browserJs = readFileSync(resolve(adapterRoot, "dist/browser.js"), "utf8");
  const html = pageHtml(model, input, browserJs, false);
  const path = join(scratch, `${name}.html`);
  writeFileSync(path, html);
  const page = await cdp.page(390, 844, resolvedRenderColorScheme(model, input));
  await cdp.navigate(page, pathToFileURL(path).href);
  assert.equal(await cdp.evaluate(page, "window.__duiRenderReady === true"), true);
  return { page, path };
}

// App stylesheets loaded at the executed origin declare CSS transitions and animations. A
// capture shows their settled end state, the way a page looks once it has settled, so two
// renders of the same model measure the same boxes and colours. dui's own motion records are
// plain Web Animations with fixture-controlled time and are never finished by this step.
function styleAnimationSettleTest(): void {
  const scratch = mkdtempSync(join(tmpdir(), "dui-render-web-style-animations-"));
  try {
    const served = join(scratch, "served");
    mkdirSync(join(served, "assets"), { recursive: true });
    writeFileSync(
      join(served, "assets/motion.css"),
      [
        ".moving-transition{display:block;height:20px;width:200px !important;",
        "background-color:rgba(0, 0, 255, 0.15);",
        "transition:width 600s linear,background-color 600s linear}",
        "@keyframes grow{from{width:20px}to{width:150px}}",
        ".moving-finite{display:block;height:20px;width:20px;animation:grow 600s linear forwards}",
        "@keyframes pulse{from{width:30px}to{width:90px}}",
        ".moving-infinite{display:block;height:20px;width:30px;animation:pulse 1s linear infinite}",
        // A scroll-driven animation has no clock; it follows the capture's scroll position.
        "@keyframes slide{from{width:40px}to{width:160px}}",
        ".moving-scroll{display:block;height:20px;width:10px;animation:slide linear both;",
        "animation-timeline:scroll(root)}",
        ".tall{display:block;height:3000px}",
        ".dui-motion{display:block;height:20px}",
      ].join("\n"),
    );
    const element = (id: string, className: string, style: Json[] = []): Json => ({
      kind: "element",
      id,
      tag: "div",
      props: { class: { kind: "literal", value: className } },
      style,
      children: [],
      location,
    });
    const model: Json = {
      schemaVersion: 1,
      extractor: { name: "render-web-test", version: "0" },
      files: [{ path: "src/Test.tsx", language: "typescript", sha256: "0".repeat(64) }],
      components: [
        {
          id: "root",
          name: "root",
          location,
          root: {
            kind: "element",
            id: "moving-root",
            tag: "main",
            children: [
              {
                kind: "element",
                id: "moving-sheet",
                tag: "link",
                props: {
                  rel: { kind: "literal", value: "stylesheet" },
                  href: { kind: "literal", value: "/assets/motion.css" },
                },
                children: [],
                location,
              },
              element("moving-transition", "moving-transition", [
                declaration("width", { kind: "length", value: 10, unit: "px" }),
              ]),
              element("moving-finite", "moving-finite"),
              element("moving-infinite", "moving-infinite"),
              element("dui-motion", "dui-motion"),
              element("moving-scroll", "moving-scroll"),
              element("tall", "tall"),
            ],
            location,
          },
        },
      ],
      motion: [
        {
          id: "dui-motion-record",
          target: "dui-motion",
          property: "width",
          trigger: { kind: "gesture" },
          from: { kind: "length", value: 40, unit: "px" },
          to: { kind: "length", value: 120, unit: "px" },
          durationMs: 1000,
          easing: { kind: "linear" },
          location,
        },
      ],
      executedDocument: {
        url: "https://dui.local/moving",
        servedRoot: pathToFileURL(`${served}/`).href,
      },
    };
    const modelPath = join(scratch, "model.json");
    writeFileSync(modelPath, JSON.stringify(model));
    const render = (name: string) => {
      const boxes = join(scratch, `${name}.boxes.json`);
      const png = join(scratch, `${name}.png`);
      const stdout = execFileSync(
        process.execPath,
        [
          resolve(adapterRoot, "dist/render-model.js"),
          "--model",
          modelPath,
          "--component",
          "root",
          "--width",
          "390",
          "--height",
          "844",
          "--out",
          png,
          "--boxes-out",
          boxes,
        ],
        { encoding: "utf8" },
      );
      const report = JSON.parse(stdout.trim().split("\n").at(-1) ?? "{}") as Json;
      return { report, boxesText: readFileSync(boxes, "utf8"), png: readFileSync(png) };
    };
    const first = render("first");
    const second = render("second");
    const boxes = new Map<string, Json>(
      (JSON.parse(first.boxesText) as Json[]).map((box) => [String(box.id), box]),
    );
    const transition = boxes.get("moving-transition");
    assert.ok(
      first.report.styleAnimations.finishedTransitions >= 1,
      `the fixture starts a stylesheet transition: ${JSON.stringify(first.report)}`,
    );
    assert.equal(transition?.width, 200, JSON.stringify(transition));
    assert.equal(transition?.background.color, "rgba(0, 0, 255, 0.15)", JSON.stringify(transition));
    assert.equal(boxes.get("moving-finite")?.width, 150, "a finite CSS animation ends filled");
    assert.ok(first.report.styleAnimations.finishedAnimations >= 1, JSON.stringify(first.report));
    const infinite = boxes.get("moving-infinite");
    assert.equal(infinite?.width, 30, "an infinite CSS animation is held at its start time");
    assert.equal(infinite?.styleAnimation, "unresolved", JSON.stringify(infinite));
    assert.deepEqual(first.report.styleAnimations.unresolved, [
      {
        node: "moving-infinite",
        pseudoElement: null,
        animationName: "pulse",
        reason: "infinite CSS animation has no settled end state; shown at its start time",
      },
    ]);
    assert.equal(first.report.styleAnimations.running, 0, JSON.stringify(first.report));
    assert.equal(first.report.styleAnimations.mode, "finish-finite-hold-infinite-at-zero");
    assert.equal(first.report.styleAnimations.heldAtStart, 1);
    assert.equal(first.report.styleAnimations.failed, 0);
    const scroll = boxes.get("moving-scroll");
    assert.equal(scroll?.width, 40, "a scroll-driven animation shows its state at scroll 0");
    assert.notEqual(scroll?.styleAnimation, "unresolved", JSON.stringify(scroll));
    assert.equal(
      boxes.get("dui-motion")?.width,
      40,
      "dui's own motion record keeps its fixture-controlled time",
    );
    assert.equal(second.boxesText, first.boxesText, "two renders measure identical boxes");
    assert.deepEqual(second.report.styleAnimations, first.report.styleAnimations);
    assert.ok(second.png.equals(first.png), "two renders paint identical pixels");
  } finally {
    rmSync(scratch, { recursive: true, force: true });
  }
}

async function referenceStyleAnimationTest(cdp: ChromeCdp, scratch: string) {
  const file = join(scratch, "reference-animations.html");
  writeFileSync(
    file,
    `<!doctype html><style>
    @keyframes rotate { from { transform: rotate(0deg) } to { transform: rotate(90deg) } }
    @keyframes expand { from { width: 10px } to { width: 80px } }
    #loop{width:32px;height:32px;animation:rotate 2s infinite linear}
    #once{animation:expand 10s linear forwards}
    </style><div data-dui-node="original" id="loop"></div><div id="once"></div>`,
  );
  const page = await cdp.page(390, 844, "light");
  try {
    await cdp.navigate(page, pathToFileURL(file).href);
    const result = await cdp.evaluate(
      page,
      `(async()=>{
      const loop=document.querySelector("#loop"), once=document.querySelector("#once");
      const motion=loop.getAnimations()[0]; motion.currentTime=1000;
      const report=await (${settleStyleAnimations.toString()})();
      await new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r)));
      return [report.mode,report.heldAtStart,report.failed,report.running,
        report.unresolved[0]?.node,loop.hasAttribute("data-dui-style-animation"),
        motion.currentTime,motion.playState,loop.getBoundingClientRect().width,once.offsetWidth];
    })()`,
      true,
    );
    assert.deepEqual(result, [
      "finish-finite-hold-infinite-at-zero",
      1,
      0,
      0,
      null,
      false,
      0,
      "paused",
      32,
      80,
    ]);
  } finally {
    await cdp.closePage(page);
  }
}

async function elementScrollTest(cdp: ChromeCdp, scratch: string): Promise<void> {
  const box = (id: string, changes: Json = {}): SceneNode => ({
    id,
    props: {
      "data-dui-layout-read": "unknown",
      "data-dui-scroll-left": "60",
      "data-dui-scroll-top": "100",
      "data-dui-scroll-max-left": "200",
      "data-dui-scroll-max-top": "160",
      ...changes,
    },
    style: [
      decl("width", length(120)),
      decl("height", length(80)),
      decl("overflowX", keyword("hidden")),
      decl("overflowY", keyword("hidden")),
    ],
    children: [
      { id: id + "-child", style: [decl("width", length(320)), decl("height", length(240))] },
    ],
  });
  const image = `asset-${"a".repeat(64)}.svg`;
  writeFileSync(
    join(scratch, image),
    '<svg xmlns="http://www.w3.org/2000/svg" width="320" height="240"></svg>',
  );
  const model = baseModel({
    id: "root",
    children: [
      box("matched"),
      {
        ...box("intrinsic"),
        children: [
          {
            id: "loaded-image",
            tag: "img",
            props: { assetSrc: image, alt: "" },
            style: [decl("display", keyword("block"))],
          },
        ],
      },
      box("mismatch", { "data-dui-scroll-max-left": "201" }),
      box("unmarked", { "data-dui-layout-read": "known", "data-dui-scroll-status": "restored" }),
      box("fractional", { "data-dui-scroll-left": "60.25" }),
    ],
  });
  model.executedDocument = {
    url: "https://example.test/",
    servedRoot: pathToFileURL(scratch + "/").href,
  };
  model.diagnostics = [{ code: "layout-read-unknown", message: "Element position unverified." }];
  const { page } = await openModel(cdp, scratch, "element-scroll", model, {
    assetBaseUrl: pathToFileURL(scratch + "/").href,
    unresolvedLabels: false,
  });
  const observed = await cdp.evaluate(
    page,
    `window.__duiRenderSettled.then(() => {
    const position = id => {
      const el = document.querySelector('[data-dui-node="' + id + '"]');
      return [el.scrollLeft, el.scrollTop, el.dataset.duiScrollStatus ?? null];
    };
    return [
      position("matched"), position("intrinsic"), position("mismatch"), position("unmarked"), position("fractional"),
      document.querySelectorAll(".dui-unverified-screen").length, window.scrollY
    ];
  })`,
    true,
  );
  assert.deepEqual(observed, [
    [60, 100, "restored"],
    [60, 100, "restored"],
    [0, 0, "unresolved"],
    [0, 0, null],
    [0, 0, "unresolved"],
    1,
    0,
  ]);
  await cdp.closePage(page);
}

async function implicitGridTest(cdp: ChromeCdp, scratch: string): Promise<void> {
  const tracks = (...sizes: number[]) => ({
    kind: "tracks",
    tracks: sizes.map((value) => ({ value, unit: "px" })),
  });
  const grid = (id: string, style: SceneDecl[]): SceneNode => ({
    id,
    tag: "div",
    style: [decl("display", keyword("grid")), ...style],
    children: Array.from({ length: 5 }, (_, i) => ({ id: id + i, tag: "div" })),
  });
  const scene: SceneNode = {
    id: "grids",
    tag: "div",
    children: [
      grid("columns", [
        decl("gridAutoFlow", keyword("column")),
        decl("gridTemplateRows", tracks(10, 20)),
        decl("gridAutoColumns", tracks(40, 50)),
      ]),
      grid("rows", [
        decl("gridAutoFlow", keyword("row")),
        decl("gridTemplateColumns", tracks(40, 50)),
        decl("gridAutoRows", tracks(10, 20)),
      ]),
      grid("unknown", [
        decl("gridAutoFlow", { kind: "unresolved", text: "dense", reason: "unsupported flow" }),
        decl("gridAutoColumns", {
          kind: "unresolved",
          text: "var(--size)",
          reason: "missing token",
          refinement: tracks(99),
        }),
      ]),
    ],
  };
  const reference = sceneHtml(scene, [], { width: 390, height: 844 });
  assert.match(reference, /grid-auto-flow: column/);
  assert.match(reference, /grid-auto-columns: 40px 50px/);
  assert.match(reference, /grid-auto-rows: 10px 20px/);

  const { page } = await openModel(cdp, scratch, "implicit-grid", baseModel(scene), {
    unresolvedLabels: false,
  });
  const result = (await cdp.evaluate(
    page,
    `(() => {
    const result = {};
    for (const el of document.querySelector('[data-dui-node="grids"]').children) {
      const parent = el.getBoundingClientRect();
      result[el.dataset.duiNode] = {
        flow: el.style.gridAutoFlow, columns: el.style.gridTemplateColumns,
        autoColumns: el.style.gridAutoColumns, unresolved: el.dataset.duiUnresolved,
        boxes: Array.from(el.children, child => {
          const rect = child.getBoundingClientRect();
          return [rect.x - parent.x, rect.y - parent.y, rect.width, rect.height];
        }),
      };
    }
    return result;
  })()`,
  )) as Json;
  assert.equal(result.columns.columns, "");
  assert.equal(result.columns.flow, "column");
  assert.deepEqual(result.columns.boxes, [
    [0, 0, 40, 10],
    [0, 10, 40, 20],
    [40, 0, 50, 10],
    [40, 10, 50, 20],
    [90, 0, 40, 10],
  ]);
  assert.equal(result.rows.flow, "row");
  assert.deepEqual(result.rows.boxes, [
    [0, 0, 40, 10],
    [40, 0, 50, 10],
    [0, 10, 40, 20],
    [40, 10, 50, 20],
    [0, 30, 40, 10],
  ]);
  assert.equal(result.unknown.flow, "");
  assert.equal(result.unknown.autoColumns, "");
  assert.match(result.unknown.unresolved, /gridAutoFlow/);
  assert.match(result.unknown.unresolved, /gridAutoColumns/);
  await cdp.closePage(page);
}

/**
 * `gridAutoFlow: row-lanes` stacks every item in the lane that ends first; an item across two
 * lanes starts behind the longer one; a right-to-left grid starts its lanes on the right; a
 * grid whose lanes do not start at its start is reported.
 */
async function laneGridTest(cdp: ChromeCdp, scratch: string): Promise<void> {
  const item = (id: string, height: number, span = false): SceneNode => ({
    id,
    tag: "div",
    style: [
      decl("height", length(height)),
      ...(span ? [decl("gridColumnSpan", { kind: "number", value: 2 })] : []),
    ],
  });
  const grid = (id: string, style: SceneDecl[]): SceneNode => ({
    id,
    tag: "div",
    style: [
      decl("display", keyword("grid")),
      decl("width", length(140)),
      decl("gridTemplateColumns", {
        kind: "tracks",
        tracks: [40, 40, 40].map((value) => ({ value, unit: "px" })),
      }),
      decl("columnGap", length(10)),
      decl("rowGap", length(6)),
      decl("gridAutoFlow", keyword("row-lanes")),
      ...style,
    ],
    children: [
      item(id + "0", 30),
      item(id + "1", 50),
      item(id + "2", 20),
      item(id + "3", 10, true),
      item(id + "4", 15),
    ],
  });
  const scene: SceneNode = {
    id: "grids",
    tag: "div",
    children: [
      grid("ltr", []),
      grid("rtl", [decl("writingDirection", keyword("rtl"))]),
      grid("centred", [decl("justifyContent", keyword("center"))]),
    ],
  };
  const { page } = await openModel(cdp, scratch, "lane-grid", baseModel(scene), {
    unresolvedLabels: false,
  });
  const result = (await cdp.evaluate(
    page,
    `(() => {
    const result = {};
    for (const el of document.querySelector('[data-dui-node="grids"]').children) {
      const parent = el.getBoundingClientRect();
      result[el.dataset.duiNode] = {
        height: parent.height, unresolved: el.dataset.duiUnresolved ?? "",
        boxes: Array.from(el.children, child => {
          const rect = child.getBoundingClientRect();
          return [rect.x - parent.x, rect.y - parent.y, rect.width, rect.height];
        }),
      };
    }
    return result;
  })()`,
  )) as Json;
  assert.deepEqual(result.ltr.boxes, [
    [0, 0, 40, 30],
    [50, 0, 40, 50],
    [100, 0, 40, 20],
    [0, 56, 90, 10],
    [100, 26, 40, 15],
  ]);
  assert.equal(result.ltr.height, 66);
  assert.deepEqual(result.rtl.boxes, [
    [100, 0, 40, 30],
    [50, 0, 40, 50],
    [0, 0, 40, 20],
    [50, 56, 90, 10],
    [0, 26, 40, 15],
  ]);
  assert.match(result.centred.unresolved, /gridAutoFlow/);
  assert.doesNotMatch(result.ltr.unresolved, /gridAutoFlow/);
  await cdp.closePage(page);
}

/**
 * `tableLayout: grow` gives each column its widest cell and shares the room left by the
 * columns' largest `grow`; without room a table keeps its automatic widths; with room and
 * no growing column it is reported.
 */
async function tableGrowTest(cdp: ChromeCdp, scratch: string): Promise<void> {
  const cell = (id: string, width: number, grow?: number): SceneNode => ({
    id,
    tag: "td",
    style: [
      decl("paddingStart", length(0)),
      decl("paddingEnd", length(0)),
      ...(grow === undefined ? [] : [decl("grow", { kind: "number", value: grow })]),
    ],
    children: [{ id: id + "block", tag: "div", style: [decl("width", length(width))] }],
  });
  const spacing = { kind: "dimension", value: 0, unit: "px" };
  const table = (id: string, width: number, shares: [number, number]): SceneNode => ({
    id,
    tag: "table",
    style: [
      decl("width", length(width)),
      decl("tableLayout", keyword("grow")),
      decl("borderSpacing", { kind: "borderSpacing", horizontal: spacing, vertical: spacing }),
    ],
    children: [
      {
        id: id + "head",
        tag: "tr",
        children: [cell(id + "a", 35, shares[0]), cell(id + "b", 47, shares[1])],
      },
      { id: id + "body", tag: "tr", children: [cell(id + "c", 29), cell(id + "d", 10)] },
    ],
  });
  const scene: SceneNode = {
    id: "tables",
    tag: "div",
    children: [
      table("even", 240, [1, 1]),
      table("one", 240, [0, 1]),
      table("none", 240, [0, 0]),
      table("narrow", 80, [1, 1]),
    ],
  };
  const { page } = await openModel(cdp, scratch, "table-grow", baseModel(scene), {
    unresolvedLabels: false,
  });
  const result = (await cdp.evaluate(
    page,
    `(() => {
    const result = {};
    for (const table of document.querySelectorAll('[data-dui-node="tables"] > table')) {
      result[table.dataset.duiNode] = {
        unresolved: table.dataset.duiUnresolved ?? "",
        widths: Array.from(table.rows[0].cells, cell => cell.getBoundingClientRect().width),
      };
    }
    return result;
  })()`,
  )) as Json;
  assert.deepEqual(result.even.widths, [114, 126]);
  assert.deepEqual(result.one.widths, [35, 205]);
  assert.doesNotMatch(result.even.unresolved, /tableLayout/);
  assert.match(result.none.unresolved, /tableLayout/);
  assert.doesNotMatch(result.narrow.unresolved, /tableLayout/);
  assert.deepEqual(result.narrow.widths, [35, 47]);
  await cdp.closePage(page);
}

async function overflowWrapTest(cdp: ChromeCdp, scratch: string): Promise<void> {
  const wrap = (value: string) => decl("overflowWrap", keyword(value));
  const row = (id: string, style: SceneDecl[] = [], width = 80): SceneNode => ({
    id,
    tag: "div",
    text: "UnbrokenIdentifier",
    props: { id },
    style: [decl("width", length(width)), ...style],
  });
  const scene: SceneNode = {
    id: "parent",
    tag: "div",
    style: [wrap("break-word")],
    children: [
      row("implicit"),
      row("explicit", [wrap("inherit")]),
      row("reset", [wrap("normal")]),
      row("anywhere", [wrap("anywhere")]),
      row("nowrap", [decl("whiteSpace", keyword("nowrap"))]),
      row("wide", [], 360),
      row("unknown", [
        decl("overflowWrap", {
          kind: "unresolved",
          text: "var(--wrap)",
          reason: "missing token",
        }),
      ]),
    ],
  };
  const reference = sceneHtml(scene, [], { width: 390, height: 844 });
  assert.match(reference, /overflow-wrap: anywhere/);
  assert.match(reference, /overflow-wrap: normal/);
  assert.match(reference, /id="implicit"[^>]*overflow-wrap: break-word/);
  assert.doesNotMatch(reference, /id="unknown"[^>]*overflow-wrap/);

  const { page } = await openModel(cdp, scratch, "overflow-wrap", baseModel(scene), {
    unresolvedLabels: false,
  });
  const rows = (await cdp.evaluate(
    page,
    `(() => {
        const rows = {};
        for (const el of document.querySelector('[data-dui-node="parent"]').children) {
          const range = document.createRange();
          range.selectNodeContents(el);
          const lines = range.getClientRects().length;
          const overflows = el.scrollWidth > el.clientWidth;
          el.style.width = "min-content";
          rows[el.dataset.duiNode] = {
            lines, overflows, minimum: el.offsetWidth, inline: el.style.overflowWrap,
            unresolved: el.dataset.duiUnresolved ?? "",
          };
        }
        return rows;
      })()`,
  )) as Json;
  for (const id of ["implicit", "explicit", "anywhere"]) {
    assert.ok(rows[id].lines > 1, id);
    assert.equal(rows[id].overflows, false, id);
  }
  for (const id of ["reset", "nowrap"]) {
    assert.equal(rows[id].lines, 1, id);
    assert.equal(rows[id].overflows, true, id);
  }
  assert.equal(rows.wide.lines, 1);
  assert.equal(rows.wide.overflows, false);
  assert.equal(rows.implicit.minimum, rows.reset.minimum);
  assert.ok(rows.anywhere.minimum < rows.implicit.minimum);
  assert.equal(rows.unknown.inline, "");
  assert.match(rows.unknown.unresolved, /overflowWrap/);
  await cdp.closePage(page);
}

/** Reads computed values of the named elements of a scene drawn as the comparison draws it. */
async function computedStyles(
  cdp: ChromeCdp,
  scratch: string,
  scene: SceneNode,
  reads: Record<string, string[]>,
  input: Json = {},
): Promise<Json> {
  const { page } = await openModel(cdp, scratch, scene.id, baseModel(scene), {
    unresolvedLabels: false,
    ...input,
  });
  const result = (await cdp.evaluate(
    page,
    `(() => {
      const result = { reasons: window.__duiRenderWeb.unresolvedReasons() };
      for (const [id, properties] of Object.entries(${JSON.stringify(reads)})) {
        const element = id === "html"
          ? document.documentElement
          : document.querySelector('[data-dui-node="' + id + '"]');
        const style = getComputedStyle(element);
        result[id] = properties.map((name) => style.getPropertyValue(name));
      }
      return result;
    })()`,
  )) as Json;
  await cdp.closePage(page);
  return result;
}

// `rlh` and the canvas follow the root element, which is the root of the model, not the page
// that the renderer puts around it.
async function rootStyleTest(cdp: ChromeCdp, scratch: string): Promise<void> {
  const result = await computedStyles(
    cdp,
    scratch,
    {
      id: "root-style",
      tag: "div",
      style: [decl("lineHeight", length(24)), decl("colorScheme", keyword("dark"))],
      children: [
        {
          id: "child",
          tag: "div",
          style: [
            decl("lineHeight", length(50)),
            decl("height", { kind: "length", value: 2, unit: "rlh" }),
          ],
        },
      ],
    },
    { child: ["height"], html: ["color-scheme"] },
  );
  assert.deepEqual(result.child, ["48px"]);
  assert.deepEqual(result.html, ["dark"]);
}

// The properties of the plain value table reach the page, and a value that this browser does
// not know is reported instead of being left out silently.
async function simpleStyleTest(cdp: ChromeCdp, scratch: string): Promise<void> {
  const em = (value: number) => ({ kind: "length", value, unit: "em" });
  const result = await computedStyles(
    cdp,
    scratch,
    {
      id: "simple-style",
      tag: "div",
      style: [decl("fontSize", length(20)), decl("wordSpacing", em(0.5))],
      children: [
        // An inherited `em` stays the parent's computed length (CSS Cascade 5 §4.4).
        { id: "small", tag: "div", style: [decl("fontSize", length(10))], text: "a b" },
        {
          id: "effects",
          tag: "div",
          style: [
            decl("blendMode", keyword("multiply")),
            decl("resizeHandle", keyword("both")),
            decl("perspectiveDistance", length(300)),
            decl("transformDepthMode", keyword("shared")),
            decl("backFaceVisibility", keyword("hidden")),
            decl("containment", keyword("paint")),
          ],
        },
        { id: "unknown", tag: "div", style: [decl("imageSampling", keyword("smooth"))] },
        {
          id: "turned",
          tag: "div",
          style: [
            decl("transform", {
              kind: "transforms",
              operations: [{ rotate3d: { x: 0, y: 1, z: 0, degrees: 180 } }],
            }),
          ],
        },
      ],
    },
    {
      small: ["word-spacing"],
      effects: [
        "mix-blend-mode",
        "resize",
        "perspective",
        "transform-style",
        "backface-visibility",
        "contain",
      ],
      unknown: ["image-rendering"],
      turned: ["transform"],
    },
  );
  assert.deepEqual(result.small, ["10px"]);
  assert.deepEqual(result.effects, ["multiply", "both", "300px", "preserve-3d", "hidden", "paint"]);
  assert.deepEqual(result.unknown, ["auto"]);
  assert.ok(
    result.reasons.includes("imageSampling: this browser has no such image-rendering value"),
    JSON.stringify(result.reasons),
  );
  assert.match(result.turned[0], /^matrix3d\(-1, 0, 0, 0, 0, 1, 0, 0, 0, 0, -1, 0/);
}

// Layered values keep one entry per layer in every list, front to back, and filters their order.
async function layeredStyleTest(cdp: ChromeCdp, scratch: string): Promise<void> {
  const solid = (angle: number) => ({
    kind: "linearGradient",
    angle,
    stops: [{ color: "#000000" }, { color: "#ffffff" }],
  });
  const px = (value: number) => ({ value, unit: "px" });
  const edges = (amount: Json | number) => ({
    top: amount,
    right: amount,
    bottom: amount,
    left: amount,
  });
  const result = await computedStyles(
    cdp,
    scratch,
    {
      id: "layered-style",
      tag: "div",
      children: [
        {
          id: "mask",
          tag: "div",
          style: [
            decl("maskLayers", {
              kind: "fillLayers",
              layers: [
                { paint: solid(0), mode: "luminance" },
                { paint: solid(90), clip: "contentBox", composite: "exclude" },
              ],
            }),
            decl("filter", {
              kind: "filters",
              operations: [
                { kind: "invert", amount: 1 },
                { kind: "blur", radius: px(3) },
              ],
            }),
          ],
        },
        {
          id: "frame",
          tag: "div",
          style: [
            decl("borderImage", {
              kind: "nineSlice",
              source: solid(90),
              slice: edges(4),
              fill: true,
              width: edges(px(6)),
              outset: edges(0),
              repeat: { x: "round", y: "space" },
            }),
            decl("clipShape", {
              kind: "clipShape",
              clips: [
                {
                  shape: {
                    path: {
                      segments: [
                        { kind: "move", x: 0, y: 0 },
                        { kind: "line", x: 9, y: 9 },
                        { kind: "close" },
                      ],
                    },
                  },
                },
              ],
            }),
          ],
        },
      ],
    },
    {
      mask: ["mask-composite", "mask-mode", "mask-clip", "filter"],
      frame: ["border-image-slice", "border-image-width", "border-image-repeat", "clip-path"],
    },
  );
  assert.deepEqual(result.mask, [
    "exclude, add",
    "match-source, luminance",
    "content-box, border-box",
    "invert(1) blur(3px)",
  ]);
  assert.deepEqual(result.frame, ["4 fill", "6px", "round space", 'path("M 0 0 L 9 9 Z")']);
}

// The spacing lies between lines: none above the first line and none below the last one.
async function lineSpacingTest(cdp: ChromeCdp, scratch: string): Promise<void> {
  const result = await computedStyles(
    cdp,
    scratch,
    {
      id: "line-spacing",
      tag: "div",
      style: [decl("lineHeight", length(20))],
      children: [
        {
          id: "lines",
          tag: "div",
          style: [decl("lineSpacing", length(8)), decl("whiteSpace", keyword("pre"))],
          text: "one\ntwo\nthree",
        },
      ],
    },
    { lines: ["height", "line-height"] },
    { spacingBetweenLines: true },
  );
  assert.deepEqual(result.lines, ["76px", "28px"]);
}

/** Column boxes come from the browser itself when the caller asks for that. */
async function nativeColumnsTest(cdp: ChromeCdp, scratch: string): Promise<void> {
  const scene: SceneNode = {
    id: "native-columns",
    tag: "div",
    style: [decl("columnCount", { kind: "number", value: 3 }), decl("columnFill", keyword("auto"))],
    children: [{ id: "block", tag: "div", style: [decl("height", length(30))] }],
  };
  const reads = { "native-columns": ["column-count", "column-fill"] };
  const native = await computedStyles(cdp, scratch, scene, reads);
  assert.deepEqual(native["native-columns"], ["3", "auto"]);
  const placed = await computedStyles(cdp, scratch, scene, reads, { nativeColumns: false });
  assert.deepEqual(placed["native-columns"], ["auto", "balance"]);
}

// A renderer without a clock paints the start of a motion, so Chrome's picture has to stand
// there too, however long the page took to load.
function heldMotionTest(scratch: string): void {
  const list = join(scratch, "motion.list");
  const easings = ["linear", "ease-out"];
  const outs = easings.map((easing) => join(scratch, `motion-${easing}.png`));
  const line = (easing: string, index: number) =>
    `${resolve(adapterRoot, `fixtures/cells/motion.easing.${easing}.json`)}\t${outs[index]}\t390\t240\n`;
  writeFileSync(list, easings.map(line).join(""));
  execFileSync(process.execPath, [resolve(adapterRoot, "dist/model-boxes.js"), list, "--pictures"]);
  const [first, second] = outs.map((out) => readFileSync(out));
  assert.ok(first.equals(second), "two easings look the same at the start only");
  assert.deepEqual(JSON.parse(readFileSync(`${outs[0]}.json`, "utf8")), []);
}

// The model says what the browser's own style sheet adds. Without it a box has its initial style.
function browserStyleTest(scratch: string): void {
  const cell = (id: string, style: SceneDecl[]): SceneNode => ({
    id,
    tag: "td",
    style: [decl("height", length(60)), ...style],
    children: [{ id: `${id}-box`, tag: "div", style: [decl("height", length(10))] }],
  });
  const model = join(scratch, "browser-style.json");
  writeFileSync(
    model,
    JSON.stringify(
      baseModel({
        id: "page",
        tag: "div",
        children: [
          { id: "list", tag: "ul", children: [{ id: "item", tag: "li", text: "one" }] },
          {
            id: "table",
            tag: "table",
            children: [
              {
                id: "row",
                tag: "tr",
                children: [
                  cell("plain", []),
                  cell("middle", [decl("verticalAlign", keyword("middle"))]),
                ],
              },
            ],
          },
        ],
      }),
    ),
  );
  const out = join(scratch, "browser-style.boxes.json");
  const list = join(scratch, "browser-style.list");
  writeFileSync(list, `${model}\t${out}\t390\t240\n`);
  execFileSync(process.execPath, [resolve(adapterRoot, "dist/model-boxes.js"), list]);
  const boxes = Object.fromEntries(
    JSON.parse(readFileSync(out, "utf8")).map((box: Json) => [box.id, box]),
  );
  assert.deepEqual([boxes.item.x, boxes.item.y], [0, 0]);
  assert.equal(boxes["plain-box"].y, boxes.plain.y);
  assert.equal(boxes["middle-box"].y, boxes.middle.y + 25);
}

async function main(): Promise<void> {
  const scratch = mkdtempSync(join(tmpdir(), "dui-render-web-unresolved-"));
  const cdp = await ChromeCdp.launch();
  try {
    await referenceStyleAnimationTest(cdp, scratch);
    await elementScrollTest(cdp, scratch);
    await implicitGridTest(cdp, scratch);
    await laneGridTest(cdp, scratch);
    await tableGrowTest(cdp, scratch);
    await overflowWrapTest(cdp, scratch);
    await rootStyleTest(cdp, scratch);
    await simpleStyleTest(cdp, scratch);
    await layeredStyleTest(cdp, scratch);
    await lineSpacingTest(cdp, scratch);
    await nativeColumnsTest(cdp, scratch);
    heldMotionTest(scratch);
    browserStyleTest(scratch);
    const documentHeightModel: Json = {
      schemaVersion: 1,
      extractor: { name: "render-web-test", version: "0" },
      files: [{ path: "src/Test.tsx", language: "typescript", sha256: "0".repeat(64) }],
      components: [
        {
          id: "root",
          name: "root",
          location,
          root: {
            kind: "element",
            id: "document-html",
            tag: "html",
            children: [
              {
                kind: "element",
                id: "document-body",
                tag: "body",
                children: [
                  {
                    kind: "element",
                    id: "document-content",
                    tag: "div",
                    style: [declaration("height", { kind: "length", value: 1200, unit: "px" })],
                    children: [],
                    location,
                  },
                ],
                location,
              },
            ],
            location,
          },
        },
      ],
    };
    const documentPage = await openModel(cdp, scratch, "document-height", documentHeightModel, {
      component: "root",
      unresolvedLabels: false,
    });
    const documentMetrics = (await cdp.evaluate(
      documentPage.page,
      `(() => {
        const html = document.querySelector('[data-dui-node="document-html"]');
        const body = document.querySelector('[data-dui-node="document-body"]');
        return {
          htmlHeight: html?.getBoundingClientRect().height,
          bodyHeight: body?.getBoundingClientRect().height,
          outerBodyHeight: document.body.getBoundingClientRect().height,
        };
      })()`,
    )) as Json;
    assert.equal(documentMetrics.htmlHeight, 1200);
    assert.equal(documentMetrics.bodyHeight, 1200);
    assert.equal(documentMetrics.outerBodyHeight, 844);
    await cdp.closePage(documentPage.page);

    // Regression fixture for #1017: two oracle scenarios (sticky and fixed) whose position
    // value is unresolved, plus proven sticky/fixed boxes with an unresolved inset, all at a
    // scrolled reference position. The renderer may use normal flow only as a labelled
    // approximation when the scheme itself is unknown; with a proven scheme it must preserve
    // that layout participation while leaving the unknown inset unproven and unmeasured.
    const positionFixturePath = resolve(adapterRoot, "fixtures/unresolved-position-scroll.json");
    const positionFixture = JSON.parse(readFileSync(positionFixturePath, "utf8")) as Json;
    const positionPage = await openModel(
      cdp,
      scratch,
      "unresolved-position-scroll",
      positionFixture,
      { component: "root", unresolvedLabels: true },
    );
    await cdp.evaluate(positionPage.page, "window.scrollTo(0, 500)", true);
    await cdp.evaluate(
      positionPage.page,
      "new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(() => resolve(true))))",
      true,
    );
    const positionProbe = (await cdp.evaluate(
      positionPage.page,
      `(() => {
        const byId = (id) => document.querySelector('[data-dui-node="' + id + '"]');
        const probe = (id) => {
          const element = byId(id);
          if (!(element instanceof HTMLElement)) return null;
          return {
            inlinePosition: element.style.position,
            inlineTop: element.style.top,
            computedPosition: getComputedStyle(element).position,
            positioning: element.getAttribute('data-dui-positioning'),
            reason: element.getAttribute('data-dui-positioning-reason'),
            approximation: element.getAttribute('data-dui-positioning-approximation'),
            unresolved: element.getAttribute('data-dui-unresolved'),
          };
        };
        return {
          scrollY: window.scrollY,
          stickyPosition: probe('sticky-position-unresolved'),
          fixedPosition: probe('fixed-position-unresolved'),
          stickyInset: probe('sticky-inset-unresolved'),
          fixedInset: probe('fixed-inset-unresolved'),
          staticInset: probe('static-inset-unresolved'),
          inlineOverride: probe('inline-override-control'),
          cascadeOverride: probe('cascade-override-control'),
          independent: probe('independent-control'),
          labels: [...document.querySelectorAll('.dui-unresolved-label')]
            .filter((label) => !label.hidden)
            .map((label) => label.textContent),
        };
      })()`,
    )) as Json;
    assert.equal(positionProbe.scrollY, 500, JSON.stringify(positionProbe));
    for (const key of ["stickyPosition", "fixedPosition"]) {
      const probe = positionProbe[key] as Json;
      assert.equal(probe.inlinePosition, "", `${key}: ${JSON.stringify(positionProbe)}`);
      assert.equal(probe.inlineTop, "", `${key}: ${JSON.stringify(positionProbe)}`);
      assert.equal(probe.positioning, "unverified", `${key}: ${JSON.stringify(positionProbe)}`);
      assert.equal(probe.approximation, "normal-flow", `${key}: ${JSON.stringify(positionProbe)}`);
      assert.match(
        String(probe.reason),
        /normal-flow layout is only an unverified approximation/,
        `${key}: ${JSON.stringify(positionProbe)}`,
      );
    }
    for (const [key, scheme] of [
      ["stickyInset", "sticky"],
      ["fixedInset", "fixed"],
    ] as const) {
      const probe = positionProbe[key] as Json;
      assert.equal(probe.inlinePosition, scheme, `${key}: ${JSON.stringify(positionProbe)}`);
      assert.equal(probe.inlineTop, "", `${key}: ${JSON.stringify(positionProbe)}`);
      assert.equal(probe.computedPosition, scheme, `${key}: ${JSON.stringify(positionProbe)}`);
      assert.equal(probe.positioning, "unverified", `${key}: ${JSON.stringify(positionProbe)}`);
      assert.equal(
        probe.approximation,
        "proven-scheme",
        `${key}: ${JSON.stringify(positionProbe)}`,
      );
      assert.match(
        String(probe.reason),
        /painted position is only an unverified approximation/,
        `${key}: ${JSON.stringify(positionProbe)}`,
      );
    }
    assert.match(String(positionProbe.stickyPosition.reason), /position is unresolved/);
    assert.match(String(positionProbe.fixedPosition.reason), /position is unresolved/);
    assert.match(String(positionProbe.stickyInset.reason), /position sticky depends/);
    assert.match(String(positionProbe.fixedInset.reason), /position fixed depends/);
    assert.equal(positionProbe.staticInset.positioning, null, JSON.stringify(positionProbe));
    assert.equal(
      positionProbe.staticInset.inlinePosition,
      "static",
      "an unresolved inset is irrelevant to a proven static box",
    );
    assert.equal(positionProbe.independent.positioning, null, JSON.stringify(positionProbe));
    assert.equal(positionProbe.independent.inlinePosition, "relative");
    assert.equal(positionProbe.inlineOverride.positioning, null, JSON.stringify(positionProbe));
    assert.equal(
      positionProbe.inlineOverride.inlinePosition,
      "fixed",
      "a fully proven inline style object is the later cascade input and overrides the unproven declaration",
    );
    assert.equal(positionProbe.inlineOverride.inlineTop, "0px");
    assert.equal(positionProbe.cascadeOverride.positioning, null, JSON.stringify(positionProbe));
    assert.equal(
      positionProbe.cascadeOverride.inlinePosition,
      "fixed",
      "a later proven declaration is the winning cascade input and overrides the unproven earlier one",
    );
    assert.equal(
      (positionProbe.labels as string[]).filter(
        (label) => label === "!position unknown (normal-flow approximation)",
      ).length,
      2,
      JSON.stringify(positionProbe.labels),
    );
    assert.equal(
      (positionProbe.labels as string[]).filter(
        (label) => label === "!position unknown (proven-scheme approximation)",
      ).length,
      2,
      JSON.stringify(positionProbe.labels),
    );
    await cdp.closePage(positionPage.page);

    const positionBoxesPath = join(scratch, "unresolved-position-boxes.json");
    execFileSync(
      process.execPath,
      [
        resolve(adapterRoot, "dist/render-model.js"),
        "--model",
        positionFixturePath,
        "--component",
        "root",
        "--width",
        "390",
        "--height",
        "844",
        "--scroll-y",
        "500",
        "--out",
        join(scratch, "unresolved-position.png"),
        "--boxes-out",
        positionBoxesPath,
      ],
      { encoding: "utf8", stdio: "pipe" },
    );
    const positionBoxes = new Map<string, Json>(
      (JSON.parse(readFileSync(positionBoxesPath, "utf8")) as Json[]).map((box) => [
        String(box.id),
        box,
      ]),
    );
    for (const id of ["sticky-position-unresolved", "fixed-position-unresolved"]) {
      assert.deepEqual(
        positionBoxes.get(id)?.positioning,
        {
          status: "unverified",
          reason:
            "box position is unknown because position is unresolved (Cannot prove the winning built CSS cascade); normal-flow layout is only an unverified approximation",
          approximation: "normal-flow",
          properties: ["position"],
        },
        `${id}: ${JSON.stringify(positionBoxes.get(id))}`,
      );
    }
    for (const id of ["sticky-inset-unresolved", "fixed-inset-unresolved"]) {
      assert.equal(positionBoxes.get(id)?.positioning?.status, "unverified", id);
      assert.equal(positionBoxes.get(id)?.positioning?.approximation, "proven-scheme", id);
      assert.deepEqual(positionBoxes.get(id)?.positioning?.properties, ["top"], id);
      assert.match(
        String(positionBoxes.get(id)?.positioning?.reason),
        /the proven scheme is preserved/,
        id,
      );
    }
    assert.equal(positionBoxes.get("static-inset-unresolved")?.positioning, undefined);
    assert.equal(positionBoxes.get("inline-override-control")?.positioning, undefined);
    assert.equal(positionBoxes.get("cascade-override-control")?.positioning, undefined);
    assert.equal(positionBoxes.get("independent-control")?.positioning, undefined);
    assert.equal(
      positionBoxes.get("fixed-inset-unresolved")?.y,
      1032,
      "the proven fixed scheme stays out of flow; only its exact position is unverified metadata",
    );
    assert.equal(
      positionBoxes.get("independent-control")?.y,
      576,
      "a position-dependent inset approximation must not push independent normal-flow siblings",
    );

    const packageBoundaryNames = ["Link", "Meta", "Title", "Style"];
    const packageBoundaryModel: Json = {
      schemaVersion: 1,
      extractor: { name: "render-web-test", version: "0" },
      files: [{ path: "src/Test.tsx", language: "typescript", sha256: "0".repeat(64) }],
      components: [
        {
          id: "root",
          name: "root",
          location,
          root: {
            kind: "element",
            id: "package-boundary-root",
            tag: "main",
            children: [
              ...packageBoundaryNames.map((name) => ({
                kind: "element",
                id: `package-boundary-${name}`,
                tag: name,
                module: "example-package",
                children: [text(`package-boundary-text-${name}`, `visible ${name}`)],
                location,
              })),
              {
                kind: "element",
                id: "package-boundary-childless",
                tag: "Meta",
                module: "example-package",
                location,
              },
              {
                kind: "element",
                id: "package-boundary-solid",
                tag: "Overlay",
                module: "example-package",
                style: [
                  declaration("position", { kind: "keyword", value: "fixed" }),
                  declaration("top", { kind: "length", value: 0, unit: "px" }),
                  declaration("left", { kind: "length", value: 0, unit: "px" }),
                  declaration("right", { kind: "length", value: 0, unit: "px" }),
                  declaration("bottom", { kind: "length", value: 0, unit: "px" }),
                  declaration("width", { kind: "length", value: 1440, unit: "px" }),
                  declaration("height", { kind: "length", value: 920, unit: "px" }),
                  declaration("backgroundColor", {
                    kind: "color",
                    value: "#000000",
                    css: "rgb(0, 0, 0)",
                  }),
                  declaration("zIndex", { kind: "number", value: 50 }),
                ],
                location,
              },
            ],
            location,
          },
        },
      ],
    };
    const packageBoundaryPage = await openModel(
      cdp,
      scratch,
      "package-boundary-html-name-collisions",
      packageBoundaryModel,
      { component: "root", unresolvedLabels: false },
    );
    const packageBoundaryRows = (await cdp.evaluate(
      packageBoundaryPage.page,
      `(() => [...document.querySelectorAll('[data-dui-node^="package-boundary-"]')]
        .filter((element) => element.getAttribute('data-dui-node') !== 'package-boundary-root')
        .map((element) => {
          const rect = element.getBoundingClientRect();
          return {
            id: element.getAttribute('data-dui-node'),
            localName: element.localName,
            display: getComputedStyle(element).display,
            position: getComputedStyle(element).position,
            backgroundColor: getComputedStyle(element).backgroundColor,
            width: rect.width,
            height: rect.height,
            text: element.textContent?.trim(),
            placeholder: element.classList.contains('dui-placeholder'),
            reason: element.getAttribute('aria-description') ?? element.getAttribute('title'),
          };
        }))()`,
    )) as Json[];
    assert.equal(packageBoundaryRows.length, packageBoundaryNames.length + 2);
    for (const [index, row] of packageBoundaryRows
      .slice(0, packageBoundaryNames.length)
      .entries()) {
      const name = packageBoundaryNames[index];
      assert.notEqual(row.localName, name.toLowerCase(), JSON.stringify(row));
      assert.notEqual(row.display, "none", JSON.stringify(row));
      assert.ok(Number(row.height) > 0, JSON.stringify(row));
      assert.equal(row.text, `visible ${name}`, JSON.stringify(row));
    }
    const childlessPackageBoundary = packageBoundaryRows.find(
      (row) => row.id === "package-boundary-childless",
    );
    assert.equal(
      childlessPackageBoundary?.localName,
      "div",
      JSON.stringify(childlessPackageBoundary),
    );
    assert.equal(
      childlessPackageBoundary?.placeholder,
      true,
      JSON.stringify(childlessPackageBoundary),
    );
    assert.match(
      String(childlessPackageBoundary?.reason),
      /package component implementation is not described/,
      JSON.stringify(childlessPackageBoundary),
    );
    assert.ok(
      Number(childlessPackageBoundary?.height) > 0,
      JSON.stringify(childlessPackageBoundary),
    );
    // A childless package boundary is presence-unproven: even with every declaration proven, the
    // package may render no host element at all, so none of them may paint solid content.
    const solidPackageBoundary = packageBoundaryRows.find(
      (row) => row.id === "package-boundary-solid",
    );
    assert.equal(solidPackageBoundary?.placeholder, true, JSON.stringify(solidPackageBoundary));
    // Proven geometry still applies because it is the best evidence for where the host would be,
    // but the solid paint that masqueraded as real UI is cleared.
    assert.equal(solidPackageBoundary?.position, "fixed", JSON.stringify(solidPackageBoundary));
    assert.notEqual(
      solidPackageBoundary?.backgroundColor,
      "rgb(0, 0, 0)",
      JSON.stringify(solidPackageBoundary),
    );
    assert.equal(
      solidPackageBoundary?.backgroundColor,
      "rgba(0, 0, 0, 0)",
      JSON.stringify(solidPackageBoundary),
    );
    assert.equal(Number(solidPackageBoundary?.width), 390, JSON.stringify(solidPackageBoundary));
    await cdp.closePage(packageBoundaryPage.page);

    // #922: a screen whose execution received a non-finite layout answer is unverified. Its
    // observed styles stay drawn and one whole-screen marker states the reason, also when the
    // unresolved labels are hidden.
    const unverifiedScreenModel = (diagnostics: Json[]): Json => ({
      schemaVersion: 1,
      extractor: { name: "render-web-test", version: "0" },
      files: [{ path: "src/Test.tsx", language: "typescript", sha256: "0".repeat(64) }],
      components: [
        {
          id: "root",
          name: "root",
          location,
          root: {
            kind: "element",
            id: "tainted-cell",
            tag: "div",
            props: { "data-dui-layout-read": { kind: "literal", value: "unknown" } },
            style: [
              declaration("paddingStart", { kind: "length", value: 12, unit: "px" }),
              declaration("overflowX", { kind: "keyword", value: "hidden" }),
            ],
            children: [text("tainted-text", "cell")],
            location,
          },
        },
      ],
      diagnostics,
    });
    const unverifiedMessage =
      "Application code received 1 non-finite layout answer(s) before settle (scrollWidth x1).";
    for (const unresolvedLabels of [true, false]) {
      const unverifiedPage = await openModel(
        cdp,
        scratch,
        `unverified-screen-${unresolvedLabels}`,
        unverifiedScreenModel([{ code: "layout-read-unknown", message: unverifiedMessage }]),
        { component: "root", unresolvedLabels },
      );
      const unverified = (await cdp.evaluate(
        unverifiedPage.page,
        `(() => {
          const cell = document.querySelector('[data-dui-node="tainted-cell"]');
          const markers = [...document.querySelectorAll('.dui-unverified-screen')];
          const marker = markers[0];
          const rect = marker?.getBoundingClientRect();
          return {
            markers: markers.length,
            reason: marker?.dataset.duiVerificationReason,
            label: marker?.querySelector('.dui-unverified-screen-label')?.textContent,
            title: marker?.querySelector('.dui-unverified-screen-label')?.title,
            width: rect?.width,
            height: rect?.height,
            visible: marker ? getComputedStyle(marker).display !== 'none' : false,
            paddingLeft: cell ? getComputedStyle(cell).paddingLeft : undefined,
            overflowX: cell ? getComputedStyle(cell).overflowX : undefined,
            insideTree: Boolean(marker?.closest('[data-dui-node]')),
          };
        })()`,
      )) as Json;
      assert.equal(unverified.markers, 1, JSON.stringify(unverified));
      assert.equal(unverified.reason, "layout-read-unknown");
      assert.equal(unverified.label, "unverified (layout-read-unknown)");
      assert.equal(unverified.title, unverifiedMessage);
      assert.equal(unverified.width, 390);
      assert.equal(unverified.height, 844);
      assert.equal(unverified.visible, true);
      assert.equal(unverified.insideTree, false);
      assert.equal(unverified.paddingLeft, "12px");
      assert.equal(unverified.overflowX, "hidden");
      await cdp.closePage(unverifiedPage.page);
    }

    for (const tainted of [true, false]) {
      const grid = unverifiedScreenModel(
        tainted ? [{ code: "layout-read-unknown", message: unverifiedMessage }] : [],
      );
      grid.components[0].root.style.push(
        declaration("display", { kind: "keyword", value: "grid" }),
        declaration("gridTemplateColumns", {
          kind: "unresolved",
          reason: "track depends on unknown geometry",
          text: "1fr NaNpx 1fr",
          refinement: { kind: "tracks", tracks: [{ fr: 1 }, "auto", { fr: 1 }] },
        }),
      );
      const preview = await openModel(cdp, scratch, `grid-preview-${tainted}`, grid, {
        component: "root",
      });
      const result = (await cdp.evaluate(
        preview.page,
        `(() => {
        const cell = document.querySelector('[data-dui-node="tainted-cell"]');
        return [cell.style.gridTemplateColumns, cell.dataset.duiUnresolved];
      })()`,
      )) as string[];
      assert.equal(result[0], tainted ? "1fr auto 1fr" : "");
      assert.match(result[1], /gridTemplateColumns/);
      await cdp.closePage(preview.page);
    }

    const neverSettledPage = await openModel(
      cdp,
      scratch,
      "unverified-screen-never-settled",
      unverifiedScreenModel([
        { code: "never-settled-time-dependent", message: "1 timer still pending" },
      ]),
      { component: "root", unresolvedLabels: true },
    );
    const neverSettled = (await cdp.evaluate(
      neverSettledPage.page,
      `(() => {
        const marker = document.querySelector('.dui-unverified-screen');
        return {
          reason: marker?.dataset.duiVerificationReason,
          label: marker?.querySelector('.dui-unverified-screen-label')?.textContent,
        };
      })()`,
    )) as Json;
    assert.equal(neverSettled.reason, "never-settled-time-dependent");
    assert.equal(neverSettled.label, "unverified (never-settled-time-dependent)");
    await cdp.closePage(neverSettledPage.page);

    const animatedPage = await openModel(
      cdp,
      scratch,
      "unverified-script-animation",
      unverifiedScreenModel([{ code: "script-animation-unverified", message: "No interpolation" }]),
      { component: "root", unresolvedLabels: false },
    );
    assert.equal(
      await cdp.evaluate(
        animatedPage.page,
        "document.querySelector('.dui-unverified-screen')?.dataset.duiVerificationReason",
      ),
      "script-animation-unverified",
    );
    await cdp.closePage(animatedPage.page);

    const verifiedPage = await openModel(
      cdp,
      scratch,
      "verified-screen",
      unverifiedScreenModel([]),
      { component: "root", unresolvedLabels: true },
    );
    assert.equal(
      await cdp.evaluate(
        verifiedPage.page,
        "document.querySelectorAll('.dui-unverified-screen').length",
      ),
      0,
    );
    await cdp.closePage(verifiedPage.page);

    const clipModel: Json = {
      schemaVersion: 1,
      extractor: { name: "render-web-test", version: "0" },
      files: [{ path: "src/Test.tsx", language: "typescript", sha256: "0".repeat(64) }],
      components: [
        {
          id: "root",
          name: "root",
          location,
          root: {
            kind: "element",
            id: "clip-target",
            tag: "button",
            style: [
              declaration("background", { kind: "color", value: "#ff0000" }),
              declaration("backgroundClip", { kind: "keyword", value: "padding-box" }),
            ],
            children: [text("clip-text", "clip")],
            location,
          },
        },
      ],
    };
    const clipPage = await openModel(cdp, scratch, "background-clip", clipModel, {
      component: "root",
      unresolvedLabels: false,
    });
    const clipValue = await cdp.evaluate(
      clipPage.page,
      `getComputedStyle(document.querySelector('[data-dui-node="clip-target"]')).backgroundClip`,
    );
    assert.equal(clipValue, "padding-box");
    await cdp.closePage(clipPage.page);

    const multicolCard = (id: string, height: number): Json => ({
      kind: "element",
      id,
      tag: "div",
      style: [
        declaration("height", { kind: "length", value: height, unit: "px" }),
        declaration("marginBottom", { kind: "length", value: 12, unit: "px" }),
        declaration("breakInside", { kind: "keyword", value: "avoid" }),
      ],
      children: [],
      location,
    });
    const multicolUnitCard = (id: string, height: number): Json => ({
      kind: "element",
      id,
      tag: "div",
      style: [
        declaration("height", { kind: "length", value: height, unit: "px" }),
        declaration("breakInside", { kind: "keyword", value: "avoid" }),
      ],
      children: [],
      location,
    });
    const multicolModel: Json = {
      schemaVersion: 1,
      extractor: { name: "render-web-test", version: "0" },
      files: [{ path: "src/Test.tsx", language: "typescript", sha256: "0".repeat(64) }],
      components: [
        {
          id: "root",
          name: "root",
          location,
          root: {
            kind: "element",
            id: "multicol-root",
            tag: "main",
            children: [
              {
                kind: "element",
                id: "multicol-balanced",
                tag: "div",
                style: [
                  declaration("width", { kind: "length", value: 500, unit: "px" }),
                  declaration("columnCount", { kind: "number", value: 3 }),
                  declaration("columnGap", { kind: "length", value: 10, unit: "px" }),
                ],
                children: [100, 120, 80, 60, 40].map((height, index) =>
                  multicolCard(`multicol-card-${index + 1}`, height),
                ),
                location,
              },
              {
                kind: "element",
                id: "multicol-font-unit",
                tag: "div",
                style: [
                  declaration("width", { kind: "length", value: 170, unit: "px" }),
                  declaration("fontSize", { kind: "length", value: 20, unit: "px" }),
                  declaration("fontFamily", { kind: "keyword", value: "Arial, sans-serif" }),
                  declaration("columnWidth", { kind: "length", value: 4, unit: "ch" }),
                  declaration("columnGap", { kind: "length", value: 10, unit: "px" }),
                ],
                children: [28, 24, 20, 16].map((height, index) =>
                  multicolUnitCard(`multicol-font-unit-card-${index + 1}`, height),
                ),
                location,
              },
              {
                kind: "element",
                id: "multicol-clamp",
                tag: "div",
                style: [
                  declaration("width", { kind: "length", value: 170, unit: "px" }),
                  declaration("columnWidth", {
                    kind: "clamp",
                    min: { value: 12, unit: "px" },
                    preferred: { value: 24, unit: "px" },
                    max: { value: 40, unit: "px" },
                  }),
                  declaration("columnGap", { kind: "length", value: 10, unit: "px" }),
                ],
                children: [28, 24, 20, 16].map((height, index) =>
                  multicolUnitCard(`multicol-clamp-card-${index + 1}`, height),
                ),
                location,
              },
              {
                kind: "element",
                id: "multicol-zoomed",
                tag: "div",
                style: [
                  declaration("width", { kind: "length", value: 500, unit: "px" }),
                  declaration("columnCount", { kind: "number", value: 3 }),
                  declaration("zoom", { kind: "number", value: 2 }),
                ],
                children: [100, 120].map((height, index) =>
                  multicolCard(`multicol-zoomed-card-${index + 1}`, height),
                ),
                location,
              },
              {
                kind: "element",
                id: "multicol-breakable",
                tag: "div",
                style: [declaration("columnCount", { kind: "number", value: 2 })],
                children: [
                  {
                    kind: "element",
                    id: "multicol-breakable-child",
                    tag: "div",
                    children: [text("multicol-breakable-text", "breakable text")],
                    location,
                  },
                ],
                location,
              },
            ],
            location,
          },
        },
      ],
    };
    const multicolPage = await openModel(cdp, scratch, "multicol", multicolModel, {
      component: "root",
      unresolvedLabels: true,
      nativeColumns: false,
    });
    const multicolGeometry = (await cdp.evaluate(
      multicolPage.page,
      `(() => {
        const box = (id) => {
          const element = document.querySelector('[data-dui-node="' + id + '"]');
          const rect = element.getBoundingClientRect();
          return { x: rect.x, y: rect.y, width: rect.width, height: rect.height, unresolved: element.dataset.duiUnresolved ?? '' };
        };
        const container = box('multicol-balanced');
        const cards = [1, 2, 3, 4, 5].map((index) => {
          const row = box('multicol-card-' + index);
          return { x: row.x - container.x, y: row.y - container.y, width: row.width, height: row.height };
        });
        return {
          containerHeight: container.height,
          cards,
          fontUnit: {
            container: box('multicol-font-unit'),
            cards: [1, 2, 3, 4].map((index) => box('multicol-font-unit-card-' + index)),
          },
          clamp: {
            container: box('multicol-clamp'),
            cards: [1, 2, 3, 4].map((index) => box('multicol-clamp-card-' + index)),
          },
          zoomed: box('multicol-zoomed'),
          breakable: box('multicol-breakable'),
          breakableChild: box('multicol-breakable-child'),
        };
      })()`,
    )) as Json;
    assert.equal(multicolGeometry.containerHeight, 204, JSON.stringify(multicolGeometry));
    assert.deepEqual(
      multicolGeometry.cards.map((row: Json) => [row.x, row.y, row.width]),
      [
        [0, 0, 160],
        [170, 0, 160],
        [340, 0, 160],
        [340, 92, 160],
        [340, 164, 160],
      ],
      JSON.stringify(multicolGeometry),
    );
    assert.deepEqual(
      multicolGeometry.fontUnit.cards
        .slice(0, 3)
        .map((row: Json) => [row.x - multicolGeometry.fontUnit.container.x, row.width]),
      [
        [0, 50],
        [60, 50],
        [120, 50],
      ],
      JSON.stringify(multicolGeometry.fontUnit),
    );
    assert.equal(
      multicolGeometry.fontUnit.container.unresolved ?? "",
      "",
      JSON.stringify(multicolGeometry.fontUnit),
    );
    assert.deepEqual(
      multicolGeometry.clamp.cards
        .slice(0, 3)
        .map((row: Json) => [row.x - multicolGeometry.clamp.container.x, row.width]),
      [
        [0, 26],
        [36, 26],
        [72, 26],
      ],
      JSON.stringify(multicolGeometry.clamp),
    );
    assert.equal(
      multicolGeometry.clamp.container.unresolved ?? "",
      "",
      JSON.stringify(multicolGeometry.clamp),
    );
    assert.match(String(multicolGeometry.zoomed.unresolved), /measurement under zoom/);
    assert.match(String(multicolGeometry.breakable.unresolved), /breakable block content/);
    assert.match(String(multicolGeometry.breakableChild.unresolved), /breakable block content/);
    await cdp.closePage(multicolPage.page);

    const model = fixtureModel(resolvedBackground);
    const input = { component: "root", colorScheme: "dark", unresolvedLabels: true };
    const on = await openModel(cdp, scratch, "labels-on", model, input);
    assert.equal(
      await cdp.evaluate(
        on.page,
        `(() => {
        const target = document.querySelector('[data-dui-node="target"]');
        return target.dataset.duiBefore === "◆" &&
          getComputedStyle(target, "::before").content !== "none" &&
          !target.textContent.includes("◆");
      })()`,
      ),
      true,
    );
    const diagnostics = (await cdp.evaluate(
      on.page,
      `(() => {
        const target = document.querySelector('[data-dui-node="target"]');
        const select = document.querySelector('[data-dui-node="language"]');
        const field = document.querySelector('[data-dui-node="field"]');
        const labels = Array.from(document.querySelectorAll('.dui-unresolved-label'))
          .filter((label) => label instanceof HTMLElement && !label.hidden);
        const targetLabel = labels.find((label) =>
          label instanceof HTMLElement && label.dataset.duiUnresolved?.includes('width'));
        return {
          inlineWidth: target instanceof HTMLElement ? target.style.width : 'missing',
          computedWidth: target instanceof HTMLElement ? getComputedStyle(target).width : 'missing',
          labelCount: labels.length,
          labelText: targetLabel?.textContent ?? '',
          labelTitle: targetLabel?.getAttribute('title') ?? '',
          labelPosition: targetLabel ? getComputedStyle(targetLabel).position : '',
          labelInsideElement: target?.contains(targetLabel ?? null) || select?.contains(targetLabel ?? null),
          selectText: select?.textContent ?? '',
          fieldValue: field instanceof HTMLInputElement ? field.value : '',
          fieldText: field?.textContent ?? '',
          rootBackground: getComputedStyle(document.querySelector('[data-dui-node="root-node"]')).backgroundColor,
          rootFill: getComputedStyle(document.querySelector('[data-dui-node="root-node"]')).backgroundImage,
          rootTile: getComputedStyle(document.querySelector('[data-dui-node="root-node"]')).backgroundSize,
          remWidth: getComputedStyle(document.querySelector('[data-dui-node="rem-probe"]')).width,
          rootFontMarked: document.documentElement.classList.contains('dui-unresolved'),
          targetOutlineWidth: target instanceof HTMLElement ? getComputedStyle(target).outlineWidth : 'missing',
          transformContainedInline: document.querySelector('[data-dui-node="transform-contained"]') instanceof HTMLElement
            ? document.querySelector('[data-dui-node="transform-contained"]').style.transform
            : 'missing',
          transformContainedTitle: Array.from(document.querySelectorAll('.dui-unresolved-label'))
            .find((label) => label instanceof HTMLElement && label.dataset.duiUnresolved?.includes('transform'))
            ?.getAttribute('title') ?? '',
          transformProvenInline: document.querySelector('[data-dui-node="transform-proven"]') instanceof HTMLElement
            ? document.querySelector('[data-dui-node="transform-proven"]').style.transform
            : 'missing',
          transformProvenTranslate: document.querySelector('[data-dui-node="transform-proven"]') instanceof HTMLElement
            ? document.querySelector('[data-dui-node="transform-proven"]').style.translate
            : 'missing',
          transformOriginProven: document.querySelector('[data-dui-node="transform-origin-proven"]') instanceof HTMLElement
            ? document.querySelector('[data-dui-node="transform-origin-proven"]').style.transformOrigin
            : 'missing',
          transformOriginProvenTransform: document.querySelector('[data-dui-node="transform-origin-proven"]') instanceof HTMLElement
            ? document.querySelector('[data-dui-node="transform-origin-proven"]').style.transform
            : 'missing',
          transformOriginUnresolved: document.querySelector('[data-dui-node="transform-origin-unresolved"]') instanceof HTMLElement
            ? document.querySelector('[data-dui-node="transform-origin-unresolved"]').style.transformOrigin
            : 'missing',
          transformOriginUnresolvedTransform: document.querySelector('[data-dui-node="transform-origin-unresolved"]') instanceof HTMLElement
            ? document.querySelector('[data-dui-node="transform-origin-unresolved"]').style.transform
            : 'missing',
        };
      })()`,
    )) as Json;
    assert.equal(diagnostics.inlineWidth, "", "the width refinement must not be painted inline");
    assert.equal(
      diagnostics.transformContainedInline,
      "",
      "a percentage transform must not paint when the element size is unresolved",
    );
    assert.match(
      diagnostics.transformContainedTitle,
      /percentage transform depends on an unresolved element size/,
    );
    assert.notEqual(diagnostics.transformProvenInline, "");
    assert.equal(
      diagnostics.transformProvenTranslate,
      "none",
      "a painted model transform already includes the independent translate property",
    );
    assert.equal(diagnostics.transformOriginProven, "0% 0%");
    assert.notEqual(diagnostics.transformOriginProvenTransform, "");
    assert.equal(
      diagnostics.transformOriginUnresolved,
      "",
      "an unresolved origin axis must not fall back to center",
    );
    assert.equal(
      diagnostics.transformOriginUnresolvedTransform,
      "",
      "a transform must not paint around an assumed center when its origin is unresolved",
    );

    const compactPlaceholderModel = fixtureModel(resolvedBackground);
    compactPlaceholderModel.components[0].root.children = [
      {
        kind: "element",
        id: "compact-control",
        tag: "label",
        style: [
          declaration("display", { kind: "keyword", value: "flex" }),
          declaration("alignItems", { kind: "keyword", value: "center" }),
          declaration("width", { kind: "length", value: 36, unit: "px" }),
          declaration("minHeight", { kind: "length", value: 36, unit: "px" }),
        ],
        children: [
          {
            kind: "placeholder",
            id: "compact-placeholder",
            reason:
              "a long unresolved explanation that is diagnostic metadata and must never sizing the surrounding control " +
              "even when it wraps across many lines in a narrow flex item",
            subject: "state",
            location,
          },
        ],
        location,
      },
    ];
    const compact = await openModel(
      cdp,
      scratch,
      "compact-placeholder",
      compactPlaceholderModel,
      input,
    );
    const compactBox = (await cdp.evaluate(
      compact.page,
      `(() => {
        const control = document.querySelector('[data-dui-node="compact-control"]');
        const placeholder = control?.querySelector('.dui-placeholder');
        const controlRect = control?.getBoundingClientRect();
        const placeholderRect = placeholder?.getBoundingClientRect();
        return { controlHeight: controlRect?.height, placeholderHeight: placeholderRect?.height };
      })()`,
    )) as Json;
    assert.equal(compactBox.controlHeight, 36);
    assert.ok(
      Number(compactBox.placeholderHeight) <= 20,
      `placeholder diagnostics must not inflate the control: ${JSON.stringify(compactBox)}`,
    );
    await cdp.closePage(compact.page);

    const canvasModel = fixtureModel(resolvedBackground);
    canvasModel.components[0].root.style = [
      ...(canvasModel.components[0].root.style ?? []).filter(
        (entry: Json) => entry.property !== "width",
      ),
      declaration("width", { kind: "length", value: 800, unit: "px" }),
    ];
    canvasModel.components[0].root.children = [
      {
        kind: "element",
        id: "unrenderable-canvas",
        tag: "canvas",
        props: {
          width: { kind: "literal", value: "420" },
          height: { kind: "literal", value: "180" },
          "data-dui-canvas-status": { kind: "literal", value: "unrenderable" },
          "data-dui-canvas-reason": { kind: "literal", value: "canvas drawing not rasterized" },
        },
        style: [declaration("display", { kind: "keyword", value: "block" })],
        children: [text("canvas-fallback", "fallback content")],
        location,
      },
      {
        kind: "element",
        id: "laid-out-canvas",
        tag: "canvas",
        props: {
          "data-dui-canvas-status": { kind: "literal", value: "unrenderable" },
          "data-dui-canvas-width": { kind: "literal", value: "686" },
          "data-dui-canvas-height": { kind: "literal", value: "320" },
        },
        style: [declaration("display", { kind: "keyword", value: "block" })],
        location,
      },
      {
        kind: "element",
        id: "zoomed-canvas",
        tag: "canvas",
        props: {
          "data-dui-canvas-status": { kind: "literal", value: "unrenderable" },
          "data-dui-canvas-width": { kind: "literal", value: "343" },
          "data-dui-canvas-height": { kind: "literal", value: "160" },
        },
        style: [
          declaration("display", { kind: "keyword", value: "block" }),
          declaration("zoom", { kind: "number", value: 2 }),
        ],
        location,
      },
    ];
    const canvasPage = await openModel(cdp, scratch, "unrenderable-canvas", canvasModel, input);
    const canvasBoxes = (await cdp.evaluate(
      canvasPage.page,
      `(() => [...document.querySelectorAll('[data-dui-node$="-canvas"]')].map((element) => {
        const rect = element.getBoundingClientRect();
        return {
          node: element.dataset.duiNode,
          placeholder: element.classList.contains('dui-placeholder'),
          label: element.getAttribute('aria-label'),
          reason: element.getAttribute('aria-description'),
          text: element.textContent,
          width: rect.width,
          height: rect.height,
        };
      }))()`,
    )) as Json[];
    assert.deepEqual(
      canvasBoxes.map((box) => [box.node, box.placeholder, box.width, box.height]),
      [
        ["unrenderable-canvas", true, 420, 180],
        ["laid-out-canvas", true, 686, 320],
        ["zoomed-canvas", true, 686, 320],
      ],
      `an unrenderable canvas is a placeholder of its own box: ${JSON.stringify(canvasBoxes)}`,
    );
    assert.equal(canvasBoxes[0].label, "Unknown placeholder: canvas");
    assert.equal(canvasBoxes[0].reason, "unrenderable (canvas drawing not rasterized)");
    assert.ok(
      !String(canvasBoxes[0].text).includes("fallback content"),
      "canvas fallback content is never painted",
    );
    await cdp.closePage(canvasPage.page);
    // Compare a direct browser drawing with an independently encoded frame.
    const frameCommands = [
      ["set", "fillStyle", "#357"],
      ["fillRect", 0, 0, 96, 60],
      ["save"],
      ["beginPath"],
      ["rect", 10, 0, 30, 50],
      ["clip"],
      ["clearRect", 0, 0, 96, 60],
      ["restore"],
      ["setTransform", 1, 0, 0, 1, 20, 10],
      ["setLineDash", 4, 2],
      ["beginPath"],
      ["arc", 20, 15, 12, 0, Math.PI * 2],
      ["stroke"],
      ["path2D"],
      ["rect", 4, 1, 5, 9],
      ["fillPath"],
      ["stroke"],
      ["set", "font", "12px sans-serif"],
      ["fillText", "D", 0, 0],
    ];
    canvasModel.components[0].root.children = [
      frameCommands,
      [...frameCommands, ["drawImage", "remote", 0, 0]],
      [...frameCommands, ["set", "filter", "url(x)"]],
      [...frameCommands, ["save"]],
      [...frameCommands, ["constructor"]],
      [...frameCommands, ["set", "__proto__", 0]],
      [...frameCommands, ["lineTo", "1", 0]],
      [...frameCommands, ["set", "lineWidth", false]],
    ].map((commands, index) => ({
      kind: "element",
      tag: "canvas",
      id: "frame-" + index,
      location,
      props: {
        width: { kind: "literal", value: "96" },
        height: { kind: "literal", value: "60" },
        "data-dui-canvas-status": { kind: "literal", value: "recorded" },
        "data-dui-canvas-frame": {
          kind: "literal",
          value: { version: 1, width: 96, height: 60, commands },
        },
      },
    }));
    const sprite = {
      version: 2,
      width: 8,
      height: 8,
      commands: [
        [
          "gradient",
          "fillStyle",
          "radial",
          [4, 4, 0, 4, 4, 5],
          [
            [0, "red"],
            [1, "blue"],
          ],
        ],
        ["fillRect", 0, 0, 8, 8],
      ],
    };
    const paintCommands = [
      [
        "gradient",
        "fillStyle",
        "linear",
        [0, 0, 0, 60],
        [
          [0, "#842"],
          [1, "#f80"],
        ],
      ],
      ["fillRect", 0, 0, 96, 60],
      ["setTransform", 1, 0, 0, 1, 8, 4],
      [
        "gradient",
        "strokeStyle",
        "conic",
        [0, 24, 12],
        [
          [0, "red"],
          [1, "green"],
        ],
      ],
      ["strokeRect", 0, 0, 48, 24],
      ["drawImage", sprite, 2, 2],
      ["drawImage", sprite, 4, 10, 16, 16],
      ["drawImage", sprite, 0, 0, 4, 4, 32, 16, 24, 24],
    ];
    const invalidPaint = [
      ["gradient", "fillStyle", "linear", [0, 1, 2, 3], [[2, "red"]]],
      ["gradient", "fillStyle", "radial", [0, 0, -1, 4, 4, 5], []],
      ["gradient", "strokeStyle", "conic", [0, 0, 0], [[0, "var(--color)"]]],
      ["gradient", "__proto__", "linear", [0, 1, 2, 3], []],
      ["drawImage", { ...sprite, commands: paintCommands }, 0, 0],
      ["drawImage", { ...sprite, width: 4096, height: 1024 }, 0, 0],
      ["drawImage", "https://example.invalid/image", 0, 0],
    ];
    const paintModel = structuredClone(canvasModel);
    paintModel.components[0].root.children.forEach((child: unknown, index: number) => {
      const el = child as (typeof canvasModel.components)[0]["root"];
      Object.assign(el.props["data-dui-canvas-frame"].value as object, {
        version: 2,
        commands: index === 0 ? paintCommands : [...paintCommands, invalidPaint[index - 1]],
      });
    });
    const transparentFrame = (id: string, commands: unknown[]): Json => ({
      kind: "element",
      tag: "canvas",
      id,
      location,
      props: {
        width: { kind: "literal", value: "96" },
        height: { kind: "literal", value: "60" },
        "data-dui-canvas-status": { kind: "literal", value: "recorded" },
        "data-dui-canvas-frame": {
          kind: "literal",
          value: { version: 1, width: 96, height: 60, commands },
        },
      },
      style: [
        declaration("position", { kind: "keyword", value: "absolute" }),
        declaration("left", { kind: "length", value: 0, unit: "px" }),
        declaration("top", { kind: "length", value: 0, unit: "px" }),
      ],
    });
    const transparentModel = fixtureModel(resolvedBackground);
    transparentModel.components[0].root.children = [
      {
        kind: "element",
        id: "transparent-backing",
        tag: "div",
        location,
        style: [
          declaration("position", { kind: "keyword", value: "absolute" }),
          declaration("left", { kind: "length", value: 0, unit: "px" }),
          declaration("top", { kind: "length", value: 0, unit: "px" }),
          declaration("width", { kind: "length", value: 96, unit: "px" }),
          declaration("height", { kind: "length", value: 60, unit: "px" }),
          declaration("background", { kind: "color", value: "#c00000" }),
        ],
      },
      transparentFrame("transparent-empty", []),
      transparentFrame("transparent-clears", [
        ["setTransform", 2, 0, 0, 2, 0, 0],
        ["clearRect", 0, 0, 48, 30],
        ["save"],
        ["setTransform", 2, 0, 0, 2, 6, 8],
        ["clearRect", 0, 0, 48, 30],
        ["restore"],
        ["setTransform", 1, 0, 0, 1, 0, 0],
      ]),
      transparentFrame("transparent-clip", [
        ["save"],
        ["beginPath"],
        ["rect", 4, 4, 20, 20],
        ["clip"],
      ]),
    ];
    for (const [width, height] of [
      [390, 844],
      [1440, 920],
    ]) {
      const replay = await openModel(cdp, scratch, "canvas-frame-" + width, canvasModel, {
        ...input,
        width,
        height,
      });
      const parity = await cdp.evaluate(
        replay.page,
        `(() => {
        const ref=document.createElement("canvas");
        ref.width=96;ref.height=60;
        const c=ref.getContext("2d");
        c.fillStyle="#357";c.fillRect(0,0,96,60);c.save();c.beginPath();c.rect(10,0,30,50);
        c.clip();c.clearRect(0,0,96,60);c.restore();c.translate(20,10);c.setLineDash([4,2]);
        c.beginPath();c.arc(20,15,12,0,Math.PI*2);c.stroke();const sub=new Path2D();sub.rect(4,1,5,9);c.fill(sub);
        c.arc(30,20,5,NaN,NaN);c.stroke();c.font="12px sans-serif";c.fillText("D",0,0);
        const canvas=document.querySelector('canvas[data-dui-node="frame-0"]');
        return [canvas?.toDataURL()===ref.toDataURL(),document.querySelectorAll('.dui-placeholder[data-dui-node^="frame-"]').length];
      })()`,
      );
      assert.deepEqual(parity, [true, 7]);
      const paint = await openModel(cdp, scratch, "canvas-paints-" + width, paintModel, {
        ...input,
        width,
        height,
      });
      const compared = await cdp.evaluate(
        paint.page,
        `(() => {
        const ref=document.createElement("canvas");
        ref.width=96;ref.height=60;
        const c=ref.getContext("2d");
        const g=c.createLinearGradient(0,0,0,60);
        g.addColorStop(0,"#842");g.addColorStop(1,"#f80");c.fillStyle=g;c.fillRect(0,0,96,60);
        c.translate(8,4);
        const ring=c.createConicGradient(0,24,12);
        ring.addColorStop(0,"red");ring.addColorStop(1,"green");c.strokeStyle=ring;c.strokeRect(0,0,48,24);
        const source=new OffscreenCanvas(8,8), ink=source.getContext("2d");
        const dot=ink.createRadialGradient(4,4,0,4,4,5);
        dot.addColorStop(0,"red");dot.addColorStop(1,"blue");ink.fillStyle=dot;ink.fillRect(0,0,8,8);
        c.drawImage(source,2,2);c.drawImage(source,4,10,16,16);c.drawImage(source,0,0,4,4,32,16,24,24);
        const canvas=document.querySelector('canvas[data-dui-node="frame-0"]');
        return [canvas?.toDataURL()===ref.toDataURL(),document.querySelectorAll('.dui-placeholder[data-dui-node^="frame-"]').length];
      })()`,
      );
      assert.deepEqual(compared, [true, 7]);
      await cdp.closePage(paint.page);

      const transparent = await openModel(
        cdp,
        scratch,
        "canvas-transparent-" + width,
        transparentModel,
        {
          ...input,
          width,
          height,
        },
      );
      await cdp.send(
        "Emulation.setDeviceMetricsOverride",
        {
          width,
          height,
          deviceScaleFactor: 1,
          mobile: false,
          screenWidth: width,
          screenHeight: height,
        },
        transparent.page.sessionId,
      );
      const transparency = (await cdp.evaluate(
        transparent.page,
        `(() => {
        const ref=document.createElement("canvas");
        ref.width=96;ref.height=60;
        const frames=[...document.querySelectorAll('canvas[data-dui-node^="transparent-"]')];
        return {
          transparent: frames.map((canvas) => canvas.toDataURL() === ref.toDataURL()),
          canvases: frames.length,
          placeholders: document.querySelectorAll('.dui-placeholder[data-dui-node^="transparent-"]').length,
        };
      })()`,
      )) as Json;
      assert.deepEqual(transparency, {
        transparent: [true, true, true],
        canvases: 3,
        placeholders: 0,
      });
      const transparentShot = decodePng(await cdp.screenshot(transparent.page));
      assert.deepEqual(
        sample(transparentShot, 24, 24),
        [192, 0, 0, 255],
        `transparent recorded canvases must reveal the backing at viewport ${width}`,
      );
      await cdp.closePage(transparent.page);

      const edges = await cdp.evaluate(
        replay.page,
        `((clip) => {
        const ancestor=document.createElement("div");
        ancestor.style.cssText="position:relative;width:100px;height:40px;overflow:hidden;border:1px solid;";
        document.body.replaceChildren(ancestor);
        const button=document.createElement("button");
        button.style.cssText="display:block;box-sizing:border-box;width:80px;height:24px;margin-left:40px";
        ancestor.append(button);
        const clipped=clip(button);
        ancestor.style.overflow="auto";
        const scroll=clip(button);
        ancestor.style.overflow="hidden";
        button.style.marginLeft="0";
        const fits=clip(button);
        button.style.marginLeft="110px";
        return [clipped,scroll,fits,clip(button),document.documentElement.scrollWidth<=innerWidth];
      })(${controlClipping.toString()})`,
      );
      assert.deepEqual(edges, [{ left: 0, right: 20, top: 0, bottom: 0 }, null, null, null, true]);
      await cdp.closePage(replay.page);
    }

    const focusModel = fixtureModel(resolvedBackground);
    focusModel.components[0].root.children = [
      {
        kind: "element",
        id: "focus-none",
        tag: "input",
        props: { autoFocus: { kind: "literal", value: true } },
        style: [declaration("outline", { kind: "keyword", value: "none" })],
        children: [],
        location,
      },
      {
        kind: "element",
        id: "focus-unresolved-outline",
        tag: "input",
        style: [
          declaration("outlineStyle", {
            kind: "unresolved",
            text: "var(--focus-outline-style)",
            reason: "Cannot prove the winning built CSS cascade",
          }),
        ],
        children: [],
        location,
      },
      {
        kind: "element",
        id: "focus-declared-outline",
        tag: "input",
        style: [
          declaration(
            "outlineWidth",
            { kind: "length", value: 3, unit: "px" },
            { interaction: "focus" },
          ),
          declaration(
            "outlineStyle",
            { kind: "keyword", value: "solid" },
            { interaction: "focus" },
          ),
          declaration(
            "outlineColor",
            { kind: "color", value: "#ff0000" },
            { interaction: "focus" },
          ),
          declaration(
            "outlineOffset",
            { kind: "length", value: 2, unit: "px" },
            { interaction: "focus" },
          ),
        ],
        children: [],
        location,
      },
    ];
    const focusPage = await openModel(cdp, scratch, "focus-outline", focusModel, {
      component: "root",
      colorScheme: "dark",
      unresolvedLabels: false,
    });
    const focusDiagnostics = (await cdp.evaluate(
      focusPage.page,
      `(async () => {
        const key = (element) => element instanceof HTMLElement ? element.dataset.duiNode ?? element.localName : 'none';
        const state = () => {
          const none = document.querySelector('[data-dui-node="focus-none"]');
          const unresolved = document.querySelector('[data-dui-node="focus-unresolved-outline"]');
          const declared = document.querySelector('[data-dui-node="focus-declared-outline"]');
          const noneStyle = none ? getComputedStyle(none) : undefined;
          const unresolvedStyle = unresolved ? getComputedStyle(unresolved) : undefined;
          const declaredStyle = declared ? getComputedStyle(declared) : undefined;
          return {
            active: key(document.activeElement),
            noneInline: none instanceof HTMLElement ? none.style.outline : 'missing',
            noneComputed: noneStyle?.outlineStyle ?? 'missing',
            unresolvedInline: unresolved instanceof HTMLElement ? unresolved.style.outlineStyle : 'missing',
            unresolvedComputed: unresolvedStyle?.outlineStyle ?? 'missing',
            declaredWidth: declaredStyle?.outlineWidth ?? 'missing',
            declaredStyle: declaredStyle?.outlineStyle ?? 'missing',
            declaredColor: declaredStyle?.outlineColor ?? 'missing',
            declaredOffset: declaredStyle?.outlineOffset ?? 'missing',
          };
        };
        const frame = () => new Promise((resolve) => requestAnimationFrame(resolve));
        const initial = state();
        document.querySelector('[data-dui-node="focus-none"]')?.focus();
        await frame();
        const noneFocused = state();
        document.querySelector('[data-dui-node="focus-unresolved-outline"]')?.focus();
        await frame();
        const unresolvedFocused = state();
        document.querySelector('[data-dui-node="focus-declared-outline"]')?.focus();
        await frame();
        return { initial, noneFocused, unresolvedFocused, declaredFocused: state() };
      })()`,
      true,
    )) as Json;
    assert.notEqual(
      focusDiagnostics.initial.active,
      "focus-none",
      "autofocus must not be replayed as host browser focus",
    );
    assert.equal(focusDiagnostics.initial.noneInline, "none");
    assert.equal(focusDiagnostics.noneFocused.active, "focus-none");
    assert.equal(focusDiagnostics.noneFocused.noneComputed, "none");
    assert.equal(focusDiagnostics.unresolvedFocused.active, "focus-unresolved-outline");
    assert.equal(focusDiagnostics.unresolvedFocused.unresolvedInline, "");
    assert.equal(
      focusDiagnostics.unresolvedFocused.unresolvedComputed,
      "none",
      "an unresolved outline must not fall back to the host browser focus ring",
    );
    assert.equal(focusDiagnostics.declaredFocused.active, "focus-declared-outline");
    assert.equal(focusDiagnostics.declaredFocused.declaredWidth, "3px");
    assert.equal(focusDiagnostics.declaredFocused.declaredStyle, "solid");
    assert.equal(focusDiagnostics.declaredFocused.declaredColor, "rgb(255, 0, 0)");
    assert.equal(focusDiagnostics.declaredFocused.declaredOffset, "2px");
    await cdp.closePage(focusPage.page);

    const customPropertiesModel = fixtureModel(resolvedBackground);
    customPropertiesModel.builtCssCascade = {
      version: 1,
      layers: [],
      rules: [
        {
          id: "r000001",
          selector: ".vars",
          selectorAst: { compounds: [{ classes: ["vars"] }] },
          specificity: [0, 1, 0],
          sourceOrder: 0,
          important: false,
          declarations: [
            {
              cssProperty: "--width",
              important: false,
              longhands: [
                {
                  cssProperty: "--width",
                  value: { kind: "length", value: 173, unit: "px" },
                },
              ],
              from: { syntax: "stylesheet", text: "--width:173px;", location },
            },
          ],
        },
      ],
      registeredProperties: [],
      candidateSets: [],
      matchLimits: [],
    };
    for (const [selector, value, order] of [
      [":root", "#cecece", 1],
      [":root[data-theme=dark]", "#404040", 2],
    ] as const) {
      customPropertiesModel.builtCssCascade.rules.push({
        id: `r00000${order + 1}`,
        selector,
        selectorAst: { compounds: [] },
        specificity: [0, 1, 0],
        sourceOrder: order,
        important: false,
        declarations: [
          {
            cssProperty: "--scoped-grid",
            important: false,
            longhands: [{ cssProperty: "--scoped-grid", value: { kind: "color", value } }],
            from: { syntax: "stylesheet", text: `--scoped-grid:${value};`, location },
          },
        ],
      });
    }
    customPropertiesModel.components[0].root.props = {
      "data-theme": { kind: "literal", value: "light" },
    };
    const target = customPropertiesModel.components[0].root.children.find(
      (child: Json) => child.id === "target",
    );
    target.props = { className: { kind: "literal", value: "vars" } };
    const circleProbe = customPropertiesModel.components[0].root.children
      .find((child: Json) => child.id === "svg-probe")
      ?.children.find((child: Json) => child.id === "svg-circle-probe");
    circleProbe.props.fill = { kind: "literal", value: "var(--scoped-grid)" };
    for (const [name, text] of [
      ["--space", "--space:12px;"],
      ["--rail-space", "--rail-space:calc(var(--space) + 8px);"],
    ]) {
      customPropertiesModel.builtCssCascade.rules[0].declarations.push({
        cssProperty: name,
        important: false,
        longhands: [
          {
            cssProperty: name,
            value: { kind: "cssText", value: text.split(":")[1].slice(0, -1) },
          },
        ],
        from: { syntax: "stylesheet", text, location },
      });
    }
    customPropertiesModel.components[0].root.children.push({
      kind: "element",
      id: "calc-input",
      tag: "input",
      props: { type: { kind: "literal", value: "email" } },
      style: [
        declaration("display", { kind: "keyword", value: "block" }),
        declaration("width", { kind: "length", value: 100, unit: "percent" }),
        declaration("fontSize", { kind: "length", value: 16, unit: "px" }),
        declaration("minHeight", {
          kind: "unresolved",
          text: "calc(1.5em + .5rem + calc(1px * 2))",
          reason: "CSS value after custom-property substitution requires unsupported evaluation",
        }),
      ],
      children: [],
      location,
    });
    for (const property of ["marginStart", "marginEnd"]) {
      const margin = declaration(property, {
        kind: "unresolved",
        text: "calc(var(--rail-space) + var(--space)) var(--space)",
        reason: "CSS custom property substitution is required before shorthand decomposition",
      });
      margin.from.text = "margin-inline:calc(var(--rail-space) + var(--space)) var(--space);";
      target.style.push(margin);
    }
    const marginBottom = declaration("marginBottom", {
      kind: "unresolved",
      text: "max(0.75rem, env(safe-area-inset-bottom,0px))",
      reason: "CSS value after custom-property substitution requires unsupported evaluation",
    });
    marginBottom.from.text = "margin-block-end:max(var(--space), env(safe-area-inset-bottom,0px));";
    target.style.push(marginBottom);
    const customPropertiesPage = await openModel(
      cdp,
      scratch,
      "custom-properties",
      customPropertiesModel,
      input,
    );
    const customPropertiesWidth = (await cdp.evaluate(
      customPropertiesPage.page,
      `(() => {
        const element = document.querySelector('[data-dui-node="target"]');
        return {
          inline: element instanceof HTMLElement ? element.style.width : 'missing',
          computed: element ? getComputedStyle(element).width : 'missing',
          marginInlineStart: element ? getComputedStyle(element).marginInlineStart : 'missing',
          marginInlineEnd: element ? getComputedStyle(element).marginInlineEnd : 'missing',
          marginBottom: element ? getComputedStyle(element).marginBottom : 'missing',
          calcInputWidth: getComputedStyle(document.querySelector('[data-dui-node="calc-input"]')).width,
          calcInputHeight: getComputedStyle(document.querySelector('[data-dui-node="calc-input"]')).height,
          calcInputMinHeight: getComputedStyle(document.querySelector('[data-dui-node="calc-input"]')).minHeight,
          scopedBefore: getComputedStyle(document.querySelector('[data-dui-node="svg-circle-probe"]')).fill,
          rootScoped: document.querySelector('[data-dui-node="root-node"]')?.hasAttribute('data-dui-document-root') === true,
        };
      })()`,
    )) as Json;
    await cdp.evaluate(
      customPropertiesPage.page,
      `document.documentElement.setAttribute('data-theme','dark')`,
    );
    customPropertiesWidth.scopedAfterHostDark = await cdp.evaluate(
      customPropertiesPage.page,
      `getComputedStyle(document.querySelector('[data-dui-node="svg-circle-probe"]')).fill`,
    );
    assert.equal(customPropertiesWidth.inline, "var(--width)");
    assert.equal(
      customPropertiesWidth.computed,
      "173px",
      "built custom-property evidence resolves the modelled var() in the browser",
    );
    assert.equal(customPropertiesWidth.marginInlineStart, "32px");
    assert.equal(customPropertiesWidth.marginInlineEnd, "12px");
    assert.equal(customPropertiesWidth.marginBottom, "12px");
    assert.equal(customPropertiesWidth.calcInputWidth, "120px");
    assert.equal(customPropertiesWidth.calcInputHeight, "32.5px");
    assert.equal(customPropertiesWidth.calcInputMinHeight, "32.5px");
    assert.equal(customPropertiesWidth.rootScoped, true);
    assert.equal(customPropertiesWidth.scopedBefore, "rgb(206, 206, 206)");
    assert.equal(
      customPropertiesWidth.scopedAfterHostDark,
      "rgb(206, 206, 206)",
      "document-root custom properties follow the rendered model root, not the host root",
    );
    await cdp.closePage(customPropertiesPage.page);
    assert.notEqual(
      diagnostics.computedWidth,
      "173px",
      "the width refinement must not affect layout",
    );
    assert.ok(Number(diagnostics.labelCount) >= 3, "unresolved nodes must carry badges");
    assert.match(String(diagnostics.labelText), /^!\d+$/, "the badge is a small count");
    assert.match(String(diagnostics.labelTitle), /width/);
    assert.match(String(diagnostics.labelTitle), /height/);
    assert.match(String(diagnostics.labelTitle), /unmapped style/);
    assert.equal(diagnostics.labelPosition, "absolute");
    assert.equal(diagnostics.labelInsideElement, false, "badges must not be inserted into content");
    assert.equal(diagnostics.selectText, "한국어English");
    assert.equal(diagnostics.fieldValue, "kept");
    assert.equal(diagnostics.fieldText, "");
    assert.equal(diagnostics.targetOutlineWidth, "1px", "unresolved nodes carry a visible outline");
    assert.equal(diagnostics.rootBackground, "rgb(23, 23, 23)");
    assert.match(String(diagnostics.rootFill), /radial-gradient/);
    assert.equal(diagnostics.rootTile, "20px 20px");
    assert.equal(diagnostics.remWidth, "26px", "2rem uses the expanded 13px root font size");
    assert.equal(diagnostics.rootFontMarked, false);

    const svgAttributes = (await cdp.evaluate(
      on.page,
      `(() => {
        const svg = document.querySelector('[data-dui-node="svg-probe"]');
        const circle = document.querySelector('[data-dui-node="svg-circle-probe"]');
        const lowered = document.querySelector('[data-dui-node="svg-lowered-probe"]');
        const inline = document.querySelector('[data-dui-node="svg-inline-style-probe"]');
        const inlineComputed = inline ? getComputedStyle(inline) : undefined;
        return {
          viewBox: svg?.getAttribute('viewBox'),
          strokeWidth: circle?.getAttribute('stroke-width'),
          camelStrokeWidth: circle?.getAttribute('strokeWidth'),
          strokeLinecap: circle?.getAttribute('stroke-linecap'),
          fillOpacity: circle?.getAttribute('fill-opacity'),
          computedStrokeWidth: circle ? getComputedStyle(circle).strokeWidth : '',
          loweredStrokeWidth: lowered?.getAttribute('stroke-width'),
          inlineStroke: inlineComputed?.stroke,
          inlineStrokeWidth: inlineComputed?.strokeWidth,
          inlineStrokeDasharray: inlineComputed?.strokeDasharray,
          inlineOpacity: inlineComputed?.opacity,
        };
      })()`,
    )) as Json;
    assert.equal(svgAttributes.viewBox, "0 0 24 24");
    assert.equal(svgAttributes.strokeWidth, "2.5");
    assert.equal(svgAttributes.camelStrokeWidth, null);
    assert.equal(svgAttributes.strokeLinecap, "round");
    assert.equal(svgAttributes.fillOpacity, "0.5");
    assert.equal(svgAttributes.computedStrokeWidth, "2.5px");
    assert.equal(svgAttributes.loweredStrokeWidth, "1.75");
    assert.equal(svgAttributes.inlineStroke, "rgb(1, 2, 3)");
    assert.equal(svgAttributes.inlineStrokeWidth, "4px");
    assert.equal(svgAttributes.inlineStrokeDasharray, "5px, 4px");
    assert.equal(svgAttributes.inlineOpacity, "0.72");

    const svgNamespaces = (await cdp.evaluate(
      on.page,
      `(() => {
        const node = (id) => document.querySelector('[data-dui-node="' + id + '"]');
        const use = node('svg-use-probe');
        const useBox = use?.getBoundingClientRect();
        return {
          svg: node('svg-namespace-probe')?.namespaceURI,
          symbol: node('svg-symbol-probe')?.namespaceURI,
          path: node('svg-symbol-path-probe')?.namespaceURI,
          use: use?.namespaceURI,
          foreignObject: node('svg-foreign-object-probe')?.namespaceURI,
          foreignHtml: node('svg-foreign-html-probe')?.namespaceURI,
          useWidth: useBox?.width ?? 0,
          useHeight: useBox?.height ?? 0,
        };
      })()`,
    )) as Json;
    assert.equal(svgNamespaces.svg, "http://www.w3.org/2000/svg");
    assert.equal(svgNamespaces.symbol, "http://www.w3.org/2000/svg");
    assert.equal(svgNamespaces.path, "http://www.w3.org/2000/svg");
    assert.equal(svgNamespaces.use, "http://www.w3.org/2000/svg");
    assert.equal(svgNamespaces.foreignObject, "http://www.w3.org/2000/svg");
    assert.equal(
      svgNamespaces.foreignHtml,
      "http://www.w3.org/1999/xhtml",
      "foreignObject children are HTML integration content",
    );
    assert.ok(svgNamespaces.useWidth > 0, "use of an SVG symbol has a nonzero width");
    assert.ok(svgNamespaces.useHeight > 0, "use of an SVG symbol has a nonzero height");

    const alignment = (await cdp.evaluate(
      on.page,
      `(() => {
        const box = (id) => document.querySelector('[data-dui-node="' + id + '"]').getBoundingClientRect();
        const grid = box('grid-alignment');
        const gridDefault = box('grid-default');
        const gridSelf = box('grid-self');
        const flex = box('flex-content');
        const first = box('flex-line-0');
        const second = box('flex-line-1');
        return {
          defaultX: gridDefault.x - grid.x,
          defaultY: gridDefault.y - grid.y,
          selfX: gridSelf.x - grid.x,
          selfY: gridSelf.y - grid.y,
          firstY: first.y - flex.y,
          secondY: second.y - flex.y,
        };
      })()`,
    )) as Json;
    assert.equal(alignment.defaultX, 45, "justifyItems centers the default child");
    assert.equal(alignment.defaultY, 10, "alignItems end places the default child at its row end");
    assert.equal(alignment.selfX, 90, "justifySelf overrides the container placement");
    assert.equal(alignment.selfY, 20, "alignSelf overrides the container placement");
    assert.equal(alignment.firstY, 0);
    assert.equal(alignment.secondY, 50, "alignContent distributes wrapped flex lines");

    const reversedFlex = (await cdp.evaluate(
      on.page,
      `(() => {
        const box = (id) => document.querySelector('[data-dui-node="' + id + '"]').getBoundingClientRect();
        const col = box('flex-column-reverse');
        const colA = box('flex-col-rev-a');
        const colB = box('flex-col-rev-b');
        const row = box('flex-row-reverse');
        const rowFirst = box('flex-row-rev-first');
        const rowSecond = box('flex-row-rev-second');
        return {
          colHeight: col.height,
          colAY: colA.y - col.y,
          colBY: colB.y - col.y,
          rowFirstX: rowFirst.x - row.x,
          rowSecondX: rowSecond.x - row.x,
        };
      })()`,
    )) as Json;
    assert.equal(
      reversedFlex.colHeight,
      72,
      "column-reverse container wraps both 32px rows + 8px gap",
    );
    assert.equal(reversedFlex.colBY, 0, "column-reverse places B above A");
    assert.equal(reversedFlex.colAY, 40, "column-reverse places A below B");
    assert.equal(reversedFlex.rowFirstX, 160, "row-reverse places first at the right edge");
    assert.equal(reversedFlex.rowSecondX, 0, "row-reverse places second at the left edge");

    const geometryOn = (await cdp.evaluate(on.page, geometryScript())) as Json;
    await cdp.closePage(on.page);

    const off = await openModel(cdp, scratch, "labels-off", model, {
      ...input,
      unresolvedLabels: false,
    });
    const hiddenLabels = (await cdp.evaluate(
      off.page,
      `Array.from(document.querySelectorAll('.dui-unresolved-label'))
        .filter((label) => label instanceof HTMLElement && !label.hidden).length`,
    )) as number;
    const markerState = (await cdp.evaluate(
      off.page,
      `(() => {
        const target = document.querySelector('[data-dui-node="target"]');
        return {
          marked: target instanceof HTMLElement && target.classList.contains('dui-unresolved'),
          outlineStyle: target instanceof HTMLElement ? getComputedStyle(target).outlineStyle : 'missing',
        };
      })()`,
    )) as Json;
    const geometryOff = (await cdp.evaluate(off.page, geometryScript())) as Json;
    assert.equal(hiddenLabels, 0, "--no-unresolved-labels state must hide every badge");
    assert.equal(markerState.marked, false, "--no-unresolved-labels state must hide every outline");
    assert.equal(markerState.outlineStyle, "none");
    assert.deepEqual(geometryOff, geometryOn, "labels must not change any non-label bounding box");

    const percentChain = await openModel(
      cdp,
      scratch,
      "percent-height-chain",
      percentHeightChainModel(),
      { component: "root", unresolvedLabels: false },
    );
    const percentChainGeometry = (await cdp.evaluate(
      percentChain.page,
      `(() => {
        const box = (id) => document.querySelector('[data-dui-node="' + id + '"]').getBoundingClientRect();
        return {
          target: document.getElementById('dui-target').getBoundingClientRect().height,
          root: box('percent-root').height,
          flex: box('flex-chain').height,
          flexPercent: box('flex-percent').height,
          grid: box('grid-chain').height,
          gridPercent: box('grid-percent').height,
          absolute: box('absolute-fill').height,
        };
      })()`,
    )) as Json;
    assert.equal(percentChainGeometry.target, 844, "the target uses the expansion viewport height");
    assert.equal(percentChainGeometry.root, 844, "the root percentage height resolves");
    assert.equal(percentChainGeometry.flex, 844, "the flex child fills the root");
    assert.equal(
      percentChainGeometry.flexPercent,
      844,
      "height:100% resolves through the flex chain",
    );
    assert.equal(percentChainGeometry.grid, 844, "height:100% enters the grid container");
    assert.equal(
      percentChainGeometry.gridPercent,
      834,
      "height:100% resolves inside the 1fr grid row",
    );
    assert.equal(
      percentChainGeometry.absolute,
      834,
      "an absolute child fills the percentage-height parent",
    );
    await cdp.closePage(percentChain.page);

    const documentShell = await openModel(
      cdp,
      scratch,
      "document-shell-height",
      documentShellHeightModel(),
      { component: "root", unresolvedLabels: false },
    );
    const documentShellGeometry = (await cdp.evaluate(
      documentShell.page,
      `(() => {
        const box = (id) => document.querySelector('[data-dui-node="' + id + '"]').getBoundingClientRect();
        return {
          html: box('document-html').height,
          body: box('document-body').height,
          content: box('document-content').height,
        };
      })()`,
    )) as Json;
    assert.equal(documentShellGeometry.content, 1200);
    assert.equal(
      documentShellGeometry.body,
      1200,
      "a rendered document body keeps its content height",
    );
    assert.equal(
      documentShellGeometry.html,
      1200,
      "a rendered document root keeps its content height",
    );
    await cdp.closePage(documentShell.page);

    await cdp.evaluate(
      off.page,
      "window.scrollTo(48, 0); new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(() => resolve(true))))",
      true,
    );
    const shot = Buffer.from((await cdp.screenshot(off.page)) as Uint8Array);
    const image = decodePng(shot);
    assert.deepEqual(sample(image, 389, 843), hexColor("#171717"));
    await cdp.closePage(off.page);

    const unproven = await openModel(
      cdp,
      scratch,
      "unproven-background",
      fixtureModel(unresolvedBackground),
      input,
    );
    await cdp.evaluate(unproven.page, "window.scrollTo(48, 0)", false);
    const unprovenShot = Buffer.from((await cdp.screenshot(unproven.page)) as Uint8Array);
    assert.deepEqual(sample(decodePng(unprovenShot), 389, 843), hexColor("#ffffff"));
    await cdp.closePage(unproven.page);

    const fallbackModel = fixtureModel(resolvedBackground);
    delete fallbackModel.documentStyle.rootFontSize;
    const fallback = await openModel(cdp, scratch, "root-font-fallback", fallbackModel, input);
    const fallbackDiagnostics = (await cdp.evaluate(
      fallback.page,
      `(() => ({
        remWidth: getComputedStyle(document.querySelector('[data-dui-node="rem-probe"]')).width,
        marked: document.documentElement.classList.contains('dui-unresolved'),
        marker: document.documentElement.dataset.duiUnresolved ?? '',
      }))()`,
    )) as Json;
    assert.equal(fallbackDiagnostics.remWidth, "32px", "unproven root falls back to 16px");
    assert.equal(
      fallbackDiagnostics.marked,
      true,
      "the fallback root carries the unresolved marker",
    );
    assert.match(String(fallbackDiagnostics.marker), /root font size is unproven/);
    await cdp.closePage(fallback.page);

    const schemeModel = fixtureModel(resolvedBackground);
    schemeModel.documentStyle.colorScheme = "dark";
    const provenScheme = await openModel(cdp, scratch, "proven-color-scheme", schemeModel, {
      component: "root",
      unresolvedLabels: true,
    });
    const schemeDiagnostics = (await cdp.evaluate(
      provenScheme.page,
      `(() => ({
        background: getComputedStyle(document.querySelector('[data-dui-node="root-node"]')).backgroundColor,
        marker: document.documentElement.dataset.duiUnresolved ?? '',
      }))()`,
    )) as Json;
    assert.equal(
      schemeDiagnostics.background,
      "rgb(23, 23, 23)",
      "proven model scheme selects dark declarations",
    );
    assert.equal(schemeDiagnostics.marker, "", "a proven scheme has no fallback marker");
    await cdp.closePage(provenScheme.page);

    const explicitLight = await openModel(cdp, scratch, "explicit-light-scheme", schemeModel, {
      component: "root",
      colorScheme: "light",
      unresolvedLabels: true,
    });
    assert.equal(
      await cdp.evaluate(
        explicitLight.page,
        `getComputedStyle(document.querySelector('[data-dui-node="root-node"]')).backgroundColor`,
      ),
      "rgba(0, 0, 0, 0)",
      "an explicit caller scheme wins over the model",
    );
    await cdp.closePage(explicitLight.page);

    const unprovenScheme = await openModel(
      cdp,
      scratch,
      "unproven-color-scheme",
      fixtureModel(resolvedBackground),
      {
        component: "root",
        unresolvedLabels: true,
      },
    );
    const unprovenSchemeDiagnostics = (await cdp.evaluate(
      unprovenScheme.page,
      `(() => ({
        background: getComputedStyle(document.querySelector('[data-dui-node="root-node"]')).backgroundColor,
        marked: document.documentElement.classList.contains('dui-unresolved'),
        marker: document.documentElement.dataset.duiUnresolved ?? '',
      }))()`,
    )) as Json;
    assert.equal(unprovenSchemeDiagnostics.background, "rgba(0, 0, 0, 0)");
    assert.equal(unprovenSchemeDiagnostics.marked, true);
    assert.match(String(unprovenSchemeDiagnostics.marker), /color scheme is unproven/);
    await cdp.closePage(unprovenScheme.page);

    const mediaSchemeModel: Json = {
      schemaVersion: 1,
      extractor: { name: "render-web-test", version: "0" },
      files: [{ path: "src/Test.tsx", language: "typescript", sha256: "0".repeat(64) }],
      documentStyle: { rootFontSize: { value: 16, unit: "px" } },
      builtCssCascade: {
        version: 1,
        layers: [],
        rules: [
          {
            id: "scheme-light",
            selector: ":root",
            selectorAst: { compounds: [] },
            specificity: [0, 1, 0],
            sourceOrder: 0,
            important: false,
            declarations: [
              {
                cssProperty: "--scheme-width",
                important: false,
                longhands: [
                  {
                    cssProperty: "--scheme-width",
                    value: { kind: "length", value: 120, unit: "px" },
                  },
                ],
                from: { syntax: "stylesheet", text: "--scheme-width:120px;", location },
              },
            ],
          },
          {
            id: "scheme-dark",
            selector: ":root",
            selectorAst: { compounds: [] },
            specificity: [0, 1, 0],
            sourceOrder: 1,
            important: false,
            when: [{ query: "(prefers-color-scheme: dark)", colorScheme: "dark" }],
            declarations: [
              {
                cssProperty: "--scheme-width",
                important: false,
                longhands: [
                  {
                    cssProperty: "--scheme-width",
                    value: { kind: "length", value: 240, unit: "px" },
                  },
                ],
                from: { syntax: "stylesheet", text: "--scheme-width:240px;", location },
              },
            ],
          },
        ],
        registeredProperties: [],
        candidateSets: [],
        matchLimits: [],
      },
      components: [
        {
          id: "root",
          name: "root",
          location,
          root: {
            kind: "element",
            id: "media-scheme-root",
            tag: "main",
            style: [
              declaration("width", {
                kind: "unresolved",
                text: "var(--scheme-width)",
                reason: "Cannot determine style value from built CSS",
              }),
              declaration("height", { kind: "length", value: 20, unit: "px" }),
            ],
            children: [],
            location,
          },
        },
      ],
    };
    const mediaSchemeWidth = async (name: string, schemeInput?: "dark") => {
      const mediaInput: Json = { component: "root", unresolvedLabels: true };
      if (schemeInput) mediaInput.colorScheme = schemeInput;
      const page = await openModel(cdp, scratch, name, mediaSchemeModel, mediaInput);
      const result = (await cdp.evaluate(
        page.page,
        `(() => ({
          darkMedia: matchMedia('(prefers-color-scheme: dark)').matches,
          width: getComputedStyle(document.querySelector('[data-dui-node="media-scheme-root"]')).width,
          marker: document.documentElement.dataset.duiUnresolved ?? '',
        }))()`,
      )) as Json;
      await cdp.closePage(page.page);
      return result;
    };
    const defaultScheme = await mediaSchemeWidth("media-scheme-default");
    assert.equal(defaultScheme.darkMedia, false, "the default render is pinned light");
    assert.equal(defaultScheme.width, "120px", "the light custom-property rule applies by default");
    assert.match(String(defaultScheme.marker), /color scheme is unproven/);
    const explicitDarkScheme = await mediaSchemeWidth("media-scheme-dark", "dark");
    assert.equal(explicitDarkScheme.darkMedia, true, "--color-scheme dark is pinned dark");
    assert.equal(explicitDarkScheme.width, "240px", "the dark custom-property rule applies");
    assert.equal(explicitDarkScheme.marker, "", "an explicit scheme has no fallback marker");

    for (const scheme of ["dark", "light"] as const) {
      const inheritModel = fixtureModel(resolvedBackground);
      inheritModel.documentStyle.body.style.push(
        declaration("color", { kind: "color", value: "#eeeef0" }, { colorScheme: "dark" }),
        declaration("color", { kind: "color", value: "#161618" }, { colorScheme: "light" }),
      );
      inheritModel.components[0].root.children.push({
        kind: "element",
        id: `inherit-parent-${scheme}`,
        tag: "p",
        style: [
          declaration("color", {
            kind: "unresolved",
            text: "var(--foreground)",
            reason: "Cannot determine style value from built CSS",
          }),
        ],
        children: [
          {
            kind: "element",
            id: `inherit-link-${scheme}`,
            tag: "a",
            props: { href: { kind: "literal", value: "#" } },
            style: [declaration("color", { kind: "keyword", value: "inherit" })],
            children: [text(`inherit-text-${scheme}`, "inherited")],
            location,
          },
        ],
        location,
      });
      const inheritPage = await openModel(cdp, scratch, `inherit-${scheme}`, inheritModel, {
        component: "root",
        colorScheme: scheme,
        unresolvedLabels: true,
      });
      const inherited = (await cdp.evaluate(
        inheritPage.page,
        `(() => {
          const link = document.querySelector('[data-dui-node="inherit-link-${scheme}"]');
          return {
            inline: link instanceof HTMLElement ? link.style.color : '',
            computed: link ? getComputedStyle(link).color : '',
            marked: link instanceof HTMLElement ? link.dataset.duiUnresolved ?? '' : '',
          };
        })()`,
      )) as Json;
      assert.notEqual(
        inherited.inline,
        "",
        "color:inherit is not dropped for a missing model parent value",
      );
      assert.equal(
        inherited.computed,
        scheme === "dark" ? "rgb(238, 238, 240)" : "rgb(22, 22, 24)",
        "the link uses the document colour inherited through the parent rather than the UA link colour",
      );
      assert.match(String(inherited.marked), /color/);
      await cdp.closePage(inheritPage.page);
    }

    const controlPage = await openModel(
      cdp,
      scratch,
      "observed-control-state",
      observedControlStateModel(),
      { component: "root", unresolvedLabels: false },
    );
    const controlState = (await cdp.evaluate(
      controlPage.page,
      `(() => {
        const node = (id) => document.querySelector('[data-dui-node="' + id + '"]');
        const email = node('control-email');
        return {
          email: email.value,
          placeholderShown: email.matches(':placeholder-shown'),
          agree: node('control-agree').checked,
          mixedChecked: node('control-mixed').checked,
          mixed: node('control-mixed').indeterminate,
          notes: node('control-notes').value,
          pickIndex: node('control-pick').selectedIndex,
          pickText: node('control-pick').selectedOptions[0]?.textContent ?? '',
        };
      })()`,
    )) as Json;
    assert.deepEqual(controlState, {
      email: "admin@example.com",
      placeholderShown: false,
      agree: true,
      mixedChecked: false,
      mixed: true,
      notes: "typed text",
      pickIndex: 2,
      pickText: "c",
    });
    await cdp.closePage(controlPage.page);

    for (const labels of [true, false] as const) {
      const textPage = await openModel(
        cdp,
        scratch,
        `unresolved-text-${labels ? "on" : "off"}`,
        unresolvedTextModel(),
        { component: "root", unresolvedLabels: labels },
      );
      const textDiagnostics = (await cdp.evaluate(
        textPage.page,
        `(() => {
          const select = document.querySelector('[data-dui-node="unresolved-select"]');
          const selected = select instanceof HTMLSelectElement ? select.selectedOptions[0] : undefined;
          const option = document.querySelector('[data-dui-node="unresolved-option"]');
          const attributeOption = document.querySelector('[data-dui-node="attribute-option"]');
          const host = document.querySelector('[data-dui-node="unresolved-text-host"]');
          const button = document.querySelector('[data-dui-node="unresolved-button"]');
          const input = document.querySelector('[data-dui-node="unresolved-input"]');
          const svgText = document.querySelector('[data-dui-node="unresolved-svg-text"]');
          return {
            selectedText: selected?.textContent ?? '',
            selectedTitle: selected?.getAttribute('title') ?? '',
            selectedDescription: selected?.getAttribute('aria-description') ?? '',
            selectedDisabled: selected?.disabled === true,
            selectValue: select instanceof HTMLSelectElement ? select.value : 'missing',
            selectData: select instanceof HTMLElement ? select.dataset.duiUnresolved ?? '' : '',
            selectTitle: select?.getAttribute('title') ?? '',
            optionText: option?.textContent ?? '',
            optionTitle: option?.getAttribute('title') ?? '',
            optionDescription: option?.getAttribute('aria-description') ?? '',
            attributeText: attributeOption?.textContent ?? '',
            attributeLabel: attributeOption?.getAttribute('label'),
            attributeData: attributeOption instanceof HTMLElement ? attributeOption.dataset.duiUnresolved ?? '' : '',
            attributeTitle: attributeOption?.getAttribute('title') ?? '',
            hostText: host?.textContent ?? '',
            hostPlaceholderTitle: host?.querySelector('.dui-placeholder')?.getAttribute('title') ?? '',
            hostPlaceholderDescription: host?.querySelector('.dui-placeholder')?.getAttribute('aria-description') ?? '',
            buttonLabel: button?.getAttribute('aria-label'),
            buttonValue: button?.getAttribute('value'),
            buttonData: button instanceof HTMLElement ? button.dataset.duiUnresolved ?? '' : '',
            buttonTitle: button?.getAttribute('title') ?? '',
            inputPlaceholder: input?.getAttribute('placeholder'),
            inputData: input instanceof HTMLElement ? input.dataset.duiUnresolved ?? '' : '',
            inputTitle: input?.getAttribute('title') ?? '',
            svgTextText: svgText?.textContent ?? '',
            svgTextTitle: svgText?.getAttribute('title') ?? '',
            svgTextDescription: svgText?.getAttribute('aria-description') ?? '',
            bodyText: document.getElementById('dui-target')?.textContent ?? '',
            visibleLabels: Array.from(document.querySelectorAll('.dui-unresolved-label'))
              .filter((label) => label instanceof HTMLElement && !label.hidden).length,
            markedCount: document.querySelectorAll('.dui-unresolved').length,
          };
        })()`,
      )) as Json;
      assert.equal(textDiagnostics.selectedText, "? expression");
      assert.equal(textDiagnostics.selectValue, "");
      assert.equal(textDiagnostics.selectedDisabled, true);
      assert.match(String(textDiagnostics.selectedTitle), /projectLabel\(\)/);
      assert.match(String(textDiagnostics.selectedTitle), /unproven/);
      assert.match(String(textDiagnostics.selectedDescription), /unproven/);
      assert.equal(textDiagnostics.optionText, "? function");
      assert.match(String(textDiagnostics.optionTitle), /pure function\(\)/);
      assert.match(String(textDiagnostics.optionDescription), /the expression cannot be proven/);
      assert.equal(textDiagnostics.attributeText, "");
      assert.equal(textDiagnostics.attributeLabel, null);
      assert.equal(textDiagnostics.hostText, "before ?expression after");
      assert.match(String(textDiagnostics.hostPlaceholderTitle), /projectLabel\(\)/);
      assert.match(String(textDiagnostics.hostPlaceholderDescription), /unproven/);
      assert.equal(textDiagnostics.buttonLabel, null);
      assert.equal(textDiagnostics.buttonValue, null);
      assert.equal(textDiagnostics.inputPlaceholder, null);
      assert.equal(textDiagnostics.svgTextText, "? expression");
      assert.match(String(textDiagnostics.svgTextTitle), /projectLabel\(\)/);
      assert.match(String(textDiagnostics.svgTextDescription), /the expression cannot be proven/);
      assert.match(String(textDiagnostics.selectData), /value/);
      assert.match(String(textDiagnostics.selectTitle), /projectLabel\(\)/);
      assert.match(String(textDiagnostics.attributeTitle), /projectLabel\(\)/);
      assert.match(String(textDiagnostics.buttonTitle), /projectLabel\(\)/);
      assert.match(String(textDiagnostics.inputTitle), /projectLabel\(\)/);
      assert.match(String(textDiagnostics.attributeData), /label/);
      assert.match(String(textDiagnostics.buttonData), /aria-label/);
      assert.match(String(textDiagnostics.buttonData), /value/);
      assert.match(String(textDiagnostics.inputData), /placeholder/);
      assert.doesNotMatch(String(textDiagnostics.bodyText), /pure function\(\)/);
      assert.doesNotMatch(String(textDiagnostics.bodyText), /projectLabel\(\)/);
      assert.doesNotMatch(String(textDiagnostics.bodyText), /the expression cannot be proven/);
      assert.equal(
        Number(textDiagnostics.visibleLabels) > 0,
        labels,
        `visible diagnostic badges follow unresolvedLabels: ${JSON.stringify(textDiagnostics)}`,
      );
      assert.equal(
        Number(textDiagnostics.markedCount) > 0,
        labels,
        `visible diagnostic outlines follow unresolvedLabels: ${JSON.stringify(textDiagnostics)}`,
      );
      await cdp.closePage(textPage.page);
    }

    const missingAsset = (id: string, width?: number, height?: number) => ({
      kind: "element",
      id,
      tag: "img",
      props: {
        assetSrc: {
          kind: "literal",
          value: `asset-${"0".repeat(63)}${id.endsWith("known") ? "1" : "2"}.png`,
        },
        alt: { kind: "literal", value: "" },
        ...(width && height
          ? {
              intrinsicWidth: { kind: "literal", value: width },
              intrinsicHeight: { kind: "literal", value: height },
            }
          : {}),
      },
      children: [],
      location,
    });
    const imageFailureModel: Json = {
      schemaVersion: 1,
      extractor: { name: "render-web-test", version: "0" },
      files: [{ path: "src/Test.tsx", language: "typescript", sha256: "0".repeat(64) }],
      components: [
        {
          id: "root",
          name: "root",
          location,
          root: {
            kind: "element",
            id: "image-root",
            tag: "main",
            children: [
              missingAsset("image-known", 37, 23),
              missingAsset("image-unknown"),
              {
                ...missingAsset("image-buffer"),
                props: { "aria-hidden": { kind: "literal", value: "true" } },
                style: [
                  declaration("position", { kind: "keyword", value: "absolute" }),
                  declaration("width", { kind: "length", unit: "px", value: 0 }),
                  declaration("height", { kind: "length", unit: "px", value: 18 }),
                ],
              },
              text("hint", "Key"),
              {
                ...missingAsset("image-flat", 37, 23),
                style: [
                  declaration("width", { kind: "length", unit: "px", value: 37 }),
                  declaration("height", { kind: "length", unit: "px", value: 0 }),
                ],
              },
            ],
            location,
          },
        },
      ],
    };
    const imagePage = await openModel(cdp, scratch, "image-failure", imageFailureModel, {
      component: "root",
      unresolvedLabels: false,
      assetBaseUrl: pathToFileURL(`${scratch}/`).href,
    });
    await cdp.evaluate(imagePage.page, "window.__duiRenderSettled", true);
    const imageDiagnostics = (await cdp.evaluate(
      imagePage.page,
      `(() => {
        const known = document.querySelector('[data-dui-node="image-known"]');
        const unknown = document.querySelector('[data-dui-node="image-unknown"]');
        return {
          bufferWidth: document.querySelector('[data-dui-node="image-buffer"]').getBoundingClientRect().width,
          bufferHeight: document.querySelector('[data-dui-node="image-buffer"]').getBoundingClientRect().height,
          bufferReason: document.querySelector('[data-dui-node="image-buffer"]').getAttribute('title'),
          flatHeight: document.querySelector('[data-dui-node="image-flat"]').getBoundingClientRect().height,
          unknownWidthPx: unknown.getBoundingClientRect().width,
          knownTag: known?.tagName ?? 'missing',
          knownClass: known instanceof HTMLElement ? known.className : '',
          knownWidth: known instanceof HTMLElement ? known.style.width : '',
          knownHeight: known instanceof HTMLElement ? known.style.height : '',
          knownTitle: known?.getAttribute('title') ?? '',
          unknownTag: unknown?.tagName ?? 'missing',
          unknownClass: unknown instanceof HTMLElement ? unknown.className : '',
          unknownWidth: unknown instanceof HTMLElement ? unknown.style.width : '',
          unknownHeight: unknown instanceof HTMLElement ? unknown.style.height : '',
          remainingImages: document.querySelectorAll('img[data-dui-node^="image-"]').length,
        };
      })()`,
    )) as Json;
    assert.equal(imageDiagnostics.knownTag, "DIV");
    assert.match(String(imageDiagnostics.knownClass), /dui-placeholder/);
    assert.equal(imageDiagnostics.knownWidth, "37px");
    assert.equal(imageDiagnostics.knownHeight, "23px");
    assert.match(String(imageDiagnostics.knownTitle), /image asset failed to load/);
    assert.equal(imageDiagnostics.unknownTag, "DIV");
    assert.match(String(imageDiagnostics.unknownClass), /dui-placeholder/);
    assert.equal(imageDiagnostics.unknownWidth, "");
    assert.equal(imageDiagnostics.unknownHeight, "");
    assert.equal(imageDiagnostics.remainingImages, 0);
    assert.equal(imageDiagnostics.bufferWidth, 0);
    assert.equal(imageDiagnostics.bufferHeight, 18);
    assert.match(String(imageDiagnostics.bufferReason), /image bytes were not materialized/);
    assert.equal(imageDiagnostics.flatHeight, 0);
    assert.ok(imageDiagnostics.unknownWidthPx > 0);
    await cdp.closePage(imagePage.page);

    // A lazy image under `display: none` is never fetched by the browser, even when the
    // executed layout called it intersecting. It must not hold the capture forever.
    const lazyAsset = `asset-${"0".repeat(63)}3.png`;
    writeFileSync(
      join(scratch, lazyAsset),
      Buffer.from(
        "89504e470d0a1a0a0000000d4948445200000001000000010806000000" +
          "1f15c4890000000d49444154789c63f8cf500f0003870180" +
          "5a347d6b0000000049454e44ae426082",
        "hex",
      ),
    );
    const lazyImage = (id: string): Json => ({
      kind: "element",
      id,
      tag: "img",
      props: {
        assetSrc: { kind: "literal", value: lazyAsset },
        alt: { kind: "literal", value: "" },
        loading: { kind: "literal", value: "lazy" },
        "data-dui-lazy-intersection": { kind: "literal", value: "intersecting" },
      },
      children: [],
      location,
    });
    const lazyModel: Json = {
      schemaVersion: 1,
      extractor: { name: "render-web-test", version: "0" },
      files: [{ path: "src/Test.tsx", language: "typescript", sha256: "0".repeat(64) }],
      components: [
        {
          id: "root",
          name: "root",
          location,
          root: {
            kind: "element",
            id: "lazy-root",
            tag: "main",
            children: [
              {
                kind: "element",
                id: "lazy-hidden",
                tag: "div",
                style: [declaration("display", { kind: "keyword", value: "none" })],
                children: [lazyImage("lazy-hidden-image")],
                location,
              },
              lazyImage("lazy-visible-image"),
            ],
            location,
          },
        },
      ],
    };
    const lazyPage = await openModel(cdp, scratch, "lazy-hidden", lazyModel, {
      component: "root",
      unresolvedLabels: false,
      assetBaseUrl: pathToFileURL(`${scratch}/`).href,
    });
    const lazyResult = (await cdp.evaluate(
      lazyPage.page,
      `Promise.race([
        window.__duiRenderSettled.then(() => 'settled'),
        new Promise((resolve) => setTimeout(() => resolve('timeout'), 5000)),
      ]).then((outcome) => ({
        outcome,
        hidden: document.querySelector('[data-dui-node="lazy-hidden-image"]')?.tagName ?? 'missing',
        visible: document.querySelector('[data-dui-node="lazy-visible-image"]')?.tagName ?? 'missing',
        visibleLoaded: document.querySelector('[data-dui-node="lazy-visible-image"]')?.naturalWidth ?? 0,
      }))`,
      true,
    )) as Json;
    assert.equal(lazyResult.outcome, "settled", JSON.stringify(lazyResult));
    assert.equal(lazyResult.hidden, "IMG", JSON.stringify(lazyResult));
    assert.equal(lazyResult.visible, "IMG", JSON.stringify(lazyResult));
    assert.equal(lazyResult.visibleLoaded, 1, JSON.stringify(lazyResult));
    await cdp.closePage(lazyPage.page);

    // Known intrinsic dimensions are facts about the bytes, not author size attributes. An
    // image the stylesheet stretches to its container keeps its aspect ratio, as in a browser.
    const fluidModel: Json = {
      schemaVersion: 1,
      extractor: { name: "render-web-test", version: "0" },
      files: [{ path: "src/Test.tsx", language: "typescript", sha256: "0".repeat(64) }],
      components: [
        {
          id: "root",
          name: "root",
          location,
          root: {
            kind: "element",
            id: "fluid-root",
            tag: "main",
            style: [
              declaration("display", { kind: "keyword", value: "block" }),
              declaration("width", { kind: "length", unit: "px", value: 200 }),
            ],
            children: [
              {
                kind: "element",
                id: "fluid-image",
                tag: "img",
                props: {
                  assetSrc: { kind: "literal", value: lazyAsset },
                  alt: { kind: "literal", value: "" },
                  intrinsicWidth: { kind: "literal", value: 1 },
                  intrinsicHeight: { kind: "literal", value: 1 },
                },
                style: [
                  declaration("display", { kind: "keyword", value: "block" }),
                  declaration("width", { kind: "length", unit: "percent", value: 100 }),
                ],
                children: [],
                location,
              },
            ],
            location,
          },
        },
      ],
    };
    const fluidPage = await openModel(cdp, scratch, "fluid-image", fluidModel, {
      component: "root",
      unresolvedLabels: false,
      assetBaseUrl: pathToFileURL(`${scratch}/`).href,
    });
    await cdp.evaluate(fluidPage.page, "window.__duiRenderSettled", true);
    const fluid = (await cdp.evaluate(
      fluidPage.page,
      `(() => {
        const image = document.querySelector('[data-dui-node="fluid-image"]');
        const box = image?.getBoundingClientRect();
        return {
          tag: image?.tagName ?? 'missing',
          width: box?.width ?? 0,
          height: box?.height ?? 0,
          widthAttribute: image?.getAttribute('width') ?? null,
          heightAttribute: image?.getAttribute('height') ?? null,
        };
      })()`,
    )) as Json;
    assert.equal(fluid.tag, "IMG", JSON.stringify(fluid));
    assert.equal(fluid.width, 200, JSON.stringify(fluid));
    assert.equal(fluid.height, 200, JSON.stringify(fluid));
    assert.equal(fluid.widthAttribute, null, JSON.stringify(fluid));
    assert.equal(fluid.heightAttribute, null, JSON.stringify(fluid));
    await cdp.closePage(fluidPage.page);

    // A non-fill fit may use only the natural dimensions proven in the model. Loaded bytes
    // give Chrome the same fact, but render-web must not rely on that unrecorded knowledge.
    const fitEvidenceImage = (id: string, proven: boolean): Json => ({
      kind: "element",
      id,
      tag: "img",
      props: {
        assetSrc: { kind: "literal", value: lazyAsset },
        alt: { kind: "literal", value: "" },
        style: {
          kind: "object",
          properties: {
            objectFit: { kind: "literal", value: "cover" },
            objectPosition: { kind: "literal", value: "25% 75%" },
          },
        },
        ...(proven
          ? {
              intrinsicWidth: { kind: "literal", value: 1 },
              intrinsicHeight: { kind: "literal", value: 1 },
            }
          : {}),
      },
      style: [
        declaration("width", { kind: "length", unit: "px", value: 40 }),
        declaration("height", { kind: "length", unit: "px", value: 20 }),
        declaration("replacedContentFit", { kind: "keyword", value: "cover" }),
        declaration("replacedContentPosition", {
          kind: "position",
          x: { alignment: 0.25 },
          y: { alignment: 0.75 },
        }),
      ],
      children: [],
      location,
    });
    const fitEvidenceCanvas = (id: string, props: Json = {}): Json => ({
      kind: "element",
      id,
      tag: "canvas",
      props,
      style: [
        declaration("width", { kind: "length", unit: "px", value: 40 }),
        declaration("height", { kind: "length", unit: "px", value: 20 }),
        declaration("replacedContentFit", { kind: "keyword", value: "cover" }),
        declaration("replacedContentPosition", {
          kind: "position",
          x: { alignment: 0.25 },
          y: { alignment: 0.75 },
        }),
      ],
      children: [],
      location,
    });
    const fitEvidenceModel: Json = {
      schemaVersion: 1,
      extractor: { name: "render-web-test", version: "0" },
      files: [{ path: "src/Test.tsx", language: "typescript", sha256: "0".repeat(64) }],
      components: [
        {
          id: "root",
          name: "root",
          location,
          root: {
            kind: "element",
            id: "fit-evidence-root",
            tag: "main",
            children: [
              fitEvidenceImage("fit-evidence-known", true),
              fitEvidenceImage("fit-evidence-unknown", false),
              fitEvidenceCanvas("fit-evidence-canvas", {
                width: { kind: "literal", value: 40 },
                height: { kind: "literal", value: 20 },
              }),
              fitEvidenceCanvas("fit-evidence-default-canvas"),
              fitEvidenceCanvas("fit-evidence-invalid-canvas", {
                width: { kind: "literal", value: "invalid" },
                height: { kind: "literal", value: 20 },
              }),
              fitEvidenceCanvas("fit-evidence-decimal-zero-canvas", {
                width: { kind: "literal", value: "0.5" },
                height: { kind: "literal", value: 20 },
              }),
              fitEvidenceCanvas("fit-evidence-plus-canvas", {
                width: { kind: "literal", value: " +42" },
                height: { kind: "literal", value: 20 },
              }),
              fitEvidenceCanvas("fit-evidence-trailing-canvas", {
                width: { kind: "literal", value: "42junk" },
                height: { kind: "literal", value: 20 },
              }),
              fitEvidenceCanvas("fit-evidence-negative-canvas", {
                width: { kind: "literal", value: "-1" },
                height: { kind: "literal", value: 20 },
              }),
              fitEvidenceCanvas("fit-evidence-negative-zero-canvas", {
                width: { kind: "literal", value: "-0" },
                height: { kind: "literal", value: 20 },
              }),
              fitEvidenceCanvas("fit-evidence-max-canvas", {
                width: { kind: "literal", value: "2147483647" },
                height: { kind: "literal", value: 20 },
              }),
              fitEvidenceCanvas("fit-evidence-too-large-canvas", {
                width: { kind: "literal", value: "2147483648" },
                height: { kind: "literal", value: 20 },
              }),
              fitEvidenceCanvas("fit-evidence-negative-large-canvas", {
                width: { kind: "literal", value: "-2147483648" },
                height: { kind: "literal", value: 20 },
              }),
              fitEvidenceCanvas("fit-evidence-long-zero-canvas", {
                width: {
                  kind: "literal",
                  value: "0000000000000000000000000000000000000000000000000000000000000000",
                },
                height: { kind: "literal", value: 20 },
              }),
              fitEvidenceCanvas("fit-evidence-zero-canvas", {
                width: { kind: "literal", value: 0 },
                height: { kind: "literal", value: 20 },
              }),
              {
                kind: "element",
                id: "fit-evidence-unresolved-fit",
                tag: "img",
                props: {
                  assetSrc: { kind: "literal", value: lazyAsset },
                  alt: { kind: "literal", value: "" },
                  intrinsicWidth: { kind: "literal", value: 1 },
                  intrinsicHeight: { kind: "literal", value: 1 },
                },
                style: [
                  declaration("width", { kind: "length", unit: "px", value: 40 }),
                  declaration("height", { kind: "length", unit: "px", value: 20 }),
                  declaration("replacedContentFit", {
                    kind: "unresolved",
                    text: "var(--fit)",
                    reason: "Cannot prove the winning built CSS cascade",
                  }),
                  declaration("replacedContentPosition", {
                    kind: "position",
                    x: { alignment: 0.25 },
                    y: { alignment: 0.75 },
                  }),
                ],
                children: [],
                location,
              },
            ],
            location,
          },
        },
      ],
    };
    const fitEvidencePage = await openModel(cdp, scratch, "fit-evidence", fitEvidenceModel, {
      component: "root",
      unresolvedLabels: false,
      assetBaseUrl: pathToFileURL(`${scratch}/`).href,
    });
    await cdp.evaluate(fitEvidencePage.page, "window.__duiRenderSettled", true);
    const fitEvidence = (await cdp.evaluate(
      fitEvidencePage.page,
      `(() => {
        const read = (id) => {
          const image = document.querySelector('[data-dui-node="' + id + '"]');
          return {
            fit: image instanceof HTMLElement ? image.style.objectFit : 'missing',
            position: image instanceof HTMLElement ? image.style.objectPosition : 'missing',
            unresolved: image instanceof HTMLElement ? image.dataset.duiUnresolved ?? '' : 'missing',
          };
        };
        return {
          known: read('fit-evidence-known'),
          unknown: read('fit-evidence-unknown'),
          zeroCanvas: read('fit-evidence-zero-canvas'),
          canvas: read('fit-evidence-canvas'),
          defaultCanvas: read('fit-evidence-default-canvas'),
          invalidCanvas: read('fit-evidence-invalid-canvas'),
          decimalZeroCanvas: read('fit-evidence-decimal-zero-canvas'),
          plusCanvas: read('fit-evidence-plus-canvas'),
          trailingCanvas: read('fit-evidence-trailing-canvas'),
          negativeCanvas: read('fit-evidence-negative-canvas'),
          negativeZeroCanvas: read('fit-evidence-negative-zero-canvas'),
          maxCanvas: read('fit-evidence-max-canvas'),
          tooLargeCanvas: read('fit-evidence-too-large-canvas'),
          negativeLargeCanvas: read('fit-evidence-negative-large-canvas'),
          longZeroCanvas: read('fit-evidence-long-zero-canvas'),
          unresolvedFit: read('fit-evidence-unresolved-fit'),
        };
      })()`,
    )) as Json;
    assert.deepEqual(
      fitEvidence.known,
      { fit: "cover", position: "25% 75%", unresolved: "" },
      JSON.stringify(fitEvidence),
    );
    assert.equal(fitEvidence.unknown.fit, "", JSON.stringify(fitEvidence));
    assert.equal(fitEvidence.unknown.position, "", JSON.stringify(fitEvidence));
    assert.match(
      String(fitEvidence.unknown.unresolved),
      /replacedContentFit/,
      JSON.stringify(fitEvidence),
    );
    const appliedFit = { fit: "cover", position: "25% 75%", unresolved: "" };
    for (const provenCanvas of [
      fitEvidence.canvas,
      fitEvidence.defaultCanvas,
      fitEvidence.invalidCanvas,
      fitEvidence.plusCanvas,
      fitEvidence.trailingCanvas,
      fitEvidence.negativeCanvas,
      fitEvidence.maxCanvas,
      fitEvidence.negativeLargeCanvas,
    ]) {
      assert.deepEqual(provenCanvas, appliedFit, JSON.stringify(fitEvidence));
    }
    assert.equal(fitEvidence.tooLargeCanvas.fit, "", JSON.stringify(fitEvidence));
    assert.equal(fitEvidence.tooLargeCanvas.position, "", JSON.stringify(fitEvidence));
    assert.match(
      String(fitEvidence.tooLargeCanvas.unresolved),
      /replacedContentFit/,
      JSON.stringify(fitEvidence),
    );
    for (const zeroCanvas of [
      fitEvidence.decimalZeroCanvas,
      fitEvidence.negativeZeroCanvas,
      fitEvidence.longZeroCanvas,
      fitEvidence.zeroCanvas,
    ]) {
      assert.equal(zeroCanvas.fit, "", JSON.stringify(fitEvidence));
      assert.equal(zeroCanvas.position, "", JSON.stringify(fitEvidence));
      assert.match(
        String(zeroCanvas.unresolved),
        /replacedContentFit/,
        JSON.stringify(fitEvidence),
      );
    }
    assert.equal(fitEvidence.unresolvedFit.fit, "", JSON.stringify(fitEvidence));
    assert.equal(fitEvidence.unresolvedFit.position, "", JSON.stringify(fitEvidence));
    assert.match(
      String(fitEvidence.unresolvedFit.unresolved),
      /replacedContentFit/,
      JSON.stringify(fitEvidence),
    );
    await cdp.closePage(fitEvidencePage.page);

    // Font-face declarations are evidence, not permission to use a font. Only a face whose
    // owning sheet execution proved screen-applicable is installed; an unknown face marks text
    // that depends on it unresolved instead of letting a fallback measurement look intentional.
    const sha = "0".repeat(64);
    const fontSource = (asset: string) => ({
      kind: "asset",
      path: asset,
      asset,
      sha256: sha,
      bytes: 1,
      format: "woff2",
    });
    const fontFace = (family: string, evidence?: Json) => ({
      id: `face-${family}`,
      family,
      ...(evidence ? { screenEvidence: evidence } : {}),
      sources: [fontSource(`${family.replaceAll(" ", "-")}.woff2`)],
      origin: "syntax",
      location,
    });
    const fontEvidenceModel: Json = {
      schemaVersion: 1,
      extractor: { name: "render-web-test", version: "0" },
      files: [{ path: "src/Test.tsx", language: "typescript", sha256: sha }],
      documentStyle: {
        fontFaces: [
          fontFace("Evidence Applied", { status: "applies", media: "" }),
          fontFace("Evidence Print", {
            status: "does-not-apply",
            media: "print",
            reason: "the settled sheet does not apply to the screen medium",
          }),
          fontFace("Evidence Unknown", {
            status: "unknown",
            reason: "its sheet's settled screen applicability is unknown",
          }),
          fontFace("Evidence Absent"),
        ],
      },
      components: [
        {
          id: "root",
          name: "root",
          location,
          root: {
            kind: "element",
            id: "font-evidence-root",
            tag: "main",
            children: [
              {
                kind: "element",
                id: "font-evidence-applied",
                tag: "div",
                style: [
                  declaration("fontFamily", {
                    kind: "keyword",
                    value: '"Evidence Applied", monospace',
                  }),
                ],
                children: [text("font-evidence-applied-text", "applied")],
                location,
              },
              {
                kind: "element",
                id: "font-evidence-unknown",
                tag: "div",
                style: [
                  declaration("fontFamily", {
                    kind: "keyword",
                    value: '"Evidence Unknown", monospace',
                  }),
                ],
                children: [text("font-evidence-unknown-text", "unknown")],
                location,
              },
              {
                kind: "element",
                id: "font-evidence-absent",
                tag: "div",
                style: [
                  declaration("fontFamily", {
                    kind: "keyword",
                    value: '"Evidence Absent", monospace',
                  }),
                ],
                children: [text("font-evidence-absent-text", "absent")],
                location,
              },
            ],
            location,
          },
        },
      ],
    };
    const fontPage = await openModel(cdp, scratch, "font-evidence", fontEvidenceModel, {
      component: "root",
      unresolvedLabels: false,
      assetBaseUrl: pathToFileURL(`${scratch}/`).href,
    });
    await cdp.evaluate(fontPage.page, "window.__duiRenderSettled", true);
    const fontEvidence = (await cdp.evaluate(
      fontPage.page,
      `(() => {
        const applied = document.querySelector('[data-dui-node="font-evidence-applied"]');
        const unknown = document.querySelector('[data-dui-node="font-evidence-unknown"]');
        const absent = document.querySelector('[data-dui-node="font-evidence-absent"]');
        return {
          fonts: Array.from(document.fonts).map((face) => face.family).sort(),
          appliedData: applied instanceof HTMLElement ? applied.dataset.duiUnresolved ?? '' : 'missing',
          unknownData: unknown instanceof HTMLElement ? unknown.dataset.duiUnresolved ?? '' : 'missing',
          absentData: absent instanceof HTMLElement ? absent.dataset.duiUnresolved ?? '' : 'missing',
        };
      })()`,
    )) as Json;
    assert.deepEqual(fontEvidence.fonts, ['"Evidence Applied"'], JSON.stringify(fontEvidence));
    assert.equal(fontEvidence.appliedData, "", JSON.stringify(fontEvidence));
    assert.match(String(fontEvidence.unknownData), /fontFamily/, JSON.stringify(fontEvidence));
    assert.match(String(fontEvidence.absentData), /fontFamily/, JSON.stringify(fontEvidence));
    await cdp.closePage(fontPage.page);

    const visibilityModel: Json = {
      schemaVersion: 1,
      extractor: { name: "render-web-test", version: "0" },
      files: [{ path: "src/Test.tsx", language: "typescript", sha256: "0".repeat(64) }],
      components: [
        {
          id: "root",
          name: "root",
          location,
          root: {
            kind: "element",
            id: "vis-root",
            tag: "main",
            children: [
              {
                kind: "element",
                id: "vis-hidden",
                tag: "div",
                style: [
                  declaration("width", { kind: "length", value: 120, unit: "px" }),
                  declaration("height", { kind: "length", value: 40, unit: "px" }),
                  declaration("background", { kind: "color", value: "#ff0000" }),
                  declaration("visibility", { kind: "keyword", value: "hidden" }),
                ],
                children: [
                  {
                    kind: "element",
                    id: "vis-child-visible",
                    tag: "span",
                    style: [declaration("visibility", { kind: "keyword", value: "visible" })],
                    children: [text("vis-child-text", "visible child")],
                    location,
                  },
                ],
                location,
              },
              {
                kind: "element",
                id: "vis-unresolved",
                tag: "div",
                style: [
                  declaration("width", { kind: "length", value: 80, unit: "px" }),
                  declaration("height", { kind: "length", value: 24, unit: "px" }),
                  declaration("visibility", {
                    kind: "unresolved",
                    text: "var(--vis)",
                    reason: "Cannot prove visibility",
                  }),
                ],
                children: [text("vis-unresolved-text", "uncertain")],
                location,
              },
              {
                kind: "element",
                id: "tab-sized-code",
                tag: "pre",
                style: [declaration("tabSize", { kind: "number", value: 4 })],
                children: [text("tab-text", "\tindented")],
                location,
              },
            ],
            location,
          },
        },
      ],
    };
    const visPage = await openModel(cdp, scratch, "visibility-model", visibilityModel, {
      component: "root",
      unresolvedLabels: false,
    });
    const visCheck = (await cdp.evaluate(
      visPage.page,
      `(() => {
        const hidden = document.querySelector('[data-dui-node="vis-hidden"]');
        const child = document.querySelector('[data-dui-node="vis-child-visible"]');
        const unres = document.querySelector('[data-dui-node="vis-unresolved"]');
        const pre = document.querySelector('[data-dui-node="tab-sized-code"]');
        const hiddenRect = hidden.getBoundingClientRect();
        return {
          hiddenWidth: hiddenRect.width,
          hiddenHeight: hiddenRect.height,
          hiddenVisibility: getComputedStyle(hidden).visibility,
          childVisibility: getComputedStyle(child).visibility,
          unresClass: unres.className,
          unresDataset: unres.dataset.duiUnresolved ?? '',
          tabSize: getComputedStyle(pre).tabSize,
        };
      })()`,
    )) as Json;
    assert.equal(visCheck.hiddenWidth, 120);
    assert.equal(visCheck.hiddenHeight, 40);
    assert.equal(visCheck.hiddenVisibility, "hidden");
    assert.equal(visCheck.childVisibility, "visible");
    assert.match(String(visCheck.unresClass), /dui-unresolved/);
    assert.match(String(visCheck.unresDataset), /visibility/);
    assert.equal(visCheck.tabSize, "4");
    await cdp.closePage(visPage.page);

    const listMarkerFont = {
      kind: "resolved",
      family: { kind: "keyword", value: "serif" },
      size: { kind: "length", value: 16, unit: "px" },
      weight: { kind: "keyword", value: "normal" },
      style: { kind: "keyword", value: "normal" },
      letterSpacing: { kind: "keyword", value: "normal" },
      lineHeight: { kind: "keyword", value: "normal" },
      whiteSpace: { kind: "keyword", value: "pre" },
      textTransform: { kind: "keyword", value: "none" },
      variantNumeric: { kind: "keyword", value: "tabular-nums" },
    };
    const listMarker = (content: Json) => ({
      position: { kind: "outside" },
      content,
      font: listMarkerFont,
      location,
    });
    const squareMarker = listMarker({ kind: "text", text: "\u25aa ", counterStyle: "square" });
    const listStyleModel: Json = {
      schemaVersion: 1,
      extractor: { name: "render-web-test", version: "0" },
      files: [{ path: "src/Test.tsx", language: "typescript", sha256: "0".repeat(64) }],
      components: [
        {
          id: "root",
          name: "root",
          location,
          root: {
            kind: "element",
            id: "list-root",
            tag: "ul",
            style: [declaration("listStyleType", { kind: "keyword", value: "square" })],
            children: [
              {
                kind: "element",
                id: "list-inherited",
                tag: "li",
                marker: squareMarker,
                children: [text("list-inherited-text", "inherited")],
                location,
              },
              {
                kind: "element",
                id: "list-none",
                tag: "li",
                marker: listMarker({ kind: "none" }),
                style: [declaration("listStyleType", { kind: "keyword", value: "none" })],
                children: [text("list-none-text", "none")],
                location,
              },
              {
                kind: "element",
                id: "list-explicit-inherit",
                tag: "li",
                marker: squareMarker,
                style: [declaration("listStyleType", { kind: "keyword", value: "inherit" })],
                children: [text("list-explicit-inherit-text", "explicit")],
                location,
              },
              {
                kind: "element",
                id: "list-unresolved",
                tag: "li",
                marker: listMarker({
                  kind: "unresolved",
                  reason: "Cannot prove list-style-type",
                }),
                style: [
                  declaration("listStyleType", {
                    kind: "unresolved",
                    text: "var(--marker)",
                    reason: "Cannot prove list-style-type",
                  }),
                ],
                children: [text("list-unresolved-text", "uncertain")],
                location,
              },
            ],
            location,
          },
        },
      ],
    };
    const listPage = await openModel(cdp, scratch, "list-style-model", listStyleModel, {
      component: "root",
    });
    const listCheck = (await cdp.evaluate(
      listPage.page,
      `(() => {
        const inherited = document.querySelector('[data-dui-node="list-inherited"]');
        const none = document.querySelector('[data-dui-node="list-none"]');
        const explicit = document.querySelector('[data-dui-node="list-explicit-inherit"]');
        const unres = document.querySelector('[data-dui-node="list-unresolved"]');
        return {
          inherited: getComputedStyle(inherited).listStyleType,
          none: getComputedStyle(none).listStyleType,
          explicit: getComputedStyle(explicit).listStyleType,
          unresClass: unres.className,
          unresDataset: unres.dataset.duiUnresolved ?? '',
          unresContent: unres.getAttribute('data-dui-marker-content'),
        };
      })()`,
    )) as Json;
    assert.equal(listCheck.inherited, "square");
    assert.equal(listCheck.none, "none");
    assert.equal(listCheck.explicit, "square");
    assert.match(String(listCheck.unresClass), /dui-unresolved/);
    assert.match(String(listCheck.unresDataset), /listMarker/);
    assert.doesNotMatch(String(listCheck.unresDataset), /listStyleType/);
    assert.equal(listCheck.unresContent, null);
    await cdp.closePage(listPage.page);

    const relativeFontModel: Json = {
      schemaVersion: 1,
      extractor: { name: "render-web-test", version: "0" },
      files: [{ path: "src/Test.tsx", language: "typescript", sha256: "0".repeat(64) }],
      documentStyle: {
        rootFontSize: { value: 16, unit: "px" },
      },
      components: [
        {
          id: "root",
          name: "root",
          location,
          root: {
            kind: "element",
            id: "font-root",
            tag: "main",
            children: [
              {
                kind: "element",
                id: "em-parent",
                tag: "div",
                style: [declaration("fontSize", { kind: "length", value: 2, unit: "em" })],
                children: [
                  {
                    kind: "element",
                    id: "em-child",
                    tag: "span",
                    style: [
                      declaration("display", { kind: "keyword", value: "inline-block" }),
                      declaration("marginTop", { kind: "length", value: -0.25, unit: "em" }),
                    ],
                    children: [text("em-child-text", "child")],
                    location,
                  },
                  {
                    kind: "element",
                    id: "em-inherit-child",
                    tag: "span",
                    style: [declaration("fontSize", { kind: "keyword", value: "inherit" })],
                    children: [text("em-inherit-text", "inherit")],
                    location,
                  },
                ],
                location,
              },
              {
                kind: "element",
                id: "lh-parent",
                tag: "div",
                style: [
                  declaration("fontSize", { kind: "length", value: 20, unit: "px" }),
                  declaration("lineHeight", { kind: "length", value: 1.5, unit: "em" }),
                ],
                children: [
                  {
                    kind: "element",
                    id: "lh-child",
                    tag: "span",
                    style: [declaration("fontSize", { kind: "length", value: 10, unit: "px" })],
                    children: [text("lh-child-text", "line")],
                    location,
                  },
                ],
                location,
              },
            ],
            location,
          },
        },
      ],
    };
    const relativeFontPage = await openModel(cdp, scratch, "relative-font", relativeFontModel, {
      component: "root",
      unresolvedLabels: false,
    });
    const relativeFontMetrics = (await cdp.evaluate(
      relativeFontPage.page,
      `(() => {
        const read = (id) => {
          const el = document.querySelector('[data-dui-node="' + id + '"]');
          const cs = el ? getComputedStyle(el) : null;
          return {
            fontSize: cs?.fontSize ?? '',
            marginTop: cs?.marginTop ?? '',
            lineHeight: cs?.lineHeight ?? '',
            inlineFontSize: el instanceof HTMLElement ? el.style.fontSize : '',
          };
        };
        return {
          parent: read('em-parent'),
          child: read('em-child'),
          inheritChild: read('em-inherit-child'),
          lhChild: read('lh-child'),
        };
      })()`,
    )) as Json;
    assert.equal(relativeFontMetrics.parent.fontSize, "32px");
    assert.equal(relativeFontMetrics.child.fontSize, "32px");
    assert.equal(relativeFontMetrics.child.marginTop, "-8px");
    assert.equal(relativeFontMetrics.child.inlineFontSize, "");
    assert.equal(relativeFontMetrics.inheritChild.fontSize, "32px");
    assert.equal(relativeFontMetrics.lhChild.fontSize, "10px");
    assert.equal(relativeFontMetrics.lhChild.lineHeight, "30px");
    await cdp.closePage(relativeFontPage.page);

    // An executed model keeps the document's own root-relative hrefs, as Chrome does. The
    // renderer serves the recorded document origin from the recorded build output, so the
    // link and the root-relative URLs inside its CSS resolve as they did during execution.
    // A missing file, an unparseable href, an unserved origin or a malformed record stays
    // visibly unresolved.
    const served = join(scratch, "served");
    mkdirSync(join(served, "assets"), { recursive: true });
    writeFileSync(
      join(served, "assets/app.css"),
      '@import "/assets/size.css";\n.executed-target{display:block;background-color:rgb(1, 2, 3)}\n.executed-multicol{column-count:3;column-gap:10px}\n.executed-card{break-inside:avoid}\n.executed-scaled{scale:1.25}\n.executed-rotated{rotate:45deg}\n.executed-composed{translate:-50% -50%;scale:100%;rotate:0deg}',
    );
    writeFileSync(join(served, "assets/size.css"), ".executed-target{width:123px;height:45px}");
    writeFileSync(
      join(served, "assets/app.js"),
      "document.documentElement.dataset.appCodeRan = 'yes'; document.body.textContent = '';",
    );
    const multicolImageAsset = `asset-${"0".repeat(63)}4.png`;
    writeFileSync(
      join(scratch, multicolImageAsset),
      Buffer.from(
        "89504e470d0a1a0a0000000d49484452000000010000000c0806000000a38bd757" +
          "0000001049444154789c63f8cfc0f09f813c0200cd8a17e9d6c617e10000000049454e44ae426082",
        "hex",
      ),
    );
    const link = (id: string, href: string) => ({
      kind: "element",
      id,
      tag: "link",
      props: {
        rel: { kind: "literal", value: "stylesheet" },
        href: { kind: "literal", value: href },
      },
      children: [],
      location,
    });
    const executedMulticolCard = (id: string): Json => ({
      kind: "element",
      id,
      tag: "div",
      props: { class: { kind: "literal", value: "executed-card" } },
      style: [
        declaration("fontSize", { kind: "length", value: 16, unit: "px" }),
        declaration("lineHeight", { kind: "number", value: 1.25 }),
        declaration("breakInside", { kind: "keyword", value: "avoid" }),
      ],
      children: [
        {
          kind: "element",
          id: `${id}-image`,
          tag: "img",
          props: {
            assetSrc: { kind: "literal", value: multicolImageAsset },
            alt: { kind: "literal", value: "" },
          },
          style: [declaration("display", { kind: "keyword", value: "block" })],
          children: [],
          location,
        },
        text(`${id}-text`, "x"),
      ],
      location,
    });
    const executedModel = (executedDocument: Json): Json => ({
      schemaVersion: 1,
      extractor: { name: "render-web-test", version: "0" },
      files: [{ path: "src/Test.tsx", language: "typescript", sha256: "0".repeat(64) }],
      components: [
        {
          id: "root",
          name: "root",
          location,
          root: {
            kind: "element",
            id: "executed-root",
            tag: "main",
            children: [
              link("link-served", "/assets/app.css"),
              link("link-missing", "/assets/missing.css"),
              link("link-invalid", "http://[invalid"),
              link("link-remote", "https://styles.example.test/remote.css#frag"),
              link("link-remote-absent", "https://styles.example.test/absent.css"),
              {
                kind: "element",
                id: "executed-script",
                tag: "script",
                props: {
                  type: { kind: "literal", value: "module" },
                  src: { kind: "literal", value: "/assets/app.js" },
                },
                children: [],
                location,
              },
              {
                kind: "element",
                id: "executed-target",
                tag: "div",
                props: { class: { kind: "literal", value: "executed-target" } },
                children: [],
                location,
              },
              {
                kind: "element",
                id: "executed-multicol",
                tag: "div",
                props: { class: { kind: "literal", value: "executed-multicol" } },
                style: [
                  declaration("width", { kind: "length", value: 290, unit: "px" }),
                  declaration("columnCount", { kind: "number", value: 3 }),
                  declaration("columnGap", { kind: "length", value: 10, unit: "px" }),
                ],
                children: [1, 2, 3, 4, 5, 6].map((index) =>
                  executedMulticolCard(`executed-card-${index}`),
                ),
                location,
              },
              {
                kind: "element",
                id: "executed-scaled",
                tag: "div",
                props: { class: { kind: "literal", value: "executed-scaled" } },
                style: [
                  declaration("width", { kind: "length", value: 28, unit: "px" }),
                  declaration("height", { kind: "length", value: 28, unit: "px" }),
                  declaration("transform", {
                    kind: "transforms",
                    operations: [{ scale: { x: 1.25, y: 1.25 } }],
                  }),
                ],
                children: [],
                location,
              },
              {
                kind: "element",
                id: "executed-rotated",
                tag: "div",
                props: { class: { kind: "literal", value: "executed-rotated" } },
                style: [
                  declaration("width", { kind: "length", value: 20, unit: "px" }),
                  declaration("height", { kind: "length", value: 20, unit: "px" }),
                  declaration("transform", {
                    kind: "transforms",
                    operations: [{ rotate: { degrees: 45 } }],
                  }),
                ],
                children: [],
                location,
              },
              {
                kind: "element",
                id: "executed-composed-parent",
                tag: "div",
                style: [
                  declaration("position", { kind: "keyword", value: "relative" }),
                  declaration("width", { kind: "length", value: 32, unit: "px" }),
                  declaration("height", { kind: "length", value: 32, unit: "px" }),
                ],
                children: [
                  {
                    kind: "element",
                    id: "executed-composed",
                    tag: "div",
                    props: { class: { kind: "literal", value: "executed-composed" } },
                    style: [
                      declaration("position", { kind: "keyword", value: "absolute" }),
                      declaration("top", { kind: "length", value: 50, unit: "percent" }),
                      declaration("left", { kind: "length", value: 50, unit: "percent" }),
                      declaration("width", { kind: "length", value: 24, unit: "px" }),
                      declaration("height", { kind: "length", value: 24, unit: "px" }),
                      declaration("transform", {
                        kind: "transforms",
                        operations: [
                          { scale: { x: 1, y: 1 } },
                          { rotate: { degrees: 0 } },
                          {
                            translate: {
                              x: { value: -50, unit: "percent" },
                              y: { value: -50, unit: "percent" },
                            },
                          },
                        ],
                      }),
                    ],
                    children: [],
                    location,
                  },
                ],
                location,
              },
            ],
            location,
          },
        },
      ],
      executedDocument,
    });
    const readExecuted = async (name: string, model: Json, serve: boolean): Promise<Json> => {
      let page: ChromePage;
      if (serve) {
        const origin = executedOrigin(model);
        assert.ok(origin && !("problem" in origin), JSON.stringify(origin));
        const browserJs = readFileSync(resolve(adapterRoot, "dist/browser.js"), "utf8");
        const input = {
          component: "root",
          unresolvedLabels: true,
          assetBaseUrl: `${MODEL_ASSET_ORIGIN}/`,
        };
        const html = pageHtml(model, input, browserJs, false);
        page = await cdp.page(390, 844, resolvedRenderColorScheme(model, input));
        await navigateExecuted(cdp, page, origin, html, scratch);
      } else {
        page = (
          await openModel(cdp, scratch, name, model, { component: "root", unresolvedLabels: true })
        ).page;
      }
      await cdp.evaluate(page, "window.__duiRenderSettled", true);
      const result = (await cdp.evaluate(
        page,
        `(() => {
          const target = document.querySelector('[data-dui-node="executed-target"]');
          const box = target.getBoundingClientRect();
          const link = (id) => {
            const element = document.querySelector('[data-dui-node="' + id + '"]');
            return {
              href: element.getAttribute('href'),
              executedHref: element.dataset.duiExecutedHref ?? null,
              resource: element.dataset.duiResource ?? null,
              reason: element.dataset.duiResourceReason ?? null,
            };
          };
          const round = (value) => Math.round(value * 1000) / 1000;
          const multicolBox = () => {
            const container = document.querySelector('[data-dui-node="executed-multicol"]');
            const containerRect = container.getBoundingClientRect();
            return {
              height: round(containerRect.height),
              cards: [1, 2, 3, 4, 5, 6].map((index) => {
                const rect = document
                  .querySelector('[data-dui-node="executed-card-' + index + '"]')
                  .getBoundingClientRect();
                return [
                  round(rect.x - containerRect.x),
                  round(rect.y - containerRect.y),
                  round(rect.width),
                ];
              }),
            };
          };
          const multicolBeforeReapply = multicolBox();
          window.__duiRenderWeb.reapply();
          const multicolAfterReapply = multicolBox();
          window.__duiRenderWeb.reapply();
          const multicolAfterSecondReapply = multicolBox();
          const scaledRect = document
            .querySelector('[data-dui-node="executed-scaled"]')
            .getBoundingClientRect();
          const rotatedRect = document
            .querySelector('[data-dui-node="executed-rotated"]')
            .getBoundingClientRect();
          const composedParentRect = document
            .querySelector('[data-dui-node="executed-composed-parent"]')
            .getBoundingClientRect();
          const composedRect = document
            .querySelector('[data-dui-node="executed-composed"]')
            .getBoundingClientRect();
          return {
            location: location.href,
            width: box.width,
            height: box.height,
            background: getComputedStyle(target).backgroundColor,
            served: link('link-served'),
            missing: link('link-missing'),
            remote: link('link-remote'),
            remoteAbsent: link('link-remote-absent'),
            textIndent: getComputedStyle(target).textIndent,
            invalid: link('link-invalid'),
            documentUnresolved: document.documentElement.dataset.duiUnresolved ?? '',
            documentMarked: document.documentElement.classList.contains('dui-unresolved'),
            appCodeRan: document.documentElement.dataset.appCodeRan ?? 'no',
            multicolBeforeReapply,
            multicolAfterReapply,
            multicolAfterSecondReapply,
            scaled: { width: round(scaledRect.width), height: round(scaledRect.height) },
            rotated: { width: round(rotatedRect.width), height: round(rotatedRect.height) },
            composed: {
              x: round(composedRect.x - composedParentRect.x),
              y: round(composedRect.y - composedParentRect.y),
              width: round(composedRect.width),
              height: round(composedRect.height),
            },
          };
        })()`,
      )) as Json;
      await cdp.closePage(page);
      return result;
    };
    // A remote stylesheet loads only from the copy dui recorded for its URL (#935); one
    // without a copy is refused and marked, never fetched from the network.
    const remoteCss = ".executed-target{text-indent:7px}";
    const remoteSha = createHash("sha256").update(remoteCss).digest("hex");
    writeFileSync(join(scratch, `remote-${remoteSha}`), remoteCss);
    const record = {
      url: "https://dui.local/nested/route",
      servedRoot: pathToFileURL(`${served}/`).href,
      remoteResources: [
        {
          url: "https://styles.example.test/remote.css",
          finalUrl: "https://styles.example.test/remote.css",
          kind: "stylesheet",
          contentType: "text/css; charset=utf-8",
          sha256: remoteSha,
          bytes: remoteCss.length,
          fetchedAt: "2026-12-08T00:00:00Z",
          asset: `remote-${remoteSha}`,
        },
      ],
    };
    const executed = await readExecuted("executed-resources", executedModel(record), true);
    assert.equal(executed.location, record.url, JSON.stringify(executed));
    assert.equal(executed.width, 123, JSON.stringify(executed));
    assert.equal(executed.height, 45, JSON.stringify(executed));
    assert.equal(executed.background, "rgb(1, 2, 3)", JSON.stringify(executed));
    const expectedExecutedMulticol = {
      height: 64,
      cards: [
        [0, 0, 90],
        [0, 32, 90],
        [100, 0, 90],
        [100, 32, 90],
        [200, 0, 90],
        [200, 32, 90],
      ],
    };
    assert.deepEqual(
      executed.multicolBeforeReapply,
      expectedExecutedMulticol,
      JSON.stringify(executed),
    );
    assert.deepEqual(
      executed.multicolAfterReapply,
      executed.multicolBeforeReapply,
      JSON.stringify(executed),
    );
    assert.deepEqual(
      executed.multicolAfterSecondReapply,
      executed.multicolBeforeReapply,
      JSON.stringify(executed),
    );
    assert.deepEqual(executed.scaled, { width: 35, height: 35 }, JSON.stringify(executed));
    assert.ok(
      Math.abs(Number(executed.rotated.width) - 20 * Math.SQRT2) < 0.1,
      JSON.stringify(executed),
    );
    assert.deepEqual(
      executed.composed,
      { x: 4, y: 4, width: 24, height: 24 },
      JSON.stringify(executed),
    );
    assert.equal(executed.served.href, "/assets/app.css", "the document's href stays as written");
    assert.equal(executed.served.resource, null);
    assert.equal(executed.missing.resource, "unresolved", JSON.stringify(executed));
    assert.match(String(executed.missing.reason), /^\/assets\/missing\.css: the served file/);
    assert.equal(executed.invalid.resource, "unresolved", JSON.stringify(executed));
    assert.equal(executed.invalid.href, null, "an unparseable href is not loaded");
    assert.equal(executed.invalid.executedHref, "http://[invalid");
    assert.match(String(executed.documentUnresolved), /resource \/assets\/missing\.css: /);
    assert.match(String(executed.documentUnresolved), /resource http:\/\/\[invalid: /);
    assert.equal(executed.remote.resource, null, JSON.stringify(executed));
    assert.equal(executed.textIndent, "7px", "the recorded remote copy is applied");
    assert.equal(executed.remoteAbsent.resource, "unresolved", JSON.stringify(executed));
    assert.match(
      String(executed.remoteAbsent.reason),
      /no recorded copy of this remote stylesheet/,
    );
    assert.equal(executed.documentMarked, true);
    assert.equal(executed.appCodeRan, "no", "the renderer never runs the document's own scripts");

    const unserved = await readExecuted(
      "executed-resources-unserved",
      executedModel(record),
      false,
    );
    assert.equal(unserved.served.resource, "unresolved", JSON.stringify(unserved));
    assert.equal(unserved.served.href, null);
    assert.match(String(unserved.served.reason), /origin is not served to this renderer/);
    assert.notEqual(unserved.width, 123, "an unserved sheet is not applied from a guessed path");
    assert.equal(unserved.remote.resource, "unresolved", JSON.stringify(unserved));
    assert.match(String(unserved.remote.reason), /only from recorded copies/);
    assert.notEqual(unserved.textIndent, "7px", "an unserved remote sheet is not fetched");

    const malformed = await readExecuted(
      "executed-resources-malformed",
      executedModel({ url: "not a url", servedRoot: record.servedRoot }),
      false,
    );
    assert.equal(malformed.served.resource, "unresolved", JSON.stringify(malformed));
    assert.match(String(malformed.served.reason), /executed document URL is not a valid URL/);
    assert.deepEqual(executedOrigin(executedModel({ url: record.url, servedRoot: record.url })), {
      problem: "executed served root is not a file directory URL",
    });
  } finally {
    await cdp.close();
    rmSync(scratch, { recursive: true, force: true });
  }
  styleAnimationSettleTest();
  console.log(JSON.stringify({ ok: true, test: "unresolved placeholders and canvas background" }));
}

await main();
