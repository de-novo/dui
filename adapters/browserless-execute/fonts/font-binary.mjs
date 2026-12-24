// Structural parsing of SFNT, WOFF and WOFF2 font bytes.
import { brotliDecompressSync, inflateSync } from 'node:zlib';

// Standard CSS Font Loading API (FontFace / document.fonts FontFaceSet).
// The executor has no live network and no platform font catalog. URL-backed
// loads consume only the deterministic remote-resource input for this execution;
// buffer-backed loads parse the bytes the caller supplied. A face can therefore
// remain pending (input for a later execution round) or fail, but it never
// reports loaded before its bytes were actually read and structurally parsed.
const FONT_FACE_MAX_BYTES = 4 * 1024 * 1024;

function u16be(bytes, offset) {
  return offset + 2 <= bytes.length ? bytes.readUInt16BE(offset) : null;
}
function u32be(bytes, offset) {
  return offset + 4 <= bytes.length ? bytes.readUInt32BE(offset) : null;
}
function validateFontTables(tags, table) {
  for (const tag of ['cmap', 'head', 'hhea', 'hmtx', 'maxp']) {
    if (!tags.has(tag)) return `required font table ${tag} is missing`;
  }
  const head = table('head');
  const hhea = table('hhea');
  const hmtx = table('hmtx');
  const maxp = table('maxp');
  const cmap = table('cmap');
  if (!head || head.length < 54 || !u16be(head, 18)) return 'the font head table is missing, truncated, or has a zero unitsPerEm';
  if (!hhea || hhea.length < 36) return 'the font hhea table is missing or truncated';
  if (!maxp || maxp.length < 6) return 'the font maxp table is missing or truncated';
  if (!hmtx) return 'the font hmtx table is missing';
  const glyphCount = u16be(maxp, 4) ?? 0;
  const metricCount = u16be(hhea, 34) ?? 0;
  if (!metricCount || metricCount > glyphCount) return 'the font horizontal metric count is inconsistent with its glyph count';
  if (hmtx.length < metricCount * 4 + Math.max(0, glyphCount - metricCount) * 2) {
    return 'the font hmtx table is truncated for its glyph metrics';
  }
  if (!cmap || cmap.length < 4) return 'the font cmap table is missing or truncated';
  const cmapCount = u16be(cmap, 2) ?? 0;
  if (!cmapCount || 4 + cmapCount * 8 > cmap.length) return 'the font cmap encoding directory is truncated';
  for (let index = 0; index < cmapCount; index += 1) {
    const offset = u32be(cmap, 4 + index * 8 + 4);
    if (!Number.isInteger(offset) || offset + 2 > cmap.length) return 'a font cmap subtable is outside the cmap table';
  }
  return null;
}
function parseSfntFont(bytes) {
  if (bytes.length < 12) return { ok: false, reason: 'font data is shorter than an sfnt offset table' };
  const flavor = bytes.subarray(0, 4).toString('latin1');
  if (flavor === 'ttcf') return { ok: false, reason: 'font collections are unsupported by the bounded executor' };
  const flavorNumber = u32be(bytes, 0);
  const kind = flavorNumber === 0x00010000 || flavor === 'true' || flavor === 'typ1'
    ? 'truetype'
    : flavor === 'OTTO' ? 'opentype' : null;
  if (!kind) return { ok: false, reason: 'font data has no supported sfnt, WOFF, or WOFF2 signature' };
  const count = u16be(bytes, 4) ?? 0;
  if (!count || 12 + count * 16 > bytes.length) return { ok: false, reason: 'the sfnt table directory is truncated' };
  const tags = new Set();
  const ranges = new Map();
  for (let index = 0; index < count; index += 1) {
    const at = 12 + index * 16;
    const tag = bytes.subarray(at, at + 4).toString('latin1');
    const offset = u32be(bytes, at + 8);
    const length = u32be(bytes, at + 12);
    if (!Number.isInteger(offset) || !Number.isInteger(length) || offset > bytes.length || length > bytes.length - offset) {
      return { ok: false, reason: `font table ${tag} lies outside the file` };
    }
    if (tags.has(tag)) return { ok: false, reason: `font table ${tag} is duplicated` };
    tags.add(tag);
    ranges.set(tag, [offset, length]);
  }
  const reason = validateFontTables(tags, (tag) => {
    const range = ranges.get(tag);
    return range ? bytes.subarray(range[0], range[0] + range[1]) : null;
  });
  return reason ? { ok: false, reason } : { ok: true, format: kind };
}
function parseWoffFont(bytes) {
  if (bytes.length < 44 || bytes.subarray(0, 4).toString('latin1') !== 'wOFF') return null;
  if (u32be(bytes, 8) !== bytes.length) return { ok: false, reason: 'the WOFF length field does not match the byte length' };
  const flavorNumber = u32be(bytes, 4);
  const flavor = bytes.subarray(4, 8).toString('latin1');
  const format = flavorNumber === 0x00010000 || flavor === 'true' || flavor === 'typ1'
    ? 'truetype'
    : flavor === 'OTTO' ? 'opentype' : null;
  if (!format) return { ok: false, reason: 'the WOFF sfnt flavor is unsupported' };
  const count = u16be(bytes, 12) ?? 0;
  if (!count || 44 + count * 20 > bytes.length) return { ok: false, reason: 'the WOFF table directory is truncated' };
  const tags = new Set();
  const tables = new Map();
  let decodedTotal = 0;
  for (let index = 0; index < count; index += 1) {
    const at = 44 + index * 20;
    const tag = bytes.subarray(at, at + 4).toString('latin1');
    const offset = u32be(bytes, at + 4);
    const compressedLength = u32be(bytes, at + 8);
    const originalLength = u32be(bytes, at + 12);
    if (!Number.isInteger(offset) || !Number.isInteger(compressedLength) || !Number.isInteger(originalLength)
      || compressedLength > originalLength || originalLength > 8 * 1024 * 1024
      || offset > bytes.length || compressedLength > bytes.length - offset) {
      return { ok: false, reason: `WOFF table ${tag} has inconsistent bounds` };
    }
    if (tags.has(tag)) return { ok: false, reason: `WOFF table ${tag} is duplicated` };
    decodedTotal += originalLength;
    if (decodedTotal > 16 * 1024 * 1024) return { ok: false, reason: 'the decoded WOFF table data exceeds the executor bound' };
    let table = bytes.subarray(offset, offset + compressedLength);
    if (compressedLength < originalLength) {
      try {
        table = inflateSync(table);
      } catch {
        return { ok: false, reason: `WOFF table ${tag} does not decompress` };
      }
    }
    if (table.length !== originalLength) return { ok: false, reason: `WOFF table ${tag} decoded to the wrong length` };
    tags.add(tag);
    tables.set(tag, table);
  }
  const reason = validateFontTables(tags, (tag) => tables.get(tag) ?? null);
  return reason ? { ok: false, reason } : { ok: true, format: 'woff' };
}
function readWoff2Base128(bytes, position) {
  let value = 0;
  for (let index = 0; index < 5; index += 1) {
    if (position.index >= bytes.length) return null;
    const byte = bytes[position.index++];
    if ((index === 0 && byte === 0x80) || (value & 0xfe000000) !== 0) return null;
    value = (value << 7) | (byte & 0x7f);
    if ((byte & 0x80) === 0) return value;
  }
  return null;
}
const WOFF2_TAGS = [
  'cmap', 'head', 'hhea', 'hmtx', 'maxp', 'name', 'OS/2', 'post', 'cvt ', 'fpgm',
  'glyf', 'loca', 'prep', 'CFF ', 'VORG', 'EBDT', 'EBLC', 'gasp', 'hdmx', 'kern',
  'LTSH', 'PCLT', 'VDMX', 'vhea', 'vmtx', 'BASE', 'GDEF', 'GPOS', 'GSUB', 'EBSC',
  'JSTF', 'MATH', 'CBDT', 'CBLC', 'COLR', 'CPAL', 'SVG ', 'sbix', 'acnt', 'avar',
  'bdat', 'bloc', 'bsln', 'cvar', 'fdsc', 'feat', 'fmtx', 'fvar', 'gvar', 'hsty',
  'just', 'lcar', 'mort', 'morx', 'opbd', 'prop', 'trak', 'Zapf', 'Silf', 'Glat',
  'Gloc', 'Feat', 'Sill',
];
function parseWoff2Font(bytes) {
  if (bytes.length < 48 || bytes.subarray(0, 4).toString('latin1') !== 'wOF2') return null;
  if (bytes.subarray(4, 8).toString('latin1') === 'ttcf' || u32be(bytes, 8) !== bytes.length) {
    return { ok: false, reason: 'the WOFF2 header is a collection or has the wrong length' };
  }
  const count = u16be(bytes, 12) ?? 0;
  const compressedLength = u32be(bytes, 20) ?? 0;
  if (!count || count > 256) return { ok: false, reason: 'the WOFF2 table count is invalid' };
  const position = { index: 48 };
  const presence = new Set();
  const ranges = new Map();
  let outputLength = 0;
  for (let index = 0; index < count; index += 1) {
    if (position.index >= bytes.length) return { ok: false, reason: 'the WOFF2 table directory is truncated' };
    const flag = bytes[position.index++];
    const tagIndex = flag & 0x3f;
    const transform = flag >> 6;
    let tag = WOFF2_TAGS[tagIndex];
    if (tagIndex === 0x3f) {
      if (position.index + 4 > bytes.length) return { ok: false, reason: 'a custom WOFF2 table tag is truncated' };
      tag = bytes.subarray(position.index, position.index + 4).toString('latin1');
      position.index += 4;
    }
    if (!tag) return { ok: false, reason: 'the WOFF2 table directory uses an unknown tag index' };
    const original = readWoff2Base128(bytes, position);
    if (original === null) return { ok: false, reason: 'a WOFF2 table length is invalid' };
    const transformed = (tag === 'glyf' || tag === 'loca') ? transform === 0 : tag === 'hmtx' ? transform === 1 : transform !== 0;
    const stored = transformed ? readWoff2Base128(bytes, position) : original;
    if (stored === null) return { ok: false, reason: 'a transformed WOFF2 table length is invalid' };
    const end = outputLength + stored;
    if (end > 8 * 1024 * 1024 || presence.has(tag)) return { ok: false, reason: 'the WOFF2 table data exceeds bounds or is duplicated' };
    presence.add(tag);
    if (!transformed) ranges.set(tag, [outputLength, end]);
    outputLength = end;
  }
  if (position.index + compressedLength > bytes.length) return { ok: false, reason: 'the WOFF2 compressed data is truncated' };
  let block;
  try {
    block = brotliDecompressSync(bytes.subarray(position.index, position.index + compressedLength));
  } catch {
    return { ok: false, reason: 'the WOFF2 compressed data does not decompress' };
  }
  if (block.length !== outputLength) return { ok: false, reason: 'the WOFF2 decoded table data has the wrong length' };
  const raw = (tag) => {
    const range = ranges.get(tag);
    return range ? block.subarray(range[0], range[1]) : null;
  };
  for (const tag of ['cmap', 'head', 'hhea', 'hmtx', 'maxp']) {
    if (!presence.has(tag)) return { ok: false, reason: `required font table ${tag} is missing` };
  }
  const transformedHmtx = presence.has('hmtx') && !ranges.has('hmtx');
  if (!transformedHmtx) {
    const reason = validateFontTables(presence, raw);
    if (reason) return { ok: false, reason };
  } else {
    const partial = new Set([...presence].filter((tag) => tag !== 'hmtx'));
    const head = raw('head');
    const hhea = raw('hhea');
    const maxp = raw('maxp');
    const cmap = raw('cmap');
    if (!head || head.length < 54 || !u16be(head, 18) || !hhea || hhea.length < 36 || !maxp || maxp.length < 6 || !cmap || cmap.length < 4 || !partial.has('cmap')) {
      return { ok: false, reason: 'a required untransformed WOFF2 table is truncated' };
    }
  }
  return { ok: true, format: 'woff2' };
}
export function parseFontData(bytes) {
  if (!bytes?.length) return { ok: false, reason: 'font data is empty' };
  if (bytes.length > FONT_FACE_MAX_BYTES) return { ok: false, reason: `font data exceeds the ${FONT_FACE_MAX_BYTES}-byte executor bound` };
  const signature = bytes.subarray(0, 4).toString('latin1');
  if (signature === 'wOFF') return parseWoffFont(bytes);
  if (signature === 'wOF2') return parseWoff2Font(bytes);
  return parseSfntFont(bytes);
}
export function fontFormatHintAccepted(parsed, hint) {
  if (!hint) return true;
  const normalized = hint.toLowerCase();
  if (normalized === 'truetype' || normalized === 'opentype') return parsed.format === normalized;
  if (normalized === 'woff' || normalized === 'woff2') return parsed.format === normalized;
  return false;
}
export function fontTechSupported(values) {
  if (!values?.length) return true;
  const unsupported = new Set(['incremental', 'features-graphite']);
  return values.every((value) => !unsupported.has(value.toLowerCase()));
}
