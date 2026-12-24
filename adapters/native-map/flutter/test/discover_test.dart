import 'dart:io';

import 'package:path/path.dart' as p;

import '../bin/discover.dart' as adapter;

void expect(bool pass, String message) {
  if (!pass) throw StateError(message);
}

List<Map<String, Object>> screens(Map<String, Object> result) =>
    result['screens'] as List<Map<String, Object>>;

List<Map<String, Object>> edges(Map<String, Object> result) =>
    result['edges'] as List<Map<String, Object>>;

List<Map<String, Object>> unresolvedEdges(Map<String, Object> result) =>
    result['unresolvedEdges'] as List<Map<String, Object>>;

Future<void> main(List<String> args) async {
  final root = await Directory.systemTemp.createTemp('dui-flutter-routes-');
  try {
    await File(p.join(root.path, 'pubspec.yaml')).writeAsString('''
name: travel_maps
dependencies:
  flutter:
    sdk: flutter
  go_router: any
''');
    await File(p.join(root.path, 'analysis_options.yaml'))
        .writeAsString('analyzer:\n  exclude:\n    - lib/omitted.dart\n');
    final lib = await Directory(p.join(root.path, 'lib')).create();
    await File(p.join(lib.path, 'omitted.dart')).writeAsString(
      "import 'package:flutter/material.dart'; final ignored = MaterialApp(home: page());",
    );
    await File(p.join(lib.path, 'routes.dart')).writeAsString('''
import 'package:go_router/go_router.dart' as nav;
class Names { static const detail = 'item/:id'; }
final children = [
  nav.GoRoute(path: Names.detail, name: 'item', builder: (_, __) => page()),
];
''');
    await File(p.join(lib.path, 'main.dart')).writeAsString('''
import 'package:go_router/go_router.dart' as nav;
import 'package:flutter/material.dart' show MaterialApp, MaterialPageRoute, Navigator;
import 'package:travel_maps/routes.dart';
const places = '/places';
final router = nav.GoRouter(routes: [
  nav.ShellRoute(routes: [
    nav.GoRoute(path: places, builder: (_, __) => page(), routes: [...children]),
    nav.GoRoute(path: '/old', redirect: (_, __) => places),
    nav.GoRoute(path: runtimePath(), builder: (_, __) => page()),
  ]),
  nav.StatefulShellRoute.indexedStack(branches: [
    nav.StatefulShellBranch(routes: [
      nav.GoRoute(path: '/branch', builder: (_, __) => page()),
    ]),
  ]),
]);
final imperial = MaterialPageRoute(builder: (_) => page());
final nestedNavigator = Navigator(pages: runtimePages());
final unused = nav.GoRoute(path: '/orphan', builder: (_, __) => page());
final widget = MaterialApp(home: page(), routes: {
  if (enabled) '/extra': (_) => page() else '/basic': (_) => page(),
}, onGenerateRoute: dynamicRoute);
''');
    await File(p.join(lib.path, 'unrelated.dart')).writeAsString('''
class MaterialApp { MaterialApp({Object? routes}); }
final other = MaterialApp(routes: {'/unrelated': 0});
''');
    final result = await adapter.discover(root.path);
    final list = screens(result);
    expect(
      list.map((s) => s['path']).join(',') ==
          '/,/basic,/branch,/extra,/places,/places/item/:id',
      '$result',
    );
    final item = list.last;
    expect(
      item['dynamic'] == true &&
          item['source'] == 'lib/routes.dart' &&
          item['line'] == 4 &&
          item['name'] == 'item',
      '$item',
    );
    expect(
      list[1]['condition'] == '!(enabled)' && list[3]['condition'] == 'enabled',
      '$list',
    );
    final limits = result['limitations'] as List<String>;
    expect(
      limits.any((l) => l.contains('Runtime route callbacks')) &&
          limits.any((l) => l.contains('excludes 1 source')) &&
          limits.any((l) => l.contains('Imperative page route')) &&
          limits.any((l) => l.contains('Navigator.pages')) &&
          limits.any(
            (l) => l.contains('Route path cannot be statically determined'),
          ),
      '$limits',
    );
    await File(p.join(root.path, 'pubspec.yaml'))
        .writeAsString('name: plain_dart');
    try {
      await adapter.discover(root.path);
      throw StateError('Non-Flutter Dart package passed.');
    } on FormatException catch (error) {
      expect(error.message.contains('Flutter SDK dependency'), error.message);
    }
    print(
      'PASS Flutter app route maps, conditional entries, nested shells, cross-file source evidence and unresolved routes.',
    );

    await newProjects();

    // Positive, conditional, helper-resolved, named, Navigator.pushNamed, and ambiguous/unresolved edges.
    final navRoot = await Directory.systemTemp.createTemp('dui-flutter-edges-');
    try {
      await File(p.join(navRoot.path, 'pubspec.yaml')).writeAsString('''
name: nav_sample
dependencies:
  flutter:
    sdk: flutter
  go_router: any
''');
      final navLib = await Directory(p.join(navRoot.path, 'lib')).create();
      await File(p.join(navLib.path, 'routes.dart')).writeAsString('''
abstract final class Routes {
  static const home = '/';
  static const detail = '/items';
  static String itemById(int id) => '\$detail/\$id';
}
''');
      await File(p.join(navLib.path, 'shared_button.dart')).writeAsString('''
import 'package:go_router/go_router.dart';
import 'package:nav_sample/routes.dart';

class BackHomeButton {
  void tap(dynamic context) {
    context.go(Routes.home);
  }
}
''');
      await File(p.join(navLib.path, 'screens.dart')).writeAsString('''
import 'package:flutter/material.dart';
import 'package:go_router/go_router.dart';
import 'package:nav_sample/routes.dart';
import 'package:nav_sample/shared_button.dart';

class HomePage {
  void open(dynamic context, int id, String runtimeTarget, bool ok) {
    final list = <String>[];
    list.add('/items');
    context.go(Routes.itemById(id));
    context.goNamed('settings');
    context.go(ok ? '/settings' : '/missing');
    context.push('/dup');
    context.go(runtimeTarget);
    Navigator.pushNamed(context, '/legacy');
    context.pop();
  }
}

class DetailPage {
  Object build(dynamic context) => BackHomeButton();
}

class SettingsPage {
  void back(dynamic context) => Navigator.of(context).pushNamed('/legacy');
}

class LegacyPage {}
class DupPageA {}
class DupPageB {}
''');
      await File(p.join(navLib.path, 'main.dart')).writeAsString('''
import 'package:flutter/material.dart';
import 'package:go_router/go_router.dart';
import 'package:nav_sample/routes.dart';
import 'package:nav_sample/screens.dart';

final router = GoRouter(routes: [
  GoRoute(path: Routes.home, builder: (_, __) => HomePage()),
  GoRoute(path: '/items/:id', builder: (_, __) => DetailPage()),
  GoRoute(path: '/settings', name: 'settings', builder: (_, __) => SettingsPage()),
  if (flag)
    GoRoute(path: '/dup', builder: (_, __) => DupPageA())
  else
    GoRoute(path: '/dup', builder: (_, __) => DupPageB()),
]);

final legacy = MaterialApp(routes: {
  '/legacy': (_) => LegacyPage(),
});
''');
      final navResult = await adapter.discover(navRoot.path);
      final navEdges = edges(navResult);
      final navUnresolved = unresolvedEdges(navResult);
      final navPairs = navEdges
          .map((e) => '${(e['from'] as Map)['path']}->${(e['to'] as Map)['path']}')
          .toSet()
          .toList()
        ..sort();
      expect(
        navPairs.join(',') ==
            '/->/items/:id,/->/legacy,/->/settings,/items/:id->/,/settings->/legacy',
        'Unexpected Flutter edges: $navPairs ($navEdges)',
      );
      final backHome = navEdges.singleWhere(
        (e) => (e['from'] as Map)['path'] == '/items/:id',
      );
      expect(
        backHome['source'] == 'lib/shared_button.dart' &&
            (backHome['via'] as List).join('>') == 'DetailPage>BackHomeButton',
        '$backHome',
      );
      final ambig = navUnresolved.singleWhere(
        (u) => u['reason'] == 'ambiguous-target',
      );
      expect(
        ambig['target'] == '/dup' && (ambig['candidates'] as List).length == 2,
        '$ambig',
      );
      expect(
        navUnresolved.any((u) => u['reason'] == 'dynamic-target') &&
            navUnresolved.any(
              (u) => u['reason'] == 'unknown-target' && u['target'] == '/missing',
            ),
        '$navUnresolved',
      );
      print(
        'PASS Flutter navigation edges, helper resolution, shared widgets, and ambiguous/unresolved reasons.',
      );
    } finally {
      await navRoot.delete(recursive: true);
    }
  } finally {
    await root.delete(recursive: true);
  }
  if (args.isNotEmpty) {
    // flutter/samples @ a5bccd247163b1017d2eb9320cf3b94a95ccfb5e, compass_app/app.
    final real = await adapter.discover(args.single);
    final list = screens(real);
    const expected =
        '/,/activities,/booking,/booking/:id,/login,/results,/search';
    expect(list.map((s) => s['path']).join(',') == expected, '$real');
    final source = await File(
      p.join(args.single, 'lib', 'routing', 'router.dart'),
    ).readAsLines();
    for (final route in list) {
      expect(
        route['source'] == 'lib/routing/router.dart' &&
            source[(route['line'] as int) - 1].contains('GoRoute('),
        '$route',
      );
    }
    expect(
      list.singleWhere((s) => s['path'] == '/booking/:id')['dynamic'] == true,
      '$real',
    );
    final compassEdges = edges(real);
    final compassPairs = compassEdges
        .map((e) => '${(e['from'] as Map)['path']}->${(e['to'] as Map)['path']}')
        .toSet()
        .toList()
      ..sort();
    expect(
      compassPairs.length >= 13 &&
          compassPairs.contains('/->/search') &&
          compassPairs.contains('/->/booking/:id') &&
          compassPairs.contains('/login->/') &&
          compassPairs.contains('/search->/results') &&
          compassPairs.contains('/results->/activities') &&
          compassPairs.contains('/activities->/booking') &&
          compassPairs.contains('/booking->/') &&
          compassPairs.contains('/booking/:id->/'),
      'Unexpected Compass edges: $compassPairs',
    );
    print(
      'PASS Flutter Compass OSS app: ${list.length} routes, ${compassPairs.length} directed transitions with source evidence.',
    );
  }
}

/// A project as `flutter create` writes it takes its app class from `material_ui`, a package that
/// builds on the SDK. Its screen is found before and after the packages are resolved, and a class
/// of the project with the same name is not mistaken for it.
Future<void> newProjects() async {
  final folder = await Directory.systemTemp.createTemp('dui-flutter-new-');
  Future<void> write(String path, String text) async {
    final file = File(p.join(folder.path, path));
    await file.parent.create(recursive: true);
    await file.writeAsString(text);
  }

  try {
    await write('app/pubspec.yaml', '''
name: first_app
dependencies:
  flutter:
    sdk: flutter
  material_ui: any
''');
    await write('app/lib/main.dart', '''
import 'package:material_ui/material_ui.dart';
void main() => runApp(const MyApp());
class MyApp extends StatelessWidget {
  const MyApp();
  Widget build(BuildContext context) => MaterialApp(home: const HomePage());
}
class HomePage extends StatelessWidget {
  const HomePage();
  Widget build(BuildContext context) => const Text('Home');
}
''');
    await write('app/lib/own.dart', '''
import 'package:flutter/widgets.dart';
class CupertinoApp extends StatelessWidget {
  const CupertinoApp({required this.routes});
  final Map<String, Object> routes;
}
final own = CupertinoApp(routes: {'/own': 0});
''');
    Future<void> check(String when) async {
      final found = await adapter.discover(p.join(folder.path, 'app'));
      final list = screens(found);
      expect(
        list.length == 1 &&
            list.single['path'] == '/' &&
            list.single['source'] == 'lib/main.dart' &&
            list.single['line'] == 5,
        '$when: $found',
      );
    }

    await check('unresolved packages');
    await write('flutter/lib/widgets.dart', '''
class BuildContext {}
abstract class Widget { const Widget(); }
abstract class StatelessWidget extends Widget { const StatelessWidget(); }
class Text extends Widget { const Text(String data); }
void runApp(Widget app) {}
''');
    await write('material_ui/lib/material_ui.dart', '''
import 'package:flutter/widgets.dart';
export 'package:flutter/widgets.dart';
class MaterialApp extends StatelessWidget {
  const MaterialApp({Widget? home});
}
''');
    await write('app/.dart_tool/package_config.json', '''
{"configVersion": 2, "packages": [
  {"name": "first_app", "rootUri": "../", "packageUri": "lib/"},
  {"name": "flutter", "rootUri": "../../flutter", "packageUri": "lib/"},
  {"name": "material_ui", "rootUri": "../../material_ui", "packageUri": "lib/"}
]}
''');
    await check('resolved packages');
    print('PASS a new Flutter project whose app class comes from material_ui.');
  } finally {
    await folder.delete(recursive: true);
  }
}
