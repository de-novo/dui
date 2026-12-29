// An opt-in, full-window replay of style.size_steps-material3. The same
// DefaultTextStyles supply the font context for the original and the controls.
import 'dart:convert';
import 'dart:io';
import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';

import 'cases.dart' show Piece;
import 'host_test.dart' show loadFont;
import 'styles.dart' show Fact, bytes, dp, element, steps;

const family = 'Droid Sans Fallback';
const paper = Color(0xff242831);
const rootStyle = TextStyle(fontFamily: family, fontSize: 18);
const itemStyle = TextStyle(fontFamily: family, fontSize: 23);

Fact font(TextStyle style) => [
  'widgets.DefaultTextStyle.style',
  {
    'fontFamily': {'value': style.fontFamily!},
    'fontSize': dp(style.fontSize!),
  },
];

(Widget, Piece) sample(String scene, GlobalKey tile, GlobalKey child) {
  final (original, facts) = steps();
  final given = original as ColoredBox;
  final size = given.child! as IntrinsicWidth;
  final align = size.child! as Align;
  final control = IntrinsicWidth(
    stepWidth: scene == 'noWidth'
        ? null
        : scene == 'otherWidth'
        ? size.stepWidth! * 1.5
        : size.stepWidth,
    stepHeight: scene == 'noHeight'
        ? null
        : scene == 'otherHeight'
        ? size.stepHeight! * 1.5
        : size.stepHeight,
    child: Align(
      alignment: align.alignment,
      widthFactor: align.widthFactor,
      heightFactor: align.heightFactor,
      child: KeyedSubtree(key: child, child: align.child!),
    ),
  );
  final styled = DefaultTextStyle(
    style: itemStyle,
    child: ColoredBox(key: tile, color: given.color, child: control),
  );
  return (
    styled,
    element('IntrinsicWidth', [
      ['widgets.Container.color', bytes(given.color)],
      if (control.stepWidth != null)
        ['widgets.IntrinsicWidth.stepWidth', control.stepWidth, 'dp'],
      if (control.stepHeight != null)
        ['widgets.IntrinsicWidth.stepHeight', control.stepHeight, 'dp'],
      font(styled.style),
    ], children: (facts['children']! as List).cast<Piece>()),
  );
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
  testWidgets('size steps in two explicit font contexts', (tester) async {
    addTearDown(() => tester.binding.setSurfaceSize(null));
    for (final (w, h) in [(390, 844), (1440, 920)]) {
      await tester.binding.setSurfaceSize(Size(w.toDouble(), h.toDouble()));
      final dir = Directory('$out/${w}x$h/native')..createSync(recursive: true);
      for (final scene in [
        'given',
        'noWidth',
        'otherWidth',
        'noHeight',
        'otherHeight',
      ]) {
        final frame = GlobalKey(), tile = GlobalKey(), child = GlobalKey();
        final (widget, piece) = sample(scene, tile, child);
        final column = Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [widget],
        );
        final styled = DefaultTextStyle(
          style: rootStyle,
          child: ColoredBox(color: paper, child: column),
        );
        await tester.pumpWidget(
          Directionality(
            textDirection: TextDirection.ltr,
            child: RepaintBoundary(key: frame, child: styled),
          ),
        );
        await tester.pump();
        final tree = element(
          'Column',
          [
            ['widgets.SizedBox.width', w, 'dp'],
            ['widgets.SizedBox.height', h, 'dp'],
            ['widgets.Container.color', bytes(paper)],
            ['widgets.Flex.direction', column.direction.name],
            ['widgets.Flex.crossAxisAlignment', column.crossAxisAlignment.name],
            font(styled.style),
          ],
          children: [piece],
        );
        File('${dir.path}/$scene.json')
            .writeAsStringSync(jsonEncode({'tree': tree}));
        final rects = [
          for (final key in [frame, tile, child])
            tester.getRect(find.byKey(key)),
        ];
        File('${dir.path}/$scene.boxes.json').writeAsStringSync(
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
            File('${dir.path}/$scene-$scale.png')
                .writeAsBytesSync(data!.buffer.asUint8List());
            image.dispose();
          }
        });
        expect(tester.takeException(), isNull);
      }
    }
  });
}
