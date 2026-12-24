// Space-separated token lists, as HTML attributes hold them.
const asciiWhitespace = /[\t\n\f\r ]+/;

export function asciiLowercase(text) {
  return text.replace(/[A-Z]/g, (letter) => letter.toLowerCase());
}
export function spaceSeparatedTokens(text) {
  return text.split(asciiWhitespace).filter(Boolean);
}
