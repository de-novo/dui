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

Object _ink(Color color, [double? size]) => {
      'color': {'value': bytes(color)},
      if (size != null) 'fontSize': dp(size),
    };

Spec _dressed(String name, Widget widget, String type, Map<String, Object?> arguments, List<Fact> facts, {double? width}) => Spec(
      kind: 'part',
      variant: name,
      look: Look.material3,
      source: '$type(${facts.map((fact) => fact.first).join(', ')})',
      states: const [<String>[]],
      build: (_) => width == null ? widget : SizedBox(width: width, child: widget),
      tree: () => {
        'type': 'material.$type',
        'arguments': arguments,
        'facts': [
          for (final fact in facts) _fact(fact),
          if (width != null) {'path': 'widgets.SizedBox.width', 'value': width, 'unit': 'dp'},
        ],
      },
    );

const _add = {
  'type': 'widgets.Icon',
  'arguments': {'icon': 'Icons.add'},
};

/// `BorderSide` with its own defaults.
Object _side(Color color, double width) => {
      'color': {'value': bytes(color)},
      'width': dp(width),
      'style': {'value': 'solid'},
      'strokeAlign': {'value': BorderSide.strokeAlignInside},
    };

/// A field with these arguments of its decoration, and the inputs that dress its parts.
Spec _field(String name, InputDecoration decoration, Map<String, Object?> written, List<Fact> facts, {String text = 'Text'}) => _dressed(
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
  _dressed('slider_whole', const Slider(value: 0.25, onChanged: ignore, activeColor: red, inactiveColor: green), 'Slider', {'value': 0.25, ..._on}, [
    ['Slider.activeColor', red],
    ['Slider.inactiveColor', green],
  ], width: 160),
  _dressed('slider_thumb', const Slider(value: 0.25, onChanged: ignore, activeColor: red, thumbColor: blue), 'Slider', {'value': 0.25, ..._on}, [
    ['Slider.thumbColor', blue],
    ['Slider.activeColor', red],
  ], width: 160),
  _dressed(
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
  _dressed(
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
  _dressed('slider_loaded', const Slider(value: 0.25, secondaryTrackValue: 0.6, onChanged: ignore, secondaryActiveColor: red), 'Slider', {'value': 0.25, 'secondaryTrackValue': 0.6, ..._on}, [
    ['Slider.secondaryActiveColor', red],
  ], width: 160),
  _dressed('switch_on', const Switch(value: true, onChanged: ignore, activeThumbColor: red), 'Switch', {'value': true, ..._on}, [
    ['Switch.activeThumbColor', red],
  ]),
  _dressed('switch_track', const Switch(value: true, onChanged: ignore, activeThumbColor: sand, activeTrackColor: blue), 'Switch', {'value': true, ..._on}, [
    ['Switch.activeThumbColor', sand],
    ['Switch.activeTrackColor', blue],
  ]),
  _dressed(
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
  _dressed(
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
  _dressed('switch_tile', const Material(type: MaterialType.transparency, child: SwitchListTile(value: true, onChanged: ignore, title: Text('Tile'), activeThumbColor: sand, activeTrackColor: red)),
      'SwitchListTile', {'value': true, 'title': 'Tile', ..._on}, [
    ['SwitchListTile.activeThumbColor', sand],
    ['SwitchListTile.activeTrackColor', red],
  ], width: 240),
  _dressed('checkbox_on', const Checkbox(value: true, onChanged: ignore, activeColor: red, checkColor: sand), 'Checkbox', {'value': true, ..._on}, [
    ['Checkbox.activeColor', red],
    ['Checkbox.checkColor', sand],
  ]),
  _dressed('radio_on', const RadioGroup<int>(groupValue: 1, onChanged: ignore, child: Radio<int>(value: 1, activeColor: red)), 'Radio', {'value': 1, 'groupValue': 1, ..._on}, [
    ['Radio.activeColor', red],
  ]),
  _dressed(
      'chip_removed',
      Chip(label: const Text('Chip'), labelStyle: const TextStyle(color: red, fontSize: 18), deleteIconColor: blue, onDeleted: noop),
      'Chip',
      {'label': 'Chip', 'onDeleted': true},
      [
        ['Chip.labelStyle', _ink(red, 18)],
        ['Chip.deleteIconColor', blue],
      ]),
  _dressed(
      'chip_chosen',
      const ChipTheme(
        data: ChipThemeData(checkmarkColor: green, labelStyle: TextStyle(color: red)),
        child: FilterChip(label: Text('Chip'), selected: true, onSelected: ignore, checkmarkColor: blue),
      ),
      'FilterChip',
      {'label': 'Chip', 'selected': true, 'onSelected': true},
      [
        ['ChipThemeData.checkmarkColor', green],
        ['ChipThemeData.labelStyle', _ink(red)],
        ['FilterChip.checkmarkColor', blue],
      ]),
  _dressed('tile_colors', const Material(type: MaterialType.transparency, child: ListTile(title: Text('Tile'), subtitle: Text('More'), trailing: Text('9'), textColor: red)), 'ListTile',
      {'title': 'Tile', 'subtitle': 'More', 'trailing': '9'}, [
    ['ListTile.textColor', red],
  ], width: 240),
  _dressed(
      'tile_styles',
      const Material(
        type: MaterialType.transparency,
        child: ListTile(
          title: Text('Tile'),
          subtitle: Text('More'),
          trailing: Text('9'),
          titleTextStyle: TextStyle(color: red, fontSize: 20),
          subtitleTextStyle: TextStyle(color: green, fontSize: 12),
          leadingAndTrailingTextStyle: TextStyle(color: blue, fontSize: 16),
        ),
      ),
      'ListTile',
      {'title': 'Tile', 'subtitle': 'More', 'trailing': '9'},
      [
        ['ListTile.titleTextStyle', _ink(red, 20)],
        ['ListTile.subtitleTextStyle', _ink(green, 12)],
        ['ListTile.leadingAndTrailingTextStyle', _ink(blue, 16)],
      ],
      width: 240),
  _dressed(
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
  _dressed(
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
      ['Checkbox.side', _side(blue, 3)],
    ],
  ),
  _dressed(
    'checkbox_disabled',
    const Checkbox(value: true, onChanged: null, activeColor: red, checkColor: sand),
    'Checkbox',
    {'value': true, ..._off},
    [
      ['Checkbox.activeColor', red],
      ['Checkbox.checkColor', sand],
    ],
  ),
  _dressed(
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
      ['Chip.iconTheme', _ink(red)],
      ['Chip.backgroundColor', sand],
      ['Chip.side', _side(blue, 1)],
    ],
  ),
  _dressed(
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
  _dressed(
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
      ['InputDecoration.floatingLabelStyle', _ink(red)],
      ['InputDecoration.helperStyle', _ink(green)],
      ['InputDecoration.prefixStyle', _ink(blue)],
      ['InputDecoration.suffixStyle', _ink(red)],
      ['InputDecoration.counterStyle', _ink(blue)],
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
      ['InputDecoration.hintStyle', _ink(red)],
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
      ['InputDecoration.labelStyle', _ink(red)],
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
      ['InputDecoration.errorStyle', _ink(blue)],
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
  _dressed(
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
        titleTextStyle: const TextStyle(color: green, fontSize: 20),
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
      ['AppBar.iconTheme', _ink(red)],
      ['AppBar.actionsIconTheme', _ink(blue)],
      ['AppBar.titleTextStyle', _ink(green, 20)],
    ],
    width: 360,
  ),
  _dressed('progress_line', const LinearProgressIndicator(value: 0.4, color: red, backgroundColor: sand), 'LinearProgressIndicator', {'value': 0.4}, [
    ['LinearProgressIndicator.color', red],
    ['LinearProgressIndicator.backgroundColor', sand],
  ], width: 160),
  _dressed('progress_ring', const CircularProgressIndicator(value: 0.4, color: red, backgroundColor: sand), 'CircularProgressIndicator', {'value': 0.4}, [
    ['CircularProgressIndicator.color', red],
    ['CircularProgressIndicator.backgroundColor', sand],
  ]),
  _dressed('divider', const Divider(color: red, thickness: 4, indent: 10, endIndent: 20), 'Divider', const {}, [
    ['Divider.color', red],
    ['Divider.thickness', 4, 'dp'],
    ['Divider.indent', 10, 'dp'],
    ['Divider.endIndent', 20, 'dp'],
  ], width: 160),
  _dressed('toggles', ToggleButtons(isSelected: const [true, false], onPressed: ignore, color: blue, selectedColor: sand, fillColor: red, children: const [Text('A'), Text('B')]), 'ToggleButtons', {
    'isSelected': [true, false],
    'onPressed': true,
    'children': ['A', 'B'],
  }, [
    ['ToggleButtons.color', blue],
    ['ToggleButtons.selectedColor', sand],
    ['ToggleButtons.fillColor', red],
  ]),
];
