// Pictures that not every machine can judge. Apple's San Francisco is a part of macOS and cannot
// be installed elsewhere, so another system draws its texts in another face, with other widths.
// Such a picture is `needsMac` there: neither equal nor different, and not a part of the total.

/// Whether a case has texts, which a look in San Francisco draws in that font.
const hasText = (one) => (one.parts?.labels ?? []).length > 0;

export const needsMac = (host, one, platform = process.platform) => platform !== "darwin" && !!host.inSanFrancisco?.(one) && hasText(one);

/// The last lines of a run: the verdicts of the judged pictures, and how many were left to a Mac.
export function reportTotal(rows) {
  const count = {};
  for (const { verdict } of rows) count[verdict] = (count[verdict] ?? 0) + 1;
  const { needsMac: left = 0, ...judged } = count;
  const lines = left ? [`${left} of ${rows.length} pictures need a Mac, because their texts are in San Francisco; they are not judged here`] : [];
  return [...lines, `${rows.length - left} pictures: ${JSON.stringify(judged)}`];
}
