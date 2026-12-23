// The highlight of selected text belongs to the element's own text, not to a part of it: the
// `selectedText` part that Flutter `selectionColor`, Android `textColorHighlight`, Compose
// `TextSelectionColors.backgroundColor` and AppKit `selectedTextAttributes` style becomes
// declarations of the element that hold for the highlight alone, as CSS `::selection` does
// (`when.highlight: "selection"`, CSS Pseudo-Elements 4 §3).

const PART = "selectedText";

// The properties that apply to a highlight (CSS Pseudo-Elements 4 §3.2).
const APPLIES = new Set([
  "color",
  "background",
  "textDecorationLine",
  "textDecorationColor",
  "textDecorationStyle",
  "textDecorationThickness",
  "textShadow",
  "textEmphasisColor",
  "textFillColor",
  "textStrokeColor",
  "textStrokeWidth",
]);

/** Moves the declarations of the `selectedText` part of `output` onto the element. */
export function foldSelection(output) {
  const parts = output.parts ?? [];
  const highlight = parts.filter((part) => part.on === PART);
  if (!highlight.length) return output;
  const rest = parts.filter((part) => part.on !== PART);
  const style = [...output.style];
  const unresolvedStyle = [...output.unresolvedStyle];
  for (const part of highlight) {
    for (const declaration of part.style) {
      if (APPLIES.has(declaration.property))
        style.push({ ...declaration, when: { ...declaration.when, highlight: "selection" } });
      else
        unresolvedStyle.push({
          syntax: declaration.from.syntax,
          text: declaration.from.text,
          reason: `${declaration.property} does not apply to the highlight of selected text`,
          location: declaration.from.location,
        });
    }
    unresolvedStyle.push(...part.unresolvedStyle);
  }
  const { parts: _, ...element } = output;
  return { ...element, style, unresolvedStyle, ...(rest.length ? { parts: rest } : {}) };
}
