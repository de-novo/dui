// The explicit verification path may launch a disposable browser. Only use
// the generated, local map fixtures from viewer-load here.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { withChromiumPage } from "./chromium-page.mts";

export function sessionBytes(table: string, server: number, browser: number) {
  const processes = new Map<number, { parent: number; bytes: number }>();
  for (const row of table.trim().split("\n")) {
    const match = /^\s*(\d+)\s+(\d+)\s+(\d+)\s*$/.exec(row);
    assert.ok(match, "Malformed ps sample");
    const [, pid, parent, rss] = match.map(Number);
    assert.ok(!processes.has(pid));
    processes.set(pid, { parent, bytes: rss * 1024 });
  }
  const included = new Set([server, browser]);
  assert.ok(server !== browser && server > 0 && browser > 0);
  for (const id of included) assert.ok(processes.get(id)?.bytes, "Viewer process is missing");
  for (const id of included) {
    for (const [child, p] of processes) if (p.parent === id) included.add(child);
  }
  assert.ok(
    [...processes.values()].some((p) => p.parent === browser && p.bytes > 0),
    "No browser children",
  );
  let bytes = 0;
  for (const id of included) bytes += processes.get(id)?.bytes ?? 0;
  assert.ok(Number.isSafeInteger(bytes));
  return bytes;
}

type Point = { ms: number; x: number; zoom: number };
export function motionFps(points: Point[], kind: "pan" | "zoom") {
  assert.ok(points.length >= 2 && points[0].ms === 0);
  let frames = 0;
  for (const [i, point] of points.entries()) {
    assert.ok([point.ms, point.x, point.zoom].every(Number.isFinite) && point.zoom > 0);
    if (!i) continue;
    const prev = points[i - 1];
    assert.ok(point.ms > prev.ms);
    if (kind === "pan") assert.equal(point.zoom, prev.zoom);
    if (kind === "pan" ? point.x !== prev.x : point.zoom !== prev.zoom) frames++;
  }
  const elapsed = points[points.length - 1].ms;
  assert.ok(elapsed >= 2000 && frames > 0, "Missing camera movement");
  return (frames * 1000) / elapsed;
}

// Serialized into the page. Observe the rendered subtree and transforms,
// including delayed frames, without depending on application internals.
async function exercise(screens: number) {
  const frame = () => new Promise<number>((done) => requestAnimationFrame(done));
  const selector = ".react-flow__node";
  const start = performance.now();
  const visible = () => {
    const cards: HTMLElement[] = [];
    for (const card of document.querySelectorAll<HTMLElement>(selector)) {
      const { left, top, width, height } = card.getBoundingClientRect();
      const x = left + width / 2,
        y = top + height / 2;
      const hit = document.elementFromPoint(x, y);
      if (
        width < 1 ||
        height < 1 ||
        !(card.contains(hit) || hit?.matches(".denovo-map-stage canvas"))
      )
        continue;
      const id = card.dataset.id?.match(/^route:\/view-(\d+)\.html$/)?.[1];
      const content = card.querySelector(".approximate-model-content")?.shadowRoot;
      if (
        id &&
        content?.textContent?.includes("Screen " + id + "Record 0") &&
        content.textContent.includes("Record 59")
      )
        cards.push(card);
      if (cards.length === 3) break;
    }
    return cards;
  };
  while (document.querySelectorAll(selector).length !== screens || visible().length < 2) {
    if (performance.now() - start > 60000)
      throw Error("Missing rendered cards on " + screens + " screens");
    await new Promise((done) => setTimeout(done, 100));
  }
  const switchMs: number[] = [];
  for (let i = 0; i < 12; i++) {
    const card = visible().find((c) => !c.classList.contains("selected-screen"));
    if (!card) throw Error("No visible new target");
    const r = card.getBoundingClientRect();
    const clientX = r.left + r.width / 2,
      clientY = r.top + r.height / 2;
    const target = document.elementFromPoint(clientX, clientY);
    if (!target) throw Error("Card not reachable");
    const t = performance.now();
    for (const type of ["pointerdown", "pointerup", "click"])
      target.dispatchEvent(
        new PointerEvent(type, {
          clientX,
          clientY,
          bubbles: true,
          cancelable: true,
          pointerType: "mouse",
          isPrimary: true,
          button: 0,
          buttons: type === "pointerdown" ? 1 : 0,
        }),
      );
    do {
      await frame();
      if (performance.now() - t > 5000) throw Error("Selection did not change");
    } while (!card.classList.contains("selected-screen"));
    await frame();
    if (
      !visible().includes(card) ||
      document.querySelectorAll(selector + ".selected-screen").length !== 1
    )
      throw Error("Unconfirmed card switch");
    switchMs.push(performance.now() - t);
  }
  const plane = document.querySelector<HTMLElement>(".map-card-plane-content");
  const stage = document.querySelector<HTMLElement>(".denovo-map-stage");
  if (!plane || !stage) throw Error("No map");
  const rect = stage.getBoundingClientRect();
  async function trace(ctrlKey: boolean) {
    const points: Point[] = [];
    const t = await frame();
    let now = t;
    for (;;) {
      const { a: zoom, e: x } = new DOMMatrixReadOnly(getComputedStyle(plane!).transform);
      points.push({ ms: now - t, x, zoom });
      if (now - t >= 2000) break;
      const delta = Math.floor((now - t) / 250) % 2 === 0 ? -4 : 4;
      stage!.dispatchEvent(
        new WheelEvent("wheel", {
          ctrlKey,
          clientX: rect.left + rect.width / 2,
          clientY: rect.top + rect.height / 2,
          deltaX: ctrlKey ? 0 : delta,
          deltaY: ctrlKey ? delta : 0,
          bubbles: true,
          cancelable: true,
        }),
      );
      now = await frame();
    }
    return points;
  }
  const pan = await trace(false);
  const zoom = await trace(true);
  // Do not credit a fast foreground if deferred work lost cards. Keep RSS
  // sampling active through the last preview, including any final drain.
  while (document.querySelector(".approximate-model-content[aria-busy=true]")) {
    if (performance.now() - start > 60000) throw Error("Preview work did not drain");
    await frame();
  }
  const rendered = new Set<number>();
  for (const card of document.querySelectorAll<HTMLElement>(selector)) {
    const id = Number(card.dataset.id?.match(/^route:\/view-(\d+)\.html$/)?.[1]);
    const content = card.querySelector(".approximate-model-content")?.shadowRoot;
    const items = content?.querySelectorAll("li");
    if (
      !Number.isInteger(id) ||
      id < 0 ||
      id >= screens ||
      rendered.has(id) ||
      content?.querySelector("h1")?.textContent !== "Screen " + id ||
      items?.length !== 60 ||
      items[0].textContent !== "Record 0" ||
      items[59].textContent !== "Record 59"
    )
      throw Error("Incomplete rendered card " + id);
    rendered.add(id);
  }
  if (rendered.size !== screens) throw Error("Missing rendered cards");
  return { switchMs, pan, zoom, renderedScreens: rendered.size };
}

export async function measureSession(url: string, server: number, screens: number) {
  assert.match(url, /^http:\/\/127\.0\.0\.1:\d+$/);
  return withChromiumPage(async ({ pid, call, ws }) => {
    const rss = { samples: 0, peakBytes: 0, maxGapMs: 0 };
    let last = performance.now();
    let failure: unknown;
    function sample() {
      try {
        const bytes = sessionBytes(
          execFileSync("ps", ["-ax", "-o", "pid=,ppid=,rss="], {
            encoding: "utf8",
            timeout: 3000,
            maxBuffer: 8 * 1024 * 1024,
          }),
          server,
          pid,
        );
        const now = performance.now();
        rss.maxGapMs = Math.max(rss.maxGapMs, now - last);
        last = now;
        rss.samples++;
        rss.peakBytes = Math.max(rss.peakBytes, bytes);
      } catch (err) {
        failure = err;
      }
    }
    const sampling = setInterval(sample, 100);
    const deadline = AbortSignal.timeout(100000);
    try {
      sample();
      const task = async () => {
        const { product } = await call("Browser.getVersion");
        await call("Emulation.setDeviceMetricsOverride", {
          width: 1440,
          height: 920,
          deviceScaleFactor: 1,
          mobile: false,
        });
        const ready = new Promise<void>((done) => {
          // Page.loadEventFired is sent on the existing debug connection.
          function loaded(event: MessageEvent) {
            if (JSON.parse(String(event.data)).method !== "Page.loadEventFired") return;
            ws.removeEventListener("message", loaded);
            done();
          }
          ws.addEventListener("message", loaded);
        });
        const navigation = await call("Page.navigate", { url });
        assert.ok(!navigation.errorText);
        await ready;
        const response = await call("Runtime.evaluate", {
          expression: "(" + exercise.toString() + ")(" + screens + ")",
          awaitPromise: true,
          returnByValue: true,
        });
        assert.ok(!response.exceptionDetails, JSON.stringify(response.exceptionDetails));
        const { value } = response.result as { value: Awaited<ReturnType<typeof exercise>> };
        assert.ok(
          value.switchMs.length === 12 &&
            value.switchMs.every((ms) => Number.isFinite(ms) && ms > 0),
        );
        const fps = Math.min(motionFps(value.pan, "pan"), motionFps(value.zoom, "zoom"));
        sample();
        if (failure) throw failure;
        return { screens, product, ...value, fps, rss };
      };
      return await Promise.race([
        task(),
        new Promise<never>((_, fail) =>
          deadline.addEventListener("abort", () => fail(Error("Viewer session timed out")), {
            once: true,
          }),
        ),
      ]);
    } finally {
      clearInterval(sampling);
    }
  });
}
