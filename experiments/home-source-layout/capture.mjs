import { readFile, writeFile } from "node:fs/promises";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { chromium } from "playwright-core";
import { paintProjection } from "./paint.mjs";

// Layout and text measurement have finished before the verification browser launches.
const [modelFile, siteDirectory, ...modes] = process.argv.slice(2);
const model = JSON.parse(await readFile(modelFile));
const { width, height } = model;
const site = pathToFileURL(resolve(siteDirectory, "index.html")).href;
const browser = await chromium.launch({
  executablePath: "/usr/bin/google-chrome",
  args: ["--no-sandbox"],
});
try {
  const page = await browser.newPage({
    viewport: { width, height },
    deviceScaleFactor: 1,
    reducedMotion: "reduce",
  });
  await page.route("**/*", (route) => {
    const url = new URL(route.request().url());
    return url.protocol === "file:" && route.request().resourceType() !== "script"
      ? route.continue()
      : route.abort();
  });
  await page.goto(site);
  await page.evaluate(async () => {
    await document.fonts.ready;
    for (const image of document.images) image.loading = "eager";
    await Promise.all([...document.images].map((image) => image.decode().catch(() => {})));
  });
  const oracle = await page.evaluate(() => {
    const items = {};
    function visit(el, id) {
      const r = el.getBoundingClientRect();
      const display = getComputedStyle(el).display;
      items[id] = {
        box: [r.x, r.y, r.width, r.height],
        display,
        tag: el.localName,
        classes: el.className,
        columns: getComputedStyle(el).gridTemplateColumns,
        visible:
          r.width > 0 &&
          r.height > 0 &&
          r.right > 0 &&
          r.bottom > 0 &&
          r.x < innerWidth &&
          r.y < innerHeight &&
          getComputedStyle(el).visibility === "visible",
      };
      [...el.children].forEach((child, i) => visit(child, id + "/" + i));
    }
    visit(document.body, "body");
    return items;
  });
  await writeFile("oracle.json", JSON.stringify(oracle));
  await page.screenshot({ path: "reference.png" });
  const results = {};
  for (const mode of modes) {
    const boxes = JSON.parse(await readFile(mode + ".json"));
    const projection = await browser.newPage({ viewport: { width, height }, deviceScaleFactor: 1 });
    // An empty file-origin document provides local asset access. No page stylesheet is loaded.
    await projection.goto(pathToFileURL(resolve("blank.html")).href);
    await projection.evaluate(paintProjection, { model, boxes, site });
    await projection.screenshot({ path: mode + ".png" });
    await projection.close();
    const metrics = {};
    for (const [group, filter] of Object.entries({
      viewport: (_, o) => o.visible,
      grid: (_, o) => o.display === "grid" && o.box[2] > 0,
      hero: (id) => id === "body/1/0",
    })) {
      const sample = Object.entries(oracle).filter(([id, o]) => filter(id, o));
      const errors = sample.flatMap(([id, o]) =>
        boxes[id] ? [Math.max(...o.box.map((v, i) => Math.abs(v - boxes[id][i])))] : [],
      );
      metrics[group] = {
        total: sample.length,
        measured: errors.length,
        within1: errors.filter((e) => e <= 1).length,
        maxError: Math.max(0, ...errors),
      };
    }
    results[mode] = metrics;
  }
  await writeFile(
    "geometry.json",
    JSON.stringify({ width, height, chrome: browser.version(), results }, null, 2),
  );
} finally {
  await browser.close();
}
