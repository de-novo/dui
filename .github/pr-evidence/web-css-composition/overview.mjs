// Overview frames are crops of the measured images, including failed comparisons.
import assert from "node:assert/strict";
import fs from "node:fs";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { ChromeCdp } from "../../../adapters/render-web/src/chrome.ts";
import { inputs, phases, picture, sides, sizes } from "./proof.mjs";

const out = resolve(process.argv[2]);
const { rows } = JSON.parse(
  fs.readFileSync(join(out, "comparison.json"), "utf8"),
);
const browser = await ChromeCdp.launch();
const failures = [];
function overview(w, h, phase) {
  const scale = Math.min((w - 48) / 840, (h - 126 - 5 * 36) / 900);
  const images = inputs
    .map((input) => {
      const row = rows.find(
        (r) => r.w === w && r.input === input && r.phase === phase,
      );
      const captures = sides.map((side) => {
        const file = picture(out, w, input, phase, side);
        if (!fs.existsSync(file)) {
          failures.push(file);
          return "<div>Missing capture</div>";
        }
        return '<div><img src="' + pathToFileURL(file).href + '"></div>';
      });
      const count = row?.paired?.rgb ?? "missing";
      return (
        "<section><strong>" +
        input +
        "</strong><span>RGB Δ " +
        count +
        "</span></section>" +
        captures.join("")
      );
    })
    .join("");
  return `<!doctype html><meta charset=utf-8><style>
  body{margin:0 auto;color:#172332;background:#f3f6f9;font:14px Arial,sans-serif;width:${scale * 840 + 16}px}
  header{font-size:18px;font-weight:bold;margin:20px 0 6px}
  main{display:grid;grid-template-columns:repeat(3,1fr);column-gap:8px;text-align:center}
  b{margin:18px 0 4px}
  section{display:flex;align-items:center;justify-content:space-between;grid-column:1/-1;height:36px;font-size:13px}
  span{font:12px monospace}
  div{width:${280 * scale}px;height:${180 * scale}px;overflow:hidden;background:#fff}
  img{display:block;transform-origin:top left;transform:scale(${scale})}
  </style><header>CSS composition · ${phase}</header>
  ${w} × ${h} · RGB Δ counts Web vs GPUI pixels
  <main><b>Source CSS</b><b>Web model</b><b>GPUI model</b>${images}</main>`;
}
try {
  for (const [w, h] of sizes) {
    const page = await browser.page(w, h);
    for (const phase of phases) {
      const stem = join(out, w + "-" + phase);
      fs.writeFileSync(stem + ".html", overview(w, h, phase));
      await browser.navigate(page, pathToFileURL(stem + ".html").href);
      const ready = await browser.evaluate(
        page,
        `(async()=>{
        await Promise.all([...document.images].map(image=>image.decode()));
        await document.fonts.ready;
        await new Promise(done=>requestAnimationFrame(()=>requestAnimationFrame(done)));
        return document.documentElement.scrollWidth<=innerWidth && document.documentElement.scrollHeight<=innerHeight;
      })()`,
        true,
      );
      assert.ok(ready, stem);
      fs.writeFileSync(stem + ".png", await browser.screenshot(page));
    }
    await browser.closePage(page);
    const frames = phases.map(
      (phase) => "file '" + w + "-" + phase + ".png'\nduration 1.6\n",
    );
    fs.writeFileSync(
      join(out, w + ".frames"),
      frames.join("") + "file '" + w + "-restored.png'\n",
    );
  }
} finally {
  await browser.close();
}
assert.deepEqual(failures, []);
