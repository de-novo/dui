// Draws every case of cases.dart in light and dark at 1x and 2x, headless, and writes the
// pictures and what Flutter answers to the directory in DUI_FLUTTER_OUT: the frame of each
// widget, the window colors, and a button's style as Flutter resolves it in its states.
// The fonts come from the SDK's material_fonts in DUI_FLUTTER_FONTS: Roboto and the Material
// icons. No San Francisco font ships with Flutter: the one of the Mac the host runs on stands
// for it, and elsewhere Cupertino text falls back to the test font. So does a text that names
// no family, everywhere; the comparison counts text pixels apart.
import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';
import 'dart:ui' as ui;

import 'package:flutter/cupertino.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter/material.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';

import 'cases.dart';
import 'dressed.dart';
import 'dressed_groups.dart';
import 'described.dart';
import 'facts.dart';
import 'styles.dart';

const scales = [1.0, 2.0];

/// San Francisco, where macOS keeps it, under the names `CupertinoTextThemeData` asks for.
const sanFrancisco = '/System/Library/Fonts';
const cupertinoFamilies = ['CupertinoSystemText', 'CupertinoSystemDisplay'];

Future<void> loadFont(String family, List<String> files, String directory) async {
  final loader = FontLoader(family);
  for (final file in files) {
    loader.addFont(File('$directory/$file').readAsBytes().then(ByteData.sublistView));
  }
  await loader.load();
}

String caseId(Spec spec, List<String> states) =>
    ['${spec.kind}${spec.variant == null ? '' : '.${spec.variant}'}${spec.name == null ? '' : '+${spec.name}'}', spec.look.name, ...states].join('-');

Widget scene(Spec spec, Set<String> states, bool dark, GlobalKey picture, GlobalKey control) {
  final brightness = dark ? Brightness.dark : Brightness.light;
  final window = windowColor(spec.look, dark);
  final content = Align(
    alignment: Alignment.topLeft,
    child: RepaintBoundary(
      key: picture,
      child: ColoredBox(
        color: window,
        child: Padding(
          padding: EdgeInsets.all(spec.margin),
          // A column leaves the widget its own height, as a list of controls would.
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [KeyedSubtree(key: control, child: spec.build(states))],
          ),
        ),
      ),
    ),
  );
  return switch (spec.look) {
    Look.material3 => MaterialApp(
        debugShowCheckedModeBanner: false,
        theme: materialTheme(brightness),
        // A label that a widget lays out once keeps the colors of a theme on its way.
        themeAnimationStyle: AnimationStyle.noAnimation,
        home: Material(type: MaterialType.transparency, child: content),
      ),
    Look.cupertino => CupertinoApp(
        debugShowCheckedModeBanner: false,
        theme: cupertinoTheme(brightness),
        home: content,
      ),
  };
}

/// The picture of a widget with the margin of the window around it.
Future<ui.Image> pictureOf(RenderRepaintBoundary boundary, RenderBox box, double margin, double scale) {
  final frame = box.localToGlobal(Offset.zero, ancestor: boundary) & box.size;
  // ignore: invalid_use_of_protected_member
  return (boundary.layer! as OffsetLayer).toImage(frame.inflate(margin), pixelRatio: scale);
}

/// Waits for the pictures of the case, which are decoded outside the clock of the test.
Future<void> decoded(WidgetTester tester) => tester.runAsync(() async {
      for (final image in tester.elementList(find.byType(Image))) {
        await precacheImage((image.widget as Image).image, image);
      }
    });

void main() {
  final out = Platform.environment['DUI_FLUTTER_OUT']!;
  final fonts = Platform.environment['DUI_FLUTTER_FONTS']!;
  final styles = Platform.environment['DUI_FLUTTER_STYLES'] != null;

  setUpAll(() async {
    await loadFont('Roboto', ['Roboto-Regular.ttf', 'Roboto-Medium.ttf', 'Roboto-Bold.ttf'], fonts);
    if (File('$sanFrancisco/SFNS.ttf').existsSync()) {
      for (final family in cupertinoFamilies) {
        await loadFont(family, ['SFNS.ttf'], sanFrancisco);
      }
    }
    await loadFont('MaterialIcons', ['MaterialIcons-Regular.otf'], fonts);
    await loadFont('packages/cupertino_icons/CupertinoIcons', ['CupertinoIcons.ttf'], Platform.environment['DUI_CUPERTINO_ICONS']!);
    Directory('$out/pictures').createSync(recursive: true);
  });

  testWidgets('draws every case', (tester) async {
    tester.view.devicePixelRatio = 1;
    FocusManager.instance.highlightStrategy = FocusHighlightStrategy.alwaysTraditional;
    // flutter_test draws a hairline in place of each shadow unless told otherwise; the
    // pictures show the shadows an app draws.
    debugDisableShadows = false;
    addTearDown(() => debugDisableShadows = true);
    final cases = <String, Object>{};
    // The cursor of a style case stands still instead of blinking.
    EditableText.debugDeterministicCursor = styles;
    addTearDown(() => EditableText.debugDeterministicCursor = false);
    final kinds = Platform.environment['DUI_FLUTTER_KINDS']?.split(',');
    final looks = Platform.environment['DUI_FLUTTER_LOOKS']?.split(',');
    bool asked(Spec spec) => (kinds?.contains(spec.kind) ?? true) && (looks?.contains(spec.look.name) ?? true);
    for (final spec in (styles ? [...styleSpecs, ...dressedSpecs, ...groupSpecs, ...lineSpecs] : specs).where(asked)) {
      for (final states in spec.states) {
        final id = caseId(spec, states);
        tester.view.physicalSize = spec.window;
        final scenes = <String, Object>{};
        Map<String, Object>? frame;
        List<Object>? labels;
        for (final dark in [false, true]) {
          final picture = GlobalKey();
          final control = GlobalKey();
          await tester.pumpWidget(scene(spec, states.toSet(), dark, picture, control));
          if (styles) await decoded(tester);
          await tester.pump(const Duration(seconds: 1));
          await tester.pump(const Duration(seconds: 1));
          if (spec.act case final act?) {
            await act(tester);
            await tester.pump(const Duration(seconds: 1));
          }
          final whole = control.currentContext!.findRenderObject()! as RenderBox;
          TestGesture? finger;
          if (spec.touch case final Offset touch when states.contains('pressed')) {
            finger = await tester.startGesture(whole.localToGlobal(touch));
            await tester.pump(const Duration(seconds: 1));
            await tester.pump(const Duration(seconds: 1));
          }
          final box = spec.raised ? surfaceOf(whole) : whole;
          frame = {'width': number(box.size.width), 'height': number(box.size.height)};
          labels = [for (final (:frame, :text) in texts(box)) {'frame': frame, 'text': ?text}];
          final boundary = picture.currentContext!.findRenderObject()! as RenderRepaintBoundary;
          final name = '$id-${dark ? 'dark' : 'light'}';
          for (final scale in scales) {
            await tester.runAsync(() async {
              final image = await pictureOf(boundary, box, spec.margin, scale);
              final png = await image.toByteData(format: ui.ImageByteFormat.png);
              File('$out/pictures/$name@${scale.toInt()}x.png').writeAsBytesSync(png!.buffer.asUint8List());
              image.dispose();
            });
          }
          final facts = measured(tester, control, states.toSet());
          if (spec.describes) facts['described'] = described(box);
          if (spec.inks.isNotEmpty) {
            final origin = box.localToGlobal(Offset.zero, ancestor: boundary);
            await tester.runAsync(() async {
              final image = await boundary.toImage(pixelRatio: 1);
              final rgba = await image.toByteData(format: ui.ImageByteFormat.rawRgba);
              facts['inks'] = inks(rgba!, image.width, origin, spec.inks);
              image.dispose();
            });
          }
          scenes[dark ? 'dark' : 'light'] = {'measured': facts};
          await finger?.up();
          await tester.pump(const Duration(seconds: 1));
        }
        cases[id] = {
          'kind': spec.kind,
          if (spec.variant != null) 'variant': spec.variant!,
          if (spec.size != null) 'size': spec.size!,
          'look': spec.look.name,
          if (spec.margin != 8) 'margin': spec.margin,
          'source': spec.source,
          'states': states,
          'geometry': {'frame': frame!},
          if (labels!.isNotEmpty) 'parts': {'labels': labels},
          if (spec.texts.isNotEmpty) 'texts': spec.texts,
          if (spec.content.isNotEmpty) 'content': spec.content,
          if (spec.numbers.isNotEmpty) 'numbers': spec.numbers,
          if (spec.tree != null) 'tree': spec.tree!(),
          'scenes': scenes,
        };
      }
    }
    final facts = {
      'system': {'platform': defaultTargetPlatform.name, 'scales': scales},
      'colors': {
        for (final look in Look.values)
          windowName(look): {
            'light': hex(windowColor(look, false)),
            'dark': hex(windowColor(look, true)),
          },
      },
      'cupertinoColors': cupertinoColors(),
      'materialColors': materialColors(),
      'cases': cases,
    };
    File('$out/facts.json').writeAsStringSync(const JsonEncoder.withIndent(' ').convert(facts));
  });
}
