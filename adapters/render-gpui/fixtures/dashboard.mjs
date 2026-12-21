// Deterministic schema-v1 screen archive for the shared painter. Use one
// portfolio on narrow maps and three side by side on desktop.
import { fileURLToPath } from "node:url";
import { encodePng } from "../scripts/png.mjs";

// Original, deliberately wide raster artwork. Cover crops the banner while
// contain shows the full print (including both edges) in the square thumbnail.
function print(palette) {
  const rgba = Buffer.alloc(360 * 140 * 4);
  for (let y = 0; y < 140; y++) {
    for (let x = 0; x < 360; x++) {
      let color = (x - 236) ** 2 + (y - 56) ** 2 < 32 ** 2 ? 0xfff2c9 : palette[0];
      if (y > 75 + 22 * Math.cos(x / 47) + 8 * Math.sin(x / 20)) color = palette[1];
      if (y > 96 - 29 * Math.sin(x / 60 + 2)) color = palette[2];
      if (y > 124 - 16 * Math.cos(x / 47 + 2)) color = palette[3];
      rgba.writeUInt32BE(color * 256 + 255, (y * 360 + x) * 4);
    }
  }
  return "data:image/png;base64," + encodePng(360, 140, rgba).toString("base64");
}

const collections = [
  ["Coastal studies", "Pacific", "$8,420", "18.6%", "#146d63", [0xffb281, 0xee7460, 0x246469, 0x153947]],
  ["Alpine light", "Summit", "$6,285", "12.4%", "#654aad", [0xbfb7fa, 0x9276cd, 0x594391, 0x272451]],
  ["Desert bloom", "Mojave", "$9,170", "24.2%", "#ad4b2d", [0xffce7a, 0xf39a54, 0xc45d40, 0x602f37]],
];

export function dashboard(count = 3) {
  const location = { file: "Studio.tsx", line: 1, column: 1, start: 0, end: 1 };
  const literal = (value) => ({ kind: "literal", value });
  function declaration([property, v]) {
    let value;
    if (typeof v === "object") value = v;
    else if (typeof v === "number") {
      value = ["opacity", "fontWeight"].includes(property)
        ? { kind: "number", value: v } : { kind: "length", unit: "px", value: v };
    } else value = { kind: v.startsWith("#") ? "color" : "keyword", value: v };
    return { property, value, from: { syntax: "inline", text: "fixture", location } };
  }
  let serial = 0;
  const id = () => "node:" + ++serial;
  function box(style, children = [], tag = "div", attributes = {}) {
    const props = Object.fromEntries(Object.entries(attributes).map(([k, v]) => [k, literal(v)]));
    return { kind: "element", id: id(), tag, location, props, style: Object.entries(style).map(declaration), children };
  }
  const ink = "#172838";
  const muted = "#54657a";
  const label = (value, fontSize, color = ink, style = {}) =>
    box({ fontSize, color, ...style }, [{ kind: "text", id: id(), location, parts: [literal(value)] }]);
  const row = { display: "flex", direction: "row", alignItems: "center", justifyContent: "spaceBetween" };
  const column = { display: "flex", direction: "column" };
  const divider = { borderBottomStyle: "solid", borderBottomWidth: 2, borderBottomColor: "#dce2e8" };
  const card = { ...column, background: "#ffffff", borderRadius: 18, boxSizing: "border-box",
    boxShadow: "0px 2px 3px #11263a18, 0px 9px 18px -5px #11263a36" };
  const pad = { paddingStart: 20, paddingEnd: 20 };
  const screens = [];
  const components = [];
  for (const [i, [name, region, total, growth, accent, palette]] of collections.slice(0, count).entries()) {
    const src = print(palette);
    const art = (fit, width, height) => box({
      display: "block", width, height, replacedContentFit: fit,
      replacedContentPosition: { kind: "position", x: { alignment: 0.8 }, y: { alignment: 0.5 } },
      ...(fit === "contain" ? { background: "#edf1f5", borderRadius: 8, opacity: 0.8 } : {}),
    }, [], "img", { src });
    const series = [
      "M2 63 L37 45 L69 52 L98 26 L126 37 L170 14 L196 25 L227 11 L257 20 L295 3",
      "M2 60 L37 54 L69 28 L98 41 L126 38 L170 23 L196 34 L227 28 L257 12 L295 4",
      "M2 67 L37 39 L69 48 L98 42 L126 19 L170 40 L196 22 L227 16 L257 26 L295 4",
    ][i];
    const chart = box({ display: "block", width: 298, height: 76 }, [
      box({}, [], "path", { d: series + " L295 76 L2 76 Z", fill: accent, "fill-opacity": "0.1" }),
      box({}, [], "path", { d: series, fill: "none", stroke: accent, strokeWidth: 4, strokeLinejoin: "round" }),
    ], "svg", { viewBox: "0 0 298 76", width: 298, height: 76 });
    const root = box({ ...column, ...pad, paddingTop: 24, gap: 20, height: 844, boxSizing: "border-box", background: "#f1f4f8" }, [
      box({ ...row, ...divider, height: 52 }, [
        label("Print studio", 26, ink, { fontWeight: 700 }),
        label("DEC  2026", 14, accent, { fontWeight: 700, textDecorationLine: "overline", textDecorationColor: "#ef9764" }),
      ]),
      box({ ...card, overflowX: "hidden", overflowY: "hidden" }, [
        box({ height: 144, overflowX: "clip", overflowY: "clip" }, [art("cover", 380, 170)]),
        box({ ...column, ...pad, paddingTop: 18, paddingBottom: 18, gap: 12 }, [
          box(row, [
            label(name, 23, ink, { fontWeight: 700 }),
            box({ fillLayers: { kind: "fillLayers", layers: [{ paint: { kind: "solid", color: "#d2f6e7" } }] }, opacity: 0.9, borderRadius: 16, paddingStart: 12, paddingEnd: 12, paddingTop: 5, paddingBottom: 5 },
              [label("Live", 15, "#11634a", { fontWeight: 700 })]),
          ]),
          box({ ...row, ...divider, borderLeftWidth: 4, borderLeftStyle: "solid", borderLeftColor: accent, paddingStart: 10, borderBottomStyle: "dashed", borderBottomColor: "#b5c3cd", paddingBottom: 12 }, [
            box({ borderRightStyle: "solid", borderRightWidth: 2, borderRightColor: "#c8d4df", paddingEnd: 28 }, [
              label("Net sales", 16, muted), label(total, 32, ink, { fontWeight: 700 }),
            ]),
            label("+" + growth, 22, accent, { fontWeight: 700 }),
          ]),
          chart,
          box(row, [label("Dec 1", 14, muted), label("Dec 15", 14, muted), label("Dec 31", 14, muted)]),
        ]),
      ]),
      box({ ...card, ...pad, paddingTop: 18, paddingBottom: 18, gap: 16 }, [
        label("Latest order", 20, ink, { fontWeight: 700 }),
        box({ ...row, ...divider, borderBottomStyle: "dotted", borderBottomColor: "#869aac", paddingBottom: 12 }, [
          art("contain", 68, 56),
          box({ ...column, gap: 5, width: 224 }, [
            label(region + " panorama, signed limited edition", 17, ink,
              { display: "block", width: 224, whiteSpace: "nowrap", inlineTruncation: "ellipsis", overflowX: "hidden", overflowY: "hidden" }),
            label("Fine art print   /   24 × 36 in", 15, muted),
          ]),
        ]),
        box({ ...row, ...pad, height: 46, background: accent, borderRadius: 9,
          outlineStyle: "solid", outlineWidth: 2, outlineOffset: 3, outlineColor: accent },
          [label("Review order", 17, "#ffffff", { fontWeight: 700 }), label("#10" + (72 + i), 16, "#ffffff")]),
      ]),
    ]);
    const component = "component:" + i;
    screens.push({ id: "screen:" + i, name, route: "/" + region.toLowerCase(), component, origin: "syntax", location });
    components.push({ id: component, name: region, location, root });
  }
  return { schemaVersion: 1, documentStyle: { rootFontSize: { value: 16, unit: "px" }, colorScheme: "light" }, extractor: { name: "dui-dashboard-fixture", version: "0.1.0" },
    files: [{ path: location.file, language: "typescript", sha256: "0".repeat(64) }], screens, components };
}

// node fixtures/dashboard.mjs > target/dashboard.json
if (process.argv[1] === fileURLToPath(import.meta.url)) {
  console.log(JSON.stringify(dashboard()));
}
