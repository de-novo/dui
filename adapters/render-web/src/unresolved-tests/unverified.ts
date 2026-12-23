import assert from "node:assert/strict";
import { type Json } from "../cells.js";
import { ChromeCdp } from "../chrome.js";
import { location, declaration, text, openModel } from "./kit.js";

export async function unverifiedScreenTests(cdp: ChromeCdp, scratch: string) {
  // #922: a screen whose execution received a non-finite layout answer is unverified. Its
  // observed styles stay drawn and one whole-screen marker states the reason, also when the
  // unresolved labels are hidden.
  const unverifiedScreenModel = (diagnostics: Json[]): Json => ({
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
          id: "tainted-cell",
          tag: "div",
          props: { "data-dui-layout-read": { kind: "literal", value: "unknown" } },
          style: [
            declaration("paddingStart", { kind: "length", value: 12, unit: "px" }),
            declaration("overflowX", { kind: "keyword", value: "hidden" }),
          ],
          children: [text("tainted-text", "cell")],
          location,
        },
      },
    ],
    diagnostics,
  });
  const unverifiedMessage =
    "Application code received 1 non-finite layout answer(s) before settle (scrollWidth x1).";
  for (const unresolvedLabels of [true, false]) {
    const unverifiedPage = await openModel(
      cdp,
      scratch,
      `unverified-screen-${unresolvedLabels}`,
      unverifiedScreenModel([{ code: "layout-read-unknown", message: unverifiedMessage }]),
      { component: "root", unresolvedLabels },
    );
    const unverified = (await cdp.evaluate(
      unverifiedPage.page,
      `(() => {
          const cell = document.querySelector('[data-dui-node="tainted-cell"]');
          const markers = [...document.querySelectorAll('.dui-unverified-screen')];
          const marker = markers[0];
          const rect = marker?.getBoundingClientRect();
          return {
            markers: markers.length,
            reason: marker?.dataset.duiVerificationReason,
            label: marker?.querySelector('.dui-unverified-screen-label')?.textContent,
            title: marker?.querySelector('.dui-unverified-screen-label')?.title,
            width: rect?.width,
            height: rect?.height,
            visible: marker ? getComputedStyle(marker).display !== 'none' : false,
            paddingLeft: cell ? getComputedStyle(cell).paddingLeft : undefined,
            overflowX: cell ? getComputedStyle(cell).overflowX : undefined,
            insideTree: Boolean(marker?.closest('[data-dui-node]')),
          };
        })()`,
    )) as Json;
    assert.equal(unverified.markers, 1, JSON.stringify(unverified));
    assert.equal(unverified.reason, "layout-read-unknown");
    assert.equal(unverified.label, "unverified (layout-read-unknown)");
    assert.equal(unverified.title, unverifiedMessage);
    assert.equal(unverified.width, 390);
    assert.equal(unverified.height, 844);
    assert.equal(unverified.visible, true);
    assert.equal(unverified.insideTree, false);
    assert.equal(unverified.paddingLeft, "12px");
    assert.equal(unverified.overflowX, "hidden");
    await cdp.closePage(unverifiedPage.page);
  }

  for (const tainted of [true, false]) {
    const grid = unverifiedScreenModel(
      tainted ? [{ code: "layout-read-unknown", message: unverifiedMessage }] : [],
    );
    grid.components[0].root.style.push(
      declaration("display", { kind: "keyword", value: "grid" }),
      declaration("gridTemplateColumns", {
        kind: "unresolved",
        reason: "track depends on unknown geometry",
        text: "1fr NaNpx 1fr",
        refinement: { kind: "tracks", tracks: [{ fr: 1 }, "auto", { fr: 1 }] },
      }),
    );
    const preview = await openModel(cdp, scratch, `grid-preview-${tainted}`, grid, {
      component: "root",
    });
    const result = (await cdp.evaluate(
      preview.page,
      `(() => {
        const cell = document.querySelector('[data-dui-node="tainted-cell"]');
        return [cell.style.gridTemplateColumns, cell.dataset.duiUnresolved];
      })()`,
    )) as string[];
    assert.equal(result[0], tainted ? "1fr auto 1fr" : "");
    assert.match(result[1], /gridTemplateColumns/);
    await cdp.closePage(preview.page);
  }

  const neverSettledPage = await openModel(
    cdp,
    scratch,
    "unverified-screen-never-settled",
    unverifiedScreenModel([
      { code: "never-settled-time-dependent", message: "1 timer still pending" },
    ]),
    { component: "root", unresolvedLabels: true },
  );
  const neverSettled = (await cdp.evaluate(
    neverSettledPage.page,
    `(() => {
        const marker = document.querySelector('.dui-unverified-screen');
        return {
          reason: marker?.dataset.duiVerificationReason,
          label: marker?.querySelector('.dui-unverified-screen-label')?.textContent,
        };
      })()`,
  )) as Json;
  assert.equal(neverSettled.reason, "never-settled-time-dependent");
  assert.equal(neverSettled.label, "unverified (never-settled-time-dependent)");
  await cdp.closePage(neverSettledPage.page);

  const animatedPage = await openModel(
    cdp,
    scratch,
    "unverified-script-animation",
    unverifiedScreenModel([{ code: "script-animation-unverified", message: "No interpolation" }]),
    { component: "root", unresolvedLabels: false },
  );
  assert.equal(
    await cdp.evaluate(
      animatedPage.page,
      "document.querySelector('.dui-unverified-screen')?.dataset.duiVerificationReason",
    ),
    "script-animation-unverified",
  );
  await cdp.closePage(animatedPage.page);

  const verifiedPage = await openModel(cdp, scratch, "verified-screen", unverifiedScreenModel([]), {
    component: "root",
    unresolvedLabels: true,
  });
  assert.equal(
    await cdp.evaluate(
      verifiedPage.page,
      "document.querySelectorAll('.dui-unverified-screen').length",
    ),
    0,
  );
  await cdp.closePage(verifiedPage.page);
}
