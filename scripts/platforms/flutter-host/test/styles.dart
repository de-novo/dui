// Cases that set one style value each through Flutter's own API, with a visible effect. Next to
// its widget each case names the widgets and arguments that the model needs, as the facts of
// scripts/platforms/convert.mjs, so the comparison proves the converted value and not one that
// was written for it.
import 'dart:io';
import 'dart:typed_data';
import 'dart:ui' as ui;

import 'package:flutter/material.dart';

import 'cases.dart';

typedef Fact = List<Object?>;

const blue = Color(0xff204080);
const red = Color(0xffc04020);
const green = Color(0xff208040);
const sand = Color(0xffffe8d0);

/// A color as the bytes a fact holds.
List<int> bytes(Color color) => [for (final part in [color.r, color.g, color.b, color.a]) (part * 255).round()];

Map<String, Object> dp(double value) => {'value': value, 'unit': 'dp'};

/// One element of the model: a widget, its arguments as `[path, value, unit]`, and what it holds.
Piece element(String tag, List<Fact> facts, {List<Piece> children = const [], String? text, Piece? more}) => {
      'tag': tag,
      'facts': [
        for (final [path, value, ...unit] in facts) {'path': path, 'value': value, if (unit.isNotEmpty) 'unit': unit.single}
      ],
      if (children.isNotEmpty) 'children': children,
      if (text != null) 'text': text,
      ...?more,
    };

/// A box of one color and its element.
(Widget, Piece) block(Color color, double width, double height) => (
      ColoredBox(color: color, child: SizedBox(width: width, height: height)),
      element('SizedBox', [
        ['widgets.SizedBox.width', width, 'dp'],
        ['widgets.SizedBox.height', height, 'dp'],
        ['widgets.Container.color', bytes(color)],
      ]),
    );

/// Boxes above each other.
(Widget, Piece) column(List<(Widget, Piece)> parts) => (
      Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.start, children: [for (final (widget, _) in parts) widget]),
      element('Column', [
        ['widgets.Flex.direction', 'vertical'],
        ['widgets.Flex.crossAxisAlignment', 'start'],
      ], children: [
        for (final (_, piece) in parts) piece
      ]),
    );

TextStyle roboto(double size, [Color color = blue]) => TextStyle(fontFamily: 'Roboto', fontSize: size, height: 1.25, leadingDistribution: TextLeadingDistribution.even, color: color, letterSpacing: 0);

Fact style(double size) => styleOf(size, 1.25);

Fact styleOf(double size, double height, [TextLeadingDistribution leading = TextLeadingDistribution.even]) => [
      'widgets.Text.style',
      {
        'fontFamily': {'value': 'Roboto'},
        'fontSize': dp(size),
        'height': {'value': height},
        'leadingDistribution': {'value': leading.name},
        'color': {'value': bytes(blue)},
      },
    ];

Spec styled(String name, String source, (Widget, Piece) Function() build) => Spec(
      kind: 'style',
      variant: name,
      look: Look.material3,
      source: source,
      states: const [<String>[]],
      build: (_) => build().$1,
      tree: () => build().$2,
    );

/// A field without decoration whose cursor stands before its text.
(Widget, Piece) field(List<Fact> facts, Widget Function(TextEditingController, FocusNode) build) {
  final text = TextEditingController(text: 'Hello')..selection = const TextSelection.collapsed(offset: 0);
  return (
    SizedBox(width: 120, child: build(text, FocusNode())),
    element('input', [
      ['widgets.SizedBox.width', 120.0, 'dp'],
      style(20),
      ...facts,
    ], more: {'value': 'Hello', 'states': const ['focused']}),
  );
}

(Widget, Piece) sized() => field(
      [
        ['material.TextField.cursorColor', bytes(red)],
        ['material.TextField.cursorWidth', 7.0, 'dp'],
        ['material.TextField.cursorHeight', 13.0, 'dp'],
        ['material.TextField.cursorRadius', {'x': dp(3), 'y': dp(3)}],
        // What the text field of Android gives the text in it.
        ['widgets.EditableText.paintCursorAboveText', false],
      ],
      (text, focus) => TextField(
        controller: text,
        focusNode: focus,
        autofocus: true,
        decoration: null,
        style: roboto(20),
        cursorColor: red,
        cursorWidth: 7,
        cursorHeight: 13,
        cursorRadius: const Radius.circular(3),
      ),
    );

(Widget, Piece) moved(bool above) => field(
      [
        ['material.TextField.cursorColor', bytes(red)],
        ['material.TextField.cursorWidth', 10.0, 'dp'],
        ['widgets.EditableText.cursorOffset', {'dx': 6.0, 'dy': 4.0}],
        ['widgets.EditableText.paintCursorAboveText', above],
      ],
      (text, focus) => EditableText(
        controller: text,
        focusNode: focus,
        autofocus: true,
        style: roboto(20),
        cursorColor: red,
        backgroundCursorColor: red,
        cursorWidth: 10,
        cursorOffset: const Offset(6, 4),
        paintCursorAboveText: above,
      ),
    );

(Widget, Piece) steps() {
  final (box, piece) = block(red, 63, 47);
  return (
    ColoredBox(color: sand, child: IntrinsicWidth(stepWidth: 50, stepHeight: 40, child: Align(alignment: Alignment.topLeft, widthFactor: 1, heightFactor: 1, child: box))),
    element('IntrinsicWidth', [
      ['widgets.Container.color', bytes(sand)],
      ['widgets.IntrinsicWidth.stepWidth', 50.0, 'dp'],
      ['widgets.IntrinsicWidth.stepHeight', 40.0, 'dp'],
    ], children: [
      piece
    ]),
  );
}

(Widget, Piece) turned() {
  final (boxes, piece) = column([block(blue, 60, 10), block(red, 40, 20)]);
  return (
    RotatedBox(quarterTurns: 1, child: boxes),
    element('RotatedBox', [
      ['widgets.RotatedBox.quarterTurns', 1]
    ], children: [
      piece
    ]),
  );
}

(Widget, Piece) scaled() => (
      Text('Scaled', style: roboto(16), textScaler: const TextScaler.linear(1.5)),
      element('Text', [
        style(16),
        ['widgets.Text.textScaler', 1.5],
      ], text: 'Scaled'),
    );

(Widget, Piece) dense() {
  final picture = File('quarters.png');
  return (
    Image(image: MemoryImage(Uint8List.fromList(picture.readAsBytesSync()), scale: 2)),
    element('Image', [
      ['painting.MemoryImage.scale', 2.0]
    ], more: {'picture': 'quarters.png'}),
  );
}

/// The same face at both sides of a half-pixel threshold. Keep the distributions'
/// texts distinct so a cached paragraph cannot stand in for the other distribution.
(Widget, Piece) fractional(double height, TextLeadingDistribution leading, double scale) {
  final text = List.filled(6, leading == TextLeadingDistribution.even ? 'Even Hg' : 'Ratio Hg').join('\n');
  return (
    Text(text, style: roboto(14).copyWith(height: height, leadingDistribution: leading), textScaler: TextScaler.linear(scale)),
    element('Paragraph', [
      styleOf(14, height, leading),
      ['widgets.Text.textScaler', scale],
    ], text: text),
  );
}

/// A text of two sizes, selected from its second letter to the one before the last.
(Widget, Piece) selected({ui.BoxHeightStyle height = ui.BoxHeightStyle.tight, ui.BoxWidthStyle width = ui.BoxWidthStyle.tight}) {
  const parts = [('Ab ', 14.0), ('Go', 28.0), (' cd\nlonger line ef\nend', 14.0)];
  final text = parts.map((part) => part.$1).join();
  final spans = TwoSizes([for (final (part, size) in parts) TextSpan(text: part, style: marked(size))], text)
    ..selection = TextSelection(baseOffset: 1, extentOffset: text.length - 1);
  return (
    SizedBox(
      width: 160,
      child: EditableText(
        controller: spans,
        focusNode: FocusNode(),
        autofocus: true,
        readOnly: true,
        showCursor: false,
        maxLines: null,
        style: marked(14),
        strutStyle: const StrutStyle(fontFamily: 'Roboto', fontSize: 14, height: 1.5, leadingDistribution: TextLeadingDistribution.even),
        cursorColor: red,
        backgroundCursorColor: red,
        selectionColor: const Color(0xffffc890),
        selectionHeightStyle: height,
        selectionWidthStyle: width,
      ),
    ),
    element('Paragraph', [
      ['widgets.SizedBox.width', 160.0, 'dp'],
      styleOf(14, 1.5),
      [
        'widgets.Text.strutStyle',
        {
          'fontFamily': {'value': 'Roboto'},
          'fontSize': dp(14),
          'height': {'value': 1.5},
          'leadingDistribution': {'value': 'even'},
        },
      ],
      ['material.TextField.selectionHeightStyle', height.name],
      ['material.TextField.selectionWidthStyle', width.name],
    ], more: {
      'selection': {'color': '#ffc890', 'start': 1, 'end': text.length - 1}
    }, children: [
      for (final (part, size) in parts) element('Span', [styleOf(size, 1.5)], text: part)
    ]),
  );
}

/// A field shows the styles of its controller.
class TwoSizes extends TextEditingController {
  TwoSizes(this.spans, String text) : super(text: text);
  final List<TextSpan> spans;

  @override
  TextSpan buildTextSpan({required BuildContext context, TextStyle? style, required bool withComposing}) => TextSpan(style: style, children: spans);
}

TextStyle marked(double size) => roboto(size).copyWith(height: 1.5);

(Widget, Piece) wheel() {
  const colors = [blue, red, green, sand, blue, red, green];
  final parts = [for (final color in colors) block(color, 100, 30)];
  return (
    SizedBox(
      width: 100,
      height: 150,
      child: ListWheelScrollView(
        itemExtent: 30,
        perspective: 0.008,
        controller: FixedExtentScrollController(initialItem: 3),
        children: [for (final (box, _) in parts) box],
      ),
    ),
    element('ListWheelScrollView', [
      ['widgets.SizedBox.width', 100.0, 'dp'],
      ['widgets.SizedBox.height', 150.0, 'dp'],
      ['widgets.ListWheelScrollView.perspective', 0.008],
      ['widgets.ListWheelScrollView.diameterRatio', 2.0],
    ], more: {'item': 3}, children: [
      for (final (_, piece) in parts)
        element('Item', [
          ['widgets.ListWheelScrollView.itemExtent', 30.0, 'dp']
        ], children: [
          piece
        ])
    ]),
  );
}

(Widget, Piece) lens() {
  final (boxes, piece) = column([block(blue, 100, 40), block(red, 100, 40)]);
  return (
    Stack(children: [
      boxes,
      const Positioned(
        left: 20,
        top: 10,
        child: RawMagnifier(size: Size(50, 20), focalPointOffset: Offset(0, 26), magnificationScale: 1.5),
      ),
    ]),
    element('Stack', const [], more: {
      'place': 'relative'
    }, children: [
      piece,
      element('RawMagnifier', [
        ['widgets.SizedBox.width', 50.0, 'dp'],
        ['widgets.SizedBox.height', 20.0, 'dp'],
        ['widgets.RawMagnifier.focalPointOffset', {'dx': 0.0, 'dy': 26.0}],
        ['widgets.RawMagnifier.magnificationScale', 1.5],
      ], more: {
        'at': {'left': 20, 'top': 10}
      }),
    ]),
  );
}

/// Without `padding`, which also shortens the thumb: the model has no word for that.
(Widget, Piece) scrollbar(ScrollbarOrientation side) {
  // The color belongs to the scroll area: whether the bar takes room from the content is open.
  final (box, piece) = block(const Color(0x00000000), 80, 200);
  final scroll = ScrollController();
  return (
    Container(
      width: 100,
      height: 80,
      color: sand,
      child: RawScrollbar(
        controller: scroll,
        thumbVisibility: true,
        thumbColor: red,
        thickness: 8,
        mainAxisMargin: 6,
        crossAxisMargin: 5,
        scrollbarOrientation: side,
        child: SingleChildScrollView(controller: scroll, child: Align(alignment: Alignment.topLeft, heightFactor: 1, child: box)),
      ),
    ),
    element('RawScrollbar', [
      ['widgets.Container.color', bytes(sand)],
      ['widgets.SizedBox.width', 100.0, 'dp'],
      ['widgets.SizedBox.height', 80.0, 'dp'],
      ['widgets.RawScrollbar.scrollbarOrientation', side.name],
      ['widgets.RawScrollbar.mainAxisMargin', 6.0, 'dp'],
      ['widgets.RawScrollbar.crossAxisMargin', 5.0, 'dp'],
    ], more: {
      'scrollbar': {'thickness': 8, 'color': '#c04020'}
    }, children: [
      piece
    ]),
  );
}

(Widget, Piece) strut(String name, {FontWeight? weight, FontStyle? slant}) => (
      ColoredBox(
        color: sand,
        child: Text(name,
            style: roboto(16),
            strutStyle: StrutStyle(fontFamily: 'Strut', fontSize: 20, height: 1, fontWeight: weight, fontStyle: slant, forceStrutHeight: false)),
      ),
      element('Text', [
        ['widgets.Container.color', bytes(sand)],
        style(16),
        [
          'widgets.Text.strutStyle',
          {
            'fontFamily': {'value': 'Strut'},
            'fontSize': dp(20),
            'height': {'value': 1.0},
            if (weight != null) 'fontWeight': {'value': 'w${weight.value}'},
            if (slant != null) 'fontStyle': {'value': slant.name},
          },
        ],
      ], text: name),
    );

final styleSpecs = [
  styled('caret_size', 'TextField(cursorColor, cursorWidth, cursorHeight, cursorRadius)', sized),
  styled('caret_over_text', 'EditableText(cursorOffset, paintCursorAboveText: true)', () => moved(true)),
  styled('caret_under_text', 'EditableText(cursorOffset, paintCursorAboveText: false)', () => moved(false)),
  styled('size_steps', 'IntrinsicWidth(stepWidth, stepHeight)', steps),
  styled('quarter_turns', 'RotatedBox(quarterTurns)', turned),
  styled('text_scale', 'Text(textScaler)', scaled),
  styled('image_scale', 'MemoryImage(scale)', dense),
  for (final height in ui.BoxHeightStyle.values)
    styled('selection_height_${height.name}', 'EditableText(selectionHeightStyle: ${height.name})', () => selected(height: height)),
  for (final width in ui.BoxWidthStyle.values)
    styled('selection_width_${width.name}', 'EditableText(selectionWidthStyle: ${width.name})', () => selected(width: width)),
  styled('wheel_perspective', 'ListWheelScrollView(perspective)', wheel),
  styled('lens_focus', 'RawMagnifier(focalPointOffset)', lens),
  styled('scrollbar_insets', 'RawScrollbar(mainAxisMargin, crossAxisMargin)', () => scrollbar(ScrollbarOrientation.right)),
  styled('scrollbar_insets_left', 'RawScrollbar(mainAxisMargin, crossAxisMargin, scrollbarOrientation: left)', () => scrollbar(ScrollbarOrientation.left)),
];

final lineSpecs = [
  for (final leading in TextLeadingDistribution.values)
    for (final (name, height, scale) in [('below', 1.6, 1.0), ('above', 1.61, 1.0), ('scaled', 1.63, 1.25)])
      styled('line_${leading.name}_$name', 'TextStyle(height: $height, leadingDistribution: ${leading.name}), TextScaler.linear($scale)', () => fractional(height, leading, scale)),
];
