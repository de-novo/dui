// A dimension or a fraction in a compiled Android resource is a complex value: a 24-bit mantissa
// whose radix keeps 23, 15, 7 or no bits after the point, picked by the magnitude of the number
// (Res_value in ResTable::stringToFloat, frameworks/base libs/androidfw/ResourceTypes.cpp:
// https://android.googlesource.com/platform/frameworks/base/+/main/libs/androidfw/ResourceTypes.cpp).
// So "110%" is read as 1.0999756. The code is dui's own.
const f = Math.fround;

/** The number that a compiled resource holds for `number` times `scale`, such as 1/100 for %. */
export function complexOf(number, scale = 1) {
  const value = f(f(number) * f(scale));
  const size = Math.abs(value);
  const bits = Math.floor(f(f(size * 8388608) + 0.5));
  // A whole number keeps no bits after the point; otherwise the radix with the most that fit.
  let shift = 23;
  if (bits % 0x800000 === 0) shift = 23;
  else if (bits < 0x800000) shift = 0;
  else if (bits < 0x80000000) shift = 8;
  else if (bits < 0x8000000000) shift = 16;
  const mantissa = Math.floor(bits / 2 ** shift) % 0x800000;
  return Math.sign(value) * f(mantissa * f(2 ** (shift - 23)));
}
