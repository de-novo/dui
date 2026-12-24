import 'dart:convert';
import 'dart:io';

import 'package:analyzer/dart/analysis/analysis_context_collection.dart';
import 'package:analyzer/dart/analysis/results.dart';
import 'package:analyzer/dart/ast/ast.dart';
import 'package:analyzer/dart/ast/visitor.dart';
import 'package:analyzer/dart/element/element.dart';
import 'package:analyzer/error/error.dart';
import 'package:analyzer/file_system/overlay_file_system.dart';
import 'package:analyzer/file_system/physical_file_system.dart';
import 'package:path/path.dart' as p;
import 'package:yaml/yaml.dart';

Future<void> main(List<String> args) async {
  if (args.length != 1) {
    stderr.writeln('Usage: discover.dart <Flutter project root>');
    exitCode = 64;
    return;
  }
  try {
    stdout.writeln(jsonEncode(await discover(args.single)));
  } catch (error) {
    stderr.writeln('Flutter route discovery failed: $error');
    exitCode = 1;
  }
}

Future<Map<String, Object>> discover(String directory) async {
  final root = p.normalize(p.absolute(directory));
  final manifest = loadYaml(
    await File(p.join(root, 'pubspec.yaml')).readAsString(),
  );
  if (manifest is! Map || manifest['name'] is! String) {
    throw FormatException('Expected a package name in pubspec.yaml.');
  }
  final dependencies = manifest['dependencies'];
  final flutter = dependencies is Map ? dependencies['flutter'] : null;
  if (flutter is! Map || flutter['sdk'] != 'flutter') {
    throw FormatException(
      'pubspec.yaml does not declare a Flutter SDK dependency.',
    );
  }
  final lib = Directory(p.join(root, 'lib'));
  final scan = _Scan(root, manifest['name'] as String);
  if (!await lib.exists()) {
    scan.limitations.add('No lib directory found.');
    return scan.report();
  }
  final files = await lib
      .list(recursive: true, followLinks: false)
      .where((file) => file is File && file.path.endsWith('.dart'))
      .map((file) => file.path)
      .toList();
  files.sort();
  final resources = OverlayResourceProvider(PhysicalResourceProvider.INSTANCE);
  // A fresh checkout can reference its own libraries by package URI before pub get.
  if (!_hasPackageConfig(root)) {
    resources.setOverlay(
      p.join(root, '.dart_tool', 'package_config.json'),
      content: jsonEncode({
        'configVersion': 2,
        'packages': [
          {'name': manifest['name'], 'rootUri': '../', 'packageUri': 'lib/'},
        ],
      }),
      modificationStamp: 1,
    );
  }
  final contexts = AnalysisContextCollection(
    includedPaths: [lib.path],
    resourceProvider: resources,
  );
  try {
    var excluded = 0;
    for (final path in files) {
      final context = contexts.contexts
          .where((context) => context.contextRoot.isAnalyzed(path))
          .firstOrNull;
      if (context == null) {
        excluded++;
        continue;
      }
      final result = await context.currentSession.getResolvedUnit(path);
      if (result is! ResolvedUnitResult) {
        scan.limitations.add(
          '${p.relative(path, from: root)}: source could not be analyzed.',
        );
        continue;
      }
      final syntaxError = result.diagnostics
          .where((d) => d.diagnosticCode.type == DiagnosticType.SYNTACTIC_ERROR)
          .firstOrNull;
      if (syntaxError != null) {
        final line = result.lineInfo.getLocation(syntaxError.offset).lineNumber;
        scan.limitations.add(
          '${p.relative(path, from: root)}:$line: Invalid Dart syntax.',
        );
        continue;
      }
      scan.units[result.unit] = result;
      result.unit.accept(_Index(scan));
    }
    if (excluded > 0) {
      scan.limitations.add(
        'Dart analysis configuration excludes $excluded source file(s).',
      );
    }
    for (final root in scan.roots) {
      scan.readRoot(root);
    }
    if (scan.roots.isEmpty) {
      scan.limitations.add(
        'No supported Flutter route table was found under lib/.',
      );
    } else {
      scan.discoverEdges();
    }
    return scan.report();
  } finally {
    await contexts.dispose();
  }
}

bool _hasPackageConfig(String root) {
  var directory = Directory(root);
  while (true) {
    if (File(p.join(directory.path, '.dart_tool', 'package_config.json'))
        .existsSync())
      return true;
    if (directory.parent.path == directory.path) return false;
    directory = directory.parent;
  }
}

typedef _Call = ({String type, Map<String, Expression> args, Expression node});

typedef _ScreenRecord = ({
  Map<String, Object> screen,
  Set<ClassElement> rootWidgets,
  Expression? builder,
});

typedef _TargetBranch = ({
  String kind,
  bool exact,
  String raw,
  List<({bool dynamic, String text})> segments,
  List<String> conditions,
});

class _Index extends RecursiveAstVisitor<void> {
  _Index(this.scan);
  final _Scan scan;

  @override
  void visitClassDeclaration(ClassDeclaration node) {
    final element = node.declaredFragment?.element;
    if (element is ClassElement) {
      scan.classes[element] = node;
      final superclass = node.extendsClause?.superclass;
      if (superclass != null && superclass.name.lexeme == 'State') {
        final typeArg = superclass.typeArguments?.arguments.firstOrNull;
        if (typeArg is NamedType && typeArg.element is ClassElement) {
          (scan.stateClasses[typeArg.element as ClassElement] ??= {}).add(
            element,
          );
        }
      }
    }
    super.visitClassDeclaration(node);
  }

  @override
  void visitFunctionDeclaration(FunctionDeclaration node) {
    final element = node.declaredFragment?.element;
    if (element is ExecutableElement) {
      scan.functions[element] = node.functionExpression.body;
    }
    super.visitFunctionDeclaration(node);
  }

  @override
  void visitMethodDeclaration(MethodDeclaration node) {
    final element = node.declaredFragment?.element;
    if (element is ExecutableElement) {
      scan.functions[element] = node.body;
    }
    super.visitMethodDeclaration(node);
  }

  @override
  void visitVariableDeclaration(VariableDeclaration node) {
    final element = node.declaredFragment?.element;
    if (element != null &&
        (node.isFinal || node.isConst) &&
        node.initializer != null) {
      scan.initializers[element] = node.initializer!;
    }
    super.visitVariableDeclaration(node);
  }

  void record(Expression node) {
    final call = scan.call(node);
    if (call == null) return;
    if (call.type == 'GoRouter' || _Scan.appTypes.contains(call.type)) {
      scan.roots.add(call);
    } else if (_Scan.pageRouteTypes.contains(call.type)) {
      scan.limit(node, 'Imperative page route requires runtime navigation.');
    } else if (call.type == 'Navigator' && call.args.containsKey('pages')) {
      scan.limit(node, 'Navigator.pages depends on runtime page state.');
    }
  }

  @override
  void visitMethodInvocation(MethodInvocation node) {
    record(node);
    super.visitMethodInvocation(node);
  }

  @override
  void visitInstanceCreationExpression(InstanceCreationExpression node) {
    record(node);
    super.visitInstanceCreationExpression(node);
  }
}

class _Scan {
  _Scan(this.root, this.package);
  final String root;
  final String package;
  final units = <AstNode, ResolvedUnitResult>{};
  final initializers = <VariableElement, Expression>{};
  final classes = <ClassElement, ClassDeclaration>{};
  final stateClasses = <ClassElement, Set<ClassElement>>{};
  final functions = <ExecutableElement, FunctionBody>{};
  final roots = <_Call>[];
  final screens = <String, Map<String, Object>>{};
  final screenRecords = <String, _ScreenRecord>{};
  final edges = <String, Map<String, Object>>{};
  final unresolvedEdges = <String, Map<String, Object>>{};
  final limitations = <String>{};

  static const goRouterPathMethods = {
    'go',
    'push',
    'pushReplacement',
    'replace',
  };
  static const goRouterNamedMethods = {
    'goNamed',
    'pushNamed',
    'pushReplacementNamed',
    'replaceNamed',
  };
  static const navigatorNamedMethods = {
    'pushNamed',
    'pushReplacementNamed',
    'popAndPushNamed',
    'pushNamedAndRemoveUntil',
  };

  static const routerTypes = {
    'GoRouter',
    'GoRoute',
    'ShellRoute',
    'StatefulShellRoute',
    'StatefulShellBranch',
  };
  static const appTypes = {'WidgetsApp', 'CupertinoApp', 'MaterialApp'};

  static const pageRouteTypes = {
    'MaterialPageRoute',
    'CupertinoPageRoute',
    'PageRouteBuilder',
  };

  _Call? call(Expression node) {
    final List<String> parts;
    final ArgumentList args;
    final Element? element;
    if (node is InstanceCreationExpression) {
      final constructor = node.constructorName;
      parts = [
        if (constructor.type.importPrefix case final prefix?)
          prefix.name.lexeme,
        constructor.type.name.lexeme,
        if (constructor.name case final name?) name.name,
      ];
      element = node.constructorName.element;
      args = node.argumentList;
    } else if (node is MethodInvocation) {
      final target = node.target;
      if (target != null && target is! Identifier) return null;
      parts = [
        if (target is Identifier) ...target.name.split('.'),
        node.methodName.name,
      ];
      element = node.methodName.element;
      args = node.argumentList;
    } else {
      return null;
    }
    final at = parts.indexWhere(
      (name) =>
          routerTypes.contains(name) ||
          appTypes.contains(name) ||
          pageRouteTypes.contains(name) ||
          name == 'Navigator',
    );
    if (at < 0 || at > 1 || parts.length > at + 2) return null;
    final type = parts[at];
    if (parts.length > at + 1) {
      final namedConstructor = parts.last;
      final supported = switch (type) {
        'GoRouter' => namedConstructor == 'routingConfig',
        'StatefulShellRoute' => namedConstructor == 'indexedStack',
        'MaterialApp' ||
        'CupertinoApp' ||
        'WidgetsApp' => namedConstructor == 'router',
        _ => false,
      };
      if (!supported) return null;
    }
    final isRouter = routerTypes.contains(type);
    final library = element?.library?.uri.toString();
    if (library != null) {
      if (isRouter
          ? !library.startsWith('package:go_router/')
          : !_isFlutterClass(element!))
        return null;
    } else {
      final prefix = at == 0 ? null : parts.first;
      final imports = (node.root as CompilationUnit).directives
          .whereType<ImportDirective>();
      if (!imports.any((import) {
        final uri = import.uri.stringValue;
        final matches = isRouter
            ? uri == 'package:go_router/go_router.dart'
            : {
                'package:flutter/widgets.dart',
                'package:flutter/material.dart',
                'package:flutter/cupertino.dart',
                'package:material_ui/material_ui.dart',
                'package:cupertino_ui/cupertino_ui.dart',
              }.contains(uri);
        return matches &&
            import.prefix?.name == prefix &&
            import.combinators.every(
              (clause) => switch (clause) {
                ShowCombinator() => clause.shownNames.any(
                  (n) => n.name == type,
                ),
                HideCombinator() => !clause.hiddenNames.any(
                  (n) => n.name == type,
                ),
              },
            );
      }))
        return null;
    }
    return (
      type: type,
      node: node,
      args: {
        for (final a in args.arguments.whereType<NamedArgument>())
          a.name.lexeme: a.argumentExpression,
      },
    );
  }

  /// Whether a resolved class belongs to Flutter: it is in the SDK's own package, or in another
  /// package and extends a class of the SDK. New projects take `MaterialApp` from such a package.
  /// A class of the project itself that has the same name is the project's own.
  bool _isFlutterClass(Element element) {
    bool inSdk(Element? part) =>
        part?.library?.uri.toString().startsWith('package:flutter/') ?? false;
    if (inSdk(element)) return true;
    final owner = element is InterfaceElement
        ? element
        : element.enclosingElement;
    return owner is InterfaceElement &&
        !classes.containsKey(owner) &&
        !owner.library.uri.toString().startsWith('package:$package/') &&
        owner.allSupertypes.any((type) => inSdk(type.element));
  }

  VariableElement? variable(Expression? expression) {
    final element = switch (expression) {
      Identifier() => expression.element,
      PropertyAccess() => expression.propertyName.element,
      _ => null,
    };
    return switch (element) {
      GetterElement() => element.variable,
      VariableElement() => element,
      _ => null,
    };
  }

  String? stringValue(Expression? expression) =>
      expression?.computeConstantValue()?.value?.toStringValue();

  void readRoot(_Call call) {
    if (call.type == 'GoRouter') {
      if (call.args.containsKey('routingConfig')) {
        limit(call.node, 'Runtime routing configuration cannot be enumerated.');
        return;
      }
      collection(call.args['routes'], '', null, true, call.node, {});
      return;
    }
    final home = call.args['home'];
    if (home != null) addScreen('/', home, null, builder: home);
    final routes = call.args['routes'];
    if (routes != null) collection(routes, '', null, false, call.node, {});
    if (call.args.containsKey('onGenerateRoute') ||
        call.args.containsKey('onUnknownRoute')) {
      limit(call.node, 'Runtime route callbacks cannot be enumerated.');
    }
  }

  void limit(AstNode node, String message) {
    final unit = units[node.root]!;
    limitations.add(
      '${p.relative(unit.path, from: root)}:${unit.lineInfo.getLocation(node.offset).lineNumber}: $message',
    );
  }

  void addScreen(
    String path,
    AstNode node,
    String? condition, {
    String? name,
    bool dynamicPath = false,
    Expression? builder,
  }) {
    final unit = units[node.root]!;
    final screen = <String, Object>{
      'name': name ?? path,
      'path': path,
      'source': p.relative(unit.path, from: root).split(p.separator).join('/'),
      'line': unit.lineInfo.getLocation(node.offset).lineNumber,
      if (condition != null) 'condition': condition,
      if (dynamicPath) 'dynamic': true,
    };
    final key = jsonEncode(screen);
    screens[key] = screen;
    final widgets = <ClassElement>{};
    if (builder != null) {
      _collectBuilderWidgets(builder, widgets, {});
    }
    final existing = screenRecords[key];
    if (existing != null) {
      existing.rootWidgets.addAll(widgets);
    } else {
      screenRecords[key] = (
        screen: screen,
        rootWidgets: widgets,
        builder: builder,
      );
    }
  }

  void collection(
    Expression? value,
    String parent,
    String? condition,
    bool go,
    AstNode anchor,
    Set<AstNode> active,
  ) {
    if (value == null || !active.add(value)) {
      limit(anchor, 'Missing or cyclic route collection.');
      return;
    }
    final elements = switch (value) {
      ListLiteral() when go => value.elements,
      SetOrMapLiteral() when !go => value.elements,
      _ => null,
    };
    if (elements != null) {
      for (final entry in elements) {
        entryAt(entry, parent, condition, go, active);
      }
    } else {
      final init = initializers[variable(value)];
      if (init != null) {
        collection(init, parent, condition, go, value, active);
      } else {
        limit(value, 'Route collection is runtime-computed or unsupported.');
      }
    }
    active.remove(value);
  }

  void entryAt(
    CollectionElement entry,
    String parent,
    String? condition,
    bool go,
    Set<AstNode> active,
  ) {
    if (entry is SpreadElement) {
      collection(entry.expression, parent, condition, go, entry, active);
      return;
    }
    if (entry is IfElement) {
      final predicate = [
        entry.expression.toSource(),
        if (entry.caseClause case final clause?) clause.toSource(),
      ].join(' ');
      String combine(String branch) =>
          condition == null ? branch : '($condition) && ($branch)';
      entryAt(entry.thenElement, parent, combine(predicate), go, active);
      if (entry.elseElement case final alternate?) {
        entryAt(alternate, parent, combine('!($predicate)'), go, active);
      }
      return;
    }
    if (!go && entry is MapLiteralEntry) {
      final path = stringValue(entry.key);
      if (path == null || !path.startsWith('/')) {
        limit(entry, 'Named route does not have a static absolute path.');
      } else {
        addScreen(path, entry.key, condition, builder: entry.value);
      }
      return;
    }
    final route = entry is Expression ? call(entry) : null;
    if (route == null || !go) {
      limit(entry, 'Route entry is runtime-computed or unsupported.');
      return;
    }
    var path = parent;
    if (route.type == 'GoRoute') {
      final segment = stringValue(route.args['path']);
      if (segment == null ||
          segment.isEmpty ||
          (parent.isEmpty && !segment.startsWith('/'))) {
        limit(entry, 'Route path cannot be statically determined.');
        return;
      }
      path =
          '/${'$parent/$segment'.split('/').where((piece) => piece.isNotEmpty).join('/')}';
      if (route.args.containsKey('builder') ||
          route.args.containsKey('pageBuilder')) {
        addScreen(
          path,
          entry,
          condition,
          name: stringValue(route.args['name']),
          dynamicPath: path.split('/').any((s) => s.startsWith(':')),
          builder: route.args['builder'] ?? route.args['pageBuilder'],
        );
      } else if (!route.args.containsKey('redirect')) {
        limit(entry, 'No page builder found for route.');
      }
    } else if (!{
      'ShellRoute',
      'StatefulShellBranch',
      'StatefulShellRoute',
    }.contains(route.type)) {
      limit(entry, 'Unsupported route declaration.');
      return;
    }
    final children = route.args['routes'] ?? route.args['branches'];
    if (children != null)
      collection(children, path, condition, true, entry, active);
  }

  Map<String, Object> _screenRef(Map<String, Object> screen) => {
        'path': screen['path']!,
        'name': screen['name']!,
        'source': screen['source']!,
        'line': screen['line']!,
      };

  String _collapse(String text, [int max = 160]) {
    final clean = text.replaceAll(RegExp(r'\s+'), ' ').trim();
    return clean.length > max ? '${clean.substring(0, max - 1)}…' : clean;
  }

  ClassElement? _constructedProjectClass(AstNode node) {
    if (node is InstanceCreationExpression) {
      final el =
          node.constructorName.type.element ??
          node.constructorName.element?.enclosingElement;
      if (el is ClassElement && classes.containsKey(el)) return el;
    } else if (node is MethodInvocation) {
      final el = node.methodName.element;
      if (el is ClassElement && classes.containsKey(el)) return el;
      if (el is ConstructorElement &&
          el.enclosingElement is ClassElement &&
          classes.containsKey(el.enclosingElement)) {
        return el.enclosingElement as ClassElement;
      }
    }
    return null;
  }

  void _collectBuilderWidgets(
    Expression expr,
    Set<ClassElement> out,
    Set<AstNode> seen,
  ) {
    if (!seen.add(expr)) return;
    if (expr is ParenthesizedExpression) {
      _collectBuilderWidgets(expr.expression, out, seen);
      return;
    }
    if (expr is FunctionExpression) {
      _collectBodyReturnedWidgets(expr.body, out, seen);
      return;
    }
    if (expr is Identifier) {
      final el = expr.element;
      if (el is ExecutableElement) {
        final body = functions[el];
        if (body != null) {
          _collectBodyReturnedWidgets(body, out, seen);
          return;
        }
      }
      final init = initializers[variable(expr)];
      if (init != null) {
        _collectBuilderWidgets(init, out, seen);
        return;
      }
    }
    final cls = _constructedProjectClass(expr);
    if (cls != null) {
      out.add(cls);
      return;
    }
    expr.accept(_WidgetFinder(this, out));
  }

  void _collectBodyReturnedWidgets(
    FunctionBody body,
    Set<ClassElement> out,
    Set<AstNode> seen,
  ) {
    if (body is ExpressionFunctionBody) {
      _collectBuilderWidgets(body.expression, out, seen);
    } else if (body is BlockFunctionBody) {
      body.block.accept(_ReturnWidgetFinder(this, out, seen));
    }
  }

  Set<ClassElement> _childWidgetsOf(ClassElement widget) {
    final children = <ClassElement>{};
    final nodes = <AstNode>[
      if (classes[widget] case final decl?) decl,
      for (final st in stateClasses[widget] ?? const <ClassElement>{})
        if (classes[st] case final stDecl?) stDecl,
    ];
    for (final decl in nodes) {
      decl.accept(_WidgetFinder(this, children));
    }
    children.remove(widget);
    children.removeAll(stateClasses[widget] ?? const <ClassElement>{});
    return children;
  }

  bool _importsGoRouter(CompilationUnit unit) =>
      unit.directives.whereType<ImportDirective>().any(
        (d) => d.uri.stringValue?.startsWith('package:go_router/') ?? false,
      );

  bool _importsFlutter(CompilationUnit unit) =>
      unit.directives.whereType<ImportDirective>().any((d) {
        final uri = d.uri.stringValue;
        return uri != null &&
            (uri.startsWith('package:flutter/') ||
                uri.startsWith('package:material_ui/') ||
                uri.startsWith('package:cupertino_ui/'));
      });

  bool _isGoRouterReceiver(Expression? target, bool fileHasGoRouter) {
    if (!fileHasGoRouter || target == null) return false;
    if (target is ParenthesizedExpression) {
      return _isGoRouterReceiver(target.expression, fileHasGoRouter);
    }
    if (target is SimpleIdentifier) {
      final name = target.name;
      if (name == 'context' || name == 'router' || name == 'goRouter') {
        return true;
      }
      final typeName = target.staticType?.element?.name;
      if (typeName == 'BuildContext' || typeName == 'GoRouter') return true;
      final init = initializers[variable(target)];
      if (init != null && call(init)?.type == 'GoRouter') return true;
      return false;
    }
    if (target is MethodInvocation &&
        target.methodName.name == 'of' &&
        target.target is SimpleIdentifier &&
        (target.target as SimpleIdentifier).name == 'GoRouter') {
      return true;
    }
    final typeName = target.staticType?.element?.name;
    return typeName == 'BuildContext' || typeName == 'GoRouter';
  }

  ({String mode, Expression targetExpr})? _matchNavCall(
    MethodInvocation node,
    bool hasGoRouter,
    bool hasFlutter,
  ) {
    final name = node.methodName.name;
    final positional = node.argumentList.arguments
        .whereType<Expression>()
        .toList();
    if (goRouterPathMethods.contains(name) &&
        positional.isNotEmpty &&
        _isGoRouterReceiver(node.target, hasGoRouter)) {
      return (mode: 'path', targetExpr: positional.first);
    }
    if (goRouterNamedMethods.contains(name) &&
        positional.isNotEmpty &&
        _isGoRouterReceiver(node.target, hasGoRouter)) {
      return (mode: 'name', targetExpr: positional.first);
    }
    if (hasFlutter && navigatorNamedMethods.contains(name)) {
      final target = node.target;
      if (target is SimpleIdentifier &&
          target.name == 'Navigator' &&
          positional.length >= 2) {
        return (mode: 'path', targetExpr: positional[1]);
      }
      if (target is MethodInvocation &&
          target.methodName.name == 'of' &&
          target.target is SimpleIdentifier &&
          (target.target as SimpleIdentifier).name == 'Navigator' &&
          positional.isNotEmpty) {
        return (mode: 'path', targetExpr: positional.first);
      }
    }
    return null;
  }

  List<_TargetBranch> _evalPathTargets(
    Expression expr,
    List<String> conds,
    Set<AstNode> seen,
  ) {
    if (expr is ParenthesizedExpression) {
      return _evalPathTargets(expr.expression, conds, seen);
    }
    if (expr is ConditionalExpression) {
      final test = _collapse(expr.condition.toSource(), 80);
      return [
        ..._evalPathTargets(expr.thenExpression, [...conds, test], seen),
        ..._evalPathTargets(expr.elseExpression, [...conds, '!($test)'], seen),
      ];
    }
    final constant = stringValue(expr);
    if (constant != null) {
      return [
        (
          kind: 'pattern',
          exact: true,
          raw: constant,
          segments: const [],
          conditions: conds,
        ),
      ];
    }
    if (expr is StringInterpolation ||
        expr is AdjacentStrings ||
        (expr is BinaryExpression && expr.operator.lexeme == '+')) {
      final built = _buildInterpolatedPattern(expr, seen);
      if (built != null) {
        return [
          (
            kind: 'pattern',
            exact: built.exact,
            raw: built.raw,
            segments: built.segments,
            conditions: conds,
          ),
        ];
      }
      return [
        (
          kind: 'dynamic',
          exact: false,
          raw: _collapse(expr.toSource()),
          segments: const [],
          conditions: conds,
        ),
      ];
    }
    if (expr is MethodInvocation && seen.add(expr)) {
      final el = expr.methodName.element;
      if (el is ExecutableElement) {
        final body = functions[el];
        final returned = _singleReturnExpression(body);
        if (returned != null) {
          final result = _evalPathTargets(returned, conds, seen);
          seen.remove(expr);
          return result;
        }
      }
      seen.remove(expr);
    }
    final init = initializers[variable(expr)];
    if (init != null && seen.add(init)) {
      final result = _evalPathTargets(init, conds, seen);
      seen.remove(init);
      return result;
    }
    return [
      (
        kind: 'dynamic',
        exact: false,
        raw: _collapse(expr.toSource()),
        segments: const [],
        conditions: conds,
      ),
    ];
  }

  List<_TargetBranch> _evalNameTargets(
    Expression expr,
    List<String> conds,
    Set<AstNode> seen,
  ) {
    if (expr is ParenthesizedExpression) {
      return _evalNameTargets(expr.expression, conds, seen);
    }
    if (expr is ConditionalExpression) {
      final test = _collapse(expr.condition.toSource(), 80);
      return [
        ..._evalNameTargets(expr.thenExpression, [...conds, test], seen),
        ..._evalNameTargets(expr.elseExpression, [...conds, '!($test)'], seen),
      ];
    }
    final constant = stringValue(expr);
    if (constant != null) {
      return [
        (
          kind: 'literal',
          exact: true,
          raw: constant,
          segments: const [],
          conditions: conds,
        ),
      ];
    }
    final init = initializers[variable(expr)];
    if (init != null && seen.add(init)) {
      final result = _evalNameTargets(init, conds, seen);
      seen.remove(init);
      return result;
    }
    return [
      (
        kind: 'dynamic',
        exact: false,
        raw: _collapse(expr.toSource()),
        segments: const [],
        conditions: conds,
      ),
    ];
  }

  Expression? _singleReturnExpression(FunctionBody? body) {
    if (body is ExpressionFunctionBody) return body.expression;
    if (body is BlockFunctionBody &&
        body.block.statements.length == 1 &&
        body.block.statements.single is ReturnStatement) {
      return (body.block.statements.single as ReturnStatement).expression;
    }
    return null;
  }

  ({bool exact, String raw, List<({bool dynamic, String text})> segments})?
  _buildInterpolatedPattern(Expression expr, Set<AstNode> seen) {
    const dynToken = '\x00DYN\x00';
    final buffer = StringBuffer();
    var hasDynamic = false;

    void append(Expression part) {
      if (part is ParenthesizedExpression) {
        append(part.expression);
        return;
      }
      final lit = stringValue(part);
      if (lit != null) {
        buffer.write(lit);
        return;
      }
      if (part is SimpleStringLiteral) {
        buffer.write(part.value);
        return;
      }
      if (part is StringInterpolation) {
        for (final el in part.elements) {
          if (el is InterpolationString) {
            buffer.write(el.value);
          } else if (el is InterpolationExpression) {
            final sub = stringValue(el.expression);
            if (sub != null) {
              buffer.write(sub);
            } else {
              buffer.write(dynToken);
              hasDynamic = true;
            }
          }
        }
        return;
      }
      if (part is AdjacentStrings) {
        for (final s in part.strings) {
          append(s);
        }
        return;
      }
      if (part is BinaryExpression && part.operator.lexeme == '+') {
        append(part.leftOperand);
        append(part.rightOperand);
        return;
      }
      buffer.write(dynToken);
      hasDynamic = true;
    }

    append(expr);
    final full = buffer.toString();
    final pathPart = full.split(RegExp(r'[?#]')).first;
    if (!hasDynamic) {
      return (exact: true, raw: pathPart, segments: const []);
    }
    if (!pathPart.startsWith('/')) return null;
    final rawSegs = pathPart.split('/').where((s) => s.isNotEmpty).toList();
    final segments = <({bool dynamic, String text})>[];
    for (final seg in rawSegs) {
      if (seg == dynToken) {
        segments.add((dynamic: true, text: '*'));
      } else if (seg.contains(dynToken)) {
        return null;
      } else {
        segments.add((dynamic: false, text: seg));
      }
    }
    if (!segments.any((s) => !s.dynamic)) return null;
    final display =
        '/${segments.map((s) => s.dynamic ? ':param' : s.text).join('/')}';
    return (exact: false, raw: display, segments: segments);
  }

  List<Map<String, Object>> _matchPathScreens(_TargetBranch branch) {
    final all = screens.values.toList();
    if (branch.exact) {
      final clean = branch.raw.split(RegExp(r'[?#]')).first;
      if (!clean.startsWith('/')) return const [];
      final normalized =
          '/${clean.split('/').where((s) => s.isNotEmpty).join('/')}';
      final exact = all.where((s) => s['path'] == normalized).toList();
      if (exact.isNotEmpty) return exact;
      final segs = normalized.split('/').where((s) => s.isNotEmpty).toList();
      return all.where((s) {
        final routeSegs = (s['path'] as String)
            .split('/')
            .where((p) => p.isNotEmpty)
            .toList();
        if (routeSegs.length != segs.length) return false;
        for (var i = 0; i < routeSegs.length; i++) {
          if (routeSegs[i].startsWith(':')) continue;
          if (routeSegs[i] != segs[i]) return false;
        }
        return true;
      }).toList();
    }
    final segs = branch.segments;
    return all.where((s) {
      final routeSegs = (s['path'] as String)
          .split('/')
          .where((p) => p.isNotEmpty)
          .toList();
      if (routeSegs.length != segs.length) return false;
      for (var i = 0; i < routeSegs.length; i++) {
        if (segs[i].dynamic) {
          if (!routeSegs[i].startsWith(':')) return false;
        } else if (routeSegs[i] != segs[i].text) {
          return false;
        }
      }
      return true;
    }).toList();
  }

  List<Map<String, Object>> _matchNamedScreens(String name) =>
      screens.values.where((s) => s['name'] == name).toList();

  void discoverEdges() {
    final widgetChildren = <ClassElement, Set<ClassElement>>{
      for (final cls in classes.keys) cls: _childWidgetsOf(cls),
    };
    for (final record in screenRecords.values) {
      final fromRef = _screenRef(record.screen);
      if (record.builder case final builder?) {
        _scanNavInNode(builder, fromRef, const []);
      }
      final visited = <ClassElement>{};
      final queue = <({ClassElement widget, List<String> via})>[
        for (final w in record.rootWidgets)
          (widget: w, via: [if (w.name case final n?) n]),
      ];
      for (var i = 0; i < queue.length; i++) {
        final item = queue[i];
        if (!visited.add(item.widget)) continue;
        final decls = <AstNode>[
          if (classes[item.widget] case final d?) d,
          for (final st in stateClasses[item.widget] ?? const <ClassElement>{})
            if (classes[st] case final sd?) sd,
        ];
        for (final decl in decls) {
          _scanNavInNode(decl, fromRef, item.via);
        }
        final children = (widgetChildren[item.widget] ?? const <ClassElement>{})
            .toList()
          ..sort((a, b) => (a.name ?? '').compareTo(b.name ?? ''));
        for (final child in children) {
          if (!visited.contains(child)) {
            queue.add((
              widget: child,
              via: [...item.via, if (child.name case final n?) n],
            ));
          }
        }
      }
    }
  }

  void _scanNavInNode(
    AstNode rootNode,
    Map<String, Object> fromRef,
    List<String> via,
  ) {
    final unit = rootNode.root as CompilationUnit;
    final hasGoRouter = _importsGoRouter(unit);
    final hasFlutter = _importsFlutter(unit);
    if (!hasGoRouter && !hasFlutter) return;
    rootNode.accept(
      _NavCallScanner(this, fromRef, via, hasGoRouter, hasFlutter),
    );
  }

  void _recordNavCall(
    MethodInvocation node,
    Map<String, Object> fromRef,
    List<String> via,
    String mode,
    Expression targetExpr,
    List<String> conds,
  ) {
    final unit = units[node.root]!;
    final source = p.relative(unit.path, from: root).split(p.separator).join('/');
    final line = unit.lineInfo.getLocation(node.offset).lineNumber;
    final callText = _collapse(node.toSource());
    final branches = mode == 'name'
        ? _evalNameTargets(targetExpr, conds, {})
        : _evalPathTargets(targetExpr, conds, {});
    for (final branch in branches) {
      final condition = branch.conditions.isEmpty
          ? null
          : branch.conditions.join(' && ');
      if (branch.kind == 'dynamic') {
        final unresolved = <String, Object>{
          'from': fromRef,
          'navigationKind': 'navigate',
          'source': source,
          'line': line,
          'call': callText,
          'reason': 'dynamic-target',
          'detail':
              'Navigation target `${branch.raw}` cannot be statically resolved.',
          if (condition != null) 'condition': condition,
          if (via.isNotEmpty) 'via': via,
        };
        unresolvedEdges[jsonEncode(unresolved)] = unresolved;
        continue;
      }
      final matches = mode == 'name'
          ? _matchNamedScreens(branch.raw)
          : _matchPathScreens(branch);
      if (matches.length == 1) {
        final targetScreen = matches.single;
        final edge = <String, Object>{
          'from': fromRef,
          'to': _screenRef(targetScreen),
          'navigationKind': 'navigate',
          'source': source,
          'line': line,
          'call': callText,
          'target': mode == 'name'
              ? targetScreen['name']!
              : targetScreen['path']!,
          if (condition != null) 'condition': condition,
          if (via.isNotEmpty) 'via': via,
        };
        edges[jsonEncode(edge)] = edge;
      } else if (matches.isEmpty) {
        final unresolved = <String, Object>{
          'from': fromRef,
          'navigationKind': 'navigate',
          'source': source,
          'line': line,
          'call': callText,
          'target': branch.raw,
          'reason': 'unknown-target',
          'detail':
              'Route `${branch.raw}` does not match any declared screen.',
          if (condition != null) 'condition': condition,
          if (via.isNotEmpty) 'via': via,
        };
        unresolvedEdges[jsonEncode(unresolved)] = unresolved;
      } else {
        final sortedMatches = matches.toList()
          ..sort(
            (a, b) =>
                (a['path'] as String).compareTo(b['path'] as String) != 0
                    ? (a['path'] as String).compareTo(b['path'] as String)
                    : (a['line'] as int).compareTo(b['line'] as int),
          );
        final unresolved = <String, Object>{
          'from': fromRef,
          'navigationKind': 'navigate',
          'source': source,
          'line': line,
          'call': callText,
          'target': branch.raw,
          'reason': 'ambiguous-target',
          'detail':
              'Route `${branch.raw}` matches ${matches.length} declared screens.',
          'candidates': sortedMatches.map(_screenRef).toList(),
          if (condition != null) 'condition': condition,
          if (via.isNotEmpty) 'via': via,
        };
        unresolvedEdges[jsonEncode(unresolved)] = unresolved;
      }
    }
  }

  Map<String, Object> report() {
    final ordered = screens.values.toList();
    ordered.sort((a, b) {
      for (final field in ['path', 'source']) {
        final order = (a[field] as String).compareTo(b[field] as String);
        if (order != 0) return order;
      }
      return (a['line'] as int).compareTo(b['line'] as int);
    });
    final orderedEdges = edges.values.toList()
      ..sort((a, b) {
        final fromA = a['from'] as Map<String, Object>;
        final fromB = b['from'] as Map<String, Object>;
        final toA = a['to'] as Map<String, Object>;
        final toB = b['to'] as Map<String, Object>;
        for (final cmp in [
          (fromA['path'] as String).compareTo(fromB['path'] as String),
          (toA['path'] as String).compareTo(toB['path'] as String),
          (a['source'] as String).compareTo(b['source'] as String),
          (a['line'] as int).compareTo(b['line'] as int),
          (a['call'] as String).compareTo(b['call'] as String),
        ]) {
          if (cmp != 0) return cmp;
        }
        return 0;
      });
    final orderedUnresolved = unresolvedEdges.values.toList()
      ..sort((a, b) {
        for (final cmp in [
          (a['source'] as String).compareTo(b['source'] as String),
          (a['line'] as int).compareTo(b['line'] as int),
          (a['reason'] as String).compareTo(b['reason'] as String),
          (a['call'] as String).compareTo(b['call'] as String),
        ]) {
          if (cmp != 0) return cmp;
        }
        return 0;
      });
    return {
      'screens': ordered,
      'edges': orderedEdges,
      'unresolvedEdges': orderedUnresolved,
      'limitations': limitations.toList()..sort(),
    };
  }
}

class _WidgetFinder extends RecursiveAstVisitor<void> {
  _WidgetFinder(this.scan, this.out);
  final _Scan scan;
  final Set<ClassElement> out;

  @override
  void visitInstanceCreationExpression(InstanceCreationExpression node) {
    final cls = scan._constructedProjectClass(node);
    if (cls != null) out.add(cls);
    super.visitInstanceCreationExpression(node);
  }

  @override
  void visitMethodInvocation(MethodInvocation node) {
    final cls = scan._constructedProjectClass(node);
    if (cls != null) out.add(cls);
    super.visitMethodInvocation(node);
  }
}

class _ReturnWidgetFinder extends RecursiveAstVisitor<void> {
  _ReturnWidgetFinder(this.scan, this.out, this.seen);
  final _Scan scan;
  final Set<ClassElement> out;
  final Set<AstNode> seen;

  @override
  void visitFunctionExpression(FunctionExpression node) {}

  @override
  void visitReturnStatement(ReturnStatement node) {
    if (node.expression case final expr?) {
      scan._collectBuilderWidgets(expr, out, seen);
    }
  }
}

class _NavCallScanner extends RecursiveAstVisitor<void> {
  _NavCallScanner(
    this.scan,
    this.fromRef,
    this.via,
    this.hasGoRouter,
    this.hasFlutter,
  );
  final _Scan scan;
  final Map<String, Object> fromRef;
  final List<String> via;
  final bool hasGoRouter;
  final bool hasFlutter;
  final List<String> _conditions = [];

  @override
  void visitIfStatement(IfStatement node) {
    final test = scan._collapse(node.expression.toSource(), 80);
    node.expression.accept(this);
    _conditions.add(test);
    node.thenStatement.accept(this);
    _conditions.removeLast();
    if (node.elseStatement case final alternate?) {
      _conditions.add('!($test)');
      alternate.accept(this);
      _conditions.removeLast();
    }
  }

  @override
  void visitConditionalExpression(ConditionalExpression node) {
    final test = scan._collapse(node.condition.toSource(), 80);
    node.condition.accept(this);
    _conditions.add(test);
    node.thenExpression.accept(this);
    _conditions.removeLast();
    _conditions.add('!($test)');
    node.elseExpression.accept(this);
    _conditions.removeLast();
  }

  @override
  void visitMethodInvocation(MethodInvocation node) {
    final matched = scan._matchNavCall(node, hasGoRouter, hasFlutter);
    if (matched != null) {
      scan._recordNavCall(
        node,
        fromRef,
        via,
        matched.mode,
        matched.targetExpr,
        List<String>.of(_conditions),
      );
    }
    super.visitMethodInvocation(node);
  }
}
