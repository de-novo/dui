import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { adapterRoot, type Json } from "../cells.js";
import { ChromeCdp } from "../chrome.js";
import {
  baseModel,
  decl,
  keyword,
  length,
  sceneHtml,
  type SceneDecl,
  type SceneNode,
} from "../fixturelib.js";
import { openModel } from "./kit.js";

export async function overflowWrapTest(cdp: ChromeCdp, scratch: string): Promise<void> {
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
export async function computedStyles(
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
export async function rootStyleTest(cdp: ChromeCdp, scratch: string): Promise<void> {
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
export async function simpleStyleTest(cdp: ChromeCdp, scratch: string): Promise<void> {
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
export async function layeredStyleTest(cdp: ChromeCdp, scratch: string): Promise<void> {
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
export async function lineSpacingTest(cdp: ChromeCdp, scratch: string): Promise<void> {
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
export async function nativeColumnsTest(cdp: ChromeCdp, scratch: string): Promise<void> {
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
export function heldMotionTest(scratch: string): void {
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
export function browserStyleTest(scratch: string): void {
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
