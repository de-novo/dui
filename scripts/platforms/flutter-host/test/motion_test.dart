// The way Flutter moves a point and a box along an arc, and how its simulations move, sampled
// from the public classes. Run by scripts/platforms/motion-samples.mjs.
import 'dart:convert';
import 'dart:io';
import 'dart:ui' as ui;

import 'package:flutter/cupertino.dart';
import 'package:flutter/material.dart';
import 'package:flutter/physics.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';

const steps = 20;

List<Object> way(List<double> Function(double t) at) => [for (var step = 0; step <= steps; step++) at(step / steps)];

List<double> edges(Rect box) => [box.left, box.top, box.right, box.bottom];

/// Every tenth of a second: where a simulation is and how fast.
List<Object> run(Simulation simulation, int tenths) => [
      for (var tenth = 0; tenth <= tenths; tenth++) [simulation.x(tenth / 10), simulation.dx(tenth / 10)],
    ];

/// How much of a list's scroll indicator shows, every twentieth of a second after a drag ends.
Future<List<double>> fading(WidgetTester tester, Widget Function(ScrollController controller, Widget child) bar) async {
  final controller = ScrollController();
  final list = ListView(controller: controller, children: [for (var row = 0; row < 40; row++) const SizedBox(height: 50)]);
  await tester.pumpWidget(MaterialApp(theme: ThemeData(platform: TargetPlatform.android), home: bar(controller, list)));
  final gesture = await tester.startGesture(const Offset(200, 400));
  await gesture.moveBy(const Offset(0, -100));
  await tester.pump(const Duration(seconds: 1));
  // Held still before the end, so that nothing flings.
  await gesture.moveBy(Offset.zero, timeStamp: const Duration(seconds: 2));
  await gesture.up(timeStamp: const Duration(seconds: 3));
  await tester.pump();
  final painter = tester.widgetList<CustomPaint>(find.byType(CustomPaint)).map((paint) => paint.foregroundPainter).whereType<ScrollbarPainter>().first;
  final shown = <double>[];
  for (var step = 0; step <= 40; step++) {
    shown.add(painter.fadeoutOpacityAnimation.value);
    await tester.pump(const Duration(milliseconds: 50));
  }
  return shown;
}

/// When the cursor of a field changes how opaque it is, to the millisecond, and to what.
Future<List<List<num>>> blinking(WidgetTester tester, bool fades) async {
  final focus = FocusNode();
  final controller = TextEditingController(text: 'a');
  await tester.pumpWidget(MaterialApp(home: Material(child: EditableText(
    key: ValueKey(fades), controller: controller, focusNode: focus, style: const TextStyle(), cursorColor: const Color(0xff000000), backgroundCursorColor: const Color(0xff888888), cursorOpacityAnimates: fades,
  ))));
  focus.requestFocus();
  await tester.pump();
  final state = tester.state<EditableTextState>(find.byType(EditableText));
  final changes = <List<num>>[];
  for (var time = 0; time <= 2100; time++) {
    final shown = state.renderEditable.cursorColor!.a;
    if (changes.isEmpty || changes.last[1] != shown) changes.add([time, shown]);
    await tester.pump(const Duration(milliseconds: 1));
  }
  focus.unfocus();
  await tester.pump();
  return changes;
}

/// A mark under the chosen tab that writes down where it is painted.
class Watched extends Decoration {
  const Watched(this.seen);
  final List<Rect> seen;
  @override
  BoxPainter createBoxPainter([VoidCallback? onChanged]) => WatchedPainter(seen);
}

class WatchedPainter extends BoxPainter {
  WatchedPainter(this.seen);
  final List<Rect> seen;
  @override
  void paint(Canvas canvas, Offset offset, ImageConfiguration configuration) => seen.add(offset & configuration.size!);
}

/// Where the mark is, every hundredth of a second after another tab is chosen.
Future<Map<String, Object>> marking(WidgetTester tester, int from, int to, TextDirection direction) async {
  final seen = <Rect>[];
  final controller = TabController(length: 3, initialIndex: from, vsync: tester);
  await tester.pumpWidget(MaterialApp(
    home: Directionality(
      textDirection: direction,
      child: Material(child: TabBar(controller: controller, indicator: Watched(seen), tabs: const [Text('A'), Text('Second'), Text('The third')])),
    ),
  ));
  final samples = [edges(seen.last)];
  controller.animateTo(to);
  await tester.pump();
  for (var step = 1; step <= 30; step++) {
    await tester.pump(const Duration(milliseconds: 10));
    samples.add(edges(seen.last));
  }
  await tester.pumpWidget(const SizedBox());
  controller.dispose();
  return {'from': samples.first, 'to': samples.last, 'samples': samples};
}

/// How large and opaque a blue page is while it comes over a red one with a black mark, or goes,
/// how opaque the green under it is, and how large the red page is, read from the pictures: the
/// edge of the blue page on the middle row, and that of the mark on a row above the blue page.
Future<List<Object>> zooming(WidgetTester tester, bool pops) async {
  final screen = GlobalKey();
  final navigator = GlobalKey<NavigatorState>();
  await tester.pumpWidget(RepaintBoundary(
    key: screen,
    child: MaterialApp(
      navigatorKey: navigator,
      debugShowCheckedModeBanner: false,
      theme: ThemeData(platform: TargetPlatform.android, pageTransitionsTheme: const PageTransitionsTheme(builders: {TargetPlatform.android: ZoomPageTransitionsBuilder(backgroundColor: Color(0xff00ff00))})),
      home: const ColoredBox(color: Color(0xffff0000), child: Align(alignment: Alignment.topLeft, child: Padding(padding: EdgeInsets.only(left: 100), child: ColoredBox(color: Color(0xff000000), child: SizedBox(width: 100, height: 600))))),
    ),
  ));
  void push() => navigator.currentState!.push(MaterialPageRoute<void>(builder: (_) => const ColoredBox(color: Color(0xff0000ff), child: SizedBox.expand())));
  push();
  if (pops) {
    await tester.pumpAndSettle();
    navigator.currentState!.pop();
  }
  await tester.pump();
  final samples = <Object>[];
  for (var step = 0; step <= 12; step++) {
    if (step > 0) await tester.pump(const Duration(milliseconds: 25));
    final pixels = (await tester.runAsync(() async {
      final picture = await (screen.currentContext!.findRenderObject()! as RenderRepaintBoundary).toImage();
      return picture.toByteData(format: ui.ImageByteFormat.rawRgba);
    }))!;
    List<int> at(int x, int y) => [for (var part = 0; part < 3; part++) pixels.getUint8((y * 800 + x) * 4 + part)];
    // Where the color of the start of a row gives way to that of its end, within a pixel.
    double edge(int y, int part, int start, int end) {
      final (first, last) = (at(start, y)[part], at(end, y)[part]);
      return start + [for (var x = start; x < end; x++) (at(x, y)[part] - last) / (first - last)].reduce((sum, share) => sum + share);
    }
    final opacity = at(400, 300)[2] / 255;
    final [red, green, blue] = at(0, 300);
    final page = opacity > 0 && blue == 0 ? edge(300, 2, 0, 80) : 0.0;
    samples.add({
      'opacity': opacity,
      if (opacity > 0 && blue == 0) 'scale': 1 - page / 400,
      if (blue == 0) 'veil': green / (red + green),
      // The row is five pixels from the top, and the mark begins 300 to the left of the middle.
      if (opacity == 0 || page * 300 / 400 > 6) 'below': (400 - edge(5, 0, 60, 130)) / 300,
    });
  }
  await tester.pumpWidget(const SizedBox());
  return samples;
}

void main() {
  final facts = <String, Object>{};
  tearDownAll(() => File(Platform.environment['DUI_MOTION_OUT']!).writeAsStringSync(jsonEncode(facts)));

  testWidgets('scroll indicators', (tester) async {
    facts['fading'] = {
      'RawScrollbar': await fading(tester, (controller, child) => RawScrollbar(controller: controller, child: child)),
      'Scrollbar': await fading(tester, (controller, child) => Scrollbar(controller: controller, child: child)),
      'CupertinoScrollbar': await fading(tester, (controller, child) => CupertinoScrollbar(controller: controller, child: child)),
    };
  });

  testWidgets('cursors', (tester) async {
    facts['blinking'] = {'jumps': await blinking(tester, false), 'fades': await blinking(tester, true)};
  });

  testWidgets('zooming pages', (tester) async {
    facts['zooming'] = {'push': await zooming(tester, false), 'pop': await zooming(tester, true)};
  });

  testWidgets('tab indicators', (tester) async {
    facts['indicators'] = [
      await marking(tester, 0, 1, TextDirection.ltr),
      await marking(tester, 2, 0, TextDirection.ltr),
      await marking(tester, 0, 2, TextDirection.rtl),
      await marking(tester, 2, 1, TextDirection.rtl),
    ];
  });

  test('motion', () {
    const ways = [Offset(200, 100), Offset(100, 200), Offset(-200, 100), Offset(200, -100), Offset(-200, -100), Offset(-100, 200), Offset(100, 100), Offset(150, 0), Offset(300, 1.5)];
    const from = Rect.fromLTRB(0, 0, 100, 50);
    const boxes = [Rect.fromLTRB(200, 100, 260, 220), Rect.fromLTRB(-300, 40, -100, 300), Rect.fromLTRB(20, -200, 220, -150)];
    BouncingScrollSimulation bounce(double position, double velocity, double friction) => BouncingScrollSimulation(
          position: position,
          velocity: velocity,
          leadingExtent: 0,
          trailingExtent: 1000,
          spring: SpringDescription.withDampingRatio(mass: 0.5, stiffness: 100, ratio: 1.1),
          constantDeceleration: friction,
        );
    facts.addAll({
      'points': [
        for (final to in ways)
          {'to': [to.dx, to.dy], 'samples': way((t) => [MaterialPointArcTween(begin: Offset.zero, end: to).lerp(t)].expand((at) => [at.dx, at.dy]).toList())},
      ],
      'boxes': [
        for (final to in boxes)
          {
            'from': edges(from),
            'to': edges(to),
            'corners': way((t) => edges(MaterialRectArcTween(begin: from, end: to).lerp(t))),
            'center': way((t) => edges(MaterialRectCenterArcTween(begin: from, end: to).lerp(t)!)),
          },
      ],
      'clamped': [
        {
          'friction': {'drag': 0.135, 'position': 0, 'velocity': 1000},
          'xMin': 0,
          'xMax': 300,
          'dxMin': -200,
          'dxMax': 600,
          'samples': run(ClampedSimulation(FrictionSimulation(0.135, 0, 1000), xMin: 0, xMax: 300, dxMin: -200, dxMax: 600), 20),
        },
      ],
      'bouncing': [
        for (final (position, velocity) in [(500.0, 800.0), (500.0, 3000.0), (500.0, -3000.0), (-80.0, 0.0), (1100.0, 500.0)])
          {'position': position, 'velocity': velocity, 'samples': run(bounce(position, velocity, 0), 30)},
      ],
    });
  });
}
