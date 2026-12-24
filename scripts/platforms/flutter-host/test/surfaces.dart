// The cases of arguments that choose between two drawings of a bar, a button or an avatar.
import 'dart:ui' as ui;

import 'package:flutter/cupertino.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter/material.dart' hide Ink;

import 'cases.dart';
import 'options.dart';

/// A picture of one color, there without a wait.
class Solid extends ImageProvider<Solid> {
  const Solid(this.color, {this.side = 40});
  final Color color;
  final double side;

  @override
  Future<Solid> obtainKey(ImageConfiguration configuration) => SynchronousFuture(this);

  @override
  ImageStreamCompleter loadImage(Solid key, ImageDecoderCallback decode) {
    final recorder = ui.PictureRecorder();
    Canvas(recorder).drawRect(Offset.zero & Size.square(side), Paint()..color = color);
    return OneFrameImageStreamCompleter(SynchronousFuture(ImageInfo(image: recorder.endRecording().toImageSync(side.round(), side.round()))));
  }
}

const _red = Color(0xffb3261e);
const _blue = Color(0xff0b57d0);
const _enabled = [<String>[]];

Widget _wide(double width, Widget child) => SizedBox(width: width, child: child);

/// The message at the bottom of the window with everything it can hold.
Spec _snack({required bool isFloating, String? action, bool hasClose = false}) => Spec(
      kind: 'snack-bar',
      name: [if (isFloating) 'floating', if (action != null) 'action', if (hasClose) 'close'].join('-').nullIfEmpty,
      look: Look.material3,
      source: 'SnackBar(behavior: ${isFloating ? 'floating' : 'fixed'})',
      states: _enabled,
      content: [const {'text': 'Message'}, if (action != null) {'kind': 'button', 'variant': 'snack-bar', 'content': [{'text': action}], 'slot': 'action'}],
      numbers: {if (hasClose) 'close': 1, if (isFloating) 'floating': 1},
      build: (_) => _wide(
        400,
        ScaffoldMessenger(
          child: SnackBar(
            behavior: isFloating ? SnackBarBehavior.floating : SnackBarBehavior.fixed,
            animation: const AlwaysStoppedAnimation(1),
            showCloseIcon: hasClose,
            action: action == null ? null : SnackBarAction(label: action, onPressed: noop),
            content: const Text('Message'),
          ),
        ),
      ),
    );

extension on String {
  String? get nullIfEmpty => isEmpty ? null : this;
}

const _ok = {'kind': 'button', 'variant': 'text', 'content': [{'text': 'OK'}], 'slot': 'actions'};
const _action = TextButton(onPressed: noop, child: Text('OK'));

Spec _banner(String? name, {int actions = 1, bool isBelow = false, bool hasLeading = false}) => Spec(
      kind: 'message-bar',
      name: name,
      look: Look.material3,
      source: 'MaterialBanner(forceActionsBelow: $isBelow)',
      states: _enabled,
      content: [
        const {'text': 'Message'},
        if (hasLeading) const {'block': 24, 'slot': 'leading'},
        for (var at = 0; at < actions; at += 1) _ok,
      ],
      numbers: {if (isBelow) 'actions-below': 1},
      build: (_) => _wide(
        400,
        MaterialBanner(
          forceActionsBelow: isBelow,
          leading: hasLeading ? const Ink(24) : null,
          content: const Text('Message'),
          actions: [for (var at = 0; at < actions; at += 1) _action],
        ),
      ),
    );

Spec _toggles({required bool hasBorder}) => Spec(
      kind: 'segmented-control',
      variant: 'toggle',
      name: hasBorder ? null : 'borderless',
      look: Look.material3,
      source: 'ToggleButtons(renderBorder: $hasBorder)',
      states: const [[], ['disabled']],
      numbers: {if (!hasBorder) 'borderless': 1},
      content: const [
        {'kind': 'segment', 'content': [{'block': 24}]},
        {'kind': 'segment', 'states': ['selected'], 'content': [{'block': 24}]},
        {'kind': 'segment', 'content': [{'block': 24}]},
      ],
      build: (states) => ToggleButtons(
        renderBorder: hasBorder,
        onPressed: states.contains('disabled') ? null : ignore,
        isSelected: const [false, true, false],
        children: const [Ink(24), Ink(24), Ink(24)],
      ),
    );

Spec _rail(String? name, {NavigationRailLabelType labels = NavigationRailLabelType.none, bool isTop = false, bool isBottom = false, double group = -1, bool hasEnds = false}) => Spec(
      kind: 'navigation-rail',
      name: name,
      look: Look.material3,
      source: 'NavigationRail(labelType: ${labels.name}, leadingAtTop: $isTop, trailingAtBottom: $isBottom, groupAlignment: $group)',
      states: _enabled,
      numbers: {
        if (labels != NavigationRailLabelType.none) 'labels': labels == NavigationRailLabelType.all ? 1 : 2,
        if (isTop) 'leading-at-top': 1,
        if (isBottom) 'trailing-at-bottom': 1,
        if (group != -1) 'group-alignment': group,
      },
      content: [
        if (hasEnds) const {'block': 40, 'slot': 'leading'},
        if (hasEnds) const {'block': 24, 'slot': 'trailing'},
        for (final text in ['One', 'Two'])
          {'kind': 'navigation-rail-item', if (text == 'One') 'states': ['selected'], 'content': [{'block': 24, 'slot': 'icon'}, {'text': text, 'slot': 'label'}]},
      ],
      build: (_) => SizedBox(
        height: 320,
        // In a row, as an app has it, a rail takes its own width.
        child: Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            NavigationRail(
              labelType: labels,
              leadingAtTop: isTop,
              trailingAtBottom: isBottom,
              groupAlignment: group,
              selectedIndex: 0,
              leading: hasEnds ? const Ink(40) : null,
              trailing: hasEnds ? const Ink(24) : null,
              destinations: const [
                NavigationRailDestination(icon: Ink(24), label: Text('One')),
                NavigationRailDestination(icon: Ink(24), label: Text('Two')),
              ],
            ),
          ],
        ),
      ),
    );

Map<String, Object> _picture(String color, String slot) => {'cover': color, 'slot': slot};

final List<Spec> surfaceSpecs = [
  for (final isFloating in [false, true]) ...[
    _snack(isFloating: isFloating),
    _snack(isFloating: isFloating, action: 'Undo'),
    _snack(isFloating: isFloating, hasClose: true),
    _snack(isFloating: isFloating, action: 'Undo', hasClose: true),
  ],
  _banner(null),
  _banner('leading', hasLeading: true),
  _banner('below', isBelow: true, hasLeading: true),
  _banner('two', actions: 2),
  _toggles(hasBorder: true),
  _toggles(hasBorder: false),
  _rail(null),
  _rail('labels', labels: NavigationRailLabelType.all),
  _rail('chosen', labels: NavigationRailLabelType.selected),
  _rail('ends', hasEnds: true),
  _rail('ends-middle', hasEnds: true, group: 0),
  _rail('ends-apart', hasEnds: true, isTop: true, isBottom: true, group: 0),
  for (final mini in [false, true])
    Spec(
      kind: 'floating-action-button',
      size: mini ? 'small' : null,
      name: mini ? 'mini' : null,
      look: Look.material3,
      source: 'FloatingActionButton(mini: $mini)',
      states: _enabled,
      content: const [{'block': 24}],
      build: (_) => FloatingActionButton(mini: mini, onPressed: noop, child: const Ink(24)),
    ),
  for (final (variant, button) in const [('close', CloseButton(onPressed: noop)), ('menu', DrawerButton(onPressed: noop))])
    Spec(kind: 'icon-button', variant: variant, look: Look.material3, source: '${button.runtimeType}', states: _enabled, build: (_) => button),
  Spec(kind: 'back-button', look: Look.material3, source: 'BackButton', states: _enabled, build: (_) => const BackButton(onPressed: noop)),
  for (final isExpanded in [false, true])
    Spec(
      kind: 'icon-button',
      variant: 'expand',
      look: Look.material3,
      source: 'ExpandIcon(isExpanded: $isExpanded)',
      states: [[if (isExpanded) 'expanded'], ['disabled', if (isExpanded) 'expanded']],
      build: (states) => ExpandIcon(isExpanded: isExpanded, onPressed: states.contains('disabled') ? null : ignore),
    ),
  Spec(
    kind: 'avatar',
    look: Look.material3,
    source: 'CircleAvatar(child)',
    states: _enabled,
    content: const [{'text': 'AB'}],
    build: (_) => const CircleAvatar(child: Text('AB')),
  ),
  Spec(
    kind: 'avatar',
    name: 'background',
    look: Look.material3,
    source: 'CircleAvatar(backgroundImage)',
    states: _enabled,
    content: [const {'text': 'AB'}, _picture('#b3261e', 'background-image')],
    build: (_) => const CircleAvatar(backgroundImage: Solid(_red), child: Text('AB')),
  ),
  Spec(
    kind: 'avatar',
    name: 'foreground',
    look: Look.material3,
    source: 'CircleAvatar(backgroundImage, foregroundImage)',
    states: _enabled,
    content: [const {'text': 'AB'}, _picture('#b3261e', 'background-image'), _picture('#0b57d0', 'foreground-image')],
    build: (_) => const CircleAvatar(backgroundImage: Solid(_red), foregroundImage: Solid(_blue), child: Text('AB')),
  ),
  for (final cupertino in [false, true])
    Spec(
      kind: 'switch',
      name: 'images',
      look: cupertino ? Look.cupertino : Look.material3,
      source: '${cupertino ? 'CupertinoSwitch' : 'Switch'}(activeThumbImage, inactiveThumbImage)',
      states: const [[], ['checked']],
      content: [_picture('#b3261e', 'active-image'), _picture('#0b57d0', 'inactive-image')],
      build: (states) => cupertino
          ? CupertinoSwitch(value: states.contains('checked'), onChanged: ignore, activeThumbImage: const Solid(_red), inactiveThumbImage: const Solid(_blue))
          : Switch(value: states.contains('checked'), onChanged: ignore, activeThumbImage: const Solid(_red), inactiveThumbImage: const Solid(_blue)),
    ),
  Spec(
    kind: 'switch',
    variant: 'themed',
    look: Look.cupertino,
    source: 'CupertinoSwitch(applyTheme: true)',
    states: const [[], ['checked'], ['checked', 'disabled']],
    build: (states) => CupertinoSwitch(value: states.contains('checked'), applyTheme: true, onChanged: states.contains('disabled') ? null : ignore),
  ),
  for (final size in [CupertinoButtonSize.small, CupertinoButtonSize.medium])
    for (final filled in [false, true])
      Spec(
        kind: 'button',
        variant: filled ? 'filled' : null,
        size: size.name,
        name: size.name,
        look: Look.cupertino,
        source: 'CupertinoButton(sizeStyle: ${size.name})',
        states: _enabled,
        texts: const {'content': 'Button'},
        build: (_) => filled
            ? CupertinoButton.filled(sizeStyle: size, onPressed: noop, child: const Text('Button'))
            : CupertinoButton(sizeStyle: size, onPressed: noop, child: const Text('Button')),
      ),
  Spec(
    kind: 'radio-button',
    variant: 'checkmark',
    look: Look.cupertino,
    source: 'CupertinoRadio(useCheckmarkStyle: true)',
    states: const [[], ['checked'], ['checked', 'disabled']],
    build: (states) => RadioGroup<int>(
      groupValue: states.contains('checked') ? 1 : 0,
      onChanged: ignore,
      child: CupertinoRadio<int>(value: 1, useCheckmarkStyle: true, enabled: !states.contains('disabled')),
    ),
  ),
  for (final (start, end) in [(true, true), (false, true), (true, false)])
    Spec(
      kind: 'picker-overlay',
      name: 'cap-${start ? 'start' : ''}${end ? 'end' : ''}',
      look: Look.cupertino,
      source: 'CupertinoPickerDefaultSelectionOverlay(capStartEdge: $start, capEndEdge: $end)',
      states: _enabled,
      numbers: {if (!start) 'open-start': 1, if (!end) 'open-end': 1},
      build: (_) => SizedBox(width: 120, height: 32, child: CupertinoPickerDefaultSelectionOverlay(capStartEdge: start, capEndEdge: end)),
    ),
  for (final (interval, divisions, subdivisions) in [(100.0, 2, 5), (60.0, 3, 2)])
    Spec(
      kind: 'grid-paper',
      name: '${interval.round()}-$divisions-$subdivisions',
      look: Look.material3,
      source: 'GridPaper(interval: $interval, divisions: $divisions, subdivisions: $subdivisions)',
      states: _enabled,
      numbers: {'interval': interval, 'divisions': divisions, 'subdivisions': subdivisions},
      content: const [{'block': {'width': 130, 'height': 130, 'color': '#ffffff'}}],
      build: (_) => GridPaper(interval: interval, divisions: divisions, subdivisions: subdivisions, child: const SizedBox.square(dimension: 130, child: ColoredBox(color: Color(0xffffffff)))),
    ),
];
