import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { adapterRoot, type Json } from "./cells.js";
import { ChromeCdp } from "./chrome.js";

function option(name: string): string | undefined {
  const index = process.argv.indexOf(name);
  return index >= 0 ? process.argv[index + 1] : undefined;
}

function numberOption(name: string, fallback: number): number {
  const value = Number(option(name));
  return Number.isFinite(value) && value > 0 ? value : fallback;
}

function jsonScript(value: unknown): string {
  return JSON.stringify(value).replaceAll("<", "\\u003c");
}

function pageHtml(model: Json, input: Json, browserJs: string, debugUnresolved: boolean): string {
  // Real-screen path: unresolved declarations stay unpainted and carry small in-flow
  // labels. Large overlay banners only render with --debug-unresolved.
  const unresolvedCss = debugUnresolved
    ? '.dui-unresolved{outline:2px dashed #d97706;position:relative;}\n.dui-unresolved::after{content:"unresolved " attr(data-dui-unresolved);position:absolute;left:0;top:0;background:#fff7ed;color:#9a3412;font:10px sans-serif;z-index:2147483647;pointer-events:none;}'
    : "";
  return `<!doctype html><html><head><meta charset="utf-8"><style>
html,body{margin:0;padding:0;background:#ffffff;width:100%;height:100%;}
.dui-overlay>*{grid-area:1/1;}
.dui-placeholder{box-sizing:border-box;border:1px dashed #737373;background:#f5f5f5;color:#404040;font:11px ui-monospace,monospace;padding:1px 4px;}
${unresolvedCss}
</style></head><body><div id="dui-target"></div>
<script type="application/json" id="dui-model">${jsonScript(model)}</script>
<script type="application/json" id="dui-input">${jsonScript(input)}</script>
<script>${browserJs}</script>
</body></html>`;
}

async function main(): Promise<void> {
  const modelPath = option("--model");
  if (!modelPath) throw new Error("expected --model MODEL.json");
  const width = numberOption("--width", 390);
  const height = numberOption("--height", 844);
  const out = resolve(option("--out") ?? resolve(adapterRoot, "out/render-model.png"));
  const htmlOut = option("--html-out") ? resolve(option("--html-out")!) : undefined;
  const component = option("--component") ?? "";
  const slotsPath = option("--slots");
  const slots = slotsPath ? JSON.parse(readFileSync(slotsPath, "utf8")) : {};
  const model = JSON.parse(readFileSync(modelPath, "utf8")) as Json;
  const browserJs = readFileSync(resolve(adapterRoot, "dist/browser.js"), "utf8");
  const debugUnresolved = process.argv.includes("--debug-unresolved");
  const colorScheme = option("--color-scheme") ?? "light";
  const html = pageHtml(model, { component, slots, colorScheme }, browserJs, debugUnresolved);
  mkdirSync(dirname(out), { recursive: true });
  if (htmlOut) {
    mkdirSync(dirname(htmlOut), { recursive: true });
    writeFileSync(htmlOut, html);
  }
  const cdp = await ChromeCdp.launch();
  try {
    const page = await cdp.page(width, height);
    const htmlPath = resolve(out.replace(/\.png$/i, ".html"));
    writeFileSync(htmlPath, html);
    await cdp.navigate(page, pathToFileURL(htmlPath).href);
    await cdp.evaluate(
      page,
      "new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(() => resolve(true))))",
      true,
    );
    writeFileSync(out, await cdp.screenshot(page));
    await cdp.closePage(page);
  } finally {
    await cdp.close();
  }
  console.log(JSON.stringify({ output: out, width, height, renderer: "web" }));
}

await main();
