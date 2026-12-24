/** A calculated number to six decimals and never -0. The last digits of `Math.sin` and of
 * powers differ between versions of Node.js, and no screen shows a millionth of a pixel. */
export const sixDecimals = (value) => Number(value.toFixed(6)) + 0;
