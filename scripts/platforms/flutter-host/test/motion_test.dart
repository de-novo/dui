// The way Flutter moves a point and a box along an arc, and how its simulations move, sampled
// from the public classes. Run by scripts/platforms/motion-samples.mjs.
import 'dart:convert';
import 'dart:io';

import 'package:flutter/material.dart';
import 'package:flutter/physics.dart';
import 'package:flutter_test/flutter_test.dart';

const steps = 20;

List<Object> way(List<double> Function(double t) at) => [for (var step = 0; step <= steps; step++) at(step / steps)];

List<double> edges(Rect box) => [box.left, box.top, box.right, box.bottom];

/// Every tenth of a second: where a simulation is and how fast.
List<Object> run(Simulation simulation, int tenths) => [
      for (var tenth = 0; tenth <= tenths; tenth++) [simulation.x(tenth / 10), simulation.dx(tenth / 10)],
    ];

void main() {
  test('motion', () {
    const ways = [Offset(200, 100), Offset(100, 200), Offset(-200, 100), Offset(200, -100), Offset(-200, -100), Offset(-100, 200), Offset(100, 100), Offset(150, 0), Offset(300, 1.5)];
    const from = Rect.fromLTRB(0, 0, 100, 50);
    const boxes = [Rect.fromLTRB(200, 100, 260, 220), Rect.fromLTRB(-300, 40, -100, 300), Rect.fromLTRB(20, -200, 220, -150)];
    BouncingScrollSimulation bounce(double position, double velocity, double friction) => BouncingScrollSimulation(
          position: position,
          velocity: velocity,
          leadingExtent: 0,
          trailingExtent: 1000,
          spring: SpringDescription.withDampingRatio(mass: 0.5, stiffness: 100, ratio: 1.1),
          constantDeceleration: friction,
        );
    final facts = {
      'points': [
        for (final to in ways)
          {'to': [to.dx, to.dy], 'samples': way((t) => [MaterialPointArcTween(begin: Offset.zero, end: to).lerp(t)].expand((at) => [at.dx, at.dy]).toList())},
      ],
      'boxes': [
        for (final to in boxes)
          {
            'from': edges(from),
            'to': edges(to),
            'corners': way((t) => edges(MaterialRectArcTween(begin: from, end: to).lerp(t))),
            'center': way((t) => edges(MaterialRectCenterArcTween(begin: from, end: to).lerp(t)!)),
          },
      ],
      'clamped': [
        {
          'friction': {'drag': 0.135, 'position': 0, 'velocity': 1000},
          'xMin': 0,
          'xMax': 300,
          'dxMin': -200,
          'dxMax': 600,
          'samples': run(ClampedSimulation(FrictionSimulation(0.135, 0, 1000), xMin: 0, xMax: 300, dxMin: -200, dxMax: 600), 20),
        },
      ],
      'bouncing': [
        for (final (position, velocity) in [(500.0, 800.0), (500.0, 3000.0), (500.0, -3000.0), (-80.0, 0.0), (1100.0, 500.0)])
          {'position': position, 'velocity': velocity, 'samples': run(bounce(position, velocity, 0), 30)},
      ],
    };
    File(Platform.environment['DUI_MOTION_OUT']!).writeAsStringSync(jsonEncode(facts));
  });
}
