// Buttons, icon buttons and floating ones.
import { extend, part, rule } from "./shared.mjs";

/// A button is at least 88dp wide, one in the row of a dialog 64dp. With the focus an outlined
/// one keeps the color of its line.
export function button({ base, facts }) {
  return extend(base.button, ({ root }) => {
    const [cancel, ok] = [0, 1].map((at) =>
      facts.view("alert-dialog", "MaterialButton", at),
    );
    root.style.minWidth = facts.size("button.text").width;
    root.when = root.when.filter(
      (one) =>
        !(one.if.includes("focused") && one.if.includes("variant:outlined")),
    );
    for (const one of root.when)
      one.if = one.if.map((condition) =>
        condition.startsWith("variant:text") ||
        (condition.startsWith("!variant:") && condition.includes("text"))
          ? `${condition}|button-bar`
          : condition,
      );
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
    const [, square] = facts
      .probe("icon-button", "row")
      .find(([, , paint]) => paint === "#3366cc");
    for (const name of ["icon", "content"])
      part(root, name).style.square = square;
  });
}

export function floatingButton({ base, facts }) {
  return extend(base["floating-action-button"], ({ root }) => {
    const { width } = facts.drawable(
      "floating-action-button-large",
      "FloatingActionButton",
      "image",
    );
    for (const name of ["icon", "content"])
      (part(root, name).when ??= []).push(
        rule(["size:large"], { square: width }),
      );
    // The highlight has the corners of the button.
    for (const layer of ["hover", "press", "focus"])
      part(root, layer).when = root.when
        .filter((one) =>
          one.if.some((condition) => condition.startsWith("size:")),
        )
        .map((one) => rule(one.if, { borderRadius: one.style.borderRadius }));
    root.when.find((one) => one.if.includes("slot:label")).style.minWidth =
      facts.size("floating-action-button.extended").width;
    root.when.push(rule(["slot:label", "!slot:icon"], { paddingStart: 20 }));
  });
}
