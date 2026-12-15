import { controlClipping } from "./control-clipping.js";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { adapterRoot, type Json } from "./cells.js";
import { ChromeCdp } from "./chrome.js";
import { executedOrigin, MODEL_ASSET_ORIGIN, navigateExecuted } from "./executed-origin.js";
import { pageHtml, resolvedRenderColorScheme, SETTLE_STYLE_ANIMATIONS } from "./render-page.js";

function option(name: string): string | undefined {
  const index = process.argv.indexOf(name);
  return index >= 0 ? process.argv[index + 1] : undefined;
}

function numberOption(name: string, fallback: number): number {
  const value = Number(option(name));
  return Number.isFinite(value) && value > 0 ? value : fallback;
}

async function main(): Promise<void> {
  const modelPath = option("--model");
  if (!modelPath) throw new Error("expected --model MODEL.json");
  const width = numberOption("--width", 390);
  const height = numberOption("--height", 844);
  const scrollX = Number(option("--scroll-x") ?? 0) || 0;
  const scrollY = Number(option("--scroll-y") ?? 0) || 0;
  const out = resolve(option("--out") ?? resolve(adapterRoot, "out/render-model.png"));
  const htmlOut = option("--html-out") ? resolve(option("--html-out")!) : undefined;
  const boxesOut = option("--boxes-out") ? resolve(option("--boxes-out")!) : undefined;
  const component = option("--component") ?? "";
  const slotsPath = option("--slots");
  const slots = slotsPath ? JSON.parse(readFileSync(slotsPath, "utf8")) : {};
  const model = JSON.parse(readFileSync(modelPath, "utf8")) as Json;
  const browserJs = readFileSync(resolve(adapterRoot, "dist/browser.js"), "utf8");
  const debugUnresolved = process.argv.includes("--debug-unresolved");
  const colorScheme = option("--color-scheme");
  const mediaColorScheme = option("--media-color-scheme");
  const unresolvedLabels = !process.argv.includes("--no-unresolved-labels");
  // An executed model renders at its own document URL so its same-origin resources resolve
  // through the recorded served root exactly as they did during execution.
  const executed = executedOrigin(model);
  const served = executed && !("problem" in executed) ? executed : undefined;
  const modelDirectory = dirname(resolve(modelPath));
  const input = {
    component,
    slots,
    ...(colorScheme ? { colorScheme } : {}),
    unresolvedLabels,
    assetBaseUrl: served ? `${MODEL_ASSET_ORIGIN}/` : pathToFileURL(`${modelDirectory}/`).href,
  };
  const renderColorScheme =
    mediaColorScheme === "light" || mediaColorScheme === "dark"
      ? mediaColorScheme
      : resolvedRenderColorScheme(model, input);
  const html = pageHtml(model, input, browserJs, debugUnresolved);
  mkdirSync(dirname(out), { recursive: true });
  if (htmlOut) {
    mkdirSync(dirname(htmlOut), { recursive: true });
    writeFileSync(htmlOut, html);
  }
  const cdp = await ChromeCdp.launch();
  let styleAnimations: Json = {};
  try {
    const page = await cdp.page(width, height, renderColorScheme);
    const htmlPath = resolve(out.replace(/\.png$/i, ".html"));
    writeFileSync(htmlPath, html);
    if (served) await navigateExecuted(cdp, page, served, html, modelDirectory);
    else await cdp.navigate(page, pathToFileURL(htmlPath).href);
    await cdp.evaluate(page, "window.__duiRenderSettled ?? Promise.resolve(true)", true);
    const chartCount = option("--require-charts");
    if (chartCount !== undefined) {
      const count = Number(chartCount);
      if (!Number.isInteger(count) || count < 1 || count > 8)
        throw new Error("Invalid chart count");
      const ready = await cdp.evaluate(
        page,
        `(() => {
        const charts = [...document.querySelectorAll('canvas[data-dui-canvas-status="recorded"]')];
        if (charts.length !== ${count}) return false;
        const chart = charts[0];
        const rect = chart.getBoundingClientRect();
        if (rect.top < 0 || rect.bottom > innerHeight) chart.scrollIntoView({block:"center",behavior:"instant"});
        return charts.every(c => c.getBoundingClientRect().width && c.getBoundingClientRect().height);
      })()`,
      );
      if (!ready) throw new Error("Expected recorded Canvas 2D frames are missing");
    }
    if (scrollX !== 0 || scrollY !== 0)
      await cdp.evaluate(page, `window.scrollTo(${scrollX}, ${scrollY})`, true);
    await cdp.evaluate(
      page,
      "new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(() => resolve(true))))",
      true,
    );
    // App stylesheets can still be mid-transition here; capture their settled end state.
    styleAnimations = (await cdp.evaluate(page, SETTLE_STYLE_ANIMATIONS, true)) as Json;
    writeFileSync(out, await cdp.screenshot(page));
    if (boxesOut) {
      const boxes = await cdp.evaluate(
        page,
        `((clipping) => [...document.querySelectorAll("[data-dui-node]")].map((element) => {
          const rect = element.getBoundingClientRect();
          const computed = getComputedStyle(element);
          return {
            controlClipping: clipping(element),
            id: element.getAttribute("data-dui-node"),
            tag: element.localName,
            x: rect.x,
            y: rect.y,
            width: rect.width,
            height: rect.height,
            visible: rect.width > 0 && rect.height > 0 && computed.display !== "none" && computed.visibility !== "hidden",
            unresolved: element.getAttribute("data-dui-unresolved") || "",
            ...(element.getAttribute("data-dui-positioning")
              ? {
                  positioning: {
                    status: element.getAttribute("data-dui-positioning"),
                    reason: element.getAttribute("data-dui-positioning-reason") || "unresolved position",
                    approximation:
                      element.getAttribute("data-dui-positioning-approximation") || "normal-flow",
                    properties: (element.getAttribute("data-dui-positioning-properties") || "")
                      .split(/\\s+/)
                      .filter(Boolean),
                  },
                }
              : {}),
            ...(element.classList.contains("dui-placeholder")
              ? {
                  rendererPlaceholder: true,
                  rendererPlaceholderReason:
                    element.getAttribute("aria-description") ||
                    element.getAttribute("title") ||
                    "renderer placeholder",
                }
              : {}),
            ...(element.getAttribute("data-dui-font-evidence")
              ? { fontEvidence: element.getAttribute("data-dui-font-evidence") }
              : {}),
            ...(element.getAttribute("data-dui-style-animation") ? { styleAnimation: element.getAttribute("data-dui-style-animation") } : {}),
            background: {
              image: computed.backgroundImage,
              size: computed.backgroundSize,
              position: computed.backgroundPosition,
              repeat: computed.backgroundRepeat,
              origin: computed.backgroundOrigin,
              clip: computed.backgroundClip,
              color: computed.backgroundColor,
            },
          };
        }))(${controlClipping.toString()})`,
        false,
      );
      mkdirSync(dirname(boxesOut), { recursive: true });
      writeFileSync(boxesOut, `${JSON.stringify(boxes, null, 2)}\n`);
    }
    await cdp.closePage(page);
  } finally {
    await cdp.close();
  }
  console.log(
    JSON.stringify({
      output: out,
      width,
      height,
      renderer: "web",
      colorScheme: renderColorScheme,
      styleAnimations,
    }),
  );
}

await main();
