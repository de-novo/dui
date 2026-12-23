// Text widths of SVG and canvas text, measured by one deterministic approximation.
import { window } from '../host/sandbox.mjs';

// SVG and canvas text measurement are deterministic host measurements. They use the
// same public-shape approximation as the model layout measurer, and every use is
// recorded as deterministic rather than presented as browser evidence.
export function deterministicTextWidth(text, fontSize = 16, letterSpacing = 0) {
  let widthValue = 0;
  for (const ch of String(text ?? "")) {
    widthValue += /\s/u.test(ch)
      ? fontSize * 0.28
      : ch.codePointAt(0) <= 0xff
        ? fontSize * 0.52
        : fontSize;
    widthValue += letterSpacing;
  }
  return widthValue;
}
export function measurementFontSize(element) {
  let value = Number.parseFloat(element.getAttribute("font-size") ?? "");
  if (!Number.isFinite(value) || value <= 0) {
    try {
      value = Number.parseFloat(window.getComputedStyle(element).fontSize);
    } catch {
      /* fall through */
    }
  }
  return Number.isFinite(value) && value > 0 ? value : 16;
}
export function parseCanvasFontSize(font) {
  const match = /(?:^|\s)([0-9]*\.?[0-9]+)(px|pt|rem|em)(?:\/[^\s]+)?(?:\s|$)/i.exec(String(font ?? ""));
  if (!match) return null;
  const value = Number(match[1]);
  if (!Number.isFinite(value) || value <= 0) return null;
  const unit = match[2].toLowerCase();
  if (unit === "pt") return (value * 4) / 3;
  if (unit === "rem" || unit === "em") return value * 16;
  return value;
}
export function parseCanvasLetterSpacing(spacing, fontSize) {
  const raw = String(spacing ?? "0px").trim().toLowerCase();
  if (!raw || raw === "normal" || raw === "0") return 0;
  const match = /^(-?(?:[0-9]+(?:\.[0-9]+)?|\.[0-9]+))(px|pt|rem|em)$/.exec(raw);
  if (!match) return null;
  const value = Number(match[1]);
  if (!Number.isFinite(value)) return null;
  if (match[2] === "pt") return (value * 4) / 3;
  if (match[2] === "rem") return value * 16;
  if (match[2] === "em") return value * fontSize;
  return value;
}
