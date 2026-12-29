// Opt-in measurement of the Material roles in the actual control host.
import 'dart:convert';
import 'dart:io';

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';

import 'cases.dart';
import 'facts.dart';
import 'host_test.dart' show loadFont, scene;

Map<String, Color> colors(ColorScheme scheme) => {
  ...schemeColors(scheme),
  'shadow': scheme.shadow,
  'scrim': scheme.scrim,
  'surfaceTint': scheme.surfaceTint,
  'primaryFixed': scheme.primaryFixed,
  'primaryFixedDim': scheme.primaryFixedDim,
  'onPrimaryFixed': scheme.onPrimaryFixed,
  'onPrimaryFixedVariant': scheme.onPrimaryFixedVariant,
  'secondaryFixed': scheme.secondaryFixed,
  'secondaryFixedDim': scheme.secondaryFixedDim,
  'onSecondaryFixed': scheme.onSecondaryFixed,
  'onSecondaryFixedVariant': scheme.onSecondaryFixedVariant,
  'tertiaryFixed': scheme.tertiaryFixed,
  'tertiaryFixedDim': scheme.tertiaryFixedDim,
  'onTertiaryFixed': scheme.onTertiaryFixed,
  'onTertiaryFixedVariant': scheme.onTertiaryFixedVariant,
};

Map<String, Object> metrics(TextStyle style) => {
  'fontFamily': style.fontFamily!,
  'fontSize': style.fontSize!,
  'height': style.height!,
  'fontWeight': style.fontWeight!.value,
  'letterSpacing': style.letterSpacing!,
};

Map<String, Map<String, Object>> typography(TextTheme text) => {
  'displayLarge': metrics(text.displayLarge!),
  'displayMedium': metrics(text.displayMedium!),
  'displaySmall': metrics(text.displaySmall!),
  'headlineLarge': metrics(text.headlineLarge!),
  'headlineMedium': metrics(text.headlineMedium!),
  'headlineSmall': metrics(text.headlineSmall!),
  'titleLarge': metrics(text.titleLarge!),
  'titleMedium': metrics(text.titleMedium!),
  'titleSmall': metrics(text.titleSmall!),
  'bodyLarge': metrics(text.bodyLarge!),
  'bodyMedium': metrics(text.bodyMedium!),
  'bodySmall': metrics(text.bodySmall!),
  'labelLarge': metrics(text.labelLarge!),
  'labelMedium': metrics(text.labelMedium!),
  'labelSmall': metrics(text.labelSmall!),
};

void main() {
  final env = Platform.environment;
  final fonts = env['DUI_FLUTTER_FONTS']!;
  setUpAll(() async {
    await loadFont('Roboto', ['Roboto-Regular.ttf', 'Roboto-Medium.ttf', 'Roboto-Bold.ttf'], fonts);
    await loadFont('MaterialIcons', ['MaterialIcons-Regular.otf'], fonts);
  });

  testWidgets('read the ambient roles in both schemes and every button state', (tester) async {
    expect(env['DUI_FLUTTER_SEED'], isNull);
    final version = jsonDecode(File('$fonts/../../flutter.version.json').readAsStringSync());
    final spec = specs.singleWhere(
      (item) => item.source == 'FilledButton' && item.name == null && item.variant == null,
    );
    tester.view.devicePixelRatio = 1;
    tester.view.physicalSize = spec.window;
    final palettes = <String, Map<String, String>>{};
    Map<String, Object>? text;
    for (final brightness in Brightness.values) {
      for (final states in spec.states) {
        final control = GlobalKey();
        await tester.pumpWidget(scene(spec, states.toSet(), brightness == Brightness.dark, GlobalKey(), control));
        await tester.pump(const Duration(seconds: 1));
        final context = control.currentContext!;
        final theme = Theme.of(context);
        expect(theme.useMaterial3, isTrue);
        expect(theme.platform, TargetPlatform.android);
        expect(theme.brightness, brightness);
        final roles = typography(theme.textTheme);
        for (final role in roles.values) {
          final size = role['fontSize']! as double;
          expect(MediaQuery.textScalerOf(context).scale(size), size);
        }
        final palette = colors(theme.colorScheme).map((name, color) => MapEntry(name, hex(color)));
        expect(palettes.putIfAbsent(brightness.name, () => palette), palette);
        text ??= roles;
        expect(roles, text);
        final button = tester.widget<FilledButton>(find.byType(FilledButton));
        final style = buttonStyle(button, tester.element(find.byWidget(button)), states.toSet());
        expect(style['background'], states.contains('disabled') ? isNot(palette['primary']) : palette['primary']);
        expect(style['text'], containsPair('fontSize', theme.textTheme.labelLarge!.fontSize));
      }
    }
    final record = {
      'schemaVersion': 1,
      'system': 'Flutter ${version["frameworkVersion"]}',
      'revision': version['frameworkRevision'],
      'platform': 'android',
      'textScale': 1,
      'colors': {
        for (final key in palettes['light']!.keys)
          key: {
            for (final scheme in ['light', 'dark']) scheme: palettes[scheme]![key]!,
          },
      },
      'text': text,
    };
    File(env['DUI_FLUTTER_THEME']!).writeAsStringSync('${const JsonEncoder.withIndent("  ").convert(record)}\n');
  });

  testWidgets('chip labels keep the measured multiplier before line rounding', (tester) async {
    for (final size in <double?>[null, 21, 28]) {
      final style = size == null ? null : TextStyle(fontSize: size);
      const label = Text('Chip');
      final chip = size == 21
          ? Chip(labelStyle: style, label: label)
          : FilterChip(selected: true, onSelected: (_) {}, labelStyle: style, label: label);
      await tester.pumpWidget(
        MaterialApp(
          theme: materialTheme(Brightness.light),
          home: Material(child: Center(child: chip)),
        ),
      );
      await tester.pumpAndSettle();
      final context = tester.element(find.byWidget(label));
      final resolved = DefaultTextStyle.of(context).style;
      final role = Theme.of(context).textTheme.labelLarge!;
      expect(resolved.height, role.height);
      expect(resolved.fontSize, size ?? role.fontSize);
      final line = resolved.height! * resolved.fontSize!;
      final actual = tester.getSize(find.byWidget(label)).height;
      expect(actual, line.roundToDouble());
      print('Chip label at ${resolved.fontSize}: multiplier ${resolved.height}, unrounded $line, laid out $actual');
    }
  });

  testWidgets('non-default theme values reach the probe', (tester) async {
    final key = GlobalKey();
    await tester.pumpWidget(
      MaterialApp(
        theme: materialTheme(Brightness.light),
        home: SizedBox(key: key),
      ),
    );
    final theme = Theme.of(key.currentContext!);
    final custom = ColorScheme.fromSeed(seedColor: theme.colorScheme.error);
    expect(colors(custom)['primary'], isNot(colors(theme.colorScheme)['primary']));
    final text = theme.textTheme;
    final larger = text.copyWith(bodyLarge: text.displayLarge);
    expect(typography(larger)['bodyLarge'], typography(text)['displayLarge']);
    expect(typography(larger)['bodyLarge'], isNot(typography(text)['bodyLarge']));
  });
}
