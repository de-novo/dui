// Copied into the existing Flutter reference package for an offline test.
import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';
import 'dart:ui' as ui;

import 'package:flutter/material.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';

import 'styles.dart' show element, style, roboto;

void main() {
  testWidgets('custom obscuring characters and their plain-text control', (
    tester,
  ) async {
    final out = Platform.environment['DUI_FLUTTER_OUT']!;
    final fonts = Platform.environment['DUI_FLUTTER_FONTS']!;
    await tester.runAsync(() async {
      final loader = FontLoader('Roboto');
      loader.addFont(
        File('$fonts/Roboto-Regular.ttf')
            .readAsBytes()
            .then(ByteData.sublistView),
      );
      await loader.load();
      await Directory('$out/pictures').create(recursive: true);
    });
    final cases = <String, Object>{};
    const text = 'Lantern42';
    for (final size in const [Size(390, 844), Size(1440, 920)]) {
      for (final scale in [1.0, 2.0]) {
        tester.view.devicePixelRatio = scale;
        tester.view.physicalSize = size * scale;
        for (final (name, hidden, mark) in [
          ('plain', false, '*'),
          ('star', true, '*'),
          ('hash', true, '#'),
        ]) {
          final id = '${size.width.toInt()}-$name';
          final boundary = GlobalKey();
          final field = GlobalKey();
          final controller = TextEditingController(text: text);
          final focus = FocusNode();
          final widget = EditableText(
            key: field,
            controller: controller,
            focusNode: focus,
            obscureText: hidden,
            obscuringCharacter: mark,
            style: roboto(28),
            cursorColor: Colors.black,
            backgroundCursorColor: Colors.black,
          );
          const margin = 32.0;
          final width = size.width - 2 * margin;
          await tester.pumpWidget(
            MaterialApp(
              home: RepaintBoundary(
                key: boundary,
                child: ColoredBox(
                  color: Colors.white,
                  child: Padding(
                    padding: const EdgeInsets.all(margin),
                    child: Align(
                      alignment: Alignment.topLeft,
                      child: SizedBox(width: width, child: widget),
                    ),
                  ),
                ),
              ),
            ),
          );
          await tester.pump();
          final rect = tester.getRect(find.byKey(field));
          final box = tester.renderObject<RenderRepaintBoundary>(
            find.byKey(boundary),
          );
          await tester.runAsync(() async {
            final image = await box.toImage(pixelRatio: scale);
            final png = (await image.toByteData(
              format: ui.ImageByteFormat.png,
            ))!;
            await File('$out/pictures/$id-light@${scale.toInt()}x.png')
                .writeAsBytes(png.buffer.asUint8List());
            image.dispose();
          });
          final tree = element(
            'input',
            [
              ['widgets.SizedBox.width', width, 'dp'],
              style(28),
              ['widgets.EditableText.obscureText', widget.obscureText],
              [
                'widgets.EditableText.obscuringCharacter',
                widget.obscuringCharacter,
              ],
            ],
            more: {'value': controller.text},
          );
          final frame = {'width': rect.width, 'height': rect.height};
          cases[id] = {
            'kind': 'style',
            'look': 'material3',
            'source': 'EditableText',
            'states': [],
            'margin': margin,
            'geometry': {'frame': frame},
            'scenes': {'light': {}},
            'parts': {
              'labels': [
                {
                  'text': hidden ? mark * text.length : text,
                  'frame': {
                    'x': rect.left - margin,
                    'y': rect.top - margin,
                    ...frame,
                  },
                },
              ],
            },
            'tree': tree,
          };
          await tester.pumpWidget(const SizedBox.shrink());
          controller.dispose();
          focus.dispose();
        }
      }
    }
    tester.view.resetDevicePixelRatio();
    tester.view.resetPhysicalSize();
    final result = {
      'schemaVersion': 1,
      'source':
          'Flutter EditableText, scripts/platforms/text-effects, ${Platform.environment["DUI_FLUTTER_VERSION"]}',
      'colors': {
        'surface': {'light': '#ffffff'},
      },
      'cases': cases,
    };
    await tester.runAsync(
      () => File('$out/measured.v1.json').writeAsString(jsonEncode(result)),
    );
  });
}
