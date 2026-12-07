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
