// Synthetic mounted card (open shadow, inert host) and a light-DOM native control.
// Titles match the public 6e9c499 measurement strings. Nothing here is a product renderer.

const CARD_TITLE = "Benchmark Deep Dive";
const CARD_SECOND = "Benchmark Intro";
const NATIVE_LABEL = "Save event type";

function textElement(tag, id, text) {
  const element = document.createElement(tag);
  element.id = id;
  element.textContent = text;
  element.style.margin = "0";
  element.style.border = "0";
  element.style.padding = "0";
  element.style.background = "transparent";
  element.style.color = "#111";
  element.style.font = "16px/20px sans-serif";
  element.style.whiteSpace = "nowrap";
  element.style.display = "block";
  element.style.height = "20px";
  return element;
}

function mountedCard() {
  const host = document.createElement("div");
  host.id = "mounted-card";
  host.className = "approximate-model-content";
  host.inert = true;
  host.setAttribute("aria-hidden", "true");
  const shadow = host.attachShadow({ mode: "open" });
  return { host, shadow };
}

function nativeControl() {
  return textElement("button", "native-control", NATIVE_LABEL);
}

function stage() {
  const element = document.createElement("div");
  element.id = "stage";
  element.style.position = "relative";
  element.style.width = "100vw";
  element.style.height = "100vh";
  element.style.overflow = "hidden";
  return element;
}

function visibleCard() {
  const root = stage();
  const { host, shadow } = mountedCard();
  host.style.width = "100%";
  host.style.height = "100%";
  const title = textElement("p", "card-title", CARD_TITLE);
  title.style.position = "absolute";
  title.style.left = "24px";
  title.style.top = "24px";
  shadow.append(title);
  const button = nativeControl();
  button.style.position = "absolute";
  button.style.left = "24px";
  button.style.top = "80px";
  root.append(host, button);
  document.body.append(root);
  return { root, host, shadow, title, button };
}

function fixedCover(id, rect) {
  const cover = document.createElement("div");
  cover.id = id;
  cover.style.position = "fixed";
  cover.style.left = `${rect.x}px`;
  cover.style.top = `${rect.y}px`;
  cover.style.width = `${Math.max(rect.width, 1)}px`;
  cover.style.height = `${Math.max(rect.height, 1)}px`;
  cover.style.margin = "0";
  cover.style.padding = "0";
  cover.style.border = "0";
  cover.style.boxShadow = "none";
  cover.style.backgroundImage = "none";
  cover.style.zIndex = "5";
  document.body.append(cover);
  return cover;
}

function lineBoxes(title) {
  const range = document.createRange();
  range.selectNodeContents(title.firstChild);
  return [...range.getClientRects()];
}

function wrapTitle(title) {
  title.style.whiteSpace = "normal";
  title.style.height = "auto";
  title.style.width = "110px";
  let boxes = lineBoxes(title);
  if (boxes.length < 2) {
    title.style.width = "80px";
    boxes = lineBoxes(title);
  }
  return boxes;
}

function clearDocument() {
  document.body.replaceChildren();
  document.body.style.margin = "0";
  document.documentElement.style.margin = "0";
}

function rectSnapshot(element) {
  const rect = element.getBoundingClientRect();
  return { x: rect.x, y: rect.y, width: rect.width, height: rect.height };
}

function visibleHeight(rect) {
  const top = Math.max(rect.y, 0);
  const bottom = Math.min(rect.y + rect.height, window.innerHeight);
  return Math.max(0, bottom - top);
}

function textRangeRect(element) {
  const range = document.createRange();
  range.selectNodeContents(element.firstChild);
  const rect = range.getClientRects()[0] ?? range.getBoundingClientRect();
  return { x: rect.x, y: rect.y, width: rect.width, height: rect.height };
}

function nudgeToOnePixel(element, left) {
  element.style.position = "absolute";
  element.style.left = `${left}px`;
  element.style.top = "0px";
  const origin = textRangeRect(element);
  let top = window.innerHeight - 1 - origin.y;
  element.style.top = `${top}px`;
  let visible = 0;
  let rect = textRangeRect(element);
  for (let attempt = 0; attempt < 12; attempt += 1) {
    rect = textRangeRect(element);
    visible = visibleHeight(rect);
    if (visible > 0.5 && visible <= 1.05) {
      return { top, visible, rect, attempts: attempt + 1 };
    }
    top += visible - 1;
    element.style.top = `${top}px`;
  }
  return { top, visible, rect, attempts: 12 };
}

function buildCase(caseId) {
  clearDocument();
  const placement = { caseId };

  if (caseId === "fully-visible") {
    visibleCard();
    return placement;
  }

  if (caseId === "fully-clipped") {
    const root = stage();
    const { host, shadow } = mountedCard();
    host.style.position = "absolute";
    host.style.left = "24px";
    host.style.top = "120px";
    host.style.width = "280px";
    host.style.height = "48px";
    host.style.overflow = "hidden";
    const title = textElement("p", "card-title", CARD_TITLE);
    title.style.position = "absolute";
    title.style.left = "0";
    title.style.top = "-60px";
    shadow.append(title);
    const clip = document.createElement("div");
    clip.id = "native-clip";
    clip.style.position = "absolute";
    clip.style.left = "24px";
    clip.style.top = "220px";
    clip.style.width = "280px";
    clip.style.height = "36px";
    clip.style.overflow = "hidden";
    const button = nativeControl();
    button.style.position = "absolute";
    button.style.left = "0";
    button.style.top = "-60px";
    clip.append(button);
    root.append(host, clip);
    document.body.append(root);
    placement.card = rectSnapshot(title);
    placement.native = rectSnapshot(button);
    return placement;
  }

  if (caseId === "one-px") {
    document.body.style.height = "200vh";
    document.body.style.position = "relative";
    const { host, shadow } = mountedCard();
    host.style.position = "relative";
    host.style.width = "100%";
    host.style.height = "200vh";
    const title = textElement("p", "card-title", CARD_TITLE);
    const second = textElement("p", "card-second", CARD_SECOND);
    shadow.append(title, second);
    const button = nativeControl();
    document.body.append(host, button);
    placement.first = nudgeToOnePixel(title, 16);
    placement.native = nudgeToOnePixel(button, 220);
    second.style.position = "absolute";
    second.style.left = "16px";
    second.style.top = `${window.innerHeight + 40}px`;
    placement.second = rectSnapshot(second);
    return placement;
  }

  if (caseId === "occluded") {
    const root = stage();
    const { host, shadow } = mountedCard();
    host.style.width = "100%";
    host.style.height = "100%";
    const title = textElement("p", "card-title", CARD_TITLE);
    title.style.position = "absolute";
    title.style.left = "24px";
    title.style.top = "24px";
    shadow.append(title);
    const button = nativeControl();
    button.style.position = "absolute";
    button.style.left = "24px";
    button.style.top = "80px";
    const cover = document.createElement("div");
    cover.id = "occluder";
    cover.style.position = "fixed";
    cover.style.left = "0";
    cover.style.top = "0";
    cover.style.width = "100%";
    cover.style.height = "100%";
    cover.style.background = "#ffffff";
    cover.style.zIndex = "10";
    root.append(host, button, cover);
    document.body.append(root);
    return placement;
  }

  if (caseId === "scrolled") {
    const scroller = document.createElement("div");
    scroller.id = "scroller";
    scroller.style.height = "100vh";
    scroller.style.overflow = "auto";
    const spacer = document.createElement("div");
    spacer.style.height = "100vh";
    const { host, shadow } = mountedCard();
    const title = textElement("p", "card-title", CARD_TITLE);
    shadow.append(title);
    const button = nativeControl();
    scroller.append(spacer, host, button);
    document.body.append(scroller);
    placement.card = rectSnapshot(title);
    placement.native = rectSnapshot(button);
    return placement;
  }

  if (caseId === "rotated-clip") {
    const root = stage();
    const clip = document.createElement("div");
    clip.id = "rotated-clip";
    clip.style.position = "absolute";
    clip.style.left = "40px";
    clip.style.top = "40px";
    clip.style.width = "360px";
    clip.style.height = "160px";
    clip.style.overflow = "hidden";
    clip.style.transform = "rotate(18deg)";
    clip.style.transformOrigin = "top left";
    const { host, shadow } = mountedCard();
    host.style.width = "360px";
    host.style.height = "160px";
    const title = textElement("p", "card-title", CARD_TITLE);
    title.style.position = "absolute";
    title.style.left = "16px";
    title.style.top = "16px";
    shadow.append(title);
    const button = nativeControl();
    button.style.position = "absolute";
    button.style.left = "16px";
    button.style.top = "64px";
    clip.append(host, button);
    root.append(clip);
    document.body.append(root);
    return placement;
  }

  if (caseId === "pointer-events-cover" || caseId === "inert-cover" || caseId === "transparent-cover") {
    const { title } = visibleCard();
    const cover = fixedCover(
      caseId === "pointer-events-cover" ? "pointer-cover" : caseId === "inert-cover" ? "inert-cover" : "transparent-cover",
      textRangeRect(title),
    );
    if (caseId === "transparent-cover") {
      cover.style.backgroundColor = "transparent";
      cover.style.pointerEvents = "none";
    } else {
      cover.style.backgroundColor = "#ffffff";
      if (caseId === "pointer-events-cover") cover.style.pointerEvents = "none";
      else cover.inert = true;
    }
    placement.cover = rectSnapshot(cover);
    return placement;
  }

  if (caseId === "shadow-cover") {
    const { root, shadow, title } = visibleCard();
    const rect = textRangeRect(title);
    const origin = root.getBoundingClientRect();
    const cover = document.createElement("div");
    cover.id = "shadow-cover";
    cover.style.position = "absolute";
    cover.style.left = `${rect.x - origin.x}px`;
    cover.style.top = `${rect.y - origin.y}px`;
    cover.style.width = `${rect.width}px`;
    cover.style.height = `${rect.height}px`;
    cover.style.margin = "0";
    cover.style.padding = "0";
    cover.style.border = "0";
    cover.style.boxShadow = "none";
    cover.style.backgroundImage = "none";
    cover.style.backgroundColor = "#ffffff";
    cover.style.zIndex = "2";
    shadow.append(cover);
    placement.cover = rectSnapshot(cover);
    return placement;
  }

  if (caseId === "empty-stack") {
    // Chrome keeps the document element after every other box opts out of hit testing.
    // The text stays geometrically visible. The root fallback must not count as clear.
    const { root, title, button } = visibleCard();
    for (const element of [document.documentElement, document.body, root, title, button]) {
      element.style.setProperty("pointer-events", "none", "important");
    }
    return placement;
  }

  if (caseId === "multiline" || caseId === "multiline-second") {
    const { title } = visibleCard();
    const boxes = wrapTitle(title);
    placement.lineCount = boxes.length;
    if (caseId === "multiline-second" && boxes[1]) {
      const cover = fixedCover("line-cover", {
        x: boxes[1].x,
        y: boxes[1].y,
        width: boxes[1].width,
        height: boxes[1].height,
      });
      cover.style.backgroundColor = "#ffffff";
      cover.style.pointerEvents = "none";
      placement.cover = rectSnapshot(cover);
    }
    return placement;
  }

  if (caseId === "replaced-cover") {
    const { title } = visibleCard();
    const rect = textRangeRect(title);
    const width = Math.max(rect.width, 1);
    const height = Math.max(rect.height, 1);
    const raster = document.createElement("canvas");
    raster.width = Math.max(1, Math.ceil(width));
    raster.height = Math.max(1, Math.ceil(height));
    const context = raster.getContext("2d");
    context.fillStyle = "#ffffff";
    context.fillRect(0, 0, raster.width, raster.height);
    const place = (element, id) => {
      element.id = id;
      element.style.position = "fixed";
      element.style.left = `${rect.x}px`;
      element.style.top = `${rect.y}px`;
      element.style.width = `${width}px`;
      element.style.height = `${height}px`;
      element.style.margin = "0";
      element.style.padding = "0";
      element.style.border = "0";
      element.style.backgroundColor = "transparent";
      element.style.backgroundImage = "none";
      element.style.boxShadow = "none";
      element.style.pointerEvents = "none";
      element.style.zIndex = "5";
      document.body.append(element);
    };
    const image = document.createElement("img");
    image.alt = "";
    image.src = raster.toDataURL("image/png");
    place(image, "image-cover");
    const canvas = document.createElement("canvas");
    canvas.width = raster.width;
    canvas.height = raster.height;
    const canvasContext = canvas.getContext("2d");
    canvasContext.fillStyle = "#ffffff";
    canvasContext.fillRect(0, 0, canvas.width, canvas.height);
    place(canvas, "canvas-cover");
    const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
    svg.setAttribute("width", String(raster.width));
    svg.setAttribute("height", String(raster.height));
    const painted = document.createElementNS("http://www.w3.org/2000/svg", "rect");
    painted.setAttribute("width", "100%");
    painted.setAttribute("height", "100%");
    painted.setAttribute("fill", "#ffffff");
    svg.append(painted);
    place(svg, "svg-cover");
    placement.cover = rectSnapshot(image);
    return placement;
  }

  if (caseId === "cross-shadow-proven" || caseId === "cross-shadow-unproven") {
    const root = stage();
    const earlier = document.createElement("div");
    earlier.id = "mounted-card";
    earlier.style.pointerEvents = "none";
    const earlierShadow = earlier.attachShadow({ mode: "open" });
    const title = textElement("p", "card-title", CARD_TITLE);
    title.style.position = "absolute";
    title.style.left = "24px";
    title.style.top = "24px";
    earlierShadow.append(title);
    const later = document.createElement("div");
    later.id = "later-host";
    later.style.pointerEvents = "none";
    const laterShadow = later.attachShadow({ mode: "open" });
    const button = nativeControl();
    button.style.position = "absolute";
    button.style.left = "24px";
    button.style.top = "80px";
    root.append(earlier, later, button);
    document.body.append(root);
    const rect = textRangeRect(title);
    const cover = document.createElement("div");
    cover.id = "cross-shadow-cover";
    cover.style.position = "absolute";
    cover.style.left = "24px";
    cover.style.top = "24px";
    cover.style.width = `${rect.width}px`;
    cover.style.height = `${rect.height}px`;
    cover.style.margin = "0";
    cover.style.padding = "0";
    cover.style.border = "0";
    cover.style.backgroundColor = "#ffffff";
    cover.style.backgroundImage = "none";
    cover.style.boxShadow = "none";
    cover.style.pointerEvents = "none";
    cover.style.zIndex = "auto";
    if (caseId === "cross-shadow-unproven") {
      const inner = document.createElement("div");
      inner.id = "inner-host";
      inner.style.pointerEvents = "none";
      const innerShadow = inner.attachShadow({ mode: "open" });
      laterShadow.append(inner);
      innerShadow.append(cover);
    } else {
      laterShadow.append(cover);
    }
    placement.cover = rectSnapshot(cover);
    return placement;
  }

  if (caseId === "nested-stack-cover") {
    const { title } = visibleCard();
    const rect = textRangeRect(title);
    const nest = document.createElement("div");
    nest.id = "nest-context";
    nest.style.position = "fixed";
    nest.style.left = `${rect.x}px`;
    nest.style.top = `${rect.y}px`;
    nest.style.width = `${Math.max(rect.width, 1)}px`;
    nest.style.height = `${Math.max(rect.height, 1)}px`;
    nest.style.margin = "0";
    nest.style.padding = "0";
    nest.style.border = "0";
    nest.style.background = "transparent";
    nest.style.pointerEvents = "none";
    nest.style.zIndex = "1";
    const cover = document.createElement("div");
    cover.id = "nested-cover";
    cover.style.position = "absolute";
    cover.style.inset = "0";
    cover.style.background = "#ffffff";
    cover.style.pointerEvents = "none";
    cover.style.zIndex = "3";
    nest.append(cover);
    document.body.append(nest);
    placement.cover = rectSnapshot(cover);
    return placement;
  }

  if (caseId === "pseudo-cover") {
    const { title } = visibleCard();
    const cover = fixedCover("pseudo-cover", textRangeRect(title));
    cover.style.backgroundColor = "transparent";
    cover.style.pointerEvents = "none";
    const style = document.createElement("style");
    style.textContent = "#pseudo-cover::before{content:'';position:absolute;inset:0;background:#ffffff;}";
    document.head.append(style);
    placement.cover = rectSnapshot(cover);
    return placement;
  }

  if (caseId === "scaled") {
    const root = stage();
    const { host, shadow } = mountedCard();
    host.style.width = "480px";
    host.style.height = "200px";
    host.style.transform = "scale(0.5)";
    host.style.transformOrigin = "top left";
    const title = textElement("p", "card-title", CARD_TITLE);
    title.style.position = "absolute";
    title.style.left = "24px";
    title.style.top = "24px";
    shadow.append(title);
    const button = nativeControl();
    button.style.position = "absolute";
    button.style.left = "24px";
    button.style.top = "120px";
    root.append(host, button);
    document.body.append(root);
    return placement;
  }

  throw new Error(`unknown case ${caseId}`);
}

function targetsFor(caseId) {
  const card = (id, text) => ({
    id,
    text,
    surface: "mounted-card",
    presence: "shadow-textContent",
    host: "#mounted-card",
  });
  const native = {
    id: "native-control",
    text: NATIVE_LABEL,
    surface: "native-control",
    presence: "textContent",
    selector: "#native-control",
  };
  const targets = [card("card-title", CARD_TITLE), native];
  if (caseId === "one-px") targets.splice(1, 0, card("card-second", CARD_SECOND));
  return targets;
}

async function boot() {
  const caseId = new URLSearchParams(location.search).get("case") || "fully-visible";
  try {
    await document.fonts.ready;
    const placement = buildCase(caseId);
    await new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)));
    const observation = globalThis.duiVisibility.observeVisibility({ targets: targetsFor(caseId) });
    window.__visibility = { caseId, placement, observation };
  } catch (error) {
    window.__visibility = { caseId, error: String(error && error.stack ? error.stack : error) };
  }
  document.documentElement.dataset.visibilityReady = "1";
}

document.addEventListener("DOMContentLoaded", () => {
  void boot();
});
