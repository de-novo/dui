// Measured or computed places as few keyframes: straight lines between the kept rows stay close
// to all the others.

/** The rows `[offset, ...values]` that straight lines need to miss none by more than `seen`. */
export function thinned(rows, seen) {
  const kept = new Set([0, rows.length - 1]);
  const pending = [[0, rows.length - 1]];
  while (pending.length) {
    const [from, to] = pending.pop();
    const [start, end] = [rows[from], rows[to]];
    let [far, at] = [seen, 0];
    for (let index = from + 1; index < to; index++) {
      const share = (rows[index][0] - start[0]) / (end[0] - start[0]);
      for (let axis = 1; axis < start.length; axis++) {
        const off = Math.abs(rows[index][axis] - start[axis] - share * (end[axis] - start[axis]));
        if (off > far) [far, at] = [off, index];
      }
    }
    if (at) pending.push([from, at], [at, to]);
    if (at) kept.add(at);
  }
  return [...kept].sort((one, other) => one - other).map((index) => rows[index]);
}
