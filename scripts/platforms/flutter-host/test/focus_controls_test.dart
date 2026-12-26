// Horizontal focal-point movement and visible cursor corners. The existing
// capture harness supplies the identical environment for the size controls.
import 'dart:io';

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';

import 'host_test.dart' show loadFont;
import 'metric_controls_test.dart' show Sample, capture;
import 'metric_lengths_test.dart' show family, font, itemStyle;
import 'styles.dart' show block, blue, bytes, dp, element, green, red;

Sample horizontal(String scene, GlobalKey tile) {
  final bands = [
    for (final color in [blue, green, red]) block(color, 40, 80),
  ];
  final row = Row(
    mainAxisSize: MainAxisSize.min,
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [for (final (widget, _) in bands) widget],
  );
  final glass = RawMagnifier(
    key: tile,
    size: const Size(50, 20),
    focalPointOffset: Offset(
      scene == 'focusZero'
          ? 0
          : scene == 'focusLeft'
          ? -40
          : 40,
      26,
    ),
    magnificationScale: 1.5,
  );
  final text = DefaultTextStyle(style: itemStyle, child: glass);
  final positioned = Positioned(left: 35, top: 10, child: text);
  return (
    Stack(children: [row, positioned]),
    element(
      'Stack',
      const [],
      more: {'place': 'relative'},
      children: [
        element(
          'Row',
          [
            ['widgets.Flex.direction', row.direction.name],
            ['widgets.Flex.crossAxisAlignment', row.crossAxisAlignment.name],
          ],
          children: [for (final (_, part) in bands) part],
        ),
        element(
          'RawMagnifier',
          [
            ['widgets.SizedBox.width', glass.size.width, 'dp'],
            ['widgets.SizedBox.height', glass.size.height, 'dp'],
            [
              'widgets.RawMagnifier.focalPointOffset',
              {
                'dx': glass.focalPointOffset.dx,
                'dy': glass.focalPointOffset.dy,
              },
            ],
            [
              'widgets.RawMagnifier.magnificationScale',
              glass.magnificationScale,
            ],
            font(text.style),
          ],
          more: {
            'at': {'left': positioned.left, 'top': positioned.top},
          },
        ),
      ],
    ),
  );
}

Sample sample(
  String scene,
  GlobalKey tile,
  TextEditingController text,
  FocusNode focus,
) {
  if (scene.startsWith('focus')) return horizontal(scene, tile);
  final original = scene.startsWith('caretSmall');
  final radius = scene.endsWith('None')
      ? null
      : Radius.circular(
          original
              ? (scene.endsWith('Other') ? 1 : 3)
              : (scene.endsWith('Other') ? 6 : 10),
        );
  final field = EditableText(
    controller: text,
    focusNode: focus,
    autofocus: true,
    style: itemStyle,
    cursorColor: red,
    backgroundCursorColor: red,
    paintCursorAboveText: false,
    cursorWidth: original ? 7 : 24,
    cursorHeight: original ? 13 : 24,
    cursorRadius: radius,
  );
  final box = SizedBox(key: tile, width: 120, child: field);
  final corners = field.cursorRadius;
  return (
    box,
    element(
      'input',
      [
        ['widgets.SizedBox.width', box.width, 'dp'],
        font(field.style),
        ['material.TextField.cursorColor', bytes(field.cursorColor)],
        ['widgets.EditableText.cursorWidth', field.cursorWidth, 'dp'],
        ['widgets.EditableText.cursorHeight', field.cursorHeight, 'dp'],
        if (corners != null)
          [
            'widgets.EditableText.cursorRadius',
            {'x': dp(corners.x), 'y': dp(corners.y)},
          ],
        [
          'widgets.EditableText.paintCursorAboveText',
          field.paintCursorAboveText,
        ],
      ],
      more: {
        'value': text.text,
        'states': const ['focused'],
      },
    ),
  );
}

void main() {
  final out = Platform.environment['DUI_FOCUS_OUT'];
  if (out == null) return;
  TestWidgetsFlutterBinding.ensureInitialized();
  setUpAll(() async {
    await loadFont(family, [
      'DroidSansFallback.ttf',
    ], Platform.environment['DUI_DRAW_FONTS']!);
  });
  testWidgets('horizontal focus and circular cursor controls', (tester) async {
    addTearDown(() => tester.binding.setSurfaceSize(null));
    for (final (w, h) in [(390, 844), (1440, 920)]) {
      await tester.binding.setSurfaceSize(Size(w.toDouble(), h.toDouble()));
      final dir = Directory('$out/${w}x$h/controls')
        ..createSync(recursive: true);
      for (final scene in [
        'focusRight',
        'focusZero',
        'focusLeft',
        for (final prefix in ['caretSmall', 'caretRound'])
          for (final suffix in ['', 'None', 'Other']) '$prefix$suffix',
      ]) {
        await capture(tester, dir, scene, w, h, sample: sample);
      }
      for (final scene in [
        'caret',
        'caretNoWidth',
        'caretOtherWidth',
        'caretNoHeight',
        'caretOtherHeight',
        'left',
        'leftNoWidth',
        'leftOtherWidth',
      ]) {
        await capture(tester, dir, scene, w, h);
      }
    }
  });
}
