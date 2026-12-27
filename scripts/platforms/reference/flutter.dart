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
    final parsed = parseString(
      content: File('$sdk/$path').readAsStringSync(),
      path: path,
    );
    final lib = path.startsWith('bin/')
        ? 'dart:ui'
        : path.startsWith('packages/flutter/lib/src/')
        ? path.split('/')[4]
        : path.split('/').last.split('.').first;
    for (final declaration in parsed.unit.declarations) {
      final (
        String name,
        Iterable<ClassMember> members,
      ) = switch (declaration) {
        ClassDeclaration a => (a.namePart.typeName.lexeme, a.body.members),
        MixinDeclaration a => (a.name.lexeme, a.body.members),
        EnumDeclaration a => (a.namePart.typeName.lexeme, a.body.members),
        _ => ('', const <ClassMember>[]),
      };
      if (name.isEmpty || name.startsWith('_')) continue;
      void emit(
        String kind,
        String member,
        AstNode node,
        Map<String, dynamic> attributes,
      ) {
        if (member.startsWith('_')) return;
        final loc = parsed.lineInfo.getLocation(node.offset);
        final key = member.isEmpty ? name : '$name.$member';
        stdout.writeln(
          jsonEncode({
            'path': '$lib.$key',
            'kind': 'dart-$kind',
            'identity':
                '$path#L' +
                loc.lineNumber.toString() +
                'C' +
                loc.columnNumber.toString(),
            'attributes': attributes,
          }),
        );
      }

      if (declaration is ClassDeclaration) {
        emit('class', '', declaration, {
          if (declaration.extendsClause != null)
            'parent': declaration.extendsClause!.superclass.toSource(),
          if (declaration.withClause != null)
            'mixins': declaration.withClause!.mixinTypes
                .map((x) => x.toSource())
                .toList(),
        });
      }
      if (declaration is EnumDeclaration) {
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
        } else if (member is ConstructorDeclaration) {
          final ctor = member.name?.lexeme;
          if (ctor != null && ctor.startsWith('_')) continue;
          for (final p in member.parameters.parameters) {
            final field = p.name?.lexeme;
            if (field == null || field.startsWith('_')) continue;
            emit('parameter', field, p, {
              'constructor': ctor ?? name,
              'named': p.isNamed,
              'required': p.isRequired,
              'fieldFormal': p is FieldFormalParameter,
              'superFormal': p is SuperFormalParameter,
              if (p.type != null) 'type': p.type!.toSource(),
              if (p.defaultClause?.value
                  case IntegerLiteral() ||
                      DoubleLiteral() ||
                      BooleanLiteral() ||
                      NullLiteral())
                'initial': p.defaultClause!.value.toSource(),
            });
          }
        }
      }
    }
  }
}
