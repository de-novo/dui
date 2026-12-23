// The cases of sliders and progress indicators: the drawings of 2023 and 2024, the shapes that a
// theme gives a slider, its tick marks and its value label.
import 'package:flutter/material.dart';

import 'cases.dart';

Widget _wide(Widget child) => SizedBox(width: 200, child: child);

/// The value label of a slider is a part of the nearest overlay.
Widget _over(Widget child) => _wide(
      Overlay.wrap(clipBehavior: Clip.none, child: Align(alignment: Alignment.topLeft, heightFactor: 1, child: child)),
    );

const _range = {'minimum': 0, 'maximum': 1};
const _year2024 = {'year-2024': 1, 'track-height': 16, 'track-inset': 8, 'tick-radius': 2};
const _ring2024 = {'year-2024': 1};
const _plain = [<String>[], ['disabled']];

/// The shapes and lengths of a slider theme, with the numbers of the model that stand for them.
final _shapes = <String, (SliderThemeData, Map<String, num>)>{
  'rectangular': (const SliderThemeData(trackShape: RectangularSliderTrackShape(), rangeTrackShape: RectangularRangeSliderTrackShape()), {'track-rectangular': 1}),
  'small': (
    const SliderThemeData(
      thumbShape: RoundSliderThumbShape(enabledThumbRadius: 6, elevation: 0),
      rangeThumbShape: RoundRangeSliderThumbShape(enabledThumbRadius: 6, elevation: 0),
      overlayShape: RoundSliderOverlayShape(overlayRadius: 14),
    ),
    {'thumb-round': 1, 'thumb-radius': 6, 'thumb-elevation': 0, 'overlay-radius': 14}
  ),
  'bare': (SliderThemeData(overlayShape: SliderComponentShape.noOverlay), {'overlay-radius': 0}),
};
final _newShapes = <String, (SliderThemeData, Map<String, num>)>{
  'rounded': (const SliderThemeData(trackShape: RoundedRectSliderTrackShape(), rangeTrackShape: RoundedRectRangeSliderTrackShape()), {'track-rounded': 1}),
  'round': (const SliderThemeData(thumbShape: RoundSliderThumbShape(), rangeThumbShape: RoundRangeSliderThumbShape()), {'thumb-round': 1}),
  'close': (const SliderThemeData(trackGap: 3), {'track-gap': 3}),
  'bare': (SliderThemeData(overlayShape: SliderComponentShape.noOverlay), {'overlay-radius': 0}),
};

/// A slider and a range slider in one theme.
List<Spec> _both(String? name, String source, {SliderThemeData theme = const SliderThemeData(), Map<String, num> numbers = const {}, bool? year2023, int? divisions, double value = 0.5, List<List<String>> states = _plain}) => [
      for (final isRange in [false, true])
        Spec(
          kind: isRange ? 'range-slider' : 'slider',
          name: [?name, if (year2023 == false) '2024'].join('-'),
          look: Look.material3,
          source: '${isRange ? 'RangeSlider' : 'Slider'}($source)',
          states: states,
          numbers: {..._range, 'value': isRange ? 0.75 : value, if (isRange) 'start': 0.25, if (divisions != null) 'steps': divisions - 1, if (year2023 == false) ..._year2024, ...numbers},
          build: (states) {
            final onChanged = states.contains('disabled') ? null : ignore;
            return _wide(SliderTheme(
              data: theme,
              child: isRange
                  ? RangeSlider(values: const RangeValues(0.25, 0.75), divisions: divisions, onChanged: onChanged, year2023: year2023)
                  : Slider(value: value, divisions: divisions, onChanged: onChanged, year2023: year2023),
            ));
          },
        ),
    ];

/// The label that a slider shows above its handle while a finger rests on it.
Spec _label(String name, {bool? year2023, SliderComponentShape? shape, Map<String, num> numbers = const {}}) => Spec(
      kind: 'slider',
      name: name,
      look: Look.material3,
      source: 'Slider(label, divisions, year2023: $year2023)',
      states: const [['focused'], ['pressed']],
      margin: 48,
      touch: const Offset(100, 24),
      numbers: {..._range, 'value': 0.5, 'steps': 3, if (year2023 == false) ..._year2024, ...numbers},
      content: const [{'text': '5000', 'slot': 'label'}],
      build: (states) => _over(SliderTheme(
        data: SliderThemeData(valueIndicatorShape: shape),
        child: Slider(key: UniqueKey(), autofocus: states.contains('focused'), value: 0.5, divisions: 4, label: '5000', onChanged: ignore, year2023: year2023),
      )),
    );

/// The two labels of a range slider.
Spec _labels(String name, {bool? year2023, Map<String, num> numbers = const {}}) => Spec(
      kind: 'range-slider',
      name: name,
      look: Look.material3,
      source: 'RangeSlider(labels, divisions, year2023: $year2023)',
      states: const [['pressed']],
      margin: 48,
      touch: const Offset(62, 24),
      numbers: {..._range, 'start': 0.25, 'value': 0.75, 'steps': 3, if (year2023 == false) ..._year2024, ...numbers},
      content: const [{'text': '25', 'slot': 'start-label'}, {'text': '75', 'slot': 'label'}],
      build: (_) => _over(RangeSlider(key: UniqueKey(), values: const RangeValues(0.25, 0.75), divisions: 4, labels: const RangeLabels('25', '75'), onChanged: ignore, year2023: year2023)),
    );

final List<Spec> rangeSpecs = [
  ..._both('half', 'value: 0.5'),
  ..._both(null, 'year2023: false', year2023: false),
  ..._both('steps', 'divisions: 4', divisions: 4),
  ..._both('steps', 'divisions: 4, year2023: false', divisions: 4, year2023: false),
  for (final MapEntry(key: name, value: (theme, numbers)) in _shapes.entries) ..._both(name, 'SliderTheme $name', theme: theme, numbers: numbers, divisions: name == 'rectangular' ? 4 : null),
  for (final MapEntry(key: name, value: (theme, numbers)) in _newShapes.entries) ..._both(name, 'SliderTheme $name, year2023: false', theme: theme, numbers: numbers, year2023: false, states: name == 'round' ? const [[]] : _plain),
  for (final end in [0.0, 1.0])
    Spec(
      kind: 'slider',
      name: 'end-${end.toInt()}-2024',
      look: Look.material3,
      source: 'Slider(value: $end, year2023: false)',
      states: const [[]],
      numbers: {..._range, ..._year2024, 'value': end},
      build: (_) => _wide(Slider(value: end, onChanged: ignore, year2023: false)),
    ),
  Spec(
    kind: 'slider',
    name: 'secondary-2024',
    look: Look.material3,
    source: 'Slider(secondaryTrackValue, year2023: false)',
    states: _plain,
    numbers: const {..._range, ..._year2024, 'value': 0.25, 'secondary': 0.6},
    build: (states) => _wide(Slider(value: 0.25, secondaryTrackValue: 0.6, onChanged: states.contains('disabled') ? null : ignore, year2023: false)),
  ),
  Spec(
    kind: 'slider',
    name: 'unmarked',
    look: Look.material3,
    source: 'SliderTheme(tickMarkShape: noTickMark, thumbShape: noThumb)',
    states: const [[]],
    numbers: const {..._range, 'value': 0.5, 'steps': 3, 'ticks-none': 1, 'thumb-none': 1},
    build: (_) => _wide(SliderTheme(
      data: SliderThemeData(tickMarkShape: SliderTickMarkShape.noTickMark, thumbShape: SliderComponentShape.noThumb),
      child: const Slider(value: 0.5, divisions: 4, onChanged: ignore),
    )),
  ),
  _labels('labels'),
  _labels('labels-2024', year2023: false),
  _label('label'),
  _label('label-2024', year2023: false),
  _label('label-box', shape: const RectangularSliderValueIndicatorShape(), numbers: const {'label-box': 1}),
  for (final value in [0.0, 0.4, 0.95]) ...[
    Spec(
      kind: 'progress-bar',
      name: '2024-${(value * 100).round()}',
      look: Look.material3,
      source: 'LinearProgressIndicator(value: $value, year2023: false)',
      states: const [[]],
      numbers: {..._range, ..._ring2024, 'value': value},
      build: (_) => _wide(LinearProgressIndicator(value: value, year2023: false)),
    ),
    Spec(
      kind: 'progress-ring',
      name: '2024-${(value * 100).round()}',
      look: Look.material3,
      source: 'CircularProgressIndicator(value: $value, year2023: false)',
      states: const [[]],
      numbers: {..._range, ..._ring2024, 'value': value},
      build: (_) => CircularProgressIndicator(value: value, year2023: false),
    ),
  ],
  for (final gap in [0.0, 8.0]) ...[
    Spec(
      kind: 'progress-bar',
      name: '2024-gap-${gap.round()}',
      look: Look.material3,
      source: 'LinearProgressIndicator(trackGap: $gap, year2023: false)',
      states: const [[]],
      numbers: {..._range, ..._ring2024, 'value': 0.4, 'track-gap': gap},
      build: (_) => _wide(LinearProgressIndicator(value: 0.4, trackGap: gap, year2023: false)),
    ),
    Spec(
      kind: 'progress-ring',
      name: '2024-gap-${gap.round()}',
      look: Look.material3,
      source: 'CircularProgressIndicator(trackGap: $gap, year2023: false)',
      states: const [[]],
      numbers: {..._range, ..._ring2024, 'value': 0.4, 'track-gap': gap},
      build: (_) => CircularProgressIndicator(value: 0.4, trackGap: gap, year2023: false),
    ),
  ],
];
