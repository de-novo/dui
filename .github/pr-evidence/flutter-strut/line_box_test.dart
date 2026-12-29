import 'dart:convert';
import 'dart:io';
import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';

import 'cases.dart' show Piece;
import 'host_test.dart' show loadFont;
import 'styles.dart' show Fact, dp, bytes, element;

const proportional = TextLeadingDistribution.proportional;
const even = TextLeadingDistribution.even;
const words = ['Agile 47', 'pixel gyp', 'Dawn 19'];
const paper = Color(0xfff6f4ee);
const ink = Color(0xff244673);
const accent = Color(0xffab421b);
final family = Platform.environment['DUI_STRUT_FAMILY'] ?? 'DuiStrut';
const faces = ['Regular', 'Bold', 'Italic'];

class Sample {
  final String name;
  final bool mixed, clip, bold, italic, exact, noHeight, strut;
  final double? factor;
  final double size;
  const Sample(
    this.name, {
    this.strut = true,
    this.bold = false,
    this.italic = false,
    this.mixed = false,
    this.clip = false,
    this.exact = true,
    this.noHeight = false,
    this.size = 23,
    this.factor,
  });
}

const samples = [
  Sample('roomy', strut: false),
  Sample('tight', strut: false, clip: true),
  Sample('mixed', strut: false, mixed: true),
  Sample('normal'),
  Sample('weight', bold: true),
  Sample('slant', italic: true),
  Sample('boldProportional', bold: true, factor: 1.45, size: 21),
  Sample(
    'italicProportional',
    italic: true,
    factor: 1.47,
    size: 21,
    clip: true,
  ),
  Sample('minimum', mixed: true, exact: false, italic: true, factor: 1.35),
  Sample('force', mixed: true, bold: true, size: 21, factor: 1.45),
  Sample('normalHeight', bold: true, noHeight: true, size: 22),
  Sample('natural', italic: true, noHeight: true, factor: 1.28, size: 24),
];

Map<String, Object> field(Object v) => {'value': v};

Fact styleFact(TextStyle s) => [
  'widgets.Text.style',
  {
    'fontFamily': field(s.fontFamily!),
    'fontSize': dp(s.fontSize!),
    'color': field(bytes(s.color!)),
    if (s.height != null) 'height': field(s.height!),
    if (s.leadingDistribution != null)
      'leadingDistribution': field(s.leadingDistribution!.name),
  },
];

Fact strutFact(StrutStyle s) => [
  'widgets.Text.strutStyle',
  {
    'fontFamily': field(s.fontFamily!),
    'fontSize': dp(s.fontSize!),
    'forceStrutHeight': field(s.forceStrutHeight!),
    'leading': field(s.leading!),
    if (s.fontWeight != null) 'fontWeight': field(s.fontWeight!.value),
    if (s.fontStyle != null) 'fontStyle': field(s.fontStyle!.name),
    if (s.height != null) 'height': field(s.height!),
    if (s.leadingDistribution != null)
      'leadingDistribution': field(s.leadingDistribution!.name),
  },
];

typedef Item = (Widget, Piece);
typedef RowData = Map<String, Object>;

Item paragraph(Sample s, String scene, RowData row, GlobalKey key, int width) {
  final omit = scene == 'omitted';
  final remove = scene == 'removed';
  final swap = scene == 'changed';
  final natural = s.noHeight || (!s.strut && omit);
  final distribution = natural
      ? null
      : (!s.strut && swap ? even : proportional);
  final height = natural
      ? null
      : s.strut
      ? 1.19
      : s.name == 'tight'
      ? 0.94
      : 1.63;
  TextStyle type(double size, Color color) => TextStyle(
    fontFamily: 'Roboto',
    fontSize: size,
    color: color,
    height: height,
    leadingDistribution: distribution,
  );
  final typeface = type(16, ink);
  final larger = type(s.strut ? 30 : 21, accent);
  final strut = !s.strut || remove
      ? null
      : StrutStyle(
          fontFamily: family,
          fontSize: s.size,
          height: s.factor,
          leadingDistribution: s.factor == null ? null : proportional,
          fontWeight: omit || !s.bold
              ? null
              : swap
              ? FontWeight.w400
              : FontWeight.w700,
          fontStyle: omit || !s.italic
              ? null
              : swap
              ? FontStyle.normal
              : FontStyle.italic,
          leading: 0,
          forceStrutHeight: s.exact,
        );
  final parts = [
    (typeface, '${words[0]}\n'),
    (s.mixed ? larger : typeface, '${words[1]}\n'),
    (typeface, words[2]),
  ];
  final span = TextSpan(
    style: typeface,
    children: s.mixed
        ? [for (final (font, text) in parts) TextSpan(style: font, text: text)]
        : null,
    text: s.mixed ? null : words.join('\n'),
  );
  final rich = Text.rich(
    span,
    key: key,
    style: typeface,
    strutStyle: strut,
    textDirection: TextDirection.ltr,
  );
  final probe = TextPainter(
    text: rich.textSpan,
    strutStyle: rich.strutStyle,
    textDirection: rich.textDirection,
  )..layout(minWidth: width.toDouble(), maxWidth: width.toDouble());
  row['lines'] = [
    for (final line in probe.computeLineMetrics())
      {
        'ascent': line.ascent,
        'descent': line.descent,
        'baseline': line.baseline,
        'height': line.height,
        'width': line.width,
      },
  ];
  row['height'] = probe.height;
  probe.dispose();
  final tree = element(
    'Paragraph',
    [
      ['widgets.SizedBox.width', width, 'dp'],
      styleFact(span.style!),
      if (rich.strutStyle != null) strutFact(rich.strutStyle!),
    ],
    text: span.text,
    children: [
      if (s.mixed)
        for (final (font, text) in parts)
          element('Span', [styleFact(font)], text: text),
    ],
  );
  return (rich, tree);
}

List<Fact> position(int x, int y) => [
  ['widgets.Positioned.left', x, 'dp'],
  ['widgets.Positioned.top', y, 'dp'],
];
List<Fact> frame(int w, int h) => [
  ['widgets.SizedBox.width', w, 'dp'],
  ['widgets.SizedBox.height', h, 'dp'],
  ['widgets.Stack.clipBehavior', 'hardEdge'],
];

Item board(
  int w,
  int h,
  String scene,
  Map<String, GlobalKey> keys,
  Map<String, RowData> rows,
) {
  final columns = w < 600 ? 2 : 4;
  final cw = w ~/ columns, ch = h ~/ (samples.length ~/ columns);
  final children = <Widget>[];
  final nodes = <Piece>[];
  for (var i = 0; i < samples.length; i++) {
    final s = samples[i];
    final left = i % columns * cw + 12, top = i ~/ columns * ch + 14;
    final width = cw - 24, height = s.clip ? (s.strut ? 82 : 38) : ch - 28;
    final key = keys[s.name] = GlobalKey();
    final row = rows[s.name] = {
      'frame': [left, top, width, height],
    };
    final (rich, tree) = paragraph(s, scene, row, key, width);
    final offset = s.clip ? -3 : 0;
    final stack = Stack(
      clipBehavior: Clip.hardEdge,
      children: [
        Positioned(
          left: 0,
          top: offset.toDouble(),
          width: width.toDouble(),
          child: rich,
        ),
      ],
    );
    children.add(
      Positioned(
        left: left.toDouble(),
        top: top.toDouble(),
        width: width.toDouble(),
        height: height.toDouble(),
        child: stack,
      ),
    );
    (tree['facts'] as List).addAll(
      element('Paragraph', position(0, offset))['facts'] as List,
    );
    nodes.add(
      element(
        'Stack',
        [...position(left, top), ...frame(width, height)],
        children: [tree],
      ),
    );
  }
  return (
    Container(
      color: paper,
      child: Stack(children: children),
    ),
    element('Stack', [
      ...frame(w, h),
      ['widgets.Container.color', bytes(paper)],
    ], children: nodes),
  );
}

void main() {
  final env = Platform.environment;
  final folder = env['DUI_STRUT_OUT'];
  TestWidgetsFlutterBinding.ensureInitialized();
  if (folder == null) return;
  setUpAll(() async {
    await loadFont('Roboto', ['Roboto-Regular.ttf'], env['DUI_DRAW_FONTS']!);
    await loadFont(family, [
      for (final face in faces) 'DuiStrut-$face.ttf',
    ], env['DUI_DRAW_FONTS']!);
  });
  testWidgets('line box metrics and ink', (tester) async {
    addTearDown(() => tester.binding.setSurfaceSize(null));
    for (final (w, h) in [(390, 844), (1440, 920)]) {
      await tester.binding.setSurfaceSize(Size(w.toDouble(), h.toDouble()));
      final dir = Directory('$folder/${w}x$h/native')
        ..createSync(recursive: true);
      for (final scene in ['given', 'omitted', 'changed', 'removed']) {
        if ((env['DUI_CHANGED'] == '1') != (scene == 'changed')) continue;
        final keys = <String, GlobalKey>{};
        final rows = <String, RowData>{};
        final (child, tree) = board(w, h, scene, keys, rows);
        final key = GlobalKey();
        await tester.pumpWidget(
          Directionality(
            textDirection: TextDirection.ltr,
            child: DefaultTextStyle(
              style: const TextStyle(fontSize: 14),
              child: RepaintBoundary(key: key, child: child),
            ),
          ),
        );
        await tester.pump();
        for (final entry in keys.entries) {
          final rect = tester.getRect(find.byKey(entry.value));
          final row = rows[entry.key]!;
          expect(rect.height, row['height']);
          row['rect'] = [rect.left, rect.top, rect.width, rect.height];
        }
        final context = key.currentContext!;
        File('${dir.path}/$scene.json').writeAsStringSync(
          jsonEncode({
            'tree': tree,
            'rows': rows,
            'fontSize': DefaultTextStyle.of(context).style.fontSize!,
            'brightness': MediaQuery.platformBrightnessOf(context).name,
          }),
        );
        final boundary = context.findRenderObject()! as RenderRepaintBoundary;
        await tester.runAsync(() async {
          for (final scale in [1, 2]) {
            final image = await boundary.toImage(pixelRatio: scale.toDouble());
            final png = await image.toByteData(format: ui.ImageByteFormat.png);
            File('${dir.path}/$scene-$scale.png')
                .writeAsBytesSync(png!.buffer.asUint8List());
            image.dispose();
          }
        });
        expect(tester.takeException(), isNull);
      }
    }
  });
}
