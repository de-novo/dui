#!/usr/bin/env node
// Opt-in renderer-consistency helper. It launches Chromium only when this diagnostic
// is explicitly run; it is never on dui's default map path.
import fs from "node:fs";
import path from "node:path";
import { pathToFileURL, fileURLToPath } from "node:url";
import { ChromeCdp } from "../../render-web/dist/chrome.js";
import { pageHtml, resolvedRenderColorScheme } from "../../render-web/dist/render-page.js";

const here = path.dirname(fileURLToPath(import.meta.url));
const webRoot = path.resolve(here, "../../render-web");
const [modelPath, widthArg, heightArg, colorScheme, boundsPath, pngPath] = process.argv.slice(2);
if (!modelPath || !widthArg || !heightArg || !boundsPath || !pngPath) {
  console.error(
    "usage: node export-web-evidence.mjs MODEL.json WIDTH HEIGHT COLOR_SCHEME BOUNDS.json WEB.png",
  );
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
const htmlPath = `${boundsPath}.html`;
fs.mkdirSync(path.dirname(boundsPath), { recursive: true });
fs.writeFileSync(htmlPath, html);
const cdp = await ChromeCdp.launch();
try {
  const page = await cdp.page(width, height, resolvedRenderColorScheme(model, input));
  await cdp.navigate(page, pathToFileURL(htmlPath).href);
  await cdp.evaluate(
    page,
    "new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(() => setTimeout(() => resolve(true), 500))))",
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
  fs.writeFileSync(boundsPath, `${JSON.stringify(boxes, null, 2)}\n`);
  fs.writeFileSync(pngPath, await cdp.screenshot(page));
  console.log(JSON.stringify({ bounds: boundsPath, png: pngPath, count: boxes.length, renderer: "web" }));
  await cdp.closePage(page);
} finally {
  await cdp.close();
}
