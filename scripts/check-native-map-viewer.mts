import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { decodeOverview } from "../apps/canvas/src/data/overview.ts";
import { withChromiumPage } from "./chromium-page.mts";
import { startDuiOpen } from "./dui-open.mts";
import { viewerViewports } from "./verify-viewer-themes.mts";

export async function verifyNativeMapViewer(archiveDir: string) {
  const { screens, screenDiscovery } = decodeOverview(
    JSON.parse(readFileSync(join(archiveDir, "graph.json"), "utf8")),
  );
  assert(screenDiscovery, "Expected source discovery metadata");
  const binary = process.env.DUI_BIN || resolve(import.meta.dirname, "../target/debug/dui");
  const viewer = await startDuiOpen(binary, resolve(archiveDir));
  try {
    const url = viewer.url;
    await withChromiumPage(async ({ call }) => {
      async function evaluate(expression: string) {
        const { result, exceptionDetails } = await call("Runtime.evaluate", {
          expression,
          returnByValue: true,
          awaitPromise: true,
          timeout: 15_000,
        });
        assert(!exceptionDetails, JSON.stringify(exceptionDetails));
        return (result as { value: unknown }).value;
      }
      async function waitFor(selector: string, context = "") {
        for (let attempt = 0; attempt < 150; attempt++) {
          if (await evaluate(`Boolean(document.querySelector(${JSON.stringify(selector)}))`))
            return;
          await new Promise((resolve) => setTimeout(resolve, 100));
        }
        throw new Error(`Timed out waiting for ${selector}${context}`);
      }
      for (const { width, height, mobile } of viewerViewports) {
        await call("Emulation.setDeviceMetricsOverride", {
          width,
          height,
          mobile,
          deviceScaleFactor: 1,
        });
        await call("Page.navigate", { url: url + "/?uiLang=en" });
        if (screens.length === 0) {
          await waitFor(".native-empty h2");
          assert.equal(
            await evaluate("document.querySelector('.native-empty h2').textContent"),
            "No screen declarations found",
          );
          assert.deepEqual(
            await evaluate(
              "Array.from(document.querySelectorAll('.discovery-limitations li'), el => el.textContent)",
            ),
            screenDiscovery.limitations,
          );
          assert.equal(await evaluate("document.documentElement.scrollWidth <= innerWidth"), true);
          continue;
        }
        const surface = mobile ? ".mobile-deck-card" : ".react-flow__node";
        await waitFor(surface);
        const cards =
          (await evaluate(`Array.from(document.querySelectorAll(${JSON.stringify(surface)}), el => ({
          id: el.dataset.screenId || el.dataset.id,
          text: el.textContent,
          dynamic: Array.from(el.querySelectorAll('.native-source-evidence > span')).some(row => row.textContent === 'Dynamic route'),
          unverified: Boolean(el.querySelector('[data-status="unverified"]')),
          images: Array.from(el.querySelectorAll('img'), im => new URL(im.src).pathname.split('/').pop()),
        }))`)) as Array<{
            id: string;
            text: string;
            unverified: boolean;
            dynamic: boolean;
            images: string[];
          }>;
        const byId = new Map(cards.map((card) => [card.id, card]));
        assert.equal(cards.length, screens.length);
        for (const screen of screens) {
          const source = screen.nativeSource;
          assert(source, screen.path);
          const card = byId.get(screen.id);
          assert(card, screen.path);
          const files = screen.cells.flatMap((cell) => (cell.image ? [cell.image] : []));
          if (files.length) {
            assert.equal(card.images.length, 1, screen.path);
            assert(files.includes(card.images[0]!), screen.path);
            continue;
          }
          assert(card.unverified, screen.path);
          assert.equal(card.images.length, 0);
          assert(card.text.includes(source.name));
          assert(card.text.includes(source.source + ":" + source.line));
          assert.equal(card.dynamic, source.dynamic === true);
          if (source.condition) assert(card.text.includes(source.condition));
        }
        assert.equal(await evaluate("document.documentElement.scrollWidth <= innerWidth"), true);
        const selected =
          screens.find((s) => s.cells.some((c) => c.image)) ??
          screens.find((s) => s.nativeSource?.condition || s.nativeSource?.dynamic) ??
          screens[0];
        const selector = surface + (mobile ? " button" : "");
        const clickPoint = (await evaluate(`(async () => {
          const el = Array.from(document.querySelectorAll(${JSON.stringify(selector)})).find(el => {
            const card = el.closest(${JSON.stringify(surface)});
            return (card.dataset.screenId || card.dataset.id) === ${JSON.stringify(selected.id)};
          });
          if (!el) return { error: "selected card is missing" };
          el.scrollIntoView({ block: "center", inline: "nearest" });
          await document.fonts.ready;
          await Promise.all(Array.from(el.querySelectorAll("img"), img => img.decode().catch(() => undefined)));
          const plane = document.querySelector(".map-card-plane-content");
          const read = () => {
            const rect = el.getBoundingClientRect();
            return {
              left: rect.left,
              top: rect.top,
              width: rect.width,
              height: rect.height,
              scrollX,
              scrollY,
              transform: plane ? getComputedStyle(plane).transform : "",
            };
          };
          const same = (a, b) =>
            a.left === b.left &&
            a.top === b.top &&
            a.width === b.width &&
            a.height === b.height &&
            a.scrollX === b.scrollX &&
            a.scrollY === b.scrollY &&
            a.transform === b.transform;
          const finish = (sample) => {
            const x = Math.min(Math.max(sample.left + sample.width / 2, 1), innerWidth - 1);
            const y = Math.min(Math.max(sample.top + sample.height / 2, 1), innerHeight - 1);
            const hit = document.elementFromPoint(x, y);
            return {
              x,
              y,
              visible:
                sample.width > 0 &&
                sample.height > 0 &&
                x >= sample.left &&
                x <= sample.left + sample.width &&
                y >= sample.top &&
                y <= sample.top + sample.height,
              hit: hit
                ? {
                    tag: hit.tagName.toLowerCase(),
                    id: hit.id || null,
                    className: String(hit.className),
                    dataId: hit.getAttribute("data-id"),
                    dataScreenId: hit.getAttribute("data-screen-id"),
                    ariaLabel: hit.getAttribute("aria-label"),
                    text: hit.textContent?.trim().slice(0, 80) ?? "",
                  }
                : null,
              rect: {
                left: sample.left,
                top: sample.top,
                width: sample.width,
                height: sample.height,
              },
              transform: sample.transform,
            };
          };
          let previous = read();
          let stable = 0;
          for (let attempt = 0; attempt < 150; attempt++) {
            await new Promise(requestAnimationFrame);
            const current = read();
            stable = same(previous, current) ? stable + 1 : 0;
            const cameraReady = !plane || current.transform !== "none";
            if (cameraReady && stable >= 2) return finish(current);
            previous = current;
          }
          return { ...finish(previous), error: "selected card layout did not settle" };
        })()`)) as {
          x: number;
          y: number;
          visible: boolean;
          hit: unknown;
          error?: string;
        };
        const clickFailure = () =>
          `; viewport=${width}x${height}${mobile ? " mobile" : " desktop"}; click point=(${clickPoint.x}, ${clickPoint.y}); hit element=${JSON.stringify(clickPoint.hit)}`;
        assert(
          !clickPoint.error,
          `viewport=${width}x${height}${mobile ? " mobile" : " desktop"}; ${clickPoint.error}: ${JSON.stringify(clickPoint)}`,
        );
        assert(clickPoint.visible, `${selected.id} has no visible click point${clickFailure()}`);
        await call("Input.dispatchMouseEvent", {
          type: "mousePressed",
          x: clickPoint.x,
          y: clickPoint.y,
          button: "left",
          clickCount: 1,
        });
        await call("Input.dispatchMouseEvent", {
          type: "mouseReleased",
          x: clickPoint.x,
          y: clickPoint.y,
          button: "left",
          clickCount: 1,
        });
        await waitFor(".inspector .native-source-evidence", clickFailure());
        assert.equal(
          await evaluate("document.querySelector('.panel-heading h2').textContent"),
          selected.nativeSource?.name,
          clickFailure(),
        );
        assert.equal(
          await evaluate(
            "document.querySelector('.inspector .native-source-evidence code').textContent",
          ),
          selected.nativeSource!.source + ":" + selected.nativeSource!.line,
          clickFailure(),
        );
        assert.equal(
          await evaluate("new URLSearchParams(location.search).get('screen')"),
          selected.id,
          clickFailure(),
        );
        if (selected.cells.some((c) => c.image)) {
          const selector =
            surface +
            (mobile ? "[data-screen-id=" : "[data-id=") +
            JSON.stringify(selected.id) +
            "] img";
          await evaluate(`(async () => {
            const img = document.querySelector(${JSON.stringify(selector)});
            img.loading = 'eager';
            await img.decode();
            if (!img.naturalWidth) throw Error('The selected image is empty');
          })()`);
        } else {
          assert.equal(
            await evaluate(
              "document.querySelectorAll('.inspector img, .inspector .cell-row:not(.link-row), .inspector > label select').length",
            ),
            0,
          );
        }
        assert.equal(await evaluate("document.documentElement.scrollWidth <= innerWidth"), true);
        if (mobile) {
          await evaluate(
            "document.querySelector('.inspector button[aria-label=\"Back to overview\"]').click()",
          );
          await evaluate(
            "Array.from(document.querySelectorAll('[role=tab]')).find(el => el.textContent.trim() === '2D Map').click()",
          );
          await waitFor(".react-flow__node");
          assert.equal(
            await evaluate(
              "document.querySelectorAll('.react-flow__node .native-source-evidence').length",
            ),
            screens.filter((s) => !s.cells.some((c) => c.image)).length,
          );
        }
      }
    });
  } finally {
    viewer.stop();
  }
}

if (import.meta.main) {
  assert(process.argv.length > 2, "Pass a source-only native map archive directory");
  for (const archiveDir of process.argv.slice(2)) {
    await verifyNativeMapViewer(archiveDir);
    console.log("Verified native map in desktop and mobile Chromium:", archiveDir);
  }
}
