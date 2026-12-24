// The received bytes of an XMLHttpRequest as the page asks for them (XMLHttpRequest §3.7).
// @ts-expect-error The package ships no types.
import { MIMEType } from "whatwg-mimetype";
import { window } from "../host/sandbox.mjs";

type Mime = {
  essence: string;
  parameters: Map<string, string>;
  isXML(): boolean;
  isHTML(): boolean;
};

const { ArrayBuffer, Blob, DOMParser, JSON: PageJson, Uint8Array } = window;

export const parseMime = (text: string | null | undefined): Mime | null =>
  text ? MIMEType.parse(text) : null;

/** The type of the body: what the page says it is, or the header. */
export function finalMime(header: string | null, override: string | null): Mime {
  const response = parseMime(header) ?? (parseMime("text/xml") as Mime);
  if (override === null) return response;
  const forced = parseMime(override) ?? (parseMime("application/octet-stream") as Mime);
  const charset = response.parameters.get("charset");
  if (charset && !forced.parameters.has("charset")) forced.parameters.set("charset", charset);
  return forced;
}

function decoder(label: string | undefined): TextDecoder | null {
  try {
    return label ? new TextDecoder(label) : null;
  } catch {
    return null;
  }
}

/** The decode algorithm of the Encoding standard: a byte order mark wins over the label. */
export function decodeText(bytes: Uint8Array, mime: Mime): string {
  const [first, second] = bytes;
  let marked: string | undefined;
  if (first === 0xef && second === 0xbb && bytes[2] === 0xbf) marked = "utf-8";
  else if (first === 0xfe && second === 0xff) marked = "utf-16be";
  else if (first === 0xff && second === 0xfe) marked = "utf-16le";
  const chosen = decoder(marked ?? mime.parameters.get("charset")) ?? new TextDecoder();
  return chosen.decode(bytes);
}

function parsedDocument(bytes: Uint8Array, mime: Mime): Document | null {
  if (!mime.isHTML() && !mime.isXML()) return null;
  const text = decodeText(bytes, mime);
  const parsed = new DOMParser().parseFromString(
    text,
    mime.isHTML() ? "text/html" : "application/xml",
  );
  return mime.isXML() && parsed.querySelector("parsererror") ? null : parsed;
}

function parsedJson(bytes: Uint8Array): unknown {
  try {
    return PageJson.parse(new TextDecoder().decode(bytes));
  } catch {
    return null;
  }
}

/** The response object for a type that is not text. Its class belongs to the realm of the page. */
export function responseObject(type: string, body: Uint8Array | null, mime: Mime): unknown {
  const bytes = body ?? new Uint8Array();
  // Copy the visible bytes alone: a file can be a short view of a larger buffer.
  if (type === "arraybuffer") {
    const copy = new Uint8Array(new ArrayBuffer(bytes.byteLength));
    copy.set(bytes);
    return copy.buffer;
  }
  if (type === "blob") return new Blob([new Uint8Array(bytes)], { type: String(mime) });
  if (body === null) return null;
  return type === "json" ? parsedJson(bytes) : parsedDocument(bytes, mime);
}
