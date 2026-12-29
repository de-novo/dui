// Use the existing host encoder so data URLs and SDK files retain identical bytes.
import { call } from "../../../adapters/native-map/rust.mts";
import { encodePng } from "../../../adapters/render-gpui/scripts/png.mjs";
const inputs: [string, number, number[]][] = call({ case_pictures: true });
export const pictures = Object.fromEntries(
  inputs.map(([name, side, bytes]) => [name, encodePng(side, side, Buffer.from(bytes))]),
);
