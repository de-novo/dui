// Read the GPUI WebAssembly viewer's state probe (`data-dui-gpui` on the document element) in a
// Chrome with WebGPU/WebGL2. The launcher records page errors, HTTP errors and any PNG request.
import assert from "node:assert/strict";
import fs from "node:fs";
import { launchChrome } from "../adapters/render-gpui/scripts/chromium.mts";

export type GpuiState = {
  ready?: boolean;
  error?: string | null;
  renderer?: string;
  cards?: number;
  painted?: number;
  activeProject?: string;
  tab?: string;
  hasDiff?: boolean;
  diffSummary?: { totalChanged?: number; changed?: number; screensAffected?: number } | null;
  [key: string]: unknown;
};

export async function readGpuiState(
  url: string,
  ready: (state: GpuiState) => boolean,
  viewport: { width: number; height: number } = { width: 1440, height: 920 },
): Promise<{ state: GpuiState; overflow: number }> {
  const page = await launchChrome(viewport.width, viewport.height);
  try {
    await page.call("Page.navigate", { url });
    const deadline = Date.now() + 60_000;
    let state: GpuiState = {};
    while (Date.now() < deadline) {
      await new Promise((resolve) => setTimeout(resolve, 100));
      assert.deepEqual(page.errors, [], page.errors.join("\n"));
      const answer = (await page.call("Runtime.evaluate", {
        expression: `({ state: JSON.parse(document.documentElement?.dataset?.duiGpui || "{}"),
          overflow: (document.scrollingElement?.scrollWidth ?? 0) - innerWidth })`,
        returnByValue: true,
      })) as { result: { value: { state: GpuiState; overflow: number } } };
      state = answer.result.value.state;
      if (typeof state.error === "string" && state.error.length > 0) throw new Error(state.error);
      if (state.ready === true && ready(state)) {
        assert.equal(state.renderer, "gpui", JSON.stringify(state).slice(0, 800));
        assert.deepEqual(page.errors, [], page.errors.join("\n"));
        return { state, overflow: answer.result.value.overflow };
      }
    }
    const { projects: _projects, ...summary } = state;
    throw new Error(`GPUI viewer timed out on ${url}: ${JSON.stringify(summary).slice(0, 1200)}`);
  } finally {
    page.ws.close();
    page.chrome.kill("SIGTERM");
    page.chrome.stderr?.destroy();
    await new Promise((resolve) => setTimeout(resolve, 250));
    fs.rmSync(page.userDataDir, { recursive: true, force: true, maxRetries: 3 });
  }
}
