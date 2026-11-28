// Public fixture: a native page and the mounted source-model card share one token
// file. Body color comes from `@apply` across a local import; the reference uses
// the same custom properties as plain CSS. Painted bar pixels are the composited
// result, not the translucent computed color.
import assert from "node:assert/strict";
import { execFileSync, spawn, type ChildProcess } from "node:child_process";
import { createHash } from "node:crypto";
import {
  closeSync,
  cpSync,
  fsyncSync,
  mkdirSync,
  mkdtempSync,
  openSync,
  readFileSync,
  rmSync,
  writeFileSync,
  writeSync,
} from "node:fs";
import { createServer, type Server } from "node:http";
import { tmpdir } from "node:os";
import { extname, join, resolve } from "node:path";
import { createInterface } from "node:readline";
import { deflateSync, inflateSync } from "node:zlib";
import { findChrome, withChromiumPage, type ChromiumPage } from "./chromium-page.mts";

const root = resolve(import.meta.dirname, "..");
const binary = resolve(process.env.DUI_BIN ?? join(root, "target/debug/dui"));
const evidence = process.env.EVIDENCE_DIR;
const expectFixed = process.env.DOCUMENT_CONTRAST_EXPECT !== "baseline";
const widths = [
  [1440, 920, "desktop-1440"],
  [390, 844, "mobile-390"],
] as const;
const paintBudgetMs = 66;

type Rgb = { r: number; g: number; b: number; a: number };
type Box = { x: number; y: number; w: number; h: number };
type Computed = {
  rootBackground: string;
  rootColor: string;
  bodyBackground: string;
  bodyColor: string;
  text: string;
  bar: string;
  label: string;
  barBox: Box | null;
  fieldBox: Box | null;
};
type Pixels = { bar: Rgb; field: Rgb };

const stage = mkdtempSync(join(tmpdir(), "dui-document-contrast-"));
const project = join(stage, "project");
const home = join(stage, "home");
cpSync(join(root, "fixtures/document-contrast"), project, { recursive: true });
const tokensPath = join(project, "src/tokens.css");
const originalTokens = readFileSync(tokensPath, "utf8");
const inputFiles = ["native.html", "src/tokens.css", "src/bar.css", "src/app.css", "src/App.tsx"];
const env = { ...process.env, HOME: home, DUI_CHROMIUM: "/absent" };
let server: ChildProcess | undefined;
let nativeServer: Server | undefined;

function sha256(bytes: Buffer | string) {
  return createHash("sha256").update(bytes).digest("hex");
}

function fileFacts(path: string) {
  const bytes = readFileSync(path);
  return { path, bytes: bytes.length, sha256: sha256(bytes) };
}

function inputFacts() {
  return inputFiles.map((path) => fileFacts(join(project, path)));
}

function saveText(path: string, text: string) {
  const fd = openSync(path, "w");
  try {
    writeSync(fd, text);
    fsyncSync(fd);
  } finally {
    closeSync(fd);
  }
}

function contentType(path: string) {
  switch (extname(path)) {
    case ".css":
      return "text/css; charset=utf-8";
    case ".html":
      return "text/html; charset=utf-8";
    default:
      return "text/plain; charset=utf-8";
  }
}

function listen(dir: string) {
  const server = createServer((request, response) => {
    const url = new URL(request.url ?? "/", "http://127.0.0.1");
    const relative = decodeURIComponent(url.pathname).replace(/^\/+/, "");
    if (relative.includes("..")) {
      response.writeHead(400);
      response.end();
      return;
    }
    try {
      const bytes = readFileSync(join(dir, relative));
      response.writeHead(200, { "content-type": contentType(relative) });
      response.end(bytes);
    } catch {
      response.writeHead(404);
      response.end();
    }
  });
  return new Promise<{ server: Server; url: string }>((done) => {
    server.listen(0, "127.0.0.1", () => {
      const address = server.address();
      const port = typeof address === "object" && address ? address.port : 0;
      done({ server, url: `http://127.0.0.1:${port}/native.html` });
    });
  });
}

function crc32(data: Buffer) {
  let crc = ~0;
  for (const byte of data) {
    crc ^= byte;
    for (let bit = 0; bit < 8; bit += 1) {
      crc = (crc >>> 1) ^ (crc & 1 ? 0xedb88320 : 0);
    }
  }
  return ~crc >>> 0;
}

function pngChunk(type: string, data: Buffer) {
  const length = Buffer.alloc(4);
  length.writeUInt32BE(data.length);
  const body = Buffer.concat([Buffer.from(type), data]);
  const crc = Buffer.alloc(4);
  crc.writeUInt32BE(crc32(body));
  return Buffer.concat([length, body, crc]);
}

function tinyPng(pixel: Rgb) {
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(1, 0);
  ihdr.writeUInt32BE(1, 4);
  ihdr[8] = 8;
  ihdr[9] = 6;
  const raw = Buffer.from([0, pixel.r, pixel.g, pixel.b, pixel.a]);
  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    pngChunk("IHDR", ihdr),
    pngChunk("IDAT", deflateSync(raw)),
    pngChunk("IEND", Buffer.alloc(0)),
  ]);
}

function decodePng(bytes: Buffer) {
  assert.equal(bytes.subarray(0, 8).toString("hex"), "89504e470d0a1a0a");
  let offset = 8;
  let width = 0;
  let height = 0;
  let colorType = 0;
  const idat: Buffer[] = [];
  while (offset + 8 <= bytes.length) {
    const length = bytes.readUInt32BE(offset);
    const type = bytes.subarray(offset + 4, offset + 8).toString("ascii");
    const data = bytes.subarray(offset + 8, offset + 8 + length);
    offset += 12 + length;
    if (type === "IHDR") {
      width = data.readUInt32BE(0);
      height = data.readUInt32BE(4);
      colorType = data[9];
      assert.equal(data[8], 8);
      assert.notEqual(data[10], 1, "interlaced screenshots are not decoded");
    } else if (type === "IDAT") idat.push(data);
    else if (type === "IEND") break;
  }
  const channels = colorType === 6 ? 4 : colorType === 2 ? 3 : 0;
  assert.ok(channels, `unsupported PNG color type ${colorType}`);
  const inflated = inflateSync(Buffer.concat(idat));
  const stride = width * channels;
  const out = Buffer.alloc(width * height * 4);
  let previous = Buffer.alloc(stride);
  let cursor = 0;
  for (let y = 0; y < height; y += 1) {
    const filter = inflated[cursor];
    cursor += 1;
    const row = Buffer.from(inflated.subarray(cursor, cursor + stride));
    cursor += stride;
    for (let index = 0; index < stride; index += 1) {
      const left = index >= channels ? row[index - channels] : 0;
      const up = previous[index];
      const upLeft = index >= channels ? previous[index - channels] : 0;
      if (filter === 1) row[index] = (row[index] + left) & 255;
      else if (filter === 2) row[index] = (row[index] + up) & 255;
      else if (filter === 3) row[index] = (row[index] + Math.floor((left + up) / 2)) & 255;
      else if (filter === 4) {
        const estimate = left + up - upLeft;
        const distances = [left, up, upLeft].map((value) => Math.abs(estimate - value));
        const nearest =
          distances[0] <= distances[1] && distances[0] <= distances[2]
            ? left
            : distances[1] <= distances[2]
              ? up
              : upLeft;
        row[index] = (row[index] + nearest) & 255;
      }
    }
    for (let x = 0; x < width; x += 1) {
      const source = x * channels;
      const target = (y * width + x) * 4;
      out[target] = row[source];
      out[target + 1] = row[source + 1];
      out[target + 2] = row[source + 2];
      out[target + 3] = channels === 4 ? row[source + 3] : 255;
    }
    previous = row;
  }
  return { width, height, data: out };
}

assert.deepEqual(meanColor(tinyPng({ r: 36, g: 48, b: 68, a: 255 })), {
  r: 36,
  g: 48,
  b: 68,
  a: 255,
});

function meanColor(bytes: Buffer): Rgb {
  const image = decodePng(bytes);
  let r = 0;
  let g = 0;
  let b = 0;
  let a = 0;
  const count = image.width * image.height;
  for (let index = 0; index < count; index += 1) {
    r += image.data[index * 4];
    g += image.data[index * 4 + 1];
    b += image.data[index * 4 + 2];
    a += image.data[index * 4 + 3];
  }
  return { r: r / count, g: g / count, b: b / count, a: a / count };
}

function parseColor(text: string): Rgb {
  const match = text.match(/rgba?\(([^)]+)\)/);
  assert.ok(match, `unparsed color ${text}`);
  const parts = match[1]
    .split(/[,\s/]+/)
    .filter(Boolean)
    .map(Number);
  assert.ok(parts.length >= 3 && parts.every((part) => Number.isFinite(part)));
  return { r: parts[0], g: parts[1], b: parts[2], a: parts.length > 3 ? parts[3] : 1 };
}

function hexColor(hex: string): Rgb {
  return {
    r: Number.parseInt(hex.slice(1, 3), 16),
    g: Number.parseInt(hex.slice(3, 5), 16),
    b: Number.parseInt(hex.slice(5, 7), 16),
    a: 1,
  };
}

function distance(left: Rgb, right: Rgb, alpha = false) {
  const channels = [left.r - right.r, left.g - right.g, left.b - right.b];
  if (alpha) channels.push((left.a - right.a) * 255);
  return Math.max(...channels.map((channel) => Math.abs(channel)));
}

function luminance(color: Rgb) {
  const channel = (value: number) => {
    const raw = value / 255;
    return raw <= 0.04045 ? raw / 12.92 : ((raw + 0.055) / 1.055) ** 2.4;
  };
  return 0.2126 * channel(color.r) + 0.7152 * channel(color.g) + 0.0722 * channel(color.b);
}

function contrast(left: Rgb, right: Rgb) {
  const [hi, lo] = [luminance(left), luminance(right)].sort((a, b) => b - a);
  return (hi + 0.05) / (lo + 0.05);
}

function surfaceHex(text: string) {
  const match = text.match(/--surface:\s*(#[0-9a-fA-F]{6})/);
  assert.ok(match, "tokens.css has no --surface");
  return match[1];
}

function swapSurface(text: string) {
  const current = surfaceHex(text);
  const alternate = text.match(/alternate-surface:\s*(#[0-9a-fA-F]{6})/);
  assert.ok(alternate, "tokens.css has no alternate-surface");
  return text
    .replace(`--surface: ${current}`, `--surface: ${alternate[1]}`)
    .replace(`alternate-surface: ${alternate[1]}`, `alternate-surface: ${current}`);
}

function nearestRank(sorted: number[], percentile: number) {
  return sorted[Math.ceil((percentile / 100) * sorted.length) - 1];
}

function summarize(samples: number[], misses: number) {
  const sorted = [...samples].sort((a, b) => a - b);
  const mid = sorted.length / 2;
  const median =
    sorted.length % 2 === 0 ? (sorted[mid - 1] + sorted[mid]) / 2 : sorted[Math.floor(mid)];
  return {
    count: samples.length,
    misses,
    medianMs: Number(median.toFixed(1)),
    p95Ms: Number(nearestRank(sorted, 95).toFixed(1)),
    samplesMs: samples.map((sample) => Number(sample.toFixed(1))),
  };
}

async function evaluate<T>(page: ChromiumPage, expression: string): Promise<T> {
  const result = (await page.call("Runtime.evaluate", {
    expression,
    returnByValue: true,
    awaitPromise: true,
  })) as { result?: { value?: T } };
  return result.result?.value as T;
}

function readExpression(mounted: boolean) {
  const lookup = mounted
    ? `const frame = document.querySelector('.approximate-model-content');
       const root = frame && frame.shadowRoot;
       const scope = root;
       const body = root && root.querySelector('.dui-document-body');
       const rootEl = frame;`
    : `const scope = document;
       const body = document.body;
       const rootEl = document.documentElement;`;
  return `(() => {
    ${lookup}
    const bar = scope && scope.querySelector('[data-part="bar"]');
    const field = scope && scope.querySelector('[data-part="field"]');
    const text = scope && scope.querySelector('p');
    if (!body || !bar || !field || !text || !rootEl) return null;
    const box = (el) => {
      const rect = el.getBoundingClientRect();
      return { x: rect.x + scrollX, y: rect.y + scrollY, w: rect.width, h: rect.height };
    };
    const rootStyle = getComputedStyle(rootEl);
    const bodyStyle = getComputedStyle(body);
    return {
      rootBackground: rootStyle.backgroundColor,
      rootColor: rootStyle.color,
      bodyBackground: bodyStyle.backgroundColor,
      bodyColor: bodyStyle.color,
      text: getComputedStyle(text).color,
      bar: getComputedStyle(bar).backgroundColor,
      label: text.textContent || '',
      barBox: box(bar),
      fieldBox: box(field)
    };
  })()`;
}

async function screenshot(
  page: ChromiumPage,
  clip?: { x: number; y: number; width: number; height: number },
) {
  const shot = (await page.call("Page.captureScreenshot", {
    format: "png",
    captureBeyondViewport: true,
    ...(clip ? { clip: { ...clip, scale: 1 } } : {}),
  })) as { data?: string };
  return Buffer.from(String(shot.data), "base64");
}

function interior(box: Box) {
  assert.ok(box.w >= 4 && box.h >= 4, `sample box is too small: ${JSON.stringify(box)}`);
  const marginX = Math.max(1, Math.floor(box.w * 0.25));
  const marginY = Math.max(1, Math.floor(box.h * 0.25));
  return {
    x: box.x + marginX,
    y: box.y + marginY,
    width: Math.max(1, box.w - marginX * 2),
    height: Math.max(1, box.h - marginY * 2),
  };
}

async function painted(page: ChromiumPage, computed: Computed): Promise<Pixels> {
  assert.ok(computed.barBox && computed.fieldBox);
  const bar = meanColor(await screenshot(page, interior(computed.barBox)));
  const field = meanColor(await screenshot(page, interior(computed.fieldBox)));
  return { bar, field };
}

async function openViewer(
  page: ChromiumPage,
  url: string,
  screen: string,
  width: number,
  height: number,
) {
  const target = new URL(url);
  target.searchParams.set("view", "overview");
  target.searchParams.set("screen", screen);
  target.searchParams.set("width", String(width));
  target.searchParams.set("height", String(height));
  await page.call("Emulation.setDeviceMetricsOverride", {
    width,
    height,
    deviceScaleFactor: 1,
    mobile: width < 600,
  });
  await page.call("Page.navigate", { url: String(target) });
}

async function waitComputed(page: ChromiumPage, mounted: boolean, timeout: number) {
  const start = performance.now();
  for (;;) {
    const computed = await evaluate<Computed | null>(page, readExpression(mounted));
    if (
      computed &&
      computed.label.trim() === "Paper" &&
      computed.barBox &&
      computed.barBox.h >= 4 &&
      computed.fieldBox &&
      computed.fieldBox.h >= 4
    ) {
      return computed;
    }
    if (performance.now() - start > timeout) {
      throw new Error(`page did not show the fixture; last=${JSON.stringify(computed)}`);
    }
    await new Promise((resolvePromise) => setTimeout(resolvePromise, 40));
  }
}

async function waitForSurface(page: ChromiumPage, expected: Rgb, timeout: number) {
  const start = performance.now();
  for (;;) {
    const computed = await evaluate<Computed | null>(page, readExpression(true));
    if (computed && distance(parseColor(computed.bodyBackground), expected) <= 2) {
      await evaluate(
        page,
        "new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)))",
      );
      const paintedNow = await evaluate<Computed | null>(page, readExpression(true));
      if (paintedNow && distance(parseColor(paintedNow.bodyBackground), expected) <= 2) return true;
    }
    if (performance.now() - start > timeout) return false;
    await new Promise((resolvePromise) => setTimeout(resolvePromise, 5));
  }
}

try {
  const mapped = JSON.parse(
    execFileSync(binary, ["map", project], {
      env,
      encoding: "utf8",
      maxBuffer: 20 * 1024 * 1024,
    }),
  ) as { output: string };
  const archive = mapped.output;
  const model = JSON.parse(readFileSync(join(archive, "source-model.json"), "utf8")) as {
    screens?: { id: string }[];
    documentStyle?: {
      body?: { style?: { property: string; value: { kind: string; value?: string } }[] };
    };
  };
  const screen = model.screens?.[0]?.id;
  assert.ok(screen, "fixture has no screen");
  const archivedBody = Object.fromEntries(
    (model.documentStyle?.body?.style ?? [])
      .filter((declaration) => !("when" in declaration))
      .map((declaration) => [declaration.property, declaration.value]),
  );

  server = spawn(binary, ["serve", archive], { env, stdio: ["ignore", "pipe", "pipe"] });
  const url = await new Promise<string>((done, fail) => {
    let settled = false;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const finish = (callback: () => void) => {
      if (settled) return;
      settled = true;
      clearTimeout(timer);
      callback();
    };
    timer = setTimeout(() => finish(() => fail(new Error("dui serve timed out"))), 20_000);
    let stderr = "";
    server?.stderr?.on("data", (chunk: Buffer) => {
      stderr = (stderr + chunk.toString()).slice(-2000);
    });
    createInterface({ input: server!.stdout! }).on("line", (line) => {
      const match = line.match(/http:\/\/127\.0\.0\.1:\d+/);
      if (match) finish(() => done(match[0]));
    });
    server?.once("exit", (code) => {
      finish(() => fail(new Error(`dui serve exited ${code}: ${stderr}`)));
    });
  });

  const hosted = await listen(project);
  nativeServer = hosted.server;
  const nativeUrl = hosted.url;
  const inputs = inputFacts();
  const runs: {
    name: string;
    width: number;
    height: number;
    inputs: ReturnType<typeof inputFacts>;
    native: Computed;
    mounted: Computed;
    nativePixels: Pixels;
    mountedPixels: Pixels;
    contrast: { native: number; mounted: number };
    artifacts: Record<string, { bytes: number; sha256: string }>;
    saves:
      | (ReturnType<typeof summarize> & {
          edits: { index: number; bytes: number; sha256: string }[];
        })
      | null;
  }[] = [];
  const failures: string[] = [];
  const check = (condition: boolean, message: string) => {
    if (!condition) failures.push(message);
  };
  let chromeCascade: Awaited<ReturnType<typeof verifyChromeCascade>> | undefined;

  await withChromiumPage(async (page) => {
    chromeCascade = await verifyChromeCascade(page);
    check(
      distance(chromeCascade.importantDark.color, hexColor("#dd0000")) <= 1,
      `dark media lost to a weaker color: ${JSON.stringify(chromeCascade.importantDark)}`,
    );
    check(
      distance(chromeCascade.importantDark.background, hexColor("#001122")) <= 1,
      `dark-only background missing: ${JSON.stringify(chromeCascade.importantDark)}`,
    );
    check(
      distance(chromeCascade.bodyVariable.color, hexColor("#abcdef")) <= 1,
      `root theme overrode a body variable: ${JSON.stringify(chromeCascade.bodyVariable)}`,
    );
    for (const [width, height, name] of widths) {
      saveText(tokensPath, originalTokens);
      const widthInputs = inputFacts();
      check(
        JSON.stringify(widthInputs) === JSON.stringify(inputs),
        `${name} inputs differ from the shared fixture bytes`,
      );
      await page.call("Emulation.setDeviceMetricsOverride", {
        width,
        height,
        deviceScaleFactor: 1,
        mobile: width < 600,
      });
      await page.call("Page.navigate", { url: nativeUrl });
      const native = await waitComputed(page, false, 10_000);
      const nativePixels = await painted(page, native);
      const artifacts: Record<string, { bytes: number; sha256: string }> = {};
      const keep = async (
        fileName: string,
        clip?: { x: number; y: number; width: number; height: number },
      ) => {
        const bytes = await screenshot(page, clip);
        artifacts[fileName] = { bytes: bytes.length, sha256: sha256(bytes) };
        if (evidence) {
          mkdirSync(evidence, { recursive: true });
          writeFileSync(join(evidence, fileName), bytes);
        }
        return bytes;
      };
      await keep(`native-${name}.png`);
      await keep(`native-bar-${name}.png`, interior(native.barBox!));
      await keep(`native-field-${name}.png`, interior(native.fieldBox!));

      await openViewer(page, url, screen, width, height);
      const mounted = await waitComputed(page, true, 20_000);
      const mountedPixels = await painted(page, mounted);
      await keep(`mounted-${name}.png`);
      await keep(`mounted-bar-${name}.png`, interior(mounted.barBox!));
      await keep(`mounted-field-${name}.png`, interior(mounted.fieldBox!));

      let saves:
        | (ReturnType<typeof summarize> & {
            edits: { index: number; bytes: number; sha256: string }[];
          })
        | null = null;
      if (expectFixed) {
        const samples: number[] = [];
        const edits: { index: number; bytes: number; sha256: string }[] = [];
        let misses = 0;
        let tokens = originalTokens;
        let previousHash = sha256(originalTokens);
        for (let index = 0; index < 10; index += 1) {
          tokens = swapSurface(tokens);
          const expected = hexColor(surfaceHex(tokens));
          const started = performance.now();
          saveText(tokensPath, tokens);
          const saw = await waitForSurface(page, expected, 2_000);
          samples.push(performance.now() - started);
          const saved = readFileSync(tokensPath);
          const digest = sha256(saved);
          edits.push({ index, bytes: saved.length, sha256: digest });
          check(saved.toString() === tokens, `${name} edit ${index} was not the bytes written`);
          check(digest !== previousHash, `${name} edit ${index} did not change the file`);
          previousHash = digest;
          if (!saw) {
            misses += 1;
            const recovered = await waitForSurface(page, expected, 8_000);
            if (!recovered) {
              misses += 10 - samples.length;
              while (samples.length < 10) samples.push(10_000);
              break;
            }
          }
        }
        saves = { ...summarize(samples, misses), edits };
        check(saves.count === 10, `${name} saved ${saves.count} edits`);
        check(saves.misses === 0, `${name} missed ${saves.misses} imported CSS edits`);
        check(
          saves.p95Ms <= paintBudgetMs,
          `${name} p95 ${saves.p95Ms} ms exceeds ${paintBudgetMs} ms`,
        );
      }

      const nativeContrast = contrast(parseColor(native.text), nativePixels.field);
      const mountedContrast = contrast(parseColor(mounted.text), mountedPixels.field);
      if (expectFixed) {
        check(
          distance(parseColor(mounted.bodyBackground), parseColor(native.bodyBackground)) <= 2,
          `${name} body background ${mounted.bodyBackground} vs ${native.bodyBackground}`,
        );
        check(
          distance(parseColor(mounted.text), parseColor(native.text)) <= 2,
          `${name} text ${mounted.text} vs ${native.text}`,
        );
        check(
          distance(parseColor(mounted.bar), parseColor(native.bar), true) <= 2,
          `${name} bar ${mounted.bar} vs ${native.bar}`,
        );
        check(
          distance(mountedPixels.field, nativePixels.field) <= 18,
          `${name} field pixels ${JSON.stringify({ mountedPixels, nativePixels })}`,
        );
        check(
          distance(mountedPixels.bar, nativePixels.bar) <= 18,
          `${name} bar pixels ${JSON.stringify({ mountedPixels, nativePixels })}`,
        );
        check(
          distance(nativePixels.bar, nativePixels.field) > 8,
          `${name} native bar blends into the field`,
        );
        check(
          distance(mountedPixels.bar, mountedPixels.field) > 8,
          `${name} mounted bar blends into the field`,
        );
        check(
          Math.abs(nativeContrast - mountedContrast) <= 0.4,
          `${name} contrast ${nativeContrast} vs ${mountedContrast}`,
        );
        const archivedBackground = archivedBody.background;
        check(archivedBackground?.kind === "color", `${name} archived background is not a color`);
        check(Boolean(archivedBackground?.value), `${name} archived background has no value`);
        if (archivedBackground?.value) {
          check(
            distance(hexColor(archivedBackground.value), parseColor(native.bodyBackground)) <= 2,
            `${name} archive ${archivedBackground.value} vs native ${native.bodyBackground}`,
          );
        }
      }
      runs.push({
        name,
        width,
        height,
        inputs: widthInputs,
        native,
        mounted,
        nativePixels,
        mountedPixels,
        contrast: {
          native: Number(nativeContrast.toFixed(2)),
          mounted: Number(mountedContrast.toFixed(2)),
        },
        artifacts,
        saves,
      });
      saveText(tokensPath, originalTokens);
    }
  });

  const barHashes = runs.map((run) => run.artifacts[`mounted-bar-${run.name}.png`]?.sha256);
  const report = {
    ok: failures.length === 0,
    mode: expectFixed ? "fixed" : "baseline",
    fixture: "fixtures/document-contrast",
    inputs,
    inputBytesMatchAcrossWidths: runs.every(
      (run) => JSON.stringify(run.inputs) === JSON.stringify(inputs),
    ),
    mountedBarSha256: barHashes,
    mountedBarBytesMatchAcrossWidths: barHashes.length === 2 && barHashes[0] === barHashes[1],
    chromeCascade,
    chrome: execFileSync(findChrome(), ["--version"], { encoding: "utf8" }).trim(),
    platform: process.platform,
    archivedBody,
    budgetMs: paintBudgetMs,
    failures,
    runs,
  };
  if (evidence) {
    writeFileSync(join(evidence, "results.json"), JSON.stringify(report, null, 2));
    const lines = [
      "# Document contrast",
      "",
      "Public fixture `fixtures/document-contrast`. The native page and the source share `src/tokens.css` and `src/bar.css`. The source body color is `@apply bg-paper text-ink` through `@theme inline`; the native page sets `background-color: var(--surface)` and `color: var(--ink)`.",
      "",
      `| Viewport | Native body | Mounted body | Native bar px | Mounted bar px | Native field px | Mounted field px | Contrast native / mounted | Edits median / p95 |`,
      `| --- | --- | --- | --- | --- | --- | --- | ---: | ---: |`,
    ];
    const px = (color: Rgb) =>
      `${Math.round(color.r)},${Math.round(color.g)},${Math.round(color.b)}`;
    for (const run of runs) {
      const edits = run.saves
        ? `${run.saves.medianMs} / ${run.saves.p95Ms} ms (${run.saves.misses} misses)`
        : "not timed";
      lines.push(
        `| ${run.width}×${run.height} | ${run.native.bodyBackground} | ${run.mounted.bodyBackground} | ${px(run.nativePixels.bar)} | ${px(run.mountedPixels.bar)} | ${px(run.nativePixels.field)} | ${px(run.mountedPixels.field)} | ${run.contrast.native} / ${run.contrast.mounted} | ${edits} |`,
      );
    }
    lines.push("");
    lines.push("Input files are the same bytes at both widths.");
    lines.push("");
    for (const file of inputs) {
      lines.push(`- \`${file.path}\` ${file.bytes} bytes ${file.sha256}`);
    }
    lines.push("");
    if (failures.length) {
      lines.push("Failures:");
      lines.push("");
      for (const failure of failures) lines.push(`- ${failure}`);
      lines.push("");
    }
    writeFileSync(join(evidence, "README.md"), lines.join("\n"));
    mkdirSync(join(evidence, "inputs"), { recursive: true });
    for (const file of inputFiles) {
      const destination = join(evidence, "inputs", file);
      mkdirSync(join(destination, ".."), { recursive: true });
      writeFileSync(destination, readFileSync(join(project, file)));
    }
  }
  console.log(JSON.stringify(report));
  if (failures.length) {
    throw new Error(failures.join("\n"));
  }
} finally {
  server?.kill("SIGTERM");
  nativeServer?.close();
  rmSync(stage, { recursive: true, force: true });
}

async function verifyChromeCascade(page: ChromiumPage) {
  await page.call("Emulation.setDeviceMetricsOverride", {
    width: 800,
    height: 600,
    deviceScaleFactor: 1,
    mobile: false,
  });
  await page.call("Emulation.setEmulatedMedia", {
    features: [{ name: "prefers-color-scheme", value: "dark" }],
  });
  const important = `<!doctype html><style>
    body { margin: 0; color: #dd0000 !important; }
    @media (prefers-color-scheme: dark) {
      body { color: #0000dd; background-color: #001122; }
    }
  </style><p>Paper</p>`;
  const importantDark = await readBodyColors(
    page,
    `data:text/html,${encodeURIComponent(important)}`,
  );
  const inherited = `<!doctype html><html class="dark"><head><style>
    :root { --ink: #111111; }
    html.dark { --ink: #eeeeee; }
    body { --ink: #abcdef; color: var(--ink); margin: 0; }
  </style></head><body><p>Paper</p></body></html>`;
  const bodyVariable = await readBodyColors(
    page,
    `data:text/html,${encodeURIComponent(inherited)}`,
  );
  await page.call("Emulation.setEmulatedMedia", { features: [] });
  return { importantDark, bodyVariable };
}

async function readBodyColors(page: ChromiumPage, url: string) {
  await page.call("Page.navigate", { url });
  const start = performance.now();
  for (;;) {
    const value = await evaluate<{ color?: string; background?: string } | null>(
      page,
      `(() => {
        const body = document.body;
        if (!body || !(body.innerText || '').includes('Paper')) return null;
        const style = getComputedStyle(body);
        return { color: style.color, background: style.backgroundColor };
      })()`,
    );
    if (value?.color && value.background) {
      return { color: parseColor(value.color), background: parseColor(value.background) };
    }
    if (performance.now() - start > 5_000) {
      throw new Error(`cascade page did not paint: ${JSON.stringify(value)}`);
    }
    await new Promise((resolvePromise) => setTimeout(resolvePromise, 20));
  }
}
