import fs from "node:fs";
import path from "node:path";
import { execFileSync } from "node:child_process";
import { createCanvas, loadImage } from "@napi-rs/canvas";
import { selectAll, selectOne } from "css-select";
import * as csstree from "css-tree";
import { parseDocument } from "htmlparser2";
import { calculate } from "specificity";

const [directory, widthArg, heightArg, ...flags] = process.argv.slice(2);
const width = Number(widthArg),
  height = Number(heightArg);
if (!directory || !(width > 0 && height > 0)) throw new Error("Expected SITE WIDTH HEIGHT");
const doc = parseDocument(fs.readFileSync(path.join(directory, "index.html"), "utf8"));
// Replaced-element dimensions come from the local asset, independent of HTML size hints.
const intrinsicSizes = new Map();
if (!flags.includes("--no-images")) {
  const root = path.resolve(directory);
  for (const el of selectAll("img[src]", doc)) {
    const file = path.resolve(root, el.attribs.src);
    if (!file.startsWith(root + path.sep))
      throw new Error("Image outside fixture: " + el.attribs.src);
    if (!intrinsicSizes.has(el.attribs.src)) {
      const image = await loadImage(fs.readFileSync(file));
      intrinsicSizes.set(el.attribs.src, { width: image.width, height: image.height });
    }
  }
}
const stylesheet = fs.readFileSync(path.join(directory, "style.css"), "utf8");
const declarations = new Map(),
  skippedSelectors = new Set();
let order = 0;
function activeMedia(query) {
  const match = /^\(max-width:\s*([\d.]+)(px|rem)\)$/.exec(query);
  if (!match) throw new Error(`Unhandled media query ${query}`);
  return width <= Number(match[1]) * (match[2] === "rem" ? 16 : 1);
}
function collect(rules) {
  for (const rule of rules) {
    if (rule.type === "Atrule" && rule.name === "media") {
      if (activeMedia(csstree.generate(rule.prelude))) collect(rule.block.children);
      continue;
    }
    if (rule.type !== "Rule") continue;
    for (const selector of rule.prelude.children) {
      const css = csstree.generate(selector);
      let elements;
      try {
        elements = selectAll(css, doc);
      } catch {
        skippedSelectors.add(css);
        continue;
      }
      const { A, B, C } = calculate(css);
      for (const decl of rule.block.children) {
        if (decl.type !== "Declaration") continue;
        const sort = [Number(decl.important), 0, A, B, C, order++];
        const item = { sort, key: decl.property, value: csstree.generate(decl.value).trim() };
        for (const el of elements) {
          if (!declarations.has(el)) declarations.set(el, []);
          declarations.get(el).push(item);
        }
      }
    }
  }
}
collect(csstree.parse(stylesheet).children);

const inherited = [
  "font-family",
  "font-size",
  "font-weight",
  "line-height",
  "letter-spacing",
  "color",
  "white-space",
  "text-align",
  "text-transform",
  "color-scheme",
];
const blocks = new Set(
  "html body div section main nav header h1 h2 h3 p ul li footer pre article figure".split(" "),
);
const defaults = {
  "font-family": "serif",
  "font-size": "16px",
  "font-weight": "400",
  "line-height": "normal",
  "letter-spacing": "0px",
  color: "black",
  "text-align": "start",
  "white-space": "normal",
};
const sides = ["top", "right", "bottom", "left"];
function assign(css, key, value) {
  if (key === "padding" || key === "margin") {
    // Group function arguments, e.g. "6px min(10px,1vw)".
    const [a, b = a, c = a, d = b] = value.match(/(?:[^\s(]+\([^)]*\)|[^\s]+)/g);
    sides.forEach((side, i) => {
      css[key + "-" + side] = [a, b, c, d][i];
    });
  } else if (/^(padding|margin)-(inline|block)$/.test(key)) {
    const [prefix, axis] = key.split("-"),
      [a, b = a] = value.split(/\s+/);
    (axis === "inline" ? ["left", "right"] : ["top", "bottom"]).forEach((s, i) => {
      css[prefix + "-" + s] = [a, b][i];
    });
  } else if (/^border(?:-(left|right|top|bottom))?$/.test(key)) {
    const edge = key.slice(7),
      amount = /^([\d.]+px)\s/.exec(value)?.[1] ?? "0px";
    for (const s of edge ? [edge] : sides) css["border-" + s + "-width"] = amount;
  } else if (key === "gap") {
    const [row, col = row] = value.split(/\s+/);
    css["row-gap"] = row;
    css["column-gap"] = col;
  } else if (key === "flex") {
    const [grow, shrink = "1", basis = "0%"] = value.split(/\s+/);
    Object.assign(
      css,
      value === "none"
        ? { "flex-grow": "0", "flex-shrink": "0", "flex-basis": "auto" }
        : { "flex-grow": grow, "flex-shrink": shrink, "flex-basis": basis },
    );
  }
  css[key] = value;
}

const ctx = createCanvas(1, 1).getContext("2d"),
  fontFamilies = new Map();
function fontMatch(value) {
  if (!fontFamilies.has(value)) {
    // Resolve the requested stack through Fontconfig on the same Boat VM as Chrome.
    const family = execFileSync("fc-match", ["-f", "%{family}", "--", value.replaceAll('"', "")], {
      encoding: "utf8",
    }).split(",")[0];
    fontFamilies.set(value, family);
  }
  return fontFamilies.get(value);
}
function useFont(css) {
  ctx.font =
    css["font-weight"] + " " + css["font-size"] + ' "' + fontMatch(css["font-family"]) + '"';
}
function makeStyle(el, parent) {
  const css = { ...defaults, display: blocks.has(el.name) ? "block" : "inline" };
  for (const [k, v] of Object.entries(parent))
    if (k.startsWith("--") || inherited.includes(k)) css[k] = v;
  if (el.name === "button" || el.name === "select")
    Object.assign(css, {
      "font-family": "Arial,sans-serif",
      "line-height": "normal",
      display: "inline-block",
    });
  if (/^h[1-6]$/.test(el.name) || el.name === "strong") css["font-weight"] = "700";
  if (el.name === "img") css.display = "inline";
  if (["script", "style", "dialog", "option"].includes(el.name)) css.display = "none";
  const rules = [...(declarations.get(el) ?? [])];
  if (el.attribs.style)
    for (const d of csstree.parse(el.attribs.style, { context: "declarationList" }).children) {
      rules.push({
        sort: [Number(d.important), 1, 0, 0, 0, order++],
        key: d.property,
        value: csstree.generate(d.value),
      });
    }
  rules.sort((a, b) => {
    for (let i = 0; i < a.sort.length; i++)
      if (a.sort[i] !== b.sort[i]) return a.sort[i] - b.sort[i];
    return 0;
  });
  for (const { key, value } of rules) if (key.startsWith("--")) css[key] = value;
  for (const { key, value } of rules)
    if (!key.startsWith("--")) {
      const resolved = value.replace(/var\((--[\w-]+)\)/g, (original, k) => css[k] ?? original);
      if (!resolved.includes("var("))
        assign(css, key, resolved === "inherit" ? (parent[key] ?? defaults[key]) : resolved);
    }
  const em = parseFloat(parent["font-size"] ?? 16);
  function unit(value, fontSize) {
    return value
      .replace(
        /(-?[\d.]+)(rem|vw|vh|em)\b/g,
        (_, n, u) =>
          Number(n) * { rem: 16, vw: width / 100, vh: height / 100, em: fontSize }[u] + "px",
      )
      .replace(/min\(([\d.]+)px,\s*([\d.]+)px\)/g, (_, a, b) => Math.min(+a, +b) + "px")
      .replace(
        /clamp\(([\d.]+)px,\s*([\d.]+)px,\s*([\d.]+)px\)/g,
        (_, a, b, c) => Math.max(+a, Math.min(+b, +c)) + "px",
      );
  }
  css["font-size"] = unit(css["font-size"], em);
  for (const k of Object.keys(css))
    if (!k.startsWith("--")) css[k] = unit(css[k], parseFloat(css["font-size"]));
  if (/ch\b/.test(css["max-width"] ?? "")) {
    useFont(css);
    css["max-width"] = css["max-width"].replace(
      /([\d.]+)ch/g,
      (_, n) => Number(n) * ctx.measureText("0").width + "px",
    );
  }
  return css;
}

function serialized(css) {
  const result = { ...css },
    fontSize = parseFloat(css["font-size"]);
  const line = css["line-height"];
  if (line === "normal") {
    useFont(css);
    const metrics = ctx.measureText("Hg");
    result["line-height"] = metrics.fontBoundingBoxAscent + metrics.fontBoundingBoxDescent + "px";
  } else if (!line.endsWith("px")) {
    result["line-height"] = Number(line) * fontSize + "px";
  }
  return result;
}
function makeText(id, raw, style) {
  const text = raw.replace(/\s+/g, " ").trim();
  if (!text) return null;
  useFont(style);
  const css = Object.fromEntries(inherited.map((k) => [k, serialized(style)[k]]));
  css.display = "inline";
  const spacing = parseFloat(style["letter-spacing"]) || 0;
  const advance = (s) => ctx.measureText(s).width + [...s].length * spacing;
  return {
    id,
    tag: "#text",
    attrs: {},
    css,
    text,
    lines: [advance(text)],
    words: text.match(/\S+\s*/g).map(advance),
    children: [],
  };
}
function build(el, id, parent) {
  const style = makeStyle(el, parent);
  if (style.display === "none" || "hidden" in el.attribs) return null;
  const children = [];
  let optionData;
  if (el.name === "select") {
    const options = selectAll("option", el),
      selected = options.find((o) => "selected" in o.attribs) ?? options[0];
    optionData = options.map((option) => ({
      text: option.children
        .filter((c) => c.type === "text")
        .map((c) => c.data)
        .join("")
        .trim(),
      value: option.attribs.value,
      selected: option === selected,
    }));
    if (!style.width || style.width === "auto") {
      useFont(style);
      // Linux dropdowns reserve an indicator and size to the widest option.
      const widest = Math.max(0, ...optionData.map((o) => ctx.measureText(o.text).width));
      const edges = [
        "padding-left",
        "padding-right",
        "border-left-width",
        "border-right-width",
      ].reduce((sum, key) => sum + (parseFloat(style[key]) || 0), 0);
      const indicator = style.appearance === "none" ? 0 : 20;
      style.width = Math.ceil(widest + indicator + edges) + "px";
    }
    const t = makeText(
      id + "/selected",
      selected?.children.find((c) => c.type === "text")?.data ?? "",
      style,
    );
    if (t) children.push(t);
  } else {
    let ordinal = 0;
    for (const [index, node] of el.children.entries()) {
      const item =
        node.type === "text"
          ? makeText(id + "/t" + index, node.data, style)
          : node.attribs
            ? build(node, id + "/" + ordinal++, style)
            : null;
      if (item) children.push(item);
    }
  }
  return {
    id,
    tag: el.name,
    attrs: el.attribs,
    ...(optionData ? { options: optionData } : {}),
    ...(el.name === "img" && intrinsicSizes.has(el.attribs.src)
      ? { intrinsic: intrinsicSizes.get(el.attribs.src) }
      : {}),
    css: serialized(style),
    text: "",
    lines: [],
    children,
  };
}
const html = selectOne("html", doc),
  body = selectOne("body", doc);
const tree = build(body, "body", makeStyle(html, {}));
console.log(
  JSON.stringify({
    width,
    height,
    tree,
    fontFamilies: Object.fromEntries(fontFamilies),
    skippedSelectors: [...skippedSelectors],
  }),
);
