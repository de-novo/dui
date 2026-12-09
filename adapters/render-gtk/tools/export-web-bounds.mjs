#!/usr/bin/env node
// Opt-in renderer-consistency helper. It launches the web reference renderer in
// Chromium only when this diagnostic is explicitly run; it is never on dui's default path.
import fs from "node:fs";
import path from "node:path";
import { pathToFileURL, fileURLToPath } from "node:url";
import { ChromeCdp } from "../../render-web/dist/chrome.js";
import { pageHtml, resolvedRenderColorScheme } from "../../render-web/dist/render-page.js";

const here = path.dirname(fileURLToPath(import.meta.url));
const webRoot = path.resolve(here, "../../render-web");
const [modelPath, widthArg, heightArg, colorScheme, outPath] = process.argv.slice(2);
if (!modelPath || !widthArg || !heightArg || !outPath) {
  console.error("usage: node export-web-bounds.mjs MODEL.json WIDTH HEIGHT COLOR_SCHEME OUT.json");
  process.exit(2);
}
const model = JSON.parse(fs.readFileSync(modelPath, "utf8"));
const width = Number(widthArg);
const height = Number(heightArg);
const browserJs = fs.readFileSync(path.join(webRoot, "dist/browser.js"), "utf8");
const input = {
  component: model.components?.[0]?.id ?? "",
  slots: {},
  ...(colorScheme ? { colorScheme } : {}),
  unresolvedLabels: true,
};
const html = pageHtml(model, input, browserJs, false);
const htmlPath = `${outPath}.html`;
fs.mkdirSync(path.dirname(outPath), { recursive: true });
fs.writeFileSync(htmlPath, html);
const cdp = await ChromeCdp.launch();
try {
  const page = await cdp.page(width, height, resolvedRenderColorScheme(model, input));
  await cdp.navigate(page, pathToFileURL(htmlPath).href);
  await cdp.evaluate(
    page,
    "new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(() => resolve(true))))",
    true,
  );
  const boxes = await cdp.evaluate(
    page,
    `Array.from(document.querySelectorAll('[data-dui-node]')).map((el) => {
      const r = el.getBoundingClientRect();
      return { id: el.getAttribute('data-dui-node'), x: r.x, y: r.y, width: r.width, height: r.height };
    })`,
    true,
  );
  fs.writeFileSync(outPath, `${JSON.stringify(boxes, null, 2)}\n`);
  console.log(JSON.stringify({ output: outPath, count: boxes.length, renderer: "web" }));
  await cdp.closePage(page);
} finally {
  await cdp.close();
}
