// GPUI needs WebGPU or WebGL2. The HTML test launcher disables both.
import { spawn, type ChildProcess } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { createInterface } from "node:readline";

function findChrome() {
  const candidates = [
    process.env.DUI_CHROMIUM,
    "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
    "/usr/bin/google-chrome",
    "/usr/bin/chromium",
    "/usr/bin/chromium-browser",
  ].filter((file): file is string => Boolean(file));
  for (const candidate of candidates) {
    if (fs.existsSync(candidate)) return candidate;
  }
  throw new Error("Chrome/Chromium binary not found; set DUI_CHROMIUM");
}

/** Remove a throwaway profile once Chrome is gone: until then its helpers write files back. */
export function removeProfileAfter(chrome: ChildProcess, userDataDir: string) {
  const remove = () => fs.rmSync(userDataDir, { recursive: true, force: true, maxRetries: 3 });
  chrome.once("close", remove);
  process.once("exit", remove);
}

export async function launchChrome(width: number, height: number) {
  const chromeBin = findChrome();
  const userDataDir = fs.mkdtempSync(path.join(os.tmpdir(), "dui-gpui-showcase-"));
  const chrome = spawn(
    chromeBin,
    [
      "--headless",
      ...(process.platform === "linux"
        ? ["--enable-unsafe-swiftshader", "--use-angle=swiftshader"]
        : []),
      "--no-sandbox",
      "--no-first-run",
      "--use-mock-keychain",
      "--password-store=basic",
      "--no-startup-window",
      "--disable-extensions",
      "--disable-dev-shm-usage",
      "--remote-debugging-port=0",
      `--window-size=${width},${height}`,
      "--force-device-scale-factor=1",
      "--hide-scrollbars",
      `--user-data-dir=${userDataDir}`,
    ],
    { stdio: ["ignore", "ignore", "pipe"] },
  );
  removeProfileAfter(chrome, userDataDir);
  const endpoint = await new Promise<URL>((resolve, reject) => {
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
  const { webSocketDebuggerUrl } = (await res.json()) as { webSocketDebuggerUrl: string };
  const ws = new WebSocket(webSocketDebuggerUrl);
  await new Promise<void>((resolve, reject) => {
    ws.addEventListener("open", () => resolve(), { once: true });
    ws.addEventListener("error", () => reject(new Error("ws error")), { once: true });
  });
  let nextId = 1;
  const call = (method: string, params: Record<string, unknown> = {}) =>
    new Promise<Record<string, unknown>>((resolve, reject) => {
      const id = nextId++;
      const onMessage = (event: MessageEvent) => {
        const msg = JSON.parse(String(event.data));
        if (msg.id !== id) return;
        ws.removeEventListener("message", onMessage);
        if (msg.error) reject(new Error(msg.error.message || method));
        else resolve(msg.result ?? {});
      };
      ws.addEventListener("message", onMessage);
      ws.send(JSON.stringify({ id, method, params }));
    });
  const errors: string[] = [];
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
  if (!chrome.pid) throw Error("Missing Chrome process");
  return { chrome, pid: chrome.pid, ws, call, errors };
}
