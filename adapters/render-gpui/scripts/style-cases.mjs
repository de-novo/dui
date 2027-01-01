// The Android shape archive pins the caller of treeOf until the next SDK recording.
import fs from "node:fs";
import path from "node:path";
import { repoRoot } from "./chrome-models.mjs";
import { location, textNode } from "./picture-content.mjs";
import { readPng } from "./png.mjs";

const ANDROID_APP = path.join(repoRoot, "scripts/platforms/android-host/app/res");
const NAMES = "http://schemas.android.com/apk/res/android ";

/// The control of an element in the scheme and the states of the case, with its texts.
function controlOf({ control, controlTexts = {} }, id, { scheme, states }) {
  const slots = Object.entries(controlTexts).map(([slot, text]) => [slot, textNode(text, `${id}/${slot}`)]);
  const state = [...new Set([...(control.state ?? []), ...states])];
  const named = Object.fromEntries(slots.map(([slot, { id: text }]) => [slot, [text]]));
  return {
    control: { ...control, scheme, ...(state.length ? { state } : {}), ...(slots.length ? { slots: named } : {}) },
    children: slots.map(([, node]) => node),
  };
}

/// A picture of the hosts, as the properties of an image.
function image(name) {
  const file = path.join(ANDROID_APP, "drawable-nodpi", name);
  const bytes = fs.readFileSync(file);
  const { width, height } = readPng(file);
  const literal = (value) => ({ kind: "literal", value });
  return { tag: "img", props: { intrinsicWidth: literal(width), intrinsicHeight: literal(height), src: { kind: "literal", value: `data:image/png;base64,${bytes.toString("base64")}` } } };
}

/// The picture that a view of the application shows, as an image with its bytes.
function pictureOf({ tag, attributes }) {
  const name = attributes?.[`${NAMES}src`]?.match(/^@drawable\/(\w+)$/)?.[1];
  if (tag !== "ImageView" || !name) return { tag };
  return image(`${name}.png`);
}

/// The tree of the elements that a converter gave as a list with the place of each parent.
export function treeOf(elements, scene) {
  const nodes = elements.map((one, at) => {
    // An edge constraint names its neighbour by the id that the layout gives it.
    const id = one.attributes?.[`${NAMES}id`]?.replace(/^@\+?id\//, "") ?? `layout.${at}`;
    const drawn = one.control ? controlOf(one, id, scene) : { children: [] };
    const { style } = one;
    // The picture itself is no style: it is read above.
    const unresolvedStyle = one.unresolvedStyle.filter(({ text }) => !text.startsWith("android:src="));
    return { kind: "element", id, ...pictureOf(one), location, style, ...(unresolvedStyle.length ? { unresolvedStyle } : {}), ...drawn };
  });
  elements.forEach(({ parent }, at) => {
    if (parent !== null) nodes[parent].children.push(nodes[at]);
  });
  return nodes[0];
}
