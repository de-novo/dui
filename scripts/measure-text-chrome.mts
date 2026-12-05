#!/usr/bin/env node
// Measure text runs in Chrome as an explicit verification oracle.
// Usage:
//   node scripts/measure-text-chrome.mts --cases cases.json --out measurements.json
// Each case has text, fontFamily, fontSize, fontWeight, fontStyle, letterSpacing,
// lineHeight, and whiteSpace. Widths use DOM ranges; canvas widths are included as a
// second browser text-path reading. Line-box heights use a one-line block.
import { readFileSync, writeFileSync } from "node:fs";
import { withChromiumPage } from "./chromium-page.mts";

type TextCase = {
  id?: string;
  text: string;
  fontFamily: string;
  fontSize: number;
  fontWeight: number;
  fontStyle?: string;
  letterSpacing?: number;
  lineHeight?: number | "normal";
  whiteSpace?: string;
};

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
      "usage: node scripts/measure-text-chrome.mts --cases cases.json --out measurements.json",
    );
    process.exit(2);
  }
  const cases = JSON.parse(readFileSync(options.cases, "utf8")) as TextCase[];
  const measurements = await withChromiumPage(async ({ call }) => {
    const expression = `(() => {
      const cases = ${JSON.stringify(cases)};
      const canvas = document.createElement("canvas");
      const context = canvas.getContext("2d");
      const results = [];
      for (const item of cases) {
        const fontSize = Number(item.fontSize);
        const fontWeight = String(item.fontWeight ?? 400);
        const fontStyle = item.fontStyle || "normal";
        const letterSpacing = Number(item.letterSpacing ?? 0);
        const lineHeight = item.lineHeight ?? "normal";
        const fontParts = [fontStyle === "normal" ? "" : fontStyle, fontWeight, fontSize + "px", item.fontFamily]
          .filter(Boolean)
          .join(" ");
        const host = document.createElement("div");
        host.style.position = "absolute";
        host.style.left = "-10000px";
        host.style.top = "0px";
        host.style.margin = "0";
        host.style.padding = "0";
        host.style.border = "0";
        const span = document.createElement("span");
        span.textContent = item.text;
        span.style.fontFamily = item.fontFamily;
        span.style.fontSize = fontSize + "px";
        span.style.fontWeight = fontWeight;
        span.style.fontStyle = fontStyle;
        span.style.letterSpacing = letterSpacing === 0 ? "normal" : letterSpacing + "px";
        span.style.whiteSpace = "pre";
        host.appendChild(span);
        document.body.appendChild(host);
        const range = document.createRange();
        range.selectNodeContents(span);
        const rangeRect = range.getBoundingClientRect();
        const spanRect = span.getBoundingClientRect();
        const lineHost = document.createElement("div");
        lineHost.textContent = item.text;
        lineHost.style.fontFamily = item.fontFamily;
        lineHost.style.fontSize = fontSize + "px";
        lineHost.style.fontWeight = fontWeight;
        lineHost.style.fontStyle = fontStyle;
        lineHost.style.letterSpacing = span.style.letterSpacing;
        lineHost.style.whiteSpace = "pre";
        lineHost.style.lineHeight = lineHeight === "normal" ? "normal" : Number(lineHeight) + "px";
        lineHost.style.width = "max-content";
        lineHost.style.margin = "0";
        lineHost.style.padding = "0";
        lineHost.style.border = "0";
        host.appendChild(lineHost);
        const lineRect = lineHost.getBoundingClientRect();
        let canvasWidth = null;
        if (context) {
          context.font = fontParts;
          if ("letterSpacing" in context) context.letterSpacing = letterSpacing + "px";
          canvasWidth = context.measureText(item.text).width;
        }
        results.push({
          id: item.id,
          text: item.text,
          width: rangeRect.width,
          spanWidth: spanRect.width,
          canvasWidth,
          computedFontFamily: getComputedStyle(span).fontFamily,
          lineBoxHeight: lineRect.height,
          rangeRect: { x: rangeRect.x, y: rangeRect.y, width: rangeRect.width, height: rangeRect.height },
          spanRect: { x: spanRect.x, y: spanRect.y, width: spanRect.width, height: spanRect.height },
        });
        host.remove();
      }
      return results;
    })()`;
    const result = await call("Runtime.evaluate", {
      expression,
      returnByValue: true,
      awaitPromise: true,
    });
    if (result.exceptionDetails) throw new Error(JSON.stringify(result.exceptionDetails));
    return (result.result as { value: unknown }).value;
  });
  writeFileSync(options.out, JSON.stringify(measurements, null, 2) + "\n");
}

main().catch((error) => {
  console.error(error instanceof Error ? error.message : String(error));
  process.exit(1);
});
