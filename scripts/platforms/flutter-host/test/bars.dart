// How the parts of two navigation bars of iOS fly while one page comes over the other.
import 'package:flutter/cupertino.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';

const _size = Size(390, 844);
const _roles = {
  'Navigation bar render box': 'background',
  'Leading': 'leading',
  'Back chevron': 'backChevron',
  'Back label': 'backLabel',
  'Middle': 'middle',
  'Trailing': 'trailing',
  'Large title': 'largeTitle',
  'Navigation bar bottom': 'bottom',
};

/// A page with a bar: `large` has a large title, and the other fields say which parts it has.
typedef _Page = ({String title, bool large, bool leading, bool trailing, bool bottom});
typedef _Scene = ({_Page below, _Page above, TextDirection direction});

_Page _page(String title, {bool large = false, bool leading = false, bool trailing = false, bool bottom = false}) =>
    (title: title, large: large, leading: leading, trailing: trailing, bottom: bottom);

final _scenes = <_Scene>[
  (below: _page('First'), above: _page('Second', trailing: true), direction: TextDirection.ltr),
  (below: _page('First', large: true, trailing: true), above: _page('Second'), direction: TextDirection.ltr),
  (below: _page('First'), above: _page('Second', large: true, bottom: true), direction: TextDirection.ltr),
  (below: _page('First', large: true, bottom: true), above: _page('Second', leading: true), direction: TextDirection.ltr),
  (below: _page('First', leading: true), above: _page('Second', leading: true), direction: TextDirection.ltr),
  (below: _page('First', large: true), above: _page('Second', large: true), direction: TextDirection.rtl),
];

const _bottom = PreferredSize(preferredSize: Size.fromHeight(40), child: SizedBox(height: 40, child: Center(child: Text('Bottom'))));

Widget _built(_Page page) {
  final leading = page.leading ? const Text('Lead') : null;
  final trailing = page.trailing ? const Text('Trail') : null;
  if (!page.large) {
    return CupertinoPageScaffold(
      navigationBar: CupertinoNavigationBar(leading: leading, middle: null, trailing: trailing, backgroundColor: const Color(0xffeeeeee), automaticBackgroundVisibility: false),
      child: const SizedBox.expand(),
    );
  }
  return CupertinoPageScaffold(
    child: CustomScrollView(slivers: [
      CupertinoSliverNavigationBar(leading: leading, trailing: trailing, bottom: page.bottom ? _bottom : null, backgroundColor: const Color(0xffeeeeee), automaticBackgroundVisibility: false),
    ]),
  );
}

Route<void> _route(_Page page) => CupertinoPageRoute<void>(title: page.title, builder: (_) => _built(page));

List<double> _box(Rect box) => [box.left, box.top, box.width, box.height];
String _hex(Color color) => '#${color.toARGB32().toRadixString(16).padLeft(8, '0').substring(2)}${color.toARGB32().toRadixString(16).padLeft(8, '0').substring(0, 2)}';

/// The text of an element, without the ones that show nothing.
RenderParagraph? _text(Element root) {
  RenderParagraph? found;
  void visit(Element element) {
    if (element.renderObject case final RenderParagraph text) found ??= text;
    element.visitChildren(visit);
  }

  visit(root);
  return found;
}

Map<String, Object> _style(RenderParagraph text) {
  TextStyle? style;
  text.text.visitChildren((span) {
    style = (span.style?.fontSize == null ? null : span.style) ?? style;
    return true;
  });
  style = text.text.style?.merge(style) ?? style;
  return {
    'fontSize': style!.fontSize!,
    'fontWeight': (style!.fontWeight ?? FontWeight.normal).value,
    'letterSpacing': style!.letterSpacing ?? 0,
    'fontFamily': style!.fontFamily ?? '',
    'color': _hex(CupertinoDynamicColor.resolve(style!.color!, text.debugCreator is DebugCreator ? (text.debugCreator! as DebugCreator).element : throw StateError('no element'))),
  };
}

Rect _placeOf(RenderBox box) => MatrixUtils.transformRect(box.getTransformTo(null), Offset.zero & box.size);

/// The parts of the bar in the last page at rest.
Map<String, Object> _parts(WidgetTester tester, String title) {
  final parts = <String, Object>{};
  final all = find.byWidgetPredicate((widget) => widget.key is GlobalKey && _roles.keys.any((name) => '${widget.key}'.contains(name)));
  for (final element in all.evaluate()) {
    final name = _roles.keys.firstWhere((name) => '${element.widget.key}'.contains(name));
    final box = element.renderObject! as RenderBox;
    final text = _text(element);
    parts[_roles[name]!] = {'box': _box(_placeOf(box)), if (text != null && name != 'Navigation bar render box') ...{'textBox': _box(_placeOf(text)), 'style': _style(text)}};
  }
  return parts;
}

double _opacityOf(Element element) {
  var opacity = 1.0;
  void visit(Element inner) {
    if (inner.widget case final FadeTransition fade) opacity *= fade.opacity.value;
    if (inner.renderObject is RenderParagraph) return;
    inner.visitChildren(visit);
  }

  visit(element);
  return opacity;
}

/// What each flying part looks like, from the lowest to the highest one.
List<Object> _flying(WidgetTester tester) {
  final flight = find.byWidgetPredicate((widget) => '${widget.runtimeType}' == '_NavigationBarTransition');
  if (flight.evaluate().isEmpty) return const [];
  final stack = find.descendant(of: flight, matching: find.byType(Stack)).evaluate().first;
  final parts = <Object>[];
  stack.visitChildren((element) {
    final text = _text(element);
    final box = element.renderObject! as RenderBox;
    parts.add({
      'opacity': _opacityOf(element),
      if (text == null) 'box': _box(_placeOf(box)) else ...{'text': text.text.toPlainText(), 'textBox': _box(_placeOf(text)), 'style': _style(text)},
    });
  });
  return parts;
}

Future<Map<String, Object>> _flight(WidgetTester tester, _Scene scene) async {
  final navigator = GlobalKey<NavigatorState>();
  await tester.pumpWidget(CupertinoApp(
    key: UniqueKey(),
    navigatorKey: navigator,
    builder: (_, child) => Directionality(textDirection: scene.direction, child: child!),
    onGenerateRoute: (_) => _route(scene.below),
  ));
  await tester.pumpAndSettle();
  final below = _parts(tester, scene.below.title);
  navigator.currentState!.push(_route(scene.above));
  Future<List<Object>> run() async {
    final samples = <Object>[];
    await tester.pump();
    for (var step = 0; step <= 10; step++) {
      await tester.pump(Duration(milliseconds: step == 0 ? 0 : (step == 10 ? 49 : 50)));
      samples.add(_flying(tester));
    }
    return samples;
  }

  final comes = await run();
  await tester.pumpAndSettle();
  final above = _parts(tester, scene.above.title);
  navigator.currentState!.pop();
  final goes = await run();
  await tester.pumpAndSettle();
  return {'direction': scene.direction.name, 'belowLarge': scene.below.large, 'aboveLarge': scene.above.large, 'below': below, 'above': above, 'comes': comes, 'goes': goes};
}

Future<List<Object>> bars(WidgetTester tester) async {
  tester.view
    ..physicalSize = _size
    ..devicePixelRatio = 1;
  addTearDown(tester.view.reset);
  return [for (final scene in _scenes) await _flight(tester, scene)];
}
