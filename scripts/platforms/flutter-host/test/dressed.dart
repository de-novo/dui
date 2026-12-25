// Controls with parts that the app gives a style, through Flutter's own arguments and themes. Each
// case names the widget with its arguments and style inputs, as the converter reads them.
import 'package:flutter/material.dart';

import 'cases.dart';
import 'styles.dart';

/// A style input as `[path, value, unit]`. The path stands without its library.
Piece _fact(Fact fact) {
  final [path, value!, ...unit] = fact;
  return {'path': 'material.$path', 'value': value is Color ? bytes(value) : value, if (unit.isNotEmpty) 'unit': unit.single!};
}

/// The face of a style that replaces the whole text style of the look. A device takes its own font
/// for a style without a family, and a test takes a font of boxes.
const face = 'Roboto';

/// An input that holds in one state of an item, or in every state without one of its own.
Piece stateFact(String path, Color color, [String? state]) => {
      'path': 'material.$path',
      'value': bytes(color),
      if (state != null) 'state': state,
    };

Object ink(Color color, [double? size]) => {
      'color': {'value': bytes(color)},
      if (size != null) 'fontSize': dp(size),
    };

Spec dressed(String name, Widget widget, String type, Map<String, Object?> arguments, List<Fact> facts, {double? width, bool raised = false, List<Piece> more = const [], Size window = const Size(800, 600)}) => Spec(
      kind: 'part',
      variant: name,
      look: Look.material3,
      source: '$type(${facts.map((fact) => fact.first).join(', ')})',
      states: const [<String>[]],
      raised: raised,
      window: window,
      build: (_) => width == null ? widget : SizedBox(width: width, child: widget),
      tree: () => {
        'type': 'material.$type',
        'arguments': arguments,
        'facts': [
          for (final fact in facts) _fact(fact),
          ...more,
          if (width != null) {'path': 'widgets.SizedBox.width', 'value': width, 'unit': 'dp'},
        ],
      },
    );

const _add = {
  'type': 'widgets.Icon',
  'arguments': {'icon': 'Icons.add'},
};

/// `BorderSide` with its own defaults.
Object side(Color color, double width) => {
      'color': {'value': bytes(color)},
      'width': dp(width),
      'style': {'value': 'solid'},
      'strokeAlign': {'value': BorderSide.strokeAlignInside},
    };

/// A field with these arguments of its decoration, and the inputs that dress its parts.
Spec _field(String name, InputDecoration decoration, Map<String, Object?> written, List<Fact> facts, {String text = 'Text'}) => dressed(
      name,
      Material(
        type: MaterialType.transparency,
        child: TextField(
          controller: TextEditingController(text: text),
          decoration: decoration,
        ),
      ),
      'TextField',
      {
        'controller': {
          'type': 'widgets.TextEditingController',
          'arguments': {'text': text},
        },
        'decoration': {'type': 'material.InputDecoration', 'arguments': written},
      },
      facts,
      width: 240,
    );

const _on = {'onChanged': true};
const _off = {'onChanged': null};

final dressedSpecs = [
  dressed('slider_whole', const Slider(value: 0.25, onChanged: ignore, activeColor: red, inactiveColor: green), 'Slider', {'value': 0.25, ..._on}, [
    ['Slider.activeColor', red],
    ['Slider.inactiveColor', green],
  ], width: 160),
  dressed('slider_thumb', const Slider(value: 0.25, onChanged: ignore, activeColor: red, thumbColor: blue), 'Slider', {'value': 0.25, ..._on}, [
    ['Slider.thumbColor', blue],
    ['Slider.activeColor', red],
  ], width: 160),
  dressed(
      'slider_theme',
      const SliderTheme(
        data: SliderThemeData(thumbColor: blue, activeTrackColor: red, inactiveTrackColor: sand, activeTickMarkColor: sand, inactiveTickMarkColor: green),
        child: Slider(value: 0.5, divisions: 4, onChanged: ignore),
      ),
      'Slider',
      {'value': 0.5, 'divisions': 4, ..._on},
      [
        ['SliderThemeData.thumbColor', blue],
        ['SliderThemeData.activeTrackColor', red],
        ['SliderThemeData.inactiveTrackColor', sand],
        ['SliderThemeData.activeTickMarkColor', sand],
        ['SliderThemeData.inactiveTickMarkColor', green],
      ],
      width: 160),
  dressed(
      'slider_off',
      const SliderTheme(
        data: SliderThemeData(thumbColor: green, disabledThumbColor: blue, disabledActiveTrackColor: red, disabledInactiveTrackColor: sand),
        child: Slider(value: 0.25, onChanged: null, activeColor: green),
      ),
      'Slider',
      {'value': 0.25, ..._off},
      [
        ['Slider.activeColor', green],
        ['SliderThemeData.thumbColor', green],
        ['SliderThemeData.disabledThumbColor', blue],
        ['SliderThemeData.disabledActiveTrackColor', red],
        ['SliderThemeData.disabledInactiveTrackColor', sand],
      ],
      width: 160),
  dressed('slider_loaded', const Slider(value: 0.25, secondaryTrackValue: 0.6, onChanged: ignore, secondaryActiveColor: red), 'Slider', {'value': 0.25, 'secondaryTrackValue': 0.6, ..._on}, [
    ['Slider.secondaryActiveColor', red],
  ], width: 160),
  dressed('switch_on', const Switch(value: true, onChanged: ignore, activeThumbColor: red), 'Switch', {'value': true, ..._on}, [
    ['Switch.activeThumbColor', red],
  ]),
  dressed('switch_track', const Switch(value: true, onChanged: ignore, activeThumbColor: sand, activeTrackColor: blue), 'Switch', {'value': true, ..._on}, [
    ['Switch.activeThumbColor', sand],
    ['Switch.activeTrackColor', blue],
  ]),
  dressed(
      'switch_edge',
      const Switch(value: false, onChanged: ignore, inactiveThumbColor: red, inactiveTrackColor: sand, trackOutlineColor: WidgetStatePropertyAll(blue), trackOutlineWidth: WidgetStatePropertyAll(4)),
      'Switch',
      {'value': false, ..._on},
      [
        ['Switch.inactiveThumbColor', red],
        ['Switch.inactiveTrackColor', sand],
        ['Switch.trackOutlineColor', blue],
        ['Switch.trackOutlineWidth', 4, 'dp'],
      ]),
  dressed(
      'switch_theme',
      const SwitchTheme(
        data: SwitchThemeData(thumbColor: WidgetStatePropertyAll(blue), trackColor: WidgetStatePropertyAll(sand)),
        child: Switch(value: true, onChanged: ignore, activeTrackColor: green),
      ),
      'Switch',
      {'value': true, ..._on},
      [
        ['SwitchThemeData.thumbColor', blue],
        ['SwitchThemeData.trackColor', sand],
        ['Switch.activeTrackColor', green],
      ]),
  dressed('switch_tile', const Material(type: MaterialType.transparency, child: SwitchListTile(value: true, onChanged: ignore, title: Text('Tile'), activeThumbColor: sand, activeTrackColor: red)),
      'SwitchListTile', {'value': true, 'title': 'Tile', ..._on}, [
    ['SwitchListTile.activeThumbColor', sand],
    ['SwitchListTile.activeTrackColor', red],
  ], width: 240),
  dressed('checkbox_on', const Checkbox(value: true, onChanged: ignore, activeColor: red, checkColor: sand), 'Checkbox', {'value': true, ..._on}, [
    ['Checkbox.activeColor', red],
    ['Checkbox.checkColor', sand],
  ]),
  dressed('radio_on', const RadioGroup<int>(groupValue: 1, onChanged: ignore, child: Radio<int>(value: 1, activeColor: red)), 'Radio', {'value': 1, 'groupValue': 1, ..._on}, [
    ['Radio.activeColor', red],
  ]),
  dressed(
      'chip_removed',
      Chip(label: const Text('Chip'), labelStyle: const TextStyle(color: red, fontSize: 18), deleteIconColor: blue, onDeleted: noop),
      'Chip',
      {'label': 'Chip', 'onDeleted': true},
      [
        ['Chip.labelStyle', ink(red, 18)],
        ['Chip.deleteIconColor', blue],
      ]),
  dressed(
      'chip_chosen',
      const ChipTheme(
        data: ChipThemeData(checkmarkColor: green, labelStyle: TextStyle(fontFamily: face, color: red)),
        child: FilterChip(label: Text('Chip'), selected: true, onSelected: ignore, checkmarkColor: blue),
      ),
      'FilterChip',
      {'label': 'Chip', 'selected': true, 'onSelected': true},
      [
        ['ChipThemeData.checkmarkColor', green],
        ['ChipThemeData.labelStyle', ink(red)],
        ['FilterChip.checkmarkColor', blue],
      ]),
  dressed('tile_colors', const Material(type: MaterialType.transparency, child: ListTile(title: Text('Tile'), subtitle: Text('More'), trailing: Text('9'), textColor: red)), 'ListTile',
      {'title': 'Tile', 'subtitle': 'More', 'trailing': '9'}, [
    ['ListTile.textColor', red],
  ], width: 240),
  dressed(
      'tile_styles',
      const Material(
        type: MaterialType.transparency,
        child: ListTile(
          title: Text('Tile'),
          subtitle: Text('More'),
          trailing: Text('9'),
          titleTextStyle: TextStyle(fontFamily: face, color: red, fontSize: 20),
          subtitleTextStyle: TextStyle(fontFamily: face, color: green, fontSize: 12),
          leadingAndTrailingTextStyle: TextStyle(fontFamily: face, color: blue, fontSize: 16),
        ),
      ),
      'ListTile',
      {'title': 'Tile', 'subtitle': 'More', 'trailing': '9'},
      [
        ['ListTile.titleTextStyle', ink(red, 20)],
        ['ListTile.subtitleTextStyle', ink(green, 12)],
        ['ListTile.leadingAndTrailingTextStyle', ink(blue, 16)],
      ],
      width: 240),
  dressed(
    'switch_icon',
    const Switch(
      value: true,
      onChanged: ignore,
      thumbIcon: WidgetStatePropertyAll(Icon(Icons.add, color: red)),
    ),
    'Switch',
    {
      'value': true,
      ..._on,
      'thumbIcon': {
        ..._add,
        'facts': [
          {'path': 'widgets.Icon.color', 'value': bytes(red)},
        ],
      },
    },
    const [],
  ),
  dressed(
    'checkbox_off',
    const Checkbox(
      value: false,
      onChanged: ignore,
      activeColor: red,
      side: BorderSide(color: blue, width: 3),
    ),
    'Checkbox',
    {'value': false, ..._on},
    [
      ['Checkbox.activeColor', red],
      ['Checkbox.side', side(blue, 3)],
    ],
  ),
  dressed(
    'checkbox_disabled',
    const Checkbox(value: true, onChanged: null, activeColor: red, checkColor: sand),
    'Checkbox',
    {'value': true, ..._off},
    [
      ['Checkbox.activeColor', red],
      ['Checkbox.checkColor', sand],
    ],
  ),
  dressed(
    'chip_avatar',
    const Chip(
      avatar: Icon(Icons.add),
      label: Text('Chip'),
      iconTheme: IconThemeData(color: red),
      backgroundColor: sand,
      side: BorderSide(color: blue),
    ),
    'Chip',
    {'label': 'Chip', 'avatar': _add},
    [
      ['Chip.iconTheme', ink(red)],
      ['Chip.backgroundColor', sand],
      ['Chip.side', side(blue, 1)],
    ],
  ),
  dressed(
    'tile_icons',
    const Material(
      type: MaterialType.transparency,
      child: ListTile(leading: Icon(Icons.add), title: Text('Tile'), trailing: Icon(Icons.add), iconColor: red),
    ),
    'ListTile',
    {'leading': _add, 'title': 'Tile', 'trailing': _add},
    [
      ['ListTile.iconColor', red],
    ],
    width: 240,
  ),
  dressed(
    'tile_selected',
    const Material(
      type: MaterialType.transparency,
      child: ListTile(selected: true, leading: Icon(Icons.add), title: Text('Tile'), selectedColor: green, iconColor: red),
    ),
    'ListTile',
    {'selected': true, 'leading': _add, 'title': 'Tile'},
    [
      ['ListTile.selectedColor', green],
      ['ListTile.iconColor', red],
    ],
    width: 240,
  ),
  _field(
    'field_texts',
    const InputDecoration(
      labelText: 'Name',
      helperText: 'More',
      prefixText: r'$',
      suffixText: 'kg',
      counterText: '3',
      floatingLabelStyle: TextStyle(color: red),
      helperStyle: TextStyle(color: green),
      prefixStyle: TextStyle(color: blue),
      suffixStyle: TextStyle(color: red),
      counterStyle: TextStyle(color: blue),
    ),
    {'labelText': 'Name', 'helperText': 'More', 'prefixText': r'$', 'suffixText': 'kg', 'counterText': '3'},
    [
      ['InputDecoration.floatingLabelStyle', ink(red)],
      ['InputDecoration.helperStyle', ink(green)],
      ['InputDecoration.prefixStyle', ink(blue)],
      ['InputDecoration.suffixStyle', ink(red)],
      ['InputDecoration.counterStyle', ink(blue)],
    ],
  ),
  _field(
    'field_hint',
    const InputDecoration(
      hintText: 'Hint',
      hintStyle: TextStyle(color: red),
    ),
    {'hintText': 'Hint'},
    [
      ['InputDecoration.hintStyle', ink(red)],
    ],
    text: '',
  ),
  _field(
    'field_label',
    const InputDecoration(
      labelText: 'Name',
      labelStyle: TextStyle(color: red),
    ),
    {'labelText': 'Name'},
    [
      ['InputDecoration.labelStyle', ink(red)],
    ],
    text: '',
  ),
  _field(
    'field_error',
    const InputDecoration(
      errorText: 'Wrong',
      errorStyle: TextStyle(color: blue),
    ),
    {'errorText': 'Wrong'},
    [
      ['InputDecoration.errorStyle', ink(blue)],
    ],
  ),
  _field(
    'field_icons',
    const InputDecoration(prefixIcon: Icon(Icons.add), suffixIcon: Icon(Icons.add), prefixIconColor: red, suffixIconColor: blue),
    {'prefixIcon': _add, 'suffixIcon': _add},
    [
      ['InputDecoration.prefixIconColor', red],
      ['InputDecoration.suffixIconColor', blue],
    ],
  ),
  dressed(
    'bar',
    SizedBox(
      height: 56,
      child: AppBar(
        automaticallyImplyLeading: false,
        leading: const Icon(Icons.add),
        title: const Text('Inbox'),
        actions: const [Icon(Icons.add)],
        iconTheme: const IconThemeData(color: red),
        actionsIconTheme: const IconThemeData(color: blue),
        titleTextStyle: const TextStyle(fontFamily: face, color: green, fontSize: 20),
      ),
    ),
    'AppBar',
    {
      'automaticallyImplyLeading': false,
      'leading': _add,
      'title': 'Inbox',
      'actions': const [_add],
    },
    [
      ['AppBar.iconTheme', ink(red)],
      ['AppBar.actionsIconTheme', ink(blue)],
      ['AppBar.titleTextStyle', ink(green, 20)],
    ],
    width: 360,
  ),
  dressed('progress_line', const LinearProgressIndicator(value: 0.4, color: red, backgroundColor: sand), 'LinearProgressIndicator', {'value': 0.4}, [
    ['LinearProgressIndicator.color', red],
    ['LinearProgressIndicator.backgroundColor', sand],
  ], width: 160),
  dressed('progress_ring', const CircularProgressIndicator(value: 0.4, color: red, backgroundColor: sand), 'CircularProgressIndicator', {'value': 0.4}, [
    ['CircularProgressIndicator.color', red],
    ['CircularProgressIndicator.backgroundColor', sand],
  ]),
  dressed('divider', const Divider(color: red, thickness: 4, indent: 10, endIndent: 20), 'Divider', const {}, [
    ['Divider.color', red],
    ['Divider.thickness', 4, 'dp'],
    ['Divider.indent', 10, 'dp'],
    ['Divider.endIndent', 20, 'dp'],
  ], width: 160),
  dressed('toggles', ToggleButtons(isSelected: const [true, false], onPressed: ignore, color: blue, selectedColor: sand, fillColor: red, children: const [Text('A'), Text('B')]), 'ToggleButtons', {
    'isSelected': [true, false],
    'onPressed': true,
    'children': ['A', 'B'],
  }, [
    ['ToggleButtons.color', blue],
    ['ToggleButtons.selectedColor', sand],
    ['ToggleButtons.fillColor', red],
  ]),
  dressed(
    'divider_plain',
    const Divider(),
    'Divider',
    const {},
    const [],
    width: 160,
  ),
  dressed(
    'button_text',
    const TextButton(
      onPressed: noop,
      style: ButtonStyle(textStyle: WidgetStatePropertyAll(TextStyle(fontFamily: face, fontSize: 20))),
      child: Text('Go'),
    ),
    'TextButton',
    {'child': 'Go', 'onPressed': true},
    [
      ['ButtonStyle.textStyle', {'fontSize': dp(20)}],
    ],
  ),
  dressed(
    'slider_sizes',
    SliderTheme(
      data: SliderThemeData(trackHeight: 10, thumbShape: RoundSliderThumbShape(enabledThumbRadius: 14)),
      child: const Slider(value: 0.25, onChanged: ignore),
    ),
    'Slider',
    {'value': 0.25, ..._on},
    [
      ['SliderThemeData.trackHeight', 10, 'dp'],
      ['RoundSliderThumbShape.enabledThumbRadius', 14, 'dp'],
    ],
    width: 160,
  ),
];
