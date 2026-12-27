// The highlight of selected text belongs to the element's own text, not to a part of it: the
// `selectedText` part that Flutter `selectionColor`, Android `textColorHighlight`, Compose
// `TextSelectionColors.backgroundColor` and AppKit `selectedTextAttributes` style becomes
// declarations of the element that hold for the highlight alone, as CSS `::selection` does
// (`when.highlight: "selection"`, CSS Pseudo-Elements 4 §3).

import { resolve } from "../../adapters/native-map/style-resolution.mjs";

export function foldSelection(output) {
  const parts = output.parts ?? [];
  if (!parts.length) return output;
  const plan = resolve("highlights", parts.map(({ on, style }) => ({
    on, properties: style.map((d) => d.property),
  })));
  if (!plan.some(Boolean)) return output;
  const style = [...output.style];
  const unresolvedStyle = [...output.unresolvedStyle];
  const rest = [];
  for (const [i, part] of parts.entries()) {
    const change = plan[i];
    if (!change) {
      rest.push(part);
      continue;
    }
    for (const [j, declaration] of part.style.entries()) {
      const reason = change.reasons[j];
      if (!reason) style.push({ ...declaration, when: { ...declaration.when, ...change.when } });
      else {
        const { syntax, text, location } = declaration.from;
        unresolvedStyle.push({ syntax, text, reason, location });
      }
    }
    unresolvedStyle.push(...part.unresolvedStyle);
  }
  const { parts: _, ...element } = output;
  return { ...element, style, unresolvedStyle, ...(rest.length ? { parts: rest } : {}) };
}
