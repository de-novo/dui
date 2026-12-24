// The lines of a Flutter text field: how many it is tall, how many it may grow to and how many
// its hint may take. A field that may grow without an end is given 0 lines at most.
//
// https://api.flutter.dev/flutter/material/TextField/maxLines.html
// https://api.flutter.dev/flutter/material/TextField/minLines.html
// https://api.flutter.dev/flutter/material/InputDecoration/hintMaxLines.html
const ANY = 0;

const isLines = (value) => value == null || (Number.isInteger(value) && value > 0);

export const fieldLinesActions = {
  /** Reads the three arguments together, from whichever of them the app gives. */
  fieldLines(found, _value, { given }) {
    const { maxLines, minLines, hintMaxLines } = given;
    if (![maxLines, minLines, hintMaxLines].every(isLines)) return false;
    // The app that writes `maxLines: null` lets the field grow; without the argument it is one line.
    const most = maxLines === null ? ANY : (maxLines ?? 1);
    const numbers = {
      lines: minLines ?? Math.max(most, 1),
      "most-lines": most,
      "hint-lines": hintMaxLines ?? most,
    };
    for (const [name, lines] of Object.entries(numbers)) if (lines !== 1) found.numbers[name] = lines;
  },
};
