// The toolbar that Flutter shows for a misspelled word: `suggestions`, the words that the spell
// checker of the device found, which the caller gives.
//
// https://api.flutter.dev/flutter/cupertino/CupertinoSpellCheckSuggestionsToolbar/buildButtonItems.html
// https://api.flutter.dev/flutter/material/SpellCheckSuggestionsToolbar/buildButtonItems.html
const isText = (value) => typeof value === "string";

export const spellingActions = {
  /** At most `most` of the suggestions. A toolbar says that there are `none`, or has a button to
   * `remove` the word after them. */
  spelling(found, value, { rule: { spelling: rule }, speaker }) {
    if (!Array.isArray(value) || !value.every(isText)) return false;
    const shown = value.slice(0, rule.most);
    if (!shown.length && rule.none) shown.push(speaker.say(rule.none));
    if (rule.remove) {
      found.numbers.delete = shown.length;
      shown.push(speaker.say(rule.remove).toUpperCase());
    }
    (found.slots.content ??= []).push(...shown);
  },
};
