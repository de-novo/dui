// How the pages of Material page routes move on Android every 25 ms while a route is pushed and
// popped: where the page that comes and the page below it are, and how opaque each one is through
// the fades around it. Run by scripts/platforms/flutter-routes.mjs, which writes
// fixtures/native-motion/flutter-routes.json.
import 'dart:convert';
import 'dart:io';

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';

const step = Duration(milliseconds: 25);
const steps = 28;

/// A Material page route of the application with lengths of its own.
class TimedRoute<T> extends MaterialPageRoute<T> {
  TimedRoute({required super.builder});

  @override
  Duration get transitionDuration => const Duration(milliseconds: 600);

  @override
  Duration get reverseTransitionDuration => const Duration(milliseconds: 200);
}

/// The left edge of the page with `key` and the product of the opacities of the fades around it;
/// no edge when the page is not there.
Map<String, double?> placeOf(WidgetTester tester, Key key) {
  final page = find.byKey(key);
  if (page.evaluate().isEmpty) return {'x': null, 'opacity': 0};
  final fades = tester.widgetList<FadeTransition>(find.ancestor(of: page, matching: find.byType(FadeTransition)));
  final opacity = fades.fold<double>(1, (product, fade) => product * fade.opacity.value);
  return {'x': tester.getTopLeft(page).dx, 'opacity': opacity};
}

/// Both pages every 25 ms after the route is pushed, or popped after it came in.
Future<List<Object>> moving(WidgetTester tester, Route<void> Function(WidgetBuilder builder) route, bool pops) async {
  final navigator = GlobalKey<NavigatorState>();
  const home = ValueKey('home');
  const top = ValueKey('top');
  await tester.pumpWidget(MaterialApp(
    navigatorKey: navigator,
    debugShowCheckedModeBanner: false,
    theme: ThemeData(platform: TargetPlatform.android),
    home: const ColoredBox(key: home, color: Color(0xffff0000), child: SizedBox.expand()),
  ));
  navigator.currentState!.push(route((_) => const ColoredBox(key: top, color: Color(0xff0000ff), child: SizedBox.expand())));
  if (pops) {
    await tester.pumpAndSettle();
    navigator.currentState!.pop();
  }
  await tester.pump();
  final samples = <Object>[];
  for (var index = 0; index <= steps; index++) {
    if (index > 0) await tester.pump(step);
    samples.add({'top': placeOf(tester, top), 'below': placeOf(tester, home)});
  }
  await tester.pumpWidget(const SizedBox());
  return samples;
}

void main() {
  final facts = <String, Object>{};
  tearDownAll(() => File(Platform.environment['DUI_ROUTES_OUT']!).writeAsStringSync(jsonEncode(facts)));

  testWidgets('Material page routes on Android', (tester) async {
    tester.view.physicalSize = const Size(400, 800);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    MaterialPageRoute<void> plain(WidgetBuilder builder) => MaterialPageRoute<void>(builder: builder);
    TimedRoute<void> timed(WidgetBuilder builder) => TimedRoute<void>(builder: builder);
    facts['stepMs'] = step.inMilliseconds;
    facts['width'] = 400;
    facts['plain'] = {'push': await moving(tester, plain, false), 'pop': await moving(tester, plain, true)};
    facts['timed'] = {'push': await moving(tester, timed, false), 'pop': await moving(tester, timed, true)};
  });
}
