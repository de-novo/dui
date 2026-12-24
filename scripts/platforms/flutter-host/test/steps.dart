// The cases of a stepper: a list of steps that stands or lies, each step with a circle, a line
// to the next one and two buttons below the open one.
import 'package:flutter/material.dart' hide Ink;

import 'cases.dart';
import 'options.dart';

/// The content of a step stands in no icon theme of the stepper, so an icon there has the app's.
const _drawn = {'block': 32, 'themed': true, 'slot': 'content'};

/// The states of a step that our model tells apart, as the control's own.
Map<String, Object> _factsOf(StepState state) => switch (state) {
      StepState.indexed => {},
      StepState.editing => {'editing': 1},
      StepState.complete || StepState.disabled || StepState.error => {},
    };

String? _stateOf(StepState state) => switch (state) {
      StepState.indexed || StepState.editing => null,
      StepState.complete => 'checked',
      StepState.disabled => 'disabled',
      StepState.error => 'error',
    };

Spec _steps(
  String name, {
  bool isLying = false,
  int open = 0,
  int active = 1,
  List<StepState> kinds = const [StepState.indexed, StepState.indexed, StepState.indexed],
  bool hasSubtitles = false,
  bool hasLabels = false,
  bool canGo = true,
  bool hasIcons = false,
}) {
  final buttons = {if (canGo) 'can-continue': 1, if (canGo) 'can-cancel': 1};
  const written = [{'text': 'Continue', 'slot': 'continue'}, {'text': 'Cancel', 'slot': 'cancel'}];
  return Spec(
    kind: 'step-list',
    name: name,
    look: Look.material3,
    source: 'Stepper(type: ${isLying ? 'horizontal' : 'vertical'}, currentStep: $open), ${kinds.map((kind) => kind.name).join(', ')}',
    states: const [[]],
    describes: true,
    numbers: {if (isLying) 'lying': 1, if (isLying) ...buttons},
    content: [
      for (final (at, kind) in kinds.indexed)
        {
          'kind': 'step',
          'states': [if (at < active) 'selected', if (_stateOf(kind) case final state?) state],
          'numbers': {
            if (isLying) 'lying': 1,
            if (isLying && hasLabels) 'labelled': 1,
            if (at == 0) 'first-step': 1,
            if (at == kinds.length - 1) 'last-step': 1,
            if (at > 0 && at <= active) 'after-active': 1,
            if (!isLying && at == open) ...{'open': 1, ...buttons},
            ..._factsOf(kind),
          },
          'content': [
            {'text': 'Step', 'slot': 'title'},
            if (hasIcons) const {'block': 10, 'themed': true, 'slot': 'own-icon'} else {'text': '${at + 1}', 'slot': 'number'},
            if (hasSubtitles) const {'text': 'More', 'slot': 'subtitle'},
            if (hasLabels) const {'text': 'Label', 'slot': 'label'},
            if (!isLying && at == open) ...[_drawn, ...written],
          ],
        },
      if (isLying) ...[const {'block': 32, 'themed': true, 'slot': 'body'}, ...written],
    ],
    build: (_) => SizedBox(
      width: 400,
      height: isLying ? 220 : null,
      child: Stepper(
        type: isLying ? StepperType.horizontal : StepperType.vertical,
        currentStep: open,
        onStepContinue: canGo ? () {} : null,
        onStepCancel: canGo ? () {} : null,
        stepIconBuilder: hasIcons ? (_, _) => const Ink(10) : null,
        steps: [
          for (final (at, kind) in kinds.indexed)
            Step(
              title: const Text('Step'),
              subtitle: hasSubtitles ? const Text('More') : null,
              label: hasLabels ? const Text('Label') : null,
              content: isLying ? const Align(alignment: AlignmentDirectional.topStart, heightFactor: 1, child: Ink(32)) : const Ink(32),
              isActive: at < active,
              state: kind,
            ),
        ],
      ),
    ),
  );
}

const _all = [StepState.complete, StepState.editing, StepState.error, StepState.disabled];

final List<Spec> stepSpecs = [
  for (final isLying in [false, true]) ...[
    _steps(isLying ? 'lying' : 'first', isLying: isLying),
    _steps(isLying ? 'lying-second' : 'second', isLying: isLying, open: 1, active: 2, canGo: false),
    _steps(isLying ? 'lying-last' : 'last', isLying: isLying, open: 2, active: 3, hasSubtitles: true),
    _steps(isLying ? 'lying-kinds' : 'kinds', isLying: isLying, active: 2, kinds: _all),
  ],
  _steps('icons', active: 2, kinds: _all, hasIcons: true),
  _steps('lying-labels', isLying: true, hasLabels: true),
];
