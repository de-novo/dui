import assert from 'node:assert/strict';
import test from 'node:test';
import { imageDimensions } from './images/image-headers.mjs';

function png(width, height, chunks = []) {
  const chunk = (kind, data) => {
    const head = Buffer.alloc(8);
    head.writeUInt32BE(data.length, 0);
    head.write(kind, 4, 'latin1');
    return Buffer.concat([head, data, Buffer.alloc(4)]);
  };
  const header = Buffer.alloc(13);
  header.writeUInt32BE(width, 0);
  header.writeUInt32BE(height, 4);
  return Buffer.concat([Buffer.from('\x89PNG\r\n\x1a\n', 'latin1'), chunk('IHDR', header),
    ...chunks.map(([kind, data]) => chunk(kind, data))]);
}
// One little-endian Exif directory that holds only the orientation.
function exif(orientation) {
  const bytes = Buffer.alloc(26);
  bytes.write('II*\0', 0, 'latin1');
  bytes.writeUInt32LE(8, 4);
  bytes.writeUInt16LE(1, 8);
  bytes.writeUInt16LE(0x0112, 10);
  bytes.writeUInt16LE(3, 12);
  bytes.writeUInt32LE(1, 14);
  bytes.writeUInt16LE(orientation, 18);
  return bytes;
}

test('stored dimensions come from the header, with or without a declared type', () => {
  assert.deepEqual(imageDimensions(png(30, 20), 'image/png'), { width: 30, height: 20 });
  assert.deepEqual(imageDimensions(png(30, 20), undefined), { width: 30, height: 20 });
  assert.deepEqual(imageDimensions(Buffer.from('GIF89a\x1e\0\x14\0', 'latin1'), 'image/gif'), { width: 30, height: 20 });
  assert.equal(imageDimensions(Buffer.from('not an image'), undefined), null);
  assert.equal(imageDimensions(Buffer.alloc(0), 'image/png'), null);
});

test('an orientation before the picture data turns the shown size', () => {
  assert.deepEqual(imageDimensions(png(30, 20, [['eXIf', exif(6)], ['IDAT', Buffer.alloc(1)]]), 'image/png'),
    { width: 20, height: 30, orientation: 6 });
  assert.deepEqual(imageDimensions(png(30, 20, [['IDAT', Buffer.alloc(1)], ['eXIf', exif(6)]]), 'image/png'),
    { width: 30, height: 20 });
});

test('an SVG without absolute lengths falls back to its view box', () => {
  assert.deepEqual(imageDimensions(Buffer.from('<svg width="24px" height="16"></svg>'), 'image/svg+xml'),
    { width: 24, height: 16 });
  assert.deepEqual(imageDimensions(Buffer.from('<svg width="100%" viewBox="0 0 48 32"></svg>'), 'image/svg+xml'),
    { width: 48, height: 32 });
});

test('SVG dimensions are attributes of the root element, not text that ends or looks like them', () => {
  const size = (source) => imageDimensions(Buffer.from(source), 'image/svg+xml');
  assert.deepEqual(size('<svg stroke-width="2" width="24" height="24"></svg>'), { width: 24, height: 24 });
  assert.deepEqual(size('<svg data-height="9" stroke-width="2" viewBox="0 0 48 32"></svg>'), { width: 48, height: 32 });
  assert.deepEqual(size('<svg aria-label="a > b, width=\'7\'" width=\'24\' height = "16"/>'), { width: 24, height: 16 });
  assert.deepEqual(size('<?xml version="1.0"?>\n<!DOCTYPE svg PUBLIC "-//W3C//DTD SVG 1.1//EN" "svg11.dtd" [<!ENTITY a "b>c">]>\n'
    + '<!-- <svg width="1" height="1"> -->\n<svg:svg xmlns:svg="http://www.w3.org/2000/svg" width="24" height="16"/>'),
  { width: 24, height: 16 });
  // Only the root element decides: an inner drawing has its own size.
  assert.equal(size('<svg><svg width="10" height="10"/></svg>'), null);
  assert.equal(size('<html><svg width="10" height="10"></svg></html>'), null);
});
