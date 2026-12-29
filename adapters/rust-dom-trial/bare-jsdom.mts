// The same page on jsdom without dui, for the comparison in issue 2713. Not on any default path.
// jsdom runs only in JavaScript, so its entry cannot be Rust. This is the least that shows the
// screen: no styles, evidence, limits or fixed clock. What jsdom lacks gets the shortest stand-in.
import { readFileSync, writeFileSync } from "node:fs";
import { JSDOM } from "jsdom";
import { pageModules } from "./modules.mts";

const [, root, html, address, session, out, click] = process.argv.slice(2);
// The types that this repository declares for jsdom have only what the document worker uses.
const Page = JSDOM as any;
const dom = new Page(readFileSync(html, "utf8"), { url: address, runScripts: "outside-only" });
const window = dom.window;
const { document } = window;
const errors: unknown[] = [];
window.addEventListener("error", (event: any) => errors.push(event.error));

// Timers that wait for nothing, so that the time is work.
type Timer = { due: number; run: (now: number) => void; every?: number };
const timers = new Map<number, Timer>();
let now = 0;
let last = 0;
function later(run: Timer["run"], delay = 0, every?: number) {
  timers.set(++last, { due: now + Math.max(delay, 0), run, every });
  return last;
}
const forget = (id: number) => void timers.delete(id);
Object.assign(window, {
  Request,
  Response,
  ReadableStream,
  TextEncoder,
  URL,
  AbortController,
  queueMicrotask,
  setTimeout: later,
  setInterval: (run: Timer["run"], every: number) => later(run, every, Math.max(every, 1)),
  requestAnimationFrame: (run: Timer["run"]) => later(run, 16),
  clearTimeout: forget,
  clearInterval: forget,
  cancelAnimationFrame: forget,
  scrollTo() {},
  fetch() {},
  CSS: { supports: () => false },
  matchMedia: (query: string) => ({ matches: query.includes("light"), addEventListener() {} }),
  ResizeObserver: class {
    observe() {}
    disconnect() {}
  },
});
for (const [key, value] of Object.entries(JSON.parse(session))) {
  window.sessionStorage.setItem(key, value);
}

const modules = pageModules(dom.getInternalVMContext(), root, address);
const tree = (node: any): object =>
  node.nodeType === 3
    ? { kind: "text", value: node.data }
    : {
        kind: "element",
        tag: node.localName,
        attributes: Object.fromEntries([...node.attributes].map((a) => [a.name, a.value])),
        // The other nodes of a page are comments, which no report has.
        children: [...node.childNodes].filter((n) => [1, 3].includes(n.nodeType)).map(tree),
      };
async function finish(file: string) {
  for (;;) {
    await modules.settle();
    const [first] = [...timers].toSorted(([, a], [, b]) => a.due - b.due);
    if (!first || first[1].due > 10_000) break;
    const [id, timer] = first;
    now = Math.max(now, timer.due);
    if (timer.every) timer.due = now + timer.every;
    else timers.delete(id);
    timer.run(now);
  }
  if (errors.length) throw errors[0];
  const location = { href: window.location.href };
  writeFileSync(file, JSON.stringify({ location, tree: tree(document.documentElement) }));
}

for (const script of document.querySelectorAll("script[src]")) {
  await modules.evaluate(script.getAttribute("src"));
}
await finish(out);
if (click) {
  let at = document;
  for (const step of click.slice(1).split(".")) at = at.children[Number(step) - 1];
  at.click();
  await finish(`${out}.click`);
}
process.exit(0);
