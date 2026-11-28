// Geometry-aware visibility for text inside an open shadow tree and for light-DOM controls.
// No dependencies. Loaded as a classic script; measurement state stays on the returned object.
//
// The 6e9c499 mountedVisibleLabelsInOrder metric counted a string as present when shadow
// textContent contained it. That is replicated by presenceOnly() and is not visibility.

const READABLE_MIN_FRACTION = 0.5;
const READABLE_MIN_CSS_PX = 1;

function nearlyZero(value) {
  return Math.abs(value) < 1e-4;
}

function rectOf(domRect) {
  return { x: domRect.x, y: domRect.y, width: domRect.width, height: domRect.height };
}

function area(rect) {
  return Math.max(0, rect.width) * Math.max(0, rect.height);
}

function classifyTransform(value) {
  if (!value || value === "none") return { axisAligned: true, kind: "none", value: value ?? "none" };
  const matrix2 = value.match(/^matrix\(\s*([^)]+)\)$/);
  if (matrix2) {
    const components = matrix2[1].split(",").map((part) => Number(part.trim()));
    const axisAligned = components.length === 6 && nearlyZero(components[1]) && nearlyZero(components[2]);
    return {
      axisAligned,
      kind: axisAligned ? "matrix-axis-aligned" : "matrix-rotated-or-skewed",
      value,
      components,
    };
  }
  const matrix3 = value.match(/^matrix3d\(\s*([^)]+)\)$/);
  if (matrix3) {
    const components = matrix3[1].split(",").map((part) => Number(part.trim()));
    const axisAligned =
      components.length === 16 &&
      nearlyZero(components[1]) &&
      nearlyZero(components[2]) &&
      nearlyZero(components[3]) &&
      nearlyZero(components[4]) &&
      nearlyZero(components[6]) &&
      nearlyZero(components[7]) &&
      nearlyZero(components[8]) &&
      nearlyZero(components[9]) &&
      nearlyZero(components[11]) &&
      nearlyZero(components[14]) &&
      Math.abs(components[10] - 1) < 1e-3 &&
      Math.abs(components[15] - 1) < 1e-3;
    return {
      axisAligned,
      kind: axisAligned ? "matrix3d-axis-aligned" : "matrix3d-unsupported",
      value,
      components,
    };
  }
  return { axisAligned: false, kind: "unsupported", value };
}

function flatParent(node) {
  const parent = node.parentNode;
  if (!parent) return null;
  if (parent instanceof ShadowRoot) return parent.host;
  if (parent.nodeType === 1) return parent;
  return null;
}

function flatAncestors(node) {
  const ancestors = [];
  const seen = new Set();
  let current = node.nodeType === 3 ? node.parentElement : node;
  while (current && !seen.has(current)) {
    seen.add(current);
    ancestors.push(current);
    current = flatParent(current);
  }
  return ancestors;
}

function flatContains(ancestor, node) {
  let current = node;
  const seen = new Set();
  while (current && !seen.has(current)) {
    if (current === ancestor) return true;
    seen.add(current);
    current = flatParent(current) ?? (current.parentNode instanceof ShadowRoot ? current.parentNode.host : current.parentNode);
    if (current && current.nodeType !== 1) break;
  }
  return false;
}

function paddingBox(element) {
  const box = element.getBoundingClientRect();
  const style = getComputedStyle(element);
  const left = Number.parseFloat(style.borderLeftWidth) || 0;
  const right = Number.parseFloat(style.borderRightWidth) || 0;
  const top = Number.parseFloat(style.borderTopWidth) || 0;
  const bottom = Number.parseFloat(style.borderBottomWidth) || 0;
  return {
    x: box.x + left,
    y: box.y + top,
    width: Math.max(0, box.width - left - right),
    height: Math.max(0, box.height - top - bottom),
  };
}

function intersectAxis(subject, clip) {
  let left = subject.x;
  let top = subject.y;
  let right = subject.x + subject.width;
  let bottom = subject.y + subject.height;
  if (clip.clipsX) {
    left = Math.max(left, clip.rect.x);
    right = Math.min(right, clip.rect.x + clip.rect.width);
  }
  if (clip.clipsY) {
    top = Math.max(top, clip.rect.y);
    bottom = Math.min(bottom, clip.rect.y + clip.rect.height);
  }
  if (right - left <= 0 || bottom - top <= 0) return null;
  return { x: left, y: top, width: right - left, height: bottom - top };
}

function paintSuppression(element) {
  for (const node of flatAncestors(element)) {
    const style = getComputedStyle(node);
    if (style.display === "none" || style.visibility === "hidden" || Number(style.opacity) === 0) {
      return { display: style.display, visibility: style.visibility, opacity: style.opacity, tag: node.tagName, id: node.id || null };
    }
  }
  return null;
}

function inertInFlatTree(element) {
  for (const node of flatAncestors(element)) {
    if (node.inert || node.hasAttribute?.("inert")) return true;
  }
  return false;
}

function elementPaints(element) {
  const style = getComputedStyle(element);
  return style.display !== "none" && style.visibility !== "hidden" && Number(style.opacity) !== 0;
}

function colorAlpha(color) {
  if (!color || color === "transparent") return 0;
  const match = color.match(/rgba?\(([^)]+)\)/);
  if (!match) return null;
  const parts = match[1].split(/[,\s/]+/).filter((part) => part.length > 0);
  if (parts.length < 3) return null;
  const alpha = parts.length >= 4 ? Number(parts[3]) : 1;
  return Number.isFinite(alpha) ? alpha : null;
}

const REPLACED_TAGS = new Set(["IMG", "CANVAS", "SVG", "VIDEO", "IFRAME", "OBJECT", "EMBED"]);

function pseudoPaints(element) {
  for (const name of ["::before", "::after"]) {
    const style = getComputedStyle(element, name);
    const content = style.content;
    if (!content || content === "none" || content === "normal") continue;
    if (style.display === "none" || style.visibility === "hidden") continue;
    if (!(Number(style.opacity) > 0)) continue;
    return true;
  }
  return false;
}

// DOM paint only. This is not a pixel sample. A transparent CSS background does
// not make a replaced element or a painting pseudo transparent: those pixels are
// unsupported, so they cannot clear the text and cannot be confirmed opaque.
function paintFact(element) {
  const style = getComputedStyle(element);
  if (style.display === "none" || style.visibility === "hidden") return { kind: "suppressed", paints: false, opaque: false };
  const opacity = Number(style.opacity);
  if (!(opacity > 0)) return { kind: "opacity-0", paints: false, opaque: false };
  const backdrop = style.backdropFilter || style.webkitBackdropFilter;
  if (style.filter !== "none" || style.mixBlendMode !== "normal" || (backdrop && backdrop !== "none")) {
    return { kind: "unsupported-effect", paints: null, opaque: null };
  }
  const mask = style.maskImage || style.webkitMaskImage;
  if (mask && mask !== "none") return { kind: "unsupported-mask", paints: null, opaque: null };
  if (REPLACED_TAGS.has(element.tagName.toUpperCase())) return { kind: "replaced-element", paints: null, opaque: null };
  if (pseudoPaints(element)) return { kind: "pseudo-element", paints: null, opaque: null };
  if (style.backgroundImage !== "none") return { kind: "background-image", paints: null, opaque: null };
  if (style.boxShadow !== "none") return { kind: "box-shadow", paints: null, opaque: null };
  const background = colorAlpha(style.backgroundColor);
  if (background === null) return { kind: "unknown-color", paints: null, opaque: null };
  if (opacity < 1 && background > 0) return { kind: "partial-opacity", paints: true, opaque: false };
  if (background >= 1 && opacity >= 1) return { kind: "opaque", paints: true, opaque: true };
  if (background > 0) return { kind: "translucent", paints: true, opaque: false };
  return { kind: "transparent", paints: false, opaque: false };
}

function hitSkip(element) {
  const style = getComputedStyle(element);
  if (style.pointerEvents === "none") return "pointer-events-none";
  if (inertInFlatTree(element)) return "inert";
  return null;
}

function eachElement(visitor) {
  const visit = (node) => {
    if (node.nodeType === 1) {
      visitor(node);
      if (node.shadowRoot) visit(node.shadowRoot);
      for (const child of node.children) visit(child);
      return;
    }
    if (node instanceof ShadowRoot) {
      for (const child of node.children) visit(child);
    }
  };
  visit(document.documentElement);
}

function stackingZ(element) {
  for (const node of flatAncestors(element)) {
    const style = getComputedStyle(node);
    if (style.position !== "static" && style.zIndex !== "auto") {
      const value = Number(style.zIndex);
      return Number.isFinite(value) ? value : null;
    }
  }
  return 0;
}

// Non-z-index stacking contexts. A second positioned z-index is counted separately.
// Comparing those numbers, or a disconnected tree-order bit, is not paint order.
function otherStackingContext(style) {
  if (Number(style.opacity) < 1) return true;
  if (style.transform && style.transform !== "none") return true;
  if (style.filter && style.filter !== "none") return true;
  if (style.perspective && style.perspective !== "none") return true;
  if (style.mixBlendMode && style.mixBlendMode !== "normal") return true;
  if (style.isolation === "isolate") return true;
  const backdrop = style.backdropFilter || style.webkitBackdropFilter;
  if (backdrop && backdrop !== "none") return true;
  if (/(^|\s)(layout|paint|strict|content)(\s|$)/.test(style.contain || "")) return true;
  if (/(^|[,\s])(transform|opacity|filter|perspective)([,\s]|$)/.test(style.willChange || "")) return true;
  const mask = style.maskImage || style.webkitMaskImage;
  if (mask && mask !== "none") return true;
  return false;
}

function stackingFacts(element) {
  let zCount = 0;
  let other = false;
  for (const node of flatAncestors(element)) {
    if (node === document.documentElement) continue;
    const style = getComputedStyle(node);
    if (style.position !== "static" && style.zIndex !== "auto") zCount += 1;
    if (otherStackingContext(style)) other = true;
  }
  return { zCount, other };
}

// One positioned z-index against auto, in a context this helper understands.
// Nested z-index or a non-z-index context is not compared.
function simpleStackingPair(candidate, textElement) {
  const candidateFacts = stackingFacts(candidate);
  const targetFacts = stackingFacts(textElement);
  if (candidateFacts.other || targetFacts.other) return false;
  if (candidateFacts.zCount > 1 || targetFacts.zCount > 1) return false;
  return true;
}

function rootHost(node) {
  const root = node.getRootNode();
  return root instanceof ShadowRoot ? root.host : node;
}

// Host tree order is paint order only for two different hosts in one tree,
// with no z-index and no other stacking context on the way to the root.
function provenHostContext(hostA, hostB) {
  if (!(hostA instanceof Element) || !(hostB instanceof Element) || hostA === hostB) return false;
  if (hostA.compareDocumentPosition(hostB) & Node.DOCUMENT_POSITION_DISCONNECTED) return false;
  const factsA = stackingFacts(hostA);
  const factsB = stackingFacts(hostB);
  if (factsA.other || factsB.other || factsA.zCount > 0 || factsB.zCount > 0) return false;
  return true;
}

function paintsAfter(reference, candidate) {
  if (reference === candidate) return false;
  if (flatContains(reference, candidate)) return true;
  const position = reference.compareDocumentPosition(candidate);
  // Different shadow trees set DISCONNECTED together with PRECEDING or FOLLOWING.
  // That order bit is implementation-specific. Do not read it.
  if (position & Node.DOCUMENT_POSITION_DISCONNECTED) {
    const hostA = rootHost(reference);
    const hostB = rootHost(candidate);
    if (hostA === hostB || (hostA === reference && hostB === candidate)) return null;
    if (!provenHostContext(hostA, hostB)) return null;
    return paintsAfter(hostA, hostB);
  }
  if (position & Node.DOCUMENT_POSITION_FOLLOWING) return true;
  if (position & Node.DOCUMENT_POSITION_PRECEDING) return false;
  return null;
}

function aboveTarget(candidate, textElement) {
  if (candidate === textElement || flatContains(candidate, textElement)) return false;
  if (!simpleStackingPair(candidate, textElement)) return null;
  const candidateZ = stackingZ(candidate);
  const targetZ = stackingZ(textElement);
  if (candidateZ === null || targetZ === null) return null;
  if (candidateZ !== targetZ) return candidateZ > targetZ;
  return paintsAfter(textElement, candidate);
}

function collectPaintCandidates(textElement) {
  const candidates = [];
  eachElement((element) => {
    if (element === textElement || flatContains(element, textElement)) return;
    const tag = element.tagName;
    if (tag === "SCRIPT" || tag === "STYLE" || tag === "HEAD" || tag === "META" || tag === "LINK" || tag === "TITLE") return;
    const box = element.getBoundingClientRect();
    if (box.width <= 0 || box.height <= 0) return;
    const above = aboveTarget(element, textElement);
    if (above === false) return;
    const fact = paintFact(element);
    candidates.push({
      element,
      tag,
      id: element.id || null,
      box,
      kind: fact.kind,
      opaque: fact.opaque,
      paints: fact.paints,
      above,
      skip: hitSkip(element),
    });
  });
  return candidates;
}

function coversAtPoint(candidates, point, stackElements) {
  const covers = [];
  for (const candidate of candidates) {
    const box = candidate.box;
    if (point.x < box.left || point.y < box.top || point.x >= box.right || point.y >= box.bottom) continue;
    const inStack = stackElements.has(candidate.element);
    if (!candidate.skip && inStack) continue;
    covers.push({
      tag: candidate.tag,
      id: candidate.id,
      kind: candidate.kind,
      opaque: candidate.opaque,
      paints: candidate.paints,
      above: candidate.above,
      skip: candidate.skip,
    });
  }
  return covers;
}

function classifyCovers(covers) {
  let confirmed = false;
  let unknown = false;
  let transparent = false;
  const ids = [];
  const transparentIds = [];
  for (const cover of covers) {
    const ignored = cover.kind === "transparent" || cover.kind === "suppressed" || cover.kind === "opacity-0" || cover.paints === false;
    if (ignored) {
      if (cover.above === true) {
        transparent = true;
        if (cover.id) transparentIds.push(cover.id);
      }
      continue;
    }
    if (cover.above === true && cover.opaque === true) {
      confirmed = true;
      if (cover.id) ids.push(cover.id);
      continue;
    }
    unknown = true;
  }
  return { confirmed, unknown, transparent, ids, transparentIds };
}

function clipChain(element) {
  const clips = [];
  const unsupportedTransforms = [];
  for (const node of flatAncestors(element)) {
    const style = getComputedStyle(node);
    const transform = classifyTransform(style.transform);
    if (!transform.axisAligned) {
      unsupportedTransforms.push({
        tag: node.tagName,
        id: node.id || null,
        transform: transform.value,
        kind: transform.kind,
        reason:
          "Overflow intersection uses axis-aligned boxes. A rotated, skewed, or perspective transform can overstate the visible region, so readableTarget is withheld.",
      });
    }
    const clipsX = style.overflowX !== "visible";
    const clipsY = style.overflowY !== "visible";
    if (!clipsX && !clipsY) continue;
    const scrollableX = style.overflowX === "auto" || style.overflowX === "scroll" || style.overflowX === "overlay";
    const scrollableY = style.overflowY === "auto" || style.overflowY === "scroll" || style.overflowY === "overlay";
    clips.push({
      tag: node.tagName,
      id: node.id || null,
      overflowX: style.overflowX,
      overflowY: style.overflowY,
      clipsX,
      clipsY,
      scrollableX,
      scrollableY,
      rect: paddingBox(node),
      scroll: {
        scrollLeft: node.scrollLeft,
        scrollTop: node.scrollTop,
        scrollWidth: node.scrollWidth,
        scrollHeight: node.scrollHeight,
        clientWidth: node.clientWidth,
        clientHeight: node.clientHeight,
      },
    });
  }
  return { clips, unsupportedTransforms };
}

function interiorPoints(rect) {
  if (rect.width <= 0 || rect.height <= 0) return [];
  const narrow = rect.width < 4;
  const short = rect.height < 4;
  const xs = narrow ? [rect.x + rect.width / 2] : [rect.x + rect.width * 0.25, rect.x + rect.width * 0.5, rect.x + rect.width * 0.75];
  const ys = short ? [rect.y + rect.height / 2] : [rect.y + rect.height * 0.25, rect.y + rect.height * 0.5, rect.y + rect.height * 0.75];
  const points = [];
  for (const y of ys) {
    for (const x of xs) points.push({ x, y });
  }
  return points;
}

function hitTest(point, textElement, lineIndex, candidates) {
  const elements = document.elementsFromPoint(point.x, point.y);
  const stack = elements.map((element) => {
    const fact = paintFact(element);
    return {
      tag: element.tagName,
      id: element.id || null,
      inert: inertInFlatTree(element),
      paints: elementPaints(element),
      containsTarget: element === textElement || flatContains(element, textElement),
      paint: fact.kind,
      opaque: fact.opaque,
    };
  });
  let top = null;
  let topElement = null;
  for (let index = 0; index < stack.length; index += 1) {
    const entry = stack[index];
    // An inert preview that does not contain this text is not a hit-test occluder.
    // The mounted card host is inert and does contain its text, so a document ancestor
    // can still be returned as the shared retarget of everything inside the shadow tree.
    if (entry.inert && !entry.containsTarget) continue;
    if (!entry.paints) continue;
    top = entry;
    topElement = elements[index];
    break;
  }
  const root = textElement.getRootNode();
  return {
    x: point.x,
    y: point.y,
    lineIndex,
    // Hit-test occlusion only. An empty stack is a miss, not proof the paint is clear.
    occluded: Boolean(top) && !top.containsTarget,
    missed: !top,
    documentRetarget: Boolean(topElement) && root instanceof ShadowRoot && !root.contains(topElement),
    top,
    stack,
    paintCovers: coversAtPoint(candidates, point, new Set(elements)),
  };
}

function stackVisual(hit) {
  if (!hit.occluded || !hit.top) return "clear";
  if (hit.top.paint === "transparent" || hit.top.paint === "suppressed" || hit.top.paint === "opacity-0") return "clear";
  if (hit.top.opaque === true) return "opaque";
  return "unknown";
}

// Chrome returns no elements in the last half pixel of the viewport. Inside the
// viewport it still returns the document element after pointer-events:none or
// inert removes every other box. Neither stack identifies the paint.
function unconfirmedHit(hit) {
  if (hit.missed || hit.stack.length === 0) return true;
  return hit.stack.every((entry) => entry.tag === "HTML" || entry.tag === "BODY");
}

function scrollableContainers(element) {
  const containers = [];
  for (const node of flatAncestors(element)) {
    const style = getComputedStyle(node);
    const scrollableY = style.overflowY === "auto" || style.overflowY === "scroll" || style.overflowY === "overlay";
    const scrollableX = style.overflowX === "auto" || style.overflowX === "scroll" || style.overflowX === "overlay";
    const scrollingElement = node === document.scrollingElement;
    const overflows = node.scrollHeight > node.clientHeight + 1 || node.scrollWidth > node.clientWidth + 1;
    if (scrollableX || scrollableY || (scrollingElement && overflows)) {
      containers.push({
        element: node,
        scrollableX: scrollableX || (scrollingElement && node.scrollWidth > node.clientWidth + 1),
        scrollableY: scrollableY || (scrollingElement && node.scrollHeight > node.clientHeight + 1),
      });
    }
  }
  return containers;
}

function scrollportBox(element) {
  // The document element's border box can be the whole scroll height. Its scrollport is the viewport.
  if (element === document.scrollingElement || element === document.documentElement) {
    return { x: 0, y: 0, width: window.innerWidth, height: window.innerHeight };
  }
  return paddingBox(element);
}

function rectScrolledOut(rect, container) {
  const box = scrollportBox(container.element);
  const contentTop = rect.y - box.y + container.element.scrollTop;
  const contentLeft = rect.x - box.x + container.element.scrollLeft;
  const contentBottom = contentTop + rect.height;
  const contentRight = contentLeft + rect.width;
  const withinY = contentBottom > 0 && contentTop < container.element.scrollHeight;
  const withinX = contentRight > 0 && contentLeft < container.element.scrollWidth;
  const outsideY = rect.y + rect.height <= box.y + 0.5 || rect.y >= box.y + box.height - 0.5;
  const outsideX = rect.x + rect.width <= box.x + 0.5 || rect.x >= box.x + box.width - 0.5;
  return (container.scrollableY && withinY && outsideY) || (container.scrollableX && withinX && outsideX);
}

function rectCrossesScrollport(rect, container) {
  const box = scrollportBox(container.element);
  const startsBefore = (container.scrollableY && rect.y < box.y - 0.5) || (container.scrollableX && rect.x < box.x - 0.5);
  const endsAfter =
    (container.scrollableY && rect.y + rect.height > box.y + box.height + 0.5) ||
    (container.scrollableX && rect.x + rect.width > box.x + box.width + 0.5);
  const overlaps =
    rect.x < box.x + box.width &&
    rect.x + rect.width > box.x &&
    rect.y < box.y + box.height &&
    rect.y + rect.height > box.y;
  return overlaps && (startsBefore || endsAfter);
}

function textNodesUnder(root, needle) {
  const found = [];
  const walk = (node) => {
    if (node.nodeType === 3) {
      if (node.data.includes(needle)) found.push(node);
      return;
    }
    if (node.nodeType === 1 && node.shadowRoot) walk(node.shadowRoot);
    for (const child of node.childNodes) walk(child);
  };
  walk(root);
  return found;
}

function presenceOnly(target) {
  if (target.presence === "shadow-textContent") {
    const host = document.querySelector(target.host);
    const shadow = host?.shadowRoot;
    const text = shadow
      ? [...shadow.children].filter((element) => element.tagName !== "STYLE").map((element) => element.textContent).join(" ")
      : "";
    return {
      name: "shadow-textContent-includes",
      source: "6e9c499 mountedVisibleLabelsInOrder",
      present: text.includes(target.text),
      textLength: text.length,
    };
  }
  const element = document.querySelector(target.selector);
  const text = element?.textContent ?? "";
  return {
    name: "textContent-includes",
    source: "presence-only control label",
    present: text.includes(target.text),
    textLength: text.length,
  };
}

function measureTarget(target) {
  const priorPresenceOnly = presenceOnly(target);
  const root = document.querySelector(target.host ?? target.selector);
  const nodes = root ? textNodesUnder(root, target.text) : [];
  const matches = [];
  for (const node of nodes) {
    const start = node.data.indexOf(target.text);
    const range = document.createRange();
    range.setStart(node, start);
    range.setEnd(node, start + target.text.length);
    const element = node.parentElement;
    const clientRects = [...range.getClientRects()].map(rectOf).filter((rect) => rect.width > 0 || rect.height > 0);
    const { clips, unsupportedTransforms } = element ? clipChain(element) : { clips: [], unsupportedTransforms: [] };
    const viewport = {
      tag: "VIEWPORT",
      id: null,
      overflowX: "clip",
      overflowY: "clip",
      clipsX: true,
      clipsY: true,
      scrollableX: false,
      scrollableY: false,
      rect: { x: 0, y: 0, width: window.innerWidth, height: window.innerHeight },
      scroll: null,
    };
    const chain = [...clips, viewport];
    const intersections = [];
    for (const clientRect of clientRects) {
      let current = clientRect;
      const applied = [];
      for (const clip of chain) {
        const next = intersectAxis(current, clip);
        applied.push({ id: clip.id, tag: clip.tag, kept: Boolean(next) });
        if (!next) {
          current = null;
          break;
        }
        current = next;
      }
      intersections.push({ source: clientRect, visible: current, clips: applied });
    }
    const totalArea = clientRects.reduce((sum, rect) => sum + area(rect), 0);
    const visibleRects = intersections.map((entry) => entry.visible).filter(Boolean);
    const visibleArea = visibleRects.reduce((sum, rect) => sum + area(rect), 0);
    const candidates = visibleRects.length > 0 && element ? collectPaintCandidates(element) : [];
    const hitTests = [];
    visibleRects.forEach((rect, lineIndex) => {
      for (const point of interiorPoints(rect)) hitTests.push(hitTest(point, element, lineIndex, candidates));
    });
    const tested = hitTests.filter((point) => !point.missed);
    const unoccluded = tested.filter((point) => !point.occluded).length;
    const geometricFraction = totalArea === 0 ? 0 : visibleArea / totalArea;
    const unoccludedFraction = tested.length === 0 ? geometricFraction : geometricFraction * (unoccluded / tested.length);
    const containers = element ? scrollableContainers(element) : [];
    const scrolledVisibility = clientRects.some((rect) => containers.some((container) => rectScrolledOut(rect, container)));
    const partiallyScrolled = clientRects.some((rect) => containers.some((container) => rectCrossesScrollport(rect, container)));
    const paintHidden = element ? paintSuppression(element) : { display: "missing" };
    // A pseudo on the text or an ancestor is not a candidate box, and it can still paint.
    const pseudoPaint = element ? flatAncestors(element).some((node) => pseudoPaints(node)) : false;
    matches.push({
      clientRects,
      clips,
      intersections,
      hitTests,
      unsupportedTransforms,
      paintHidden,
      pseudoPaint,
      totalArea,
      visibleArea,
      geometricFraction,
      unoccludedFraction,
      maxVisibleCssHeight: visibleRects.reduce((max, rect) => Math.max(max, rect.height), 0),
      scrolledVisibility,
      partiallyScrolled,
      occluded: hitTests.some((point) => point.occluded),
      scroll: containers.map((container) => ({
        tag: container.element.tagName,
        id: container.element.id || null,
        scrollableX: container.scrollableX,
        scrollableY: container.scrollableY,
        scrollLeft: container.element.scrollLeft,
        scrollTop: container.element.scrollTop,
        scrollWidth: container.element.scrollWidth,
        scrollHeight: container.element.scrollHeight,
        clientWidth: container.element.clientWidth,
        clientHeight: container.element.clientHeight,
      })),
    });
    range.detach?.();
  }
  const match = matches[0] ?? null;
  const unsupported = match?.unsupportedTransforms ?? [];
  const hitTests = match?.hitTests ?? [];
  const coverSummary = classifyCovers(hitTests.flatMap((point) => point.paintCovers));
  const stackKinds = hitTests.map(stackVisual);
  const stackOpaque = stackKinds.includes("opaque");
  const stackUnknown = stackKinds.includes("unknown");
  const emptyHitStack = hitTests.length > 0 && hitTests.every(unconfirmedHit);
  const documentRetarget = hitTests.some((point) => point.documentRetarget);
  const geometryClear = Boolean(
    match && match.geometricFraction >= READABLE_MIN_FRACTION && match.maxVisibleCssHeight > READABLE_MIN_CSS_PX,
  );
  // Previous positive result. It treats a hit-test miss, a pointer-events:none cover,
  // an inert cover, and a shadow retarget to a containing ancestor as clear.
  const hitTestCandidate = !match
    ? false
    : unsupported.length > 0 || match.paintHidden
      ? null
      : match.unoccludedFraction >= READABLE_MIN_FRACTION &&
        match.maxVisibleCssHeight > READABLE_MIN_CSS_PX &&
        hitTests.length > 0 &&
        hitTests.every((point) => !point.occluded);
  let readableTarget = false;
  let readability = "absent";
  if (!match) {
    readableTarget = false;
    readability = "absent";
  } else if (unsupported.length > 0 || match.paintHidden) {
    readableTarget = null;
    readability = "withheld";
  } else if (!geometryClear) {
    readableTarget = false;
    readability = "geometry";
  } else if (stackOpaque || coverSummary.confirmed) {
    readableTarget = false;
    readability = stackOpaque ? "hit-occluded" : "unhittable-opaque";
  } else if (stackUnknown || coverSummary.unknown || match.pseudoPaint) {
    readableTarget = null;
    readability = "withheld-unsupported-paint";
  } else if (emptyHitStack) {
    readableTarget = null;
    readability = "withheld-empty-hit-stack";
  } else {
    readableTarget = true;
    readability = "readable";
  }
  const paint = {
    confirmedOpaque: Boolean(stackOpaque || coverSummary.confirmed),
    unsupportedPaint: Boolean(stackUnknown || coverSummary.unknown || match?.pseudoPaint),
    emptyHitStack,
    documentRetarget,
    ignoredTransparent: coverSummary.transparent,
    coverIds: [...new Set(coverSummary.ids)],
    transparentIds: [...new Set(coverSummary.transparentIds)],
    lineCount: match?.clientRects.length ?? 0,
    lineIndexes: [...new Set(hitTests.map((point) => point.lineIndex))],
  };
  return {
    id: target.id,
    text: target.text,
    surface: target.surface,
    domExists: nodes.length > 0,
    priorPresenceOnly,
    hitTestCandidate,
    readableTarget,
    readability,
    paint,
    scrolledVisibility: Boolean(match?.scrolledVisibility),
    partiallyScrolled: Boolean(match?.partiallyScrolled),
    occluded: Boolean(match?.occluded),
    geometricFraction: match?.geometricFraction ?? 0,
    unoccludedFraction: match?.unoccludedFraction ?? 0,
    maxVisibleCssHeight: match?.maxVisibleCssHeight ?? 0,
    falsePositive: Boolean(priorPresenceOnly.present && readableTarget === false),
    hitTestFalseClear: hitTestCandidate === true && readableTarget !== true,
    readableRule: {
      minUnoccludedFraction: READABLE_MIN_FRACTION,
      minVisibleCssPx: READABLE_MIN_CSS_PX,
      withheldWhen:
        "non-axis-aligned transform, suppressed paint, unsupported paint (replaced elements, pseudos, nested stacking, unproven shadow order), or an empty elementsFromPoint stack when geometry would otherwise pass",
    },
    raw: {
      matchCount: matches.length,
      matches,
    },
  };
}

function observeVisibility(request) {
  return {
    viewport: {
      innerWidth: window.innerWidth,
      innerHeight: window.innerHeight,
      devicePixelRatio: window.devicePixelRatio,
    },
    limitations: [
      "hitTestCandidate is the previous hit-test positive. It is not readability. A positive hitTestCandidate can be a false clear.",
      "readableTarget true is a geometric and supported-stack candidate. It is not visual readability. A screenshot is the independent primary proof.",
      "Opaque pointer-events:none and inert covers in a supported stack are not readable. Visible img, canvas, svg, video, iframe, object, and embed elements stay unsupported even when their CSS background is transparent.",
      "compareDocumentPosition across shadow trees is disconnected and can include an implementation-specific order bit. That bit is not paint order. Host order counts only when both hosts share a tree and neither has a z-index or another stacking context. Nested stacking and painting ::before or ::after pseudos also withhold readableTarget. This helper does not simulate full CSS.",
      "An empty elementsFromPoint stack does not clear the text. Chrome also returns only html or body when every other box is inert or pointer-events:none. That fallback is the same as an empty stack: when geometry would otherwise pass, readableTarget is null.",
      "elementsFromPoint can retarget every shadow-internal paint to one document ancestor that contains the target. That retarget is not proof the glyphs are clear.",
      "Fully transparent CSS covers are not paint. Background images, shadows, filters, masks, partial opacity, and unresolved stacking withhold readableTarget.",
      "Clip intersection is axis-aligned. Rotated, skewed, and perspective transforms are recorded and readableTarget is null.",
      "Samples are up to nine interior points on each line box. A sliver between samples can be missed. Single-line and multiline text are sampled separately.",
      "Opacity 0, visibility hidden, and display none suppress readability but do not remove DOM existence.",
    ],
    targets: request.targets.map(measureTarget),
  };
}

globalThis.duiVisibility = { observeVisibility, presenceOnly, READABLE_MIN_FRACTION, READABLE_MIN_CSS_PX };
