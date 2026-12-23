// What a widget made of others draws, in paint order: each text with its style, each icon,
// and each filled, outlined or raised box. Frames start at the widget's top left corner.
import 'package:flutter/material.dart';
import 'package:flutter/rendering.dart';

import 'facts.dart';

Map<String, Object> _frame(RenderBox box, RenderBox control) {
  final origin = box.localToGlobal(Offset.zero, ancestor: control);
  return {
    'x': number(origin.dx),
    'y': number(origin.dy),
    'width': number(box.size.width),
    'height': number(box.size.height),
  };
}

bool _isIcon(TextStyle? style) => style?.fontFamily?.endsWith('MaterialIcons') ?? false;

Map<String, Object> _text(RenderParagraph child) {
  final span = child.text;
  final style = span.style ?? const TextStyle();
  final words = span.toPlainText();
  return {
    if (_isIcon(style)) 'icon': 'U+${words.runes.first.toRadixString(16).toUpperCase()}' else 'text': words,
    if (style.color case final Color color) 'color': hex(color),
    if (style.fontSize case final double size) 'fontSize': number(size),
    if (!_isIcon(style)) ...{
      if (style.fontWeight case final FontWeight weight) 'fontWeight': weight.value,
      if (style.letterSpacing case final double spacing) 'letterSpacing': number(spacing),
      if ((style.height, style.fontSize) case (final double height, final double size)) 'lineHeight': number(height * size),
    },
  };
}

Map<String, Object> _border(BorderSide side) =>
    side.style == BorderStyle.none ? {} : {'border': {'width': side.width, 'color': hex(side.color)}};

Map<String, Object>? _decoration(Decoration decoration) => switch (decoration) {
      BoxDecoration(:final color, :final border, :final borderRadius, shape: final outline) => {
          if (color != null) 'fill': hex(color),
          if (outline == BoxShape.circle) 'corner': 'circle',
          if (borderRadius case final BorderRadius radius) 'corner': number(radius.topLeft.x),
          if (border case Border(:final top, :final bottom)) ...{
            if (top.style != BorderStyle.none && top.width > 0) 'top': {'width': top.width, 'color': hex(top.color)},
            if (bottom.style != BorderStyle.none && bottom.width > 0) 'bottom': {'width': bottom.width, 'color': hex(bottom.color)},
          },
        },
      ShapeDecoration(:final color, shape: final outline) => {
          if (color != null) 'fill': hex(color),
          ..._outline(outline),
        },
      _ => null,
    };

Map<String, Object> _outline(ShapeBorder outline) => {
      if (outline is OutlinedBorder) ...{
        if (outline is CircleBorder) 'corner': 'circle' else if (shape(outline) case final Object corner) 'corner': corner,
        ..._border(outline.side),
      },
    };

Map<String, Object>? _box(RenderObject child) => switch (child) {
      RenderPhysicalShape(:final color, :final elevation, :final clipper) => {
          'fill': hex(color),
          if (elevation > 0) 'elevation': elevation,
          if (clipper is ShapeBorderClipper) ..._outline(clipper.shape),
        },
      RenderPhysicalModel(:final color, :final elevation, :final borderRadius) => {
          'fill': hex(color),
          if (elevation > 0) 'elevation': elevation,
          if (borderRadius != null) 'corner': number(borderRadius.topLeft.x),
        },
      RenderDecoratedBox(:final decoration) => _decoration(decoration),
      _ => null,
    };

/// The first raised surface in a widget, such as the one a dialog draws on.
RenderBox surfaceOf(RenderBox control) {
  RenderBox? found;
  void visit(RenderObject child) {
    if (found != null) return;
    if (child is RenderPhysicalShape || child is RenderPhysicalModel) {
      found = child as RenderBox;
      return;
    }
    child.visitChildren(visit);
  }
  visit(control);
  return found!;
}

List<Map<String, Object>> described(RenderBox control) {
  final found = <Map<String, Object>>[];
  void visit(RenderObject child) {
    // A divider without a height of its own still draws its line.
    if (child is RenderBox && child.hasSize && child.size != Size.zero) {
      final facts = child is RenderParagraph ? _text(child) : _box(child);
      if (facts != null && facts.isNotEmpty) found.add({...facts, 'frame': _frame(child, control)});
    }
    if (child is RenderOffstage && child.offstage) return;
    child.visitChildren(visit);
  }
  visit(control);
  return found;
}
