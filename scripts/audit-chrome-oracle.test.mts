import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { test } from "node:test";

test("audit resolves forced inherit through a proven parent value", () => {
  const stage = mkdtempSync(join(tmpdir(), "dui-audit-inherit-"));
  try {
    const modelPath = join(stage, "model.json");
    const chromePath = join(stage, "chrome.json");
    const outPath = join(stage, "audit.json");
    const length0 = { kind: "length", value: 0, unit: "px" };
    const model = {
      documentStyle: { rootFontSize: { unit: "px", value: 16 } },
      components: [
        {
          id: "test#Root",
          root: {
            kind: "element",
            tag: "body",
            style: [],
            props: {},
            children: [
              {
                kind: "element",
                tag: "div",
                style: [
                  { property: "borderRadius", value: length0 },
                  { property: "backgroundClip", value: { kind: "keyword", value: "border-box" } },
                ],
                props: {},
                children: [
                  {
                    kind: "element",
                    tag: "span",
                    style: [
                      { property: "borderRadius", value: { kind: "keyword", value: "inherit" } },
                    ],
                    props: {},
                    children: [{ kind: "text", parts: [{ kind: "literal", value: "x" }] }],
                  },
                ],
              },
            ],
          },
        },
      ],
    };
    const chrome = {
      viewport: { width: 1440, height: 900 },
      elements: [
        { index: 0, tag: "html", xpath: "/html[1]", rendered: true, text: {} },
        {
          index: 1,
          tag: "body",
          xpath: "/html[1]/body[1]",
          rendered: true,
          text: {},
          computed: {},
        },
        {
          index: 2,
          tag: "div",
          xpath: "/html[1]/body[1]/div[1]",
          rendered: true,
          text: { own: "", inner: "x" },
          computed: { borderRadius: "0px", backgroundClip: "border-box, border-box" },
        },
        {
          index: 3,
          tag: "span",
          xpath: "/html[1]/body[1]/div[1]/span[1]",
          rendered: true,
          text: { own: "x", inner: "x" },
          computed: { borderRadius: "0px" },
        },
      ],
    };
    writeFileSync(modelPath, JSON.stringify(model));
    writeFileSync(chromePath, JSON.stringify(chrome));
    const script = resolve(import.meta.dirname, "audit-chrome-oracle.mts");
    const result = spawnSync(
      process.execPath,
      [
        script,
        "--model",
        modelPath,
        "--component",
        "test#Root",
        "--chrome",
        chromePath,
        "--out",
        outPath,
      ],
      { encoding: "utf8" },
    );
    assert.equal(result.status, 0, result.stderr);
    const report = JSON.parse(readFileSync(outPath, "utf8"));
    assert.equal(report.counts.wrong, 0);
    assert.equal(report.counts.match, 3);
    const inheritedRow = report.rows.find(
      (row: Record<string, unknown>) => row.tag === "span" && row.property === "borderRadius",
    );
    assert.equal(inheritedRow.outcome, "match");
    assert.equal(inheritedRow.comparedValue, "0px");
  } finally {
    rmSync(stage, { recursive: true, force: true });
  }
});

test("missing audit reports a Chrome background pattern without model fill coverage", () => {
  const stage = mkdtempSync(join(tmpdir(), "dui-audit-fill-"));
  try {
    const modelPath = join(stage, "model.json");
    const chromePath = join(stage, "chrome.json");
    const outPath = join(stage, "audit.json");
    const model = {
      documentStyle: { rootFontSize: { unit: "px", value: 16 } },
      components: [
        {
          id: "test#Root",
          root: {
            kind: "element",
            tag: "body",
            style: [],
            props: {},
            children: [
              {
                kind: "element",
                tag: "div",
                style: [],
                props: {},
                children: [{ kind: "text", parts: [{ kind: "literal", value: "x" }] }],
              },
            ],
          },
        },
      ],
    };
    const chrome = {
      viewport: { width: 1440, height: 900 },
      elements: [
        { index: 0, tag: "html", xpath: "/html[1]", rendered: true, text: {} },
        {
          index: 1,
          tag: "body",
          xpath: "/html[1]/body[1]",
          rendered: true,
          text: {},
          computed: {},
        },
        {
          index: 2,
          tag: "div",
          xpath: "/html[1]/body[1]/div[1]",
          rendered: true,
          text: { own: "x", inner: "x" },
          computed: {
            backgroundImage: "linear-gradient(rgb(255, 0, 0) 1px, rgba(0, 0, 0, 0) 1px)",
            backgroundSize: "20px 20px",
          },
        },
      ],
    };
    writeFileSync(modelPath, JSON.stringify(model));
    writeFileSync(chromePath, JSON.stringify(chrome));
    const script = resolve(import.meta.dirname, "audit-chrome-oracle.mts");
    const result = spawnSync(
      process.execPath,
      [
        script,
        "--model",
        modelPath,
        "--component",
        "test#Root",
        "--chrome",
        chromePath,
        "--out",
        outPath,
      ],
      { encoding: "utf8" },
    );
    assert.equal(result.status, 0, result.stderr);
    const report = JSON.parse(readFileSync(outPath, "utf8"));
    const row = report.rows.find(
      (row: Record<string, unknown>) => row.tag === "div" && row.property === "fillLayers",
    );
    assert.equal(row.outcome, "missing");
    assert.equal(row.cssProperty, "backgroundImage+backgroundSize");
  } finally {
    rmSync(stage, { recursive: true, force: true });
  }
});

test("audit does not align opaque package component nodes as DOM elements", () => {
  const stage = mkdtempSync(join(tmpdir(), "dui-audit-external-"));
  try {
    const modelPath = join(stage, "model.json");
    const chromePath = join(stage, "chrome.json");
    const outPath = join(stage, "audit.json");
    const model = {
      documentStyle: { rootFontSize: { unit: "px", value: 16 } },
      components: [
        {
          id: "test#Root",
          root: {
            kind: "element",
            tag: "body",
            style: [],
            props: {},
            children: [
              {
                kind: "element",
                tag: "Menu.Root",
                module: "example-menu",
                style: [],
                props: {},
                children: [
                  {
                    kind: "element",
                    tag: "span",
                    style: [],
                    props: {},
                    children: [
                      { kind: "text", parts: [{ kind: "literal", value: "visible label" }] },
                    ],
                  },
                ],
              },
            ],
          },
        },
      ],
    };
    const chrome = {
      viewport: { width: 390, height: 844 },
      elements: [
        { index: 0, tag: "html", xpath: "/html[1]", rendered: true, text: {} },
        {
          index: 1,
          tag: "body",
          xpath: "/html[1]/body[1]",
          rendered: true,
          text: {},
          computed: {},
        },
        {
          index: 2,
          tag: "span",
          xpath: "/html[1]/body[1]/span[1]",
          rendered: true,
          text: { own: "visible label", inner: "visible label" },
          computed: {},
        },
      ],
    };
    writeFileSync(modelPath, JSON.stringify(model));
    writeFileSync(chromePath, JSON.stringify(chrome));
    const script = resolve(import.meta.dirname, "audit-chrome-oracle.mts");
    const result = spawnSync(
      process.execPath,
      [
        script,
        "--model",
        modelPath,
        "--component",
        "test#Root",
        "--chrome",
        chromePath,
        "--out",
        outPath,
      ],
      { encoding: "utf8" },
    );
    assert.equal(result.status, 0, result.stderr);
    const report = JSON.parse(readFileSync(outPath, "utf8"));
    assert.equal(report.alignment.modelElements, 1);
    assert.equal(report.alignment.opaqueBoundaryElements, 2);
    assert.equal(
      report.alignment.pairs.some((pair: Record<string, unknown>) => pair.tagMatch === false),
      false,
    );
  } finally {
    rmSync(stage, { recursive: true, force: true });
  }
});

test("audit exposes missing and incomplete style evidence counts", () => {
  const stage = mkdtempSync(join(tmpdir(), "dui-audit-style-evidence-"));
  try {
    const modelPath = join(stage, "model.json");
    const chromePath = join(stage, "chrome.json");
    const outPath = join(stage, "audit.json");
    const model = {
      documentStyle: {
        rootFontSize: { unit: "px", value: 16 },
        styleEvidence: [
          {
            screen: "route:/",
            observed: ["class-attribute", "stylesheet-link"],
            unreadableStylesheets: [
              {
                href: "https://example.invalid/sheet.css",
                reason: "external stylesheet rules are unavailable without fetching",
              },
            ],
          },
        ],
      },
      screens: [
        {
          id: "route:/",
          name: "home",
          route: "/",
          component: "test#Root",
        },
      ],
      components: [
        {
          id: "test#Root",
          root: {
            kind: "element",
            tag: "body",
            style: [],
            props: {},
            children: [
              {
                kind: "element",
                tag: "div",
                style: [
                  {
                    property: "textAlign",
                    value: {
                      kind: "unresolved",
                      text: "text-align: center",
                      reason: "style evidence missing",
                    },
                  },
                ],
                props: {},
                children: [{ kind: "text", parts: [{ kind: "literal", value: "x" }] }],
              },
            ],
          },
        },
      ],
    };
    const chrome = {
      viewport: { width: 390, height: 844 },
      elements: [
        { index: 0, tag: "html", xpath: "/html[1]", rendered: true, text: {} },
        {
          index: 1,
          tag: "body",
          xpath: "/html[1]/body[1]",
          rendered: true,
          text: {},
          computed: {},
        },
        {
          index: 2,
          tag: "div",
          xpath: "/html[1]/body[1]/div[1]",
          rendered: true,
          text: { own: "x", inner: "x" },
          computed: { textAlign: "center" },
        },
      ],
    };
    writeFileSync(modelPath, JSON.stringify(model));
    writeFileSync(chromePath, JSON.stringify(chrome));
    const script = resolve(import.meta.dirname, "audit-chrome-oracle.mts");
    const result = spawnSync(
      process.execPath,
      [
        "--experimental-strip-types",
        script,
        "--model",
        modelPath,
        "--component",
        "test#Root",
        "--chrome",
        chromePath,
        "--out",
        outPath,
      ],
      { encoding: "utf8" },
    );
    assert.equal(result.status, 0, result.stderr);
    const report = JSON.parse(readFileSync(outPath, "utf8"));
    assert.equal(report.counts.unresolved, 1);
    assert.equal(report.counts.styleEvidenceMissing, 1);
    assert.equal(report.counts.styleEvidenceIncomplete, 1);
    assert.equal(report.counts.styleEvidenceIncompleteSheets, 1);
    assert.match(result.stdout, /styleEvidenceMissing 1/);
  } finally {
    rmSync(stage, { recursive: true, force: true });
  }
});

test("font-family comparison normalizes Chromium aliases and serialization", () => {
  const stage = mkdtempSync(join(tmpdir(), "dui-audit-font-family-"));
  try {
    const modelPath = join(stage, "model.json");
    const chromePath = join(stage, "chrome.json");
    const outPath = join(stage, "audit.json");
    const duiFamilies =
      "ui-sans-serif,system-ui,-apple-system,BlinkMacSystemFont,Segoe UI,Roboto,Helvetica Neue,Arial,Noto Sans,sans-serif";
    const chromeFamilies =
      'ui-sans-serif, system-ui, -apple-system, "system-ui", "Segoe UI", Roboto, "Helvetica Neue", Arial, "Noto Sans", sans-serif';
    writeFileSync(
      modelPath,
      JSON.stringify({
        documentStyle: { rootFontSize: { unit: "px", value: 16 } },
        components: [
          {
            id: "test#Root",
            root: {
              kind: "element",
              tag: "body",
              style: [],
              props: {},
              children: [
                {
                  kind: "element",
                  tag: "div",
                  style: [
                    { property: "fontFamily", value: { kind: "keyword", value: duiFamilies } },
                  ],
                  props: {},
                  children: [{ kind: "text", parts: [{ kind: "literal", value: "x" }] }],
                },
              ],
            },
          },
        ],
      }),
    );
    writeFileSync(
      chromePath,
      JSON.stringify({
        viewport: { width: 1440, height: 900 },
        elements: [
          { index: 0, tag: "html", xpath: "/html[1]", rendered: true, text: {} },
          {
            index: 1,
            tag: "body",
            xpath: "/html[1]/body[1]",
            rendered: true,
            text: {},
            computed: {},
          },
          {
            index: 2,
            tag: "div",
            xpath: "/html[1]/body[1]/div[1]",
            rendered: true,
            text: { own: "x", inner: "x" },
            computed: { fontFamily: chromeFamilies },
          },
        ],
      }),
    );
    const script = resolve(import.meta.dirname, "audit-chrome-oracle.mts");
    const result = spawnSync(
      process.execPath,
      [
        script,
        "--model",
        modelPath,
        "--component",
        "test#Root",
        "--chrome",
        chromePath,
        "--out",
        outPath,
      ],
      { encoding: "utf8" },
    );
    assert.equal(result.status, 0, result.stderr);
    const report = JSON.parse(readFileSync(outPath, "utf8"));
    const row = report.rows.find((row: Record<string, unknown>) => row.property === "fontFamily");
    assert.equal(row.outcome, "match");
    assert.equal(report.counts.wrong, 0);
  } finally {
    rmSync(stage, { recursive: true, force: true });
  }
});

test("letter-spacing comparison reads Chromium's zero serialization as normal", () => {
  const stage = mkdtempSync(join(tmpdir(), "dui-audit-letter-spacing-"));
  try {
    const modelPath = join(stage, "model.json");
    const chromePath = join(stage, "chrome.json");
    const outPath = join(stage, "audit.json");
    const spaced = (px: number) => ({
      kind: "element",
      tag: "div",
      style: [{ property: "letterSpacing", value: { kind: "length", value: px, unit: "px" } }],
      props: {},
      children: [{ kind: "text", parts: [{ kind: "literal", value: "x" }] }],
    });
    writeFileSync(
      modelPath,
      JSON.stringify({
        documentStyle: { rootFontSize: { unit: "px", value: 16 } },
        components: [
          {
            id: "test#Root",
            root: {
              kind: "element",
              tag: "body",
              style: [],
              props: {},
              children: [spaced(0), spaced(1)],
            },
          },
        ],
      }),
    );
    const div = (index: number, nth: number) => ({
      index,
      tag: "div",
      xpath: `/html[1]/body[1]/div[${nth}]`,
      rendered: true,
      text: { own: "x", inner: "x" },
      computed: { letterSpacing: "normal" },
    });
    writeFileSync(
      chromePath,
      JSON.stringify({
        viewport: { width: 1440, height: 900 },
        elements: [
          { index: 0, tag: "html", xpath: "/html[1]", rendered: true, text: {} },
          {
            index: 1,
            tag: "body",
            xpath: "/html[1]/body[1]",
            rendered: true,
            text: {},
            computed: {},
          },
          div(2, 1),
          div(3, 2),
        ],
      }),
    );
    const script = resolve(import.meta.dirname, "audit-chrome-oracle.mts");
    const result = spawnSync(
      process.execPath,
      [
        script,
        "--model",
        modelPath,
        "--component",
        "test#Root",
        "--chrome",
        chromePath,
        "--out",
        outPath,
      ],
      { encoding: "utf8" },
    );
    assert.equal(result.status, 0, result.stderr);
    const report = JSON.parse(readFileSync(outPath, "utf8"));
    const outcomes = report.rows
      .filter((row: Record<string, unknown>) => row.property === "letterSpacing")
      .map((row: Record<string, unknown>) => `${row.comparedValue}:${row.outcome}`);
    assert.deepEqual(outcomes, ["0px:match", "1px:wrong"]);
  } finally {
    rmSync(stage, { recursive: true, force: true });
  }
});

test("audit counts Chrome-hidden element painted visible by dui as wrong", () => {
  const stage = mkdtempSync(join(tmpdir(), "dui-audit-visibility-wrong-"));
  try {
    const modelPath = join(stage, "model.json");
    const chromePath = join(stage, "chrome.json");
    const outPath = join(stage, "audit.json");
    writeFileSync(
      modelPath,
      JSON.stringify({
        documentStyle: { rootFontSize: { unit: "px", value: 16 } },
        components: [
          {
            id: "test#Root",
            root: {
              kind: "element",
              id: "body",
              tag: "body",
              style: [],
              props: {},
              children: [
                {
                  kind: "element",
                  id: "link",
                  tag: "a",
                  style: [{ property: "display", value: { kind: "keyword", value: "block" } }],
                  props: { class: { kind: "literal", value: "nav-link active" } },
                  children: [{ kind: "text", parts: [{ kind: "literal", value: "Home" }] }],
                },
              ],
            },
          },
        ],
      }),
    );
    writeFileSync(
      chromePath,
      JSON.stringify({
        viewport: { width: 1440, height: 900 },
        elements: [
          { index: 0, tag: "html", xpath: "/html[1]", rendered: true, text: {} },
          {
            index: 1,
            tag: "body",
            xpath: "/html[1]/body[1]",
            rendered: true,
            text: {},
            computed: {},
          },
          {
            index: 2,
            tag: "a",
            xpath: "/html[1]/body[1]/a[1]",
            classes: ["nav-link", "active"],
            rendered: false,
            text: { own: "Home", inner: "Home" },
            computed: { display: "block", visibility: "hidden" },
          },
        ],
      }),
    );
    const script = resolve(import.meta.dirname, "audit-chrome-oracle.mts");
    const result = spawnSync(
      process.execPath,
      [
        script,
        "--model",
        modelPath,
        "--component",
        "test#Root",
        "--chrome",
        chromePath,
        "--out",
        outPath,
      ],
      { encoding: "utf8" },
    );
    assert.equal(result.status, 0, result.stderr);
    const report = JSON.parse(readFileSync(outPath, "utf8"));
    assert.equal(report.counts.wrong, 1);
    const row = report.wrong[0];
    assert.equal(row.property, "visibility");
    assert.equal(row.tag, "a");
    assert.equal(row.chrome, "visibility: hidden");
  } finally {
    rmSync(stage, { recursive: true, force: true });
  }
});

test("audit matches Chrome-hidden element when dui resolves visibility hidden or ancestor display none", () => {
  const stage = mkdtempSync(join(tmpdir(), "dui-audit-visibility-match-"));
  try {
    const modelPath = join(stage, "model.json");
    const chromePath = join(stage, "chrome.json");
    const outPath = join(stage, "audit.json");
    writeFileSync(
      modelPath,
      JSON.stringify({
        documentStyle: { rootFontSize: { unit: "px", value: 16 } },
        components: [
          {
            id: "test#Root",
            root: {
              kind: "element",
              id: "body",
              tag: "body",
              style: [],
              props: {},
              children: [
                {
                  kind: "element",
                  id: "hidden-link",
                  tag: "a",
                  style: [
                    { property: "display", value: { kind: "keyword", value: "block" } },
                    { property: "visibility", value: { kind: "keyword", value: "hidden" } },
                  ],
                  props: { class: { kind: "literal", value: "nav-link" } },
                  children: [{ kind: "text", parts: [{ kind: "literal", value: "Hidden" }] }],
                },
                {
                  kind: "element",
                  id: "hidden-box",
                  tag: "div",
                  style: [{ property: "display", value: { kind: "keyword", value: "none" } }],
                  props: { class: { kind: "literal", value: "menu" } },
                  children: [
                    {
                      kind: "element",
                      id: "hidden-child",
                      tag: "span",
                      style: [],
                      props: {},
                      children: [{ kind: "text", parts: [{ kind: "literal", value: "Item" }] }],
                    },
                  ],
                },
              ],
            },
          },
        ],
      }),
    );
    writeFileSync(
      chromePath,
      JSON.stringify({
        viewport: { width: 1440, height: 900 },
        elements: [
          { index: 0, tag: "html", xpath: "/html[1]", rendered: true, text: {} },
          {
            index: 1,
            tag: "body",
            xpath: "/html[1]/body[1]",
            rendered: true,
            text: {},
            computed: {},
          },
          {
            index: 2,
            tag: "a",
            xpath: "/html[1]/body[1]/a[1]",
            classes: ["nav-link"],
            rendered: false,
            text: { own: "Hidden", inner: "Hidden" },
            computed: { display: "block", visibility: "hidden" },
          },
          {
            index: 3,
            tag: "div",
            xpath: "/html[1]/body[1]/div[1]",
            classes: ["menu"],
            rendered: false,
            text: { own: "", inner: "Item" },
            computed: { display: "none", visibility: "visible" },
          },
          {
            index: 4,
            tag: "span",
            xpath: "/html[1]/body[1]/div[1]/span[1]",
            rendered: false,
            text: { own: "Item", inner: "Item" },
            computed: { display: "inline", visibility: "visible" },
          },
        ],
      }),
    );
    const script = resolve(import.meta.dirname, "audit-chrome-oracle.mts");
    const result = spawnSync(
      process.execPath,
      [
        script,
        "--model",
        modelPath,
        "--component",
        "test#Root",
        "--chrome",
        chromePath,
        "--out",
        outPath,
      ],
      { encoding: "utf8" },
    );
    assert.equal(result.status, 0, result.stderr);
    const report = JSON.parse(readFileSync(outPath, "utf8"));
    assert.equal(report.counts.wrong, 0);
    assert.equal(report.counts.match, 3);
  } finally {
    rmSync(stage, { recursive: true, force: true });
  }
});

test("audit counts Chrome-hidden element with unresolved dui visibility as unresolved, not wrong", () => {
  const stage = mkdtempSync(join(tmpdir(), "dui-audit-visibility-unresolved-"));
  try {
    const modelPath = join(stage, "model.json");
    const chromePath = join(stage, "chrome.json");
    const outPath = join(stage, "audit.json");
    writeFileSync(
      modelPath,
      JSON.stringify({
        documentStyle: { rootFontSize: { unit: "px", value: 16 } },
        components: [
          {
            id: "test#Root",
            root: {
              kind: "element",
              id: "body",
              tag: "body",
              style: [],
              props: {},
              children: [
                {
                  kind: "element",
                  id: "link",
                  tag: "a",
                  style: [
                    {
                      property: "visibility",
                      value: {
                        kind: "unresolved",
                        text: "var(--vis)",
                        reason: "Cannot prove visibility",
                      },
                    },
                  ],
                  props: { class: { kind: "literal", value: "nav-link" } },
                  children: [{ kind: "text", parts: [{ kind: "literal", value: "Home" }] }],
                },
              ],
            },
          },
        ],
      }),
    );
    writeFileSync(
      chromePath,
      JSON.stringify({
        viewport: { width: 1440, height: 900 },
        elements: [
          { index: 0, tag: "html", xpath: "/html[1]", rendered: true, text: {} },
          {
            index: 1,
            tag: "body",
            xpath: "/html[1]/body[1]",
            rendered: true,
            text: {},
            computed: {},
          },
          {
            index: 2,
            tag: "a",
            xpath: "/html[1]/body[1]/a[1]",
            classes: ["nav-link"],
            rendered: false,
            text: { own: "Home", inner: "Home" },
            computed: { display: "block", visibility: "hidden" },
          },
        ],
      }),
    );
    const script = resolve(import.meta.dirname, "audit-chrome-oracle.mts");
    const result = spawnSync(
      process.execPath,
      [
        script,
        "--model",
        modelPath,
        "--component",
        "test#Root",
        "--chrome",
        chromePath,
        "--out",
        outPath,
      ],
      { encoding: "utf8" },
    );
    assert.equal(result.status, 0, result.stderr);
    const report = JSON.parse(readFileSync(outPath, "utf8"));
    assert.equal(report.counts.wrong, 0);
    assert.equal(report.counts.unresolved, 1);
    const row = report.rows.find(
      (entry: Record<string, unknown>) => entry.tag === "a" && entry.property === "visibility",
    );
    assert.equal(row.outcome, "unresolved");
  } finally {
    rmSync(stage, { recursive: true, force: true });
  }
});

test("audit requires a Chrome box before calling a dui display-none element wrong", () => {
  const stage = mkdtempSync(join(tmpdir(), "dui-audit-display-box-"));
  try {
    const modelPath = join(stage, "model.json");
    const chromePath = join(stage, "chrome.json");
    const outPath = join(stage, "audit.json");
    const hidden = (id: string) => ({
      kind: "element",
      id,
      tag: "span",
      style: [{ property: "display", value: { kind: "keyword", value: "none" } }],
      props: { class: { kind: "literal", value: id } },
      children: [{ kind: "text", parts: [{ kind: "literal", value: "Label" }] }],
    });
    writeFileSync(
      modelPath,
      JSON.stringify({
        documentStyle: { rootFontSize: { unit: "px", value: 16 } },
        components: [
          {
            id: "test#Root",
            root: {
              kind: "element",
              id: "body",
              tag: "body",
              style: [],
              props: {},
              children: [hidden("boxless"), hidden("boxed")],
            },
          },
        ],
      }),
    );
    const span = (index: number, name: string, width: number, height: number) => ({
      index,
      tag: "span",
      xpath: `/html[1]/body[1]/span[${index - 1}]`,
      classes: [name],
      rendered: true,
      text: { own: "Label", inner: "Label" },
      rect: { x: 0, y: 0, width, height },
      computed: { display: "inline", visibility: "visible" },
    });
    writeFileSync(
      chromePath,
      JSON.stringify({
        viewport: { width: 1440, height: 900 },
        elements: [
          { index: 0, tag: "html", xpath: "/html[1]", rendered: true, text: {} },
          {
            index: 1,
            tag: "body",
            xpath: "/html[1]/body[1]",
            rendered: true,
            text: {},
            computed: {},
          },
          span(2, "boxless", 0, 0),
          span(3, "boxed", 40, 18),
        ],
      }),
    );
    const script = resolve(import.meta.dirname, "audit-chrome-oracle.mts");
    const result = spawnSync(
      process.execPath,
      [
        script,
        "--model",
        modelPath,
        "--component",
        "test#Root",
        "--chrome",
        chromePath,
        "--out",
        outPath,
      ],
      { encoding: "utf8" },
    );
    assert.equal(result.status, 0, result.stderr);
    const report = JSON.parse(readFileSync(outPath, "utf8"));
    const rowFor = (id: string) =>
      report.rows.find(
        (entry: Record<string, unknown>) => entry.nodeId === id && entry.property === "visibility",
      );
    assert.equal(rowFor("boxless").outcome, "not-comparable");
    assert.equal(rowFor("boxed").outcome, "wrong");
    assert.equal(report.counts.wrong, 1);
  } finally {
    rmSync(stage, { recursive: true, force: true });
  }
});

test("audit keeps visibility unresolved for an unexecuted document with unproven scripts", () => {
  const stage = mkdtempSync(join(tmpdir(), "dui-audit-pre-script-"));
  try {
    const chromePath = join(stage, "chrome.json");
    writeFileSync(
      chromePath,
      JSON.stringify({
        viewport: { width: 1440, height: 900 },
        elements: [
          { index: 0, tag: "html", xpath: "/html[1]", rendered: true, text: {} },
          {
            index: 1,
            tag: "body",
            xpath: "/html[1]/body[1]",
            rendered: true,
            text: {},
            computed: {},
          },
          {
            index: 2,
            tag: "a",
            xpath: "/html[1]/body[1]/a[1]",
            classes: ["nav-link"],
            rendered: false,
            text: { own: "Home", inner: "Home" },
            computed: { display: "block", visibility: "hidden" },
          },
        ],
      }),
    );
    const run = (executed: boolean) => {
      const modelPath = join(stage, `model-${executed}.json`);
      const outPath = join(stage, `audit-${executed}.json`);
      writeFileSync(
        modelPath,
        JSON.stringify({
          documentStyle: {
            rootFontSize: { unit: "px", value: 16 },
            styleEvidence: [{ screen: "route:/", observed: ["unproven-script"] }],
          },
          diagnostics: executed ? [{ code: "browserless-execution", message: "executed" }] : [],
          screens: [{ id: "route:/", component: "test#Root" }],
          components: [
            {
              id: "test#Root",
              root: {
                kind: "element",
                id: "body",
                tag: "body",
                style: [],
                props: {},
                children: [
                  {
                    kind: "element",
                    id: "link",
                    tag: "a",
                    style: [{ property: "display", value: { kind: "keyword", value: "block" } }],
                    props: { class: { kind: "literal", value: "nav-link" } },
                    children: [{ kind: "text", parts: [{ kind: "literal", value: "Home" }] }],
                  },
                ],
              },
            },
          ],
        }),
      );
      const script = resolve(import.meta.dirname, "audit-chrome-oracle.mts");
      const result = spawnSync(
        process.execPath,
        [
          script,
          "--model",
          modelPath,
          "--component",
          "test#Root",
          "--chrome",
          chromePath,
          "--out",
          outPath,
        ],
        { encoding: "utf8" },
      );
      assert.equal(result.status, 0, result.stderr);
      return JSON.parse(readFileSync(outPath, "utf8"));
    };
    const unexecuted = run(false);
    assert.equal(unexecuted.counts.wrong, 0);
    assert.equal(
      unexecuted.rows.find((row: Record<string, unknown>) => row.property === "visibility").reason,
      "pre-script document: unexecuted script effects are unproven",
    );
    // Executed models describe the settled DOM, so the same disagreement stays wrong.
    assert.equal(run(true).counts.wrong, 1);
  } finally {
    rmSync(stage, { recursive: true, force: true });
  }
});

test("audit pairs leftover hidden elements only under an already paired parent", () => {
  const stage = mkdtempSync(join(tmpdir(), "dui-audit-hidden-anchor-"));
  try {
    const run = (anchored: boolean) => {
      const modelPath = join(stage, `model-${anchored}.json`);
      const chromePath = join(stage, `chrome-${anchored}.json`);
      const outPath = join(stage, `audit-${anchored}.json`);
      const panel = {
        kind: "element",
        id: "panel",
        tag: "div",
        style: [{ property: "display", value: { kind: "keyword", value: "block" } }],
        props: { class: { kind: "literal", value: "panel" } },
        children: [{ kind: "text", parts: [{ kind: "literal", value: "Panel" }] }],
      };
      writeFileSync(
        modelPath,
        JSON.stringify({
          documentStyle: { rootFontSize: { unit: "px", value: 16 } },
          components: [
            {
              id: "test#Root",
              root: anchored
                ? {
                    kind: "element",
                    id: "body",
                    tag: "body",
                    style: [],
                    props: {},
                    children: [panel],
                  }
                : panel,
            },
          ],
        }),
      );
      writeFileSync(
        chromePath,
        JSON.stringify({
          viewport: { width: 1440, height: 900 },
          elements: [
            { index: 0, tag: "html", xpath: "/html[1]", rendered: true, text: {} },
            {
              index: 1,
              tag: "body",
              xpath: "/html[1]/body[1]",
              rendered: true,
              text: {},
              computed: {},
            },
            {
              index: 2,
              tag: "div",
              xpath: "/html[1]/body[1]/div[1]",
              classes: ["panel"],
              rendered: false,
              text: { own: "Panel", inner: "Panel" },
              computed: { display: "none", visibility: "visible" },
            },
          ],
        }),
      );
      const script = resolve(import.meta.dirname, "audit-chrome-oracle.mts");
      const result = spawnSync(
        process.execPath,
        [
          script,
          "--model",
          modelPath,
          "--component",
          "test#Root",
          "--chrome",
          chromePath,
          "--out",
          outPath,
        ],
        { encoding: "utf8" },
      );
      assert.equal(result.status, 0, result.stderr);
      return JSON.parse(readFileSync(outPath, "utf8"));
    };
    // The hidden div sits under a paired body: the disagreement is evidence.
    assert.equal(run(true).counts.wrong, 1);
    // A lone model root has no paired parent to anchor it, so no visibility row is emitted.
    const unanchored = run(false);
    assert.equal(unanchored.counts.wrong, 0);
    assert.equal(
      unanchored.rows.filter((row: Record<string, unknown>) => row.property === "visibility")
        .length,
      0,
    );
  } finally {
    rmSync(stage, { recursive: true, force: true });
  }
});

test("audit flags compounded inherited em font-size as wrong and matches resolved values", () => {
  const stage = mkdtempSync(join(tmpdir(), "dui-audit-em-font-size-"));
  try {
    const modelPath = join(stage, "model.json");
    const chromePath = join(stage, "chrome.json");
    const outPath = join(stage, "audit.json");
    const chrome = {
      viewport: { width: 390, height: 844 },
      elements: [
        { index: 0, tag: "html", xpath: "/html[1]", rendered: true, text: {} },
        {
          index: 1,
          tag: "body",
          xpath: "/html[1]/body[1]",
          rendered: true,
          text: {},
          computed: { fontSize: "16px" },
        },
        {
          index: 2,
          tag: "h1",
          xpath: "/html[1]/body[1]/h1[1]",
          rendered: true,
          text: { own: "", inner: "hello" },
          computed: { fontSize: "32px", lineHeight: "48px" },
        },
        {
          index: 3,
          tag: "span",
          xpath: "/html[1]/body[1]/h1[1]/span[1]",
          rendered: true,
          text: { own: "hello", inner: "hello" },
          computed: { fontSize: "32px", lineHeight: "48px" },
        },
        {
          index: 4,
          tag: "p",
          xpath: "/html[1]/body[1]/p[1]",
          rendered: true,
          text: { own: "pct", inner: "pct" },
          computed: { fontSize: "35.2px" },
        },
      ],
    };
    const runAudit = (
      childFontSize: Record<string, unknown>,
      childLineHeight: Record<string, unknown>,
    ) => {
      const model = {
        documentStyle: { rootFontSize: { unit: "px", value: 16 } },
        components: [
          {
            id: "test#Root",
            root: {
              kind: "element",
              tag: "body",
              style: [{ property: "fontSize", value: { kind: "length", value: 16, unit: "px" } }],
              props: {},
              children: [
                {
                  kind: "element",
                  tag: "h1",
                  style: [
                    { property: "fontSize", value: { kind: "length", value: 2, unit: "em" } },
                    { property: "lineHeight", value: { kind: "length", value: 1.5, unit: "em" } },
                  ],
                  props: {},
                  children: [
                    {
                      kind: "element",
                      tag: "span",
                      style: [
                        { property: "fontSize", value: childFontSize },
                        { property: "lineHeight", value: childLineHeight },
                      ],
                      props: {},
                      children: [{ kind: "text", parts: [{ kind: "literal", value: "hello" }] }],
                    },
                  ],
                },
                {
                  kind: "element",
                  tag: "p",
                  style: [
                    {
                      property: "fontSize",
                      value: { kind: "length", value: 220, unit: "percent" },
                    },
                  ],
                  props: {},
                  children: [{ kind: "text", parts: [{ kind: "literal", value: "pct" }] }],
                },
              ],
            },
          },
        ],
      };
      writeFileSync(modelPath, JSON.stringify(model));
      writeFileSync(chromePath, JSON.stringify(chrome));
      const script = resolve(import.meta.dirname, "audit-chrome-oracle.mts");
      const result = spawnSync(
        process.execPath,
        [
          script,
          "--model",
          modelPath,
          "--component",
          "test#Root",
          "--chrome",
          chromePath,
          "--out",
          outPath,
        ],
        { encoding: "utf8" },
      );
      assert.equal(result.status, 0, result.stderr);
      return JSON.parse(readFileSync(outPath, "utf8"));
    };

    const compounded = runAudit(
      { kind: "length", value: 2, unit: "em" },
      { kind: "length", value: 1.5, unit: "em" },
    );
    const wrongFont = compounded.wrong.find(
      (row: Record<string, unknown>) => row.tag === "span" && row.property === "fontSize",
    );
    assert.ok(wrongFont, "compounded child 2em must be reported as wrong");
    assert.equal(wrongFont.comparedValue, "64px");
    const wrongLine = compounded.wrong.find(
      (row: Record<string, unknown>) => row.tag === "span" && row.property === "lineHeight",
    );
    assert.ok(wrongLine, "re-evaluated child 1.5em line-height must be reported as wrong");
    assert.equal(wrongLine.comparedValue, "96px");

    const resolved = runAudit(
      { kind: "length", value: 32, unit: "px" },
      { kind: "length", value: 48, unit: "px" },
    );
    assert.equal(resolved.counts.wrong, 0);
    const pctRow = resolved.rows.find(
      (row: Record<string, unknown>) => row.tag === "p" && row.property === "fontSize",
    );
    assert.equal(pctRow.outcome, "match");
    assert.equal(pctRow.comparedValue, "35.2px");
  } finally {
    rmSync(stage, { recursive: true, force: true });
  }
});

test("audit compares observed form-control state with a reference that records it", () => {
  const stage = mkdtempSync(join(tmpdir(), "dui-audit-control-"));
  try {
    const modelPath = join(stage, "model.json");
    const chromePath = join(stage, "chrome.json");
    const outPath = join(stage, "audit.json");
    const literal = (value: string) => ({ kind: "literal", value });
    const input = (props: Record<string, unknown>) => ({
      kind: "element",
      tag: "input",
      style: [],
      props,
      children: [],
    });
    const model = {
      documentStyle: { rootFontSize: { unit: "px", value: 16 } },
      components: [
        {
          id: "test#Root",
          root: {
            kind: "element",
            tag: "body",
            style: [],
            props: {},
            children: [
              input({
                "data-dui-control-value": literal("admin@example.com"),
                "data-dui-control-value-source": literal("property"),
              }),
              input({
                "data-dui-control-value": literal(""),
                "data-dui-control-value-source": literal("markup"),
              }),
              input({ placeholder: literal("unobserved") }),
              input({}),
            ],
          },
        },
      ],
    };
    const control = (index: number, value: Record<string, unknown> | undefined) => ({
      index,
      tag: "input",
      xpath: `/html[1]/body[1]/input[${index - 1}]`,
      rendered: true,
      text: {},
      computed: {},
      ...(value ? { control: value } : {}),
    });
    const chrome = {
      viewport: { width: 1440, height: 900 },
      elements: [
        { index: 0, tag: "html", xpath: "/html[1]", rendered: true, text: {} },
        {
          index: 1,
          tag: "body",
          xpath: "/html[1]/body[1]",
          rendered: true,
          text: {},
          computed: {},
        },
        control(2, { value: "admin@example.com" }),
        control(3, { value: "typed in Chrome" }),
        control(4, { value: "" }),
        control(5, undefined),
      ],
    };
    writeFileSync(modelPath, JSON.stringify(model));
    writeFileSync(chromePath, JSON.stringify(chrome));
    const script = resolve(import.meta.dirname, "audit-chrome-oracle.mts");
    const result = spawnSync(
      process.execPath,
      [
        script,
        "--model",
        modelPath,
        "--component",
        "test#Root",
        "--chrome",
        chromePath,
        "--out",
        outPath,
      ],
      { encoding: "utf8" },
    );
    assert.equal(result.status, 0, result.stderr);
    const report = JSON.parse(readFileSync(outPath, "utf8"));
    const rows = report.rows
      .filter((row: Record<string, unknown>) => row.property === "control.value")
      .map((row: Record<string, unknown>) => [row.elementIndex, row.outcome, row.chrome, row.dui]);
    assert.deepEqual(rows, [
      [1, "match", "admin@example.com", "admin@example.com"],
      [2, "wrong", "typed in Chrome", ""],
      [3, "unresolved", "", "unresolved"],
    ]);
  } finally {
    rmSync(stage, { recursive: true, force: true });
  }
});

test("audit excludes every row of an unverified (layout-read-unknown) screen from the comparison", () => {
  const stage = mkdtempSync(join(tmpdir(), "dui-audit-layout-unverified-"));
  try {
    const modelPath = join(stage, "model.json");
    const chromePath = join(stage, "chrome.json");
    const outPath = join(stage, "audit.json");
    const px = (value: number) => ({ kind: "length", value, unit: "px" });
    const model = (diagnostics: unknown[]) => ({
      documentStyle: { rootFontSize: { unit: "px", value: 16 } },
      diagnostics,
      components: [
        {
          id: "test#Root",
          root: {
            kind: "element",
            tag: "body",
            style: [],
            props: {},
            children: [
              {
                // NaN branch: dui kept the plain truncated cell (hidden overflow, 12px padding);
                // Chrome took the overflow branch and shows the wrapper (visible, 0px).
                kind: "element",
                tag: "div",
                style: [
                  { property: "overflowX", value: { kind: "keyword", value: "hidden" } },
                  { property: "paddingStart", value: px(12) },
                  { property: "whiteSpace", value: { kind: "keyword", value: "nowrap" } },
                ],
                props: {},
                children: [{ kind: "text", parts: [{ kind: "literal", value: "long text" }] }],
              },
              {
                kind: "element",
                tag: "p",
                style: [{ property: "whiteSpace", value: { kind: "keyword", value: "pre" } }],
                props: {},
                children: [{ kind: "text", parts: [{ kind: "literal", value: "untainted" }] }],
              },
            ],
          },
        },
      ],
    });
    const chrome = {
      viewport: { width: 1440, height: 900 },
      elements: [
        { index: 0, tag: "html", xpath: "/html[1]", rendered: true, text: {} },
        {
          index: 1,
          tag: "body",
          xpath: "/html[1]/body[1]",
          rendered: true,
          text: {},
          computed: {},
        },
        {
          index: 2,
          tag: "div",
          xpath: "/html[1]/body[1]/div[1]",
          rendered: true,
          text: { own: "long text", inner: "long text" },
          computed: { overflowX: "visible", paddingLeft: "0px", whiteSpace: "nowrap" },
        },
        {
          index: 3,
          tag: "p",
          xpath: "/html[1]/body[1]/p[1]",
          rendered: true,
          text: { own: "untainted", inner: "untainted" },
          computed: { whiteSpace: "pre" },
        },
      ],
    };
    writeFileSync(chromePath, JSON.stringify(chrome));
    const script = resolve(import.meta.dirname, "audit-chrome-oracle.mts");
    const audit = (diagnostics: unknown[]) => {
      writeFileSync(modelPath, JSON.stringify(model(diagnostics)));
      const result = spawnSync(
        process.execPath,
        [
          script,
          "--model",
          modelPath,
          "--component",
          "test#Root",
          "--chrome",
          chromePath,
          "--out",
          outPath,
        ],
        { encoding: "utf8" },
      );
      assert.equal(result.status, 0, result.stderr);
      return JSON.parse(readFileSync(outPath, "utf8"));
    };
    // Verified screen: the NaN-branch cell shows up as wrong rows next to a lucky match.
    const verified = audit([]);
    assert.equal(verified.verification, undefined);
    assert.ok(verified.counts.wrong >= 2, JSON.stringify(verified.rows));
    assert.equal(verified.counts.unverifiedLayoutReadUnknown, 0);

    const report = audit([
      { code: "layout-read-unknown", message: "1 non-finite layout answer (scrollWidth x1)" },
    ]);
    assert.deepEqual(report.verification, { status: "unverified", reason: "layout-read-unknown" });
    const outcomeRows = report.rows.filter(
      (row: Record<string, unknown>) => row.outcomeIfVerified !== undefined,
    );
    assert.ok(outcomeRows.length >= 4, JSON.stringify(report.rows));
    for (const row of outcomeRows) {
      assert.equal(row.outcome, "unverified", JSON.stringify(row));
      assert.equal(row.reason, "layout read unknown", JSON.stringify(row));
      assert.equal(row.comparedValue, undefined, JSON.stringify(row));
    }
    // Every row of the screen is excluded, the paragraph's match included.
    const before = outcomeRows.map((row: Record<string, unknown>) => row.outcomeIfVerified);
    assert.ok(before.includes("wrong"), JSON.stringify(before));
    assert.ok(before.includes("match"), JSON.stringify(before));
    assert.equal(report.counts.unverifiedLayoutReadUnknown, outcomeRows.length);
    for (const key of [
      "match",
      "wrong",
      "unresolved",
      "notComparable",
      "missing",
      "dropped",
      "styleEvidenceMissing",
    ]) {
      assert.equal(report.counts[key], 0, key);
    }
    assert.deepEqual(report.wrong, []);
    assert.equal(report.counts.styleEvidenceIncomplete, verified.counts.styleEvidenceIncomplete);

    const neverSettled = audit([
      { code: "never-settled-time-dependent", message: "1 timer still pending at the drain bound" },
    ]);
    assert.deepEqual(neverSettled.verification, {
      status: "unverified",
      reason: "never-settled-time-dependent",
    });
    const neverRows = neverSettled.rows.filter(
      (row: Record<string, unknown>) => row.outcomeIfVerified !== undefined,
    );
    assert.ok(neverRows.length >= 4, JSON.stringify(neverSettled.rows));
    for (const row of neverRows) {
      assert.equal(row.outcome, "unverified", JSON.stringify(row));
      assert.equal(row.reason, "never-settled time-dependent", JSON.stringify(row));
      assert.equal(row.comparedValue, undefined, JSON.stringify(row));
    }
    assert.equal(neverSettled.counts.unverifiedNeverSettledTimeDependent, neverRows.length);
    assert.equal(neverSettled.counts.unverifiedLayoutReadUnknown, 0);
    assert.equal(neverSettled.counts.wrong, 0);

    const animated = audit([
      { code: "script-animation-unverified", message: "unplayed keyframes" },
    ]);
    assert.deepEqual(animated.verification, {
      status: "unverified",
      reason: "script-animation-unverified",
    });
    assert.equal(animated.counts.wrong, 0);
    assert.equal(animated.counts.unverifiedScriptAnimation, neverRows.length);

    const random = audit([{ code: "random-values-unseeded", message: "RSA-PSS generateKey" }]);
    assert.deepEqual(random.verification, {
      status: "unverified",
      reason: "random-values-unseeded",
    });
    assert.equal(random.counts.wrong, 0);
    assert.equal(random.counts.unverifiedRandomValues, neverRows.length);

    for (const [code, count] of [
      ["timer-drain-incomplete", "unverifiedTimerDrainIncomplete"],
      ["shadow-root-unresolved", "unverifiedShadowRoot"],
      ["runtime-only-document-elements", "unverifiedRuntimeOnlyElements"],
      ["dialog-presentation-unverified", "unverifiedDialogPresentation"],
    ]) {
      const excluded = audit([{ code, message: "not a fact" }]);
      assert.deepEqual(excluded.verification, { status: "unverified", reason: code });
      assert.equal(excluded.counts.wrong, 0, code);
      assert.equal(excluded.counts[count], neverRows.length, code);
    }
  } finally {
    rmSync(stage, { recursive: true, force: true });
  }
});

test("audit excludes form-control state rows of an unverified (layout-read-unknown) screen", () => {
  const stage = mkdtempSync(join(tmpdir(), "dui-audit-control-unverified-"));
  try {
    const modelPath = join(stage, "model.json");
    const chromePath = join(stage, "chrome.json");
    const outPath = join(stage, "audit.json");
    const literal = (value: string) => ({ kind: "literal", value });
    const input = (props: Record<string, unknown>) => ({
      kind: "element",
      tag: "input",
      style: [],
      props,
      children: [],
    });
    const model = (diagnostics: unknown[]) => ({
      documentStyle: { rootFontSize: { unit: "px", value: 16 } },
      diagnostics,
      components: [
        {
          id: "test#Root",
          root: {
            kind: "element",
            tag: "body",
            style: [],
            props: {},
            children: [
              input({ "data-dui-control-value": literal("admin@example.com") }),
              input({ "data-dui-control-value": literal("") }),
              input({}),
            ],
          },
        },
      ],
    });
    const control = (index: number, value: Record<string, unknown>) => ({
      index,
      tag: "input",
      xpath: `/html[1]/body[1]/input[${index - 1}]`,
      rendered: true,
      text: {},
      computed: {},
      control: value,
    });
    writeFileSync(
      chromePath,
      JSON.stringify({
        viewport: { width: 1440, height: 900 },
        elements: [
          { index: 0, tag: "html", xpath: "/html[1]", rendered: true, text: {} },
          {
            index: 1,
            tag: "body",
            xpath: "/html[1]/body[1]",
            rendered: true,
            text: {},
            computed: {},
          },
          control(2, { value: "admin@example.com" }),
          control(3, { value: "typed in Chrome" }),
          control(4, { value: "" }),
        ],
      }),
    );
    const script = resolve(import.meta.dirname, "audit-chrome-oracle.mts");
    const audit = (diagnostics: unknown[]) => {
      writeFileSync(modelPath, JSON.stringify(model(diagnostics)));
      const result = spawnSync(
        process.execPath,
        [
          script,
          "--model",
          modelPath,
          "--component",
          "test#Root",
          "--chrome",
          chromePath,
          "--out",
          outPath,
        ],
        { encoding: "utf8" },
      );
      assert.equal(result.status, 0, result.stderr);
      return JSON.parse(readFileSync(outPath, "utf8"));
    };
    const controlRows = (report: { rows: Record<string, unknown>[] }) =>
      report.rows.filter((row) => row.property === "control.value");
    // Verified: one match, one wrong, one unresolved control row.
    const verified = audit([]);
    assert.deepEqual(
      controlRows(verified).map((row) => row.outcome),
      ["match", "wrong", "unresolved"],
    );
    // Unverified: the same rows are excluded, keep their outcome as evidence, and are counted
    // with every other row of the screen.
    const report = audit([{ code: "layout-read-unknown", message: "getBoundingClientRect x1" }]);
    const rows = controlRows(report);
    assert.deepEqual(
      rows.map((row) => [row.outcome, row.outcomeIfVerified, row.comparedValue]),
      [
        ["unverified", "match", undefined],
        ["unverified", "wrong", undefined],
        ["unverified", "unresolved", undefined],
      ],
    );
    for (const row of rows) assert.equal(row.reason, "layout read unknown");
    assert.equal(report.counts.wrong, 0);
    assert.equal(report.counts.match, 0);
    assert.equal(report.counts.unresolved, 0);
    assert.equal(
      report.counts.unverifiedLayoutReadUnknown,
      report.rows.filter((row: Record<string, unknown>) => row.outcomeIfVerified !== undefined)
        .length,
    );
    assert.ok(report.counts.unverifiedLayoutReadUnknown >= rows.length);
  } finally {
    rmSync(stage, { recursive: true, force: true });
  }
});

test("audit uses dual specified/computed font-size evidence for clamped relative chains", () => {
  const stage = mkdtempSync(join(tmpdir(), "dui-audit-font-evidence-"));
  try {
    const modelPath = join(stage, "model.json");
    const chromePath = join(stage, "chrome.json");
    const outPath = join(stage, "audit.json");
    const evidence = (specifiedPx: number, computedPx: number, absolutelySized = false) => ({
      specifiedPx,
      computedPx,
      absolutelySized,
    });
    const length = (value: number, unit: string) => ({ kind: "length", value, unit });
    const decl = (
      property: string,
      value: Record<string, unknown>,
      fontSizeEvidence?: Record<string, unknown>,
    ) => ({ property, value, ...(fontSizeEvidence ? { fontSizeEvidence } : {}) });
    const text = { kind: "text", parts: [{ kind: "literal", value: "x" }] };
    const model = {
      documentStyle: { rootFontSize: { unit: "px", value: 16 } },
      components: [
        {
          id: "test#Root",
          root: {
            kind: "element",
            tag: "body",
            style: [],
            props: {},
            children: [
              {
                kind: "element",
                tag: "div",
                style: [decl("fontSize", length(1, "rem"), evidence(16, 16, true))],
                props: {},
                children: [
                  {
                    kind: "element",
                    tag: "small",
                    style: [decl("fontSize", length(10, "px"), evidence(10, 10))],
                    props: {},
                    children: [
                      {
                        kind: "element",
                        tag: "sup",
                        style: [
                          decl("fontSize", length(0.75, "em"), evidence(7.5, 7.5)),
                          decl("lineHeight", length(0, "px")),
                        ],
                        props: {},
                        children: [
                          {
                            kind: "element",
                            tag: "span",
                            style: [
                              decl("fontSize", length(0.65, "em"), evidence(4.875, 6)),
                              decl("lineHeight", { kind: "number", value: 1 }),
                              decl("letterSpacing", length(0.5, "em")),
                            ],
                            props: {},
                            children: [text],
                          },
                        ],
                      },
                    ],
                  },
                ],
              },
            ],
          },
        },
      ],
    };
    const chrome = {
      viewport: { width: 1440, height: 900 },
      elements: [
        { index: 0, tag: "html", xpath: "/html[1]", rendered: true, text: {} },
        {
          index: 1,
          tag: "body",
          xpath: "/html[1]/body[1]",
          rendered: true,
          text: {},
          computed: {},
        },
        {
          index: 2,
          tag: "div",
          xpath: "/html[1]/body[1]/div[1]",
          rendered: true,
          text: {},
          computed: { fontSize: "16px" },
        },
        {
          index: 3,
          tag: "small",
          xpath: "/html[1]/body[1]/div[1]/small[1]",
          rendered: true,
          text: {},
          computed: { fontSize: "10px" },
        },
        {
          index: 4,
          tag: "sup",
          xpath: "/html[1]/body[1]/div[1]/small[1]/sup[1]",
          rendered: true,
          text: {},
          computed: { fontSize: "7.5px", lineHeight: "0px" },
        },
        {
          index: 5,
          tag: "span",
          xpath: "/html[1]/body[1]/div[1]/small[1]/sup[1]/span[1]",
          rendered: true,
          text: { own: "x", inner: "x" },
          computed: { fontSize: "6px", lineHeight: "6px", letterSpacing: "2.4375px" },
        },
      ],
    };
    writeFileSync(modelPath, JSON.stringify(model));
    writeFileSync(chromePath, JSON.stringify(chrome));
    const script = resolve(import.meta.dirname, "audit-chrome-oracle.mts");
    const result = spawnSync(
      process.execPath,
      [
        script,
        "--model",
        modelPath,
        "--component",
        "test#Root",
        "--chrome",
        chromePath,
        "--out",
        outPath,
        "--fail-on-wrong",
      ],
      { encoding: "utf8" },
    );
    assert.equal(result.status, 0, result.stderr);
    const report = JSON.parse(readFileSync(outPath, "utf8"));
    assert.equal(report.counts.wrong, 0, JSON.stringify(report.rows));
    const rows = new Map(
      report.rows
        .filter((row: Record<string, unknown>) => row.tag === "span")
        .map((row: Record<string, unknown>) => [row.property, row.comparedValue]),
    );
    assert.equal(rows.get("fontSize"), "6px");
    assert.equal(rows.get("lineHeight"), "6px");
    assert.equal(rows.get("letterSpacing"), "2.4375px");
  } finally {
    rmSync(stage, { recursive: true, force: true });
  }
});
