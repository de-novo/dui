import assert from "node:assert/strict";
import { type Json } from "../cells.js";
import { ChromeCdp } from "../chrome.js";
import { location, declaration, text, openModel } from "./kit.js";

export async function visibilityTests(cdp: ChromeCdp, scratch: string) {
  const visibilityModel: Json = {
    schemaVersion: 1,
    extractor: { name: "render-web-test", version: "0" },
    files: [{ path: "src/Test.tsx", language: "typescript", sha256: "0".repeat(64) }],
    components: [
      {
        id: "root",
        name: "root",
        location,
        root: {
          kind: "element",
          id: "vis-root",
          tag: "main",
          children: [
            {
              kind: "element",
              id: "vis-hidden",
              tag: "div",
              style: [
                declaration("width", { kind: "length", value: 120, unit: "px" }),
                declaration("height", { kind: "length", value: 40, unit: "px" }),
                declaration("background", { kind: "color", value: "#ff0000" }),
                declaration("visibility", { kind: "keyword", value: "hidden" }),
              ],
              children: [
                {
                  kind: "element",
                  id: "vis-child-visible",
                  tag: "span",
                  style: [declaration("visibility", { kind: "keyword", value: "visible" })],
                  children: [text("vis-child-text", "visible child")],
                  location,
                },
              ],
              location,
            },
            {
              kind: "element",
              id: "vis-unresolved",
              tag: "div",
              style: [
                declaration("width", { kind: "length", value: 80, unit: "px" }),
                declaration("height", { kind: "length", value: 24, unit: "px" }),
                declaration("visibility", {
                  kind: "unresolved",
                  text: "var(--vis)",
                  reason: "Cannot prove visibility",
                }),
              ],
              children: [text("vis-unresolved-text", "uncertain")],
              location,
            },
            {
              kind: "element",
              id: "tab-sized-code",
              tag: "pre",
              style: [declaration("tabSize", { kind: "number", value: 4 })],
              children: [text("tab-text", "\tindented")],
              location,
            },
          ],
          location,
        },
      },
    ],
  };
  const visPage = await openModel(cdp, scratch, "visibility-model", visibilityModel, {
    component: "root",
    unresolvedLabels: false,
  });
  const visCheck = (await cdp.evaluate(
    visPage.page,
    `(() => {
        const hidden = document.querySelector('[data-dui-node="vis-hidden"]');
        const child = document.querySelector('[data-dui-node="vis-child-visible"]');
        const unres = document.querySelector('[data-dui-node="vis-unresolved"]');
        const pre = document.querySelector('[data-dui-node="tab-sized-code"]');
        const hiddenRect = hidden.getBoundingClientRect();
        return {
          hiddenWidth: hiddenRect.width,
          hiddenHeight: hiddenRect.height,
          hiddenVisibility: getComputedStyle(hidden).visibility,
          childVisibility: getComputedStyle(child).visibility,
          unresClass: unres.className,
          unresDataset: unres.dataset.duiUnresolved ?? '',
          tabSize: getComputedStyle(pre).tabSize,
        };
      })()`,
  )) as Json;
  assert.equal(visCheck.hiddenWidth, 120);
  assert.equal(visCheck.hiddenHeight, 40);
  assert.equal(visCheck.hiddenVisibility, "hidden");
  assert.equal(visCheck.childVisibility, "visible");
  assert.match(String(visCheck.unresClass), /dui-unresolved/);
  assert.match(String(visCheck.unresDataset), /visibility/);
  assert.equal(visCheck.tabSize, "4");
  await cdp.closePage(visPage.page);
}
