// Capture public EditableText settings and the focused insertion rectangle
// independently. Geometry and pixels never supply the converter's arguments.
import 'dart:convert';
import 'dart:io';
import 'dart:ui' as ui;

import 'package:flutter/material.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';

import 'host_test.dart' show loadFont;
import 'metric_lengths_test.dart' show family, font, paper, rootStyle;
import 'styles.dart' show blue, bytes, dp, element, red;

class Probe {
  final String phase;
  final double size;
  final String value;
  final int at;
  final double? width;
  final double? height;
  final double? radius;
  final bool? above;
  const Probe(
    this.phase,
    this.size, {
    this.value = '',
    this.at = 0,
    this.width,
    this.height,
    this.radius,
    this.above,
  });
  String get name => '${size.toInt()}-$phase';
}

Iterable<Probe> probes() sync* {
  for (final size in [15.0, 20.0, 23.0, 32.0]) {
    for (final (kind, width) in [
      ('default', null),
      ('wide', 10.0),
      ('other', 6.0),
    ]) {
      yield Probe(kind, size, width: width);
    }
    for (final at in [0, 1, 2, 3]) {
      yield Probe('insert$at', size, value: '水水水', at: at);
    }
    for (final (kind, above) in [
      ('implicit', null),
      ('over', true),
      ('under', false),
    ]) {
      yield Probe(kind, size, value: '水水水', width: 12, above: above);
    }
    for (final at in [0, 2, 5]) {
      yield Probe('latin$at', size, value: 'Hello', at: at);
    }
  }
  for (final (size, width, height, r1, r2) in [
    (23.0, 7.0, 13.0, 3.0, 1.0),
    (32.0, 24.0, 24.0, 10.0, 6.0),
  ]) {
    for (final (kind, radius) in [
      ('square', null),
      ('round', r1),
      ('smaller', r2),
    ]) {
      yield Probe(kind, size, width: width, height: height, radius: radius);
    }
  }
}

EditableText fieldFor(Probe p, TextEditingController text, FocusNode focus) {
  final style = TextStyle(fontFamily: family, fontSize: p.size, color: blue);
  if (p.width == null) {
    return EditableText(
      controller: text,
      focusNode: focus,
      autofocus: true,
      style: style,
      cursorColor: red,
      backgroundCursorColor: red,
    );
  }
  if (p.above == null) {
    return EditableText(
      controller: text,
      focusNode: focus,
      autofocus: true,
      style: style,
      cursorColor: red,
      backgroundCursorColor: red,
      cursorWidth: p.width!,
      cursorHeight: p.height,
      cursorRadius: p.radius == null ? null : Radius.circular(p.radius!),
    );
  }
  return EditableText(
    controller: text,
    focusNode: focus,
    autofocus: true,
    style: style,
    cursorColor: red,
    backgroundCursorColor: red,
    cursorWidth: p.width!,
    paintCursorAboveText: p.above!,
  );
}

Map<String, Object> facts(EditableText field, SizedBox tile, int w, int h) {
  final corners = field.cursorRadius;
  final part = element(
    'input',
    [
      ['widgets.SizedBox.width', tile.width, 'dp'],
      [
        'widgets.Text.style',
        {
          'fontFamily': {'value': field.style.fontFamily!},
          'fontSize': dp(field.style.fontSize!),
          'color': {'value': bytes(field.style.color!)},
        },
      ],
      ['material.TextField.cursorColor', bytes(field.cursorColor)],
      ['widgets.EditableText.cursorWidth', field.cursorWidth, 'dp'],
      if (field.cursorHeight != null)
        ['widgets.EditableText.cursorHeight', field.cursorHeight, 'dp'],
      if (corners != null)
        [
          'widgets.EditableText.cursorRadius',
          {'x': dp(corners.x), 'y': dp(corners.y)},
        ],
      ['widgets.EditableText.paintCursorAboveText', field.paintCursorAboveText],
    ],
    more: {
      'value': field.controller.text,
      'states': const ['focused'],
    },
  );
  return element(
    'Column',
    [
      ['widgets.SizedBox.width', w, 'dp'],
      ['widgets.SizedBox.height', h, 'dp'],
      ['widgets.Container.color', bytes(paper)],
      ['widgets.Flex.direction', Axis.vertical.name],
      ['widgets.Flex.crossAxisAlignment', CrossAxisAlignment.start.name],
      font(rootStyle),
    ],
    children: [part],
  );
}

List<double> box(Rect r) => [r.left, r.top, r.width, r.height];

Future<void> capture(
  WidgetTester tester,
  Probe p,
  Directory dir,
  int w,
  int h,
  int dpr,
) async {
  final frame = GlobalKey(), tile = GlobalKey();
  final text = TextEditingController(text: p.value)
    ..selection = TextSelection.collapsed(offset: p.at);
  final focus = FocusNode();
  final field = fieldFor(p, text, focus);
  final area = SizedBox(key: tile, width: 240, child: field);
  final content = Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [area],
  );
  final styled = DefaultTextStyle(
    style: rootStyle,
    child: ColoredBox(color: paper, child: content),
  );
  await tester.pumpWidget(
    MaterialApp(
      theme: ThemeData(
        brightness: Brightness.dark,
        platform: TargetPlatform.android,
      ),
      home: RepaintBoundary(key: frame, child: styled),
    ),
  );
  await tester.pump();
  await tester.pump(const Duration(milliseconds: 250));
  expect(focus.hasFocus, isTrue);
  expect(text.selection, TextSelection.collapsed(offset: p.at));
  final state = tester.state<EditableTextState>(find.byType(EditableText));
  final render = state.renderEditable;
  final at = render.getLocalRectForCaret(text.selection.extent);
  expect(MediaQuery.devicePixelRatioOf(state.context), dpr.toDouble());
  final path = '${dir.path}/${p.name}';
  File('$path.json').writeAsStringSync(
    jsonEncode({
      'tree': facts(field, area, w, h),
      'selection': {
        'baseOffset': text.selection.baseOffset,
        'extentOffset': text.selection.extentOffset,
      },
    }),
  );
  File('$path.geometry.json').writeAsStringSync(
    jsonEncode({
      'field': box(tester.getRect(find.byKey(tile))),
      'cursor': box(at),
      'dpr': dpr,
    }),
  );
  final boundary =
      frame.currentContext!.findRenderObject()! as RenderRepaintBoundary;
  await tester.runAsync(() async {
    final image = await boundary.toImage(pixelRatio: dpr.toDouble());
    expect([image.width, image.height], [w * dpr, h * dpr]);
    final data = await image.toByteData(format: ui.ImageByteFormat.png);
    File('$path.png').writeAsBytesSync(data!.buffer.asUint8List());
    image.dispose();
  });
  await tester.pumpWidget(const SizedBox.shrink());
  text.dispose();
  focus.dispose();
  expect(tester.takeException(), isNull);
}

void main() {
  final out = Platform.environment['DUI_CARET_OUT'];
  if (out == null) return;
  TestWidgetsFlutterBinding.ensureInitialized();
  setUpAll(() async {
    await loadFont(family, [
      'DroidSansFallback.ttf',
    ], Platform.environment['DUI_DRAW_FONTS']!);
  });
  testWidgets('focused field defaults, insertion, layers and corners', (
    tester,
  ) async {
    addTearDown(tester.view.resetDevicePixelRatio);
    addTearDown(() => tester.binding.setSurfaceSize(null));
    for (final (w, h) in [(390, 844), (1440, 920)])
      for (final dpr in [1, 2]) {
        tester.view.devicePixelRatio = dpr.toDouble();
        await tester.binding.setSurfaceSize(Size(w.toDouble(), h.toDouble()));
        final dir = Directory('$out/${w}x$h/$dpr')..createSync(recursive: true);
        for (final p in probes()) await capture(tester, p, dir, w, h, dpr);
      }
  }, timeout: const Timeout(Duration(minutes: 5)));
}
