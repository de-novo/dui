// Keep the public constructor's defaults separate from authored values.
// Selection is collapsed at the start for every layer comparison.
import 'dart:convert';
import 'dart:io';

import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';

import 'caret_controls_test.dart' show Probe, capture, fieldFor;
import 'host_test.dart' show loadFont;
import 'metric_lengths_test.dart' show family;

Iterable<Probe> layers() sync* {
  for (final size in [20.0, 32.0]) {
    for (final (label, text) in [
      ('latin', 'H'),
      ('block', '█'),
      ('square', '■'),
      ('cjk', '水'),
    ]) {
      for (final (kind, above) in [
        ('implicit', null),
        ('over', true),
        ('under', false),
      ]) {
        yield Probe(
          '$label-$kind',
          size,
          value: text,
          width: size / 2,
          above: above,
        );
      }
    }
  }
}

void saveDefaults(Directory dir) {
  final controller = TextEditingController();
  final focus = FocusNode();
  final defaults = fieldFor(const Probe('implicit', 20), controller, focus);
  File('${dir.path}/defaults.json').writeAsStringSync(
    jsonEncode([
      {
        'path': 'widgets.EditableText.cursorWidth',
        'value': defaults.cursorWidth,
        'unit': 'dp',
      },
      {
        'path': 'widgets.EditableText.paintCursorAboveText',
        'value': defaults.paintCursorAboveText,
      },
    ]),
  );
  controller.dispose();
  focus.dispose();
}

void main() {
  final out = Platform.environment['DUI_CARET_LAYERS_OUT'];
  if (out == null) return;
  TestWidgetsFlutterBinding.ensureInitialized();
  setUpAll(() async {
    await loadFont(family, [
      'DroidSansFallback.ttf',
    ], Platform.environment['DUI_DRAW_FONTS']!);
  });
  testWidgets('EditableText layer at each device ratio', (tester) async {
    addTearDown(tester.view.resetDevicePixelRatio);
    addTearDown(() => tester.binding.setSurfaceSize(null));
    for (final (w, h) in [(390, 844), (1440, 920)]) {
      for (final dpr in [1, 2]) {
        tester.view.devicePixelRatio = dpr.toDouble();
        await tester.binding.setSurfaceSize(Size(w.toDouble(), h.toDouble()));
        final dir = Directory('$out/${w}x$h/$dpr')..createSync(recursive: true);
        saveDefaults(dir);
        for (final p in layers()) {
          await capture(tester, p, dir, w, h, dpr);
        }
      }
    }
  }, timeout: const Timeout(Duration(minutes: 5)));
}
