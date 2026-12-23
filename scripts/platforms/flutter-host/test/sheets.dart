// What the page below a sheet of iOS looks like while the sheet comes and goes.
import 'package:flutter/cupertino.dart';
import 'package:flutter_test/flutter_test.dart';

const _page = ValueKey('page');
const _size = Size(390, 844);

typedef _Scene = ({double top, Brightness brightness, bool overSheet, bool pops});

const _scenes = <_Scene>[
  (top: 0, brightness: Brightness.light, overSheet: false, pops: false),
  (top: 0, brightness: Brightness.light, overSheet: false, pops: true),
  (top: 20, brightness: Brightness.light, overSheet: false, pops: false),
  (top: 59, brightness: Brightness.dark, overSheet: false, pops: false),
  (top: 59, brightness: Brightness.dark, overSheet: false, pops: true),
  (top: 59, brightness: Brightness.light, overSheet: true, pops: false),
  (top: 59, brightness: Brightness.light, overSheet: true, pops: true),
];

const _content = SizedBox.expand(key: _page);

/// The corners of the clip nearest to the page, from the top left one clockwise.
List<double> _corners(WidgetTester tester) {
  final clip = tester.widget<ClipRSuperellipse>(find.ancestor(of: find.byKey(_page), matching: find.byType(ClipRSuperellipse)).first);
  final radius = clip.borderRadius.resolve(TextDirection.ltr);
  return [for (final corner in [radius.topLeft, radius.topRight, radius.bottomRight, radius.bottomLeft]) corner.x];
}

/// The color that the transition lays over the page, and how much of it shows.
Map<String, Object> _veil(WidgetTester tester) {
  final clip = find.ancestor(of: find.byKey(_page), matching: find.byType(ClipRSuperellipse)).first;
  final fade = find.descendant(of: clip, matching: find.byType(FadeTransition));
  if (fade.evaluate().isEmpty) return {};
  final box = tester.widget<ColoredBox>(find.descendant(of: fade.last, matching: find.byType(ColoredBox)).last);
  return {
    'veil': '#${(box.color.toARGB32() & 0xffffff).toRadixString(16).padLeft(6, '0')}',
    'shade': tester.widget<FadeTransition>(fade.last).opacity.value,
  };
}

Future<Map<String, Object>> _below(WidgetTester tester, _Scene scene) async {
  tester.view.viewPadding = FakeViewPadding(top: scene.top);
  final navigator = GlobalKey<NavigatorState>();
  const empty = SizedBox.expand();
  await tester.pumpWidget(CupertinoApp(
    key: UniqueKey(),
    navigatorKey: navigator,
    theme: CupertinoThemeData(brightness: scene.brightness),
    home: scene.overSheet ? empty : _content,
  ));
  void push(Widget page) => navigator.currentState!.push(CupertinoSheetRoute<void>(builder: (_) => page));
  if (scene.overSheet) {
    push(_content);
    await tester.pumpAndSettle();
  }
  final rest = tester.getRect(find.byKey(_page));
  push(empty);
  await tester.pump();
  if (scene.pops) {
    await tester.pumpAndSettle();
    navigator.currentState!.pop();
    await tester.pump();
  }
  final samples = <Object>[];
  for (var step = 0; step <= 20; step++) {
    if (step > 0) await tester.pump(const Duration(milliseconds: 25));
    final box = tester.getRect(find.byKey(_page));
    samples.add({'box': [box.left, box.top, box.right, box.bottom], if (!scene.overSheet) ...{'corners': _corners(tester), ..._veil(tester)}});
  }
  return {
    'topViewPadding': scene.top,
    'brightness': '${scene.brightness}',
    'hasParentSheet': scene.overSheet,
    'phase': scene.pops ? 'enter' : 'exit',
    'rest': [rest.left, rest.top, rest.right, rest.bottom],
    'samples': samples,
  };
}

Future<List<Object>> sheets(WidgetTester tester) async {
  tester.view
    ..physicalSize = _size
    ..devicePixelRatio = 1;
  addTearDown(tester.view.reset);
  return [for (final scene in _scenes) await _below(tester, scene)];
}
