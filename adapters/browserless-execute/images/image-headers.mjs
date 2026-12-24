// Image dimensions and orientation read from the encoded bytes.

function pngImageDimensions(bytes) {
  if (bytes.length < 24 || bytes[0] !== 0x89 || bytes[1] !== 0x50) return null;
  return { width: bytes.readUInt32BE(16), height: bytes.readUInt32BE(20) };
}
function gifImageDimensions(bytes) {
  if (bytes.length < 10 || bytes.toString('ascii', 0, 3) !== 'GIF') return null;
  return { width: bytes.readUInt16LE(6), height: bytes.readUInt16LE(8) };
}
function jpegImageDimensions(bytes) {
  if (bytes.length < 4 || bytes[0] !== 0xff || bytes[1] !== 0xd8) return null;
  let offset = 2;
  while (offset + 9 < bytes.length) {
    if (bytes[offset] !== 0xff) {
      offset += 1;
      continue;
    }
    const marker = bytes[offset + 1];
    const length = bytes.readUInt16BE(offset + 2);
    if (marker >= 0xc0 && marker <= 0xcf && ![0xc4, 0xc8, 0xcc].includes(marker)) {
      return { width: bytes.readUInt16BE(offset + 7), height: bytes.readUInt16BE(offset + 5) };
    }
    offset += 2 + Math.max(2, length);
  }
  return null;
}
// What XML allows before the root element: a declaration, comments and a document type.
const SVG_PROLOG = /(?:\s+|<\?[\s\S]*?\?>|<!--[\s\S]*?-->|<!DOCTYPE(?:"[^"]*"|'[^']*'|\[(?:"[^"]*"|'[^']*'|[^"'\]])*\]|[^"'>[])*>)*/y;
const SVG_ROOT = /<(?:[\w.-]+:)?svg(?=[\s/>])/y;
const XML_ATTRIBUTE = /\s+([^\s=/>"'<]+)\s*=\s*(?:"([^"]*)"|'([^']*)')/y;
function svgRootAttributes(text) {
  const read = (pattern, at) => {
    pattern.lastIndex = at;
    return pattern.exec(text);
  };
  const root = read(SVG_ROOT, read(SVG_PROLOG, 0)[0].length);
  if (!root) return null;
  const attributes = new Map();
  let at = SVG_ROOT.lastIndex;
  for (let match = read(XML_ATTRIBUTE, at); match; match = read(XML_ATTRIBUTE, at)) {
    attributes.set(match[1], match[2] ?? match[3]);
    at = XML_ATTRIBUTE.lastIndex;
  }
  return attributes;
}
function svgImageDimensions(bytes) {
  const attributes = svgRootAttributes(bytes.toString('utf8', 0, Math.min(bytes.length, 65536)));
  if (!attributes) return null;
  const length = (value) => {
    const match = /^\s*([0-9]+(?:\.[0-9]+)?)\s*(?:px)?\s*$/i.exec(String(value ?? ''));
    return match ? Number(match[1]) : null;
  };
  const width = length(attributes.get('width'));
  const height = length(attributes.get('height'));
  if (width && height) return { width, height };
  const viewBox = attributes.get('viewBox')?.trim().split(/[\s,]+/).map(Number);
  if (viewBox?.length === 4 && viewBox.every(Number.isFinite) && viewBox[2] > 0 && viewBox[3] > 0) {
    return { width: viewBox[2], height: viewBox[3] };
  }
  return null;
}
function webpImageDimensions(bytes) {
  if (bytes.length < 20 || bytes.toString('ascii', 0, 4) !== 'RIFF' || bytes.toString('ascii', 8, 12) !== 'WEBP') return null;
  const end = Math.min(bytes.length, 8 + bytes.readUInt32LE(4));
  let offset = 12;
  let bitstreamDimensions = null;
  while (offset + 8 <= end) {
    const chunk = bytes.toString('ascii', offset, offset + 4);
    const size = bytes.readUInt32LE(offset + 4);
    const payload = offset + 8;
    if (payload + size > end) return null;
    if (chunk === 'VP8X' && size >= 10) {
      const width = (bytes[payload + 4] | (bytes[payload + 5] << 8) | (bytes[payload + 6] << 16)) + 1;
      const height = (bytes[payload + 7] | (bytes[payload + 8] << 8) | (bytes[payload + 9] << 16)) + 1;
      return width > 0 && height > 0 ? { width, height } : null;
    }
    if (!bitstreamDimensions && chunk === 'VP8L' && size >= 5 && bytes[payload] === 0x2f) {
      const bits = bytes.readUInt32LE(payload + 1);
      bitstreamDimensions = { width: (bits & 0x3fff) + 1, height: ((bits >>> 14) & 0x3fff) + 1 };
    }
    if (!bitstreamDimensions && chunk === 'VP8 ' && size >= 10 &&
      bytes[payload + 3] === 0x9d && bytes[payload + 4] === 0x01 && bytes[payload + 5] === 0x2a) {
      bitstreamDimensions = {
        width: bytes.readUInt16LE(payload + 6) & 0x3fff,
        height: bytes.readUInt16LE(payload + 8) & 0x3fff,
      };
    }
    offset = payload + size + (size % 2);
  }
  return bitstreamDimensions && bitstreamDimensions.width > 0 && bitstreamDimensions.height > 0 ? bitstreamDimensions : null;
}
// The orientation in the first directory of an Exif block (Exif 2.3 §4.6.4), 1 when upright.
function exifOrientation(exif) {
  if (exif.length < 8) return 1;
  const little = exif.toString('latin1', 0, 4) === 'II*\0';
  if (!little && exif.toString('latin1', 0, 4) !== 'MM\0*') return 1;
  const short = (at) => little ? exif.readUInt16LE(at) : exif.readUInt16BE(at);
  const long = (at) => little ? exif.readUInt32LE(at) : exif.readUInt32BE(at);
  const directory = long(4);
  if (directory + 2 > exif.length) return 1;
  for (let index = 0; index < short(directory); index += 1) {
    const entry = directory + 2 + index * 12;
    if (entry + 12 > exif.length) return 1;
    if (short(entry) !== 0x0112) continue;
    const value = short(entry + 8);
    return short(entry + 2) === 3 && long(entry + 4) === 1 && value >= 1 && value <= 8 ? value : 1;
  }
  return 1;
}
function jpegOrientation(bytes) {
  let at = 2;
  while (at + 4 <= bytes.length && bytes[at] === 0xff) {
    // A marker may have any number of fill bytes before it.
    if (bytes[at + 1] === 0xff) {
      at += 1;
      continue;
    }
    const end = at + 2 + bytes.readUInt16BE(at + 2);
    if (bytes[at + 1] === 0xda || end > bytes.length) return 1;
    if (bytes[at + 1] === 0xe1 && bytes.toString('latin1', at + 4, at + 10) === 'Exif\0\0') {
      return exifOrientation(bytes.subarray(at + 10, end));
    }
    at = end;
  }
  return 1;
}
// The Exif block of a PNG image is known before its picture data (PNG 3 §11.3.4.5).
function pngOrientation(bytes) {
  let at = 8;
  while (at + 8 <= bytes.length) {
    const end = at + 8 + bytes.readUInt32BE(at);
    const kind = bytes.toString('latin1', at + 4, at + 8);
    if (kind === 'IDAT' || end > bytes.length) return 1;
    if (kind === 'eXIf') return exifOrientation(bytes.subarray(at + 8, end));
    at = end + 4;
  }
  return 1;
}
// The size an image is shown at. Orientations 5 to 8 turn it by a quarter.
function shownDimensions(stored, orientation) {
  if (!stored || orientation === 1) return stored;
  return orientation < 5
    ? { ...stored, orientation }
    : { width: stored.height, height: stored.width, orientation };
}
// The first bytes of the raster formats that browsers draw (MIME Sniffing §6.1, and the box
// `ftyp` that starts AVIF).
const RASTER_SIGNATURES = [
  [[0, '\x89PNG\r\n\x1a\n']], [[0, 'GIF87a']], [[0, 'GIF89a']], [[0, '\xff\xd8\xff']],
  [[0, 'RIFF'], [8, 'WEBPVP']], [[0, 'BM']], [[0, '\0\0\x01\0']], [[0, '\0\0\x02\0']], [[4, 'ftyp']],
];
/** Whether no browser can decode `bytes`: neither their type nor their start is an image's. */
export function isNoImage(bytes, type) {
  if (!bytes.length) return true;
  if (!type || type.toLowerCase().startsWith('image/')) return false;
  const start = bytes.toString('latin1', 0, 16);
  const matches = ([at, text]) => start.startsWith(text, at);
  return !RASTER_SIGNATURES.some((parts) => parts.every(matches));
}
export function imageDimensions(bytes, type) {
  if (!bytes?.length) return null;
  const png = () => shownDimensions(pngImageDimensions(bytes), pngOrientation(bytes));
  const jpeg = () => shownDimensions(jpegImageDimensions(bytes), jpegOrientation(bytes));
  if (type?.includes('png')) return png();
  if (type?.includes('gif')) return gifImageDimensions(bytes);
  if (type?.includes('jpeg') || type?.includes('jpg')) return jpeg();
  if (type?.includes('svg')) return svgImageDimensions(bytes);
  // Chrome ignores the Exif data of a WebP image.
  if (type?.includes('webp')) return webpImageDimensions(bytes);
  return png() ?? gifImageDimensions(bytes) ?? jpeg() ?? svgImageDimensions(bytes) ?? webpImageDimensions(bytes);
}
