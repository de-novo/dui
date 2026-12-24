// The cases of a list of expansion panels: closed ones beside each other are one card, and an
// open one stands apart from its neighbors.
import 'package:flutter/material.dart' hide Ink;

import 'cases.dart';
import 'options.dart';

const _titles = ['One', 'Two', 'Three', 'Four'];

/// The panels in the cards that they make, with `open` for the one that is open.
List<List<int>> _cards(int? open) {
  final cards = <List<int>>[];
  for (var at = 0; at < _titles.length; at++) {
    if (at == 0 || at == open || at - 1 == open) cards.add([]);
    cards.last.add(at);
  }
  return cards;
}

Spec _panels(String name, int? open) => Spec(
      kind: 'panel-list',
      name: name,
      look: Look.material3,
      source: 'ExpansionPanelList(children), ${open == null ? 'all closed' : 'panel $open open'}',
      states: const [[]],
      describes: true,
      margin: 12,
      content: [
        for (final card in _cards(open))
          {
            'kind': 'panel-card',
            'content': [
              for (final at in card)
                {
                  'kind': 'panel',
                  if (at == open) 'states': ['expanded'],
                  'content': [
                    {'text': _titles[at], 'slot': 'header'},
                    if (at == open) const {'block': 32, 'themed': true, 'slot': 'body'},
                  ],
                },
            ],
          },
      ],
      build: (_) => SizedBox(
        width: 300,
        child: ExpansionPanelList(
          expansionCallback: (_, _) {},
          children: [
            for (final (at, title) in _titles.indexed)
              ExpansionPanel(headerBuilder: (_, _) => Text(title), body: const Ink(32), isExpanded: at == open),
          ],
        ),
      ),
    );

final List<Spec> panelSpecs = [_panels('closed', null), _panels('first', 0), _panels('middle', 1)];
