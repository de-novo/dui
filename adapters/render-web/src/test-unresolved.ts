import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { adapterRoot, type Json } from "./cells.js";
import { ChromeCdp } from "./chrome.js";

function jsonScript(value: unknown): string {
  return JSON.stringify(value).replaceAll("<", "\\u003c");
}

const location = { file: "src/Test.tsx", line: 1, column: 1, start: 0, end: 1 };
const declaration = (property: string, value: Json) => ({
  property,
  value,
  from: { syntax: "inline", text: `${property}: fixture`, location },
});
const model = {
  schemaVersion: 1,
  extractor: { name: "render-web-test", version: "0" },
  files: [
    {
      path: "src/Test.tsx",
      language: "typescript",
      sha256: "0".repeat(64),
    },
  ],
  components: [
    {
      id: "root",
      name: "root",
      location,
      root: {
        kind: "element",
        id: "target",
        tag: "div",
        style: [
          declaration("width", {
            kind: "unresolved",
            text: "var(--width)",
            reason: "Cannot prove the winning built CSS cascade",
            refinement: { kind: "length", value: 173, unit: "px" },
          }),
          declaration("height", {
            kind: "unresolved",
            text: "var(--height)",
            reason: "Unsupported value",
          }),
        ],
        unresolvedStyle: [
          {
            syntax: "stylesheet",
            text: "@container (width > 10px)",
            reason: "Unsupported at-rule",
            location,
          },
        ],
        children: [
          {
            kind: "text",
            id: "content",
            parts: [{ kind: "literal", value: "content remains visible" }],
            location,
          },
        ],
        location,
      },
    },
  ],
};

async function main(): Promise<void> {
  const browserJs = readFileSync(resolve(adapterRoot, "dist/browser.js"), "utf8");
  const html = `<!doctype html><html><head><meta charset="utf-8"></head><body><div id="dui-target"></div>
<script type="application/json" id="dui-model">${jsonScript(model)}</script>
<script type="application/json" id="dui-input">{}</script>
<script>${browserJs}</script></body></html>`;
  const scratch = mkdtempSync(join(tmpdir(), "dui-render-web-unresolved-"));
  const cdp = await ChromeCdp.launch();
  try {
    const page = await cdp.page(390, 844);
    const htmlPath = join(scratch, "index.html");
    writeFileSync(htmlPath, html);
    await cdp.navigate(page, pathToFileURL(htmlPath).href);
    const ready = await cdp.evaluate(page, "window.__duiRenderReady === true");
    assert.equal(ready, true);
    const result = (await cdp.evaluate(
      page,
      `(() => {
        const target = document.querySelector('[data-dui-node="target"]');
        if (!(target instanceof HTMLElement)) return { missingTarget: true };
        const label = target.querySelector(':scope > .dui-unresolved-label');
        const textNode = target.firstChild;
        let overlaps = true;
        if (label && textNode) {
          const range = document.createRange();
          range.selectNode(textNode);
          const content = range.getBoundingClientRect();
          const badge = label.getBoundingClientRect();
          overlaps = badge.left < content.right && badge.right > content.left &&
            badge.top < content.bottom && badge.bottom > content.top;
        }
        return {
          missingTarget: false,
          inlineWidth: target.style.width,
          computedWidth: getComputedStyle(target).width,
          labelExists: label instanceof HTMLElement,
          labelHidden: label instanceof HTMLElement ? label.hidden : true,
          labelText: label?.textContent ?? '',
          labelFontSize: label ? Number.parseFloat(getComputedStyle(label).fontSize) : 99,
          overlaps,
        };
      })()`,
    )) as Json;
    assert.equal(result.missingTarget, false);
    assert.equal(result.inlineWidth, "", "the width refinement must not be painted inline");
    assert.notEqual(
      result.computedWidth,
      "173px",
      "the width refinement must not affect layout",
    );
    assert.equal(result.labelExists, true);
    assert.equal(result.labelHidden, false);
    assert.match(String(result.labelText), /unresolved style/);
    assert.match(String(result.labelText), /width/);
    assert.match(String(result.labelText), /height/);
    assert.match(String(result.labelText), /1 unmapped/);
    assert.ok(result.labelFontSize <= 10, `label font size ${result.labelFontSize} is not small`);
    assert.equal(result.overlaps, false, "the label must not cover the node content");
    await cdp.closePage(page);
  } finally {
    await cdp.close();
    rmSync(scratch, { recursive: true, force: true });
  }
  console.log(JSON.stringify({ ok: true, test: "unresolved placeholders" }));
}

await main();
