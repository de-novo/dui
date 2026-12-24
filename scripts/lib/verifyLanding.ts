// Checks the landing page (site/src/pages/index.astro) in Chromium: the scroll story, the static
// layout for visitors without a GPU or who prefer reduced motion, and the metadata search engines and previews read.
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";

import type { ChromiumPage } from "../chromium-page.mts";

interface Browser {
  page: ChromiumPage;
  navigate(url: string, width: number, height: number): Promise<void>;
  evaluate<T>(expression: string): Promise<T>;
  checkLinks(): Promise<string[]>;
}

interface Copy {
  visible: boolean;
  inside: boolean;
}

interface Landing {
  overflow: boolean;
  hasSmoke: boolean;
  scroll: number;
  heading: string;
  claim: Copy;
  answer: Copy;
}

const VIEWPORTS = [
  [320, 640],
  [390, 844],
  [844, 390],
  [1440, 920],
] as const;
// Runs in the page before its own scripts. The page refuses software rendering, the only kind here,
// so hide which renderer draws.
function hideRenderer() {
  const prototype = WebGL2RenderingContext.prototype;
  const getExtension = prototype.getExtension as (name: string) => unknown;
  prototype.getExtension = function (this: WebGL2RenderingContext, name: string) {
    return name === "WEBGL_debug_renderer_info" ? null : getExtension.call(this, name);
  } as typeof prototype.getExtension;
}

/** Software rendering draws only a few frames per second. */
const TIMEOUT_MS = 20_000;

// Runs in the page.
function readLanding(): Landing {
  const copy = (selector: string): Copy => {
    const element = document.querySelector(selector)!;
    const box = element.getBoundingClientRect();
    return {
      visible: Number(getComputedStyle(element).opacity) > 0.95,
      inside: box.left >= 0 && box.right <= innerWidth && box.top >= 0 && box.bottom <= innerHeight,
    };
  };
  return {
    overflow: document.documentElement.scrollWidth > document.documentElement.clientWidth,
    hasSmoke: document.documentElement.classList.contains("has-smoke"),
    scroll: scrollY,
    heading: Array.from(document.querySelectorAll("h1"), (h1) => h1.textContent).join(),
    claim: copy("[data-claim]"),
    answer: copy("[data-answer]"),
  };
}

export async function verifyLanding(browser: Browser, url: string, siteDir: string) {
  const { page, navigate, evaluate, checkLinks } = browser;

  async function until(what: string, check: (state: Landing) => boolean) {
    const deadline = Date.now() + TIMEOUT_MS;
    for (;;) {
      const state = await evaluate<Landing>(`(${readLanding.toString()})()`);
      if (check(state)) return state;
      assert(Date.now() < deadline, `landing, ${what}: ${JSON.stringify(state)}`);
      await new Promise((resolve) => setTimeout(resolve, 100));
    }
  }
  const setMotion = (value: string) =>
    page.call("Emulation.setEmulatedMedia", {
      features: [{ name: "prefers-reduced-motion", value }],
    });
  const pressTab = async () => {
    for (const type of ["rawKeyDown", "keyUp"])
      await page.call("Input.dispatchKeyEvent", {
        type,
        key: "Tab",
        code: "Tab",
        windowsVirtualKeyCode: 9,
      });
  };

  await setMotion("no-preference");
  await navigate(url, 1440, 920);
  const withoutGpu = await until(
    "without a GPU",
    ({ claim, answer }) => claim.visible && answer.visible,
  );
  assert(!withoutGpu.hasSmoke, "landing: smoke runs on the processor");
  await page.call("Page.addScriptToEvaluateOnNewDocument", {
    source: `(${hideRenderer.toString()})()`,
  });

  for (const [width, height] of VIEWPORTS) {
    const at = `${width}×${height}`;
    await setMotion("no-preference");
    await navigate(url, width, height);
    const start = await until(
      `${at} start`,
      ({ hasSmoke, claim, answer }) => hasSmoke && claim.visible && claim.inside && !answer.visible,
    );
    assert(!start.overflow, `landing, ${at}: horizontal overflow`);
    assert.equal(start.heading, "AI wrote it. did u see it?");
    await evaluate(
      `scrollTo(0, document.querySelector("[data-stage]").offsetHeight - innerHeight)`,
    );
    await until(
      `${at} end`,
      ({ claim, answer }) => answer.visible && answer.inside && !claim.visible,
    );

    // The same page keeps working when the visitor turns motion off.
    await setMotion("reduce");
    const still = await until(
      `${at} without motion`,
      ({ hasSmoke, claim, answer }) => !hasSmoke && claim.visible && answer.visible,
    );
    assert(!still.overflow, `landing, ${at}: horizontal overflow without motion`);
  }

  // Tab order: skip link, logo, Docs, GitHub, demo, then the copy button at the end of the story.
  await setMotion("no-preference");
  await navigate(url, 1440, 920);
  await until("keyboard start", ({ hasSmoke, claim }) => hasSmoke && claim.visible);
  for (let i = 0; i < 6; i++) await pressTab();
  await until("keyboard focus reveals the answer", ({ answer }) => answer.visible);
  await evaluate("scrollTo(0, 0)");
  await until("start again", ({ claim }) => claim.visible);
  await evaluate("scrollTo(0, document.body.scrollHeight)");
  await evaluate(
    `document.activeElement.dispatchEvent(new FocusEvent("focusin", {bubbles: true}))`,
  );
  const returned = await until("returning to the tab", () => true);
  assert(returned.scroll > 0, "landing: focus moved the page to its start");
  await page.call("Emulation.setEmulatedMedia", { features: [] });

  const links = await checkLinks();
  assert(links.includes(new URL("/demo/", url).href), "landing: no link to the demo");
  const meta = await evaluate<Record<string, string | undefined>>(`({
    canonical: document.querySelector("link[rel=canonical]")?.href,
    description: document.querySelector("meta[name=description]")?.content,
    image: document.querySelector("meta[property='og:image']")?.content,
    type: JSON.parse(document.querySelector("script[type='application/ld+json']").text)["@type"],
  })`);
  assert.equal(meta.canonical, "https://dui.sh/");
  assert.equal(meta.type, "SoftwareApplication");
  assert(meta.description, "landing: missing description");
  assert(meta.image, "landing: missing share image");
  for (const file of [new URL(meta.image).pathname, "sitemap.xml", "robots.txt"])
    assert(fs.existsSync(path.join(siteDir, file)), `landing: missing ${file}`);
}
