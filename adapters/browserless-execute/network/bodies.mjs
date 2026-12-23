// Bodies made of the document's own FormData, Blob and URLSearchParams. Node knows only its own
// classes, and sends any other object as the text of its name.
import Blob from 'jsdom/lib/generated/idl/Blob.js';
import FormData from 'jsdom/lib/generated/idl/FormData.js';
import idlUtils from 'jsdom/lib/generated/idl/utils.js';

const BOUNDARY = '----dui-form-boundary';

const crlf = (text) => text.replace(/\r\n|\r|\n/g, '\r\n');
const quoted = (text) => text.replace(/\r/g, '%0D').replace(/\n/g, '%0A').replace(/"/g, '%22');

// A browser draws a random boundary. This one is fixed, and longer when an entry contains it.
function unusedBoundary(parts) {
  let boundary = BOUNDARY;
  while (parts.some((part) => part.includes(boundary))) boundary += '-';
  return boundary;
}

// The multipart/form-data encoding of HTML §4.10.21.8.
function encodeForm({ _entries: entries }) {
  const parts = entries.map(({ name, value }) => {
    const disposition = `Content-Disposition: form-data; name="${quoted(crlf(name))}"`;
    if (typeof value === 'string') return Buffer.from(`${disposition}\r\n\r\n${crlf(value)}\r\n`);
    const head = `${disposition}; filename="${quoted(value.name)}"\r\nContent-Type: ${value.type || 'application/octet-stream'}\r\n\r\n`;
    return Buffer.concat([Buffer.from(head), value._bytes, Buffer.from('\r\n')]);
  });
  const boundary = unusedBoundary(parts);
  return {
    bytes: Buffer.concat([
      ...parts.flatMap((part) => [Buffer.from(`--${boundary}\r\n`), part]), Buffer.from(`--${boundary}--\r\n`),
    ]),
    type: `multipart/form-data; boundary=${boundary}`,
  };
}

/** The bytes and the content type of an object of the document; undefined for any other body. */
export function documentBody(body) {
  if (body === null || typeof body !== 'object') return undefined;
  if (FormData.is(body)) return encodeForm(idlUtils.implForWrapper(body));
  if (Blob.is(body)) {
    const { _bytes: bytes, type } = idlUtils.implForWrapper(body);
    return { bytes, type };
  }
  if (Object.prototype.toString.call(body) === '[object URLSearchParams]') {
    return { bytes: Buffer.from(String(body)), type: 'application/x-www-form-urlencoded;charset=UTF-8' };
  }
  return undefined;
}
