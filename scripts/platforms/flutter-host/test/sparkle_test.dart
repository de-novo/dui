// The pixels of Flutter's own sparkling ink: a well of 60 by 24 that is pressed 18 to the left
// of its middle and 6 above it, at several times. The ink is all that is drawn, so the pixels
// have its color times its alpha. `DUI_SPARKLE_OUT` is the file to write.
import 'dart:convert';
import 'dart:io';
import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:flutter/gestures.dart';
import 'package:flutter/material.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';

const ink = Color(0x993366cc);
const size = Size(60, 24);
const press = Offset(-18, -6);

Future<Map<String, Object>> sparkling(WidgetTester tester, {required int ms, required double pixelRatio}) async {
  const boundary = ValueKey('boundary');
  await tester.pumpWidget(MaterialApp(
    home: Center(child: RepaintBoundary(key: boundary, child: Material(type: MaterialType.transparency, child: InkResponse(
      onTap: () {}, containedInkWell: true, splashFactory: InkSparkle.constantTurbulenceSeedSplashFactory, splashColor: ink, highlightColor: const Color(0x00000000),
      child: SizedBox.fromSize(size: size),
    )))),
  ));
  final gesture = await tester.startGesture(tester.getCenter(find.byType(InkResponse)) + press);
  await tester.pump(kPressTimeout);
  await gesture.up();
  // The shader loads in the background.
  await tester.runAsync(() => Future<void>.delayed(const Duration(milliseconds: 100)));
  await tester.pump();
  await tester.pump(Duration(milliseconds: ms));
  final render = tester.renderObject<RenderRepaintBoundary>(find.byKey(boundary));
  final bytes = (await tester.runAsync(() async => (await render.toImage(pixelRatio: pixelRatio)).toByteData()))!;
  await tester.pumpAndSettle();
  // How far the circle has grown. It does so for three quarters of the 617 ms.
  final grown = Curves.fastOutSlowIn.transform(math.min(ms / 617 / 0.75, 1));
  return {'ms': ms, 'grown': grown, 'pixelRatio': pixelRatio, 'rgba': base64Encode(bytes.buffer.asUint8List())};
}

void main() {
  testWidgets('sparkle', (tester) async {
    final samples = [
      for (final ms in const [40, 120, 240, 400, 560]) await sparkling(tester, ms: ms, pixelRatio: 1),
      await sparkling(tester, ms: 240, pixelRatio: 2),
    ];
    File(Platform.environment['DUI_SPARKLE_OUT']!).writeAsStringSync(jsonEncode({
      'impeller': ui.ImageFilter.isShaderFilterSupported,
      'size': [size.width, size.height], 'press': [press.dx, press.dy], 'color': '#3366cc99', 'seed': 1337, 'samples': samples,
    }));
  });
}
