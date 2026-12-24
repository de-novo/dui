// The cases whose parts a decoration or a list of columns names: fields with texts and icons
// around the input, tables with a sorted column, bars with something behind them, the second
// track of a slider, and the toolbars over selected text.
import 'package:flutter/cupertino.dart';
import 'package:flutter/material.dart';

import 'cases.dart';

Widget _box(double width, Widget child) => SizedBox(width: width, child: child);

Spec _field(String? variant, String name, InputDecoration decoration, List<Piece> content) => Spec(
      kind: 'text-field',
      variant: variant,
      look: Look.material3,
      name: name,
      source: 'TextField(decoration: $name)',
      states: const [[], ['disabled'], ['focused']],
      describes: true,
      content: [const {'text': 'Ada', 'slot': 'text'}, ...content],
      build: (states) => _box(
        240,
        TextField(
          enabled: !states.contains('disabled'),
          autofocus: states.contains('focused'),
          showCursor: false,
          controller: TextEditingController(text: 'Ada'),
          decoration: decoration,
        ),
      ),
    );

InputDecoration _decoration(bool outlined, {String? label, String? prefix, String? suffix, String? counter, String? helper, String? error, Widget? icon}) =>
    InputDecoration(
      border: outlined ? const OutlineInputBorder() : null,
      labelText: label,
      prefixText: prefix,
      suffixText: suffix,
      counterText: counter,
      helperText: helper,
      errorText: error,
      icon: icon,
    );

/// A solid square in the color of an icon.
class _Block extends StatelessWidget {
  const _Block();

  @override
  Widget build(BuildContext context) => SizedBox.square(dimension: 24, child: ColoredBox(color: IconTheme.of(context).color!));
}

DataColumn _column(String label) => DataColumn(label: Text(label), onSort: (_, _) {});
DataRow _row(String name, String count, {bool selected = false, bool placeholder = false}) =>
    DataRow(selected: selected, cells: [DataCell(Text(name)), DataCell(Text(count), placeholder: placeholder)]);

Widget _table(bool ascending, {bool below = false}) => _box(
      320,
      DataTable(
        showBottomBorder: below,
        sortColumnIndex: 0,
        sortAscending: ascending,
        columns: [_column('Name'), _column('Count')],
        rows: [_row('Ada', '1', placeholder: true), _row('Bo', '2', selected: true)],
      ),
    );

final List<Spec> decoratedSpecs = [
  for (final outlined in [false, true]) ...[
    _field(outlined ? 'outlined' : null, 'affixes', _decoration(outlined, prefix: r'$', suffix: 'kg'), written(const {'prefix': r'$', 'suffix': 'kg'})),
    _field(outlined ? 'outlined' : null, 'counter', _decoration(outlined, counter: '3/10', helper: 'Help'), written(const {'counter': '3/10', 'supporting-text': 'Help'})),
    _field(outlined ? 'outlined' : null, 'icon', _decoration(outlined, icon: const _Block()), const [{'block': 24, 'slot': 'outside-icon'}]),
    _field(outlined ? 'outlined' : null, 'label', _decoration(outlined, label: 'Name'), written(const {'label': 'Name'})),
  ],
  Spec(
    kind: 'slider',
    look: Look.material3,
    name: 'secondary',
    source: 'Slider(secondaryTrackValue)',
    states: const [[], ['disabled']],
    numbers: const {'value': 0.25, 'secondary': 0.6, 'minimum': 0, 'maximum': 1},
    // The track between the handle and the second value.
    inks: const {'secondary': Rect.fromLTWH(90, 23, 10, 2)},
    build: (states) => _box(200, Slider(value: 0.25, secondaryTrackValue: 0.6, onChanged: states.contains('disabled') ? null : ignore)),
  ),
  for (final (ascending, below) in [(true, false), (false, false), (true, true)])
    Spec(
      kind: 'table',
      look: Look.material3,
      name: below ? 'lines-below' : ascending ? 'ascending' : 'descending',
      numbers: {if (below) 'lines-below': 1},
      source: 'DataTable(sortAscending: $ascending${below ? ', showBottomBorder: true' : ''})',
      states: const [[]],
      describes: true,
      content: [
        {'kind': 'table-row', 'variant': 'header', 'numbers': {ascending ? 'ascending' : 'descending': 0}, 'content': const [{'text': 'Name'}, {'text': 'Count'}]},
        const {'kind': 'table-row', 'content': [{'text': 'Ada'}, {'text': '1', 'opacity': 0.6}]},
        const {'kind': 'table-row', 'states': ['selected'], 'content': [{'text': 'Bo'}, {'text': '2'}]},
      ],
      build: (_) => _table(ascending, below: below),
    ),
  Spec(
    kind: 'navigation-bar',
    look: Look.material3,
    name: 'background',
    source: 'AppBar(flexibleSpace)',
    states: const [[]],
    describes: true,
    content: const [{'text': 'Inbox', 'slot': 'title'}, {'cover': '#80cbc4', 'slot': 'background'}],
    build: (_) => SizedBox(
      width: 320,
      height: kToolbarHeight,
      child: AppBar(title: const Text('Inbox'), flexibleSpace: const SizedBox.expand(child: ColoredBox(color: Color(0xff80cbc4)))),
    ),
  ),
  Spec(
    kind: 'navigation-indicator',
    look: Look.material3,
    source: 'NavigationIndicator',
    states: const [[]],
    describes: true,
    // Its ink is drawn on the nearest material, which has to be inside the picture.
    build: (_) => const Material(type: MaterialType.transparency, child: NavigationIndicator(animation: kAlwaysCompleteAnimation)),
  ),
  Spec(
    kind: 'text-selection-toolbar',
    look: Look.material3,
    source: 'TextSelectionToolbar',
    states: const [[]],
    describes: true,
    raised: true,
    content: const [{'text': 'Cut'}, {'text': 'Copy'}, {'text': 'Paste'}],
    build: (_) => _overlay(
      TextSelectionToolbar(anchorAbove: const Offset(150, 100), anchorBelow: const Offset(150, 120), children: [
        for (final (at, label) in ['Cut', 'Copy', 'Paste'].indexed)
          TextSelectionToolbarTextButton(
            padding: TextSelectionToolbarTextButton.getPadding(at, 3),
            onPressed: noop,
            child: Text(label, style: const TextStyle(fontFamily: 'Roboto')),
          ),
      ]),
    ),
  ),
  Spec(
    kind: 'text-selection-toolbar',
    variant: 'desktop',
    look: Look.material3,
    source: 'DesktopTextSelectionToolbar',
    states: const [[]],
    describes: true,
    raised: true,
    content: const [{'text': 'Cut'}, {'text': 'Copy'}],
    build: (_) => _overlay(_onDesktop(
      (context) => DesktopTextSelectionToolbar(anchor: const Offset(20, 20), children: [
        DesktopTextSelectionToolbarButton.text(context: context, onPressed: noop, text: 'Cut'),
        DesktopTextSelectionToolbarButton.text(context: context, onPressed: noop, text: 'Copy'),
      ]),
    )),
  ),
  Spec(
    kind: 'text-selection-toolbar',
    variant: 'suggestions',
    look: Look.material3,
    source: 'SpellCheckSuggestionsToolbar',
    numbers: const {'delete': 2},
    states: const [[]],
    describes: true,
    raised: true,
    content: const [{'text': 'the'}, {'text': 'then'}, {'text': 'DELETE'}],
    build: (_) => _overlay(SpellCheckSuggestionsToolbar(anchor: const Offset(150, 20), buttonItems: const [
      ContextMenuButtonItem(label: 'the', onPressed: noop),
      ContextMenuButtonItem(label: 'then', onPressed: noop),
      ContextMenuButtonItem(label: 'DELETE', type: ContextMenuButtonType.delete, onPressed: noop),
    ])),
  ),
  Spec(
    kind: 'progress-ring',
    look: Look.cupertino,
    name: 'still',
    source: 'CupertinoActivityIndicator(animating: false)',
    states: const [[]],
    numbers: const {'still': 1},
    build: (_) => const CupertinoActivityIndicator(animating: false),
  ),
  Spec(
    kind: 'progress-ring',
    look: Look.cupertino,
    source: 'CupertinoActivityIndicator.partiallyRevealed',
    states: const [[]],
    numbers: const {'value': 0.5},
    build: (_) => const CupertinoActivityIndicator.partiallyRevealed(progress: 0.5),
  ),
];

/// Toolbars place themselves over the text, so they get room to stand in.
Widget _overlay(Widget child) => SizedBox(width: 400, height: 240, child: child);

/// A widget that only desktop apps show, in the density their theme has.
Widget _onDesktop(WidgetBuilder builder) => Builder(
      builder: (context) => Theme(
        data: ThemeData(colorScheme: Theme.of(context).colorScheme, platform: TargetPlatform.linux),
        child: Builder(builder: builder),
      ),
    );
