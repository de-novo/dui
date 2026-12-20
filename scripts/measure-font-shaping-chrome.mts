#!/usr/bin/env node
// Measure the font-shaping fixture cases in Chrome as the committed reference
// oracle of issue #1583. The fixtures are synthetic generated fonts; every case
// measures a DOM range width at the fixture font size with exact feature and
// variation inputs.
// Usage:
//   node scripts/measure-font-shaping-chrome.mts --cases crates/dui/tests/fixtures/font-shaping/cases.json --out crates/dui/tests/fixtures/font-shaping/reference-chrome.json
// The Chrome binary comes from DUI_CHROMIUM or the standard lookup; the binary
// used is recorded into the output for honest provenance.
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { findChrome, withChromiumPage } from "./chromium-page.mts";

type Args = Record<string, string>;

function args(argv: string[]): Args {
  const out: Args = {};
  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    if (arg.startsWith("--")) out[arg.slice(2)] = argv[++index];
  }
  return out;
}

async function main(): Promise<void> {
  const options = args(process.argv.slice(2));
  if (!options.cases || !options.out) {
    console.error(
      "usage: node scripts/measure-font-shaping-chrome.mts --cases cases.json --out reference.json",
    );
    process.exit(2);
  }
  const casesPath = resolve(options.cases);
  const fixtureDir = dirname(casesPath);
  const definition = JSON.parse(readFileSync(casesPath, "utf8")) as {
    fontSize: number;
    fonts: Record<string, { family: string; file: string }>;
    cases: {
      id: string;
      font: string;
      text: string;
      fontFeatureSettings?: string;
      fontVariationSettings?: string;
      fontVariantNumeric?: string;
      fontVariantLigatures?: string;
      fontWeight?: number;
    }[];
  };
  const faceBlocks = Object.values(definition.fonts)
    .map((font) => {
      const url = pathToFileURL(join(fixtureDir, font.file)).href;
      return `@font-face { font-family: "${font.family}"; src: url("${url}") format("truetype"); font-weight: 100 900; }`;
    })
    .join("\n");
  const pageDir = mkdtempSync(join(tmpdir(), "dui-font-shaping-"));
  const pagePath = join(pageDir, "measure.html");
  writeFileSync(
    pagePath,
    `<!doctype html><html><head><meta charset="utf-8"><style>${faceBlocks}</style></head><body></body></html>`,
  );
  const chromeBinary = findChrome();
  try {
    const result = await withChromiumPage(async ({ call }) => {
      await call("Page.navigate", { url: pathToFileURL(pagePath).href });
      await new Promise((resolve) => setTimeout(resolve, 1200));
      const expression = `(async () => {
        const definition = ${JSON.stringify(definition)};
        const size = definition.fontSize;
        for (const font of Object.values(definition.fonts)) {
          await document.fonts.load(size + 'px "' + font.family + '"', "0fi");
        }
        await document.fonts.ready;
        const out = {};
        for (const item of definition.cases) {
          const font = definition.fonts[item.font];
          const host = document.createElement("div");
          host.style.position = "absolute";
          host.style.left = "-10000px";
          host.style.top = "0px";
          host.style.margin = "0";
          host.style.padding = "0";
          host.style.border = "0";
          const span = document.createElement("span");
          span.textContent = item.text;
          span.style.fontFamily = '"' + font.family + '"';
          span.style.fontSize = size + "px";
          span.style.whiteSpace = "pre";
          if (item.fontWeight) span.style.fontWeight = String(item.fontWeight);
          if (item.fontFeatureSettings) span.style.fontFeatureSettings = item.fontFeatureSettings;
          if (item.fontVariationSettings) span.style.fontVariationSettings = item.fontVariationSettings;
          if (item.fontVariantNumeric) span.style.fontVariantNumeric = item.fontVariantNumeric;
          if (item.fontVariantLigatures) span.style.fontVariantLigatures = item.fontVariantLigatures;
          host.appendChild(span);
          document.body.appendChild(host);
          const range = document.createRange();
          range.selectNodeContents(span);
          const rect = range.getBoundingClientRect();
          out[item.id] = {
            width: rect.width,
            fontFamily: span.style.fontFamily,
            fontFeatureSettings: span.style.fontFeatureSettings || "",
            fontVariationSettings: span.style.fontVariationSettings || "",
            fontWeight: span.style.fontWeight || "",
          };
          host.remove();
        }
        return out;
      })()`;
      const response = (await call("Runtime.evaluate", {
        expression,
        awaitPromise: true,
        returnByValue: true,
      })) as { result?: { value?: unknown } };
      return response.result?.value;
    });
    if (!result || typeof result !== "object") {
      throw new Error("Chrome measurement returned no object");
    }
    writeFileSync(
      resolve(options.out),
      JSON.stringify(
        {
          comment:
            "Chrome reference widths for the font-shaping fixture cases of issue #1583. Regenerate with scripts/measure-font-shaping-chrome.mts; the binary and date are recorded for provenance.",
          measuredWith: chromeBinary,
          measuredAt: new Date().toISOString().slice(0, 10),
          fontSize: definition.fontSize,
          widths: result,
        },
        null,
        2,
      ) + "\n",
    );
  } finally {
    rmSync(pageDir, { recursive: true, force: true });
  }
}

await main();
