// The text of list markers, which the model carries for the renderer.
import type { Json } from "../cells.js";
import { LOCATION } from "./model.js";
import { nodeValues, referenceTag } from "./reference-html.js";
import { type SceneNode, keyword } from "./values.js";

function collectModelElements(node: Json, out: Map<string, Json>): void {
  if (node?.kind === "element" && typeof node.id === "string") out.set(node.id, node);
  for (const child of node?.children ?? []) collectModelElements(child, out);
  if (node?.kind === "element" && node.generatedBoxes)
    for (const child of [node.generatedBoxes.before, node.generatedBoxes.after])
      if (child) collectModelElements(child, out);
  if (node?.kind === "element" && node.generatedText) {
    for (const child of node.generatedText.before?.children ?? []) collectModelElements(child, out);
    for (const child of node.generatedText.after?.children ?? []) collectModelElements(child, out);
  }
}

function alphabeticMarker(value: number): string | undefined {
  if (value <= 0) return undefined;
  let remaining = value;
  let out = "";
  while (remaining > 0) {
    remaining -= 1;
    out = String.fromCharCode(97 + (remaining % 26)) + out;
    remaining = Math.floor(remaining / 26);
  }
  return out;
}

function predefinedMarkerText(style: string, ordinal: number): string | undefined {
  if (style === "disc") return "\u2022 ";
  if (style === "circle") return "\u25e6 ";
  if (style === "square") return "\u25aa ";
  if (style === "decimal") return `${ordinal}. `;
  if (style === "lower-alpha" || style === "lower-latin") {
    const alpha = alphabeticMarker(ordinal);
    return alpha ? `${alpha}. ` : `${ordinal}. `;
  }
  return undefined;
}

function markerKeyword(value: Json | undefined): string | undefined {
  return value?.kind === "keyword" && typeof value.value === "string" ? value.value : undefined;
}

function markerFont(values: Record<string, Json>): Json {
  const family = values.fontFamily;
  const size = values.fontSize;
  if (!family || !size) {
    return { kind: "unresolved", reason: "marker font evidence is missing" };
  }
  return {
    kind: "resolved",
    family,
    size,
    weight: values.fontWeight ?? keyword("normal"),
    style: values.fontStyle ?? keyword("normal"),
    letterSpacing: values.letterSpacing ?? keyword("normal"),
    lineHeight: values.lineHeight ?? keyword("normal"),
    whiteSpace: keyword("pre"),
    textTransform: keyword("none"),
    variantNumeric: keyword("tabular-nums"),
  };
}

type MarkerInputState = { value?: Json; unresolved?: string };
type MarkerInputStates = {
  listStyleType: MarkerInputState;
  listStylePosition: MarkerInputState;
  listStyleImage: MarkerInputState;
};

function copyMarkerInputStates(states: MarkerInputStates): MarkerInputStates {
  return {
    listStyleType: { ...states.listStyleType },
    listStylePosition: { ...states.listStylePosition },
    listStyleImage: { ...states.listStyleImage },
  };
}

function markerInputState(
  value: Json,
  property: keyof MarkerInputStates,
  inherited: MarkerInputState,
  tokens: Map<string, Json>,
): MarkerInputState {
  if (value.kind === "unresolved") {
    return { unresolved: String(value.reason ?? `${property} is unresolved`) };
  }
  if (value.kind === "token") {
    const resolved = value.resolved ?? tokens.get(String(value.token))?.value;
    return resolved
      ? markerInputState(resolved, property, inherited, tokens)
      : { unresolved: `${property} token is not proven` };
  }
  if (value.kind === "keyword" && value.value === "inherit") return { ...inherited };
  return { value };
}

function markerInputStates(
  node: SceneNode,
  parent: MarkerInputStates,
  tokens: Map<string, Json>,
): MarkerInputStates {
  const states = copyMarkerInputStates(parent);
  for (const declaration of node.style ?? []) {
    const property = declaration.property as keyof MarkerInputStates;
    if (!(property in states)) continue;
    states[property] = markerInputState(declaration.value, property, parent[property], tokens);
  }
  return states;
}

function markerInputValue(
  state: MarkerInputState,
  fallback: string,
): { value?: Json; unresolved?: string } {
  if (state.unresolved) return { unresolved: state.unresolved };
  return { value: state.value ?? keyword(fallback) };
}

function markerContent(
  typeState: MarkerInputState,
  imageState: MarkerInputState,
  ordinal: number,
): Json {
  const image = markerInputValue(imageState, "none");
  if (image.unresolved) return { kind: "unresolved", reason: image.unresolved };
  if (image.value && markerKeyword(image.value) !== "none") {
    return image.value.kind === "image"
      ? { kind: "image", image: image.value }
      : {
          kind: "unresolved",
          reason: "list marker image is not a proven image",
        };
  }
  const type = markerInputValue(typeState, "disc");
  if (type.unresolved) return { kind: "unresolved", reason: type.unresolved };
  const style = markerKeyword(type.value);
  if (style === "none") return { kind: "none" };
  const text = style ? predefinedMarkerText(style, ordinal) : undefined;
  return text
    ? { kind: "text", text, counterStyle: style }
    : {
        kind: "unresolved",
        reason: `list counter style ${style ?? "unknown"} is not a supported predefined counter style`,
      };
}

export function annotateSceneListMarkers(
  model: Json,
  scene: SceneNode,
  tokens: Map<string, Json>,
): void {
  const elements = new Map<string, Json>();
  for (const component of model.components ?? []) collectModelElements(component.root, elements);
  const emptyInputs: MarkerInputStates = {
    listStyleType: {},
    listStylePosition: {},
    listStyleImage: {},
  };
  const visit = (
    node: SceneNode,
    parentValues: Record<string, Json>,
    parentInputs: MarkerInputStates,
    ordinal: number,
  ): void => {
    const values = nodeValues(node, parentValues, tokens);
    const inputs = markerInputStates(node, parentInputs, tokens);
    if (referenceTag(node) === "li") {
      const element = elements.get(node.id);
      const positionInput = markerInputValue(inputs.listStylePosition, "outside");
      const position: Json = positionInput.unresolved
        ? { kind: "unresolved", reason: positionInput.unresolved }
        : {
            kind: markerKeyword(positionInput.value) === "inside" ? "inside" : "outside",
          };
      if (element) {
        element.marker = {
          position,
          content: markerContent(inputs.listStyleType, inputs.listStyleImage, ordinal),
          font: markerFont(values),
          location: LOCATION,
        };
      }
    }
    let childOrdinal = 0;
    for (const child of node.children ?? []) {
      childOrdinal += referenceTag(child) === "li" ? 1 : 0;
      visit(child, values, inputs, childOrdinal);
    }
  };
  visit(scene, {}, emptyInputs, 0);
}
