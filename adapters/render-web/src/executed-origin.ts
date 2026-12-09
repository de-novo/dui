import { existsSync, readFileSync, realpathSync, statSync } from "node:fs";
import { extname, resolve, sep } from "node:path";
import { fileURLToPath } from "node:url";
import type { Json } from "./cells.js";
import type { ChromeCdp, ChromePage } from "./chrome.js";

// Archived model assets (fonts, images) are served from this reserved origin when the page
// itself runs at an executed document's origin. `.invalid` can never be a real host.
export const MODEL_ASSET_ORIGIN = "https://dui-model-assets.invalid";

// Content types for the standard web file extensions. Browsers apply a stylesheet or a
// module script only with its standard type, so a static file answer has to carry it. The
// table is data shared with the browserless executor's resource loader.
const CONTENT_TYPES: Record<string, string> = JSON.parse(
  readFileSync(
    fileURLToPath(new URL("../../../rules/served-content-types.v1.json", import.meta.url)),
    "utf8",
  ),
).extensions;

// The renderer draws the executed tree; it never runs the document's code. Same-origin
// requests are answered only for passive resource types (CDP `Network.ResourceType`).
// Scripts, fetch/XHR, sub-documents and every other type are refused.
const PASSIVE_RESOURCE_TYPES = new Set(["Stylesheet", "Font", "Image", "Media", "Other"]);

// A remote stylesheet or font the executed document loads, as dui read it (#935). Its bytes
// sit beside the model as a content-addressed `asset`; the renderer never fetches it.
export type RemoteCopy = {
  asset: string;
  contentType?: string;
  accessControlAllowOrigin?: string;
};

export type ExecutedOrigin = {
  documentUrl: URL;
  servedRoot: string;
  remoteResources: Map<string, RemoteCopy>;
};

// Remote resource types a page loads passively. Remote requests of these types are answered
// only from the recorded copies; scripts, fetch/XHR and documents keep today's behaviour.
// `Other` covers icon links and SVG external references in Chrome's resource typing.
const REMOTE_COPY_TYPES = new Set(["Stylesheet", "Font", "Image", "Other"]);

function withoutHash(url: URL): string {
  const copy = new URL(url.href);
  copy.hash = "";
  return copy.href;
}

function remoteCopies(record: Json): Map<string, RemoteCopy> {
  const copies = new Map<string, RemoteCopy>();
  for (const entry of Array.isArray(record.remoteResources) ? record.remoteResources : []) {
    if (typeof entry?.url !== "string" || typeof entry?.asset !== "string") continue;
    if (!/^remote-[0-9a-f]{64}$/.test(entry.asset)) continue;
    let url: URL;
    try {
      url = new URL(entry.url);
    } catch {
      continue;
    }
    copies.set(withoutHash(url), {
      asset: entry.asset,
      ...(typeof entry.contentType === "string" ? { contentType: entry.contentType } : {}),
      ...(typeof entry.accessControlAllowOrigin === "string"
        ? { accessControlAllowOrigin: entry.accessControlAllowOrigin }
        : {}),
    });
  }
  return copies;
}

/** The executed document and its served root, or a reason the record cannot be served. */
export function executedOrigin(model: Json): ExecutedOrigin | { problem: string } | undefined {
  const record = model.executedDocument;
  if (record === undefined || record === null) return undefined;
  try {
    const documentUrl = new URL(String(record.url));
    const rootUrl = new URL(String(record.servedRoot));
    if (rootUrl.protocol !== "file:" || !rootUrl.pathname.endsWith("/"))
      return { problem: "executed served root is not a file directory URL" };
    if (documentUrl.origin === "null")
      return { problem: "executed document URL has no origin to serve" };
    return {
      documentUrl,
      servedRoot: realpathSync(fileURLToPath(rootUrl)),
      remoteResources: remoteCopies(record),
    };
  } catch {
    return { problem: "executed document URL or served root cannot be read" };
  }
}

function fileUnder(root: string, url: URL): string | undefined {
  let pathname: string;
  try {
    pathname = decodeURIComponent(url.pathname);
  } catch {
    return undefined;
  }
  if (pathname.includes("\0")) return undefined;
  const candidate = resolve(root, `.${pathname}`);
  if (!existsSync(candidate)) return undefined;
  const file = realpathSync(candidate);
  if (!file.startsWith(root + sep) || !statSync(file).isFile()) return undefined;
  return file;
}

function headers(
  file: string,
  extra: Record<string, string> = {},
): { name: string; value: string }[] {
  const type = CONTENT_TYPES[extname(file).toLowerCase()] ?? "application/octet-stream";
  return Object.entries({ "Content-Type": type, ...extra }).map(([name, value]) => ({
    name,
    value,
  }));
}

/**
 * Opens `html` at the executed document's own URL. Same-origin passive resources are
 * answered from the recorded served root, as the executor answered them; a path outside it
 * or a missing file is a 404 the page marks unresolved, and scripts are refused. Archived assets come from `MODEL_ASSET_ORIGIN`.
 * A remote stylesheet or font is answered from the copy dui recorded for that URL, with its
 * recorded headers; one without a copy is refused, never loaded from the network.
 * Every other request continues unchanged.
 */
export async function navigateExecuted(
  cdp: ChromeCdp,
  page: ChromePage,
  origin: ExecutedOrigin,
  html: string,
  assetDirectory: string,
): Promise<void> {
  const documentHref = new URL(origin.documentUrl.href);
  documentHref.hash = "";
  const assetRoot = realpathSync(assetDirectory);
  let pageServed = false;
  cdp.on("Fetch.requestPaused", page.sessionId, (event) => {
    const requestId = String(event.requestId);
    const fulfil = (
      status: number,
      body: Buffer,
      responseHeaders: { name: string; value: string }[],
    ) =>
      cdp
        .send(
          "Fetch.fulfillRequest",
          { requestId, responseCode: status, responseHeaders, body: body.toString("base64") },
          page.sessionId,
        )
        .catch(() => undefined);
    let url: URL;
    try {
      url = new URL(String(event.request?.url));
    } catch {
      void cdp.send("Fetch.continueRequest", { requestId }, page.sessionId).catch(() => undefined);
      return;
    }
    if (url.origin === origin.documentUrl.origin) {
      const request = new URL(url.href);
      request.hash = "";
      if (!pageServed && event.resourceType === "Document" && request.href === documentHref.href) {
        pageServed = true;
        void fulfil(200, Buffer.from(html), headers("page.html"));
        return;
      }
      if (!PASSIVE_RESOURCE_TYPES.has(String(event.resourceType))) {
        void cdp
          .send("Fetch.failRequest", { requestId, errorReason: "BlockedByClient" }, page.sessionId)
          .catch(() => undefined);
        return;
      }
      const file = fileUnder(origin.servedRoot, url);
      if (file) void fulfil(200, readFileSync(file), headers(file));
      else void fulfil(404, Buffer.alloc(0), headers("missing.txt"));
      return;
    }
    if (url.origin !== MODEL_ASSET_ORIGIN && REMOTE_COPY_TYPES.has(String(event.resourceType))) {
      const copy = origin.remoteResources.get(withoutHash(url));
      const file = copy
        ? fileUnder(assetRoot, new URL(`/${copy.asset}`, MODEL_ASSET_ORIGIN))
        : undefined;
      if (copy && file) {
        const recorded: { name: string; value: string }[] = [];
        if (copy.contentType) recorded.push({ name: "Content-Type", value: copy.contentType });
        if (copy.accessControlAllowOrigin)
          recorded.push({
            name: "Access-Control-Allow-Origin",
            value: copy.accessControlAllowOrigin,
          });
        void fulfil(200, readFileSync(file), recorded);
      } else {
        void cdp
          .send("Fetch.failRequest", { requestId, errorReason: "BlockedByClient" }, page.sessionId)
          .catch(() => undefined);
      }
      return;
    }
    if (url.origin === MODEL_ASSET_ORIGIN) {
      const file = fileUnder(assetRoot, url);
      const cors = { "Access-Control-Allow-Origin": "*" };
      if (file) void fulfil(200, readFileSync(file), headers(file, cors));
      else void fulfil(404, Buffer.alloc(0), headers("missing.txt", cors));
      return;
    }
    void cdp.send("Fetch.continueRequest", { requestId }, page.sessionId).catch(() => undefined);
  });
  await cdp.send("Fetch.enable", { patterns: [{ urlPattern: "*" }] }, page.sessionId);
  await cdp.navigate(page, origin.documentUrl.href);
}
