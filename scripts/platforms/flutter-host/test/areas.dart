// The cases of a text field that is several lines tall, by its lines or by its hint, and of
// where its label stands then.
import 'package:flutter/material.dart' hide Ink;

import 'cases.dart';
import 'options.dart';

const _hint = 'A hint that is long enough for two lines of the field';
const _long = 'A text that is long enough to need three lines of the field when each of them shows all its words';

Widget _room({required bool isHugging, required Widget child}) =>
    isHugging ? IntrinsicWidth(child: child) : SizedBox(width: 240, child: child);

/// A field of 240dp. `lines` is null for one line, and `text` for an empty field. `most` is the
/// number of lines the field may grow to: as many as `lines` unless given, and 0 for any number.
/// A field that `isWide` or not is only as wide as what it holds, with its label or without.
Spec _area(
  String name, {
  bool isOutlined = false,
  int? lines = 3,
  int? most,
  String? label = 'Label',
  String? hint,
  String? text,
  bool onText = false,
  bool keepsHint = true,
  bool hasIcon = false,
  int hintLines = 1,
  bool? isWide,
  List<List<String>> states = const [[], ['focused']],
}) =>
    Spec(
      kind: 'text-field',
      variant: isOutlined ? 'outlined' : null,
      name: ['area', name].join('-'),
      look: Look.material3,
      source: 'TextField(minLines: $lines${most == null ? '' : ', maxLines: ${most == 0 ? null : most}'}, decoration: InputDecoration(alignLabelWithHint: $onText, maintainHintSize: $keepsHint, maintainLabelSize: ${isWide ?? false}${hint == null ? '' : ', hintText, hintMaxLines: $hintLines'}${hasIcon ? ', prefixIcon' : ''}))',
      states: states,
      numbers: {
        if (lines != null) 'lines': lines,
        if ((most ?? lines ?? 1) != 1) 'most-lines': most ?? lines!,
        if (onText) 'label-on-text': 1,
        if (!keepsHint) 'loose-hint': 1,
        if (isWide ?? false) 'label-wide': 1,
        if (hintLines != 1) 'hint-lines': hintLines,
      },
      content: [
        if (text != null) {'text': text, 'slot': 'text'},
        if (label != null) {'text': label, 'slot': 'label'},
        if (hint != null) {'text': hint, 'slot': 'placeholder'},
        if (hasIcon) const {'block': 24, 'slot': 'leading-icon'},
      ],
      build: (states) => _room(
        isHugging: isWide != null,
        child: TextField(
          autofocus: states.contains('focused'),
          showCursor: false,
          minLines: lines,
          maxLines: most == 0 ? null : most ?? lines ?? 1,
          controller: TextEditingController(text: text),
          decoration: InputDecoration(
            border: isOutlined ? const OutlineInputBorder() : null,
            labelText: label,
            hintText: hint,
            hintMaxLines: hintLines,
            alignLabelWithHint: onText,
            maintainHintSize: keepsHint,
            maintainLabelSize: isWide ?? false,
            prefixIcon: hasIcon ? const Center(widthFactor: 1, heightFactor: 1, child: Ink(24)) : null,
          ),
        ),
      ),
    );

final List<Spec> areaSpecs = [
  for (final isOutlined in [false, true]) ...[
    _area('empty', isOutlined: isOutlined),
    _area('on-text', isOutlined: isOutlined, onText: true),
    _area('filled', isOutlined: isOutlined, text: 'Ada'),
    _area('plain', isOutlined: isOutlined, label: null, text: 'Ada'),
    _area('hint', isOutlined: isOutlined, label: null, lines: null, hintLines: 2, hint: _hint),
    _area('hint-line', isOutlined: isOutlined, label: null, lines: null, hint: _hint),
    _area('hint-filled', isOutlined: isOutlined, label: null, lines: null, hintLines: 2, hint: _hint, text: 'Ada'),
    _area('hint-loose', isOutlined: isOutlined, label: null, lines: null, hintLines: 2, hint: _hint, text: 'Ada', keepsHint: false),
    _area('hint-label', isOutlined: isOutlined, lines: null, hintLines: 2, hint: _hint),
    for (final isWide in [true, false])
      _area(isWide ? 'wide-label' : 'any-label', isOutlined: isOutlined, lines: null, isWide: isWide, label: 'Family name', text: 'Ada'),
    _area('wordy', isOutlined: isOutlined, lines: null, label: _hint),
    _area('wordy-filled', isOutlined: isOutlined, lines: null, label: _hint, text: 'Ada'),
    _area('long', isOutlined: isOutlined, label: null, lines: null, text: _long),
    _area('long-label', isOutlined: isOutlined, lines: 1, most: 2, text: _long),
    _area('long-grown', isOutlined: isOutlined, label: null, lines: 1, most: 0, text: _long),
    _area('hint-on-text', isOutlined: isOutlined, lines: null, hintLines: 2, hint: _hint, onText: true),
  ],
  _area('icon', isOutlined: true, lines: null, hasIcon: true, text: 'Ada'),
  _area('icon-on-text', isOutlined: true, lines: null, hasIcon: true, onText: true, text: 'Ada'),
  _area('icon', lines: null, hasIcon: true, text: 'Ada'),
];
