import assert from "node:assert/strict";
import { type Json } from "../cells.js";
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

export async function implicitGridTest(cdp: ChromeCdp, scratch: string): Promise<void> {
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
export async function laneGridTest(cdp: ChromeCdp, scratch: string): Promise<void> {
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
export async function tableGrowTest(cdp: ChromeCdp, scratch: string): Promise<void> {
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
