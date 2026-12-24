// The mark of the button that pastes: a sheet with a folded corner in front of a filled card. It is
// drawn from boxes, circles and lines at the places that the picture gives, in pixels of the picture
// (three for a point). No symbol of the system is copied.
const LINE = 3.55;
/// The card and the sheet in front of it, by their edges. The sheet covers the lower left of the card.
const CARD = { left: 9.4, top: 0, right: 40.1, bottom: 39.5, bend: 5 };
const SHEET = { left: 0, top: 10, right: 30.65, bottom: 49.45, bend: 5 };
/// The slot at the top of the card.
const SLOT = { left: 19.4, top: 4.1, right: 30, bottom: 7, bend: 1.45 };
/// The folded corner: where the edge of the sheet leaves its top and meets its side, the line that
/// folds it, and the hollow triangle in it.
const FOLD = { from: 14.5, to: 28, left: 12.45, bottom: 28.35, bend: 3 };
const HOLLOW = { left: 15.75, top: 14, right: 26.4, bottom: 25.1 };
/// The light between the sheet and the card.
const SEAM = 0.25;

const arc = (bend, way, x, y) => `A${bend} ${bend} 0 0 ${way} ${x} ${y}`;

/// What shows of the card, around the sheet.
function card() {
  const { left, top, right, bottom, bend } = CARD;
  const [under, beside] = [SHEET.top - SEAM, SHEET.right + SEAM];
  const outer = `M${left} ${under}V${top + bend}${arc(bend, 1, left + bend, top)}H${right - bend}${arc(bend, 1, right, top + bend)}V${bottom - bend}${arc(bend, 1, right - bend, bottom)}`;
  return `${outer}H${beside}V${FOLD.to}L${FOLD.from + SEAM} ${under}Z`;
}

/// The slot, drawn the other way around, as every hole is.
function slot() {
  const { left, top, right, bottom, bend } = SLOT;
  return `M${left + bend} ${top}${arc(bend, 0, left + bend, bottom)}H${right - bend}${arc(bend, 0, right - bend, top)}Z`;
}

/// The sheet without the corner that is folded over.
function sheet() {
  const { left, top, right, bottom, bend } = SHEET;
  return `M${left + bend} ${top}H${FOLD.from}L${right} ${FOLD.to}V${bottom - bend}${arc(bend, 1, right - bend, bottom)}H${left + bend}${arc(bend, 1, left, bottom - bend)}V${top + bend}${arc(bend, 1, left + bend, top)}Z`;
}

/// What the sheet leaves open inside its line, around the folded corner.
function inside() {
  const [left, top, right, bottom, bend] = [SHEET.left + LINE, SHEET.top + LINE, SHEET.right - LINE, SHEET.bottom - LINE, SHEET.bend - LINE];
  const outer = `M${left + bend} ${top}${arc(bend, 0, left, top + bend)}V${bottom - bend}${arc(bend, 0, left + bend, bottom)}H${right - bend}${arc(bend, 0, right, bottom - bend)}`;
  return `${outer}V${FOLD.bottom}H${FOLD.left + FOLD.bend}${arc(FOLD.bend, 1, FOLD.left, FOLD.bottom - FOLD.bend)}V${top}Z`;
}

const hollow = () => `M${HOLLOW.left} ${HOLLOW.top}V${HOLLOW.bottom}H${HOLLOW.right}Z`;

/// The card is as wide as the mark reaches, and the sheet as high.
export const pasteMark = () => ({ viewBox: `0 0 ${CARD.right} ${SHEET.bottom}`, d: [card(), slot(), sheet(), inside(), hollow()].join(""), source: "drawn" });
