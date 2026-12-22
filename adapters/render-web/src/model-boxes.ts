// Draws many models in one Chrome and writes the boxes of each.
// node dist/model-boxes.js LIST, where each line of LIST is MODEL<TAB>OUT<TAB>WIDTH<TAB>HEIGHT.
// With --pictures OUT is a PNG file and gets the picture of the page instead.
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { adapterRoot, type Json } from "./cells.js";
import { ChromeCdp } from "./chrome.js";
import { pageHtml, resolvedRenderColorScheme, SETTLE_STYLE_ANIMATIONS } from "./render-page.js";

const PAGES = 10;

// The browser's own table spacing is not part of a model without it; what a model does set
// still wins. The parts of a drawing are not boxes.
const NEUTRAL = `{
  const sheet = document.createElement("style");
  sheet.textContent = ":where(table) { border-spacing: 0 } :where(td, th) { padding: 0 }";
  document.head.prepend(sheet);
}`;

const BOXES = `[...document.querySelectorAll("[data-dui-node]")].filter(
  (element) => element.localName === "svg" || !element.closest("svg")
).map((element) => {
  const rect = element.getBoundingClientRect();
  return {
    id: element.getAttribute("data-dui-node"),
    x: rect.x, y: rect.y, width: rect.width, height: rect.height,
    display: getComputedStyle(element).display,
    unresolved: element.getAttribute("data-dui-unresolved") || "",
    placeholder: element.classList.contains("dui-placeholder"),
  };
})`;

const list = process.argv[2];
const pictures = process.argv.includes("--pictures");
if (!list) throw new Error("usage: model-boxes LIST");
const entries = readFileSync(list, "utf8").split("\n").filter(Boolean).map((line) => line.split("\t"));
const browserJs = readFileSync(resolve(adapterRoot, "dist/browser.js"), "utf8");
const scratch = mkdtempSync(join(tmpdir(), "dui-model-boxes-"));
const cdp = await ChromeCdp.launch();
let next = 0;

async function worker(index: number): Promise<void> {
  while (next < entries.length) {
    const [model, out, width, height] = entries[next++];
    try {
      const json = JSON.parse(readFileSync(model, "utf8")) as Json;
      const input = {
        component: "",
        slots: {},
        unresolvedLabels: true,
        assetBaseUrl: pathToFileURL(`${dirname(resolve(model))}/`).href,
      };
      const page = await cdp.page(Number(width), Number(height), resolvedRenderColorScheme(json, input));
      const html = join(scratch, `${index}.html`);
      writeFileSync(html, pageHtml(json, input, browserJs, false));
      await cdp.navigate(page, pathToFileURL(html).href);
      await cdp.evaluate(page, "window.__duiRenderSettled ?? Promise.resolve(true)", true);
      await cdp.evaluate(page, SETTLE_STYLE_ANIMATIONS, true);
      await cdp.evaluate(page, NEUTRAL);
      if (pictures) writeFileSync(out, await cdp.screenshot(page));
      else writeFileSync(out, `${JSON.stringify(await cdp.evaluate(page, BOXES))}\n`);
      await cdp.closePage(page);
    } catch (error) {
      if (pictures) console.error(`${model}: ${String(error)}`);
      else writeFileSync(out, `${JSON.stringify({ error: String(error) })}\n`);
    }
  }
}

try {
  await Promise.all(Array.from({ length: PAGES }, (_, index) => worker(index)));
} finally {
  await cdp.close();
  rmSync(scratch, { recursive: true, force: true });
}
