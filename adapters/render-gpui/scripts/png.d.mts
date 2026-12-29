import type { Picture } from "./pixels.mts";

export function readPng(file: string): Picture & { channels: 3 | 4; pixels: Buffer };
