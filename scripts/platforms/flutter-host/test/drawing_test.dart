// Measures what dart:ui draws where Flutter documents no numbers, for the drawing converters
// (docs/en/source-model.md, Drawings): points of the outline of a rounded superellipse, read
// from the path itself. `node scripts/platforms/drawing-measures.mjs flutter` runs it and
// names the file it writes in DUI_FLUTTER_OUT.
import 'dart:convert';
import 'dart:io';
import 'dart:ui';

import 'package:flutter_test/flutter_test.dart';

/// Points at equal steps of the length of the outline.
List<List<double>> outline(RSuperellipse shape) {
  const steps = 240;
  double rounded(double value) => double.parse(value.toStringAsFixed(2));
  final contour = (Path()..addRSuperellipse(shape)).computeMetrics().single;
  return [
    for (var step = 0; step < steps; step++)
      if (contour.getTangentForOffset(contour.length * step / steps)!.position
          case final at)
        [rounded(at.dx), rounded(at.dy)],
  ];
}

Map<String, Object> measured(double width, double height, List<Radius> radii) {
  final [topLeft, topRight, bottomRight, bottomLeft] = radii;
  return {
    'width': width,
    'height': height,
    'radii': [
      for (final radius in radii) [radius.x, radius.y],
    ],
    'points': outline(
      RSuperellipse.fromLTRBAndCorners(
        0,
        0,
        width,
        height,
        topLeft: topLeft,
        topRight: topRight,
        bottomRight: bottomRight,
        bottomLeft: bottomLeft,
      ),
    ),
  };
}

void main() {
  test('rounded superellipses', () {
    const round = Radius.circular(100);
    const sides = [2, 2.1, 2.2, 2.4, 2.5, 2.6, 2.8, 3, 3.2, 3.5, 4, 4.5, 5, 6, 8, 12, 20];
    final shapes = [
      for (final side in sides)
        measured(100.0 * side, 100.0 * side, List.filled(4, round)),
      measured(400, 240, List.filled(4, round)),
      measured(400, 240, List.filled(4, const Radius.elliptical(100, 60))),
      measured(400, 240, const [
        round,
        Radius.circular(40),
        Radius.zero,
        Radius.elliptical(60, 30),
      ]),
      measured(200, 120, List.filled(4, round)),
    ];
    File(Platform.environment['DUI_FLUTTER_OUT']!)
        .writeAsStringSync(jsonEncode({'superellipses': shapes}));
  });
}
