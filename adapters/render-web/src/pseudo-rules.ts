// `::first-letter` and `::first-line` rules for the reference page (CSS Pseudo-Elements 4
// §2), so that the browser draws the pseudo-elements the model's `generatedBoxes` style.
// The function runs in the page and is self-contained: `render-page.ts` inlines its source.

/**
 * Copies the inline style of `from` into a `::first-letter` or `::first-line` rule that
 * matches `element` alone. The rule is built through the CSS object model: its selector holds
 * only a counter, and no model string enters the style sheet text.
 */
export function pseudoRule(
  element: HTMLElement,
  pseudo: "first-letter" | "first-line" | "selection",
  from: CSSStyleDeclaration,
): void {
  let host = document.getElementById("dui-pseudo-rules") as HTMLStyleElement | null;
  if (!host) {
    host = document.createElement("style");
    host.id = "dui-pseudo-rules";
    document.head.append(host);
  }
  const sheet = host.sheet;
  if (!sheet) return;
  const key = element.dataset.duiPseudo ?? String(sheet.cssRules.length);
  element.dataset.duiPseudo = key;
  const index = sheet.insertRule(`[data-dui-pseudo="${key}"]::${pseudo}{}`, sheet.cssRules.length);
  const rule = sheet.cssRules[index] as CSSStyleRule;
  for (const name of Array.from(from))
    rule.style.setProperty(name, from.getPropertyValue(name), from.getPropertyPriority(name));
}
