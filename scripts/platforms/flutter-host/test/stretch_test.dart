// The pixels of Flutter's own stretch shader: rows of a box with a gradient from black to red.
// Only Impeller runs it: flutter test --enable-impeller test/stretch_test.dart
// `edge_stretch.rs` of the GPUI renderer holds these numbers.
import 'dart:ui' as ui;

import 'package:flutter/material.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  testWidgets('stretch', (tester) async {
    const boundary = ValueKey('boundary');
    const box = DecoratedBox(
      decoration: BoxDecoration(gradient: LinearGradient(begin: Alignment.topCenter, end: Alignment.bottomCenter, colors: [Color(0xff000000), Color(0xffff0000)])),
      child: SizedBox.expand(),
    );
    for (final strength in const [0.0, 0.5, -0.3, 1.0]) {
      await tester.pumpWidget(Center(child: RepaintBoundary(key: boundary, child: SizedBox(width: 40, height: 200, child: Directionality(textDirection: TextDirection.ltr, child: StretchEffect(stretchStrength: strength, axis: Axis.vertical, child: box))))));
      // The shader loads in the background.
      await tester.runAsync(() => Future<void>.delayed(const Duration(milliseconds: 300)));
      await tester.pump();
      final render = tester.renderObject<RenderRepaintBoundary>(find.byKey(boundary));
      final bytes = (await tester.runAsync(() async => (await render.toImage()).toByteData()))!;
      debugPrint('$strength: ${[for (var row = 0; row < 200; row += 20) bytes.getUint8((row * 40 + 20) * 4)]}');
    }
  }, skip: !ui.ImageFilter.isShaderFilterSupported);
}
