/** Opt-in reference only. No app, server or external resources are needed. */
import assert from "node:assert/strict";
import { withChromiumPage } from "./chromium-page.mts";

// The far offset creates a counterexample in the reference engine. It is
// deliberately not a proposed distance threshold for browserless execution.
const fixture = `<!doctype html><style>
body {margin:0}
main {width:220px;height:180px;overflow:hidden}
section {position:relative;left:30000px;width:200px;content-visibility:auto;contain-intrinsic-size:auto 160px}
@media(min-width:900px){section {left:0}}
div {height:72px}
</style><main><section><div tabindex="0">Content</div></section></main>`;

async function observe(action: string) {
  const item = document.querySelector("section")!;
  const child = document.querySelector("div")!;
  if (action === "read") child.getBoundingClientRect();
  if (action === "focus") child.focus({ preventScroll: true });
  if (action === "blur") child.blur();
  if (action === "hidden") item.style.contentVisibility = "hidden";
  if (action === "fixed") item.style.containIntrinsicSize = "150px";
  if (action === "visible") item.style.contentVisibility = "visible";
  if (action === "competing")
    document.querySelector("style")!.textContent += "section{content-visibility:hidden!important}";
  // Allow intersection updates and ResizeObserver delivery before sampling.
  for (let i = 0; i < 8; i++)
    await new Promise<void>((done) => requestAnimationFrame(() => done()));
  return {
    action,
    width: innerWidth,
    rendered: child.checkVisibility({ contentVisibilityAuto: true }),
    height: item.getBoundingClientRect().height,
    focused: document.activeElement === child,
    scroll: document.querySelector("main")!.scrollLeft,
    markup: document.documentElement.outerHTML,
  };
}

await withChromiumPage(async ({ call }) => {
  const resize = async (width: number, height: number) =>
    call("Emulation.setDeviceMetricsOverride", {
      width,
      height,
      deviceScaleFactor: 1,
      mobile: false,
    });
  await resize(390, 844);
  const { frameTree } = await call("Page.getFrameTree");
  const frameId = (frameTree as { frame: { id: string } }).frame.id;
  await call("Page.setDocumentContent", { frameId, html: fixture });
  type Sample = Awaited<ReturnType<typeof observe>>;
  const observations: Omit<Sample, "markup">[] = [];
  const sample = async (action: string, rendered: boolean, height: number) => {
    const response = await call("Runtime.evaluate", {
      expression: `(${observe.toString()})(${JSON.stringify(action)})`,
      awaitPromise: true,
      returnByValue: true,
      timeout: 5000,
    });
    assert(!response.exceptionDetails, JSON.stringify(response.exceptionDetails));
    const { markup, ...row } = (response.result as { value: Sample }).value;
    assert.equal(row.rendered, rendered, action);
    assert.equal(row.height, height, action);
    assert.equal(row.scroll, 0, action);
    assert.equal(row.focused, action === "focus", action);
    observations.push(row);
    return markup;
  };
  const cold = await sample("initial", false, 160);
  await sample("read", false, 160);
  await resize(1440, 920);
  await sample("shown", true, 72);
  await resize(390, 844);
  assert.equal(await sample("restored", false, 72), cold);
  await sample("focus", true, 72);
  assert.equal(await sample("blur", false, 72), cold);
  await sample("hidden", false, 72);
  await sample("fixed", false, 150);
  await sample("visible", true, 72);
  await sample("competing", false, 150);
  console.log(JSON.stringify(observations));
});
