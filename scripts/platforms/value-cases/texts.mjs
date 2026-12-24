// Values of text that no browser has: what a font descriptor, a paragraph style, a string and a
// text container of UIKit say. `view` names the call or the text system that draws the text.
import { BLUE, view } from "./given.mjs";

const PARAGRAPH = "UIKit.NSParagraphStyle";
const DESCRIPTOR = "UIKit.UIFontDescriptor";
const font = (size, family = "Helvetica Neue") => ["UIKit.UILabel.font", { pointSize: { value: size, unit: "dp" }, familyName: { value: family } }];
const COLOR = ["UIKit.UILabel.textColor", BLUE];

/// A text system keeps the gap of the font, as a string does that is drawn with the option.
const LEADING = {
  NSAttributedString: [["UIKit.NSStringDrawingOptions.usesFontLeading", true]],
  NSLayoutManager: [["UIKit.NSLayoutManager.usesFontLeading", true]],
  NSTextLayoutManager: [["UIKit.NSLayoutManager.usesFontLeading", true]],
};

/// A box of `size` whose text is drawn by `system`.
const text = (system, content, size, facts, first = font(17)) => ({ size, root: view(system, [0, 0, ...size], [first, COLOR, ...(LEADING[system] ?? []), ...facts], { text: content }) });
/// Only the layout manager of TextKit 1 leaves the spaces out: a label, a drawn string and
/// TextKit 2 draw the same line through them.
const underlined = (style) => text("NSLayoutManager", "one two  three", [140, 28], [[`UIKit.NSAttributedString.Key.${style}`, ["single", "byWord"]]]);
const LINES = "Harbour\nBridge\nLantern";
const PLAIN = { decimal: "{decimal}.", disc: "{disc}", roman: "{upper-roman})" };
const listed = (name) => text("NSTextLayoutManager", "Harbour\nBridge\nLantern", [160, 72], [[`${PARAGRAPH}.textLists`, [{ markerFormat: PLAIN[name], listOptions: [] }]]]);

export const texts = {
  "text-spacing-before": text("NSAttributedString", LINES, [120, 88], [[`${PARAGRAPH}.paragraphSpacingBefore`, 10, "dp"]]),
  "text-line-multiple": text("UILabel", LINES, [120, 90], [["UIKit.UILabel.numberOfLines", 3], [`${PARAGRAPH}.lineHeightMultiple`, 1.5]]),
  "text-fixed-advance": text("NSAttributedString", "Illimited", [160, 28], [[`${DESCRIPTOR}.AttributeName.fixedAdvance`, 15, "dp"]]),
  "text-no-leading": text("NSAttributedString", LINES, [160, 140], [["UIKit.NSStringDrawingOptions.usesFontLeading", false]], font(40, "Times New Roman")),
  "text-underlined-words": underlined("underlineStyle"),
  "text-struck-words": underlined("strikethroughStyle"),
  "text-letterpress": text("UILabel", "Pressed", [120, 37], [["UIKit.NSAttributedString.Key.textEffect", "letterpressStyle"]], font(32)),
  "text-exclusion": text("NSLayoutManager", "The harbour lights go out one after another when morning comes", [160, 116], [["UIKit.NSTextContainer.exclusionPaths", [{ data: "M0 0H56V36H0Z", fillType: "nonZero" }]]]),
  "text-list-decimal": listed("decimal"),
  "text-list-roman": listed("roman"),
  "text-tightened": text("UILabel", "Harbour lights at dawn", [168, 20], [["UIKit.UILabel.lineBreakMode", "byTruncatingTail"], ["UIKit.UILabel.numberOfLines", 1], ["UIKit.UILabel.allowsDefaultTighteningForTruncation", true]]),
};
