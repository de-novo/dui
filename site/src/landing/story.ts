// Runs the first screen: reads the scroll position, moves the smoke and shows the matching copy.
// Without a GPU that runs WebGL2, or when the visitor prefers reduced motion, the page keeps its static layout.
import { createResolution } from "./resolution.ts";
import { createSmoke, type Smoke } from "./smoke.ts";
import { clamp01, ease, ramp, sceneAt, type Range } from "./timeline.ts";
import { createWiper } from "./wiper.ts";
import { createWords, type Area } from "./words.ts";

/** Seconds after the start. */
const SMOKE_IN: Range = [0, 1.4];
const CLAIM_IN: Range = [0.5, 1.4];
const WIPE_AFTER = 1.8;
/** The last smoke needs this long to leave before drawing can rest. */
const REST_AFTER = 2;

const LONGEST_STEP = 1 / 30;
const SCROLL_FOLLOW = 5;
const FONT_TIMEOUT_MS = 1000;
const RESIZE_DELAY_MS = 150;

interface Elements {
  stage: HTMLElement;
  canvas: HTMLCanvasElement;
  header: HTMLElement;
  claim: HTMLElement;
  answer: HTMLElement;
}

export async function startStory(elements: Elements) {
  const reducedMotion = matchMedia("(prefers-reduced-motion: reduce)");
  if (reducedMotion.matches) return;
  const smoke = createSmoke(elements.canvas);
  if (!smoke) return;
  const font = document.fonts.load('560 20px "Wanted Sans"').catch(() => undefined);
  await Promise.race([font, new Promise((resolve) => setTimeout(resolve, FONT_TIMEOUT_MS))]);

  const ending = new AbortController();
  const { signal } = ending;
  const page = document.documentElement;
  page.classList.add("has-smoke");
  signal.addEventListener("abort", () => page.classList.remove("has-smoke"));
  reducedMotion.addEventListener("change", () => ending.abort(), { signal });
  elements.canvas.addEventListener("webglcontextlost", () => ending.abort(), { signal });
  run(elements, smoke, signal);
}

/** The space the words may use: below the header and above both copy blocks. */
function freeArea({ canvas, header, claim, answer }: Elements, ratio: number): Area {
  const top = canvas.getBoundingClientRect().top;
  const headerBox = header.getBoundingClientRect();
  const style = getComputedStyle(header);
  const left = parseFloat(style.paddingLeft);
  const copyTop = Math.min(
    ...[claim, answer].map((element) => element.getBoundingClientRect().top),
  );
  return {
    left: left * ratio,
    top: (headerBox.bottom - top) * ratio,
    width: (headerBox.width - left - parseFloat(style.paddingRight)) * ratio,
    height: (copyTop - headerBox.bottom) * ratio,
  };
}

function run(elements: Elements, smoke: Smoke, signal: AbortSignal) {
  const { stage, canvas, claim, answer } = elements;
  const style = getComputedStyle(document.documentElement);
  const words = createWords({
    ground: style.getPropertyValue("--ground"),
    ink: style.getPropertyValue("--ink"),
  });
  const wiper = createWiper(canvas, WIPE_AFTER, signal);
  const resolution = createResolution();
  const startedAt = performance.now();
  let previous = startedAt;
  let restingFor = 0;
  let frame: number | undefined;

  const storyLength = () => stage.offsetHeight - canvas.clientHeight;
  const scrolled = () => clamp01(scrollY / storyLength());
  let progress = scrolled();

  function fitCanvas() {
    const { clientWidth: width, clientHeight: height } = canvas;
    const ratio = resolution.ratio(width, height);
    words.resize(Math.round(width * ratio), Math.round(height * ratio), freeArea(elements, ratio));
    smoke.resize(words.canvas.width, words.canvas.height);
    restingFor = 0;
  }

  function show(element: HTMLElement, opacity: number) {
    element.style.opacity = String(opacity);
    element.style.pointerEvents = opacity > 0.5 ? "auto" : "none";
  }

  function update(now: number) {
    frame = requestAnimationFrame(update);
    const elapsed = Math.max((now - previous) / 1000, 0.001);
    const dt = Math.min(LONGEST_STEP, elapsed);
    const seconds = (now - startedAt) / 1000;
    previous = now;
    if (resolution.isTooSlow(elapsed)) fitCanvas();

    progress += (scrolled() - progress) * (1 - Math.exp(-elapsed * SCROLL_FOLLOW));
    const scene = sceneAt(progress);
    show(claim, scene.claim * ramp(seconds, CLAIM_IN));
    show(answer, scene.answer);

    const changed = words.draw(scene.gathered);
    if (changed) smoke.setBackdrop(words.canvas);
    restingFor = changed || scene.cleared < 1 ? 0 : restingFor + elapsed;
    if (restingFor > REST_AFTER) return;

    const stroke = wiper.next(now, seconds, dt, canvas.width / canvas.height);
    smoke.step({
      ...stroke,
      dt,
      wipe: stroke.wipe * (1 - scene.cleared),
      wind: scene.cleared * (1 - scene.gathered),
      amount: 1 - scene.cleared,
      refill: 0.42 + scene.cleared * 2.3,
    });
    smoke.render(ease(ramp(seconds, SMOKE_IN)));
  }

  function pause() {
    if (frame !== undefined) cancelAnimationFrame(frame);
    frame = undefined;
  }

  function resume() {
    previous = performance.now();
    restingFor = 0;
    frame ??= requestAnimationFrame(update);
  }

  // Do not spend battery on smoke that has scrolled away.
  const visibility = new IntersectionObserver((entries) =>
    entries.at(-1)?.isIntersecting ? resume() : pause(),
  );

  let resizeTimer: ReturnType<typeof setTimeout> | undefined;
  const refit = () => {
    clearTimeout(resizeTimer);
    resizeTimer = setTimeout(fitCanvas, RESIZE_DELAY_MS);
  };

  // Both copy blocks share one place. Tabbing to the hidden one moves the story there.
  function revealOnFocus(element: HTMLElement, position: () => number) {
    const reveal = () => {
      const hidden = Number(element.style.opacity) < 0.5;
      if (hidden && element.querySelector(":focus-visible")) scrollTo(0, position());
    };
    element.addEventListener("focusin", reveal, { signal });
  }

  fitCanvas();
  visibility.observe(canvas);
  addEventListener("resize", refit, { signal });
  revealOnFocus(claim, () => 0);
  revealOnFocus(answer, storyLength);
  signal.addEventListener("abort", () => {
    pause();
    visibility.disconnect();
    clearTimeout(resizeTimer);
    for (const element of [claim, answer]) element.removeAttribute("style");
  });
}
