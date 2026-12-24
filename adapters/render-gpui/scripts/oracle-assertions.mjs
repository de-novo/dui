import fs from "node:fs";

/** Capture pixels per CSS pixel: the backing scale of the capture window. */
const SCALE = 2;

function sample(x, y, rgb, tolerance = 2) {
  return { x: Math.round(x * SCALE), y: Math.round(y * SCALE), rgb, tolerance };
}

function exactRectSamples(x, y, width, height, inside, outside = "#ffffff") {
  const cx = x + width / 2;
  const cy = y + height / 2;
  return [
    sample(x - 0.5, cy, outside),
    sample(x, cy, inside),
    sample(x + width - 0.5, cy, inside),
    sample(x + width, cy, outside),
    sample(cx, y - 0.5, outside),
    sample(cx, y, inside),
    sample(cx, y + height - 0.5, inside),
    sample(cx, y + height, outside),
  ];
}

function lengthPixels(value, viewport) {
  if (value.kind === "clamp") {
    const min = lengthPixels(value.min, viewport);
    const preferred = lengthPixels(value.preferred, viewport);
    const max = lengthPixels(value.max, viewport);
    return Math.min(Math.max(preferred, min), max);
  }
  switch (value.unit) {
    case "px":
    case "dp":
      return value.value;
    case "sp":
      return value.value;
    case "rem":
    case "em":
      return value.value * 16;
    case "pt":
      return (value.value * 4) / 3;
    case "vw":
    case "svw":
    case "lvw":
    case "dvw":
      return (value.value * viewport.width) / 100;
    case "vh":
    case "svh":
    case "lvh":
    case "dvh":
      return (value.value * viewport.height) / 100;
    case "vmin":
      return (value.value * Math.min(viewport.width, viewport.height)) / 100;
    case "vmax":
      return (value.value * Math.max(viewport.width, viewport.height)) / 100;
    default:
      throw new Error(`oracle assertion cannot resolve unit ${value.unit}`);
  }
}

function radiusLengths(value, viewport, box) {
  if (value.kind === "clamp") {
    const min = radiusLengths(value.min, viewport, box);
    const preferred = radiusLengths(value.preferred, viewport, box);
    const max = radiusLengths(value.max, viewport, box);
    return {
      horizontal: Math.min(Math.max(preferred.horizontal, min.horizontal), max.horizontal),
      vertical: Math.min(Math.max(preferred.vertical, min.vertical), max.vertical),
    };
  }
  if (value.unit === "percent") {
    return {
      horizontal: (value.value * box.width) / 100,
      vertical: (value.value * box.height) / 100,
    };
  }
  const length = lengthPixels(value, viewport);
  return { horizontal: length, vertical: length };
}

function ellipseNormal(x, y, centerX, centerY, horizontal, vertical) {
  const gx = (x - centerX) / horizontal ** 2;
  const gy = (y - centerY) / vertical ** 2;
  const length = Math.hypot(gx, gy);
  return { x: gx / length, y: gy / length };
}

function ellipticalBoundarySamples(boundaryX, boundaryY, centerX, centerY, horizontal, vertical, fillRgb) {
  const margin = 1.25;
  const outward = ellipseNormal(boundaryX, boundaryY, centerX, centerY, horizontal, vertical);
  return [
    sample(boundaryX + outward.x * margin, boundaryY + outward.y * margin, "#ffffff"),
    sample(boundaryX - outward.x * margin, boundaryY - outward.y * margin, fillRgb),
  ];
}

function ellipticalCornerSamples(cornerX, cornerY, horizontal, vertical, inwardX, inwardY, fillRgb) {
  const centerX = cornerX + inwardX * horizontal;
  const centerY = cornerY + inwardY * vertical;
  const samples = [];
  for (const fraction of [0.25, 0.5, 0.75]) {
    const scanY = cornerY + inwardY * fraction * vertical;
    const verticalDistance = Math.abs(centerY - scanY) / vertical;
    const horizontalExtent = horizontal * Math.sqrt(Math.max(0, 1 - verticalDistance ** 2));
    const boundaryX = centerX - inwardX * horizontalExtent;
    samples.push(
      ...ellipticalBoundarySamples(boundaryX, scanY, centerX, centerY, horizontal, vertical, fillRgb),
    );

    const scanX = cornerX + inwardX * fraction * horizontal;
    const horizontalDistance = Math.abs(centerX - scanX) / horizontal;
    const verticalExtent = vertical * Math.sqrt(Math.max(0, 1 - horizontalDistance ** 2));
    const boundaryY = centerY - inwardY * verticalExtent;
    samples.push(
      ...ellipticalBoundarySamples(scanX, boundaryY, centerX, centerY, horizontal, vertical, fillRgb),
    );
  }
  return samples;
}

function radiusSamples(box, radius, fillRgb) {
  const scale = Math.min(
    1,
    radius.horizontal > 0 ? box.width / (2 * radius.horizontal) : 1,
    radius.vertical > 0 ? box.height / (2 * radius.vertical) : 1,
  );
  const horizontal = radius.horizontal * scale;
  const vertical = radius.vertical * scale;
  const x = box.x;
  const y = box.y;
  const width = box.width;
  const height = box.height;
  if (horizontal <= 0 || vertical <= 0) return exactRectSamples(x, y, width, height, fillRgb);
  return [
    ...exactRectSamples(x, y, width, height, fillRgb),
    sample(x + horizontal * 0.1, y + vertical * 0.1, "#ffffff"),
    sample(x + horizontal * 0.4, y + vertical * 0.4, fillRgb),
    sample(x + width - horizontal * 0.1, y + vertical * 0.1, "#ffffff"),
    sample(x + width - horizontal * 0.4, y + vertical * 0.4, fillRgb),
    sample(x + horizontal * 0.1, y + height - vertical * 0.1, "#ffffff"),
    sample(x + horizontal * 0.4, y + height - vertical * 0.4, fillRgb),
    sample(x + width - horizontal * 0.1, y + height - vertical * 0.1, "#ffffff"),
    sample(x + width - horizontal * 0.4, y + height - vertical * 0.4, fillRgb),
    ...ellipticalCornerSamples(x, y, horizontal, vertical, 1, 1, fillRgb),
    ...ellipticalCornerSamples(x + width, y, horizontal, vertical, -1, 1, fillRgb),
    ...ellipticalCornerSamples(x, y + height, horizontal, vertical, 1, -1, fillRgb),
    ...ellipticalCornerSamples(x + width, y + height, horizontal, vertical, -1, -1, fillRgb),
  ];
}

function borderRingSamples(box, borderRgb, fillRgb) {
  const x = box.x;
  const y = box.y;
  const width = box.width;
  const height = box.height;
  const border = box.border ?? { left: 0, top: 0, right: 0, bottom: 0 };
  const cx = x + width / 2;
  const cy = y + height / 2;
  return [
    sample(x - 0.5, cy, "#ffffff"),
    sample(x, cy, borderRgb),
    sample(x + border.left - 0.5, cy, borderRgb),
    sample(x + border.left, cy, fillRgb),
    sample(x + width - border.right - 0.5, cy, fillRgb),
    sample(x + width - border.right, cy, borderRgb),
    sample(x + width - 0.5, cy, borderRgb),
    sample(x + width, cy, "#ffffff"),
    sample(cx, y - 0.5, "#ffffff"),
    sample(cx, y, borderRgb),
    sample(cx, y + border.top - 0.5, borderRgb),
    sample(cx, y + border.top, fillRgb),
    sample(cx, y + height - border.bottom - 0.5, fillRgb),
    sample(cx, y + height - border.bottom, borderRgb),
    sample(cx, y + height - 0.5, borderRgb),
    sample(cx, y + height, "#ffffff"),
  ];
}

function paddingBoundarySamples(target, child, side, targetRgb, childRgb, outsideRgb) {
  const childMidX = child.x + child.width / 2;
  const childMidY = child.y + child.height / 2;
  if (side === "start") {
    return [
      sample(target.x - 0.5, childMidY, outsideRgb),
      sample(target.x, childMidY, targetRgb),
      sample(child.x - 0.5, childMidY, targetRgb),
      sample(child.x, childMidY, childRgb),
    ];
  }
  if (side === "end") {
    const childRight = child.x + child.width;
    const targetRight = target.x + target.width;
    return [
      sample(childRight - 0.5, childMidY, childRgb),
      sample(childRight, childMidY, targetRgb),
      sample(targetRight - 0.5, childMidY, targetRgb),
      sample(targetRight, childMidY, outsideRgb),
    ];
  }
  if (side === "top") {
    return [
      sample(childMidX, target.y - 0.5, outsideRgb),
      sample(childMidX, target.y, targetRgb),
      sample(childMidX, child.y - 0.5, targetRgb),
      sample(childMidX, child.y, childRgb),
    ];
  }
  const childBottom = child.y + child.height;
  const targetBottom = target.y + target.height;
  return [
    sample(childMidX, childBottom - 0.5, childRgb),
    sample(childMidX, childBottom, targetRgb),
    sample(childMidX, targetBottom - 0.5, targetRgb),
    sample(childMidX, targetBottom, outsideRgb),
  ];
}

function pruneCoveredOutsideSamples(samples, rects) {
  return samples.filter((item) => {
    if (item.rgb !== "#ffffff") return true;
    return !rects.some((rect) => {
      const left = rect.x * SCALE;
      const right = (rect.x + rect.width) * SCALE;
      const top = rect.y * SCALE;
      const bottom = (rect.y + rect.height) * SCALE;
      return item.x >= left && item.x < right && item.y >= top && item.y < bottom;
    });
  });
}

function dedupeSamples(samples) {
  const byPoint = new Map();
  for (const item of samples) {
    const key = `${item.x},${item.y}`;
    const existing = byPoint.get(key);
    if (!existing) {
      byPoint.set(key, item);
    } else if (existing.rgb === item.rgb) {
      continue;
    } else if (existing.rgb === "#ffffff") {
      byPoint.set(key, item);
    } else if (item.rgb !== "#ffffff") {
      throw new Error(`contradictory color expectations at ${key}: ${existing.rgb} and ${item.rgb}`);
    }
  }
  return [...byPoint.values()];
}

export function resolveOracleAssertion(assertion, evidencePath) {
  const spec = typeof assertion === "string" ? JSON.parse(fs.readFileSync(assertion, "utf8")) : assertion;
  if (!spec.probes?.length) return spec;
  if (!evidencePath || !fs.existsSync(evidencePath)) {
    throw new Error(`shared-layout evidence is missing: ${evidencePath ?? "no path supplied"}`);
  }
  const evidence = JSON.parse(fs.readFileSync(evidencePath, "utf8"));
  const boxes = new Map(evidence.map((box) => [box.id, box]));
  const viewport = { width: spec.width / SCALE, height: spec.height / SCALE };
  const rects = [];
  const generated = [];
  const boxFor = (node) => {
    const box = boxes.get(node);
    if (!box) throw new Error(`shared-layout evidence has no box for ${node}`);
    return box;
  };
  const register = (box, rgb) => {
    if (box.width > 0 && box.height > 0 && rgb && rgb !== "#ffffff") {
      rects.push({ x: box.x, y: box.y, width: box.width, height: box.height, rgb });
    }
  };
  for (const probe of spec.probes) {
    if (probe.type === "rectEdges") {
      const box = boxFor(probe.node);
      register(box, probe.inside);
      generated.push(
        ...exactRectSamples(box.x, box.y, box.width, box.height, probe.inside, probe.outside ?? "#ffffff"),
      );
    } else if (probe.type === "paddingBoundary") {
      const target = boxFor(probe.target);
      const child = boxFor(probe.child);
      register(target, probe.targetRgb);
      register(child, probe.childRgb);
      generated.push(
        ...paddingBoundarySamples(
          target,
          child,
          probe.side,
          probe.targetRgb,
          probe.childRgb,
          probe.outsideRgb ?? "#ffffff",
        ),
      );
    } else if (probe.type === "borderRing") {
      const box = boxFor(probe.node);
      register(box, probe.fill);
      generated.push(...borderRingSamples(box, probe.border, probe.fill));
    } else if (probe.type === "radius") {
      const box = boxFor(probe.node);
      generated.push(...radiusSamples(box, radiusLengths(probe.radius, viewport, box), probe.fill));
    } else {
      throw new Error(`unknown oracle assertion probe type ${probe.type}`);
    }
  }
  return {
    width: spec.width,
    height: spec.height,
    samples: dedupeSamples(pruneCoveredOutsideSamples([...(spec.samples ?? []), ...generated], rects)),
  };
}
