// The cases of widgets that keep the shapes of Material Design 2 in a Material 3 app: the bar
// of tabs at the bottom, the drop-down button and the plain material button; and of the tall
// app bars and the chip that stands behind the others.
import 'package:flutter/material.dart' hide Ink;

import 'cases.dart';
import 'options.dart';

const _enabled = [<String>[]];
const _upright = Size(448, 800);

Widget _wide(double width, Widget child) => SizedBox(width: width, child: child);

/// Whether a bar of tabs shows the texts of its items.
enum _Texts { usual, all, none }

/// A bar of tabs at the bottom of a window, 400dp wide unless the window lies down.
Spec _tabs(
  String? name, {
  int count = 3,
  BottomNavigationBarType? type,
  bool isLegacy = true,
  _Texts texts = _Texts.usual,
  BottomNavigationBarLandscapeLayout? lying,
}) {
  final isShifting = type == BottomNavigationBarType.shifting || (type == null && count > 3);
  final showsOthers = texts == _Texts.all || (texts == _Texts.usual && !isShifting);
  return Spec(
    kind: 'classic-tab-bar',
    name: name,
    look: Look.material3,
    source: 'BottomNavigationBar(type: ${type?.name}, useLegacyColorScheme: $isLegacy, landscapeLayout: ${lying?.name}), $count items',
    states: _enabled,
    window: lying == null ? _upright : const Size(800, 600),
    margin: 24,
    numbers: {
      if (isShifting) 'shifting': 1,
      if (!isLegacy) 'own-colors': 1,
      if (!showsOthers) 'without-other-labels': 1,
      if (texts == _Texts.none) 'without-chosen-label': 1,
      if (lying == BottomNavigationBarLandscapeLayout.linear) 'in-line': 1,
      if (lying == BottomNavigationBarLandscapeLayout.centered) 'widest': 600,
    },
    content: [
      for (var at = 0; at < count; at++)
        {
          'kind': 'classic-tab-bar-item',
          if (at == 1) 'states': ['selected'],
          'content': [const {'block': 24, 'slot': 'icon'}, {'text': 'Tab ${at + 1}', 'slot': 'label'}],
        },
    ],
    build: (_) => _wide(
      lying == null ? 400 : 750,
      BottomNavigationBar(
        type: type,
        useLegacyColorScheme: isLegacy,
        landscapeLayout: lying,
        showSelectedLabels: texts == _Texts.none ? false : null,
        showUnselectedLabels: texts == _Texts.usual ? null : texts == _Texts.all,
        currentIndex: 1,
        onTap: ignore,
        items: [for (var at = 0; at < count; at++) BottomNavigationBarItem(icon: const Ink(24), label: 'Tab ${at + 1}')],
      ),
    ),
  );
}

/// A button that opens a list: the chosen text, an arrow and a line below both.
Spec _dropDown(String? name, {bool isDense = false, bool isExpanded = false, bool isHint = false, bool hasLine = true}) => Spec(
      kind: 'drop-down-button',
      size: isDense ? 'dense' : null,
      name: name,
      look: Look.material3,
      source: 'DropdownButton(isDense: $isDense, isExpanded: $isExpanded)${isHint ? ', hint' : ''}${hasLine ? '' : ' in DropdownButtonHideUnderline'}',
      states: const [[], ['disabled']],
      numbers: {if (isExpanded) 'expanded-width': 1, if (!hasLine) 'without-line': 1},
      content: [{'text': 'Choice', 'slot': isHint ? 'placeholder' : 'text'}],
      build: (states) {
        final button = DropdownButton<int>(
          isDense: isDense,
          isExpanded: isExpanded,
          value: isHint ? null : 1,
          hint: isHint ? const Text('Choice') : null,
          onChanged: states.contains('disabled') ? null : ignore,
          items: const [DropdownMenuItem(value: 1, child: Text('Choice'))],
        );
        final shown = hasLine ? button : DropdownButtonHideUnderline(child: button);
        return isExpanded ? _wide(200, shown) : shown;
      },
    );

/// A tall bar at the top of a page that has not been scrolled.
Spec _tall(String variant, SliverAppBar bar, double height, {String? name, bool hasSides = false}) => Spec(
      kind: 'navigation-bar',
      variant: variant,
      name: name,
      look: Look.material3,
      source: 'SliverAppBar.$variant${hasSides ? '(leading, actions)' : ''}',
      states: _enabled,
      content: [
        const {'text': 'Inbox', 'slot': 'title'},
        if (hasSides) const {'block': 24, 'slot': 'leading'},
        if (hasSides) const {'block': 48, 'slot': 'actions'},
      ],
      build: (_) => SizedBox(width: 360, height: height, child: CustomScrollView(slivers: [bar])),
    );

/// A bar of the usual height. Its title stands in the middle when the app asks for that.
Spec _bar(String name, {bool hasLeading = false, bool hasActions = false, bool isCentered = false}) => Spec(
      kind: 'navigation-bar',
      variant: isCentered ? 'centered' : null,
      name: name,
      look: Look.material3,
      source: 'AppBar(centerTitle: $isCentered${hasLeading ? ', leading' : ''}${hasActions ? ', actions' : ''})',
      states: _enabled,
      content: [
        const {'text': 'Inbox', 'slot': 'title'},
        if (hasLeading) const {'block': 24, 'slot': 'leading'},
        if (hasActions) const {'block': 48, 'slot': 'actions'},
      ],
      build: (_) => SizedBox(
        width: 360,
        height: 56,
        child: AppBar(automaticallyImplyLeading: false, centerTitle: isCentered, leading: hasLeading ? _lead : null, title: _title, actions: hasActions ? const [Ink(48)] : null),
      ),
    );

const _title = Text('Inbox');
const _lead = Center(child: Ink(24));

final List<Spec> classicSpecs = [
  _tabs(null),
  _tabs('five', count: 5, type: BottomNavigationBarType.fixed),
  _tabs('own-colors', isLegacy: false),
  _tabs('without-labels', texts: _Texts.none),
  _tabs('shifting', count: 4),
  _tabs('shifting-own-colors', count: 4, isLegacy: false),
  _tabs('shifting-labels', count: 4, isLegacy: false, texts: _Texts.all),
  for (final layout in BottomNavigationBarLandscapeLayout.values) _tabs('lying-${layout.name}', lying: layout),
  _dropDown(null),
  _dropDown('dense', isDense: true),
  _dropDown('wide', isExpanded: true),
  _dropDown('hint', isHint: true),
  _dropDown('without-line', hasLine: false),
  Spec(
    kind: 'button',
    variant: 'classic',
    look: Look.material3,
    source: 'MaterialButton',
    states: const [[], ['disabled']],
    texts: const {'content': 'Button'},
    build: (states) => MaterialButton(onPressed: states.contains('disabled') ? null : noop, child: const Text('Button')),
  ),
  _bar('plain'),
  _bar('leading', hasLeading: true),
  _bar('actions', hasActions: true),
  _bar('both', hasLeading: true, hasActions: true),
  _bar('plain', isCentered: true),
  _bar('both', hasLeading: true, hasActions: true, isCentered: true),
  _bar('leading', hasLeading: true, isCentered: true),
  _tall('medium', const SliverAppBar.medium(title: _title, automaticallyImplyLeading: false), 112),
  _tall('medium', const SliverAppBar.medium(leading: _lead, title: _title, actions: [Ink(48)]), 112, name: 'sides', hasSides: true),
  _tall('large', const SliverAppBar.large(title: _title, automaticallyImplyLeading: false), 152),
  _tall('large', const SliverAppBar.large(leading: _lead, title: _title, actions: [Ink(48)]), 152, name: 'sides', hasSides: true),
  Spec(
    kind: 'chip',
    variant: 'raw',
    look: Look.material3,
    source: 'RawChip',
    states: const [[], ['disabled'], ['selected']],
    content: const [{'text': 'Chip', 'slot': 'label'}],
    build: (states) => RawChip(
      label: const Text('Chip'),
      isEnabled: !states.contains('disabled'),
      selected: states.contains('selected'),
      onSelected: ignore,
    ),
  ),
];
