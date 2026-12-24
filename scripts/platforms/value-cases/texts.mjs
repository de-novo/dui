// Values of text that no browser has: what a font descriptor, a paragraph style, a string and a
// text container of UIKit say. `view` names the call or the text system that draws the text.
import { BLUE, dp, view } from "./given.mjs";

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
/// `shows` is what stands in the picture of a case, where that is not the text that it is given:
/// here the markers of the lines too.
const listed = (name, ...markers) => ({
  ...text("NSTextLayoutManager", LINES, [160, 72], [[`${PARAGRAPH}.textLists`, [{ markerFormat: PLAIN[name], listOptions: [] }]]]),
  shows: LINES.split("\n").map((line, at) => `${markers[at]}\t${line}`).join("\n"),
});

/// A text in SwiftUI in one of Apple's text styles. Mac Catalyst sets the system font wider
/// than the Mac below 20 points, so the style is one of 28.
const TITLE = { api: "SwiftUICore.Font.title" };
const leading = (name) => ({ api: "SwiftUICore.Font.leading(_:)", args: { self: { value: TITLE }, leading: { value: name } } });
const swift = (content, size, font, facts = []) => ({
  size,
  root: view("SwiftUI", [0, 0, ...size], [], {
    children: [{ view: "Text", text: content, facts: [["font(_:)", font], ["foregroundStyle(_:)", { "style.color": { value: BLUE } }], ...facts].map(([path, given]) => [`SwiftUICore.View.${path}`, given]) }],
  }),
});

/// Three columns, each at a tab stop of this alignment.
const stop = (textAlignment, location, options) => ({
  api: "UIKit.NSTextTab.init(textAlignment:location:options:)",
  args: { textAlignment: { value: textAlignment }, location: dp(location), ...(options ? { options: { value: options } } : {}) },
});
const tabbed = (textAlignment, options) => text("NSTextLayoutManager", "a\t12.5\t7.25\nbridge\t3.75\t10.5", [200, 48], [[`${PARAGRAPH}.tabStops`, [stop(textAlignment, 90, options), stop(textAlignment, 160, options)]]]);
const marked = (kind) => text("NSLayoutManager", "one two\tthree\nfour", [160, 48], [[`${PARAGRAPH}.tabStops`, [stop("natural", 90)]], [`UIKit.NSLayoutManager.shows${kind}Characters`, true]]);

/// A label of one line in the system font, or in Helvetica Neue.
const system = (size) => ["UIKit.UILabel.font", { pointSize: { value: size, unit: "dp" }, design: { value: "default" } }];
const label = (content, size, facts, first) => text("UILabel", content, size, [["UIKit.UILabel.numberOfLines", 1], ...facts], first);
const DAWN = "Harbour lights at dawn";
const HEBREW = "\u05e9\u05dc\u05d5\u05dd \u05e2\u05d5\u05dc\u05dd \u05d8\u05d5\u05d1 \u05de\u05d0\u05d5\u05d3";
/// Helvetica Neue has no Hebrew letters.
const fontOf = (content) => font(17, content.startsWith(HEBREW) ? "Arial" : undefined);
/// A line that is wider than its label, clipped or cut with an ellipsis.
const wide = (content, lineBreakMode, textAlignment) => label(content, [content === HEBREW ? 90 : 120, 20], [["UIKit.UILabel.lineBreakMode", lineBreakMode], ["UIKit.UILabel.textAlignment", textAlignment], ["UIKit.UILabel.allowsDefaultTighteningForTruncation", false]], fontOf(content));
/// Two lines of a label whose text needs more of them.
const HARBOUR = "The harbour lights go out one after another when morning comes";
const rows = (content, lineBreakMode, textAlignment, size = [168, 40]) => text("UILabel", content, size, [["UIKit.UILabel.numberOfLines", 2], ["UIKit.UILabel.lineBreakMode", lineBreakMode], ["UIKit.UILabel.textAlignment", textAlignment], ["UIKit.UILabel.allowsDefaultTighteningForTruncation", false]], fontOf(content));
/// The same lines as a paragraph style and as the last line of a text container have them.
const paragraph = (lineBreakMode, alignment, content = HARBOUR, more = []) => text("NSAttributedString", content, [content === HARBOUR ? 168 : 90, 40], [[`${PARAGRAPH}.lineBreakMode`, lineBreakMode], [`${PARAGRAPH}.alignment`, alignment], ...more], fontOf(content));
const contained = (alignment) => text("NSLayoutManager", HARBOUR, [168, 44], [["UIKit.NSTextContainer.lineBreakMode", "byClipping"], ["UIKit.NSTextContainer.maximumNumberOfLines", 2], [`${PARAGRAPH}.alignment`, alignment]]);
/// A line that a label or SwiftUI makes smaller until it fits, or cuts at the smallest size.
const fitted = (first, size, scale, content = DAWN, more = []) => label(content, size, [["UIKit.UILabel.lineBreakMode", "byTruncatingTail"], ["UIKit.UILabel.adjustsFontSizeToFitWidth", true], ["UIKit.UILabel.minimumScaleFactor", scale], ["UIKit.UILabel.allowsDefaultTighteningForTruncation", false], ...more], first);
const scaled = (px, size, scale, content = DAWN) => swift(content, size, { size: dp(px), design: { value: "default" } }, [["lineLimit(_:)", 1], ["minimumScaleFactor(_:)", scale]]);

export const texts = {
  "text-style-title": swift(LINES, [160, 112], TITLE),
  "text-style-tight": swift(LINES, [160, 104], leading("tight")),
  "text-style-loose": swift(LINES, [160, 116], leading("loose")),
  "text-scale-secondary": swift("Harbour lights", [260, 52], { api: "SwiftUICore.Font.largeTitle" }, [["textScale(_:isEnabled:)", { scale: { value: "secondary" }, isEnabled: { value: true } }]]),
  "text-tabs-start": tabbed("natural"),
  "text-tabs-center": tabbed("center"),
  "text-tabs-end": tabbed("right"),
  "text-tabs-decimal": tabbed("natural", { columnTerminators: { value: "." } }),
  "text-marks-invisible": { ...marked("Invisible"), shows: "one\u2423two\tthree\nfour" },
  "text-marks-control": marked("Control"),
  "text-spacing-before": text("NSAttributedString", LINES, [120, 88], [[`${PARAGRAPH}.paragraphSpacingBefore`, 10, "dp"]]),
  "text-line-multiple": {
    ...text("UILabel", LINES, [120, 90], [["UIKit.UILabel.numberOfLines", 3], [`${PARAGRAPH}.lineHeightMultiple`, 1.5]]),
    gap: { of: "host", what: "Mac Catalyst puts the baselines of these lines on whole points, and an iPhone on the half points where dui has them." },
  },
  "text-fixed-advance": text("NSAttributedString", "Illimited", [160, 28], [[`${DESCRIPTOR}.AttributeName.fixedAdvance`, 15, "dp"]]),
  "text-no-leading": text("NSAttributedString", LINES, [160, 140], [["UIKit.NSStringDrawingOptions.usesFontLeading", false]], font(40, "Times New Roman")),
  "text-underlined-words": underlined("underlineStyle"),
  "text-struck-words": underlined("strikethroughStyle"),
  "text-letterpress": text("UILabel", "Pressed", [120, 37], [["UIKit.NSAttributedString.Key.textEffect", "letterpressStyle"]], font(32)),
  "text-exclusion": text("NSLayoutManager", "The harbour lights go out one after another when morning comes", [160, 116], [["UIKit.NSTextContainer.exclusionPaths", [{ data: "M0 0H56V36H0Z", fillType: "nonZero" }]]]),
  "text-list-decimal": listed("decimal", "1.", "2.", "3."),
  "text-list-roman": listed("roman", "I)", "II)", "III)"),
  "text-cut-tail": text("UILabel", "The harbour lights go out one after another when morning comes", [168, 40], [["UIKit.UILabel.numberOfLines", 2], ["UIKit.UILabel.lineBreakMode", "byTruncatingTail"], ["UIKit.UILabel.allowsDefaultTighteningForTruncation", false]]),
  "text-tightened": text("UILabel", "Harbour lights at dawn", [168, 20], [["UIKit.UILabel.lineBreakMode", "byTruncatingTail"], ["UIKit.UILabel.numberOfLines", 1], ["UIKit.UILabel.allowsDefaultTighteningForTruncation", true]]),
  "text-clipped-center": wide(DAWN, "byClipping", "center"),
  "text-clipped-right": wide(DAWN, "byClipping", "right"),
  "text-clipped-rtl": wide(HEBREW, "byClipping", "natural"),
  "text-clipped-rtl-center": wide(HEBREW, "byClipping", "center"),
  "text-clipped-rtl-left": wide(HEBREW, "byClipping", "left"),
  "text-clipped-paragraphs": rows(`${DAWN}\nand at dusk`, "byClipping", "right", [120, 40]),
  "text-clipped-last": rows(HARBOUR, "byClipping", "natural"),
  "text-clipped-last-center": rows(HARBOUR, "byClipping", "center"),
  "text-clipped-last-right": rows(HARBOUR, "byClipping", "right"),
  "text-clipped-last-rtl": rows(`${HEBREW} ${HEBREW}`, "byClipping", "natural", [100, 40]),
  "text-wrapped-last": rows(HARBOUR, "byWordWrapping", "natural"),
  "text-wrapped-last-right": rows(HARBOUR, "byWordWrapping", "right"),
  "text-wrapped-one-line": wide(DAWN, "byWordWrapping", "natural"),
  "text-wrapped-one-right": wide(DAWN, "byWordWrapping", "right"),
  "text-clipped-paragraph-right": paragraph("byClipping", "right"),
  "text-clipped-paragraph-rtl": paragraph("byClipping", "natural", HEBREW, [[`${PARAGRAPH}.baseWritingDirection`, "rightToLeft"]]),
  "text-clipped-container": contained("natural"),
  "text-clipped-container-right": contained("right"),
  "text-cut-paragraph": paragraph("byTruncatingTail", "right", HARBOUR, [[`${PARAGRAPH}.allowsDefaultTighteningForTruncation`, false]]),
  "text-cut-space": label(HARBOUR, [168, 20], [["UIKit.UILabel.lineBreakMode", "byTruncatingTail"], ["UIKit.UILabel.textAlignment", "right"], ["UIKit.UILabel.allowsDefaultTighteningForTruncation", false]]),
  "text-scaled-space": scaled(20, [184, 28], 1, HARBOUR),
  "text-cut-center": wide(DAWN, "byTruncatingTail", "center"),
  "text-cut-right": wide(DAWN, "byTruncatingTail", "right"),
  "text-fitted": fitted(font(24), [160, 28], 0.4),
  "text-fitted-system": fitted(system(34), [230, 41], 0.4),
  "text-fitted-cut": fitted(system(34), [160, 41], 0.7),
  "text-fitted-center": fitted(system(34), [160, 41], 0.7, DAWN, [["UIKit.UILabel.textAlignment", "center"]]),
  "text-scaled-system": scaled(34, [230, 41], 0.4),
  "text-scaled-cut": scaled(34, [160, 41], 0.7),
};
