// The reference markup of a scene: each element with the CSS of its winning values.
import type { Json } from "../cells.js";
import { cellRow } from "../cell-rows/index.js";
import { resolveSceneValue } from "./model.js";
import { referenceCssFor } from "./reference-css.js";
import { spacedLines } from "./text.js";
import { type SceneNode, type View, attrEscape, decl, htmlEscape, length } from "./values.js";

const INHERITED_PROPERTIES = new Set([
  "borderCollapse",
  "color",
  "fontFeatures",
  "fontVariationAxes",
  "fontFamily",
  "fontSize",
  "fontStyle",
  "fontWeight",
  "letterSpacing",
  "lineHeight",
  "listStyleType",
  "listStylePosition",
  "blockEllipsis",
  "overflowWrap",
  "textAlign",
  "textTransform",
  "tabSize",
  "textIndent",
  "textUnderlineOffset",
  "textUnderlinePosition",
  "textDecorationSkipInk",
  "lineBreakStrategy",
  "visibility",
  "whiteSpace",
  "wordBreak",
  "writingDirection",
  "writingMode",
  // SVG 2 section 13 property tables: the vector paint family inherits.
  "fillPaint",
  "fillOpacity",
  "strokePaint",
  "strokeWidth",
  "strokeLineCap",
  "strokeLineJoin",
  "strokeMiterlimit",
  "strokeDashArray",
  "strokeDashOffset",
  "strokeOpacity",
]);

export function nodeValues(
  node: SceneNode,
  parentValues: Record<string, Json>,
  tokens: Map<string, Json>,
): Record<string, Json> {
  const values: Record<string, Json> = {};
  for (const property of INHERITED_PROPERTIES) {
    if (parentValues[property]) values[property] = parentValues[property];
  }
  for (const declaration of node.style ?? []) {
    const resolved = resolveSceneValue(
      declaration.value,
      declaration.property,
      parentValues,
      tokens,
    );
    if (resolved) values[declaration.property] = resolved;
    else if (INHERITED_PROPERTIES.has(declaration.property)) delete values[declaration.property];
  }
  return values;
}

export function referenceTag(node: SceneNode): string {
  if (node.role === "container") return "div";
  if (node.role === "text") return "span";
  if (node.role === "image") return "img";
  if (node.role === "button") return "button";
  if (node.role === "textField") return "input";
  if (node.role === "list") return "ul";
  if (node.role === "listItem") return "li";
  if (node.role === "scroll") return "div";
  if (node.role === "link") return "a";
  return node.tag ?? "div";
}

function referenceAttributes(node: SceneNode, own: Record<string, string> = {}): string {
  const attributes: string[] = Object.entries(own).map(
    ([name, value]) => `${name}="${attrEscape(value)}"`,
  );
  for (const [name, value] of Object.entries(node.props ?? {})) {
    if (
      name in own ||
      name.startsWith("on") ||
      name === "assetSrc" ||
      name === "intrinsicWidth" ||
      name === "intrinsicHeight" ||
      value === undefined ||
      value === null
    )
      continue;
    if (typeof value === "boolean") {
      if (value) attributes.push(name);
    } else {
      attributes.push(`${name}="${attrEscape(String(value))}"`);
    }
  }
  const tag = referenceTag(node);
  if (tag === "img" && !attributes.some((attribute) => attribute.startsWith("alt")))
    attributes.push('alt=""');
  if (tag === "a" && !attributes.some((attribute) => attribute.startsWith("href")))
    attributes.push('href="#"');
  return attributes.length ? ` ${attributes.join(" ")}` : "";
}

/**
 * Flutter `BoxFit.fitWidth` and `fitHeight` scale the content uniformly until one side meets
 * the box's, centred. That scale is CSS's `contain` where it is the smaller of the two side
 * ratios and `cover` where it is the larger (CSS Images 3 §5.5), from the box's pixel size
 * and the image's natural size. Any other value stays as it is.
 */
function fitByAxis(node: SceneNode, values: Record<string, Json>, value: Json): Json {
  if (value.kind !== "keyword" || !["fit-width", "fit-height"].includes(String(value.value)))
    return value;
  const box = (property: string) =>
    values[property]?.kind === "length" && values[property].unit === "px"
      ? Number(values[property].value)
      : Number.NaN;
  const across = box("width") / Number(node.props?.intrinsicWidth);
  const down = box("height") / Number(node.props?.intrinsicHeight);
  if (!(across > 0 && down > 0)) return value;
  const own = value.value === "fit-width" ? across : down;
  return { kind: "keyword", value: own <= Math.min(across, down) ? "contain" : "cover" };
}

/** The reference CSS of an element and the markup attributes its rows draw with. */
function referenceNodeCss(
  node: SceneNode,
  parentValues: Record<string, Json>,
  tokens: Map<string, Json>,
  view: View,
): { values: Record<string, Json>; css: string[]; attributes: Record<string, string> } {
  const values = nodeValues(node, parentValues, tokens);
  const tag = referenceTag(node);
  const css: string[] = [];
  const declared = new Set<string>();
  // Markup attributes some table rows draw with (an SVG view box), from the winning values.
  const attributes: Record<string, string> = {};
  for (const declaration of node.style ?? []) {
    const resolved = resolveSceneValue(
      declaration.value,
      declaration.property,
      parentValues,
      tokens,
    );
    if (!resolved) continue;
    declared.add(declaration.property);
    if (cellRow(declaration.property)?.ownTextOnly && node.text === undefined) continue;
    const fitted =
      declaration.property === "replacedContentFit" ? fitByAxis(node, values, resolved) : resolved;
    css.push(...referenceCssFor(declaration.property, fitted, view, values, tag));
    const own = cellRow(declaration.property)?.attributes?.(
      values[declaration.property] ?? resolved,
    );
    if (own) Object.assign(attributes, own);
  }
  for (const property of INHERITED_PROPERTIES) {
    const resolved = values[property];
    if (resolved && !declared.has(property))
      css.push(...referenceCssFor(property, resolved, view, values, tag));
  }
  // Table rows whose drawing places the children of the element that declares them.
  for (const property of Object.keys(parentValues)) {
    const childCss = cellRow(property)?.childCss;
    if (childCss) css.push(...childCss(parentValues[property], parentValues, values));
  }
  return { values, css, attributes };
}

/** The pseudo-elements of the model's `generatedBoxes` the reference writes as rules. */
const REFERENCE_PSEUDO_BOXES: [key: string, pseudo: string][] = [
  ["firstLetter", "first-letter"],
  ["firstLine", "first-line"],
];

/**
 * `::first-letter` and `::first-line` rules for an element's generated boxes, written from
 * their own reference CSS. Each rule's selector names the CSS it holds, so the reference
 * and the baseline, which share one page, never match each other's rules.
 */
function referencePseudoRules(
  node: SceneNode,
  values: Record<string, Json>,
  tokens: Map<string, Json>,
  view: View,
): { key?: string; html: string } {
  const rules: string[] = [];
  for (const [key, pseudo] of REFERENCE_PSEUDO_BOXES) {
    const box = node.generatedBoxes?.[key];
    if (box)
      rules.push(`::${pseudo}{${referenceNodeCss(box, values, tokens, view).css.join("; ")}}`);
  }
  if (!rules.length) return { html: "" };
  const name = `p${textHash(rules.join(""))}`;
  const html = rules.map((rule) => `[data-dui-reference-pseudo="${name}"]${rule}`).join("");
  return { key: name, html: `<style>${html.replace(/</g, "\\3c ")}</style>` };
}

/** A short hexadecimal FNV-1a hash of a text. */
function textHash(text: string): string {
  let hash = 0x811c9dc5;
  for (let index = 0; index < text.length; index += 1) {
    hash ^= text.charCodeAt(index);
    hash = Math.imul(hash, 0x01000193) >>> 0;
  }
  return hash.toString(16);
}

/** The pixel length a scene node declares last for a property. */
function declaredPx(node: SceneNode, property: string): number | undefined {
  const value = [...(node.style ?? [])]
    .reverse()
    .find((entry) => entry.property === property)?.value;
  return value?.kind === "length" && value.unit === "px" ? Number(value.value) : undefined;
}

/**
 * The positioned block the reference draws for a grid with `gridAutoFlow: row-lanes` (items
 * stack down columns) or `column-lanes` (items stack along rows), from the scene's pixel
 * lanes, gaps, padding and item lengths. Each item goes to the lane that ends first, the
 * earlier lane of two that end alike, one gap behind the item before it, and fills its lane
 * across. The grid is as long as its longest lane, and as wide or high as its lanes across.
 */
function laneGridHtml(
  node: SceneNode,
  values: Record<string, Json>,
  children: string[],
): { css: string[]; children: string[] } | undefined {
  const flow = values.gridAutoFlow;
  if (flow?.kind !== "keyword" || (flow.value !== "row-lanes" && flow.value !== "column-lanes"))
    return undefined;
  const down = flow.value === "row-lanes";
  const lanes = values[down ? "gridTemplateColumns" : "gridTemplateRows"];
  const sizes: number[] = (lanes?.tracks ?? []).map((track: Json) => {
    if (track?.unit !== "px") throw new Error("lane grid references need pixel lanes");
    return Number(track.value);
  });
  const across = declaredPx(node, down ? "columnGap" : "rowGap") ?? 0;
  const gap = declaredPx(node, down ? "rowGap" : "columnGap") ?? 0;
  const left = declaredPx(node, "paddingStart") ?? 0;
  const top = declaredPx(node, "paddingTop") ?? 0;
  const offsets = sizes.map((_, lane) =>
    sizes.slice(0, lane).reduce((sum, size) => sum + size + across, 0),
  );
  const ends = sizes.map(() => 0);
  let longest = 0;
  const placed = (node.children ?? []).map((child, index) => {
    const along = declaredPx(child, down ? "height" : "width");
    if (along === undefined) throw new Error("lane grid references need pixel item lengths");
    const lane = ends.indexOf(Math.min(...ends));
    const start = ends[lane];
    ends[lane] = start + along + gap;
    longest = Math.max(longest, start + along);
    const [x, y] = down ? [offsets[lane], start] : [start, offsets[lane]];
    const [width, height] = down ? [sizes[lane], along] : [along, sizes[lane]];
    const box = `position: absolute; left: ${left + x}px; top: ${top + y}px; width: ${width}px; height: ${height}px; `;
    return children[index].replace('style="', `style="${box}`);
  });
  const acrossLength = sizes.reduce((sum, size) => sum + size, 0) + across * (sizes.length - 1);
  const css = ["display: block", "position: relative"];
  if (down) css.push(`height: ${longest}px`);
  else css.push(`height: ${acrossLength}px`, `min-width: ${longest}px`);
  return { css, children: placed };
}

/**
 * A table with `tableLayout: grow` as an automatic table whose cells declare the widths of
 * their columns: each column as wide as its widest cell asks for (the declared pixel width of
 * the cell's blocks, its side borders and paddings), and the table's width less its border
 * spacing and those widths shared by the largest `grow` of the column's cells.
 */
function growTableNode(node: SceneNode): SceneNode {
  const last = [...(node.style ?? [])].reverse().find((entry) => entry.property === "tableLayout");
  if (node.tag !== "table" || last?.value?.kind !== "keyword" || last.value.value !== "grow")
    return node;
  const rows = (node.children ?? []).filter((child) => child.tag === "tr");
  const spacingValue = [...(node.style ?? [])]
    .reverse()
    .find((entry) => entry.property === "borderSpacing")?.value;
  const spacing = Number(spacingValue?.horizontal?.value ?? Number.NaN);
  const width = declaredPx(node, "width");
  if (!rows.length || !Number.isFinite(spacing) || width === undefined)
    throw new Error("growing table references need rows, a pixel width and border spacing");
  const edges = (cell: SceneNode) =>
    ["paddingStart", "paddingEnd"].reduce((sum, side) => sum + (declaredPx(cell, side) ?? 0), 0) +
    2 * (declaredPx(cell, "borderWidth") ?? 0);
  const count = rows[0].children?.length ?? 0;
  const wanted = Array.from({ length: count }, (_, column) =>
    Math.max(
      ...rows.map((row) => {
        const cell = row.children?.[column];
        if (!cell) throw new Error("growing table references need full rows");
        const blocks = (cell.children ?? []).map((block) => declaredPx(block, "width") ?? 0);
        return Math.max(0, ...blocks) + edges(cell);
      }),
    ),
  );
  const shares = Array.from({ length: count }, (_, column) =>
    Math.max(
      ...rows.map((row) => {
        const grow = row.children?.[column]?.style?.find((entry) => entry.property === "grow");
        return grow?.value?.kind === "number" ? Number(grow.value.value) : 0;
      }),
    ),
  );
  const room = width - spacing * (count + 1) - wanted.reduce((sum, each) => sum + each, 0);
  const shared = shares.reduce((sum, share) => sum + share, 0);
  if (room <= 0 || shared <= 0) throw new Error("growing table references need room to share");
  return {
    ...node,
    children: (node.children ?? []).map((row) =>
      row.tag !== "tr"
        ? row
        : {
            ...row,
            children: (row.children ?? []).map((cell, column) => ({
              ...cell,
              style: [
                ...(cell.style ?? []),
                decl(
                  "width",
                  length(wanted[column] + (room * shares[column]) / shared - edges(cell)),
                ),
              ],
            })),
          },
    ),
  };
}

export function referenceHtmlNode(
  sceneNode: SceneNode,
  parentValues: Record<string, Json>,
  tokens: Map<string, Json>,
  view: View,
): string {
  const node = growTableNode(sceneNode);
  const { values, css, attributes } = referenceNodeCss(node, parentValues, tokens, view);
  const tag = referenceTag(node);
  const pseudo = referencePseudoRules(node, values, tokens, view);
  if (pseudo.key) attributes["data-dui-reference-pseudo"] = pseudo.key;
  const overlay = values.direction?.kind === "keyword" && values.direction.value === "overlay";
  const children: string[] = [];
  // A table row that draws on the glyphs writes the element's own text in its construction.
  const textHtml =
    [...new Set((node.style ?? []).map((entry) => entry.property))]
      .map((property) => cellRow(property)?.textHtml)
      .find((hook) => hook !== undefined) ?? (values.lineSpacing ? spacedLines : undefined);
  if (node.text !== undefined)
    children.push(textHtml ? textHtml(htmlEscape(node.text), values, view) : htmlEscape(node.text));
  for (const child of node.children ?? []) {
    let html = referenceHtmlNode(child, values, tokens, view);
    if (overlay) html = html.replace('style="', 'style="grid-area: 1/1; ');
    children.push(html);
  }
  const lanes = laneGridHtml(node, values, children.slice(node.text === undefined ? 0 : 1));
  if (lanes) {
    css.push(...lanes.css);
    children.splice(node.text === undefined ? 0 : 1, lanes.children.length, ...lanes.children);
  }
  // Table rows drawn with a box over the content (a foreground layer).
  for (const property of new Set((node.style ?? []).map((entry) => entry.property))) {
    const appendHtml = cellRow(property)?.appendHtml;
    const own = values[property];
    if (appendHtml && own) children.push(appendHtml(own, view, values));
  }
  const style = css.length ? ` style="${attrEscape(css.join("; "))}"` : "";
  const markup = referenceAttributes(node, attributes);
  if (["img", "input", "br"].includes(tag)) return `${pseudo.html}<${tag}${markup}${style}>`;
  return `${pseudo.html}<${tag}${markup}${style}>${children.join("")}</${tag}>`;
}

export function sceneHtml(scene: SceneNode, tokens: Json[], view: View): string {
  return referenceHtmlNode(
    scene,
    {},
    new Map(tokens.map((token) => [token.id, token] as const)),
    view,
  );
}
