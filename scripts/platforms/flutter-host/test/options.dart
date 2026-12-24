// The cases of the arguments that switch the sizes of a Material widget: the lines and the
// `dense` of a list tile, and the visual density of a theme or a widget.
import 'package:flutter/cupertino.dart' show CupertinoTextField;
import 'package:flutter/material.dart';

import 'cases.dart';

/// A solid square in the color of an icon.
class Ink extends StatelessWidget {
  const Ink(this.side, {super.key});
  final double side;

  @override
  Widget build(BuildContext context) => SizedBox.square(dimension: side, child: ColoredBox(color: IconTheme.of(context).color!));
}

Widget _wide(double width, Widget child) => SizedBox(width: width, child: child);
/// A tile that can be tapped asks for a Material without a color between it and the window.
Widget _clear(Widget child) => Material(type: MaterialType.transparency, child: child);
Piece _ink(double side, String slot) => {'block': side, 'slot': slot};

/// One density in both directions, under the name that sets its case apart.
const _densities = {'compact': -2.0, 'comfortable': -1.0, 'roomy': 1.0};
VisualDensity _even(double step) => VisualDensity(horizontal: step, vertical: step);
Map<String, num> _numbers(double step) => {'density-horizontal': step, 'density-vertical': step};

const _long = 'A second text that is long enough for two lines of the tile';

/// The texts and the sides of a list tile.
enum _Tile {
  one([], null, false),
  two([], 'Subtitle', false),
  both(['leading', 'trailing'], 'Subtitle', false),
  three(['leading', 'trailing'], _long, true),
  fitting([], 'A second text of the tile that takes two lines', true),
  wrapped([], _long, false);

  const _Tile(this.sides, this.subtitle, this.isThreeLine);
  final List<String> sides;
  final String? subtitle;
  final bool isThreeLine;
}

Spec _tile(_Tile tile, {String? name, bool dense = false, double step = 0, List<List<String>> states = const [[]]}) => Spec(
      kind: 'list-row',
      size: dense ? 'dense' : null,
      name: [tile.name, ?name].join('-'),
      look: Look.material3,
      source: 'ListTile(dense: $dense, isThreeLine: ${tile.isThreeLine}, visualDensity: $step)',
      states: states,
      describes: true,
      content: [
        const {'text': 'Title', 'slot': 'title'},
        if (tile.subtitle case final String text) {'text': text, 'slot': 'supporting-text'},
        if (tile.sides.isNotEmpty) ...[_ink(24, 'leading'), const {'text': '100+', 'slot': 'trailing'}],
      ],
      numbers: {if (tile.isThreeLine) 'three-line': 1, if (step != 0) ..._numbers(step)},
      build: (states) => _wide(
        280,
        ListTile(
          dense: dense,
          isThreeLine: tile.isThreeLine,
          visualDensity: _even(step),
          selected: states.contains('selected'),
          enabled: !states.contains('disabled'),
          title: const Text('Title'),
          subtitle: tile.subtitle == null ? null : Text(tile.subtitle!),
          leading: tile.sides.isEmpty ? null : const Ink(24),
          trailing: tile.sides.isEmpty ? null : const Text('100+'),
        ),
      ),
    );

/// A widget of a kind in each density.
List<Spec> _dense(String kind, String source, Widget Function(VisualDensity density) build, {String? variant, String? name, List<List<String>> states = const [[]], List<Piece> content = const []}) => [
      for (final MapEntry(key: density, value: step) in _densities.entries)
        Spec(
          kind: kind,
          variant: variant,
          name: [?name, density].join('-'),
          look: Look.material3,
          source: '$source(visualDensity: $step)',
          states: states,
          content: content,
          numbers: _numbers(step),
          build: (_) => build(_even(step)),
        ),
    ];

const _label = [{'text': 'OK', 'slot': 'content'}];

const _chip = {'text': 'Chip', 'slot': 'label'};

/// A chip with what it holds beside its label.
Spec _chips(String variant, String source, Widget Function(Set<String> states) build, {String? name, List<List<String>> states = const [[], ['disabled']], List<Piece> beside = const [], bool isRemovable = false}) => Spec(
      kind: 'chip',
      variant: variant,
      name: name,
      look: Look.material3,
      source: source,
      states: states,
      content: [...beside, _chip],
      numbers: {if (isRemovable) 'removable': 1},
      build: build,
    );

bool _isOn(Set<String> states) => !states.contains('disabled');
const _chosen = [<String>[], ['selected'], ['disabled'], ['selected', 'disabled']];

final List<Spec> _chipSpecs = [
  _chips('assist', 'ActionChip', (states) => ActionChip(onPressed: _isOn(states) ? noop : null, label: const Text('Chip'))),
  _chips('assist', 'ActionChip(avatar)', (states) => ActionChip(onPressed: _isOn(states) ? noop : null, avatar: const Center(child: Ink(18)), label: const Text('Chip')), name: 'avatar', beside: [_ink(18, 'avatar')]),
  for (final hasAvatar in [false, true])
    _chips(
      'filter',
      hasAvatar ? 'FilterChip(avatar)' : 'FilterChip',
      (states) => FilterChip(
        selected: states.contains('selected'),
        onSelected: _isOn(states) ? ignore : null,
        avatar: hasAvatar ? const Center(child: Ink(18)) : null,
        label: const Text('Chip'),
      ),
      name: hasAvatar ? 'avatar' : null,
      states: _chosen,
      beside: [if (hasAvatar) _ink(18, 'avatar')],
    ),
  _chips('input', 'Chip', (_) => const Chip(label: Text('Chip')), states: const [[]]),
  for (final hasAvatar in [false, true])
    _chips(
      'input',
      hasAvatar ? 'InputChip(avatar, onDeleted)' : 'InputChip(onDeleted)',
      (states) => InputChip(
        isEnabled: _isOn(states),
        selected: states.contains('selected'),
        onSelected: ignore,
        onDeleted: noop,
        avatar: hasAvatar ? const Center(child: Ink(18)) : null,
        label: const Text('Chip'),
      ),
      name: hasAvatar ? 'removable-avatar' : 'removable',
      states: _chosen,
      beside: [if (hasAvatar) _ink(18, 'avatar')],
      isRemovable: true,
    ),
];

Spec _expansion({String? name, bool dense = false, double step = 0}) => Spec(
      kind: 'expander',
      size: dense ? 'dense' : null,
      name: name,
      look: Look.material3,
      source: 'ExpansionTile(dense: $dense, visualDensity: $step)',
      states: const [[], ['expanded']],
      describes: true,
      content: [_ink(24, 'leading'), const {'text': 'Title', 'slot': 'title'}, const {'text': 'Body', 'slot': 'content'}],
      numbers: step == 0 ? const {} : _numbers(step),
      build: (states) => _wide(
        280,
        _clear(
          ExpansionTile(
            key: UniqueKey(),
            initiallyExpanded: states.contains('expanded'),
            dense: dense,
            visualDensity: _even(step),
            leading: const Ink(24),
            title: const Text('Title'),
            children: const [Text('Body')],
          ),
        ),
      ),
    );

/// Fields that have the focus and three selected letters.
List<Spec> _selected() => [
      for (final cupertino in [false, true])
        Spec(
          kind: 'text-field',
          name: 'selecting',
          look: cupertino ? Look.cupertino : Look.material3,
          source: '${cupertino ? 'CupertinoTextField' : 'TextField'}(controller: selection)',
          states: const [['focused']],
          texts: const {'string': 'Selected'},
          numbers: const {'selecting': 1, 'selection-start': 0, 'selection-end': 3},
          build: (states) {
            final text = TextEditingController(text: 'Selected')..selection = const TextSelection(baseOffset: 0, extentOffset: 3);
            return wide(cupertino ? CupertinoTextField(controller: text, autofocus: true) : TextField(controller: text, autofocus: true));
          },
        ),
    ];

/// A field whose label stays up, or never goes there.
List<Spec> _labels(FloatingLabelBehavior behavior, num raised) => [
      for (final outlined in [false, true])
        for (final size in [null, 'dense'])
          Spec(
            kind: 'text-field',
            variant: outlined ? 'outlined' : null,
            size: size,
            name: ['label', behavior.name, ?size].join('-'),
            look: Look.material3,
            source: 'TextField(decoration: labelText, hintText, $behavior)',
            states: const [[], ['focused']],
            content: const [{'text': 'Label', 'slot': 'label'}, ..._placeholder],
            numbers: {if (behavior != FloatingLabelBehavior.auto) 'label-raised': raised},
            build: (states) => _field(
              outlined,
              InputDecoration(labelText: 'Label', hintText: 'Placeholder', isDense: size != null, floatingLabelBehavior: behavior),
              hasFocus: states.contains('focused'),
            ),
          ),
    ];

const _shrunk = MaterialTapTargetSize.shrinkWrap;
Spec _small(String kind, String source, Widget Function(Set<String> states) build) =>
    Spec(kind: kind, size: 'shrink-wrap', name: 'small', look: Look.material3, source: '$source(materialTapTargetSize: shrinkWrap)', states: const [[], ['checked']], build: build);
Piece _control(String kind, String slot) => {'kind': kind, 'size': 'shrink-wrap', 'states': const ['checked'], 'slot': slot};

/// A tile with a control of its own at one end.
Spec _controlTile(String kind, String slot, String source, Widget Function(Set<String> states) build) => Spec(
      kind: 'list-row',
      name: 'with-$kind',
      look: Look.material3,
      source: source,
      states: const [[]],
      describes: true,
      content: [const {'text': 'Title', 'slot': 'title'}, _control(kind, slot)],
      build: (states) => _wide(280, _clear(build(states))),
    );

final List<Spec> optionSpecs = [
  ..._selected(),
  ..._labels(FloatingLabelBehavior.auto, 0),
  ..._labels(FloatingLabelBehavior.always, 1),
  ..._labels(FloatingLabelBehavior.never, 0),
  _small('checkbox', 'Checkbox', (states) => Checkbox(materialTapTargetSize: _shrunk, value: states.contains('checked'), onChanged: ignore)),
  _small('radio-button', 'Radio', (states) => RadioGroup<int>(groupValue: states.contains('checked') ? 1 : 0, onChanged: ignore, child: const Radio<int>(materialTapTargetSize: _shrunk, value: 1))),
  _small('switch', 'Switch', (states) => Switch(materialTapTargetSize: _shrunk, value: states.contains('checked'), onChanged: ignore)),
  _controlTile('switch', 'trailing', 'SwitchListTile', (_) => const SwitchListTile(value: true, onChanged: ignore, title: Text('Title'))),
  _controlTile('checkbox', 'trailing', 'CheckboxListTile', (_) => const CheckboxListTile(value: true, onChanged: ignore, title: Text('Title'))),
  _controlTile('radio-button', 'leading', 'RadioListTile', (_) => RadioGroup<int>(groupValue: 1, onChanged: ignore, child: const RadioListTile<int>(value: 1, title: Text('Title')))),
  ..._chipSpecs,
  _expansion(),
  _expansion(name: 'dense', dense: true),
  _expansion(name: 'compact', step: -2),
  for (final tile in _Tile.values) ...[
    _tile(tile, states: tile == _Tile.both ? const [[], ['selected'], ['disabled']] : const [[]]),
    _tile(tile, name: 'dense', dense: true),
    for (final MapEntry(key: density, value: step) in _densities.entries) ...[
      _tile(tile, name: density, step: step),
      _tile(tile, name: 'dense-$density', dense: true, step: step),
    ],
  ],
  Spec(
    kind: 'button',
    name: 'short',
    look: Look.material3,
    source: 'FilledButton',
    states: const [[]],
    content: _label,
    build: (_) => const FilledButton(onPressed: noop, child: Text('OK')),
  ),
  ..._dense('button', 'FilledButton', (density) => FilledButton(style: ButtonStyle(visualDensity: density), onPressed: noop, child: const Text('OK')), content: _label),
  ..._dense('button', 'TextButton', (density) => TextButton(style: ButtonStyle(visualDensity: density), onPressed: noop, child: const Text('OK')), variant: 'text', content: _label),
  ..._dense('icon-button', 'IconButton', (density) => IconButton(visualDensity: density, onPressed: noop, icon: const Ink(24)), content: [_ink(24, 'icon')]),
  ..._dense('icon-button', 'IconButton.filled', (density) => IconButton.filled(visualDensity: density, onPressed: noop, icon: const Ink(24)), variant: 'filled', content: [_ink(24, 'icon')]),
  ..._dense('chip', 'ActionChip', (density) => ActionChip(visualDensity: density, onPressed: noop, label: const Text('Chip')), variant: 'assist', content: const [{'text': 'Chip', 'slot': 'label'}]),
  ..._dense('checkbox', 'Checkbox', (density) => Checkbox(visualDensity: density, value: false, onChanged: ignore)),
  ..._dense('radio-button', 'Radio', (density) => RadioGroup<int>(groupValue: 0, onChanged: ignore, child: Radio<int>(visualDensity: density, value: 1))),
  for (final outlined in [false, true]) ...[
    ..._dense('text-field', 'TextField', (density) => _field(outlined, InputDecoration(visualDensity: density, hintText: 'Placeholder')), variant: outlined ? 'outlined' : null, content: _placeholder),
    Spec(
      kind: 'text-field',
      variant: outlined ? 'outlined' : null,
      size: 'dense',
      name: 'dense',
      look: Look.material3,
      source: 'TextField(decoration: isDense)',
      states: const [[]],
      content: _placeholder,
      build: (_) => _field(outlined, const InputDecoration(isDense: true, hintText: 'Placeholder')),
    ),
    Spec(
      kind: 'text-field',
      variant: outlined ? 'outlined' : null,
      size: 'collapsed',
      name: 'collapsed',
      look: Look.material3,
      source: 'TextField(decoration: isCollapsed)',
      states: const [[]],
      content: _placeholder,
      build: (_) => _field(outlined, const InputDecoration(isCollapsed: true, hintText: 'Placeholder')),
    ),
  ],
  ..._dense('menu-item', 'MenuItemButton', (density) => _wide(160, MenuItemButton(style: ButtonStyle(visualDensity: density), onPressed: noop, child: const Text('Item'))), content: const [{'text': 'Item', 'slot': 'label'}]),
];

const _placeholder = [{'text': 'Placeholder', 'slot': 'placeholder'}];

Widget _field(bool outlined, InputDecoration decoration, {bool hasFocus = false}) => _wide(
      160,
      TextField(key: UniqueKey(), autofocus: hasFocus, showCursor: false, decoration: decoration.copyWith(border: outlined ? const OutlineInputBorder() : null)),
    );
