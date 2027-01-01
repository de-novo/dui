// Where the content of a scroll view goes once the finger lets go, as each physics of Flutter
// computes it: `createBallisticSimulation` of the physics for a list of 1000 points past its
// viewport of 400, sampled every 16 ms. Run by `flutter-records physics` of crates/dui-native-map.
import 'dart:convert';
import 'dart:io';

import 'package:flutter/material.dart';
import 'package:flutter/physics.dart';
import 'package:flutter_test/flutter_test.dart';

const stepSeconds = 0.016;
const longest = 250;

ScrollMetrics metrics(double pixels) => FixedScrollMetrics(
      minScrollExtent: 0,
      maxScrollExtent: 1000,
      pixels: pixels,
      viewportDimension: 400,
      axisDirection: AxisDirection.down,
      devicePixelRatio: 1,
    );

/// The places of the content until the simulation is done, or none when the physics starts none.
/// Each place is where the simulation goes less what the physics keeps it from going past its
/// edges, as a scroll position sets its pixels.
Map<String, Object?> ballistic(ScrollPhysics physics, double pixels, double velocity) {
  final simulation = physics.createBallisticSimulation(metrics(pixels), velocity);
  if (simulation == null) return {'moves': false};
  final places = <double>[];
  var shown = pixels;
  for (var step = 0; step <= longest; step++) {
    final time = step * stepSeconds;
    final wanted = simulation.x(time);
    if (wanted != shown) shown = wanted - physics.applyBoundaryConditions(metrics(shown), wanted);
    places.add(double.parse(shown.toStringAsFixed(4)));
    if (simulation.isDone(time)) break;
  }
  return {'moves': true, 'places': places};
}

void main() {
  test('physics', () {
    final cases = <String, Map<String, Object?>>{
      'ClampingScrollPhysics': ballistic(const ClampingScrollPhysics(), 100, 2000),
      'ClampingScrollPhysics.slow': ballistic(const ClampingScrollPhysics(), 100, 10),
      'ClampingScrollPhysics.past': ballistic(const ClampingScrollPhysics(), -50, 0),
      'ClampingScrollPhysics.edge': ballistic(const ClampingScrollPhysics(), 900, 3000),
      'RangeMaintainingScrollPhysics': ballistic(const RangeMaintainingScrollPhysics(parent: ClampingScrollPhysics()), 100, 2000),
      'AlwaysScrollableScrollPhysics': ballistic(const AlwaysScrollableScrollPhysics(parent: BouncingScrollPhysics()), 100, 2000),
      'NeverScrollableScrollPhysics': ballistic(const NeverScrollableScrollPhysics(), 100, 2000),
      'BouncingScrollPhysics': ballistic(const BouncingScrollPhysics(), 100, 2000),
      'BouncingScrollPhysics.short': ballistic(const BouncingScrollPhysics(), 100, 800),
      'BouncingScrollPhysics.slow': ballistic(const BouncingScrollPhysics(), 100, 10),
      'BouncingScrollPhysics.back': ballistic(const BouncingScrollPhysics(), 100, -3000),
      'BouncingScrollPhysics.past': ballistic(const BouncingScrollPhysics(), -60, 0),
      'BouncingScrollPhysics.fast': ballistic(const BouncingScrollPhysics(decelerationRate: ScrollDecelerationRate.fast), 100, 2000),
      'PageScrollPhysics': ballistic(const PageScrollPhysics(), 430, 500),
      'PageScrollPhysics.slow': ballistic(const PageScrollPhysics(), 230, 0),
    };
    final spring = const ScrollPhysics().spring;
    final bouncy = const BouncingScrollPhysics().spring;
    final tolerance = const ScrollPhysics().toleranceFor(metrics(0));
    File(Platform.environment['DUI_PHYSICS_OUT']!).writeAsStringSync(jsonEncode({
      'stepMs': stepSeconds * 1000,
      'springs': {
        'ScrollPhysics': {'mass': spring.mass, 'stiffness': spring.stiffness, 'damping': spring.damping},
        'BouncingScrollPhysics': {'mass': bouncy.mass, 'stiffness': bouncy.stiffness, 'damping': bouncy.damping},
      },
      'tolerance': {'velocity': tolerance.velocity, 'distance': tolerance.distance, 'time': tolerance.time},
      'cases': cases,
    }));
  });
}
