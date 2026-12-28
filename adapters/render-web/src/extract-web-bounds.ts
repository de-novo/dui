// Host binding for the opt-in Rust platform-bounds diagnostic. Both pageHtml
// and ChromeCdp are Node APIs. Only the page can read DOM client rectangles.
import { readFileSync, writeFileSync } from "node:fs";
import { pathToFileURL } from "node:url";
import { ChromeCdp } from "./chrome.js";
import { pageHtml, resolvedRenderColorScheme } from "./render-page.js";
import type { Json } from "./cells.js";

const request: {
  page: string;
  width: number;
  height: number;
  scheme: "dark" | "light";
  render?: { model: Json; input: Json; browserJs: string };
} = JSON.parse(readFileSync(0, "utf8"));
const { page, width, height, render } = request;
if (render) writeFileSync(page, pageHtml(render.model, render.input, render.browserJs, false));

const cdp = await ChromeCdp.launch();
try {
  const scheme = render ? resolvedRenderColorScheme(render.model, render.input) : request.scheme;
  const target = await cdp.page(width, height, scheme);
  await cdp.navigate(target, pathToFileURL(page).href);
  await cdp.evaluate(
    target,
    "new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(() => resolve(true))))",
    true,
  );
  const boxes = await cdp.evaluate(
    target,
    `Array.from(document.querySelectorAll("[data-dui-node]"), element => {
      const { x, y, width, height } = element.getBoundingClientRect();
      return { id: element.getAttribute("data-dui-node"), x, y, width, height };
    })`,
  );
  process.stdout.write(JSON.stringify(boxes));
  await cdp.closePage(target);
} finally {
  await cdp.close();
}
