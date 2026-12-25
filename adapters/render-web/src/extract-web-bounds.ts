#!/usr/bin/env node
// Extracts web reference bounds by data-dui-node id from an HTML page produced by render-model.js.
import fs from "node:fs";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { ChromeCdp } from "./chrome.js";

function option(name: string): string | undefined {
  const index = process.argv.indexOf(name);
  return index >= 0 ? process.argv[index + 1] : undefined;
}
const htmlPath = option("--html");
if (!htmlPath) throw new Error("expected --html PAGE.html");
const width = Number(option("--width") ?? 390);
const height = Number(option("--height") ?? 844);
const out = resolve(option("--out") ?? "web-bounds.json");
const colorScheme = option("--color-scheme") === "dark" ? "dark" : "light";
const cdp = await ChromeCdp.launch();
try {
  const page = await cdp.page(width, height, colorScheme);
  await cdp.navigate(page, pathToFileURL(resolve(htmlPath)).href);
  await cdp.evaluate(
    page,
    "new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(() => resolve(true))))",
    true,
  );
  const boxes = await cdp.evaluate(
    page,
    `Array.from(document.querySelectorAll('[data-dui-node]')).map((element) => {
    const rect = element.getBoundingClientRect();
    return { id: element.getAttribute('data-dui-node'), x: rect.x, y: rect.y, width: rect.width, height: rect.height };
  })`,
    false,
  );
  if (!Array.isArray(boxes)) throw new Error("expected an array of web bounds");
  fs.mkdirSync(resolve(out, ".."), { recursive: true });
  fs.writeFileSync(out, JSON.stringify(boxes, null, 2) + "\n");
  await cdp.closePage(page);
  console.log(JSON.stringify({ output: out, count: boxes.length }));
} finally {
  await cdp.close();
}
