// The reference metrics for the layout tests, from Flutter's own paragraph engine.
import 'dart:io';

import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';

import 'host_test.dart' show loadFont;
import 'styles.dart' show fractional;

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  setUpAll(() => loadFont('Roboto', ['Roboto-Regular.ttf'], Platform.environment['DUI_FLUTTER_FONTS']!));

  for (final leading in TextLeadingDistribution.values) {
    for (final (factor, scale) in [(1.6, 1.0), (1.61, 1.0), (1.63, 1.25)]) {
      test('${leading.name} at 14 × $factor, text scale $scale', () {
        final widget = fractional(factor, leading, scale).$1 as Text;
        final painter = TextPainter(
          text: TextSpan(text: widget.data, style: widget.style),
          textDirection: TextDirection.ltr,
          textScaler: widget.textScaler!,
        )..layout();
        addTearDown(painter.dispose);
        final lines = painter.computeLineMetrics();
        final height = (14 * scale * factor).round();
        final alphabetic = painter.computeDistanceToActualBaseline(TextBaseline.alphabetic);
        expect(lines, hasLength(6));
        expect(alphabetic, closeTo(lines.first.ascent, 0.00002));
        expect(painter.height, height * lines.length);
        for (final line in lines) {
          expect(line.height, height);
          expect(line.baseline, closeTo((line.lineNumber + 1) * height - line.descent, 0.00002));
        }
        print('${leading.name} $factor $scale: height $height, alphabetic $alphabetic, baselines ${lines.map((line) => line.baseline).toList()}');
      });
    }
  }
}
