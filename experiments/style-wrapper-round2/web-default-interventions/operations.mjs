// One authored operation per fixture. Values are UA revert, the initial value,
// the product card's own declared body font, or the archive's unresolved
// declaration text. Nothing here is a measured reference pixel.

export const CARD_STYLE =
  "*{box-sizing:border-box}body{margin:0;font:16px system-ui,sans-serif}h1,h2,h3,h4,h5,h6,p,pre,ul,ol,dl,dd{margin:0}a{text-decoration:underline}button{font:inherit}";

const BUTTON_RULE = "button{font:inherit}";

const bodyFont = CARD_STYLE.match(/body\{margin:0;font:([^}]+)\}/);
if (!bodyFont) throw Error("product card body font was not found");
export const DECLARED_BODY_FONT = bodyFont[1];

const targets = ["text.run", "list.items", "control.action", "navigation.destination"];

function unresolvedTexts(model) {
  const found = new Set();
  const visit = (node) => {
    if (!node || typeof node !== "object") return;
    if (node.kind === "unresolved" && typeof node.text === "string" && node.reason) {
      found.add(node.text.trim().replace(/;\s*$/, "").replace(/\s+/g, " "));
    }
    for (const value of Object.values(node)) visit(value);
  };
  visit(model);
  return [...found];
}

export function physicalAnchorMargin(models) {
  const texts = [...new Set(models.flatMap(unresolvedTexts))];
  if (texts.length !== 1) throw Error("expected one unresolved declaration, got " + JSON.stringify(texts));
  const match = texts[0].match(/^(margin-right)\s*:\s*(\S+)$/);
  if (!match) throw Error("archive declaration is not a physical right margin: " + texts[0]);
  return { property: match[1], value: match[2], text: texts[0] };
}

function append(selector, declaration, source, property) {
  const extra = selector + "{" + declaration + "}";
  return { kind: "append", selector, property, declaration, extra, source };
}

export function operationsFor(modelsById) {
  const anchor = physicalAnchorMargin(modelsById["navigation.destination"]);
  const ops = {
    "text.run": {
      cause: "Card author rule sets paragraph margin to zero. The fixture does not declare a paragraph margin.",
      intervention: append("p", "margin:revert", "ua-revert", "margin"),
      inverse: append("p", "margin:unset", "initial-value", "margin"),
    },
    "list.items": {
      cause: "Card author rule sets list margin to zero. The fixture does not declare a list margin.",
      intervention: append("ul", "margin:revert", "ua-revert", "margin"),
      inverse: append("ul", "margin:unset", "initial-value", "margin"),
    },
    "control.action": {
      cause: "Card author rule forces button font inheritance from the declared body font.",
      intervention: { kind: "remove", exact: BUTTON_RULE, source: "remove-author-rule", property: "font" },
      inverse: append("button", "font:" + DECLARED_BODY_FONT, "declared-card-body-font", "font"),
    },
    "navigation.destination": {
      cause: "Archive declares a physical right margin. The model stores it as unresolved on both logical sides, so the card never applies it.",
      intervention: append("a", anchor.property + ":" + anchor.value, "declared-archive", anchor.property),
      inverse: append("a", "margin-left:" + anchor.value, "declared-length-opposite-physical-side", "margin-left"),
      archiveText: anchor.text,
    },
  };
  for (const id of targets) {
    assertOperation(ops[id].intervention);
    assertOperation(ops[id].inverse);
    if (ops[id].intervention.extra && ops[id].intervention.extra === ops[id].inverse.extra) {
      throw Error(id + " inverse repeats the intervention");
    }
  }
  return ops;
}

export function assertOperation(op) {
  if (op.kind === "remove") {
    if (op.exact !== BUTTON_RULE) throw Error("removal is not the button font rule");
    return op;
  }
  if (op.kind !== "append") throw Error("unknown operation");
  if (!/^[a-z-]+\{[a-z-]+:[^;{}]+\}$/.test(op.extra)) throw Error("not one declaration: " + op.extra);
  return op;
}

export function applyToStyle(styleText, op) {
  assertOperation(op);
  if (!styleText.includes(CARD_STYLE)) throw Error("product card style missing");
  if (op.kind === "remove") {
    const parts = styleText.split(op.exact);
    if (parts.length !== 2) throw Error("button font rule count " + (parts.length - 1));
    return { styleText: parts.join(""), extra: null };
  }
  return { styleText, extra: op.extra };
}

export const probes = {
  "text.run": [
    { name: "run", sel: "p", rect: true, text: true, ink: true, style: ["width", "fontSize", "lineHeight", "marginTop", "marginBottom", "marginLeft", "marginRight"] },
  ],
  "list.items": [
    { name: "list", sel: "ul", rect: true, text: true, style: ["marginTop", "marginBottom", "paddingLeft", "listStyleType"] },
    { name: "first", sel: "li:nth-child(1)", rect: true, text: true },
    { name: "second", sel: "li:nth-child(2)", rect: true, text: true },
  ],
  "control.action": [
    { name: "button", sel: "button", rect: true, text: true, attr: ["disabled"], style: ["backgroundColor", "color", "fontFamily", "fontSize", "fontWeight", "lineHeight", "paddingTop", "paddingRight", "paddingBottom", "paddingLeft", "borderTopWidth", "borderTopStyle"] },
  ],
  "navigation.destination": [
    { name: "inbox", sel: "nav > :nth-child(1)", rect: true, text: true, attr: ["href"], style: ["color", "marginRight", "marginLeft", "display", "textDecorationLine"] },
    { name: "archive", sel: "nav > :nth-child(2)", rect: true, text: true, attr: ["href"], style: ["marginRight", "marginLeft"] },
    { name: "nav", sel: "nav", rect: true, text: true },
  ],
};

export const primary = {
  "text.run": [
    ["run", "y", 1],
    ["run", "marginTop", 0.5],
  ],
  "list.items": [
    ["list", "y", 1],
    ["list", "marginTop", 0.5],
  ],
  "control.action": [
    ["button", "width", 0.6],
    ["button", "height", 0.6],
    ["button", "fontSize", 0.2],
  ],
  "navigation.destination": [
    ["archive", "x", 1],
    ["inbox", "x", 1],
    ["inbox", "marginRight", 0.5],
  ],
};

export const held = {
  "text.run": [
    ["run", "width", 1],
    ["run", "height", 1],
    ["run", "text", 0],
  ],
  "list.items": [
    ["list", "paddingLeft", 0.5],
    ["list", "height", 1],
    ["first", "text", 0],
    ["second", "text", 0],
  ],
  "control.action": [
    ["button", "text", 0],
    ["button", "backgroundColor", 0],
    ["button", "disabled", 0],
  ],
  "navigation.destination": [
    ["inbox", "color", 0],
    ["inbox", "href", 0],
    ["archive", "href", 0],
    ["inbox", "text", 0],
    ["archive", "text", 0],
  ],
};
