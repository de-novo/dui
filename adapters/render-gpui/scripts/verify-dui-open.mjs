// Explicit browser verification only. Pass the URL from "dui open --no-browser"
// with one or more Workspace fixture runs, newest first.
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import { setTimeout as pause } from "node:timers/promises";
import { launchChrome } from "./chromium.mts";

const url = new URL(process.argv[2]);
assert.equal(url.hostname, "127.0.0.1");
const [run] = await (await fetch(new URL("/archive/runs.json", url))).json();
const frames = process.env.DUI_OPEN_FRAMES;

for (const [width, height] of [
  [1440, 920],
  [390, 844],
]) {
  const { ws, call, errors, chrome, userDataDir } = await launchChrome(width, height);
  try {
    const requests = new Set();
    ws.addEventListener("message", ({ data }) => {
      const { method, params } = JSON.parse(data);
      if (method === "Network.requestWillBeSent") {
        const u = new URL(params.request.url);
        requests.add(u.pathname + u.search);
        if (/\.png$/i.test(u.pathname)) errors.push(u.pathname);
      }
      if (method === "Network.loadingFailed" && !params.canceled) errors.push(params.errorText);
      if (
        (method === "Runtime.consoleAPICalled" && params.type === "error") ||
        (method === "Log.entryAdded" && params.entry.level === "error")
      )
        errors.push(params);
    });
    await call("Log.enable");
    await call("Page.addScriptToEvaluateOnNewDocument", {
      source: `addEventListener("TrunkApplicationStarted", e => {
        window.memories = Object.values(e.detail.wasm).filter(v => v instanceof WebAssembly.Memory);
      }, {once:true})`,
    });
    await call("Page.navigate", { url: url.href });
    async function evaluate(expression) {
      const reply = await call("Runtime.evaluate", { expression, returnByValue: true });
      assert(!reply.exceptionDetails, JSON.stringify(reply.exceptionDetails));
      return reply.result.value;
    }
    async function waitFor(check) {
      const deadline = Date.now() + 30000;
      let state;
      do {
        await pause(80);
        assert.deepEqual(errors, []);
        state = await evaluate('JSON.parse(document.documentElement.dataset.duiGpui || "{}")');
        assert(!state.error, state.error);
        if (state.ready && check(state)) return state;
      } while (Date.now() < deadline);
      throw Error("GPUI timeout " + JSON.stringify(state));
    }
    async function key(key, code = key) {
      await call("Input.dispatchKeyEvent", {
        type: "keyDown",
        key,
        code,
        text: key.length === 1 ? key : "",
      });
      await call("Input.dispatchKeyEvent", { type: "keyUp", key, code });
    }
    async function capture(name) {
      await pause(300);
      if (!frames) return;
      const { data } = await call("Page.captureScreenshot", {
        format: "png",
        captureBeyondViewport: false,
      });
      fs.writeFileSync(path.join(frames, width + "-" + name + ".png"), Buffer.from(data, "base64"));
    }
    const initial = await waitFor((s) => s.painted > 0);
    assert.equal(initial.renderer, "gpui");
    assert.equal(initial.activeProject, run.key);
    assert.equal(initial.cards, 4);
    assert.equal(initial.painted, initial.cards);
    assert(requests.has("/archive/runs.json"));
    assert(requests.has("/archive/" + run.archive));
    assert(requests.has("/archive/" + run.key + "/expanded-model.json"));
    assert(!requests.has("/archive/" + run.key + "/source-model.json"));
    assert(requests.has("/api/comments?run=" + run.key));
    if (run.diffWith?.length) {
      assert(
        requests.has("/api/diff?before=" + run.diffWith[0] + "&after=" + run.key + "&pixels=0"),
      );
      assert(initial.hasDiff);
    }
    await capture("map");
    await evaluate('document.querySelector("textarea").focus()');
    await key("ArrowRight");
    const first = await waitFor((s) => s.selection?.route && s.tab === "inspect");
    assert.equal(first.selection.route, "/orders");
    assert(!first.selection.error);
    await capture("inspect");
    await key("s", "KeyS");
    await waitFor((s) => s.state && s.state !== first.state);
    await capture("state");
    await key("ArrowRight");
    const second = await waitFor(
      (s) =>
        s.selection?.route && s.selection.route !== first.selection.route && !s.selection.error,
    );
    await capture("next");
    for (const [n, tab] of [
      ["2", "diff"],
      ["3", "comments"],
      ["1", "inspect"],
    ]) {
      await key(n, "Digit" + n);
      await waitFor((s) => s.tab === tab);
      await capture(tab + "-tab");
    }
    await key("t", "KeyT");
    await waitFor((s) => s.theme !== initial.theme);
    await capture("theme");
    const metrics = await evaluate(`(() => {
      if (!window.memories?.length || !document.querySelector("canvas")?.width) throw Error("Missing WASM canvas");
      for (const el of document.querySelectorAll("#tools > *, #selection:not([hidden]) > *")) {
        const r = el.getBoundingClientRect();
        if (!r.width || r.left < 0 || r.right > innerWidth || r.bottom > innerHeight) throw Error("Clipped " + el.id);
      }
      return {width: innerWidth, height: innerHeight, overflow: document.documentElement.scrollWidth - innerWidth,
        sharedMemories: memories.filter(m => !(m.buffer instanceof ArrayBuffer)).length};
    })()`);
    assert.deepEqual(metrics, { width, height, overflow: 0, sharedMemories: 0 });
    assert.deepEqual(errors, []);
    console.log({
      ...metrics,
      painted: initial.painted,
      routes: [first.selection.route, second.selection.route],
      hasDiff: initial.hasDiff,
      errors,
      pngRequests: 0,
    });
  } finally {
    ws.close();
    chrome.kill();
    await new Promise((resolve) => chrome.once("exit", resolve));
    fs.rmSync(userDataDir, { recursive: true, force: true });
  }
}
