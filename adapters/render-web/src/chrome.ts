import { spawn, type ChildProcessByStdio } from "node:child_process";
import { existsSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import type { Readable } from "node:stream";

type CdpResult = Record<string, any>;

type Pending = {
  resolve: (value: CdpResult) => void;
  reject: (error: Error) => void;
  timeout: NodeJS.Timeout;
};

export type ChromePage = {
  targetId: string;
  sessionId: string;
};

const CHROME_CANDIDATES = [
  process.env.DUI_CHROME,
  process.env.CHROME_PATH,
  "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
  "/Applications/Chromium.app/Contents/MacOS/Chromium",
  "/usr/bin/google-chrome",
  "/usr/bin/google-chrome-stable",
  "/usr/bin/chromium",
  "/usr/bin/chromium-browser",
].filter((value): value is string => Boolean(value));

export function chromeExecutable(): string {
  const found = CHROME_CANDIDATES.find((path) => path.includes("/") && existsSync(path));
  if (found) return found;
  return "google-chrome";
}

type ChromeProcess = ChildProcessByStdio<null, Readable, Readable>;

export class ChromeCdp {
  private process: ChromeProcess;
  private socket: WebSocket;
  private nextId = 1;
  private pending = new Map<number, Pending>();
  private listeners = new Map<string, Set<(message: CdpResult) => void>>();
  private profile: string;

  private constructor(process: ChromeProcess, socket: WebSocket, profile: string) {
    this.process = process;
    this.socket = socket;
    this.profile = profile;
    // Chrome can exit before acknowledging Browser.close. No reply can arrive
    // after disconnect, so settle outstanding commands without the 45s wait.
    socket.addEventListener("close", () => {
      for (const { timeout, reject } of this.pending.values()) {
        clearTimeout(timeout);
        reject(new Error("DevTools WebSocket closed"));
      }
      this.pending.clear();
    });
  }

  static async launch(options: { scrollbars?: "hidden" | "classic" } = {}): Promise<ChromeCdp> {
    const executable = chromeExecutable();
    const profile = mkdtempSync(join(tmpdir(), "dui-render-web-chrome-"));
    const scrollbars = options.scrollbars ?? "hidden";
    const args = [
      "--headless",
      ...(process.platform === "linux" ? ["--no-sandbox", "--disable-dev-shm-usage"] : []),
      "--remote-debugging-port=0",
      `--user-data-dir=${profile}`,
      "--no-first-run",
      "--use-mock-keychain",
      "--password-store=basic",
      "--disable-background-networking",
      "--disable-component-update",
      "--disable-extensions",
      "--disable-sync",
      "--disable-translate",
      "--force-device-scale-factor=1",
      // Hidden scrollbars keep ordinary captures free of overlay indicators, but they
      // also zero classic gutter space. Classic scrollbars are the only configuration
      // where gutter reservation and indicator paint are both visible in a capture.
      ...(scrollbars === "classic"
        ? ["--disable-features=OverlayScrollbar"]
        : ["--hide-scrollbars"]),
      "--mute-audio",
      "--allow-file-access-from-files",
      "about:blank",
    ];
    const child = spawn(executable, args, { stdio: ["ignore", "pipe", "pipe"] });
    const wsUrl = await new Promise<string>((resolve, reject) => {
      let stderr = "";
      // A cold first start on a CI runner (fresh profile, font cache build) can take well
      // over 10 s before Chrome prints its DevTools endpoint; this only bounds a hung start.
      const timeout = setTimeout(
        () => reject(new Error(`Chrome did not expose DevTools: ${stderr}`)),
        60000,
      );
      child.stderr.on("data", (chunk: Buffer) => {
        stderr += chunk.toString();
        const match = stderr.match(/DevTools listening on (ws:\/\/\S+)/);
        if (match) {
          clearTimeout(timeout);
          resolve(match[1]);
        }
      });
      child.once("exit", (code) =>
        reject(new Error(`Chrome exited before DevTools (${code}): ${stderr}`)),
      );
    });
    const socket = new WebSocket(wsUrl);
    await new Promise<void>((resolve, reject) => {
      socket.addEventListener("open", () => resolve(), { once: true });
      socket.addEventListener("error", () => reject(new Error("DevTools WebSocket failed")), {
        once: true,
      });
    });
    const cdp = new ChromeCdp(child, socket, profile);
    socket.addEventListener("message", (event) => cdp.receive(String(event.data)));
    return cdp;
  }

  private receive(text: string): void {
    const message = JSON.parse(text) as CdpResult;
    if (typeof message.id === "number") {
      const pending = this.pending.get(message.id);
      if (!pending) return;
      this.pending.delete(message.id);
      clearTimeout(pending.timeout);
      if (message.error)
        pending.reject(new Error(`${message.error.message}: ${message.error.data ?? ""}`));
      else pending.resolve(message.result ?? {});
      return;
    }
    const key = `${message.sessionId ?? ""}:${message.method}`;
    for (const listener of this.listeners.get(key) ?? []) listener(message.params ?? {});
  }

  send(method: string, params: CdpResult = {}, sessionId?: string): Promise<CdpResult> {
    if (this.socket.readyState !== WebSocket.OPEN)
      return Promise.reject(new Error("DevTools WebSocket closed"));
    const id = this.nextId;
    this.nextId += 1;
    const message: CdpResult = { id, method, params };
    if (sessionId) message.sessionId = sessionId;
    this.socket.send(JSON.stringify(message));
    return new Promise((resolve, reject) => {
      const timeout = setTimeout(() => {
        if (this.pending.delete(id)) reject(new Error(`CDP timeout in ${method}`));
      }, 45000);
      this.pending.set(id, { resolve, reject, timeout });
    });
  }

  once(method: string, sessionId: string, listener: (message: CdpResult) => void): void {
    const key = `${sessionId}:${method}`;
    const set = this.listeners.get(key) ?? new Set();
    const onceListener = (message: CdpResult) => {
      set.delete(onceListener);
      listener(message);
    };
    set.add(onceListener);
    this.listeners.set(key, set);
  }

  on(method: string, sessionId: string, listener: (message: CdpResult) => void): void {
    const key = `${sessionId}:${method}`;
    const set = this.listeners.get(key) ?? new Set();
    set.add(listener);
    this.listeners.set(key, set);
  }

  async page(
    width: number,
    height: number,
    colorScheme: "light" | "dark" = "light",
  ): Promise<ChromePage> {
    const created = await this.send("Target.createTarget", { url: "about:blank" });
    const targetId = String(created.targetId);
    const attached = await this.send("Target.attachToTarget", { targetId, flatten: true });
    const sessionId = String(attached.sessionId);
    const page = { targetId, sessionId };
    await this.send("Page.enable", {}, sessionId);
    await this.send("Runtime.enable", {}, sessionId);
    // Pin the media feature before any navigation or renderer script runs. Without this
    // target-scoped emulation headless Chrome inherits the host OS appearance.
    await this.send(
      "Emulation.setEmulatedMedia",
      { features: [{ name: "prefers-color-scheme", value: colorScheme }] },
      sessionId,
    );
    await this.send(
      "Emulation.setDeviceMetricsOverride",
      {
        width,
        height,
        deviceScaleFactor: 1,
        mobile: false,
        screenWidth: width,
        screenHeight: height,
      },
      sessionId,
    );
    return page;
  }

  async navigate(page: ChromePage, url: string): Promise<void> {
    const loaded = new Promise<void>((resolve) => {
      this.once("Page.loadEventFired", page.sessionId, () => resolve());
    });
    await this.send("Page.navigate", { url }, page.sessionId);
    await loaded;
  }

  async evaluate(page: ChromePage, expression: string, awaitPromise = false): Promise<unknown> {
    const result = await this.send(
      "Runtime.evaluate",
      { expression, awaitPromise, returnByValue: true },
      page.sessionId,
    );
    if (result.exceptionDetails) {
      throw new Error(`page evaluation failed: ${JSON.stringify(result.exceptionDetails)}`);
    }
    return result.result?.value;
  }

  async screenshot(page: ChromePage): Promise<Buffer> {
    const result = await this.send(
      "Page.captureScreenshot",
      { format: "png", fromSurface: true, captureBeyondViewport: false },
      page.sessionId,
    );
    return Buffer.from(String(result.data), "base64");
  }

  async closePage(page: ChromePage): Promise<void> {
    await this.send("Target.closeTarget", { targetId: page.targetId }).catch(() => undefined);
  }

  async close(): Promise<void> {
    try {
      await this.send("Browser.close");
    } catch {
      this.process.kill("SIGTERM");
    }
    this.socket.close();
    if (this.process.exitCode === null && this.process.signalCode === null) {
      await new Promise<void>((resolve) => {
        const finish = () => {
          clearTimeout(timeout);
          this.process.off("exit", finish);
          resolve();
        };
        const timeout = setTimeout(finish, 2000);
        this.process.once("exit", finish);
      });
    }
    // A browser helper can inherit the pipes and outlive Chrome. The runner
    // has finished reading them and must not wait for the helper to exit.
    this.process.stdout.destroy();
    this.process.stderr.destroy();
    rmSync(this.profile, { recursive: true, force: true });
  }
}
