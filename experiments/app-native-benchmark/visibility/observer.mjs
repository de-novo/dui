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

function hitTest(point, textElement) {
  const stack = document.elementsFromPoint(point.x, point.y).map((element) => {
    const containsTarget = element === textElement || flatContains(element, textElement);
    return {
      tag: element.tagName,
      id: element.id || null,
      inert: inertInFlatTree(element),
      paints: elementPaints(element),
      containsTarget,
    };
  });
  let top = null;
  for (const entry of stack) {
    // An inert preview that does not contain this text is not an occluder. The mounted
    // card host is inert and does contain its text, so it still counts as the target surface.
    if (entry.inert && !entry.containsTarget) continue;
    if (!entry.paints) continue;
    top = entry;
    break;
  }
  return {
    x: point.x,
    y: point.y,
    // An empty stack is not an occluder. Chrome can return none on a 1px viewport-edge sliver.
    occluded: Boolean(top) && !top.containsTarget,
    missed: !top,
    top,
    stack,
  };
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
    const hitTests = visibleRects.flatMap((rect) => interiorPoints(rect).map((point) => hitTest(point, element)));
    const tested = hitTests.filter((point) => !point.missed);
    const unoccluded = tested.filter((point) => !point.occluded).length;
    const geometricFraction = totalArea === 0 ? 0 : visibleArea / totalArea;
    const unoccludedFraction = tested.length === 0 ? geometricFraction : geometricFraction * (unoccluded / tested.length);
    const containers = element ? scrollableContainers(element) : [];
    const scrolledVisibility = clientRects.some((rect) => containers.some((container) => rectScrolledOut(rect, container)));
    const partiallyScrolled = clientRects.some((rect) => containers.some((container) => rectCrossesScrollport(rect, container)));
    const paintHidden = element ? paintSuppression(element) : { display: "missing" };
    matches.push({
      clientRects,
      clips,
      intersections,
      hitTests,
      unsupportedTransforms,
      paintHidden,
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
  const readableTarget = !match
    ? false
    : unsupported.length > 0 || match.paintHidden
      ? null
      : match.unoccludedFraction >= READABLE_MIN_FRACTION &&
        match.maxVisibleCssHeight > READABLE_MIN_CSS_PX &&
        match.hitTests.length > 0 &&
        match.hitTests.every((point) => !point.occluded);
  return {
    id: target.id,
    text: target.text,
    surface: target.surface,
    domExists: nodes.length > 0,
    priorPresenceOnly,
    readableTarget,
    scrolledVisibility: Boolean(match?.scrolledVisibility),
    partiallyScrolled: Boolean(match?.partiallyScrolled),
    occluded: Boolean(match?.occluded),
    geometricFraction: match?.geometricFraction ?? 0,
    unoccludedFraction: match?.unoccludedFraction ?? 0,
    maxVisibleCssHeight: match?.maxVisibleCssHeight ?? 0,
    falsePositive: Boolean(priorPresenceOnly.present && readableTarget === false),
    readableRule: {
      minUnoccludedFraction: READABLE_MIN_FRACTION,
      minVisibleCssPx: READABLE_MIN_CSS_PX,
      withheldWhen: "non-axis-aligned transform, opacity 0, visibility hidden, or display none",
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
      "Clip intersection is axis-aligned. Rotated, skewed, and perspective transforms are recorded and readableTarget is null.",
      "Occlusion samples up to nine interior points per visible rect. A sliver between samples can be missed. An empty elementsFromPoint stack is not an occluder.",
      "pointer-events: none occluders are omitted by elementsFromPoint and are not treated as occlusion.",
      "Inert elements that do not contain the target are not occluders, so an inert preview shell does not hide its own text.",
      "Opacity 0 and visibility hidden suppress readability but do not remove DOM existence.",
    ],
    targets: request.targets.map(measureTarget),
  };
}

globalThis.duiVisibility = { observeVisibility, presenceOnly, READABLE_MIN_FRACTION, READABLE_MIN_CSS_PX };
