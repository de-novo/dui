// Opt-in inventory of SDK declarations. Only record explicit annotations.
// An unannotated parameter stays untyped in this record.
import 'dart:convert';
import 'dart:io';

import 'package:analyzer/dart/analysis/utilities.dart';
import 'package:analyzer/dart/ast/ast.dart';

Future<void> main(List<String> args) async {
  final sdk = Directory(args.single).absolute.path;
  final version = jsonDecode(
    File('$sdk/bin/cache/flutter.version.json').readAsStringSync(),
  );
  if (version['frameworkVersion'] != '3.50.4' ||
      version['frameworkRevision'] !=
          'fd84ba6db81a704a5cc59ea539c3ecc244c930b3') {
    throw StateError('Flutter SDK version differs');
  }
  final files = <String>[];
  for (final subtree in [
    'packages/flutter/lib',
    'bin/cache/pkg/sky_engine/lib/ui',
  ]) {
    final base = Directory('$sdk/$subtree');
    if (!base.existsSync()) throw StateError('Missing $subtree');
    for (final file
        in base
            .listSync(recursive: true, followLinks: false)
            .whereType<File>()) {
      if (file.path.endsWith('.dart'))
        files.add(file.path.substring(sdk.length + 1));
    }
  }
  files.sort();
  for (final path in files) {
    final lib = path.startsWith('bin/')
        ? 'dart:ui'
        : path.startsWith('packages/flutter/lib/src/')
        ? path.split('/')[4]
        : path.split('/').last.split('.').first;
    readDeclarations(
      File('$sdk/$path').readAsStringSync(),
      lib,
      path,
      (item) => stdout.writeln(jsonEncode(item)),
    );
  }
}

Map<String, dynamic> argument(FormalParameter p) => {
  if (p.name != null) 'name': p.name!.lexeme,
  'named': p.isNamed,
  'required': p.isRequired,
  'fieldFormal': p is FieldFormalParameter,
  'superFormal': p is SuperFormalParameter,
  if (p.type != null) 'type': p.type!.toSource(),
  if (p.functionTypedSuffix != null) 'function': true,
  if (p.defaultClause != null) 'hasDefault': true,
  if (p.defaultClause?.value
      case IntegerLiteral() ||
          DoubleLiteral() ||
          BooleanLiteral() ||
          NullLiteral())
    'initial': p.defaultClause!.value.toSource(),
};

Map<String, dynamic> call(
  FormalParameterList? parameters,
  TypeAnnotation? result,
) => {
  if (parameters != null)
    'parameters': parameters.parameters.map(argument).toList(),
  if (result != null) 'result': result.toSource(),
};

void readDeclarations(
  String source,
  String lib,
  String path,
  void Function(Map<String, dynamic>) output,
) {
  final parsed = parseString(content: source, path: path);
  for (final declaration in parsed.unit.declarations) {
    final (String name, Iterable<ClassMember> members) = switch (declaration) {
      ClassDeclaration a => (a.namePart.typeName.lexeme, a.body.members),
      MixinDeclaration a => (a.name.lexeme, a.body.members),
      EnumDeclaration a => (a.namePart.typeName.lexeme, a.body.members),
      ExtensionTypeDeclaration a => (
        a.namePart.typeName.lexeme,
        a.body.members,
      ),
      _ => ('', const <ClassMember>[]),
    };
    if (name.startsWith('_')) continue;
    void emit(
      String kind,
      String member,
      AstNode node,
      Map<String, dynamic> attributes,
    ) {
      if (member.startsWith('_')) return;
      final loc = parsed.lineInfo.getLocation(node.offset);
      final key = [
        lib,
        if (name.isNotEmpty) name,
        if (member.isNotEmpty) member,
      ].join('.');
      output({
        'path': key,
        'kind': 'dart-$kind',
        'identity': '$path#L${loc.lineNumber}C${loc.columnNumber}',
        'attributes': attributes,
      });
    }

    if (declaration is TopLevelVariableDeclaration) {
      final fields = declaration.variables;
      for (final variable in fields.variables) {
        emit('variable', variable.name.lexeme, variable, {
          if (fields.type != null) 'type': fields.type!.toSource(),
          if (fields.isFinal) 'final': true,
          if (fields.isConst) 'const': true,
        });
      }
    } else if (declaration is FunctionDeclaration) {
      final kind = declaration.isGetter
          ? 'library-getter'
          : declaration.isSetter
          ? 'library-setter'
          : 'function';
      emit(
        kind,
        declaration.name.lexeme,
        declaration,
        call(declaration.functionExpression.parameters, declaration.returnType),
      );
    } else if (declaration is TypeAlias) {
      emit('alias', declaration.name.lexeme, declaration, {
        if (declaration is FunctionTypeAlias)
          ...call(declaration.parameters, declaration.returnType),
        if (declaration is GenericTypeAlias)
          'type': declaration.type.toSource(),
      });
    }
    if (name.isEmpty) continue;
    if (declaration is MixinDeclaration) {
      emit('class', '', declaration, {
        'kind': 'mixin',
        if (declaration.onClause != null)
          'constraints': declaration.onClause!.superclassConstraints
              .map((e) => e.toSource())
              .toList(),
      });
    }
    if (declaration is ExtensionTypeDeclaration) {
      emit('class', '', declaration, {'kind': 'extension-type'});
    }
    if (declaration is ClassDeclaration) {
      emit('class', '', declaration, {
        'kind': 'class',
        if (declaration.implementsClause != null)
          'interfaces': declaration.implementsClause!.interfaces
              .map((t) => t.toSource())
              .toList(),
        if (declaration.extendsClause != null)
          'parent': declaration.extendsClause!.superclass.toSource(),
        if (declaration.withClause != null)
          'mixins': declaration.withClause!.mixinTypes
              .map((x) => x.toSource())
              .toList(),
      });
    }
    if (declaration is EnumDeclaration) {
      emit('class', '', declaration, {'kind': 'enum'});
      for (final value in declaration.body.constants) {
        emit('enum-value', value.name.lexeme, value, {});
      }
    }
    for (final member in members) {
      if (member is FieldDeclaration) {
        for (final variable in member.fields.variables) {
          emit('field', variable.name.lexeme, variable, {
            if (member.fields.type != null)
              'type': member.fields.type!.toSource(),
            if (member.fields.isFinal) 'final': true,
            if (member.fields.isConst) 'const': true,
            if (member.isStatic) 'static': true,
          });
        }
      } else if (member is MethodDeclaration &&
          (member.isGetter || member.isSetter)) {
        final t = member.isSetter
            ? member.parameters?.parameters.firstOrNull?.type
            : member.returnType;
        emit(
          member.isGetter ? 'getter' : 'setter',
          member.name.lexeme,
          member,
          {
            if (t != null) 'type': t.toSource(),
            if (member.isStatic) 'static': true,
          },
        );
      } else if (member is MethodDeclaration) {
        emit('method', member.name.lexeme, member, {
          ...call(member.parameters, member.returnType),
          if (member.isStatic) 'static': true,
          if (member.isOperator) 'operator': true,
        });
      } else if (member is ConstructorDeclaration) {
        final ctor = member.name?.lexeme;
        if (ctor != null && ctor.startsWith('_')) continue;
        // Use the source owner and constructor separately. The join step
        // handles Dartdoc's repeated owner and its anonymous "new" suffix.
        emit('constructor', ctor ?? 'new', member, {
          ...call(member.parameters, null),
          'constructor': ctor ?? name,
          if (member.factoryKeyword != null) 'factory': true,
          if (member.constKeyword != null) 'const': true,
        });
        for (final p in member.parameters.parameters) {
          final field = p.name?.lexeme;
          if (field == null || field.startsWith('_')) continue;
          emit('parameter', field, p, {
            'constructor': ctor ?? name,
            ...argument(p),
          });
        }
      }
    }
  }
}
