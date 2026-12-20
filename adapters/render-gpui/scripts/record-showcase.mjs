#!/usr/bin/env node
import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import fs from "node:fs";
import net from "node:net";
import os from "node:os";
import path from "node:path";
import { createInterface } from "node:readline";
import { fileURLToPath } from "node:url";

const adapterRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const dist = path.join(adapterRoot, "target/web");
const evidenceDir = path.join(adapterRoot, "evidence");

function findChrome() {
  const candidates = [
    process.env.DUI_CHROMIUM,
    "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
    "/usr/bin/google-chrome",
    "/usr/bin/chromium",
    "/usr/bin/chromium-browser",
  ].filter(Boolean);
  for (const candidate of candidates) {
    if (fs.existsSync(candidate)) return candidate;
  }
  throw new Error("Chrome/Chromium binary not found; set DUI_CHROMIUM");
}

function delay(ms) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

async function freePort() {
  const server = net.createServer();
  await new Promise((resolve, reject) => {
    server.once("error", reject);
    server.listen(0, "127.0.0.1", resolve);
  });
  const port = server.address().port;
  await new Promise((resolve) => server.close(resolve));
  return port;
}

async function startStaticServer(root) {
  const port = await freePort();
  const child = spawn("python3", ["-m", "http.server", String(port), "--bind", "127.0.0.1"], {
    cwd: root,
    stdio: ["ignore", "ignore", "pipe"],
  });
  const url = `http://127.0.0.1:${port}/index.html`;
  const deadline = Date.now() + 10000;
  while (Date.now() < deadline) {
    try {
      const res = await fetch(url, { signal: AbortSignal.timeout(1000) });
      if (res.ok) return { child, url };
    } catch {}
    await delay(100);
  }
  throw new Error("static server did not answer");
}

async function launchChrome(width, height) {
  const chromeBin = findChrome();
  const userDataDir = fs.mkdtempSync(path.join(os.tmpdir(), "dui-gpui-showcase-"));
  const chrome = spawn(
    chromeBin,
    [
      "--headless",
      "--no-sandbox",
      "--no-first-run",
      "--use-mock-keychain",
      "--password-store=basic",
      "--no-startup-window",
      "--disable-dev-shm-usage",
      "--remote-debugging-port=0",
      `--window-size=${width},${height}`,
      "--force-device-scale-factor=1",
      "--hide-scrollbars",
      `--user-data-dir=${userDataDir}`,
    ],
    { stdio: ["ignore", "ignore", "pipe"] },
  );
  const endpoint = await new Promise((resolve, reject) => {
    const timer = setTimeout(() => reject(new Error("timed out starting DevTools")), 30000);
    createInterface({ input: chrome.stderr }).on("line", (line) => {
      const match = line.match(/^DevTools listening on (ws:\/\/\S+)/);
      if (match) {
        clearTimeout(timer);
        resolve(new URL(match[1]));
      }
    });
  });
  const res = await fetch(`http://${endpoint.host}/json/new?about:blank`, { method: "PUT" });
  const { webSocketDebuggerUrl } = await res.json();
  const ws = new WebSocket(webSocketDebuggerUrl);
  await new Promise((resolve, reject) => {
    ws.addEventListener("open", resolve, { once: true });
    ws.addEventListener("error", () => reject(new Error("ws error")), { once: true });
  });
  let nextId = 1;
  const call = (method, params = {}) =>
    new Promise((resolve, reject) => {
      const id = nextId++;
      const onMessage = (event) => {
        const msg = JSON.parse(String(event.data));
        if (msg.id !== id) return;
        ws.removeEventListener("message", onMessage);
        if (msg.error) reject(new Error(msg.error.message || method));
        else resolve(msg.result ?? {});
      };
      ws.addEventListener("message", onMessage);
      ws.send(JSON.stringify({ id, method, params }));
    });
  const errors = [];
  ws.addEventListener("message", (event) => {
    const msg = JSON.parse(String(event.data));
    if (msg.method === "Network.responseReceived") {
      const r = msg.params.response;
      if (r.status >= 400) errors.push(`HTTP ${r.status} ${r.url}`);
      if (r.mimeType === "image/png" || msg.params.type === "Image") {
        errors.push(`Unexpected PNG ${r.url}`);
      }
    }
    if (msg.method === "Runtime.exceptionThrown") {
      errors.push(msg.params.exceptionDetails.exception?.description ?? "Uncaught exception");
    }
  });
  await call("Page.enable");
  await call("Network.enable");
  await call("Runtime.enable");
  await call("Emulation.setDeviceMetricsOverride", {
    width,
    height,
    deviceScaleFactor: 1,
    mobile: false,
  });
  return { chrome, ws, call, errors, userDataDir };
}

async function evaluate(call, expression, awaitPromise = false) {
  const result = await call("Runtime.evaluate", { expression, returnByValue: true, awaitPromise });
  if (result.exceptionDetails) {
    throw new Error(`eval failed: ${JSON.stringify(result.exceptionDetails)}`);
  }
  return result.result?.value;
}

async function waitForState(call, pred) {
  const deadline = Date.now() + 15000;
  let state;
  while (Date.now() < deadline) {
    const raw = await evaluate(call, 'document.documentElement.getAttribute("data-dui-gpui")');
    if (raw) {
      state = JSON.parse(raw);
      if (pred(state)) {
        await evaluate(
          call,
          "new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)))",
          true,
        );
        await delay(120);
        return state;
      }
    }
    await delay(50);
  }
  throw new Error(`state timeout: ${JSON.stringify(state)}`);
}

async function snap(call, filePath) {
  const { data } = await call("Page.captureScreenshot", {
    format: "png",
    captureBeyondViewport: false,
  });
  fs.writeFileSync(filePath, Buffer.from(data, "base64"));
}

async function captureViewport(baseUrl, width, height, frameDir, frameList) {
  const session = await launchChrome(width, height);
  try {
    const url = new URL(baseUrl);
    url.searchParams.set("manifest", "showcase/projects.json");
    await session.call("Page.navigate", { url: url.href });
    await waitForState(session.call, (s) => s.ready === true && s.activeProject === "workspace");

    const overflow = await evaluate(session.call, "document.documentElement.scrollWidth - innerWidth");
    assert.equal(overflow, 0, `horizontal overflow at ${width}x${height}`);

    const record = async (name, saveAs) => {
      const f = path.join(frameDir, `${String(frameList.length).padStart(2, "0")}-${name}.png`);
      await snap(session.call, f);
      frameList.push({ file: f, width, height });
      if (saveAs) fs.copyFileSync(f, path.join(evidenceDir, saveAs));
    };

    // 1. Workspace overview (real TSX expansion + /billing unverified card)
    await record(
      `ws-overview-${width}`,
      width === 1440 ? "showcase-workspace-1440x920.png" : null,
    );

    // 2. Select /orders -> default -> empty -> error -> filter-open
    await evaluate(session.call, 'window.__duiGpuiDispatch("select", "/orders")');
    await waitForState(session.call, (s) => s.selection?.route === "/orders");
    await record(`ws-orders-default-${width}`);

    await evaluate(session.call, 'window.__duiGpuiDispatch("state", "empty")');
    await waitForState(session.call, (s) => s.state === "empty");
    await record(`ws-orders-empty-${width}`);

    await evaluate(session.call, 'window.__duiGpuiDispatch("state", "error")');
    await waitForState(session.call, (s) => s.state === "error");
    await record(`ws-orders-error-${width}`);

    await evaluate(session.call, 'window.__duiGpuiDispatch("state", "filter-open")');
    await waitForState(session.call, (s) => s.state === "filter open");
    await record(
      `ws-orders-filter-${width}`,
      width === 1440 ? "showcase-state-1440x920.png" : "showcase-mobile-state-390x844.png",
    );

    // 3. Diff tab on Workspace
    await evaluate(session.call, 'window.__duiGpuiDispatch("tab", "diff")');
    await waitForState(session.call, (s) => s.tab === "diff");
    await record(
      `ws-diff-${width}`,
      width === 1440 ? "showcase-diff-1440x920.png" : null,
    );

    // 4. Comments tab on Workspace
    await evaluate(session.call, 'window.__duiGpuiDispatch("tab", "comments")');
    await waitForState(session.call, (s) => s.tab === "comments");
    await record(
      `ws-comments-${width}`,
      width === 1440 ? "showcase-comments-1440x920.png" : "showcase-mobile-comments-390x844.png",
    );

    // 5. Switch project to Dispatch HTML+CSS -> select /collection.html -> toggle declared overlay
    await evaluate(session.call, 'window.__duiGpuiDispatch("project", "dispatch")');
    await waitForState(session.call, (s) => s.activeProject === "dispatch");
    await evaluate(session.call, 'window.__duiGpuiDispatch("select", "/collection.html")');
    await waitForState(session.call, (s) => s.selection?.route === "/collection.html");
    await record(`dispatch-base-${width}`);

    await evaluate(session.call, 'window.__duiGpuiDispatch("overlay", "instructions")');
    await waitForState(session.call, (s) => s.overlay === "instructions");
    await record(
      `dispatch-overlay-${width}`,
      width === 1440 ? "showcase-overlay-1440x920.png" : null,
    );

    assert.deepEqual(session.errors, [], `errors at ${width}x${height}: ${session.errors.join("; ")}`);
  } finally {
    session.ws.close();
    session.chrome.kill("SIGKILL");
    fs.rmSync(session.userDataDir, { recursive: true, force: true });
  }
}

const server = await startStaticServer(dist);
const frameDir = fs.mkdtempSync(path.join(os.tmpdir(), "dui-gpui-video-"));
try {
  const frames = [];
  await captureViewport(server.url, 1440, 920, frameDir, frames);
  await captureViewport(server.url, 390, 844, frameDir, frames);

  // Normalize all frames onto a 1440x920 canvas (centering mobile 390x844 cleanly) and encode MP4.
  const concatLines = [];
  for (let i = 0; i < frames.length; i++) {
    const norm = path.join(frameDir, `norm-${String(i).padStart(2, "0")}.png`);
    execFileSync(
      "ffmpeg",
      [
        "-y",
        "-i",
        frames[i].file,
        "-vf",
        "scale=1440:920:force_original_aspect_ratio=decrease,pad=1440:920:(ow-iw)/2:(oh-ih)/2:color=#171717",
        norm,
      ],
      { stdio: "ignore" },
    );
    concatLines.push(`file '${norm}'`, "duration 0.9");
  }
  concatLines.push(`file '${path.join(frameDir, `norm-${String(frames.length - 1).padStart(2, "0")}.png`)}'`);
  const listFile = path.join(frameDir, "frames.txt");
  fs.writeFileSync(listFile, `${concatLines.join("\n")}\n`);
  const outMp4 = path.join(evidenceDir, "showcase-controls.mp4");
  execFileSync(
    "ffmpeg",
    [
      "-y",
      "-f",
      "concat",
      "-safe",
      "0",
      "-i",
      listFile,
      "-vf",
      "fps=15,format=yuv420p",
      "-c:v",
      "libx264",
      "-crf",
      "24",
      "-movflags",
      "+faststart",
      outMp4,
    ],
    { stdio: "ignore" },
  );
  console.log(
    JSON.stringify({
      frames: frames.length,
      video: outMp4,
      bytes: fs.statSync(outMp4).size,
    }),
  );
} finally {
  server.child.kill("SIGKILL");
  fs.rmSync(frameDir, { recursive: true, force: true });
}
