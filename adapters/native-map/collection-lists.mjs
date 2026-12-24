// A collection view of UIKit whose layout makes a list of it: `UICollectionViewCompositionalLayout
// .list(using:)` draws the cells as the rows of a table view, in the style of its configuration. The
// `$list` rule of a class in rules/input/content.v1.json names the layout and the class of the table.
import { cellLines } from "./list-separators.mjs";

const isList = (value, type) => value?.type === type;

/** The table that such a view draws as, with what the layout says of its lines (`cells`), or the view
 * itself with any other layout. Separators that say something unknown stay an argument. */
export function asTable(view, rule) {
  if (!rule) return view;
  const { [rule.by]: layout, ...given } = view.arguments ?? {};
  if (!isList(layout, rule.layout)) return view;
  const { [rule.using]: configuration, ...others } = layout.arguments ?? {};
  const { appearance, ...facts } = configuration?.arguments ?? {};
  if (appearance === undefined || Object.keys(others).length) return view;
  const { separatorConfiguration: separators, ...known } = facts;
  const cells = cellLines(separators);
  return { ...view, type: rule.as, ...(cells ? { cells } : {}), arguments: { ...given, ...(cells ? known : facts), style: appearance } };
}
