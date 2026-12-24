// A collection view of UIKit whose layout makes a list of it: `UICollectionViewCompositionalLayout
// .list(using:)` draws the cells as the rows of a table view, in the style of its configuration. The
// `$list` rule of a class in rules/input/content.v1.json names the layout and the class of the table.
const isList = (value, type) => value?.type === type;

/** The table that such a view draws as, or the view itself with any other layout. */
export function asTable(view, rule) {
  if (!rule) return view;
  const { [rule.by]: layout, ...given } = view.arguments ?? {};
  if (!isList(layout, rule.layout)) return view;
  const { [rule.using]: configuration, ...others } = layout.arguments ?? {};
  const { appearance, ...facts } = configuration?.arguments ?? {};
  if (appearance === undefined || Object.keys(others).length) return view;
  return { ...view, type: rule.as, arguments: { ...given, ...facts, style: appearance } };
}
