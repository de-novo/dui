// The cases of a tooltip that shows: the box with its text, on a phone and on a desktop. It stands
// in an overlay of its own, as large as the box, so that the picture has nothing else in it.
import 'dart:math' as math;

import 'package:flutter/material.dart';
import 'package:flutter/scheduler.dart';

import 'cases.dart';

class _Shown extends StatefulWidget {
  const _Shown({required this.message, required this.isSmall});
  final String message;
  final bool isSmall;

  @override
  State<_Shown> createState() => _ShownState();
}

class _ShownState extends State<_Shown> {
  final _tooltip = GlobalKey<TooltipState>();

  @override
  void initState() {
    super.initState();
    SchedulerBinding.instance.addPostFrameCallback((_) => _tooltip.currentState!.ensureTooltipVisible());
  }

  @override
  Widget build(BuildContext context) {
    final style = Theme.of(context).textTheme.bodyMedium!.copyWith(fontSize: widget.isSmall ? 12 : 14);
    final text = TextPainter(text: TextSpan(text: widget.message, style: style), textDirection: TextDirection.ltr)..layout();
    return SizedBox(
      width: text.width + (widget.isSmall ? 16 : 32),
      height: math.max(text.height + 8, widget.isSmall ? 24 : 32),
      child: Theme(
        data: Theme.of(context).copyWith(platform: widget.isSmall ? TargetPlatform.macOS : TargetPlatform.android),
        child: Overlay.wrap(
          child: Align(
            child: Tooltip(key: _tooltip, message: widget.message, positionDelegate: (_) => Offset.zero, showDuration: const Duration(days: 1), child: const SizedBox.shrink()),
          ),
        ),
      ),
    );
  }
}

Spec _case(bool isSmall) => Spec(
      kind: 'tooltip',
      name: isSmall ? 'desktop' : null,
      look: Look.material3,
      source: 'Tooltip${isSmall ? ' on macOS' : ''}',
      states: const [[]],
      describes: true,
      content: const [{'text': 'Save the page', 'slot': 'text'}],
      numbers: isSmall ? const {'small': 1} : const {},
      build: (_) => _Shown(message: 'Save the page', isSmall: isSmall),
    );

final List<Spec> tooltipSpecs = [_case(false), _case(true)];
