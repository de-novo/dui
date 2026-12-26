// Use the same compiled sheet in Chrome and the cascade integration test.
// Only the expanded model is submitted to the renderers.
import fs from "node:fs";
import { createHash } from "node:crypto";
import assert from "node:assert/strict";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { ChromeCdp } from "../../../adapters/render-web/src/chrome.ts";
const out = resolve(process.argv[2]);
const data = fs
  .readFileSync(join(out, "cascade.log"), "utf8")
  .split("typography-pictures ")[1];
const parsed = JSON.parse(data.split("\n")[0]);
const table = fs
  .readFileSync("crates/dui-expand/tests/cascade/typography.tsv", "utf8")
  .trimEnd()
  .split("\n")
  .filter((s) => !s.startsWith("#"))
  .map((s) => s.split("\t"));
assert.equal(Object.keys(parsed).length, 3 * table.length);
const models = join(out, "models");
fs.mkdirSync(models);
const fixture = JSON.parse(
  fs.readFileSync(
    "adapters/render-web/fixtures/pictures/style.hyphenation.json",
  ),
).models["style.hyphenationLimits--auto"];
for (const [id, lang, , text] of table) {
  for (const phase of ["before", "after", "wrong"]) {
    const key = id + "-" + phase;
    const model = structuredClone(fixture),
      el = model.components[0].root.children[0];
    model.files.push({
      path: "styles/app.css",
      language: "css",
      sha256: createHash("sha256").update(parsed[key].css).digest("hex"),
    });
    el.props.lang.value = lang;
    el.children[0].parts[0].value = text.replaceAll("\\n", "\n");
    el.style = [
      ...el.style.filter((d) => d.property === "background"),
      ...parsed[key].style,
    ];
    fs.writeFileSync(join(models, key + ".json"), JSON.stringify(model));
  }
}
// Use a fresh page for each phase. With Chrome 161 a reused page can
// retain a previous punctuation advance even across navigations.
const browser = await ChromeCdp.launch();
try {
  for (const [w, h] of [
    [390, 844],
    [1440, 920],
  ]) {
    const folder = join(out, "source-" + w);
    fs.mkdirSync(folder);
    const states = {};
    for (const [id, lang, , text, , property] of table) {
      for (const phase of ["before", "after", "omitted", "wrong"]) {
        const key = id + "-" + phase,
          { css } = parsed[phase === "omitted" ? id + "-before" : key];
        const html = join(folder, key + ".html");
        const content = text
          .replaceAll("\\n", "\n")
          .replaceAll("&", "&amp;")
          .replaceAll("<", "&lt;");
        fs.writeFileSync(
          html,
          '<!doctype html><meta charset="utf-8"><style>body{margin:0;background:white;color:#111;font-size:20px} .target{background:#eee}</style>' +
            "<style>" +
            css +
            '</style><div class="target" lang="' +
            lang +
            '">' +
            content +
            "</div>",
        );
        const page = await browser.page(w, h);
        await browser.navigate(page, pathToFileURL(html).href);
        states[key] = await browser.evaluate(
          page,
          "(" +
            (async (property) => {
              const el = document.querySelector(".target");
              await document.fonts.ready;
              await new Promise((done) =>
                requestAnimationFrame(() => requestAnimationFrame(done)),
              );
              const range = document.createRange();
              range.selectNodeContents(el);
              return {
                dpr: devicePixelRatio,
                computed: getComputedStyle(el).getPropertyValue(property),
                height: el.offsetHeight,
                lines: range.getClientRects().length,
              };
            }).toString() +
            ")(" +
            JSON.stringify(property) +
            ")",
          true,
        );
        assert.equal(states[key].dpr, 1);
        assert.ok(states[key].computed, key);
        fs.writeFileSync(
          join(folder, key + ".png"),
          await browser.screenshot(page),
        );
        await browser.closePage(page);
      }
      assert.deepEqual(
        fs.readFileSync(join(folder, id + "-before.png")),
        fs.readFileSync(join(folder, id + "-omitted.png")),
        id,
      );
    }
    fs.writeFileSync(join(folder, "metrics.json"), JSON.stringify(states));
  }
} finally {
  await browser.close();
}
