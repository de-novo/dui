#!/usr/bin/env node
/**
 * Explicitly opt-in Chrome oracle reference capture using dui's exact browserless
 * executor determinism contract (fixed clock, seeded PRNG/crypto, Intl locale,
 * timezone, Accept-Language, and recorded browser UI language / fontMinimums).
 *
 * This script is ONLY for explicit verification capture (`--capture`); it never
 * runs on the default `dui map` / `dui open` / viewer path.
 *
 * Usage:
 *   node scripts/capture-chrome-reference.mts --capture (--url URL | --html FILE [--root DIR]) \
 *     --out chrome.json [--width 1440] [--height 920] [--color-scheme light|dark] \
 *     [--fixed-now 1735689600000] [--seed 7743330] [--locale en-US] [--timezone UTC] \
 *     [--ui-language en-US] [--font-hard-px PX] [--font-logical-px PX] [--settle-ms 200]
 */
import fs from "node:fs";
import http from "node:http";
import type { AddressInfo } from "node:net";
import path from "node:path";
import { setTimeout as delay } from "node:timers/promises";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";
import {
  applyChromeDeterminism,
  type ChromeReferenceDeterminism,
  type FontSizeMinimums,
} from "./chrome-reference-determinism.mts";
import { withChromiumPage } from "./chromium-page.mts";

const { extensions } = JSON.parse(
  fs.readFileSync(new URL("../rules/served-content-types.v1.json", import.meta.url), "utf8"),
) as { extensions: Record<string, string> };

export type CaptureChromeReferenceOptions = {
  url?: string;
  html?: string;
  root?: string;
  width?: number;
  height?: number;
  colorScheme?: "light" | "dark";
  fixedNow?: number;
  seed?: number;
  locale?: string;
  timezone?: string;
  acceptLanguage?: string;
  uiLanguage?: string;
  fontMinimums?: FontSizeMinimums;
  settleMs?: number;
};

export type ChromeReferenceElement = {
  index: number;
  tag: string;
  id?: string;
  classes: string[];
  attributes: Record<string, string>;
  xpath: string;
  rendered: boolean;
  text: { own: string; inner: string };
  rect: { x: number; y: number; width: number; height: number };
  computed: Record<string, string>;
  control?: Record<string, string>;
};

export type ChromeReferenceDump = {
  url: string;
  viewport: { width: number; height: number };
  colorScheme: "light" | "dark";
  settle: { settled: boolean; quietMs: number };
  determinism: ChromeReferenceDeterminism;
  elements: ChromeReferenceElement[];
};

const COMPUTED_STYLE_PROPERTIES = [
  "display",
  "position",
  "visibility",
  "opacity",
  "color",
  "backgroundColor",
  "backgroundImage",
  "backgroundSize",
  "backgroundPosition",
  "backgroundRepeat",
  "backgroundOrigin",
  "backgroundClip",
  "fontFamily",
  "fontSize",
  "fontWeight",
  "fontStyle",
  "lineHeight",
  "letterSpacing",
  "textAlign",
  "textDecorationLine",
  "textTransform",
  "whiteSpace",
  "borderTopWidth",
  "borderRightWidth",
  "borderBottomWidth",
  "borderLeftWidth",
  "borderTopStyle",
  "borderRightStyle",
  "borderBottomStyle",
  "borderLeftStyle",
  "borderTopColor",
  "borderRightColor",
  "borderBottomColor",
  "borderLeftColor",
  "borderTopLeftRadius",
  "borderTopRightRadius",
  "borderBottomRightRadius",
  "borderBottomLeftRadius",
  "borderRadius",
  "paddingTop",
  "paddingRight",
  "paddingBottom",
  "paddingLeft",
  "marginTop",
  "marginRight",
  "marginBottom",
  "marginLeft",
  "flexDirection",
  "justifyContent",
  "alignItems",
  "rowGap",
  "columnGap",
  "overflowX",
  "overflowY",
  "boxSizing",
  "width",
  "height",
];

function collectReferenceDom(properties: string[]): {
  href: string;
  elements: ChromeReferenceElement[];
} {
  function xpathFor(el: Element): string {
    const parts: string[] = [];
    let current: Element | null = el;
    while (current) {
      const tag = current.tagName.toLowerCase();
      let ordinal = 1;
      let sibling = current.previousElementSibling;
      while (sibling) {
        if (sibling.tagName.toLowerCase() === tag) ordinal += 1;
        sibling = sibling.previousElementSibling;
      }
      parts.unshift(`${tag}[${ordinal}]`);
      current = current.parentElement;
    }
    return "/" + parts.join("/");
  }

  function ownText(el: Element): string {
    let text = "";
    for (const child of el.childNodes) {
      if (child.nodeType === Node.TEXT_NODE) text += child.textContent ?? "";
    }
    return text.replace(/\s+/g, " ").trim();
  }

  const elements: ChromeReferenceElement[] = [];
  const all = Array.from(document.querySelectorAll("*"));
  for (let index = 0; index < all.length; index += 1) {
    const el = all[index];
    const tag = el.tagName.toLowerCase();
    const style = getComputedStyle(el);
    const rectObj = el.getBoundingClientRect();
    const rendered =
      style.display !== "none" &&
      style.visibility !== "hidden" &&
      rectObj.width > 0 &&
      rectObj.height > 0;
    const attributes: Record<string, string> = {};
    for (const attr of Array.from(el.attributes)) {
      attributes[attr.name] = attr.value;
    }
    const computed: Record<string, string> = {};
    for (const prop of properties) {
      const value = style[prop as keyof CSSStyleDeclaration];
      if (typeof value === "string") computed[prop] = value;
    }
    let control: Record<string, string> | undefined;
    if (el instanceof HTMLInputElement) {
      control = { value: el.value, checked: String(el.checked) };
    } else if (el instanceof HTMLTextAreaElement) {
      control = { value: el.value };
    } else if (el instanceof HTMLSelectElement) {
      control = { value: el.value };
    } else if (el instanceof HTMLOptionElement) {
      control = { selected: String(el.selected) };
    }
    elements.push({
      index,
      tag,
      ...(el.id ? { id: el.id } : {}),
      classes: Array.from(el.classList),
      attributes,
      xpath: xpathFor(el),
      rendered,
      text: {
        own: ownText(el),
        inner: (el.textContent ?? "").replace(/\s+/g, " ").trim(),
      },
      rect: {
        x: rectObj.x,
        y: rectObj.y,
        width: rectObj.width,
        height: rectObj.height,
      },
      computed,
      ...(control ? { control } : {}),
    });
  }
  return { href: location.href, elements };
}

function contentTypeFor(filePath: string): string {
  const ext = path.extname(filePath).toLowerCase();
  return extensions[ext] ?? "application/octet-stream";
}

async function withStaticServer<T>(
  htmlFile: string,
  rootDir: string,
  run: (url: string) => Promise<T>,
): Promise<T> {
  const resolvedRoot = fs.realpathSync(rootDir);
  const resolvedHtml = fs.realpathSync(htmlFile);
  const relativeHtml = path.relative(resolvedRoot, resolvedHtml).split(path.sep).join("/");
  const server = http.createServer((req, res) => {
    const requestUrl = new URL(req.url ?? "/", "http://127.0.0.1");
    const pathname = decodeURIComponent(requestUrl.pathname).replace(/^\/+/, "");
    const target =
      pathname === "" || pathname === relativeHtml
        ? resolvedHtml
        : path.resolve(resolvedRoot, pathname);
    if (
      target !== resolvedHtml &&
      (!target.startsWith(resolvedRoot + path.sep) ||
        !fs.existsSync(target) ||
        !fs.statSync(target).isFile())
    ) {
      res.writeHead(404);
      res.end("not found");
      return;
    }
    res.writeHead(200, { "Content-Type": contentTypeFor(target) });
    res.end(fs.readFileSync(target));
  });
  await new Promise<void>((resolve) => server.listen(0, "127.0.0.1", () => resolve()));
  try {
    const address = server.address() as AddressInfo;
    const entryPath = relativeHtml === "index.html" ? "/" : `/${relativeHtml}`;
    return await run(`http://127.0.0.1:${address.port}${entryPath}`);
  } finally {
    await new Promise<void>((resolve) => server.close(() => resolve()));
  }
}

export async function captureChromeReference(
  options: CaptureChromeReferenceOptions,
): Promise<ChromeReferenceDump> {
  const width = options.width ?? 1440;
  const height = options.height ?? 920;
  const colorScheme = options.colorScheme ?? "light";
  const settleMs = options.settleMs ?? 200;

  const runForUrl = async (targetUrl: string): Promise<ChromeReferenceDump> =>
    withChromiumPage(
      async (page) => {
        await page.call("Emulation.setDeviceMetricsOverride", {
          width,
          height,
          mobile: false,
          deviceScaleFactor: 1,
        });
        await page.call("Emulation.setEmulatedMedia", {
          features: [
            { name: "prefers-color-scheme", value: colorScheme },
            { name: "prefers-reduced-motion", value: "reduce" },
          ],
        });
        const detectedUiLanguage = options.uiLanguage
          ? options.uiLanguage
          : (
              (await page.call("Runtime.evaluate", {
                returnByValue: true,
                expression: "navigator.language",
              })) as { result?: { value?: unknown } }
            ).result?.value;
        const determinism = await applyChromeDeterminism(page, {
          fixedNow: options.fixedNow,
          seed: options.seed,
          locale: options.locale,
          timezone: options.timezone,
          acceptLanguage: options.acceptLanguage,
          uiLanguage: typeof detectedUiLanguage === "string" ? detectedUiLanguage : undefined,
          fontMinimums: options.fontMinimums,
        });
        const nav = await page.call("Page.navigate", { url: targetUrl });
        if (nav.errorText) {
          throw new Error(`Chrome navigation failed: ${String(nav.errorText)}`);
        }
        let settled = false;
        let lastSignature = "";
        let stableCount = 0;
        let snapshot: { href: string; elements: ChromeReferenceElement[] } = {
          href: targetUrl,
          elements: [],
        };
        for (let attempt = 0; attempt < 25; attempt += 1) {
          await delay(Math.max(50, Math.floor(settleMs / 2)));
          const ready = (
            (await page.call("Runtime.evaluate", {
              returnByValue: true,
              awaitPromise: true,
              expression:
                "Promise.resolve(document.fonts ? document.fonts.ready : null).then(() => document.readyState)",
            })) as { result?: { value?: unknown } }
          ).result?.value;
          if (ready !== "complete") continue;
          const evaluated = (
            (await page.call("Runtime.evaluate", {
              returnByValue: true,
              expression: `(${collectReferenceDom.toString()})(${JSON.stringify(COMPUTED_STYLE_PROPERTIES)})`,
            })) as { result?: { value?: { href: string; elements: ChromeReferenceElement[] } } }
          ).result?.value;
          if (!evaluated) continue;
          snapshot = evaluated;
          const signature = JSON.stringify(
            evaluated.elements.map((el) => [el.xpath, el.rendered, el.text.own, el.rect]),
          );
          stableCount = signature === lastSignature ? stableCount + 1 : 0;
          lastSignature = signature;
          if (stableCount >= 2) {
            settled = true;
            break;
          }
        }
        return {
          url: snapshot.href,
          viewport: { width, height },
          colorScheme,
          settle: { settled, quietMs: settleMs },
          determinism,
          elements: snapshot.elements,
        };
      },
      options.uiLanguage ? { lang: options.uiLanguage } : {},
    );

  if (options.url) {
    return runForUrl(options.url);
  }
  if (options.html) {
    const htmlPath = path.resolve(options.html);
    const rootDir = path.resolve(options.root ?? path.dirname(htmlPath));
    return withStaticServer(htmlPath, rootDir, runForUrl);
  }
  throw new Error("Provide --url URL or --html FILE");
}

function parseOptionalInt(value: string | undefined, name: string): number | undefined {
  if (value === undefined) return undefined;
  const parsed = Number(value);
  if (!Number.isSafeInteger(parsed)) {
    throw new Error(`--${name} must be an integer, got ${value}`);
  }
  return parsed;
}

async function main() {
  const { values } = parseArgs({
    options: {
      capture: { type: "boolean" },
      url: { type: "string" },
      html: { type: "string" },
      root: { type: "string" },
      out: { type: "string" },
      width: { type: "string" },
      height: { type: "string" },
      "color-scheme": { type: "string" },
      "fixed-now": { type: "string" },
      seed: { type: "string" },
      locale: { type: "string" },
      timezone: { type: "string" },
      "accept-language": { type: "string" },
      "ui-language": { type: "string" },
      "font-hard-px": { type: "string" },
      "font-logical-px": { type: "string" },
      "settle-ms": { type: "string" },
    },
  });
  if (!values.capture || (!values.url && !values.html) || !values.out) {
    console.error(
      "usage: node scripts/capture-chrome-reference.mts --capture (--url URL | --html FILE [--root DIR]) --out FILE [--width PX] [--height PX] [--color-scheme light|dark] [--fixed-now MS] [--seed UINT32] [--locale TAG] [--timezone IANA] [--ui-language TAG] [--font-hard-px PX --font-logical-px PX]",
    );
    process.exit(2);
  }
  const colorScheme = values["color-scheme"] === "dark" ? "dark" : "light";
  const hardPx = parseOptionalInt(values["font-hard-px"], "font-hard-px");
  const logicalPx = parseOptionalInt(values["font-logical-px"], "font-logical-px");
  if ((hardPx !== undefined) !== (logicalPx !== undefined)) {
    throw new Error("Pass both --font-hard-px and --font-logical-px together");
  }
  const dump = await captureChromeReference({
    url: values.url,
    html: values.html,
    root: values.root,
    width: parseOptionalInt(values.width, "width"),
    height: parseOptionalInt(values.height, "height"),
    colorScheme,
    fixedNow: parseOptionalInt(values["fixed-now"], "fixed-now"),
    seed: parseOptionalInt(values.seed, "seed"),
    locale: values.locale,
    timezone: values.timezone,
    acceptLanguage: values["accept-language"],
    uiLanguage: values["ui-language"],
    fontMinimums:
      hardPx !== undefined && logicalPx !== undefined ? { hardPx, logicalPx } : undefined,
    settleMs: parseOptionalInt(values["settle-ms"], "settle-ms"),
  });
  const outPath = path.resolve(values.out);
  fs.mkdirSync(path.dirname(outPath), { recursive: true });
  fs.writeFileSync(outPath, `${JSON.stringify(dump, null, 2)}\n`);
  console.log(
    `captured ${dump.elements.length} elements (${dump.determinism.locale}, fixedNow=${dump.determinism.fixedNow}, seed=${dump.determinism.seed}) -> ${outPath}`,
  );
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  await main();
}
