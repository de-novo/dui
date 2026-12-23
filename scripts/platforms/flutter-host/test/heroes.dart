// Where a hero is on its flight, and what the box below it sees on the page it flies to.
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';

const _small = Rect.fromLTWH(10, 20, 40, 30);
const _large = Rect.fromLTWH(60, 80, 100, 120);
const _below = SizedBox(width: 5, height: 5);

Widget _page(Rect box, {Key? below}) => Align(
      alignment: Alignment.topLeft,
      child: Padding(
        padding: EdgeInsets.only(left: box.left, top: box.top),
        child: Column(crossAxisAlignment: CrossAxisAlignment.start, mainAxisSize: MainAxisSize.min, children: [
          Hero(
            tag: 'box',
            createRectTween: (from, to) => RectTween(begin: from, end: to),
            child: SizedBox(key: const ValueKey('hero'), width: box.width, height: box.height),
          ),
          KeyedSubtree(key: below, child: _below),
        ]),
      ),
    );

List<double> _box(Rect box) => [box.left, box.top, box.width, box.height];

/// The flying content and the box below its place at every quarter of a second-long flight.
Future<List<Object>> _flight(WidgetTester tester, Rect from, Rect to) async {
  final navigator = GlobalKey<NavigatorState>();
  Route<void> route(Widget page) => PageRouteBuilder(transitionDuration: const Duration(seconds: 1), pageBuilder: (_, _, _) => page);
  await tester.pumpWidget(MaterialApp(key: UniqueKey(), navigatorKey: navigator, onGenerateRoute: (_) => route(_page(from))));
  await tester.pumpAndSettle();
  navigator.currentState!.push(route(_page(to, below: const ValueKey('below'))));
  await tester.pump();
  final samples = <Object>[];
  for (var step = 0; step <= 4; step++) {
    await tester.pump(step == 0 ? Duration.zero : const Duration(milliseconds: 250));
    samples.add({
      'content': _box(tester.getRect(find.byKey(const ValueKey('hero')).last)),
      'laidOut': [for (final side in _box(Offset.zero & tester.getSize(find.byKey(const ValueKey('hero')).last)).skip(2)) side],
      'below': [tester.getTopLeft(find.byKey(const ValueKey('below'))).dy],
    });
  }
  return samples;
}

Future<List<Object>> heroes(WidgetTester tester) async => [
      for (final (from, to) in const [(_small, _large), (_large, _small)])
        {'type': 'Hero', 'from': _box(from), 'to': _box(to), 'samples': await _flight(tester, from, to)},
    ];
