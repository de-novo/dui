import assert from "node:assert/strict";
import { readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { adapterRoot, type Json } from "../cells.js";
import { ChromeCdp, type ChromePage } from "../chrome.js";
import { pageHtml, resolvedRenderColorScheme } from "../render-page.js";

export const location = { file: "src/Test.tsx", line: 1, column: 1, start: 0, end: 1 };
export const declaration = (property: string, value: Json, when?: Json) => ({
  property,
  value,
  ...(when ? { when } : {}),
  from: { syntax: "inline", text: `${property}: fixture`, location },
});
export const text = (id: string, value: string) => ({
  kind: "text",
  id,
  parts: [{ kind: "literal", value }],
  location,
});

export function fixtureModel(rootBackground: Json[]): Json {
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

export const resolvedBackground = [
  declaration("background", {
    kind: "unresolved",
    text: "var(--background)",
    reason: "Cannot determine style value from built CSS",
  }),
  declaration("background", { kind: "color", value: "#171717" }, { colorScheme: "dark" }),
];
export const unresolvedBackground = [
  declaration("background", {
    kind: "unresolved",
    text: "var(--background)",
    reason: "Cannot determine style value from built CSS",
    refinement: { kind: "color", value: "#171717" },
  }),
];

export function percentHeightChainModel(): Json {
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

export function documentShellHeightModel(): Json {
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

export function observedControlStateModel(): Json {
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

export function unresolvedTextModel(): Json {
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

export function geometryScript(): string {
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

export async function openModel(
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
