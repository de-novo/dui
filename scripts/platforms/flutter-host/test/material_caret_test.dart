// The public TextField control path, including its decoration and real
// controller. Omission invokes the constructor without cursorWidth.
import 'dart:convert';
import 'dart:io';
import 'dart:ui' as ui;

import 'package:flutter/material.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';

import 'metric_lengths_test.dart' show family, font, rootStyle;
import 'host_test.dart' show loadFont;
import 'styles.dart' show bytes, red;

void saveFacts(String path, TextField field, ThemeData theme, bool authored) {
  final controller = field.controller!;
  final selection = controller.selection;
  final args = {
    'hasFocus': field.focusNode!.hasFocus,
    'enabled': field.enabled,
    'controller': {
      'type': 'widgets.TextEditingController',
      'arguments': {
        'text': controller.text,
        'selection': {
          'type': 'services.TextSelection',
          'arguments': {
            'baseOffset': selection.baseOffset,
            'extentOffset': selection.extentOffset,
          },
        },
      },
    },
  };
  final facts = [
    if (field.style != null)
      {
        'path': 'widgets.Text.style',
        'value': font(field.style!)[1],
      },
    {
      'path': 'material.TextField.cursorColor',
      'value': bytes(field.cursorColor!),
    },
    if (authored)
      {
        'path': 'material.TextField.cursorWidth',
        'value': field.cursorWidth,
        'unit': 'dp',
      },
  ];
  File('$path.json').writeAsStringSync(
    jsonEncode({
      'type': 'material.TextField',
      'arguments': args,
      'facts': facts,
      'surface': bytes(theme.colorScheme.surface),
      if (field.style != null) 'ambient': font(rootStyle)[1],
    }),
  );
}

Future<void> sample(
  WidgetTester tester,
  Directory dir,
  int dpr,
  String state,
  double? width, {
  TextStyle? style,
}) async {
  final frame = GlobalKey();
  final focus = FocusNode();
  final content = state == 'empty' ? '' : 'Ada';
  final active = state == 'empty' || state == 'filled';
  final enabled = state != 'disabled';
  final controller = TextEditingController(text: content)
    ..selection = TextSelection.collapsed(offset: content.length);
  final field = width == null
      ? TextField(
          style: style,
          controller: controller,
          focusNode: focus,
          enabled: enabled,
          autofocus: active,
          cursorColor: red,
        )
      : TextField(
          style: style,
          controller: controller,
          focusNode: focus,
          enabled: enabled,
          autofocus: active,
          cursorColor: red,
          cursorWidth: width,
        );
  final theme = ThemeData(
    brightness: Brightness.light,
    platform: TargetPlatform.android,
  );
  final body = Padding(
    padding: const EdgeInsets.all(32),
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [field],
    ),
  );
  await tester.pumpWidget(
    MaterialApp(
      debugShowCheckedModeBanner: false,
      theme: theme,
      home: RepaintBoundary(
        key: frame,
        child: Material(
          color: theme.colorScheme.surface,
          child: style == null
              ? body
              : DefaultTextStyle(style: rootStyle, child: body),
        ),
      ),
    ),
  );
  await tester.pump();
  await tester.pump(const Duration(milliseconds: 250));
  expect(focus.hasFocus, active);
  final inner = tester.state<EditableTextState>(find.byType(EditableText));
  expect(MediaQuery.devicePixelRatioOf(inner.context), dpr.toDouble());
  expect(controller.selection, TextSelection.collapsed(offset: content.length));
  final edit = inner.widget;
  final rect = inner.renderEditable.getLocalRectForCaret(
    controller.selection.extent,
  );
  final path = '${dir.path}/$state-${width?.toInt() ?? "default"}';
  saveFacts(path, field, theme, width != null);
  File('$path.geometry.json').writeAsStringSync(
    jsonEncode({
      'width': edit.cursorWidth,
      'height': edit.cursorHeight,
      'above': edit.paintCursorAboveText,
      'cursor': [rect.left, rect.top, rect.width, rect.height],
      'radius': edit.cursorRadius?.x,
    }),
  );
  final boundary =
      frame.currentContext!.findRenderObject()! as RenderRepaintBoundary;
  await tester.runAsync(() async {
    final image = await boundary.toImage(pixelRatio: dpr.toDouble());
    final data = await image.toByteData(format: ui.ImageByteFormat.png);
    File('$path.png').writeAsBytesSync(data!.buffer.asUint8List());
    image.dispose();
  });
  await tester.pumpWidget(const SizedBox.shrink());
  controller.dispose();
  focus.dispose();
  expect(tester.takeException(), isNull);
}

void main() {
  final metrics = Platform.environment['DUI_CARET_METRICS_OUT'];
  final out = metrics ?? Platform.environment['DUI_MATERIAL_CARET_OUT'];
  if (out == null) return;
  TestWidgetsFlutterBinding.ensureInitialized();
  setUpAll(() async {
    if (metrics != null) {
      await loadFont(family, [
        'DroidSansFallback.ttf',
      ], Platform.environment['DUI_DRAW_FONTS']!);
    }
    await loadFont('Roboto', [
      'Roboto-Regular.ttf',
      'Roboto-Medium.ttf',
      'Roboto-Bold.ttf',
    ], Platform.environment['DUI_FLUTTER_FONTS']!);
  });
  testWidgets(
    'material cursor width, including unmodified and disabled controls',
    (tester) async {
      addTearDown(tester.view.resetDevicePixelRatio);
      addTearDown(() => tester.binding.setSurfaceSize(null));
      for (final (w, h) in [(390, 844), (1440, 920)])
        for (final dpr in [1, 2]) {
          tester.view.devicePixelRatio = dpr.toDouble();
          await tester.binding.setSurfaceSize(Size(w.toDouble(), h.toDouble()));
          final dir = Directory('$out/${w}x$h/$dpr')
            ..createSync(recursive: true);
          if (metrics != null) {
            for (final width in [null, 6.0, 10.0]) {
              await sample(
                tester,
                dir,
                dpr,
                'empty',
                width,
                style: const TextStyle(fontFamily: family, fontSize: 16),
              );
            }
            continue;
          }
          for (final state in ['empty', 'filled', 'idle', 'disabled'])
            for (final width in [null, 6.0, 10.0])
              await sample(tester, dir, dpr, state, width);
        }
    },
  );
}
