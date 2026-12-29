// Run from a copy of scripts/platforms/flutter-host, next to test/host_test.dart.
import 'dart:convert';
import 'dart:io';
import 'dart:ui' as ui;

import 'package:flutter/material.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';

import 'cases.dart';
import 'dressed.dart';
import 'facts.dart';
import 'host_test.dart' as host;

void main() {
  final out = Directory(Platform.environment['DUI_FLUTTER_OUT']!)
    ..createSync(recursive: true);
  final fonts = Platform.environment['DUI_FLUTTER_FONTS']!;
  setUpAll(() async {
    await host.loadFont('Roboto', [
      'Roboto-Regular.ttf',
      'Roboto-Medium.ttf',
      'Roboto-Bold.ttf',
    ], fonts);
    await host.loadFont('MaterialIcons', ['MaterialIcons-Regular.otf'], fonts);
  });

  testWidgets('measure the actual children of the label and icon row', (
    tester,
  ) async {
    tester.view.devicePixelRatio = 1;
    debugDisableShadows = false;
    addTearDown(() => debugDisableShadows = true);
    final samples = <String, Object>{};
    final inputs = specs.where(
      (s) =>
          s.kind == 'chip' &&
          s.variant == 'input' &&
          s.numbers['removable'] == 1,
    );
    final styled = dressedSpecs.where((s) => s.variant == 'chip_avatar');
    for (final spec in [...inputs, ...styled]) {
      final states = spec.kind == 'part' ? <String>[] : ['disabled'];
      for (final width in [390, 1440]) {
        tester.view.physicalSize = Size(
          width.toDouble(),
          width == 390 ? 844 : 920,
        );
        for (final dark in [false, true]) {
          final control = GlobalKey();
          final picture = GlobalKey();
          final viewport = GlobalKey();
          final name =
              '${host.caseId(spec, states)}-${dark ? "dark" : "light"}';
          await tester.pumpWidget(
            RepaintBoundary(
              key: viewport,
              child: ColoredBox(
                color: windowColor(spec.look, dark),
                child: host.scene(spec, states.toSet(), dark, picture, control),
              ),
            ),
          );
          await tester.pump(const Duration(seconds: 1));
          await tester.pump(const Duration(seconds: 1));
          final box = control.currentContext!.findRenderObject()! as RenderBox;
          final boxes = <Object>[];
          void visit(RenderObject node) {
            if (node is RenderBox && node.hasSize) {
              final offset = node.localToGlobal(Offset.zero);
              boxes.add([
                node.runtimeType.toString(),
                offset.dx,
                offset.dy,
                node.size.width,
                node.size.height,
              ]);
            }
            node.visitChildren(visit);
          }

          visit(box);
          samples['$name-$width'] = boxes;
          await tester.runAsync(() async {
            Future<void> save(ui.Image image, String file) async {
              final data = await image.toByteData(
                format: ui.ImageByteFormat.png,
              );
              File('${out.path}/$file.png')
                  .writeAsBytesSync(data!.buffer.asUint8List());
              image.dispose();
            }

            final window =
                viewport.currentContext!.findRenderObject()!
                    as RenderRepaintBoundary;
            await save(await window.toImage(), '$name-$width');
            final boundary =
                picture.currentContext!.findRenderObject()!
                    as RenderRepaintBoundary;
            for (final scale in host.scales) {
              await save(
                await host.pictureOf(boundary, box, spec.margin, scale),
                '$name-$width@${scale.toInt()}x',
              );
            }
          });
        }
      }
    }
    expect(samples, hasLength(12));
    File('${out.path}/boxes.json')
        .writeAsStringSync(const JsonEncoder.withIndent('  ').convert(samples));
  });
}
