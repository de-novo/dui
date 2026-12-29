// Opt-in proof of ordered Flutter paragraph settings. Capture the actual SDK
// arguments separately from the line measurements used to score each picture.
import 'dart:convert';
import 'dart:io';
import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';

import 'cases.dart' show Piece;
import 'host_test.dart' show loadFont;
import 'styles.dart' show Fact, bytes, dp, element;

const paper = Color(0xfff6f4ee);
const ink = Color(0xff244673);
const even = TextLeadingDistribution.even;
const proportional = TextLeadingDistribution.proportional;
const words = 'xxxx\nxxx\nxx';

enum Probe { paragraph, distribution, leading, height, italic, normal, weight }

Map<String, Object> field(Object value) => {'value': value};

Fact styleFact(TextStyle s) => [
  'widgets.Text.style',
  {
    'fontFamily': field(s.fontFamily!),
    'fontSize': dp(s.fontSize!),
    'color': field(bytes(s.color!)),
    'height': field(s.height!),
    if (s.leadingDistribution != null)
      'leadingDistribution': field(s.leadingDistribution!.name),
    if (s.fontStyle != null) 'fontStyle': field(s.fontStyle!.name),
  },
];

Fact strutFact(StrutStyle s) => [
  'widgets.Text.strutStyle',
  {
    'fontFamily': field(s.fontFamily!),
    'fontSize': dp(s.fontSize!),
    'forceStrutHeight': field(s.forceStrutHeight!),
    if (s.leading != null) 'leading': field(s.leading!),
    if (s.height != null) 'height': field(s.height!),
    if (s.leadingDistribution != null)
      'leadingDistribution': field(s.leadingDistribution!.name),
    if (s.fontStyle != null) 'fontStyle': field(s.fontStyle!.name),
    if (s.fontWeight != null) 'fontWeight': field(s.fontWeight!.value),
  },
];

StrutStyle? strut(Probe p, bool on, bool absent) {
  if (p == Probe.paragraph) return null;
  return StrutStyle(
    fontFamily: 'DuiStrut',
    fontSize: 100,
    forceStrutHeight: true,
    leading: p == Probe.leading ? (on ? null : 0.3) : 0,
    height: p == Probe.distribution || (p == Probe.height && !on) ? 1.5 : null,
    leadingDistribution: p == Probe.distribution
        ? (absent
              ? null
              : on
              ? proportional
              : even)
        : even,
    fontStyle: absent
        ? null
        : switch (p) {
            Probe.italic => on ? FontStyle.italic : FontStyle.normal,
            Probe.normal => on ? FontStyle.normal : FontStyle.italic,
            Probe.weight ||
            Probe.paragraph ||
            Probe.distribution ||
            Probe.leading ||
            Probe.height => null,
          },
    fontWeight: p == Probe.weight && !absent
        ? (on ? FontWeight.w700 : FontWeight.w400)
        : null,
  );
}

(Text, Piece) sample(Probe p, String phase, GlobalKey key, double width) {
  final absent = phase == 'absent';
  final on = absent || phase == 'given' || phase == 'cold';
  final style = TextStyle(
    fontFamily: 'Dui Test Sans',
    fontSize: 100,
    color: ink,
    height: 1.5,
    leadingDistribution: p == Probe.paragraph
        ? (absent
              ? null
              : on
              ? proportional
              : even)
        : even,
    fontStyle: p == Probe.normal ? FontStyle.italic : null,
  );
  // A regular span inside an italic paragraph isolates the strut's slant
  // from the glyph shape. The text of the span stays regular in both states.
  final inner = p == Probe.normal
      ? style.copyWith(fontStyle: FontStyle.normal)
      : null;
  final span = TextSpan(
    style: style,
    text: inner == null ? words : null,
    children: inner == null ? null : [TextSpan(style: inner, text: words)],
  );
  final text = Text.rich(
    span,
    key: key,
    style: style,
    strutStyle: strut(p, on, absent),
    textDirection: TextDirection.ltr,
  );
  return (
    text,
    element(
      'Paragraph',
      [
        ['widgets.SizedBox.width', width, 'dp'],
        styleFact(span.style!),
        if (text.strutStyle != null) strutFact(text.strutStyle!),
      ],
      text: span.text,
      children: [
        if (inner != null) element('Span', [styleFact(inner)], text: words),
      ],
    ),
  );
}

Future<void> capture(
  WidgetTester tester,
  Probe p,
  String phase,
  Directory dir,
  Size size,
  GlobalKey key,
  GlobalKey frame,
) async {
  final (text, piece) = sample(p, phase, key, size.width);
  final column = Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [SizedBox(width: size.width, child: text)],
  );
  await tester.pumpWidget(
    Directionality(
      textDirection: TextDirection.ltr,
      child: RepaintBoundary(
        key: frame,
        child: ColoredBox(
          color: paper,
          child: DefaultTextStyle(
            style: const TextStyle(fontSize: 14),
            child: column,
          ),
        ),
      ),
    ),
  );
  await tester.pump();
  final tree = element(
    'Column',
    [
      ['widgets.SizedBox.width', size.width, 'dp'],
      ['widgets.SizedBox.height', size.height, 'dp'],
      ['widgets.Flex.direction', column.direction.name],
      ['widgets.Flex.crossAxisAlignment', column.crossAxisAlignment.name],
      ['widgets.Container.color', bytes(paper)],
    ],
    children: [piece],
  );
  final painter = TextPainter(
    text: text.textSpan,
    strutStyle: text.strutStyle,
    textDirection: text.textDirection,
  )..layout(minWidth: size.width, maxWidth: size.width);
  final box = tester.getRect(find.byKey(key));
  expect(box.height, painter.height);
  final lines = painter.computeLineMetrics();
  expect(lines.length, 3);
  final file = '${dir.path}/${p.name}-$phase';
  File('$file.json').writeAsStringSync(
    jsonEncode({
      'tree': tree,
      'fontSize': DefaultTextStyle.of(key.currentContext!).style.fontSize!,
      'brightness': MediaQuery.platformBrightnessOf(key.currentContext!).name,
      'rect': [box.left, box.top, box.width, box.height],
      'lines': [
        for (final line in lines)
          {
            'baseline': line.baseline,
            'height': line.height,
            'width': line.width,
          },
      ],
    }),
  );
  painter.dispose();
  final boundary =
      frame.currentContext!.findRenderObject()! as RenderRepaintBoundary;
  await tester.runAsync(() async {
    for (final scale in [1, 2]) {
      final image = await boundary.toImage(pixelRatio: scale.toDouble());
      final bytes = await image.toByteData(format: ui.ImageByteFormat.png);
      File('$file-$scale.png').writeAsBytesSync(bytes!.buffer.asUint8List());
      image.dispose();
    }
  });
  expect(tester.takeException(), isNull);
}

void main() {
  final out = Platform.environment['DUI_STRUT_RESETS'];
  if (out == null) return;
  final phases = switch (Platform.environment['DUI_RESET_FIRST']) {
    'cold' => ['cold'],
    'absent' => ['absent'],
    null => ['before', 'given', 'restored'],
    final value => throw ArgumentError(value),
  };
  TestWidgetsFlutterBinding.ensureInitialized();
  setUpAll(() async {
    final fonts = Platform.environment['DUI_DRAW_FONTS']!;
    await loadFont('Dui Test Sans', [
      'DuiTestSans-Regular.ttf',
      'DuiTestSans-Italic.ttf',
    ], fonts);
    await loadFont('DuiStrut', [
      'DuiStrut-Regular.ttf',
      'DuiStrut-Bold.ttf',
      'DuiStrut-Italic.ttf',
    ], fonts);
  });
  testWidgets('line settings change and return on the same paragraph', (
    tester,
  ) async {
    addTearDown(() => tester.binding.setSurfaceSize(null));
    for (final (w, h) in [(390, 844), (1440, 920)]) {
      final size = Size(w.toDouble(), h.toDouble());
      await tester.binding.setSurfaceSize(size);
      final dir = Directory('$out/${w}x$h/native')..createSync(recursive: true);
      for (final p in Probe.values) {
        final key = GlobalKey(), frame = GlobalKey();
        for (final phase in phases) {
          await capture(tester, p, phase, dir, size, key, frame);
        }
      }
    }
  });
}
