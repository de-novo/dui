// The blurred shadow whose picture a reference host measured above and below a wide shape. The
// shadow of a slab from `top` to `bottom`, moved down by `down` and blurred with the deviation
// `sigma`, covers alpha × (Φ((y − top − down) / sigma) − Φ((y − bottom − down) / sigma)) at y.

/// The normal distribution, by the error function of Abramowitz and Stegun 7.1.26.
function phi(x) {
  const t = 1 / (1 + (0.3275911 * Math.abs(x)) / Math.SQRT2);
  const series = t * (0.254829592 + t * (-0.284496736 + t * (1.421413741 + t * (-1.453152027 + t * 1.061405429))));
  const tail = (series * Math.exp((-x * x) / 2)) / 2;
  return x < 0 ? tail : 1 - tail;
}

/// The black shadow closest to the darkness (0 to 1) measured at each `y` of `profile`, among
/// whole and half points of offset and deviation. Its blur radius is twice the deviation.
export function shadowOf(profile, { top, bottom }) {
  let best = { error: Infinity };
  for (let down = 0; down <= 16; down += 0.5) {
    for (let sigma = 1; sigma <= 32; sigma += 0.5) {
      const cover = profile.map(({ y }) => phi((y - top - down) / sigma) - phi((y - bottom - down) / sigma));
      const product = (values) => values.reduce((sum, value, at) => sum + value * cover[at], 0);
      const alpha = product(profile.map(({ dark }) => dark)) / product(cover);
      const error = profile.reduce((sum, { dark }, at) => sum + (dark - alpha * cover[at]) ** 2, 0);
      if (error < best.error) best = { error, down, blur: 2 * sigma, alpha: Math.round(alpha * 1000) / 1000 };
    }
  }
  return { down: best.down, blur: best.blur, alpha: best.alpha };
}
