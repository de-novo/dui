type Json = Record<string, any>;

/**
 * The CSS box shadows of a model `elevation`, front to back as CSS lists them, or
 * `undefined` on the surface and between the published levels. This is the published
 * Material scale `adapters/render-gpui/src/shared/elevation.rs` draws:
 *
 * - the levels' heights are the Material 3 elevation tokens `md.sys.elevation.level0` to
 *   `level5`: 0, 1, 3, 6, 8 and 12 dp (m3.material.io/styles/elevation/tokens);
 * - each level's key and ambient shadows are Material Web's (`@material/web` 2.4.1,
 *   `elevation/internal/_elevation.scss`): the key shadow at 30% of its color, the ambient
 *   shadow at 15%.
 *
 * The function is serialized into the page, so it takes everything it needs as arguments.
 */
export function elevationCss(
  elevation: Json | undefined,
  spot: string,
  ambient: string,
): string | undefined {
  // Material's levels are in dp, which the model draws as CSS pixels.
  if (elevation?.kind !== "length" || !["px", "dp"].includes(elevation.unit)) return undefined;
  const levels = [0, 1, 3, 6, 8, 12];
  const key = [
    [0, 0],
    [1, 2],
    [1, 2],
    [1, 3],
    [2, 3],
    [4, 4],
  ];
  const around = [
    [0, 0, 0],
    [1, 3, 1],
    [2, 6, 2],
    [4, 8, 3],
    [6, 10, 4],
    [8, 12, 6],
  ];
  const level = levels.findIndex((height) => Math.abs(height - Number(elevation.value)) < 1e-3);
  if (level <= 0) return undefined;
  const share = (color: string, percent: number) =>
    `color-mix(in srgb, ${color} ${percent}%, transparent)`;
  const [keyY, keyBlur] = key[level];
  const [y, blur, spread] = around[level];
  return `0px ${y}px ${blur}px ${spread}px ${share(ambient, 15)}, 0px ${keyY}px ${keyBlur}px 0px ${share(spot, 30)}`;
}
