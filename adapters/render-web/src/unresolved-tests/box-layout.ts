import assert from "node:assert/strict";
import { type Json } from "../cells.js";
import { ChromeCdp } from "../chrome.js";
import { location, declaration, text, openModel } from "./kit.js";

export async function backgroundClipTests(cdp: ChromeCdp, scratch: string) {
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
}

export async function multicolTests(cdp: ChromeCdp, scratch: string) {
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
}
