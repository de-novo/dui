#!/usr/bin/env node
// Measure the generated synthetic list-marker fixture in the reference browser and
// write the committed oracle JSON. This is a development tool only; product code never
// launches or depends on the browser.
import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
import { findChrome, withChromiumPage } from "./chromium-page.mts";

type Json = Record<string, any>;

const root = process.cwd();
const fixtureDir = resolve(root, "crates/dui-layout/tests/fixtures/list-markers");
const casesFile = JSON.parse(readFileSync(resolve(fixtureDir, "cases.json"), "utf8")) as Json;
const html = readFileSync(resolve(fixtureDir, "list-markers.html"), "utf8");
const cases = casesFile.cases as Json[];
const ids = cases.map((test) => String(test.id));
const sizes = [...new Set(cases.flatMap((test) => [test.itemFontSize, test.markerFontSize]))]
  .map(Number)
  .sort((a, b) => a - b);
const texts = [
  ...new Set(cases.flatMap((test) => [test.itemText, test.counterText]).filter(Boolean)),
] as string[];
const round = (value: number): number => Math.round(value * 1_000_000) / 1_000_000;
const rect = (value: number[]): Json => ({
  x: round(value[0]),
  y: round(value[1]),
  width: round(value[2]),
  height: round(value[3]),
});

const measured = await withChromiumPage(async ({ call }) => {
  await call("Emulation.setDeviceMetricsOverride", {
    width: casesFile.viewport.width,
    height: casesFile.viewport.height,
    deviceScaleFactor: 1,
    mobile: false,
  });
  const tree = (await call("Page.getFrameTree")) as Json;
  await call("Page.setDocumentContent", {
    frameId: tree.frameTree.frame.id,
    html,
  });
  await call("Runtime.evaluate", {
    expression: "document.fonts.ready.then(() => undefined)",
    awaitPromise: true,
  });
  const dom = (await call("Runtime.evaluate", {
    expression: `(() => {
      const ids = ${JSON.stringify(ids)};
      const sizes = ${JSON.stringify(sizes)};
      const texts = ${JSON.stringify(texts)};
      const family = ${JSON.stringify(casesFile.fontFamily)};
      const round = (value) => Math.round(value * 1000000) / 1000000;
      const fontMetrics = [];
      const textWidths = [];
      const canvas = document.createElement('canvas').getContext('2d');
      for (const size of sizes) {
        canvas.font = size + 'px ' + family;
        const metrics = canvas.measureText('alpha');
        const line = document.createElement('div');
        line.style.cssText = 'position:absolute;visibility:hidden;margin:0;padding:0;border:0;font-family:' + family + ';font-size:' + size + 'px;line-height:normal';
        line.textContent = 'alpha';
        document.body.appendChild(line);
        const normalLineHeight = line.getBoundingClientRect().height;
        line.remove();
        fontMetrics.push({
          size,
          ascent: round(metrics.fontBoundingBoxAscent),
          descent: round(metrics.fontBoundingBoxDescent),
          normalLineHeight: round(normalLineHeight),
        });
        for (const text of texts) {
          textWidths.push({ text, size, width: round(canvas.measureText(text).width) });
        }
      }
      const cases = {};
      for (const id of ids) {
        const item = document.getElementById(id);
        const itemRect = item.getBoundingClientRect();
        const probe = item.querySelector('.probe').getBoundingClientRect();
        const textNode = [...item.childNodes].find(
          (node) => node.nodeType === Node.TEXT_NODE && node.textContent.trim(),
        );
        const range = document.createRange();
        range.selectNodeContents(textNode);
        const contentRect = range.getBoundingClientRect();
        range.detach();
        cases[id] = {
          item: {
            x: round(itemRect.x),
            y: round(itemRect.y),
            width: round(itemRect.width),
            height: round(itemRect.height),
          },
          content: {
            x: round(contentRect.x - itemRect.x),
            y: round(contentRect.y - itemRect.y),
            width: round(contentRect.width),
            height: round(contentRect.height),
          },
          firstLineBaseline: round(probe.bottom - itemRect.y),
        };
      }
      return { cases, fontMetrics, textWidths };
    })()`,
    returnByValue: true,
  })) as Json;
  const snapshot = (await call("DOMSnapshot.captureSnapshot", {
    computedStyles: ["font-size"],
    includeDOMRects: true,
  })) as Json;
  return { dom: dom.result.value, snapshot };
});

const strings = measured.snapshot.strings as string[];
const documentNode = measured.snapshot.documents[0] as Json;
const nodes = documentNode.nodes as Json;
const layout = documentNode.layout as Json;
const markerRows = new Map<string, { bounds: number[]; text?: string }>();
for (let index = 0; index < layout.nodeIndex.length; index += 1) {
  const nodeIndex = layout.nodeIndex[index];
  if (strings[nodes.nodeName[nodeIndex]] !== "::marker") continue;
  const parent = nodes.parentIndex[nodeIndex];
  const attributes = nodes.attributes[parent] ?? [];
  let id = "";
  for (let attribute = 0; attribute < attributes.length; attribute += 2) {
    if (strings[attributes[attribute]] === "id") id = strings[attributes[attribute + 1]];
  }
  if (!id) continue;
  const textIndex = layout.text[index];
  const text = textIndex >= 0 ? strings[textIndex] : undefined;
  const existing = markerRows.get(id);
  if (!existing) {
    markerRows.set(id, { bounds: layout.bounds[index], text });
  } else if (!existing.text && text) {
    existing.text = text;
  }
}

const referenceCases: Json[] = [];
for (const test of cases) {
  const domCase = measured.dom.cases[test.id] as Json;
  const row = markerRows.get(String(test.id));
  const marker = row
    ? (() => {
        const bounds = rect(row.bounds);
        return {
          x: round(bounds.x - domCase.item.x),
          y: round(bounds.y - domCase.item.y),
          width: bounds.width,
          height: bounds.height,
          ...(row.text ? { text: row.text } : {}),
        };
      })()
    : null;
  referenceCases.push({
    id: test.id,
    item: domCase.item,
    content: domCase.content,
    firstLineBaseline: domCase.firstLineBaseline,
    marker,
  });
}

const executable = findChrome();
const reference = {
  schemaVersion: 1,
  generatedBy: "scripts/probe-list-marker-chrome.mts",
  browser: {
    executableVersion: execFileSync(executable, ["--version"], { encoding: "utf8" }).trim(),
    platform: `${process.platform} ${process.arch}`,
    deviceScaleFactor: 1,
  },
  viewport: casesFile.viewport,
  fontFamily: casesFile.fontFamily,
  fontMetrics: measured.dom.fontMetrics,
  textWidths: measured.dom.textWidths,
  cases: referenceCases,
};
writeFileSync(
  resolve(fixtureDir, "chrome-reference.json"),
  `${JSON.stringify(reference, null, 2)}\n`,
);
console.log(
  JSON.stringify({
    reference: resolve(fixtureDir, "chrome-reference.json"),
    cases: referenceCases.length,
    browser: reference.browser.executableVersion,
  }),
);
