type TextMap = { text: string; bytesAt: Uint32Array };
type Source = TextMap & { buffer: Buffer };
export function conversionForText(text: string): Uint32Array;
export function fileData(file: string): Source | null;
export function byteToPosition(data: Pick<TextMap, "bytesAt">, byte: number): number;
export function isIdentifierText(text: string): boolean;
export function rangeData(
  data: Source,
  query: { start: number; end: number; name?: string | null },
): {
  range: string;
  nameOffset: number;
  byteOffset: number;
};
export function clampPosition(position: number, length: number): number;
export function byteRange(
  data: TextMap,
  start: number,
  end: number,
): { start: number; end: number };
