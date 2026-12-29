import 'package:flutter/material.dart';

import 'cases.dart';
import 'styles.dart';

typedef Duo = (Widget, Piece);
Duo label(String words, double size) => (Text(words, style: roboto(size)), element('Text', [style(size)], text: words));
Duo rowOf(List<Duo> items) => (
  Row(
    mainAxisSize: MainAxisSize.min,
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [for (final item in items) item.$1],
  ),
  element(
    'Row',
    [
      ['widgets.Flex.direction', 'horizontal'],
      ['widgets.Flex.crossAxisAlignment', 'start'],
    ],
    children: [for (final item in items) item.$2],
  ),
);
Duo frame(double w, double h, Duo child) => (
  SizedBox(width: w, height: h, child: child.$1),
  element(
    'SizedBox',
    [
      ['widgets.SizedBox.width', w, 'dp'],
      ['widgets.SizedBox.height', h, 'dp'],
    ],
    children: [child.$2],
  ),
);
Duo sheet(Size screen) {
  final w = screen.width - 16, h = screen.height - 16;
  final wide = w > 600, pad = wide ? 72.0 : 12.0;
  final inner = w - 2 * pad;
  final gap = wide ? 32.0 : 12.0;
  final cellWidth = (inner - gap) / 2;
  Duo space(double height) => block(Colors.transparent, 1, height);
  Duo setting(double k, double scale, TextLeadingDistribution d) {
    final name = d == TextLeadingDistribution.even ? 'Even' : 'Proportional';
    final heading = wide ? '$name / 14 × $k / scale $scale' : '$name × $k';
    return frame(
      cellWidth,
      228,
      column([
        label(heading, 16),
        space(6),
        block(blue, cellWidth, 1),
        space(5),
        fractional(k, d, scale),
        block(red, cellWidth, 2),
      ]),
    );
  }

  return frame(
    w,
    h,
    rowOf([
      block(Colors.transparent, pad, 1),
      column([
        space(wide ? 50 : 18),
        label('Roboto / Six lines', wide ? 32 : 24),
        space(8),
        label('14 px · Text scale 1, 1, 1.25', 16),
        space(wide ? 38 : 22),
        for (final (k, scale) in [(1.6, 1.0), (1.61, 1.0), (1.63, 1.25)])
          rowOf([
            setting(k, scale, TextLeadingDistribution.even),
            block(Colors.transparent, gap, 1),
            setting(k, scale, TextLeadingDistribution.proportional),
          ]),
      ]),
    ]),
  );
}

final viewportSpecs = [
  for (final size in [const Size(390, 844), const Size(1440, 920)])
    Spec(
      kind: 'style',
      variant: 'viewport_${size.width.toInt()}',
      look: Look.material3,
      source: 'TextStyle.height',
      states: const [<String>[]],
      window: size,
      build: (_) => sheet(size).$1,
      tree: () => sheet(size).$2,
    ),
];
