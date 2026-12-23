// The way Flutter moves a point and a box along an arc, and how its simulations move, sampled
// from the public classes. Run by scripts/platforms/motion-samples.mjs.
import 'dart:convert';
import 'dart:io';
import 'dart:ui' as ui;

import 'package:flutter/cupertino.dart';
import 'package:flutter/gestures.dart';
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

/// The circles that a render object paints: where from its middle, how large and how opaque.
List<double>? circle(RenderObject object, Offset middle) {
  final canvas = TestRecordingCanvas();
  object.paint(TestRecordingPaintingContext(canvas), Offset.zero);
  final drawn = canvas.invocations.map((call) => call.invocation).where((call) => call.memberName == #drawCircle);
  if (drawn.isEmpty) return null;
  final [Offset center, double radius, Paint paint] = drawn.first.positionalArguments;
  return [center.dx - middle.dx, center.dy - middle.dy, radius, paint.color.a];
}

const pressed = Color(0xff0000ff);

/// The circle behind a toggle every 10 ms while it is pressed, and then while it is let go.
Future<Map<String, Object>> reacting(WidgetTester tester, Widget Function(WidgetStateProperty<Color?> color) toggle) async {
  await tester.pumpWidget(MaterialApp(home: Material(child: Center(child: toggle(const WidgetStatePropertyAll(pressed))))));
  final painted = find.byWidgetPredicate((widget) => widget is CustomPaint && widget.painter is ToggleablePainter);
  final object = tester.renderObject(painted);
  final middle = (object as RenderBox).size.center(Offset.zero);
  Future<List<Object>> run() async {
    final samples = <Object>[];
    for (var step = 0; step <= 10; step++) {
      samples.add(circle(object, middle) ?? [0, 0, 0, 0]);
      await tester.pump(const Duration(milliseconds: 10));
    }
    return samples;
  }

  final gesture = await tester.startGesture(tester.getCenter(painted));
  await tester.pump(kPressTimeout);
  await tester.pump();
  final grows = await run();
  await gesture.up();
  await tester.pump();
  return {'grows': grows, 'shrinks': await run()};
}

/// The ink of a well of 100 by 40 every 25 ms, pressed 30 to the left of its middle and
/// 10 above it. `held` says that the finger stays.
Future<List<Object>> rippling(WidgetTester tester, {required bool contained, double? radius, required bool held, InteractiveInkFeatureFactory ink = InkRipple.splashFactory}) async {
  await tester.pumpWidget(MaterialApp(
    home: Material(child: Center(child: InkResponse(
      onTap: () {}, containedInkWell: contained, radius: radius, splashFactory: ink, splashColor: pressed, highlightColor: const Color(0x00000000),
      child: const SizedBox(width: 100, height: 40),
    ))),
  ));
  final surface = Material.of(tester.element(find.byType(SizedBox).last)) as RenderObject;
  final gesture = await tester.startGesture(tester.getCenter(find.byType(InkResponse)) - const Offset(30, 10));
  if (held) {
    await tester.pump(kPressTimeout);
  } else {
    await gesture.up();
  }
  await tester.pump();
  final samples = <Object>[];
  for (var step = 0; step <= 15; step++) {
    samples.add(circle(surface, const Offset(50, 20)) ?? [0, 0, 0, 0]);
    await tester.pump(const Duration(milliseconds: 25));
  }
  if (held) await gesture.up();
  await tester.pumpAndSettle();
  return samples;
}

/// How much of a menu of three items shows: the height of its panel and how opaque the panel
/// and each item are, every 25 ms while it opens and every 10 ms while it closes.
Future<Map<String, Object>> unfolding(WidgetTester tester) async {
  final controller = MenuController();
  await tester.pumpWidget(MaterialApp(home: Center(child: MenuAnchor(
    animated: true, controller: controller, menuChildren: [for (final name in const ['A', 'B', 'C']) MenuItemButton(onPressed: () {}, child: Text(name))],
    child: const SizedBox(width: 100, height: 40),
  ))));
  Iterable<double> fades(String name) => tester.widgetList<FadeTransition>(find.ancestor(of: find.text(name), matching: find.byType(FadeTransition))).map((fade) => fade.opacity.value);
  Map<String, Object> seen() => {
        'height': tester.widget<Align>(find.ancestor(of: find.text('A'), matching: find.byWidgetPredicate((widget) => widget is Align && widget.heightFactor != null)).last).heightFactor!,
        'panel': fades('A').elementAt(1),
        'items': [for (final name in const ['A', 'B', 'C']) fades(name).first],
      };
  Future<List<Object>> run(int steps, int ms) async {
    await tester.pump();
    final samples = <Object>[];
    for (var step = 0; step <= steps; step++) {
      if (step > 0) await tester.pump(Duration(milliseconds: ms));
      if (find.text('A').evaluate().isEmpty) break;
      samples.add(seen());
    }
    return samples;
  }

  controller.open();
  final opens = await run(20, 25);
  // A menu that closes before it has opened goes back along the way it came.
  await tester.pumpAndSettle();
  controller.close();
  return {'opens': opens, 'closes': await run(15, 10)};
}

/// How far a lens over text is from its place and how opaque it is, every 15 ms as it comes.
Future<List<List<double>>> magnifying(WidgetTester tester) async {
  const line = Rect.fromLTWH(200, 200, 2, 20);
  final info = ValueNotifier(MagnifierInfo(globalGesturePosition: line.center, caretRect: line, fieldBounds: line.inflate(100), currentLineBoundaries: line.inflate(100)));
  await tester.pumpWidget(CupertinoApp(home: Stack(children: [CupertinoTextMagnifier(controller: MagnifierController(), magnifierInfo: info)])));
  final samples = <List<double>>[];
  for (var step = 0; step <= 10; step++) {
    if (step > 0) await tester.pump(const Duration(milliseconds: 15));
    final lens = find.byType(RawMagnifier);
    final moved = tester.widget<Transform>(find.ancestor(of: lens, matching: find.byType(Transform)).first).transform.getTranslation();
    samples.add([moved.x, moved.y, tester.widget<RawMagnifier>(lens).decoration.opacity]);
  }
  return samples;
}

/// The glow of a scroller of this size whose fling runs into an edge, every 20 ms: how opaque it
/// is at the edge and how deep it reaches in the middle and at a tenth of the edge.
Future<List<List<double>>> glowing(WidgetTester tester, Size size, AxisDirection direction, double velocity, {required bool leading}) async {
  const boundary = ValueKey('boundary'), inside = ValueKey('inside');
  await tester.pumpWidget(const SizedBox());
  await tester.pumpWidget(Center(child: RepaintBoundary(key: boundary, child: SizedBox.fromSize(size: size, child: GlowingOverscrollIndicator(
    axisDirection: direction, color: const Color(0xff0000ff), child: const SizedBox.expand(key: inside),
  )))));
  final context = tester.element(find.byKey(inside));
  final metrics = FixedScrollMetrics(minScrollExtent: 0, maxScrollExtent: 100, pixels: leading ? 0 : 100, viewportDimension: 100, axisDirection: direction, devicePixelRatio: 1);
  OverscrollNotification(metrics: metrics, context: context, overscroll: leading ? -1 : 1, velocity: velocity).dispatch(context);
  await tester.pump();
  final render = tester.renderObject<RenderRepaintBoundary>(find.byKey(boundary));
  final across = axisDirectionToAxis(direction) == Axis.horizontal;
  final [ahead, along] = across ? [size.width.round(), size.height.round()] : [size.height.round(), size.width.round()];
  final fromEnd = leading == (direction == AxisDirection.up || direction == AxisDirection.left);
  final samples = <List<double>>[];
  for (var step = 0; step <= 40; step++) {
    if (step > 0) await tester.pump(const Duration(milliseconds: 20));
    final bytes = (await tester.runAsync(() async => (await render.toImage()).toByteData()))!;
    double alpha(int deep, int at) {
      final from = fromEnd ? ahead - 1 - deep : deep;
      return bytes.getUint8((across ? at * size.width.round() + from : from * size.width.round() + at) * 4 + 3) / 255;
    }

    final edge = alpha(0, along ~/ 2);
    double depth(int at) => edge == 0 ? 0 : [for (var deep = 0; deep < ahead; deep++) alpha(deep, at)].reduce((sum, one) => sum + one) / edge;
    samples.add([edge, depth(along ~/ 2), depth(along ~/ 10)]);
  }
  return samples;
}

/// Transitions that an application builds from those of the framework: where the content named
/// `A` or `B` is, how opaque it is and how high the box around it is, every 25 ms.
class Building {
  Building(this.tester);
  final WidgetTester tester;
  static const frame = ValueKey('frame');

  static Widget content(String name) => SizedBox(key: ValueKey(name), width: 100, height: 40);
  static Widget framed(Widget child) => MaterialApp(home: Center(child: SizedBox(key: frame, width: 100, height: 40, child: child)));

  Map<String, Object>? seen(String name) {
    final found = find.byKey(ValueKey(name));
    if (found.evaluate().isEmpty) return null;
    Iterable<T> around<T extends Widget>() => tester.widgetList<T>(find.ancestor(of: found, matching: find.byType(T)));
    final box = tester.renderObject<RenderBox>(found);
    // A page of its own fills the screen, so its content is where it is without a frame.
    final framing = find.byKey(frame);
    final inFrame = framing.evaluate().isNotEmpty && find.descendant(of: framing, matching: found).evaluate().isNotEmpty;
    final at = box.getTransformTo(inFrame ? tester.renderObject(framing) : null).storage;
    final middle = MatrixUtils.transformPoint(Matrix4.fromFloat64List(at), const Offset(50, 20)) - (inFrame ? const Offset(50, 20) : const Offset(400, 300));
    final folded = around<SizeTransition>();
    return {
      'matrix': [at[0], at[1], at[4], at[5], middle.dx, middle.dy],
      'opacity': around<FadeTransition>().fold<double>(1, (product, fade) => product * fade.opacity.value),
      if (folded.isNotEmpty) 'height': tester.getSize(find.byWidget(folded.first)).height,
    };
  }

  Future<List<Object?>> watch(String name) async {
    final samples = <Object?>[seen(name)];
    for (var step = 1; step <= 12; step++) {
      await tester.pump(const Duration(milliseconds: 25));
      samples.add(seen(name));
    }
    await tester.pumpAndSettle();
    return samples;
  }

  Future<Map<String, Object>> switching(AnimatedSwitcherTransitionBuilder builder, {Curve switchInCurve = Curves.linear, Curve switchOutCurve = Curves.linear}) async {
    Widget showing(String name) => framed(AnimatedSwitcher(
          duration: const Duration(milliseconds: 300),
          reverseDuration: const Duration(milliseconds: 200),
          switchInCurve: switchInCurve,
          switchOutCurve: switchOutCurve,
          transitionBuilder: builder,
          child: content(name),
        ));
    final samples = <String, Object>{};
    for (final (way, name) in const [('enter', 'B'), ('exit', 'A')]) {
      await tester.pumpWidget(const SizedBox());
      await tester.pumpWidget(showing('A'));
      await tester.pumpAndSettle();
      await tester.pumpWidget(showing('B'));
      samples[way] = await watch(name);
    }
    return samples;
  }

  Future<Map<String, Object>> asking() async {
    await tester.pumpWidget(const CupertinoApp(home: SizedBox()));
    final context = tester.element(find.byType(SizedBox).first);
    final navigator = Navigator.of(context);
    navigator.push(CupertinoDialogRoute<void>(
      context: context,
      builder: (_) => Center(child: content('A')),
      transitionBuilder: (_, animation, _, child) => ScaleTransition(scale: animation, child: child),
    ));
    await tester.pump();
    final enter = await watch('A');
    navigator.pop();
    await tester.pump();
    return {'enter': enter, 'exit': await watch('A')};
  }

  Future<Map<String, Object>> halves() async {
    final controller = AnimationController(vsync: tester, duration: const Duration(milliseconds: 300), reverseDuration: const Duration(milliseconds: 200));
    addTearDown(controller.dispose);
    await tester.pumpWidget(framed(DualTransitionBuilder(
      animation: controller,
      forwardBuilder: (_, animation, child) => ScaleTransition(scale: animation, child: child),
      reverseBuilder: (_, animation, child) => FadeTransition(opacity: Tween<double>(begin: 1, end: 0).animate(CurvedAnimation(parent: animation, curve: Curves.easeIn)), child: child),
      child: content('A'),
    )));
    controller.forward();
    await tester.pump();
    final enter = await watch('A');
    controller.reverse();
    await tester.pump();
    return {'enter': enter, 'exit': await watch('A')};
  }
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

  testWidgets('splashes', (tester) async {
    facts['reactions'] = {
      'Checkbox': await reacting(tester, (color) => Checkbox(value: false, onChanged: (_) {}, splashRadius: 30, overlayColor: color)),
      'Radio': await reacting(tester, (color) => RadioGroup<int>(groupValue: 0, onChanged: (_) {}, child: Radio<int>(value: 1, overlayColor: color))),
    };
    facts['ripples'] = {
      'free': await rippling(tester, contained: false, radius: 30, held: false),
      'cut': await rippling(tester, contained: true, held: false),
      'held': await rippling(tester, contained: true, radius: 40, held: true),
    };
    facts['splashes'] = {
      'free': await rippling(tester, contained: false, radius: 120.5, held: false, ink: InkSplash.splashFactory),
      'cut': await rippling(tester, contained: true, radius: 60, held: false, ink: InkSplash.splashFactory),
      'held': await rippling(tester, contained: false, radius: 40, held: true, ink: InkSplash.splashFactory),
    };
  });

  testWidgets('menus and lenses', (tester) async {
    facts['unfolding'] = await unfolding(tester);
    facts['magnifying'] = await magnifying(tester);
  });

  testWidgets('built transitions', (tester) async {
    final building = Building(tester);
    facts['built'] = {
      'zooms': await building.switching(
        (child, animation) => FadeTransition(
          opacity: animation,
          child: ScaleTransition(alignment: Alignment.topLeft, scale: CurvedAnimation(parent: animation, curve: Curves.easeIn, reverseCurve: Curves.fastOutSlowIn), child: child),
        ),
        switchInCurve: Curves.easeOut,
        switchOutCurve: Curves.easeInOut,
      ),
      'turns': await building.switching((child, animation) => SlideTransition(
            position: Tween(begin: const Offset(0.5, -1), end: Offset.zero).animate(CurvedAnimation(parent: animation, curve: Curves.easeOut)),
            child: RotationTransition(turns: Tween<double>(begin: 0.75, end: 1).animate(animation), child: child),
          )),
      'unfolds': await building.switching((child, animation) => SizeTransition(sizeFactor: CurvedAnimation(parent: animation, curve: Curves.easeIn), child: child)),
      'asks': await building.asking(),
      'halves': await building.halves(),
    };
  });

  testWidgets('glowing edges', (tester) async {
    facts['glowing'] = [
      for (final (size, direction, velocity, leading) in const [
        (Size(200, 300), AxisDirection.down, 5000.0, true),
        (Size(200, 300), AxisDirection.down, 900.0, false),
        (Size(300, 200), AxisDirection.down, 20000.0, true),
        (Size(300, 200), AxisDirection.right, 5000.0, true),
        (Size(300, 200), AxisDirection.left, 8000.0, true),
        (Size(200, 300), AxisDirection.up, 5000.0, false),
      ])
        {
          'size': [size.width, size.height], 'axisDirection': '$direction', 'velocity': velocity, 'side': leading ? 'leading' : 'trailing',
          'samples': await glowing(tester, size, direction, velocity, leading: leading),
        },
    ];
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
