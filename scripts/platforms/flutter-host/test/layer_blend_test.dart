// Opt-in paint-layer comparison. The same Paint supplying the style fact
// goes to saveLayer. No individual drawing command has a blend mode.
import 'dart:convert';
import 'dart:io';
import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';

const modes = <BlendMode?>[
  null,
  BlendMode.srcOver,
  BlendMode.clear,
  BlendMode.src,
  BlendMode.dst,
  BlendMode.srcIn,
  BlendMode.dstIn,
  BlendMode.srcOut,
  BlendMode.dstOut,
  BlendMode.srcATop,
  BlendMode.dstATop,
  BlendMode.dstOver,
  BlendMode.xor,
  BlendMode.plus,
  BlendMode.modulate,
];

// https://api.flutter.dev/flutter/dart-ui/Canvas/saveLayer.html
// A layer's bounds alone need not clip. Apply the hard clip before saving.
class LayerBox extends RenderProxyBox {
  LayerBox(this.ink);
  final Paint ink;
  @override
  void paint(PaintingContext context, Offset offset) {
    assert(!needsCompositing);
    final canvas = context.canvas;
    final rect = offset & size;
    canvas.save();
    canvas.clipRect(rect, doAntiAlias: false);
    canvas.saveLayer(rect, ink);
    super.paint(context, offset);
    canvas.restore();
    canvas.restore();
  }
}

class PaintLayer extends SingleChildRenderObjectWidget {
  PaintLayer(this.ink, Widget contents)
    : super(key: UniqueKey(), child: contents);
  final Paint ink;
  @override
  LayerBox createRenderObject(BuildContext context) => LayerBox(ink);
}

typedef Item = ({Widget child, Map<String, Object> node});

class Capture {
  final sources = <String>[];
  final keys = <String, GlobalKey>{};

  Item box(
    String id,
    int x,
    int y,
    int w,
    int h, {
    int? argb,
    List<Item> children = const [],
    bool isolate = false,
    bool layer = false,
    BlendMode? mode,
  }) {
    final facts = <Map<String, Object>>[];
    void add(String path, Object value, {bool dp = false}) {
      facts.add({
        'platform': 'Flutter',
        'path': path,
        'value': value,
        if (dp) 'unit': 'dp',
      });
    }

    Widget contents;
    if (argb != null) {
      final fill = Container(color: Color(argb));
      final rgba = fill.color!.toARGB32();
      add('widgets.Container.color', [
        for (final shift in [16, 8, 0, 24]) (rgba >> shift) & 255,
      ]);
      contents = fill;
    } else {
      final stack = Stack(
        clipBehavior: Clip.hardEdge,
        children: [for (final c in children) c.child],
      );
      add('widgets.Stack.clipBehavior', stack.clipBehavior.name);
      contents = stack;
    }
    if (layer) {
      final paint = Paint();
      if (mode != null) {
        paint.blendMode = mode;
        add('dart:ui.Paint.blendMode', paint.blendMode.name);
      } else {
        expect(paint.blendMode, BlendMode.srcOver);
      }
      contents = PaintLayer(paint, contents);
    }
    if (isolate) {
      final group = Opacity(opacity: 0.8, child: contents);
      add('widgets.Opacity.opacity', group.opacity);
      contents = group;
    }
    final sized = SizedBox(
      key: keys[id] = GlobalKey(),
      width: w.toDouble(),
      height: h.toDouble(),
      child: contents,
    );
    add('widgets.SizedBox.width', sized.width!, dp: true);
    add('widgets.SizedBox.height', sized.height!, dp: true);
    Widget child = sized;
    if (id != 'root') {
      final at = Positioned(
        left: x.toDouble(),
        top: y.toDouble(),
        child: sized,
      );
      add('widgets.Positioned.left', at.left!, dp: true);
      add('widgets.Positioned.top', at.top!, dp: true);
      child = at;
    }
    final row = jsonEncode(facts);
    if (!sources.contains(row)) sources.add(row);
    return (
      child: child,
      node: {
        'id': id,
        'row': sources.indexOf(row),
        'children': [for (final c in children) c.node],
      },
    );
  }

  // A source overlaps both destinations, the transparent rest of the group
  // and itself. It crosses the group's right edge. The last sibling stays on top.
  Item tile(
    String name,
    int x,
    int y,
    int w,
    int h,
    String scenario,
    BlendMode? mode,
  ) {
    final chosen = switch (scenario) {
      'omitted' => null,
      'over' => BlendMode.srcOver,
      'changed' => mode == BlendMode.xor ? BlendMode.src : BlendMode.xor,
      _ => mode,
    };
    final sw = w * 4 ~/ 5;
    final sh = h * 3 ~/ 4;
    return box(
      name,
      x,
      y,
      w,
      h,
      isolate: true,
      children: [
        box('$name.a', 0, h ~/ 5, w * 2 ~/ 3, h * 3 ~/ 5, argb: 0xff2555b4),
        box(
          '$name.b',
          w ~/ 3,
          h ~/ 3,
          w * 2 ~/ 3,
          h * 2 ~/ 3,
          argb: 0x993cb8a0,
        ),
        if (scenario != 'empty')
          box(
            '$name.layer',
            w ~/ 4,
            h ~/ 10,
            sw,
            sh,
            layer: true,
            mode: chosen,
            children: [
              box(
                '$name.c',
                sw ~/ 6,
                0,
                sw ~/ 2,
                sh * 2 ~/ 3,
                argb: 0xfff09c32,
              ),
              box(
                '$name.d',
                -sw ~/ 5,
                sh ~/ 3,
                sw * 3 ~/ 2,
                sh ~/ 2,
                argb: 0x99da386e,
              ),
            ],
          ),
        box(
          '$name.after',
          w ~/ 2,
          h * 3 ~/ 5,
          w ~/ 3,
          h ~/ 9,
          argb: 0xff312344,
        ),
      ],
    );
  }

  Item scene(int w, int h, String scenario) {
    keys.clear();
    final columns = w < 600 ? 3 : 5;
    final rows = modes.length ~/ columns;
    final cw = w ~/ columns;
    final ch = h ~/ rows;
    return box(
      'root',
      0,
      0,
      w,
      h,
      children: [
        box('paper', 0, 0, w, h, argb: 0xfff6f3ec),
        for (var i = 0; i < modes.length; i++)
          tile(
            modes[i]?.name ?? 'default',
            i % columns * cw + 10,
            i ~/ columns * ch + 12,
            cw - 20,
            ch - 24,
            scenario,
            modes[i],
          ),
      ],
    );
  }
}

Future<void> capture(
  WidgetTester tester,
  Directory dir,
  int width,
  int height,
) async {
  await tester.binding.setSurfaceSize(
    Size(width.toDouble(), height.toDouble()),
  );
  final input = Capture();
  final cases = <String, Object>{};
  for (final name in ['modes', 'omitted', 'over', 'changed', 'empty']) {
    final root = input.scene(width, height, name);
    final key = GlobalKey();
    await tester.pumpWidget(
      Directionality(
        textDirection: TextDirection.ltr,
        child: DefaultTextStyle(
          style: const TextStyle(fontSize: 14),
          child: RepaintBoundary(key: key, child: root.child),
        ),
      ),
    );
    await tester.pump();
    final boxes = <String, Object>{};
    for (final entry in input.keys.entries) {
      final r = tester.getRect(find.byKey(entry.value));
      boxes[entry.key] = [r.left, r.top, r.width, r.height];
    }
    final context = key.currentContext!;
    cases[name] = {
      'root': root.node,
      'boxes': boxes,
      'fontSize': DefaultTextStyle.of(context).style.fontSize!,
      'brightness': MediaQuery.platformBrightnessOf(context).name,
    };
    final boundary =
        key.currentContext!.findRenderObject()! as RenderRepaintBoundary;
    await tester.runAsync(() async {
      for (final scale in [1, 2]) {
        final picture = await boundary.toImage(pixelRatio: scale.toDouble());
        final png = await picture.toByteData(format: ui.ImageByteFormat.png);
        File('${dir.path}/$name-$scale.png')
            .writeAsBytesSync(png!.buffer.asUint8List());
        final rgba = await picture.toByteData(
          format: ui.ImageByteFormat.rawStraightRgba,
        );
        File('${dir.path}/$name-$scale.png.rgba')
            .writeAsBytesSync(rgba!.buffer.asUint8List());
        picture.dispose();
      }
    });
    expect(tester.takeException(), isNull);
  }
  File('${dir.path}/facts.jsonl')
      .writeAsStringSync('${input.sources.join("\n")}\n');
  File('${dir.path}/cases.json').writeAsStringSync(jsonEncode(cases));
}

void main() {
  final out = Platform.environment['DUI_FLUTTER_BLEND_OUT'];
  testWidgets('record clipped paint layers and their resolved inputs', (
    tester,
  ) async {
    addTearDown(() => tester.binding.setSurfaceSize(null));
    for (final (w, h) in [(390, 844), (1440, 920)]) {
      final dir = Directory('$out/${w}x$h/native')..createSync(recursive: true);
      await capture(tester, dir, w, h);
    }
  }, skip: out == null);
}
