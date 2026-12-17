// Offline producer for trusted, public response captures. No app code runs.
import { createHash } from "node:crypto";
import { lstatSync, mkdirSync, readFileSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { JSDOM } from "jsdom";
import {
  classicScriptUrl,
  executableClassicScript,
  recordedScripts,
} from "../adapters/browserless-execute/document-scripts.mjs";

const sha = (data) => createHash("sha256").update(data).digest("hex");
const utf8 = new TextDecoder("utf-8", { fatal: true });
function check(ok, reason) {
  if (!ok) throw new Error(reason);
}
function read(file, limit) {
  const stat = lstatSync(file, { throwIfNoEntry: false });
  check(stat?.isFile() && stat.size <= limit, "Missing, linked or oversized capture input");
  const bytes = readFileSync(file);
  check(bytes.length === stat.size, "Capture size changed");
  return bytes;
}

// The caller attests to a direct anonymous GET. Never publish raw headers,
// cookies, extra URLs or bodies from unrelated requests in the capture set.
function response(dir, url, remaining) {
  const key = join(dir, sha(url.href));
  check(read(key + ".url", 8192).equals(Buffer.from(url.href)), "Capture URL mismatch");
  const lines = read(key + ".headers", 65536)
    .toString("latin1")
    .split(/\r?\n/);
  check(
    /^HTTP\/(?:1\.[01]|2|3) 200(?: [^\r\n]*)?$/.test(lines.shift()),
    "Expected a direct 200 response",
  );
  check(lines.pop() === "" && lines.pop() === "", "Incomplete response headers");
  const fields = new Map();
  for (const line of lines) {
    const pair = /^([!#$%&'*+.^_`|~\w-]+):([\t\x20-\x7e\x80-\xff]*)$/.exec(line);
    check(pair, "Malformed or multiple response blocks");
    const name = pair[1].toLowerCase();
    check(!["location", "set-cookie", "content-range"].includes(name), "Ineligible response");
    if (
      ![
        "access-control-allow-origin",
        "content-type",
        "content-length",
        "content-encoding",
      ].includes(name)
    )
      continue;
    check(!fields.has(name), "Ambiguous response headers");
    fields.set(name, pair[2].replace(/^[ \t]+|[ \t]+$/g, ""));
  }
  check(
    !fields.has("content-encoding") || fields.get("content-encoding") === "identity",
    "Expected uncompressed bytes",
  );
  const bytes = read(key + ".body", Math.min(remaining, 2 * 1024 * 1024));
  check(
    !fields.has("content-length") || fields.get("content-length") === String(bytes.length),
    "Response length mismatch",
  );
  return {
    bytes,
    record: {
      url: url.href,
      finalUrl: url.href,
      redirected: false,
      status: 200,
      contentType: fields.get("content-type"),
      accessControlAllowOrigin: fields.get("access-control-allow-origin"),
      sha256: sha(bytes),
    },
  };
}

export function packageScripts(captures, output, pages) {
  check(pages.length > 0 && pages.length <= 1024, "Expected 1 to 1024 documents");
  const root = realpathSync(captures);
  const files = new Map(),
    seen = new Map();
  let remaining = 64 * 1024 * 1024;
  let requests = 0,
    withIntegrity = 0;
  function add(name, data) {
    if (files.has(name)) {
      check(data.equals(files.get(name)), "Incompatible document bindings");
      return;
    }
    remaining -= data.length;
    check(remaining >= 0, "Package byte limit");
    files.set(name, data);
  }
  for (const { url, html } of pages) {
    const page = new URL(url);
    check(
      ["http:", "https:"].includes(page.protocol) && !page.username && !page.password,
      "Expected a public document URL",
    );
    const source = read(html, 16 * 1024 * 1024);
    const htmlSha256 = sha(source);
    // JSDOM defaults leave scripts, external resources and navigation inactive.
    const { window } = new JSDOM(utf8.decode(source), { url: page.href });
    try {
      const base = window.document.querySelector("base[href]");
      const external = [];
      const records = new Map();
      for (const script of window.document.querySelectorAll("script[src]")) {
        if (!executableClassicScript(script)) continue;
        const target = classicScriptUrl(script, base, window, page.href);
        check(target, "Invalid script address");
        if (target.origin === page.origin) continue;
        check(external.length < 32, "Too many external scripts");
        if (!seen.has(target.href)) {
          const { record, bytes } = response(root, target, remaining);
          add(record.sha256 + ".js", bytes);
          seen.set(target.href, record);
        }
        if (script.hasAttribute("integrity")) withIntegrity++;
        records.set(target.href, seen.get(target.href));
        external.push({ script, url: target });
      }
      check(external.length, "No external classic scripts in document");
      requests += external.length;
      const manifest = { version: 1, htmlSha256, responses: [...records.values()] };
      add(htmlSha256 + ".json", Buffer.from(JSON.stringify(manifest)));
      // Reuse the runtime's request, CORS, SRI, size and encoding checks.
      recordedScripts(htmlSha256, external, (name, limit) => {
        const bytes = files.get(name);
        check(bytes && bytes.length <= limit, "Script package limit");
        return bytes;
      });
    } finally {
      window.close();
    }
  }
  // Reserve a fresh destination only after the complete batch passes. Never
  // replace an existing build. Publish the manifests after their bodies.
  const dest = resolve(output);
  mkdirSync(dest, { mode: 0o700 });
  try {
    for (const ext of [".js", ".json"])
      for (const [name, data] of files)
        if (name.endsWith(ext)) writeFileSync(join(dest, name), data, { flag: "wx", mode: 0o600 });
  } catch (error) {
    rmSync(dest, { recursive: true, force: true });
    throw error;
  }
  return {
    documents: pages.length,
    requests,
    withIntegrity,
    distinctUrls: seen.size,
    files: files.size,
  };
}

if (import.meta.main) {
  const [captures, output, ...pairs] = process.argv.slice(2);
  check(
    captures && output && pairs.length && !(pairs.length % 2),
    "Usage: node scripts/package-viewer-scripts.mjs CAPTURES NEW_DIR URL HTML [URL HTML ...]",
  );
  const pages = [];
  for (let i = 0; i < pairs.length; i += 2) pages.push({ url: pairs[i], html: pairs[i + 1] });
  console.log(JSON.stringify(packageScripts(captures, output, pages)));
}
