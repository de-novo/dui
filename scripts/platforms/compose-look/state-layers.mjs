// Material's state layers in Compose: a press, a hover, a focus and a checked half of a split
// button lay the content color over the container, in the container's own shape. The opacities
// are those of the `material3` look, whose layers have one color for every variant.

/// A color of a look, `$name` or `$name/opacity`, at a fraction of its opacity.
function faded(color, opacity) {
  const [name, own = 1] = color.split("/");
  return `${name}/${Math.round(own * opacity * 1000) / 1000}`;
}

/// The background of a layer over `root`: its content color at `opacity`, by the same rules.
function ink(root, opacity) {
  const when = root.when.filter((rule) => rule.style.color).map((rule) => ({ if: rule.if, style: { background: faded(rule.style.color, opacity) } }));
  return { background: root.style.color && faded(root.style.color, opacity), when };
}

/// One layer over a root, shown while `only` holds. Call it after the root has its colors.
export function layer(root, name, only, opacity, style = { inset: 0 }) {
  const { background, when } = ink(root, opacity);
  const shown = only.includes("!disabled") ? when.filter((rule) => !rule.if.includes("disabled")) : when;
  return { name, only, style: { ...style, borderRadius: "inherit", ...(background && { background }) }, when: shown };
}

const LAYERS = ["hover", "press", "focus"];
/// The opacity of a layer whose color is written `$name/opacity`.
export const opacityOf = (one) => Number(one.style.background.split("/")[1]);

/// Lets the state layers an entry has take the content color and the shape of its root.
export function followContent(root) {
  root.parts = root.parts.map((one) => (LAYERS.includes(one.name) ? layer(root, one.name, one.only, opacityOf(one)) : one));
}

/// The state layers of a control `material3` does not describe, as those of its button.
export function stateLayers(root, base) {
  const known = base.controls.button.root.parts.filter((one) => LAYERS.includes(one.name));
  return known.map((one) => layer(root, one.name, one.only, opacityOf(one)));
}

/// The opacity of a pressed layer.
export const pressedOpacity = (base) => opacityOf(base.controls.button.root.parts.find((one) => one.name === "press"));

/// The state layers over something whose own color is not the one they take, such as the
/// indicator of a navigation item.
export const layersOf = (base, color) => stateLayers({ style: { color }, when: [] }, base);
