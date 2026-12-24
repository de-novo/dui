import assert from "node:assert/strict";
import { type Json } from "../cells.js";
import { ChromeCdp } from "../chrome.js";
import { location, declaration, text, openModel } from "./kit.js";

export async function listMarkerFontTests(cdp: ChromeCdp, scratch: string) {
  const listMarkerFont = {
    kind: "resolved",
    family: { kind: "keyword", value: "serif" },
    size: { kind: "length", value: 16, unit: "px" },
    weight: { kind: "keyword", value: "normal" },
    style: { kind: "keyword", value: "normal" },
    letterSpacing: { kind: "keyword", value: "normal" },
    lineHeight: { kind: "keyword", value: "normal" },
    whiteSpace: { kind: "keyword", value: "pre" },
    textTransform: { kind: "keyword", value: "none" },
    variantNumeric: { kind: "keyword", value: "tabular-nums" },
  };
  const listMarker = (content: Json) => ({
    position: { kind: "outside" },
    content,
    font: listMarkerFont,
    location,
  });
  const squareMarker = listMarker({ kind: "text", text: "\u25aa ", counterStyle: "square" });
  const listStyleModel: Json = {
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
          id: "list-root",
          tag: "ul",
          style: [declaration("listStyleType", { kind: "keyword", value: "square" })],
          children: [
            {
              kind: "element",
              id: "list-inherited",
              tag: "li",
              marker: squareMarker,
              children: [text("list-inherited-text", "inherited")],
              location,
            },
            {
              kind: "element",
              id: "list-none",
              tag: "li",
              marker: listMarker({ kind: "none" }),
              style: [declaration("listStyleType", { kind: "keyword", value: "none" })],
              children: [text("list-none-text", "none")],
              location,
            },
            {
              kind: "element",
              id: "list-explicit-inherit",
              tag: "li",
              marker: squareMarker,
              style: [declaration("listStyleType", { kind: "keyword", value: "inherit" })],
              children: [text("list-explicit-inherit-text", "explicit")],
              location,
            },
            {
              kind: "element",
              id: "list-unresolved",
              tag: "li",
              marker: listMarker({
                kind: "unresolved",
                reason: "Cannot prove list-style-type",
              }),
              style: [
                declaration("listStyleType", {
                  kind: "unresolved",
                  text: "var(--marker)",
                  reason: "Cannot prove list-style-type",
                }),
              ],
              children: [text("list-unresolved-text", "uncertain")],
              location,
            },
          ],
          location,
        },
      },
    ],
  };
  const listPage = await openModel(cdp, scratch, "list-style-model", listStyleModel, {
    component: "root",
  });
  const listCheck = (await cdp.evaluate(
    listPage.page,
    `(() => {
        const inherited = document.querySelector('[data-dui-node="list-inherited"]');
        const none = document.querySelector('[data-dui-node="list-none"]');
        const explicit = document.querySelector('[data-dui-node="list-explicit-inherit"]');
        const unres = document.querySelector('[data-dui-node="list-unresolved"]');
        return {
          inherited: getComputedStyle(inherited).listStyleType,
          none: getComputedStyle(none).listStyleType,
          explicit: getComputedStyle(explicit).listStyleType,
          unresClass: unres.className,
          unresDataset: unres.dataset.duiUnresolved ?? '',
          unresContent: unres.getAttribute('data-dui-marker-content'),
        };
      })()`,
  )) as Json;
  assert.equal(listCheck.inherited, "square");
  assert.equal(listCheck.none, "none");
  assert.equal(listCheck.explicit, "square");
  assert.match(String(listCheck.unresClass), /dui-unresolved/);
  assert.match(String(listCheck.unresDataset), /listMarker/);
  assert.doesNotMatch(String(listCheck.unresDataset), /listStyleType/);
  assert.equal(listCheck.unresContent, null);
  await cdp.closePage(listPage.page);
}
