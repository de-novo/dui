// Where the pictures of the sheets and the alerts of iOS are read (ios-panels-host/Sheets.swift), in
// points from the corner of each. A sheet covers the screen, which iOS dims behind it, so its case is
// the whole screen, without the status bar of the device.
const SCREEN = { x: 0, y: 0, width: 402, height: 874 };
const PLAIN = { light: "#ffffff", dark: "#000000" };
const WHITE = { light: "#ffffff", dark: "#ffffff" };
const sheet = (more) => ({ kind: "bottom-sheet", frame: SCREEN, statusBar: 62, page: PLAIN, ...more, points: { scrim: [201, 100], ...more.points } });

/// What the application puts on its sheets: a block near the corner of a UIView, and one in the middle
/// of a page of SwiftUI, which stands on a white page of its own in both schemes.
const CORNER = { slots: { content: [{ at: [40, 60], block: { color: "#000000", width: 20, height: 20 } }] } };
const MIDDLE = { page: WHITE, slots: { content: [{ block: { color: "#000000", width: 120, height: 80 } }] } };
const BLUE = "#3366ff";
const numbers = (given) => ({ numbers: given });

const SHEETS = {
  "sheet-large": sheet({ ...CORNER, ...numbers({ full: 1 }), points: { sheet: [201, 300] } }),
  "sheet-large-grabber": sheet({ ...CORNER, ...numbers({ full: 1, grabber: 1 }), marks: { grabber: [170, 64, 62, 12] } }),
  "sheet-medium": sheet({ ...CORNER, ...numbers({ full: 1, fraction: 0.56 }), points: { sheet: [201, 640], "rim.0": [201, 865.83], "rim.1": [201, 865.5], "rim.2": [201, 865.17] } }),
  "sheet-height": sheet({ ...CORNER, ...numbers({ full: 1, height: 300 }) }),
  "sheet-fraction": sheet({ ...CORNER, ...numbers({ full: 1, fraction: 0.25 }) }),
  "sheet-grabber": sheet({ ...CORNER, ...numbers({ full: 1, fraction: 0.56, grabber: 1 }), marks: { grabber: [170, 417, 62, 11] } }),
  "sheet-filled": sheet({ ...numbers({ full: 1, fraction: 0.56, grabber: 1 }), slots: { background: [{ cover: BLUE }], ...CORNER.slots }, marks: { grabber: [170, 417, 62, 11] } }),
  "sheet-corner": sheet({ ...numbers({ full: 1, fraction: 0.56, corner: 10 }), slots: { background: [{ cover: BLUE }], ...CORNER.slots } }),
  "sheet-undimmed": sheet({ ...CORNER, ...numbers({ full: 1, fraction: 0.56, undimmed: 1 }), points: { sheet: [201, 640] } }),
  "sheet-swiftui": sheet({ ...MIDDLE, points: { sheet: [201, 300] } }),
  "sheet-swiftui-medium": sheet({ ...MIDDLE, ...numbers({ fraction: 0.56 }), points: { sheet: [201, 800] } }),
  "sheet-swiftui-fraction": sheet({ ...MIDDLE, ...numbers({ fraction: 0.25 }) }),
  "sheet-swiftui-height": sheet({ ...MIDDLE, ...numbers({ height: 300 }) }),
};

/// An alert stands in the middle of the screen. Its picture also holds the shadow around it.
const alert = (height, actions, more = {}) => ({
  kind: "alert-dialog", frame: { x: 41, y: 451 - height / 2, width: 320, height }, margin: 40, page: PLAIN,
  slots: { title: ["Title"], text: ["Message"], actions: actions.map(([label, variant, state]) => ({ kind: "dialog-action", ...(variant ? { variant } : {}), ...(state ? { state: [state] } : {}), slots: { label: [label] } })) },
  ...more,
});
const PAIR = [["Cancel", "cancel"], ["OK"]];

const ALERTS = {
  alert: alert(152, PAIR, {
    points: { surface: [160, 10], button: [30, 112], "rim.0": [160, 0.17], "rim.1": [160, 0.5], "rim.2": [160, 0.83] },
    words: { title: [28, 20, 60, 22], message: [28, 48, 80, 22], cancel: [56, 100, 60, 24] },
  }),
  "alert-destructive": alert(152, [["Cancel", "cancel"], ["Delete", "destructive"]], { words: { delete: [205, 100, 60, 24] } }),
  "alert-preferred": alert(152, [["Cancel", "cancel"], ["OK", "preferred"]], { points: { preferred: [180, 112] }, words: { ok: [216, 100, 40, 24] } }),
  "alert-many": alert(264, [["One"], ["Two"], ["Delete", "destructive"]]),
};

export const SHEET_PLACES = { ...SHEETS, ...ALERTS };
