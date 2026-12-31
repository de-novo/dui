// Throwaway measurement: pictures of Chrome's scroll bars. Not product code.
const { spawn } = require("node:child_process"), fs = require("node:fs"), os = require("node:os"), path = require("node:path");
const mode = process.argv[2], win = process.platform === "win32";
const chrome = win
  ? [process.env.ProgramFiles, process.env["ProgramFiles(x86)"]].map((p) => path.join(p, "Google/Chrome/Application/chrome.exe")).find((p) => fs.existsSync(p))
  : "google-chrome";
const boxes = [];
const add = (name, css, inner, at = [0, 0]) => boxes.push({ name, css, inner, at });
for (const scheme of ["light", "dark"]) for (const width of ["auto", "thin"]) for (const color of ["auto", "#c02020 #2040c0"]) {
  const base = `color-scheme:${scheme};scrollbar-width:${width};scrollbar-color:${color};`;
  const key = `${scheme}/${width}/${color === "auto" ? "auto" : "named"}`;
  add(`${key}/y-top`, base + "overflow-y:scroll", "width:10px;height:300px");
  add(`${key}/y-middle`, base + "overflow-y:scroll", "width:10px;height:300px", [0, 97]);
  add(`${key}/y-end`, base + "overflow-y:scroll", "width:10px;height:300px", [0, 9999]);
  add(`${key}/y-long`, base + "overflow-y:scroll", "width:10px;height:9000px", [0, 4000]);
  add(`${key}/y-nothing`, base + "overflow-y:scroll", "width:10px;height:10px");
  add(`${key}/x-middle`, base + "overflow-x:scroll", "width:300px;height:10px", [97, 0]);
  add(`${key}/both`, base + "overflow:scroll", "width:300px;height:300px", [97, 97]);
  add(`${key}/both-rtl`, base + "overflow:scroll;direction:rtl", "width:300px;height:300px");
  add(`${key}/gutter`, base + "overflow:auto;scrollbar-gutter:stable;background:#80c0a0", "width:10px;height:10px");
  add(`${key}/gutter-both`, base + "overflow:auto;scrollbar-gutter:stable both-edges;background:#80c0a0", "width:10px;height:10px");
  add(`${key}/on-color`, base + "overflow-y:scroll;background:#80c0a0", "width:10px;height:300px");
}
const html = `<!doctype html><meta charset=utf-8><style>body{margin:0;background:#fff;position:relative;width:1408px;height:1024px}
.b{position:absolute;width:120px;height:120px;background:#fff}</style>` +
  boxes.map((b, i) => `<div class=b style="left:${4 + (i % 11) * 128}px;top:${4 + Math.floor(i / 11) * 128}px;${b.css}"><div style="${b.inner}"></div></div>`).join("");
const out = path.join("out", mode); fs.mkdirSync(out, { recursive: true });
const page = path.resolve(out, "page.html"); fs.writeFileSync(page, html);
const profile = fs.mkdtempSync(path.join(os.tmpdir(), "bars-"));
const flags = ["--remote-debugging-port=9333", `--user-data-dir=${profile}`, "--no-first-run", "--no-default-browser-check", "--window-size=1500,1200", "about:blank"];
if (mode === "headless") flags.unshift("--headless=new");
if (!win) flags.unshift("--no-sandbox");
const child = spawn(chrome, flags, { stdio: "ignore" });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
(async () => {
  let tab, version;
  for (let i = 0; i < 100 && !tab; i++) {
    try {
      version = await (await fetch("http://127.0.0.1:9333/json/version")).json();
      tab = (await (await fetch("http://127.0.0.1:9333/json")).json()).find((t) => t.type === "page");
    } catch {}
    if (!tab) await sleep(200);
  }
  if (!tab) throw new Error("Chrome did not start");
  const socket = new WebSocket(tab.webSocketDebuggerUrl); await new Promise((r, x) => { socket.onopen = r; socket.onerror = x; });
  let id = 0; const waiting = new Map();
  socket.onmessage = (e) => { const m = JSON.parse(e.data); if (m.id) { const [ok, no] = waiting.get(m.id); m.error ? no(new Error(JSON.stringify(m.error))) : ok(m.result); } };
  const send = (method, params = {}) => new Promise((ok, no) => { waiting.set(++id, [ok, no]); socket.send(JSON.stringify({ id, method, params })); });
  const facts = { version: version.Browser, platform: process.platform, release: os.release(), system: os.version(), mode, boxes, scales: {} };
  for (const scale of [1, 2]) {
    await send("Emulation.setDeviceMetricsOverride", { width: 1408, height: 1032, deviceScaleFactor: scale, mobile: false });
    await send("Page.navigate", { url: "file://" + (win ? "/" : "") + page.replaceAll("\\", "/") });
    await sleep(1500);
    const r = await send("Runtime.evaluate", { returnByValue: true, expression: `(() => { const at = ${JSON.stringify(boxes.map((b) => b.at))};
      return { ratio: devicePixelRatio, agent: navigator.userAgent, boxes: [...document.querySelectorAll(".b")].map((e, i) => { const rtl = getComputedStyle(e).direction === "rtl";
        if (!rtl) { e.scrollLeft = at[i][0]; e.scrollTop = at[i][1]; }
        return { v: e.offsetWidth - e.clientWidth, h: e.offsetHeight - e.clientHeight, left: e.clientLeft, x: e.scrollLeft, y: e.scrollTop, sw: e.scrollWidth, sh: e.scrollHeight }; }) }; })()` });
    if (r.exceptionDetails) throw new Error(JSON.stringify(r.exceptionDetails));
    facts.scales[scale] = r.result.value;
    await sleep(1500);
    const shot = await send("Page.captureScreenshot", { format: "png" });
    fs.writeFileSync(path.join(out, `bars-${scale}x.png`), Buffer.from(shot.data, "base64"));
  }
  fs.writeFileSync(path.join(out, "facts.json"), JSON.stringify(facts, null, 1));
  console.log(facts.version, facts.system, JSON.stringify(facts.scales[1].boxes.slice(0, 11)));
  child.kill(); process.exit(0);
})().catch((e) => { console.error(e); child.kill(); process.exit(1); });
setTimeout(() => { console.error("time limit"); child.kill(); process.exit(1); }, 120000).unref();
