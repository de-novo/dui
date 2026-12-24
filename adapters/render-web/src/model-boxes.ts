// Draws many models in one Chrome and writes the boxes of each.
// node dist/model-boxes.js LIST, where each line of LIST is MODEL<TAB>OUT<TAB>WIDTH<TAB>HEIGHT.
// With --pictures OUT is a PNG file and gets the picture of the page instead, and OUT.json
// the values the page could not draw.
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { adapterRoot, type Json } from "./cells.js";
import { ChromeCdp } from "./chrome.js";
import { pageHtml, resolvedRenderColorScheme, SETTLE_STYLE_ANIMATIONS } from "./render-page.js";

const PAGES = 10;

// Extraction writes the browser's own style of an element into the model, such as the margin
// of a list or the padding of a cell. A model without such a value means the initial value, so
// the browser's value is taken away here; what a model does set still wins. The border of a
// control stays, because Chrome draws a control with another border without its native look.
// The text caret does not blink, so that a slow picture shows it too.
const NEUTRAL_CSS = `
:where(ul, ol, menu, dl, dd, p, h1, h2, h3, h4, h5, h6, pre, blockquote, figure, hr, fieldset),
:where(button, input, textarea, select, legend) { margin: 0; padding: 0 }
:where(button, select, input) { box-sizing: content-box; text-align: inherit }
:where(table) { border-spacing: 0 }
:where(td, th) { padding: 0 }
:where(thead, tbody, tfoot, tr, td, th) { vertical-align: baseline }
:where(th) { font-weight: inherit; text-align: inherit }
:where(:root) { caret-animation: manual }`;
const NEUTRAL = `{
  const sheet = document.createElement("style");
  sheet.textContent = ${JSON.stringify(NEUTRAL_CSS)};
  document.head.prepend(sheet);
}`;

// The model's own motion runs on the clock of the page. It stands at its start instead, which
// is what a renderer without a clock paints.
const HOLD_MOTION = `for (const animation of document.getAnimations()) {
  if (animation instanceof CSSAnimation || animation instanceof CSSTransition) continue;
  animation.pause();
  animation.currentTime = 0;
}`;

// What this renderer or this Chrome cannot draw. Its picture says nothing about the value.
// An inherited value without a declared parent is drawn right by CSS itself.
const UNDRAWN = `window.__duiRenderWeb.unresolvedReasons()
  .filter((reason) => !reason.includes("no proven inherited value"))`;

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
const entries = readFileSync(list, "utf8")
  .split("\n")
  .filter(Boolean)
  .map((line) => line.split("\t"));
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
        // The marks are the renderer's own and never part of the compared picture.
        unresolvedLabels: false,
        nativeColumns: true,
        spacingBetweenLines: true,
        assetBaseUrl: pathToFileURL(`${dirname(resolve(model))}/`).href,
      };
      const page = await cdp.page(
        Number(width),
        Number(height),
        resolvedRenderColorScheme(json, input),
      );
      const html = join(scratch, `${index}.html`);
      writeFileSync(html, pageHtml(json, input, browserJs, false));
      await cdp.navigate(page, pathToFileURL(html).href);
      await cdp.evaluate(page, "window.__duiRenderSettled ?? Promise.resolve(true)", true);
      await cdp.evaluate(page, SETTLE_STYLE_ANIMATIONS, true);
      await cdp.evaluate(page, HOLD_MOTION);
      await cdp.evaluate(page, NEUTRAL);
      if (pictures) {
        writeFileSync(out, await cdp.screenshot(page));
        writeFileSync(`${out}.json`, `${JSON.stringify(await cdp.evaluate(page, UNDRAWN))}\n`);
      } else writeFileSync(out, `${JSON.stringify(await cdp.evaluate(page, BOXES))}\n`);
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
