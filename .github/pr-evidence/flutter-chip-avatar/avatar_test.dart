// Run alongside host_test.dart in a temporary copy of the Flutter host.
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
import 'styles.dart';

Spec example(
  String name, {
  bool avatar = true,
  bool? enabled,
  bool action = false,
  double? theme,
  double? size,
  double? box,
}) {
  final height = box == null ? null : box.clamp(0.0, 20.0).toDouble();
  final icon = avatar ? Icon(Icons.add, size: size) : null;
  final icons = theme == null ? null : IconThemeData(size: theme);
  const label = Text('Chip');
  final type = enabled == null ? 'Chip' : 'InputChip';
  return dressed(
    name,
    enabled == null
        ? Chip(
            label: label,
            avatar: icon,
            iconTheme: icons,
            avatarBoxConstraints: box == null
                ? null
                : BoxConstraints.tightFor(width: box, height: height),
          )
        : InputChip(
            label: label,
            avatar: icon,
            iconTheme: icons,
            isEnabled: enabled,
            onSelected: action ? (_) {} : null,
          ),
    type,
    {
      'label': 'Chip',
      if (enabled != null) 'isEnabled': enabled,
      if (action) 'onSelected': true,
      if (avatar)
        'avatar': {
          'type': 'widgets.Icon',
          'arguments': {'icon': 'Icons.add'},
          if (size != null)
            'facts': [
              {'path': 'widgets.Icon.size', 'value': size, 'unit': 'dp'},
            ],
        },
    },
    [
      if (theme != null)
        [
          '$type.iconTheme',
          {'size': dp(theme)},
        ],
      if (box != null)
        [
          '$type.avatarBoxConstraints',
          {
            for (final edge in [
              'minWidth',
              'minHeight',
              'maxWidth',
              'maxHeight',
            ])
              edge: dp(edge.endsWith("Width") ? box : height!),
          },
        ],
    ],
  );
}

final probes = [
  dressedSpecs.singleWhere((s) => s.variant == 'chip_avatar'),
  dressedSpecs.singleWhere((s) => s.variant == 'chip_removed'),
  example('bare'),
  example('absent', avatar: false),
  example('absent_theme', avatar: false, theme: 12),
  example('passive', enabled: true),
  example('enabled', enabled: true, action: true),
  example('disabled', enabled: false),
  example('disabled_action', enabled: false, action: true),
  example('theme', theme: 12),
  example('large', theme: 28),
  example('own', size: 14),
  example('wins', theme: 12, size: 24),
  example('tight', box: 16),
  example('roomy', box: 28),
  example('no_icon_box', avatar: false, box: 28),
  example('narrow', box: 14, theme: 12),
  example('wide', box: 30, theme: 12),
  example('explicit', box: 26, theme: 12, size: 16),
];

Future<void> save(ui.Image image, String path) async {
  final data = await image.toByteData(format: ui.ImageByteFormat.png);
  File('$path.png').writeAsBytesSync(data!.buffer.asUint8List());
  image.dispose();
}

// The icon may be centered in a larger stack. Record both in window coordinates.
List<List<Object>> frames(RenderBox control) {
  final result = <List<Object>>[];
  void visit(RenderObject child) {
    if (child is RenderBox &&
        child.hasSize &&
        (child is RenderStack ||
            child is RenderParagraph ||
            child is RenderPhysicalShape ||
            child.runtimeType.toString() == '_RenderChip')) {
      final pos = child.localToGlobal(Offset.zero);
      result.add([
        child.runtimeType.toString(),
        pos.dx,
        pos.dy,
        child.size.width,
        child.size.height,
      ]);
    }
    child.visitChildren(visit);
  }

  visit(control);
  return result;
}

void main() {
  final out = Platform.environment['DUI_FLUTTER_OUT']!;
  Directory('$out/pictures').createSync(recursive: true);
  final fonts = Platform.environment['DUI_FLUTTER_FONTS']!;
  setUpAll(() async {
    await host.loadFont('Roboto', [
      'Roboto-Regular.ttf',
      'Roboto-Medium.ttf',
      'Roboto-Bold.ttf',
    ], fonts);
    await host.loadFont('MaterialIcons', ['MaterialIcons-Regular.otf'], fonts);
  });
  testWidgets('record chip slots and the paragraphs inside them', (
    tester,
  ) async {
    tester.view.devicePixelRatio = 1;
    debugDisableShadows = false;
    addTearDown(() => debugDisableShadows = true);
    final samples = <String, Object>{};
    final cases = <String, Object>{};
    for (final spec in probes) {
      final id = host.caseId(spec, []);
      for (final width in [390, 1440]) {
        tester.view.physicalSize = Size(
          width.toDouble(),
          width == 390 ? 844 : 920,
        );
        for (final dark in [false, true]) {
          final picture = GlobalKey(),
              control = GlobalKey(),
              viewport = GlobalKey();
          final name = '$id-${dark ? "dark" : "light"}';
          await tester.pumpWidget(
            RepaintBoundary(
              key: viewport,
              child: ColoredBox(
                color: windowColor(spec.look, dark),
                child: host.scene(spec, {}, dark, picture, control),
              ),
            ),
          );
          await tester.pump(const Duration(seconds: 1));
          await tester.pump(const Duration(seconds: 1));
          final box = control.currentContext!.findRenderObject()! as RenderBox;
          final labels = [
            for (final (:frame, :text) in texts(box))
              {'frame': frame, 'text': ?text},
          ];
          final icons = tester.elementList(find.byType(Icon));
          final theme = icons.isEmpty ? null : IconTheme.of(icons.single).size;
          final slot = icons.isEmpty ? null : tester.getRect(find.byType(Icon));
          samples['$name-$width'] = {
            'theme': theme,
            'frames': frames(box),
            'icon': slot == null
                ? null
                : [slot.left, slot.top, slot.width, slot.height],
            'labels': labels,
          };
          cases[id] = {
            'kind': spec.kind,
            'variant': spec.variant,
            'source': spec.source,
            'look': spec.look.name,
            'states': <String>[],
            'geometry': {
              'frame': {'width': box.size.width, 'height': box.size.height},
            },
            'parts': {'labels': labels},
            'tree': spec.tree!(),
            'scenes': {'light': {}, 'dark': {}},
          };
          await tester.runAsync(() async {
            if ([
              'chip_avatar',
              'bare',
              'theme',
              'large',
              'tight',
              'disabled',
              'absent',
            ].contains(spec.variant)) {
              final window =
                  viewport.currentContext!.findRenderObject()!
                      as RenderRepaintBoundary;
              await save(await window.toImage(), '$out/$name-$width');
            }
            if (width == 390) {
              final boundary =
                  picture.currentContext!.findRenderObject()!
                      as RenderRepaintBoundary;
              for (final scale in host.scales) {
                await save(
                  await host.pictureOf(boundary, box, spec.margin, scale),
                  '$out/pictures/$name@${scale.toInt()}x',
                );
              }
            }
          });
        }
      }
    }
    expect(samples, hasLength(probes.length * 4));
    File('$out/boxes.json').writeAsStringSync(jsonEncode(samples));
    File('$out/cases.json').writeAsStringSync(jsonEncode(cases));
  });
}
