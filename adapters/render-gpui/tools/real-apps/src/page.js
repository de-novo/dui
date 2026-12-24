// What a person sees of a settled page: the place of every element, and every text.
(() => {
  const xpath = (el) => {
    const parts = [];
    for (let at = el; at && at.nodeType === 1; at = at.parentElement) {
      let index = 1;
      for (let s = at.previousElementSibling; s; s = s.previousElementSibling) if (s.localName === at.localName) index += 1;
      parts.unshift(`${at.localName}[${index}]`);
    }
    return `/${parts.join("/")}`;
  };
  const rect = (r) => [r.left + scrollX, r.top + scrollY, r.width, r.height].map((v) => Math.round(v * 100) / 100);
  const cut = (a, b) => ({ left: Math.max(a.left, b.left), top: Math.max(a.top, b.top), right: Math.min(a.right, b.right), bottom: Math.min(a.bottom, b.bottom) });
  const clips = new Map();
  // The part of the page in which something inside `el` can be seen.
  const clip = (el) => {
    if (!el) return { left: -1e9, top: -1e9, right: 1e9, bottom: 1e9 };
    if (clips.has(el)) return clips.get(el);
    const style = getComputedStyle(el);
    let out = clip(style.position === "fixed" ? null : style.position === "absolute" ? el.offsetParent : el.parentElement);
    const hides = style.overflowX !== "visible" || style.overflowY !== "visible" || /^(rect|inset)/.test(style.clip === "auto" ? style.clipPath : style.clip);
    if (hides && el !== document.body && el !== document.documentElement) out = cut(out, el.getBoundingClientRect());
    clips.set(el, out);
    return out;
  };
  const seen = (el, r) => {
    const c = cut(clip(el), r);
    return c.right - c.left > 1.5 && c.bottom - c.top > 1.5 && el.checkVisibility({ opacityProperty: true, visibilityProperty: true });
  };
  const css = ["display", "position", "fontFamily", "fontSize", "fontWeight", "lineHeight", "letterSpacing", "float", "overflowX", "transform", "gridTemplateColumns", "flex", "whiteSpace", "backgroundImage", "backgroundColor", "color", "boxShadow", "filter", "backdropFilter", "maskImage", "clipPath", "animationName", "opacity"];
  const dot = Object.assign(document.createElement("canvas"), { width: 1, height: 1 }).getContext("2d", { willReadFrequently: true });
  const bytes = (color) => {
    dot.clearRect(0, 0, 1, 1);
    dot.fillStyle = color;
    dot.fillRect(0, 0, 1, 1);
    return [...dot.getImageData(0, 0, 1, 1).data];
  };
  // Only what shows: the text of an element's own, its background and the borders with a width.
  const colors = (el, style) => {
    const found = {};
    const words = [...el.childNodes].some((n) => n.nodeType === 3 && n.data.trim());
    if (words && !(el instanceof SVGElement)) found.text = bytes(style.color);
    if (!(el instanceof SVGElement)) found.background = bytes(style.backgroundColor);
    for (const side of ["Top", "Right", "Bottom", "Left"]) {
      if (parseFloat(style[`border${side}Width`]) > 0) found[side.toLowerCase()] = bytes(style[`border${side}Color`]);
    }
    return found;
  };
  const elements = [];
  for (const el of document.body.querySelectorAll("*")) {
    if (el.checkVisibility && !el.checkVisibility()) continue;
    if (["script", "style", "template", "noscript", "br", "wbr", "source"].includes(el.localName)) continue;
    const box = el.getBoundingClientRect();
    const style = getComputedStyle(el);
    if (style.display === "contents") continue;
    elements.push({ xpath: xpath(el), tag: el.localName, class: String(el.getAttribute("class") ?? "").slice(0, 160), rect: rect(box), seen: seen(el, box), colors: colors(el, style), css: Object.fromEntries(css.map((p) => [p, String(style[p]).slice(0, 120)]).filter(([, v]) => !["", "none", "auto", "normal", "visible", "static", "0 1 auto"].includes(v))) });
  }
  const texts = [];
  const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    const el = node.parentElement;
    if (!node.data.trim() || !el || ["SCRIPT", "STYLE", "TEMPLATE", "NOSCRIPT", "TEXTAREA", "OPTION"].includes(el.tagName.toUpperCase())) continue;
    const range = document.createRange();
    range.selectNodeContents(node);
    const box = range.getBoundingClientRect();
    if (!box.width || !box.height) continue;
    const tops = new Set(Array.from(range.getClientRects(), (r) => Math.round(r.top / 3)));
    const style = getComputedStyle(el);
    texts.push({ xpath: xpath(el), text: node.data, rect: rect(box), lines: tops.size, seen: seen(el, box), font: `${style.fontWeight} ${style.fontSize} ${style.fontFamily}` });
  }
  for (const el of document.querySelectorAll("input, textarea, select")) {
    const text = el.localName === "select" ? el.selectedOptions[0]?.text : ["checkbox", "radio", "hidden", "range", "color", "file", "image"].includes(el.type) ? "" : el.type === "password" && el.value ? "" : el.value || el.placeholder;
    const box = el.getBoundingClientRect();
    if (!text?.trim() || !box.width) continue;
    texts.push({ xpath: xpath(el), text, rect: rect(box), lines: 1, control: true, seen: seen(el, box), font: "" });
  }
  let shadows = 0;
  for (const el of document.querySelectorAll("*")) if (el.shadowRoot) shadows += 1;
  return {
    url: location.href, title: document.title, language: document.documentElement.lang,
    inner: [innerWidth, innerHeight], page: [document.documentElement.scrollWidth, document.documentElement.scrollHeight],
    canvases: document.querySelectorAll("canvas").length, frames: document.querySelectorAll("iframe").length, shadows, elements, texts,
  };
})()
