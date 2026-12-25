// What Flutter answers about a drawn case, written as the facts of the measured file.
import 'dart:io';
import 'dart:typed_data';

import 'package:flutter/cupertino.dart';
import 'package:flutter/material.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';

import 'cases.dart';

/// The color a look's widgets stand on: the Material 3 surface, or iOS's system background.
/// The theme of the app around a Material widget. DUI_FLUTTER_SEED asks for the color scheme
/// that Flutter makes from a color such as #2e7d32, in place of the usual one.
ThemeData materialTheme(Brightness brightness) {
  final color = _seed;
  if (color == null) return ThemeData(brightness: brightness);
  return ThemeData(colorScheme: ColorScheme.fromSeed(seedColor: color, brightness: brightness));
}

/// The theme of the app around a Cupertino widget, whose primary color is that color itself.
CupertinoThemeData cupertinoTheme(Brightness brightness) => CupertinoThemeData(brightness: brightness, primaryColor: _seed);

Color? get _seed {
  final seed = Platform.environment['DUI_FLUTTER_SEED'];
  return seed == null ? null : Color(0xff000000 | int.parse(seed.substring(1), radix: 16));
}

Color windowColor(Look look, bool dark) => switch (look) {
      Look.material3 => materialTheme(dark ? Brightness.dark : Brightness.light).colorScheme.surface,
      Look.cupertino => dark ? CupertinoColors.systemBackground.darkColor : CupertinoColors.systemBackground.color,
    };

/// The name of that color in the measured file's `colors`.
String windowName(Look look) => switch (look) {
      Look.material3 => 'surface',
      Look.cupertino => 'systemBackground',
    };

String channel(double value) => (value * 255).round().clamp(0, 255).toRadixString(16).padLeft(2, '0');

/// A color as #rrggbb, or #rrggbbaa when it is not opaque.
String hex(Color color) {
  final rgb = '#${channel(color.r)}${channel(color.g)}${channel(color.b)}';
  return color.a >= 1 ? rgb : '$rgb${channel(color.a)}';
}

double number(double value) => (value * 10000).roundToDouble() / 10000;

Map<String, Object> insets(EdgeInsetsGeometry insets) {
  final resolved = insets.resolve(TextDirection.ltr);
  return {
    'left': number(resolved.left),
    'top': number(resolved.top),
    'right': number(resolved.right),
    'bottom': number(resolved.bottom),
  };
}

/// A shape's corner, as far as the shape says it: a stadium is half the height.
Object? shape(OutlinedBorder? border) => switch (border) {
      StadiumBorder() => 'stadium',
      RoundedRectangleBorder(borderRadius: final BorderRadius radius) => number(radius.topLeft.x),
      _ => border?.runtimeType.toString(),
    };

/// The style of a Material button as Flutter resolves it in the case's states: its theme
/// over its defaults.
Map<String, Object> buttonStyle(ButtonStyleButton button, BuildContext context, Set<String> states) {
  final style = (button.themeStyleOf(context) ?? const ButtonStyle()).merge(button.defaultStyleOf(context));
  final widgetStates = <WidgetState>{
    if (states.contains('disabled')) WidgetState.disabled,
    if (states.contains('pressed')) WidgetState.pressed,
    if (states.contains('hovered')) WidgetState.hovered,
    if (states.contains('focused')) WidgetState.focused,
  };
  T? resolve<T>(WidgetStateProperty<T>? property) => property?.resolve(widgetStates);
  final text = resolve(style.textStyle);
  final side = resolve(style.side);
  return {
    if (resolve(style.backgroundColor) case final Color color) 'background': hex(color),
    if (resolve(style.foregroundColor) case final Color color) 'foreground': hex(color),
    if (resolve(style.overlayColor) case final Color color) 'overlay': hex(color),
    if (resolve(style.elevation) case final double elevation) 'elevation': number(elevation),
    if (resolve(style.padding) case final EdgeInsetsGeometry padding) 'padding': insets(padding),
    if (resolve(style.minimumSize) case final Size size) 'minimumSize': {'width': size.width, 'height': size.height},
    if (shape(style.shape?.resolve(widgetStates)) case final Object corner) 'corner': corner,
    if (side != null && side.style != BorderStyle.none) 'side': {'width': side.width, 'color': hex(side.color)},
    if (text != null)
      'text': {
        if (text.fontSize case final double size) 'fontSize': size,
        if (text.fontWeight case final FontWeight weight) 'fontWeight': weight.value,
        if (text.letterSpacing case final double spacing) 'letterSpacing': spacing,
      },
  };
}

/// Where the widget draws text, from its frame's top left: each paragraph it lays out, a
/// hint and a placeholder included, and the text one can edit.
List<({Map<String, Object> frame, String? text})> texts(RenderBox control) {
  final found = <({Map<String, Object> frame, String? text})>[];
  void visit(RenderObject child) {
    if (child is RenderBox && (child is RenderParagraph || child is RenderEditable) && child.hasSize) {
      // The box as it is shown: a row of a wheel is squeezed and leans.
      final shown = MatrixUtils.transformRect(child.getTransformTo(control), Offset.zero & child.size);
      final words = (child is RenderParagraph ? child.text : (child as RenderEditable).text)?.toPlainText();
      found.add((
        frame: {
          'x': number(shown.left),
          'y': number(shown.top),
          'width': number(shown.width),
          'height': number(shown.height),
        },
        // An icon is a letter of its font, from the area of Unicode that has no letters of its own.
        text: words == null || words.runes.any((rune) => rune >= 0xE000 && rune <= 0xF8FF || rune >= 0xF0000) ? null : words,
      ));
    }
    child.visitChildren(visit);
  }
  control.visitChildren(visit);
  return found;
}

/// What Flutter answers about the widget under `control`.
Map<String, Object> measured(WidgetTester tester, GlobalKey control, Set<String> states) {
  final facts = <String, Object>{};
  // Only the case's own widget: a segmented button, for one, is made of buttons too.
  final widget = (control.currentWidget! as KeyedSubtree).child;
  if (widget is ButtonStyleButton) {
    facts['style'] = buttonStyle(widget, tester.element(find.byWidget(widget)), states);
  }
  return facts;
}

/// The same ColorScheme getters for the control recordings and the theme probe.
Map<String, Color> schemeColors(ColorScheme scheme) {
  return {
    'primary': scheme.primary,
    'onPrimary': scheme.onPrimary,
    'primaryContainer': scheme.primaryContainer,
    'onPrimaryContainer': scheme.onPrimaryContainer,
    'secondary': scheme.secondary,
    'onSecondary': scheme.onSecondary,
    'secondaryContainer': scheme.secondaryContainer,
    'onSecondaryContainer': scheme.onSecondaryContainer,
    'tertiary': scheme.tertiary,
    'onTertiary': scheme.onTertiary,
    'tertiaryContainer': scheme.tertiaryContainer,
    'onTertiaryContainer': scheme.onTertiaryContainer,
    'error': scheme.error,
    'onError': scheme.onError,
    'errorContainer': scheme.errorContainer,
    'onErrorContainer': scheme.onErrorContainer,
    'surface': scheme.surface,
    'onSurface': scheme.onSurface,
    'onSurfaceVariant': scheme.onSurfaceVariant,
    'surfaceDim': scheme.surfaceDim,
    'surfaceBright': scheme.surfaceBright,
    'surfaceContainerLowest': scheme.surfaceContainerLowest,
    'surfaceContainerLow': scheme.surfaceContainerLow,
    'surfaceContainer': scheme.surfaceContainer,
    'surfaceContainerHigh': scheme.surfaceContainerHigh,
    'surfaceContainerHighest': scheme.surfaceContainerHighest,
    'outline': scheme.outline,
    'outlineVariant': scheme.outlineVariant,
    'inverseSurface': scheme.inverseSurface,
    'onInverseSurface': scheme.onInverseSurface,
    'inversePrimary': scheme.inversePrimary,
  };
}

/// The colors of Flutter's own Material theme, light and dark, by name.
Map<String, Object> materialColors() {
  Map<String, Color> named(Brightness brightness) => schemeColors(materialTheme(brightness).colorScheme);
  final dark = named(Brightness.dark);
  return {
    for (final MapEntry(:key, :value) in named(Brightness.light).entries) key: {'light': hex(value), 'dark': hex(dark[key]!)},
  };
}

/// Flutter's iOS system colors, light and dark, by name.
Map<String, Object> cupertinoColors() {
  const colors = <String, CupertinoDynamicColor>{
    'systemBlue': CupertinoColors.systemBlue,
    'systemGreen': CupertinoColors.systemGreen,
    'systemMint': CupertinoColors.systemMint,
    'systemIndigo': CupertinoColors.systemIndigo,
    'systemOrange': CupertinoColors.systemOrange,
    'systemPink': CupertinoColors.systemPink,
    'systemBrown': CupertinoColors.systemBrown,
    'systemPurple': CupertinoColors.systemPurple,
    'systemRed': CupertinoColors.systemRed,
    'systemTeal': CupertinoColors.systemTeal,
    'systemCyan': CupertinoColors.systemCyan,
    'systemYellow': CupertinoColors.systemYellow,
    'systemGrey': CupertinoColors.systemGrey,
    'systemGrey2': CupertinoColors.systemGrey2,
    'systemGrey3': CupertinoColors.systemGrey3,
    'systemGrey4': CupertinoColors.systemGrey4,
    'systemGrey5': CupertinoColors.systemGrey5,
    'systemGrey6': CupertinoColors.systemGrey6,
    'label': CupertinoColors.label,
    'secondaryLabel': CupertinoColors.secondaryLabel,
    'tertiaryLabel': CupertinoColors.tertiaryLabel,
    'quaternaryLabel': CupertinoColors.quaternaryLabel,
    'systemFill': CupertinoColors.systemFill,
    'secondarySystemFill': CupertinoColors.secondarySystemFill,
    'tertiarySystemFill': CupertinoColors.tertiarySystemFill,
    'quaternarySystemFill': CupertinoColors.quaternarySystemFill,
    'placeholderText': CupertinoColors.placeholderText,
    'systemBackground': CupertinoColors.systemBackground,
    'secondarySystemBackground': CupertinoColors.secondarySystemBackground,
    'tertiarySystemBackground': CupertinoColors.tertiarySystemBackground,
    'systemGroupedBackground': CupertinoColors.systemGroupedBackground,
    'secondarySystemGroupedBackground': CupertinoColors.secondarySystemGroupedBackground,
    'tertiarySystemGroupedBackground': CupertinoColors.tertiarySystemGroupedBackground,
    'separator': CupertinoColors.separator,
    'opaqueSeparator': CupertinoColors.opaqueSeparator,
    'link': CupertinoColors.link,
  };
  return {
    for (final MapEntry(:key, :value) in colors.entries)
      key: {'light': hex(value.color), 'dark': hex(value.darkColor)},
  };
}

/// The color of the pixel at x, y of an RGBA picture.
String pixel(ByteData rgba, int width, int x, int y) {
  final at = (y * width + x) * 4;
  String byte(int offset) => rgba.getUint8(at + offset).toRadixString(16).padLeft(2, '0');
  return '#${byte(0)}${byte(1)}${byte(2)}';
}

/// The largest difference of one channel between two colors.
int spread(String a, String b) {
  int value(String hex, int at) => int.parse(hex.substring(at, at + 2), radix: 16);
  return [1, 3, 5].map((at) => (value(a, at) - value(b, at)).abs()).reduce((x, y) => x > y ? x : y);
}

/// The inks of each rectangle of a widget whose top left corner is at `origin` in the picture:
/// `fill`, the color most pixels have, and `mark`, the most common one at least 32 levels
/// away from it, when there is one.
Map<String, Object> inks(ByteData rgba, int width, Offset origin, Map<String, Rect> rects) {
  final found = <String, Object>{};
  for (final MapEntry(key: name, value: rect) in rects.entries) {
    final counts = <String, int>{};
    for (var y = rect.top.round(); y < rect.bottom.round(); y++) {
      for (var x = rect.left.round(); x < rect.right.round(); x++) {
        final color = pixel(rgba, width, origin.dx.round() + x, origin.dy.round() + y);
        counts[color] = (counts[color] ?? 0) + 1;
      }
    }
    final ranked = counts.entries.toList()..sort((a, b) => b.value.compareTo(a.value));
    final fill = ranked.first.key;
    final mark = ranked.where((entry) => spread(entry.key, fill) >= 32).firstOrNull;
    found[name] = {'fill': fill, if (mark != null) 'mark': mark.key};
  }
  return found;
}
