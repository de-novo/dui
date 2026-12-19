// <urange> parsing for the unicode-range font descriptor, implemented from CSS Syntax
// Level 3 and CSS Fonts instead of a CSS parser library: the library tokenizes without
// unicode ranges allowed and its <urange> grammar omits production forms that real input
// produces, such as the u <number-token> <number-token> form of U+2013-2014.
//
// CSS Syntax Level 3 defines <urange> as token patterns whose representations concatenate
// back into the source text and are then interpreted as U+hex[-hex] or wildcard text,
// with one to six hex digits and question marks in the first position and one to six hex
// digits in the range end. CSS Fonts validates the result: the end value must not exceed
// U+10FFFF and the start value must not exceed the end value.

function isCssHexDigit(char) {
  return char !== undefined && ((char >= '0' && char <= '9') || (char >= 'a' && char <= 'f') || (char >= 'A' && char <= 'F'));
}

export function urangeItemRange(item) {
  if (item.length < 3 || (item[0] !== 'u' && item[0] !== 'U') || item[1] !== '+') return null;
  const body = item.slice(2);
  let hexLength = 0;
  while (hexLength < body.length && isCssHexDigit(body[hexLength])) hexLength += 1;
  let wildcardLength = 0;
  while (hexLength + wildcardLength < body.length && body[hexLength + wildcardLength] === '?') wildcardLength += 1;
  const firstLength = hexLength + wildcardLength;
  if (firstLength === 0 || firstLength > 6) return null;
  let start;
  let end;
  if (wildcardLength > 0) {
    if (body.length !== firstLength) return null;
    const digits = body.slice(0, firstLength);
    start = parseInt(digits.replaceAll('?', '0'), 16);
    end = parseInt(digits.replaceAll('?', 'F'), 16);
  } else {
    start = parseInt(body.slice(0, hexLength), 16);
    let rest = body.slice(hexLength);
    if (rest.length === 0) {
      end = start;
    } else {
      if (!rest.startsWith('-')) return null;
      rest = rest.slice(1);
      let endLength = 0;
      while (endLength < rest.length && isCssHexDigit(rest[endLength])) endLength += 1;
      if (endLength === 0 || endLength > 6 || endLength !== rest.length) return null;
      end = parseInt(rest, 16);
    }
  }
  if (end > 0x10ffff || start > end) return null;
  return [start, end];
}

const cssWhitespaceEdge = /^[\t\n\f\r ]+|[\t\n\f\r ]+$/g;

export function parseUrangeList(input) {
  // <urange>#: a comma-separated list. Only CSS whitespace may surround each item; any
  // whitespace inside an item invalidates it because the production allows none between
  // its tokens.
  const source = String(input);
  const ranges = [];
  const serialized = [];
  for (const rawItem of source.split(',')) {
    const item = rawItem.replace(cssWhitespaceEdge, '');
    const range = item ? urangeItemRange(item) : null;
    if (!range) return null;
    ranges.push(range);
    serialized.push(item);
  }
  return { serialized: serialized.join(', '), ranges };
}
