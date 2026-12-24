// The cases the Flutter host draws: one widget of a kind, variant and look in a set of the
// model's states. A case's id is `<kind>[.<variant>][+<name>]-<look>[-<state>...]`, as the
// AppKit and UIKit hosts name theirs.
import 'package:flutter/cupertino.dart';
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';

import 'areas.dart';
import 'classics.dart';
import 'decorated.dart';
import 'entered.dart';
import 'entries.dart';
import 'options.dart';
import 'paged.dart';
import 'panels.dart';
import 'ranges.dart';
import 'routes.dart';
import 'search.dart';
import 'steps.dart';
import 'surfaces.dart';
import 'wheels.dart';
import 'tooltips.dart';
import 'words.dart';

/// The look a case is compared with: Flutter's Material 3 or Cupertino widgets.
enum Look { material3, cupertino }

typedef Piece = Map<String, Object>;

/// Texts in slots of the control.
List<Piece> written(Map<String, String> slots) => [for (final MapEntry(:key, :value) in slots.entries) {'text': value, 'slot': key}];

class Spec {
  const Spec({
    required this.kind,
    this.variant,
    this.size,
    this.name,
    required this.look,
    required this.source,
    required this.states,
    required this.build,
    this.texts = const {},
    this.content = const [],
    this.numbers = const {},
    this.inks = const {},
    this.window = const Size(800, 600),
    this.describes = false,
    this.raised = false,
    this.tree,
    this.margin = 8,
    this.touch,
    this.act,
  });

  final String kind;
  final String? variant;

  /// The size of the model that the arguments give.
  final String? size;

  /// What sets this case apart from others of the same kind and variant.
  final String? name;
  final Look look;

  /// The Flutter widget and the arguments that give the variant.
  final String source;

  /// The model's states that hold in each case of this spec, one list per case.
  final List<List<String>> states;

  /// The widget in the given states.
  final Widget Function(Set<String> states) build;
  final Map<String, Object> texts;

  /// What stands in the control, in the pieces of the other hosts: a text, a solid block or a
  /// control with content of its own, in a slot when it has one.
  final List<Piece> content;
  final Map<String, num> numbers;

  /// Rectangles of the widget, in its own coordinates, whose inks the host reads at 1x: the
  /// color most pixels have, and the most common one that differs from it.
  final Map<String, Rect> inks;

  /// The window the widget stands in, which decides between portrait and landscape.
  final Size window;

  /// Whether the host records every text and box the widget draws.
  final bool describes;

  /// Whether the case is the raised surface in the widget, such as a dialog without the room
  /// it keeps from the edges of the window.
  final bool raised;

  /// The elements of the model that stand for the widget, of a case that sets style values
  /// instead of drawing one control (styles.dart).
  final Piece Function()? tree;
  /// Points of window around the widget in the picture, more for one that draws outside itself.
  final double margin;

  /// Where a finger rests on the widget in the state `pressed`.
  final Offset? touch;

  /// What a hand does with the widget before the picture is taken.
  final Future<void> Function(WidgetTester)? act;
}

void noop() {}
void ignore(Object? _) {}

/// The model's interaction states as Flutter's widget states, for a states controller.
WidgetStatesController controller(Set<String> states) => WidgetStatesController({
      if (states.contains('pressed')) WidgetState.pressed,
      if (states.contains('hovered')) WidgetState.hovered,
      if (states.contains('focused')) WidgetState.focused,
    });

const buttonStates = [
  <String>[],
  ['disabled'],
  ['pressed'],
  ['hovered'],
  ['focused'],
];

Spec materialButton(String? variant, String source,
    Widget Function(VoidCallback?, WidgetStatesController, Widget) make) {
  return Spec(
    kind: 'button',
    variant: variant,
    look: Look.material3,
    source: source,
    states: buttonStates,
    texts: const {'content': 'Button'},
    build: (states) => make(states.contains('disabled') ? null : noop, controller(states), const Text('Button')),
  );
}

/// A width for widgets that take all the width they are given, as a container gives them.
Widget wide(Widget child) => SizedBox(width: 160, child: child);

final List<Spec> specs = [
  ...entrySpecs,
  ...enteredSpecs,
  ...decoratedSpecs,
  ...pagedSpecs,
  ...panelSpecs,
  ...searchSpecs,
  ...wheelSpecs,
  ...wordSpecs,
  ...tooltipSpecs,
  ...optionSpecs,
  ...rangeSpecs,
  ...routeSpecs,
  ...surfaceSpecs,
  ...classicSpecs,
  ...areaSpecs,
  ...stepSpecs,
  // Material 3.
  materialButton(null, 'FilledButton',
      (onPressed, states, child) => FilledButton(onPressed: onPressed, statesController: states, child: child)),
  materialButton('tonal', 'FilledButton.tonal',
      (onPressed, states, child) => FilledButton.tonal(onPressed: onPressed, statesController: states, child: child)),
  materialButton('elevated', 'ElevatedButton',
      (onPressed, states, child) => ElevatedButton(onPressed: onPressed, statesController: states, child: child)),
  materialButton('outlined', 'OutlinedButton',
      (onPressed, states, child) => OutlinedButton(onPressed: onPressed, statesController: states, child: child)),
  materialButton('text', 'TextButton',
      (onPressed, states, child) => TextButton(onPressed: onPressed, statesController: states, child: child)),
  Spec(
    kind: 'checkbox',
    look: Look.material3,
    source: 'Checkbox',
    states: const [
      [],
      ['checked'],
      ['mixed'],
      ['disabled'],
      ['checked', 'disabled'],
      ['error'],
      ['checked', 'error'],
    ],
    build: (states) => Checkbox(
      tristate: states.contains('mixed'),
      value: states.contains('mixed') ? null : states.contains('checked'),
      isError: states.contains('error'),
      onChanged: states.contains('disabled') ? null : ignore,
    ),
  ),
  Spec(
    kind: 'radio-button',
    look: Look.material3,
    source: 'Radio',
    states: const [
      [],
      ['checked'],
      ['disabled'],
      ['checked', 'disabled'],
    ],
    build: (states) => RadioGroup<int>(
      groupValue: states.contains('checked') ? 1 : 0,
      onChanged: ignore,
      child: Radio<int>(value: 1, enabled: !states.contains('disabled')),
    ),
  ),
  Spec(
    kind: 'switch',
    look: Look.material3,
    source: 'Switch',
    states: const [
      [],
      ['checked'],
      ['disabled'],
      ['checked', 'disabled'],
    ],
    build: (states) => Switch(
      value: states.contains('checked'),
      onChanged: states.contains('disabled') ? null : ignore,
    ),
  ),
  Spec(
    kind: 'slider',
    look: Look.material3,
    source: 'Slider',
    states: const [
      [],
      ['disabled'],
    ],
    numbers: const {'value': 0.25, 'minimum': 0, 'maximum': 1},
    build: (states) => wide(Slider(value: 0.25, onChanged: states.contains('disabled') ? null : ignore)),
  ),
  Spec(
    kind: 'progress-bar',
    look: Look.material3,
    source: 'LinearProgressIndicator',
    states: const [[]],
    numbers: const {'value': 0.4, 'minimum': 0, 'maximum': 1},
    build: (states) => wide(const LinearProgressIndicator(value: 0.4)),
  ),
  Spec(
    kind: 'progress-ring',
    look: Look.material3,
    source: 'CircularProgressIndicator',
    states: const [[]],
    numbers: const {'value': 0.4, 'minimum': 0, 'maximum': 1},
    build: (states) => const CircularProgressIndicator(value: 0.4),
  ),
  for (final outlined in [false, true])
    Spec(
      kind: 'text-field',
      variant: outlined ? 'outlined' : null,
      look: Look.material3,
      source: outlined ? 'TextField(decoration: OutlineInputBorder)' : 'TextField',
      states: const [
        [],
        ['disabled'],
        ['focused'],
      ],
      texts: const {'placeholder': 'Placeholder'},
      build: (states) => wide(TextField(
        enabled: !states.contains('disabled'),
        autofocus: states.contains('focused'),
        decoration: InputDecoration(
          hintText: 'Placeholder',
          border: outlined ? const OutlineInputBorder() : null,
        ),
      )),
    ),
  Spec(
    kind: 'segmented-control',
    look: Look.material3,
    source: 'SegmentedButton',
    states: const [
      [],
      ['disabled'],
    ],
    texts: const {
      'segments': ['One', 'Two', 'Three']
    },
    numbers: const {'index': 0},
    build: (states) => SegmentedButton<int>(
      segments: const [
        ButtonSegment(value: 0, label: Text('One')),
        ButtonSegment(value: 1, label: Text('Two')),
        ButtonSegment(value: 2, label: Text('Three')),
      ],
      selected: const {0},
      onSelectionChanged: states.contains('disabled') ? null : ignore,
    ),
  ),

  // Cupertino.
  for (final (variant, source) in [(null, 'CupertinoButton'), ('filled', 'CupertinoButton.filled'), ('tinted', 'CupertinoButton.tinted')])
    Spec(
      kind: 'button',
      variant: variant,
      look: Look.cupertino,
      source: source,
      states: const [
        [],
        ['disabled'],
      ],
      texts: const {'content': 'Button'},
      build: (states) {
        final onPressed = states.contains('disabled') ? null : noop;
        const child = Text('Button');
        return switch (variant) {
          'filled' => CupertinoButton.filled(onPressed: onPressed, child: child),
          'tinted' => CupertinoButton.tinted(onPressed: onPressed, child: child),
          _ => CupertinoButton(onPressed: onPressed, child: child),
        };
      },
    ),
  Spec(
    kind: 'checkbox',
    look: Look.cupertino,
    source: 'CupertinoCheckbox',
    states: const [
      [],
      ['checked'],
      ['mixed'],
      ['disabled'],
      ['checked', 'disabled'],
    ],
    // Inside the corners of the 14dp box in the middle of the 44dp target.
    inks: const {'box': Rect.fromLTWH(17, 17, 10, 10)},
    build: (states) => CupertinoCheckbox(
      tristate: states.contains('mixed'),
      value: states.contains('mixed') ? null : states.contains('checked'),
      onChanged: states.contains('disabled') ? null : ignore,
    ),
  ),
  Spec(
    kind: 'radio-button',
    look: Look.cupertino,
    source: 'CupertinoRadio',
    states: const [
      [],
      ['checked'],
      ['disabled'],
      ['checked', 'disabled'],
    ],
    // The ring left of the dot, inside its outline, and the dot in its middle.
    inks: const {'ring': Rect.fromLTWH(3, 7, 2, 4), 'dot': Rect.fromLTWH(8, 8, 2, 2)},
    build: (states) => RadioGroup<int>(
      groupValue: states.contains('checked') ? 1 : 0,
      onChanged: ignore,
      child: CupertinoRadio<int>(value: 1, enabled: !states.contains('disabled')),
    ),
  ),
  Spec(
    kind: 'switch',
    look: Look.cupertino,
    source: 'CupertinoSwitch',
    states: const [
      [],
      ['checked'],
      ['disabled'],
      ['checked', 'disabled'],
    ],
    build: (states) => CupertinoSwitch(
      value: states.contains('checked'),
      onChanged: states.contains('disabled') ? null : ignore,
    ),
  ),
  Spec(
    kind: 'slider',
    look: Look.cupertino,
    source: 'CupertinoSlider',
    states: const [
      [],
      ['disabled'],
    ],
    numbers: const {'value': 0.25, 'minimum': 0, 'maximum': 1},
    build: (states) => wide(CupertinoSlider(value: 0.25, onChanged: states.contains('disabled') ? null : ignore)),
  ),
  Spec(
    kind: 'text-field',
    look: Look.cupertino,
    source: 'CupertinoTextField',
    states: const [
      [],
      ['disabled'],
    ],
    texts: const {'placeholder': 'Placeholder'},
    build: (states) => wide(CupertinoTextField(enabled: !states.contains('disabled'), placeholder: 'Placeholder')),
  ),
  Spec(
    kind: 'search-field',
    look: Look.cupertino,
    source: 'CupertinoSearchTextField',
    states: const [[]],
    texts: const {'placeholder': 'Search'},
    build: (states) => wide(const CupertinoSearchTextField()),
  ),
  Spec(
    kind: 'segmented-control',
    look: Look.cupertino,
    source: 'CupertinoSlidingSegmentedControl',
    states: const [[]],
    texts: const {
      'segments': ['One', 'Two', 'Three']
    },
    numbers: const {'index': 0},
    build: (states) => CupertinoSlidingSegmentedControl<int>(
      groupValue: 0,
      children: const {0: Text('One'), 1: Text('Two'), 2: Text('Three')},
      onValueChanged: ignore,
    ),
  ),
];
