// The cases of the Cupertino bars on their pages: what the page above another one shows by itself,
// and the bar of a page that is not scrolled. The pages stand in a navigator of their own, so that
// the bar reads the titles from its routes. The bar of tabs stands below such pages.
import 'package:flutter/cupertino.dart';

import 'cases.dart';
import 'options.dart' show Ink;

const _states = [<String>[]];
const _text = {'text': 'Mail', 'slot': 'title'};
const _arrow = {'kind': 'back-button', 'slot': 'leading'};
const _back = {..._arrow, 'content': [{'text': 'Inbox', 'slot': 'label'}]};
const _cancel = {'kind': 'button', 'variant': 'navigation', 'content': [{'text': 'Cancel'}], 'slot': 'leading'};

/// The top page of two. Only a page around a bar hides its background until something scrolls under it.
Widget _page(Widget bar, {required bool isLarge, required bool hasPage, String? below, bool isDialog = false}) {
  final body = isLarge ? CustomScrollView(slivers: [bar]) : Align(alignment: Alignment.topCenter, child: bar);
  return SizedBox(
    width: 360,
    height: isLarge ? 96 : 44,
    child: Navigator(
      onDidRemovePage: ignore,
      pages: [
        CupertinoPage<void>(title: below, child: const SizedBox()),
        CupertinoPage<void>(title: 'Mail', fullscreenDialog: isDialog, child: hasPage ? CupertinoPageScaffold(child: body) : body),
      ],
    ),
  );
}

Spec _bar(String name, {bool isLarge = false, bool hasPage = true, String? below, bool isDialog = false, bool isImplied = true}) => Spec(
      kind: 'navigation-bar',
      variant: isLarge ? 'large' : null,
      name: name,
      look: Look.cupertino,
      source: '${isLarge ? 'CupertinoSliverNavigationBar' : 'CupertinoNavigationBar'}() on a page${isDialog ? ' that is a dialog' : below == null ? '' : ' above "$below"'}${hasPage ? '' : ', without a scaffold'}',
      states: _states,
      // A large bar expands in portrait only.
      window: isLarge ? const Size(390, 844) : const Size(800, 600),
      numbers: {if (hasPage) 'resting': 1, if (isImplied && !isDialog) 'implied-back': 1},
      content: [if (isDialog) _cancel else if (isImplied) below == null ? _arrow : _back, _text],
      build: (_) => _page(
        isLarge
            ? CupertinoSliverNavigationBar(transitionBetweenRoutes: false, automaticallyImplyLeading: isImplied)
            : CupertinoNavigationBar(transitionBetweenRoutes: false, automaticallyImplyLeading: isImplied),
        isLarge: isLarge,
        hasPage: hasPage,
        below: below,
        isDialog: isDialog,
      ),
    );

/// The bar of tabs below the pages, the second one on show.
Spec _tabs({required bool hasIcons}) => Spec(
      kind: 'tab-bar',
      name: hasIcons ? 'icons' : 'labels',
      look: Look.cupertino,
      source: 'CupertinoTabBar(currentIndex: 1)${hasIcons ? ', with icons' : ''}',
      states: _states,
      content: [
        for (var at = 0; at < 2; at++)
          {
            'kind': 'tab-bar-item',
            if (at == 1) 'states': ['selected'],
            'content': [if (hasIcons) const {'block': 30, 'slot': 'icon'}, {'text': 'Tab ${at + 1}', 'slot': 'label'}],
          },
      ],
      build: (_) => SizedBox(
        width: 360,
        child: CupertinoTabBar(
          currentIndex: 1,
          onTap: ignore,
          items: [for (var at = 0; at < 2; at++) BottomNavigationBarItem(icon: hasIcons ? const Ink(30) : const SizedBox(), label: 'Tab ${at + 1}')],
        ),
      ),
    );

final List<Spec> routeSpecs = [
  _tabs(hasIcons: true),
  _tabs(hasIcons: false),
  _bar('title', isImplied: false),
  _bar('back', below: 'Inbox'),
  _bar('arrow'),
  _bar('cancel', isDialog: true),
  _bar('alone', hasPage: false, below: 'Inbox'),
  _bar('title', isLarge: true, isImplied: false),
  _bar('back', isLarge: true, below: 'Inbox'),
  _bar('alone', isLarge: true, hasPage: false, below: 'Inbox'),
];
