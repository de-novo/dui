#!/usr/bin/env node
// Generate the synthetic list-marker layout fixture inputs. The probe script measures
// the HTML in the reference browser separately; nothing here launches a browser.
import { createHash } from "node:crypto";
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, resolve } from "node:path";

type Json = Record<string, any>;

type FixtureCase = {
  id: string;
  listTag: "ul" | "ol";
  position: "inside" | "outside";
  listStyleType: "decimal" | "disc" | "square" | "lower-alpha" | "none";
  markerFontSize: number;
  itemFontSize: number;
  itemText: string;
  counterText?: string;
  counterStyle?: string;
};

const root = process.cwd();
const outDir = resolve(root, "crates/dui-layout/tests/fixtures/list-markers");
const viewport = { width: 320, height: 500 };
const itemFontSize = 16;
const itemText = "alpha";
const cases: FixtureCase[] = [
  ["ul-outside-disc", "ul", "outside", "disc", "• "],
  ["ul-inside-disc", "ul", "inside", "disc", "• "],
  ["ul-outside-square", "ul", "outside", "square", "▪ "],
  ["ul-inside-square", "ul", "inside", "square", "▪ "],
  ["ol-outside-decimal", "ol", "outside", "decimal", "1. "],
  ["ol-inside-decimal", "ol", "inside", "decimal", "1. "],
  ["ol-outside-lower-alpha", "ol", "outside", "lower-alpha", "a. "],
  ["ol-inside-lower-alpha", "ol", "inside", "lower-alpha", "a. "],
].map(([id, listTag, position, listStyleType, counterText]) => ({
  id: String(id),
  listTag: listTag as "ul" | "ol",
  position: position as "inside" | "outside",
  listStyleType: listStyleType as FixtureCase["listStyleType"],
  markerFontSize: itemFontSize,
  itemFontSize,
  itemText,
  counterText: String(counterText),
  counterStyle: String(listStyleType),
}));
cases.push(
  {
    id: "large-marker",
    listTag: "ol",
    position: "outside",
    listStyleType: "decimal",
    markerFontSize: 32,
    itemFontSize,
    itemText,
    counterText: "1. ",
    counterStyle: "decimal",
  },
  {
    id: "none",
    listTag: "ul",
    position: "outside",
    listStyleType: "none",
    markerFontSize: itemFontSize,
    itemFontSize,
    itemText,
  },
);

const location = {
  file: "crates/dui-layout/tests/fixtures/list-markers/list-markers.html",
  line: 1,
  column: 1,
  start: 0,
  end: 1,
};
const keyword = (value: string): Json => ({ kind: "keyword", value });
const number = (value: number): Json => ({ kind: "number", value });
const px = (value: number): Json => ({ kind: "length", value, unit: "px" });
const declaration = (property: string, value: Json): Json => ({
  property,
  value,
  from: {
    syntax: "inline",
    text: `${property}: fixture`,
    location,
  },
});
const textNode = (id: string, value: string): Json => ({
  kind: "text",
  id,
  parts: [{ kind: "literal", value }],
  location,
});
const element = (
  id: string,
  tag: string,
  children: Json[],
  style: Json[] = [],
  extra: Json = {},
): Json => ({
  kind: "element",
  id,
  tag,
  location,
  ...(style.length ? { style } : {}),
  ...extra,
  ...(children.length ? { children } : {}),
});

function markerFor(test: FixtureCase): Json {
  return {
    position: { kind: test.position },
    content: test.counterText
      ? { kind: "text", text: test.counterText, counterStyle: test.counterStyle }
      : { kind: "none" },
    font: {
      kind: "resolved",
      family: keyword("Arial"),
      size: px(test.markerFontSize),
      weight: number(400),
      style: keyword("normal"),
      letterSpacing: keyword("normal"),
      lineHeight: keyword("normal"),
      whiteSpace: keyword("pre"),
      textTransform: keyword("none"),
      variantNumeric: keyword("tabular-nums"),
    },
    location,
  };
}

function modelCase(test: FixtureCase): Json {
  const item = element(
    test.id,
    "li",
    [textNode(`${test.id}/text`, test.itemText)],
    [
      declaration("display", keyword("list-item")),
      declaration("fontFamily", keyword("Arial")),
      declaration("fontSize", px(test.itemFontSize)),
      declaration("listStyleType", keyword(test.listStyleType)),
      declaration("listStylePosition", keyword(test.position)),
    ],
    { marker: markerFor(test) },
  );
  const list = element(
    `${test.id}-list`,
    test.listTag,
    [item],
    [
      declaration("marginTop", px(0)),
      declaration("marginBottom", px(0)),
      declaration("paddingStart", px(48)),
    ],
  );
  return element(`${test.id}-case`, "div", [list], [declaration("width", px(viewport.width))]);
}

const model: Json = {
  schemaVersion: 1,
  extractor: { name: "dui-list-marker-fixture-generator", version: "1" },
  files: [
    {
      path: "crates/dui-layout/tests/fixtures/list-markers/list-markers.html",
      language: "html",
      sha256: "0".repeat(64),
    },
  ],
  components: [
    {
      id: "list-marker-fixture",
      name: "ListMarkerFixture",
      location,
      root: element("fixture-root", "div", cases.map(modelCase), [
        declaration("width", px(viewport.width)),
      ]),
    },
  ],
};

const caseCss = cases
  .filter((test) => test.markerFontSize !== test.itemFontSize)
  .map((test) => `#${test.id}::marker{font-size:${test.markerFontSize}px}`)
  .join("");
const css = `html,body{margin:0;padding:0}body{font-family:Arial;font-size:16px;line-height:normal}.case{width:${viewport.width}px}ul,ol{margin:0;padding-inline-start:48px}li{margin:0;padding:0;border:0}.probe{display:inline-block;width:0;height:1px;margin:0;padding:0;border:0}${caseCss}`;
const html = `<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<title>List marker layout fixture</title>
<style>${css}</style>
</head>
<body>
${cases
  .map((test) => {
    const rules = `list-style-position:${test.position};list-style-type:${test.listStyleType}`;
    return `<div class="case"><${test.listTag}><li id="${test.id}" style="${rules}">${test.itemText}<span class="probe"></span></li></${test.listTag}></div>`;
  })
  .join("\n")}
</body>
</html>
`;

const casesJson = {
  schemaVersion: 1,
  generatedBy: "scripts/generate-list-marker-fixtures.mts",
  viewport,
  fontFamily: "Arial",
  cases,
};

model.files[0].sha256 = createHash("sha256").update(html).digest("hex");
mkdirSync(outDir, { recursive: true });
writeFileSync(resolve(outDir, "list-markers.html"), html);
writeFileSync(resolve(outDir, "expanded-model.json"), `${JSON.stringify(model, null, 2)}\n`);
writeFileSync(resolve(outDir, "cases.json"), `${JSON.stringify(casesJson, null, 2)}\n`);
console.log(JSON.stringify({ fixture: outDir, cases: cases.length }));
