// The panel that explains a word (UIReferenceLibraryViewController), as iOS shows it while no
// dictionary is loaded: which ones are depends on the device.
import { sheetHeader, wide, words } from "./sheets.mjs";

const ID = "dictionary-panel";
/// The lines in the middle of the sheet, from its top.
const LINES = [["nothing", "No Content Found", 347.3, { fontWeight: 600, color: "$sheetInk" }], ["search", "Search Web", 389, { color: "$tint" }], ["manage", "Manage Dictionaries", 437, { color: "$tint" }]];

export function dictionarySheet(facts) {
  const { height } = facts.frame(ID);
  return {
    source: "dictionarySheet",
    open: [{ what: "What the dictionaries of the device say about the word: the simulated iPhone has none, and no API gives their text" }],
    root: {
      name: "panel",
      source: "measured",
      style: { ...wide(height), background: facts.color("dictionarySheet", ID, "sheet") },
      parts: [
        sheetHeader(facts, ID, "dictionary", { slot: "title" }),
        ...LINES.map(([name, text, top, style]) => ({ name, text, source: "measured", style: { ...words(style), position: "absolute", left: 0, right: 0, top, justifyContent: "center" } })),
      ],
    },
  };
}
