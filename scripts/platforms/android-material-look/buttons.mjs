import { android } from "../../../adapters/native-map/rust.mts";
// Buttons, icon buttons and floating ones.
const { extend, part, rule } = android.material;

/// The buttons in a toolbar have no ground. One without a style of its own keeps the sides of a
/// filled button.
const IN_BARS = ["toolbar", "toolbar-vibrant"];

/// A button is at least 88dp wide, one in the row of a dialog 64dp. With the focus an outlined
/// one keeps the color of its line.
export function button({ base, facts }) {
  return extend(base.button, ({ root }) => {
    const [cancel, ok] = [0, 1].map((at) => facts.view("alert-dialog", "MaterialButton", at));
    root.style.minWidth = facts.size("button.text").width;
    root.when = root.when.filter(
      (one) => !(one.if.includes("focused") && one.if.includes("variant:outlined")),
    );
    for (const one of root.when)
      one.if = one.if.map((condition) =>
        condition.startsWith("variant:text") ||
        (condition.startsWith("!variant:") && condition.includes("text"))
          ? `${condition}|button-bar|${IN_BARS.join("|")}`
          : condition,
      );
    const [plain, vibrant] = ["", "-vibrant"].map((form) => `toolbar.docked${form}`);
    for (const [variant, id, color] of [
      ["toolbar", plain, "$onSurfaceVariant"],
      ["toolbar-vibrant", vibrant, "$onPrimaryContainer"],
    ]) {
      facts.textColor(`${id}-filled`, color);
      root.when.push(
        rule([`variant:${variant}`, "!disabled"], { color: facts.textColor(`${id}-text`, color) }),
      );
    }
    const side = facts.label(`${vibrant}-filled`).frame.x - facts.view(`${vibrant}-filled`, "MaterialButton").x;
    root.when.push(rule([`variant:${IN_BARS.join("|")}`], { paddingX: Math.floor(side) }));
    root.when.push(
      rule(["variant:button-bar"], {
        minWidth: ok.width,
        paddingX: facts.label("alert-dialog", 2).frame.x - cancel.x,
      }),
    );
  });
}

export function iconButton({ base, facts }) {
  return extend(base["icon-button"], ({ root }) => {
    const [, square] = facts.probe("icon-button", "row").find(([, , paint]) => paint === "#3366cc");
    for (const name of ["icon", "content"]) part(root, name).style.square = square;
    // A toolbar has its own style for the buttons in it, with a larger picture.
    const [, larger] = facts
      .probe("toolbar.floating", "row")
      .find(([, , paint]) => paint === "#3366cc");
    for (const name of ["icon", "content"])
      (part(root, name).when ??= []).push(rule(["variant:toolbar"], { square: larger }));
  });
}

/// Color of a floating button to its ground and what stands on it.
const FLOATING = {
  secondary: ["$secondaryContainer", "$onSecondaryContainer"],
  tertiary: ["$tertiaryContainer", "$onTertiaryContainer"],
  surface: ["$surfaceContainerHigh", "$primary"],
};

/// The colors of a floating button and of the layers that its states put over it.
function colored(root, facts) {
  for (const [name, [ground, content]] of Object.entries(FLOATING)) {
    const variants = `variant:${name}|extended-${name}`;
    facts.paint(`floating-action-button.${name}`, "fill", ground);
    facts.textColor(`floating-action-button.extended-${name}`, content);
    root.when.push(rule([variants], { background: ground, color: content }));
    for (const layer of ["hover", "press", "focus"]) {
      const found = part(root, layer);
      const share = found.style.background.split("/")[1];
      (found.when ??= []).push(rule([variants], { background: `${content}/${share}` }));
    }
  }
}

/// The newer sizes, which Compose has too.
function sized(root, facts, compose) {
  const added = (one) =>
    one.if.length === 1 && /^size:(medium|(small|medium|large)-extended)$/.test(one.if[0]);
  const newer = compose["floating-action-button"].root;
  root.when.push(...newer.when.filter(added));
  const { width } = facts.drawable(
    "floating-action-button-medium",
    "FloatingActionButton",
    "image",
  );
  for (const name of ["icon", "content"])
    part(root, name).when.push(rule(["size:medium"], { square: width }));
  const label = part(newer, "label").when.filter(added);
  // The text style alone: the letter spacing is the library's own.
  part(root, "label").when = label.map((one) => ({ ...one, style: {} }));
}

export function floatingButton({ base, compose, facts }) {
  return extend(base["floating-action-button"], ({ root }) => {
    const { width } = facts.drawable(
      "floating-action-button-large",
      "FloatingActionButton",
      "image",
    );
    for (const name of ["icon", "content"])
      (part(root, name).when ??= []).push(rule(["size:large"], { square: width }));
    root.when.find((one) => one.if.includes("slot:label")).style.minWidth = facts.size(
      "floating-action-button.extended",
    ).width;
    root.when.push(rule(["slot:label", "!slot:icon"], { paddingStart: 20 }));
    sized(root, facts, compose);
    colored(root, facts);
  });
}

/// The two halves are 40dp high in views of 48dp, and the group has 10dp above and below them.
export function splitButton({ compose, facts }) {
  return extend(compose["split-button"], ({ root }) => {
    const [first, second] = [0, 1].map((at) =>
      facts.view("split-button.filled", "MaterialButton", at),
    );
    delete root.style.minInteractiveSize;
    root.style.paddingY = first.y;
    root.style.gap = second.x - first.width;
  });
}

export const splitButtonLeading = ({ compose }) =>
  extend(compose["split-button-leading"], () => {});

/// Compose moves the picture to where it looks centred between the two corners; here it stands
/// in the middle.
export function splitButtonTrailing({ compose, facts }) {
  return extend(compose["split-button-trailing"], ({ root }) => {
    const { width } = facts.view("split-button.filled", "MaterialButton", 1);
    const [, , icon] = facts
      .probe("split-button.filled", "middle")
      .filter(([, , paint]) => paint === "#3366cc")
      .map(([, length]) => [0, 0, length])[0];
    const side = (width - icon) / 2;
    // What it opens changes its corners alone.
    root.parts = root.parts.filter((one) => one.name !== "checked");
    for (const one of [root, ...root.when])
      for (const edge of ["paddingStart", "paddingEnd"])
        if (edge in one.style) one.style[edge] = side;
  });
}
