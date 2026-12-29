// Node owns the two codecs. Rust supplies each compressed slice and its
// bounded destination, then checks the decoded tables and the format hint.
import { brotliDecompressSync, inflateSync } from "node:zlib";
import { putUnits, rules, fontCodecs as codec } from "../worker-rules.mts";

const decoder = new TextDecoder();
export function parseFontData(bytes: Uint8Array, hint = "") {
  const address = rules.dui_font_buffer(bytes.length);
  if (address) new Uint8Array(rules.memory.buffer, address, bytes.length).set(bytes);
  let result = rules.dui_font_decode(true, address ? bytes.length : -1);
  while (result === codec.INFLATE || result === codec.BROTLI) {
    const [start, end, size, destination] = new Uint32Array(
      rules.memory.buffer,
      rules.dui_font_indexes(),
      4,
    );
    const decode = result === codec.INFLATE ? inflateSync : brotliDecompressSync;
    let length = -1;
    try {
      const output = decode(bytes.subarray(start, end), { maxOutputLength: size + 1 });
      length = output.length;
      if (length === size) new Uint8Array(rules.memory.buffer, destination, size).set(output);
    } catch (error) {
      if ((error as NodeJS.ErrnoException).code === "ERR_BUFFER_TOO_LARGE") length = size + 1;
    }
    result = rules.dui_font_decode(false, length);
  }
  const text = decoder.decode(
    new Uint8Array(rules.memory.buffer, rules.dui_font_text(), Math.abs(result)),
  );
  if (result < 0) return { ok: false, reason: text } as const;
  putUnits(text + "\0" + hint);
  if (!rules.dui_font_hint())
    return { ok: false, reason: "the font data does not match its format hint" } as const;
  return { ok: true, format: text } as const;
}
