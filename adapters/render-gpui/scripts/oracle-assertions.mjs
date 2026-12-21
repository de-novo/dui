import fs from "node:fs";
import { SCALE } from "./cell-fixtures.mjs";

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

function borderSidesSamples(box, sides, fillRgb, outsideRgb = "#ffffff") {
  const { x, y, width, height } = box;
  const border = box.border ?? { left: 0, top: 0, right: 0, bottom: 0 };
  const cx = x + width / 2;
  const cy = y + height / 2;
  const samples = [];
  if (sides.left && border.left > 0) {
    samples.push(
      sample(x - 0.5, cy, outsideRgb),
      sample(x, cy, sides.left),
      sample(x + border.left - 0.5, cy, sides.left),
      sample(x + border.left, cy, fillRgb),
    );
  } else {
    samples.push(sample(x - 0.5, cy, outsideRgb), sample(x, cy, fillRgb));
  }
  if (sides.right && border.right > 0) {
    samples.push(
      sample(x + width - border.right - 0.5, cy, fillRgb),
      sample(x + width - border.right, cy, sides.right),
      sample(x + width - 0.5, cy, sides.right),
      sample(x + width, cy, outsideRgb),
    );
  } else {
    samples.push(sample(x + width - 0.5, cy, fillRgb), sample(x + width, cy, outsideRgb));
  }
  if (sides.top && border.top > 0) {
    samples.push(
      sample(cx, y - 0.5, outsideRgb),
      sample(cx, y, sides.top),
      sample(cx, y + border.top - 0.5, sides.top),
      sample(cx, y + border.top, fillRgb),
    );
  } else {
    samples.push(sample(cx, y - 0.5, outsideRgb), sample(cx, y, fillRgb));
  }
  if (sides.bottom && border.bottom > 0) {
    samples.push(
      sample(cx, y + height - border.bottom - 0.5, fillRgb),
      sample(cx, y + height - border.bottom, sides.bottom),
      sample(cx, y + height - 0.5, sides.bottom),
      sample(cx, y + height, outsideRgb),
    );
  } else {
    samples.push(sample(cx, y + height - 0.5, fillRgb), sample(cx, y + height, outsideRgb));
  }
  return samples;
}

function cornerRadiusSamples(box, corner, radius, fillRgb) {
  const scale = Math.min(
    1,
    radius.horizontal > 0 ? box.width / radius.horizontal : 1,
    radius.vertical > 0 ? box.height / radius.vertical : 1,
  );
  const horizontal = radius.horizontal * scale;
  const vertical = radius.vertical * scale;
  const { x, y, width, height } = box;
  const samples = [...exactRectSamples(x, y, width, height, fillRgb)];
  const corners = {
    topLeft: { cx: x, cy: y, ix: 1, iy: 1 },
    topRight: { cx: x + width, cy: y, ix: -1, iy: 1 },
    bottomRight: { cx: x + width, cy: y + height, ix: -1, iy: -1 },
    bottomLeft: { cx: x, cy: y + height, ix: 1, iy: -1 },
  };
  for (const [name, c] of Object.entries(corners)) {
    if (name === corner && horizontal > 0 && vertical > 0) {
      samples.push(
        sample(c.cx + c.ix * horizontal * 0.1, c.cy + c.iy * vertical * 0.1, "#ffffff"),
        sample(c.cx + c.ix * horizontal * 0.4, c.cy + c.iy * vertical * 0.4, fillRgb),
        ...ellipticalCornerSamples(c.cx, c.cy, horizontal, vertical, c.ix, c.iy, fillRgb),
      );
    } else {
      samples.push(sample(c.cx + c.ix * 1.5, c.cy + c.iy * 1.5, fillRgb));
    }
  }
  return samples;
}

function strokeBandScan(box, side, strokeRgb, gapRgb, bandThickness) {
  const border = box.border ?? { left: 0, top: 0, right: 0, bottom: 0 };
  const w = bandThickness ?? border[side];
  const inset = Math.max(w + 4, 12);
  if (side === "top") {
    return {
      label: `border-${side}-pattern`,
      x: (box.x + inset) * SCALE,
      y: (box.y + w / 2 - 0.5) * SCALE,
      width: (box.width - inset * 2) * SCALE,
      height: Math.max(2, SCALE),
      minMatches: [
        { rgb: strokeRgb, min: 10 },
        { rgb: gapRgb, min: 10 },
      ],
    };
  }
  if (side === "bottom") {
    return {
      label: `border-${side}-pattern`,
      x: (box.x + inset) * SCALE,
      y: (box.y + box.height - w / 2 - 0.5) * SCALE,
      width: (box.width - inset * 2) * SCALE,
      height: Math.max(2, SCALE),
      minMatches: [
        { rgb: strokeRgb, min: 10 },
        { rgb: gapRgb, min: 10 },
      ],
    };
  }
  if (side === "left") {
    return {
      label: `border-${side}-pattern`,
      x: (box.x + w / 2 - 0.5) * SCALE,
      y: (box.y + inset) * SCALE,
      width: Math.max(2, SCALE),
      height: (box.height - inset * 2) * SCALE,
      minMatches: [
        { rgb: strokeRgb, min: 10 },
        { rgb: gapRgb, min: 10 },
      ],
    };
  }
  return {
    label: `border-${side}-pattern`,
    x: (box.x + box.width - w / 2 - 0.5) * SCALE,
    y: (box.y + inset) * SCALE,
    width: Math.max(2, SCALE),
    height: (box.height - inset * 2) * SCALE,
    minMatches: [
      { rgb: strokeRgb, min: 10 },
      { rgb: gapRgb, min: 10 },
    ],
  };
}

function outlineRingProbeResult(box, probe, viewport) {
  const outsideRgb = probe.outside ?? "#ffffff";
  const width = probe.width ? lengthPixels(probe.width, viewport) : 3;
  const offset = probe.offset ? lengthPixels(probe.offset, viewport) : 0;
  const { x, y, width: bw, height: bh } = box;
  const cx = x + bw / 2;
  const cy = y + bh / 2;
  const samples = [];
  const scans = [];
  if (probe.style === "none") {
    samples.push(
      ...exactRectSamples(x, y, bw, bh, probe.fill, outsideRgb),
      sample(x - offset - width / 2, cy, outsideRgb),
      sample(x + bw + offset + width / 2, cy, outsideRgb),
      sample(cx, y - offset - width / 2, outsideRgb),
      sample(cx, y + bh + offset + width / 2, outsideRgb),
    );
    return { samples, scans };
  }
  const expansion = width + offset;
  const ox = x - expansion;
  const oy = y - expansion;
  const ow = bw + expansion * 2;
  const oh = bh + expansion * 2;
  samples.push(sample(cx, cy, probe.fill));
  if (offset >= 2) {
    samples.push(
      ...exactRectSamples(x, y, bw, bh, probe.fill, outsideRgb),
      sample(x - offset / 2, cy, outsideRgb),
      sample(x + bw + offset / 2, cy, outsideRgb),
      sample(cx, y - offset / 2, outsideRgb),
      sample(cx, y + bh + offset / 2, outsideRgb),
    );
  } else {
    samples.push(
      sample(x + 1, cy, probe.fill),
      sample(x + bw - 1.5, cy, probe.fill),
      sample(cx, y + 1, probe.fill),
      sample(cx, y + bh - 1.5, probe.fill),
    );
  }
  if (probe.style === "dashed" || probe.style === "dotted") {
    scans.push(
      strokeBandScan(
        { x: ox, y: oy, width: ow, height: oh, border: { top: width, right: width, bottom: width, left: width } },
        "top",
        probe.outline,
        outsideRgb,
        width,
      ),
    );
    samples.push(
      sample(ox - 1, cy, outsideRgb),
      sample(ox + ow + 1, cy, outsideRgb),
      sample(cx, oy - 1, outsideRgb),
      sample(cx, oy + oh + 1, outsideRgb),
    );
  } else {
    const gapRgb = offset > 0 ? outsideRgb : probe.fill;
    samples.push(
      sample(ox - 0.5, cy, outsideRgb),
      sample(ox, cy, probe.outline),
      sample(ox + width - 0.5, cy, probe.outline),
      sample(ox + width, cy, gapRgb),
      sample(ox + ow - width - 0.5, cy, gapRgb),
      sample(ox + ow - width, cy, probe.outline),
      sample(ox + ow - 0.5, cy, probe.outline),
      sample(ox + ow, cy, outsideRgb),
      sample(cx, oy - 0.5, outsideRgb),
      sample(cx, oy, probe.outline),
      sample(cx, oy + width - 0.5, probe.outline),
      sample(cx, oy + width, gapRgb),
      sample(cx, oy + oh - width - 0.5, gapRgb),
      sample(cx, oy + oh - width, probe.outline),
      sample(cx, oy + oh - 0.5, probe.outline),
      sample(cx, oy + oh, outsideRgb),
    );
  }
  return { samples, scans };
}

function overflowClipSamples(container, child, probe) {
  const outsideRgb = probe.outsideRgb ?? "#ffffff";
  const samples = [];
  if (probe.axis === "x") {
    const cy = container.y + Math.min(container.height, child.height) / 2;
    const right = container.x + container.width;
    const overflowX = right + (child.x + child.width - right) / 2;
    samples.push(
      sample(container.x + 8, cy, probe.childRgb),
      sample(right - 1, cy, probe.childRgb),
      sample(right + 1, cy, probe.clipped ? outsideRgb : probe.childRgb),
      sample(overflowX, cy, probe.clipped ? outsideRgb : probe.childRgb),
    );
  } else {
    const cx = container.x + Math.min(container.width, child.width) / 2;
    const bottom = container.y + container.height;
    const overflowY = bottom + (child.y + child.height - bottom) / 2;
    samples.push(
      sample(cx, container.y + 8, probe.childRgb),
      sample(cx, bottom - 1, probe.childRgb),
      sample(cx, bottom + 1, probe.clipped ? outsideRgb : probe.childRgb),
      sample(cx, overflowY, probe.clipped ? outsideRgb : probe.childRgb),
    );
  }
  return samples;
}

function textDecorationScans(box, probe) {
  const fragment = (box.textLines ?? [])[0];
  if (!fragment) throw new Error(`shared-layout evidence has no textLines for ${box.id}`);
  const x = box.x + fragment.x;
  const baseline = box.y + fragment.baseline;
  const top = box.y + fragment.y;
  const gapX = x + fragment.width * 0.25;
  const gapW = Math.max(12, fragment.width * 0.5);
  const targetRgb = probe.decorationRgb;
  const scans = [];
  if (probe.line === "none") {
    scans.push({
      label: "decoration-none-gap",
      x: gapX * SCALE,
      y: (top - 2) * SCALE,
      width: gapW * SCALE,
      height: (baseline - top + 14) * SCALE,
      maxMatches: [{ rgb: targetRgb, max: 0, tolerance: 24 }],
    });
  } else if (probe.line === "underline") {
    scans.push(
      {
        label: "decoration-underline-hit",
        x: gapX * SCALE,
        y: (baseline + 0.5) * SCALE,
        width: gapW * SCALE,
        height: 10 * SCALE,
        minMatches: [{ rgb: targetRgb, min: 16, tolerance: 40 }],
      },
      {
        label: "decoration-underline-no-strike",
        x: gapX * SCALE,
        y: (baseline - 16) * SCALE,
        width: gapW * SCALE,
        height: 10 * SCALE,
        maxMatches: [{ rgb: targetRgb, max: 0, tolerance: 24 }],
      },
    );
  } else if (probe.line === "line-through") {
    scans.push(
      {
        label: "decoration-strikethrough-hit",
        x: gapX * SCALE,
        y: (baseline - 18) * SCALE,
        width: gapW * SCALE,
        height: 14 * SCALE,
        minMatches: [{ rgb: targetRgb, min: 16, tolerance: 40 }],
      },
      {
        label: "decoration-strikethrough-no-underline",
        x: gapX * SCALE,
        y: (baseline + 1) * SCALE,
        width: gapW * SCALE,
        height: 10 * SCALE,
        maxMatches: [{ rgb: targetRgb, max: 0, tolerance: 24 }],
      },
    );
  } else if (probe.line === "overline") {
    scans.push(
      {
        label: "decoration-overline-hit",
        x: gapX * SCALE,
        y: (top - 2) * SCALE,
        width: gapW * SCALE,
        height: 14 * SCALE,
        minMatches: [{ rgb: targetRgb, min: 16, tolerance: 40 }],
      },
      {
        label: "decoration-overline-no-underline",
        x: gapX * SCALE,
        y: (baseline + 1) * SCALE,
        width: gapW * SCALE,
        height: 10 * SCALE,
        maxMatches: [{ rgb: targetRgb, max: 0, tolerance: 24 }],
      },
    );
  }
  return scans;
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
  const scans = [...(spec.scans ?? [])];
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
    } else if (probe.type === "borderSides") {
      const box = boxFor(probe.node);
      register(box, probe.fill);
      generated.push(...borderSidesSamples(box, probe.sides, probe.fill, probe.outside ?? "#ffffff"));
    } else if (probe.type === "radius") {
      const box = boxFor(probe.node);
      generated.push(...radiusSamples(box, radiusLengths(probe.radius, viewport, box), probe.fill));
    } else if (probe.type === "cornerRadius") {
      const box = boxFor(probe.node);
      generated.push(
        ...cornerRadiusSamples(box, probe.corner, radiusLengths(probe.radius, viewport, box), probe.fill),
      );
    } else if (probe.type === "strokeBand") {
      const box = boxFor(probe.node);
      if (probe.fill) generated.push(sample(box.x + box.width / 2, box.y + box.height / 2, probe.fill));
      scans.push(strokeBandScan(box, probe.side, probe.stroke, probe.gap ?? "#ffffff"));
    } else if (probe.type === "outlineRing") {
      const box = boxFor(probe.node);
      const res = outlineRingProbeResult(box, probe, viewport);
      generated.push(...res.samples);
      scans.push(...res.scans);
    } else if (probe.type === "overflowClip") {
      const container = boxFor(probe.container);
      const child = boxFor(probe.child);
      generated.push(...overflowClipSamples(container, child, probe));
    } else if (probe.type === "visibilityBox") {
      const hidden = boxFor(probe.hiddenNode);
      const child = boxFor(probe.visibleChild);
      const after = boxFor(probe.afterNode);
      const outside = probe.outsideRgb ?? "#ffffff";
      register(child, probe.visibleRgb);
      register(after, probe.afterRgb);
      generated.push(
        sample(hidden.x + 4, hidden.y + 4, outside),
        sample(hidden.x + hidden.width - 4, hidden.y + hidden.height - 4, outside),
        ...exactRectSamples(child.x, child.y, child.width, child.height, probe.visibleRgb, outside),
        ...exactRectSamples(after.x, after.y, after.width, after.height, probe.afterRgb, outside),
      );
    } else if (probe.type === "textDecoration") {
      const box = boxFor(probe.node);
      scans.push(...textDecorationScans(box, probe));
    } else if (probe.type === "textTransform") {
      const box = boxFor(probe.node);
      const actualText = (box.textLines ?? []).map((line) => line.text).join("");
      if (actualText !== probe.expectedText) {
        throw new Error(
          `textTransform mismatch for ${probe.node}: expected ${JSON.stringify(probe.expectedText)}, got ${JSON.stringify(actualText)}`,
        );
      }
      scans.push({
        label: `text-transform-${probe.expectedText}`,
        x: box.x * SCALE,
        y: box.y * SCALE,
        width: Math.max(20, box.width) * SCALE,
        height: Math.max(20, box.height) * SCALE,
        minMatches: [{ rgb: probe.ink, min: 20, tolerance: 48 }],
      });
    } else {
      throw new Error(`unknown oracle assertion probe type ${probe.type}`);
    }
  }
  return {
    width: spec.width,
    height: spec.height,
    samples: dedupeSamples(pruneCoveredOutsideSamples([...(spec.samples ?? []), ...generated], rects)),
    ...(scans.length ? { scans } : {}),
  };
}
