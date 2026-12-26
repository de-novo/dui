// Independent SDK controls for the opt-in metric replay.
import 'dart:convert';
import 'dart:io';
import 'dart:ui' as ui;

import 'package:flutter/material.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';

import 'cases.dart' show Piece;
import 'host_test.dart' show loadFont;
import 'metric_lengths_test.dart'
    show family, font, itemStyle, paper, rootStyle;
import 'styles.dart'
    show block, blue, bytes, column, dp, element, green, red, sand;

typedef Sample = (Widget, Piece);

Sample scroll(String scene, GlobalKey tile, ScrollController controller) {
  final left = !scene.startsWith('right');
  double amount(String edge, double value) => scene.endsWith('No$edge')
      ? 0
      : scene.endsWith('Other$edge')
      ? 2 * value
      : value;
  final padding = EdgeInsets.only(
    top: amount('Top', 6),
    bottom: amount('Bottom', 6),
  );
  // With 288 dp of track, a scroll range of 288/287 leaves one dp
  // uncovered. A whole-pixel thumb edge isolates movement from partial coverage.
  final (box, piece) = block(Colors.transparent, 80, 301 + 1 / 287);
  final bar = RawScrollbar(
    controller: controller,
    thumbVisibility: true,
    thumbColor: red,
    thickness: scene.endsWith('NoWidth') ? null : amount('Width', 8),
    padding: padding,
    crossAxisMargin: amount('Side', 5),
    scrollbarOrientation: left
        ? ScrollbarOrientation.left
        : ScrollbarOrientation.right,
    child: SingleChildScrollView(
      controller: controller,
      child: Align(alignment: Alignment.topLeft, heightFactor: 1, child: box),
    ),
  );
  final area = SizedBox(
    key: tile,
    width: 100,
    height: 300,
    child: ColoredBox(color: sand, child: bar),
  );
  final text = DefaultTextStyle(style: itemStyle, child: area);
  return (
    text,
    element(
      'RawScrollbar',
      [
        ['widgets.Container.color', bytes(sand)],
        ['widgets.SizedBox.width', area.width, 'dp'],
        ['widgets.SizedBox.height', area.height, 'dp'],
        [
          'widgets.RawScrollbar.scrollbarOrientation',
          bar.scrollbarOrientation!.name,
        ],
        [
          'widgets.RawScrollbar.padding',
          {'top': dp(padding.top), 'bottom': dp(padding.bottom)},
        ],
        ['widgets.RawScrollbar.crossAxisMargin', bar.crossAxisMargin, 'dp'],
        font(text.style),
      ],
      more: {
        'scrollbar': {'thickness': bar.thickness, 'color': '#c04020'},
      },
      children: [piece],
    ),
  );
}

Sample lens(String scene, GlobalKey tile) {
  final (boxes, piece) = column([
    block(blue, 100, 28),
    block(green, 100, 12),
    block(red, 100, 40),
  ]);
  final glass = RawMagnifier(
    key: tile,
    size: const Size(50, 20),
    focalPointOffset: Offset(
      0,
      scene == 'lensNo'
          ? 0
          : scene == 'lensOther'
          ? 14
          : 26,
    ),
    magnificationScale: 2,
  );
  final text = DefaultTextStyle(style: itemStyle, child: glass);
  final positioned = Positioned(left: 20, top: 10, child: text);
  return (
    Stack(children: [boxes, positioned]),
    element(
      'Stack',
      const [],
      more: {'place': 'relative'},
      children: [
        piece,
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

Sample caret(
  String scene,
  GlobalKey tile,
  TextEditingController text,
  FocusNode focus,
) {
  final defaults = EditableText(
    controller: text,
    focusNode: focus,
    style: itemStyle,
    cursorColor: red,
    backgroundCursorColor: red,
  );
  final field = EditableText(
    controller: text,
    focusNode: focus,
    autofocus: true,
    style: itemStyle,
    cursorColor: red,
    backgroundCursorColor: red,
    paintCursorAboveText: true,
    cursorWidth: scene == 'caretNoWidth'
        ? defaults.cursorWidth
        : scene == 'caretOtherWidth'
        ? 6
        : 10,
    cursorHeight: scene == 'caretNoHeight'
        ? null
        : scene == 'caretOtherHeight'
        ? 18
        : 14,
    cursorOffset: Offset(
      scene == 'caretNoX'
          ? 0
          : scene == 'caretOtherX'
          ? 12
          : 6,
      scene == 'caretNoY'
          ? 0
          : scene == 'caretOtherY'
          ? 8
          : 4,
    ),
  );
  final area = SizedBox(key: tile, width: 120, child: field);
  return (
    area,
    element(
      'input',
      [
        ['widgets.SizedBox.width', area.width, 'dp'],
        font(field.style),
        ['material.TextField.cursorColor', bytes(field.cursorColor)],
        ['material.TextField.cursorWidth', field.cursorWidth, 'dp'],
        if (field.cursorHeight != null)
          ['material.TextField.cursorHeight', field.cursorHeight, 'dp'],
        [
          'widgets.EditableText.cursorOffset',
          {'dx': field.cursorOffset!.dx, 'dy': field.cursorOffset!.dy},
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

Future<void> capture(
  WidgetTester tester,
  Directory dir,
  String scene,
  int w,
  int h, {
  Sample Function(String, GlobalKey, TextEditingController, FocusNode)? sample,
}) async {
  final frame = GlobalKey(), tile = GlobalKey();
  final scrollController = ScrollController();
  final text = TextEditingController()
    ..selection = const TextSelection.collapsed(offset: 0);
  final focus = FocusNode();
  final (widget, piece) = sample != null
      ? sample(scene, tile, text, focus)
      : scene.startsWith('caret')
      ? caret(scene, tile, text, focus)
      : scene.startsWith('lens')
      ? lens(scene, tile)
      : scroll(scene, tile, scrollController);
  final content = Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [widget],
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
  await tester.pump(
    scene.startsWith('caret')
        ? const Duration(milliseconds: 250)
        : const Duration(seconds: 1),
  );
  if (scene.startsWith('caret')) expect(focus.hasFocus, isTrue);
  final tree = element(
    'Column',
    [
      ['widgets.SizedBox.width', w, 'dp'],
      ['widgets.SizedBox.height', h, 'dp'],
      ['widgets.Container.color', bytes(paper)],
      ['widgets.Flex.direction', content.direction.name],
      ['widgets.Flex.crossAxisAlignment', content.crossAxisAlignment.name],
      font(styled.style),
    ],
    children: [piece],
  );
  final path = '${dir.path}/$scene';
  File('$path.json').writeAsStringSync(jsonEncode({'tree': tree}));
  final rects = [
    for (final key in [frame, tile]) tester.getRect(find.byKey(key)),
  ];
  File('$path.boxes.json').writeAsStringSync(
    jsonEncode([
      for (final r in rects) [r.left, r.top, r.width, r.height],
    ]),
  );
  final boundary =
      frame.currentContext!.findRenderObject()! as RenderRepaintBoundary;
  await tester.runAsync(() async {
    for (final scale in [1, 2]) {
      final image = await boundary.toImage(pixelRatio: scale.toDouble());
      final data = await image.toByteData(format: ui.ImageByteFormat.png);
      File('$path-$scale.png').writeAsBytesSync(data!.buffer.asUint8List());
      image.dispose();
    }
  });
  await tester.pumpWidget(const SizedBox.shrink());
  scrollController.dispose();
  text.dispose();
  focus.dispose();
  expect(tester.takeException(), isNull);
}

void main() {
  final out = Platform.environment['DUI_METRIC_OUT'];
  if (out == null) return;
  TestWidgetsFlutterBinding.ensureInitialized();
  setUpAll(() async {
    await loadFont(family, [
      'DroidSansFallback.ttf',
    ], Platform.environment['DUI_DRAW_FONTS']!);
  });
  testWidgets('scroll indicators, caret and lens in explicit font contexts', (
    tester,
  ) async {
    addTearDown(() => tester.binding.setSurfaceSize(null));
    for (final (w, h) in [(390, 844), (1440, 920)]) {
      await tester.binding.setSurfaceSize(Size(w.toDouble(), h.toDouble()));
      final dir = Directory('$out/${w}x$h/controls')
        ..createSync(recursive: true);
      for (final scene in [
        'left',
        'right',
        'lens',
        'caret',
        for (final change in ['No', 'Other']) ...[
          for (final axis in ['Top', 'Bottom', 'Side', 'Width'])
            'left$change$axis',
          'right${change}Side',
          'lens$change',
          for (final axis in ['X', 'Y', 'Width', 'Height']) 'caret$change$axis',
        ],
      ]) {
        await capture(tester, dir, scene, w, h);
      }
    }
  });
}
