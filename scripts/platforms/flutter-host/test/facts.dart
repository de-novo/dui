// What Flutter answers about a drawn case, written as the facts of the measured file.
import 'package:flutter/cupertino.dart';
import 'package:flutter/material.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';

import 'cases.dart';

/// The color a look's widgets stand on: the Material 3 surface, or iOS's system background.
Color windowColor(Look look, bool dark) => switch (look) {
      Look.material3 => ThemeData(brightness: dark ? Brightness.dark : Brightness.light).colorScheme.surface,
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
/// hint and a placeholder included.
List<Map<String, Object>> texts(RenderBox control) {
  final found = <Map<String, Object>>[];
  void visit(RenderObject child) {
    if (child is RenderParagraph && child.hasSize) {
      final origin = child.localToGlobal(Offset.zero, ancestor: control);
      found.add({
        'x': number(origin.dx),
        'y': number(origin.dy),
        'width': number(child.size.width),
        'height': number(child.size.height),
      });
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
